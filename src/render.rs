//! The Create! render engine: draws the blocks and the scene.
//!
//! Chunk meshes live in static GPU buffers and are only re-uploaded when an
//! edit touches them. Custom shaders handle sun and sky lighting, ambient
//! occlusion, soft voxel shadows, swaying leaves, the sky dome and clouds,
//! and fog that blends into the sky.

mod hud;
mod mesh;

use macroquad::miniquad::{
    BufferId, BufferLayout, BufferSource, BufferType, BufferUsage, Comparison, CullFace,
    FrontFaceOrder, PassAction, Pipeline, PipelineParams, RenderingBackend, ShaderMeta,
    ShaderSource, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::*;

use crate::world::{WIDTH, World};

pub use hud::Hud;
use mesh::{CHUNK, Vertex};

const GRID: i32 = WIDTH / CHUNK;

const COMMON: &str = include_str!("render/shaders/common.glsl");
const HEADER: &str = "#version 100\n";
const FRAGMENT_HEADER: &str = "#version 100\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n";

/// Where the scene is seen from.
pub struct Camera {
    pub eye: Vec3,
    pub forward: Vec3,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh_gl(self.fov, aspect, self.near, self.far)
            * Mat4::look_at_rh(self.eye, self.eye + self.forward, Vec3::Y)
    }

    /// The same view as a macroquad camera, for overlays drawn on top of the scene.
    pub fn overlay(&self) -> Camera3D {
        Camera3D {
            position: self.eye,
            target: self.eye + self.forward,
            up: Vec3::Y,
            fovy: self.fov,
            z_near: self.near,
            z_far: self.far,
            ..Default::default()
        }
    }
}

#[repr(C)]
struct TerrainUniforms {
    view_proj: [f32; 16],
    eye: [f32; 3],
    sun: [f32; 3],
    time: f32,
}

#[repr(C)]
struct SkyUniforms {
    inv_view_proj: [f32; 16],
    eye: [f32; 3],
    sun: [f32; 3],
    time: f32,
}

struct GpuMesh {
    vertices: BufferId,
    indices: BufferId,
    count: i32,
}

pub struct Renderer {
    atlas: Texture2D,
    terrain: Pipeline,
    sky: Pipeline,
    sky_vertices: BufferId,
    sky_indices: BufferId,
    chunks: Vec<Vec<GpuMesh>>,
}

fn compile(
    ctx: &mut dyn RenderingBackend,
    name: &str,
    vertex: &str,
    fragment: &str,
    uniforms: Vec<UniformDesc>,
    images: Vec<String>,
) -> macroquad::miniquad::ShaderId {
    let vertex = format!("{HEADER}{vertex}");
    let fragment = format!("{FRAGMENT_HEADER}{COMMON}{fragment}");
    ctx.new_shader(
        ShaderSource::Glsl {
            vertex: &vertex,
            fragment: &fragment,
        },
        ShaderMeta {
            uniforms: UniformBlockLayout { uniforms },
            images,
        },
    )
    .unwrap_or_else(|error| panic!("The {name} shader failed to compile: {error}"))
}

fn shared_uniforms(matrix: &str) -> Vec<UniformDesc> {
    vec![
        UniformDesc::new(matrix, UniformType::Mat4),
        UniformDesc::new("Eye", UniformType::Float3),
        UniformDesc::new("Sun", UniformType::Float3),
        UniformDesc::new("Time", UniformType::Float1),
    ]
}

