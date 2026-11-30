//! CPU side of the engine: turns world chunks into lit, textured vertex data.
//!
//! Every exposed face gets per-vertex ambient occlusion, per-vertex sun
//! visibility (traced through the voxel grid toward the sun, with leaves
//! letting some light through) and a sway weight for foliage.

use macroquad::prelude::*;

use crate::blocks::{self, Block};
use crate::world::{HEIGHT, World};

pub const CHUNK: i32 = 8;

/// Direction toward the sun. Shared with the shaders through a uniform.
pub fn sun() -> Vec3 {
    vec3(0.46, 0.74, 0.36).normalize()
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    /// Average colour of the face's tile, used to calm distant texture noise.
    pub base: [f32; 3],
    /// x: ambient occlusion, y: sun visibility, z: sway weight, w: per-block tint.
    pub light: [f32; 4],
}

#[derive(Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

struct Face {
    normal: IVec3,
    origin: IVec3,
    across: IVec3,
    down: IVec3,
}

const FACES: [Face; 6] = [
    Face {
        normal: IVec3::Y,
        origin: IVec3::new(0, 1, 0),
        across: IVec3::X,
        down: IVec3::Z,
    },
    Face {
        normal: IVec3::NEG_Y,
        origin: IVec3::ZERO,
        across: IVec3::X,
        down: IVec3::Z,
    },
    Face {
        normal: IVec3::X,
        origin: IVec3::new(1, 1, 0),
        across: IVec3::Z,
        down: IVec3::NEG_Y,
    },
    Face {
        normal: IVec3::NEG_X,
        origin: IVec3::new(0, 1, 0),
        across: IVec3::Z,
        down: IVec3::NEG_Y,
    },
    Face {
        normal: IVec3::Z,
        origin: IVec3::new(0, 1, 1),
        across: IVec3::X,
        down: IVec3::NEG_Y,
    },
    Face {
        normal: IVec3::NEG_Z,
        origin: IVec3::new(0, 1, 0),
        across: IVec3::X,
        down: IVec3::NEG_Y,
    },
];

const CORNERS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
const AO_CURVE: [f32; 4] = [0.38, 0.6, 0.8, 1.0];

fn occupied(world: &World, cell: IVec3) -> bool {
    world.get(cell) != Block::Air
}

/// Classic voxel corner occlusion: 0 (buried) ..= 3 (open).
fn corner_ao(world: &World, cell: IVec3, face: &Face, su: i32, sv: i32) -> usize {
    let front = cell + face.normal;
    let side_a = occupied(world, front + face.across * su);
    let side_b = occupied(world, front + face.down * sv);
    let corner = occupied(world, front + face.across * su + face.down * sv);
    if side_a && side_b {
        0
    } else {
        3 - usize::from(side_a) - usize::from(side_b) - usize::from(corner)
    }
}

/// Fraction of sunlight reaching `point`, traced cell by cell toward the sun.
pub fn sunlight(world: &World, point: Vec3) -> f32 {
    let dir = sun();
    let mut cell = point.floor().as_ivec3();
    let step = dir.signum().as_ivec3();
    let spacing = dir.abs().recip();
    let mut crossing = Vec3::ZERO;
    for axis in 0..3 {
        let boundary = cell[axis] + i32::from(dir[axis] > 0.0);
        crossing[axis] = (boundary as f32 - point[axis]) / dir[axis];
    }
    let mut light = 1.0;
    loop {
        let axis = if crossing.x <= crossing.y && crossing.x <= crossing.z {
            0
        } else if crossing.y <= crossing.z {
            1
        } else {
            2
        };
        cell[axis] += step[axis];
        crossing[axis] += spacing[axis];
        if cell.y >= HEIGHT {
            return light;
        }
        match world.get(cell) {
            Block::Air => {}
            Block::Canopy => {
                light *= 0.42;
                if light < 0.05 {
                    return 0.0;
                }
            }
            _ => return 0.0,
        }
    }
}

/// Foliage sways only where a corner touches nothing but leaves and air, so
/// shared corners always move together and trunks never crack away from crowns.
fn sway(world: &World, corner: IVec3) -> f32 {
    let mut leaves = false;
    for dy in -1..=0 {
        for dz in -1..=0 {
            for dx in -1..=0 {
                match world.get(corner + ivec3(dx, dy, dz)) {
                    Block::Air => {}
                    Block::Canopy => leaves = true,
                    _ => return 0.0,
                }
            }
        }
    }
    f32::from(u8::from(leaves))
}

/// True when the quad (0,1,2,3) of `face` is counter-clockwise seen from outside.
fn counter_clockwise(face: &Face) -> bool {
    face.across.cross(face.down).dot(face.normal) > 0
}