impl Renderer {
    pub fn new(world: &World) -> Self {
        let atlas = crate::blocks::texture();
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;

        let terrain_shader = compile(
            ctx,
            "terrain",
            include_str!("render/shaders/terrain.vert"),
            include_str!("render/shaders/terrain.frag"),
            shared_uniforms("ViewProj"),
            vec!["Atlas".to_string()],
        );
        let stride = std::mem::size_of::<Vertex>() as i32;
        let terrain = ctx.new_pipeline(
            &[BufferLayout {
                stride,
                ..Default::default()
            }],
            &[
                VertexAttribute::new("position", VertexFormat::Float3),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
                VertexAttribute::new("normal", VertexFormat::Float3),
                VertexAttribute::new("base", VertexFormat::Float3),
                VertexAttribute::new("light", VertexFormat::Float4),
            ],
            terrain_shader,
            PipelineParams {
                cull_face: CullFace::Back,
                front_face_order: FrontFaceOrder::CounterClockwise,
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );

        let sky_shader = compile(
            ctx,
            "sky",
            include_str!("render/shaders/sky.vert"),
            include_str!("render/shaders/sky.frag"),
            shared_uniforms("InvViewProj"),
            Vec::new(),
        );
        let sky = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[VertexAttribute::new("position", VertexFormat::Float2)],
            sky_shader,
            PipelineParams {
                depth_test: Comparison::Always,
                depth_write: false,
                ..Default::default()
            },
        );
        let corners: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let sky_vertices = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&corners),
        );
        let sky_indices = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&[0u16, 1, 2, 0, 2, 3]),
        );

        let mut renderer = Self {
            atlas,
            terrain,
            sky,
            sky_vertices,
            sky_indices,
            chunks: (0..GRID * GRID).map(|_| Vec::new()).collect(),
        };
        for z in 0..GRID {
            for x in 0..GRID {
                renderer.rebuild(ctx, world, ivec2(x, z));
            }
        }
        renderer
    }

    pub fn atlas(&self) -> &Texture2D {
        &self.atlas
    }

    /// Re-mesh everything a changed block can affect, shadows included.
    pub fn update(&mut self, world: &World, cell: IVec3) {
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        for chunk in mesh::affected_chunks(cell, GRID) {
            self.rebuild(ctx, world, chunk);
        }
    }

    fn rebuild(&mut self, ctx: &mut dyn RenderingBackend, world: &World, chunk: IVec2) {
        let slot = &mut self.chunks[(chunk.y * GRID + chunk.x) as usize];
        for old in slot.drain(..) {
            ctx.delete_buffer(old.vertices);
            ctx.delete_buffer(old.indices);
        }
        for data in mesh::build_chunk(world, chunk) {
            slot.push(GpuMesh {
                vertices: ctx.new_buffer(
                    BufferType::VertexBuffer,
                    BufferUsage::Immutable,
                    BufferSource::slice(&data.vertices),
                ),
                indices: ctx.new_buffer(
                    BufferType::IndexBuffer,
                    BufferUsage::Immutable,
                    BufferSource::slice(&data.indices),
                ),
                count: data.indices.len() as i32,
            });
        }
    }

    /// Draw the sky and terrain. Call before any macroquad drawing this frame.
    pub fn draw(&self, camera: &Camera, time: f32) {
        let view_proj = camera.view_proj(screen_width() / screen_height());
        let sun = mesh::sun().to_array();
        let eye = camera.eye.to_array();

        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = gl.quad_context;
        ctx.begin_default_pass(PassAction::Clear {
            color: Some((0.72, 0.84, 0.93, 1.0)),
            depth: Some(1.0),
            stencil: None,
        });

        ctx.apply_pipeline(&self.sky);
        ctx.apply_bindings_from_slice(&[self.sky_vertices], self.sky_indices, &[]);
        ctx.apply_uniforms(UniformsSource::table(&SkyUniforms {
            inv_view_proj: view_proj.inverse().to_cols_array(),
            eye,
            sun,
            time,
        }));
        ctx.draw(0, 6, 1);

        ctx.apply_pipeline(&self.terrain);
        ctx.apply_uniforms(UniformsSource::table(&TerrainUniforms {
            view_proj: view_proj.to_cols_array(),
            eye,
            sun,
            time,
        }));
        let atlas = self.atlas.raw_miniquad_id();
        for mesh in self.chunks.iter().flatten() {
            ctx.apply_bindings_from_slice(&[mesh.vertices], mesh.indices, &[atlas]);
            ctx.draw(0, mesh.count, 1);
        }
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_camera_maps_its_field_of_view_to_the_screen_edges() {
        let fov = 66.0_f32.to_radians();
        let camera = Camera {
            eye: vec3(3.0, 4.0, 5.0),
            forward: Vec3::NEG_Z,
            fov,
            near: 0.05,
            far: 200.0,
        };
        let matrix = camera.view_proj(1.6);
        let edge = (fov * 0.5).tan() * 10.0;
        let top = matrix.project_point3(camera.eye + vec3(0.0, edge, -10.0));
        let ahead = matrix.project_point3(camera.eye + vec3(0.0, 0.0, -10.0));
        assert!((top.y - 1.0).abs() < 1e-4);
        assert!(ahead.x.abs() < 1e-5 && ahead.y.abs() < 1e-5);
    }
}