pub fn build_chunk(world: &World, chunk: IVec2) -> Vec<MeshData> {
    let averages = &blocks::atlas().averages;
    let mut meshes = Vec::new();
    let mut mesh = MeshData::default();
    for y in 0..HEIGHT {
        for z in chunk.y * CHUNK..(chunk.y + 1) * CHUNK {
            for x in chunk.x * CHUNK..(chunk.x + 1) * CHUNK {
                let cell = ivec3(x, y, z);
                let block = world.get(cell);
                if block == Block::Air {
                    continue;
                }
                let tint = 0.94 + (blocks::hash(x, y, z) % 9) as f32 * 0.015;
                for face in &FACES {
                    if world.solid(cell + face.normal) {
                        continue;
                    }
                    if mesh.vertices.len() + 4 > u16::MAX as usize {
                        meshes.push(std::mem::take(&mut mesh));
                    }
                    let tile = block.tile(face.normal);
                    let normal = face.normal.as_vec3();
                    let center = cell.as_vec3() + Vec3::splat(0.5) + normal * 0.5;
                    let start = mesh.vertices.len() as u16;
                    let mut ao = [0usize; 4];
                    for (i, &(u, v)) in CORNERS.iter().enumerate() {
                        let corner = cell + face.origin + face.across * u + face.down * v;
                        let point = corner.as_vec3();
                        ao[i] = corner_ao(world, cell, face, u * 2 - 1, v * 2 - 1);
                        let probe = point + normal * 0.02 + (center - point) * 0.06;
                        let leaf = if block == Block::Canopy {
                            sway(world, corner)
                        } else {
                            0.0
                        };
                        mesh.vertices.push(Vertex {
                            position: point.to_array(),
                            uv: blocks::uv(tile, u as f32, v as f32).to_array(),
                            normal: normal.to_array(),
                            base: averages[tile],
                            light: [AO_CURVE[ao[i]], sunlight(world, probe), leaf, tint],
                        });
                    }
                    // Split along the brighter diagonal so occlusion shades evenly.
                    let mut tris = if ao[0] + ao[2] >= ao[1] + ao[3] {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [1, 2, 3, 1, 3, 0]
                    };
                    if !counter_clockwise(face) {
                        tris.swap(1, 2);
                        tris.swap(4, 5);
                    }
                    mesh.indices.extend(tris.map(|i| start + i));
                }
            }
        }
    }
    if !mesh.indices.is_empty() {
        meshes.push(mesh);
    }
    meshes
}

/// Chunks whose meshes can change when `cell` changes: its own and touching
/// chunks (faces and occlusion) plus every chunk the cell can shade.
pub fn affected_chunks(cell: IVec3, grid: i32) -> Vec<IVec2> {
    let dir = sun();
    let mut chunks: Vec<IVec2> = Vec::new();
    let mut add = |point: Vec2| {
        for dz in [-1.0, 0.0, 1.0] {
            for dx in [-1.0, 0.0, 1.0] {
                let p = point + vec2(dx, dz);
                let chunk = ivec2(
                    (p.x.floor() as i32).div_euclid(CHUNK),
                    (p.y.floor() as i32).div_euclid(CHUNK),
                );
                if chunk.cmpge(IVec2::ZERO).all()
                    && chunk.cmplt(IVec2::splat(grid)).all()
                    && !chunks.contains(&chunk)
                {
                    chunks.push(chunk);
                }
            }
        }
    };
    let start = cell.as_vec3() + Vec3::splat(0.5);
    let mut t = 0.0;
    loop {
        let p = start - dir * t;
        add(vec2(p.x, p.z));
        if p.y < -1.0 {
            break;
        }
        t += 0.5;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> World {
        let mut world = World::generate();
        for y in 1..HEIGHT {
            for z in 0..crate::world::WIDTH {
                for x in 0..crate::world::WIDTH {
                    world.set(ivec3(x, y, z), Block::Air);
                }
            }
        }
        world
    }

    #[test]
    fn every_face_winds_counter_clockwise_after_fixing() {
        for face in &FACES {
            let p = |i: usize| {
                let (u, v) = CORNERS[i];
                (face.origin + face.across * u + face.down * v).as_vec3()
            };
            let mut tri = [0, 1, 2];
            if !counter_clockwise(face) {
                tri.swap(1, 2);
            }
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            assert!(n.dot(face.normal.as_vec3()) > 0.0);
        }
    }

    #[test]
    fn open_ground_is_lit_and_a_roof_casts_a_shadow() {
        let mut world = flat();
        let open = vec3(40.5, 1.02, 40.5);
        assert_eq!(sunlight(&world, open), 1.0);
        let shade = (open + sun() * 6.0).floor().as_ivec3();
        world.set(shade, Block::Slate);
        assert_eq!(sunlight(&world, open), 0.0);
        world.set(shade, Block::Canopy);
        let dappled = sunlight(&world, open);
        assert!(dappled > 0.0 && dappled < 1.0);
    }

    #[test]
    fn corners_against_a_wall_are_darker() {
        let mut world = flat();
        let floor = ivec3(40, 0, 40);
        let open = corner_ao(&world, floor, &FACES[0], 1, 1);
        world.set(ivec3(41, 1, 40), Block::Slate);
        let walled = corner_ao(&world, floor, &FACES[0], 1, 1);
        assert_eq!(open, 3);
        assert!(walled < open);
    }

    #[test]
    fn a_shadowing_edit_rebuilds_the_chunk_it_shades() {
        let cell = ivec3(40, 20, 40);
        let ground = cell.as_vec3() + Vec3::splat(0.5) - sun() * (19.5 / sun().y);
        let shaded = ivec2(
            (ground.x as i32).div_euclid(CHUNK),
            (ground.z as i32).div_euclid(CHUNK),
        );
        assert!(affected_chunks(cell, 12).contains(&shaded));
    }
}
