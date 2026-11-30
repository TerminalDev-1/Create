//! Screen-space interface: hotbar with 3D block icons, crosshair, notices
//! and the pause panel.

use macroquad::prelude::*;

use crate::blocks::{self, Block, PALETTE};

const INK: Color = Color::new(0.055, 0.10, 0.10, 0.89);
const CREAM: Color = Color::new(1.0, 0.95, 0.81, 1.0);
const MUTED: Color = Color::new(0.76, 0.83, 0.76, 1.0);
const SLOT: Color = Color::new(0.11, 0.15, 0.16, 0.86);
const SLOT_ACTIVE: Color = Color::new(0.24, 0.30, 0.27, 0.95);
const BEVEL_LIGHT: Color = Color::new(1.0, 1.0, 1.0, 0.13);
const BEVEL_DARK: Color = Color::new(0.0, 0.0, 0.0, 0.42);

/// How long the selected block's name stays up after switching.
const LABEL_HOLD: f64 = 1.6;
const LABEL_FADE: f64 = 0.45;

pub struct Hud {
    shown: usize,
    changed_at: f64,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            shown: 0,
            changed_at: f64::NEG_INFINITY,
        }
    }
}

impl Hud {
    pub fn draw(&mut self, atlas: &Texture2D, selected: usize, paused: bool, notice: &str) {
        let now = get_time();
        if selected != self.shown {
            self.shown = selected;
            self.changed_at = now;
        }
        let w = screen_width();
        let h = screen_height();
        if !notice.is_empty() {
            let width = measure_text(notice, None, 21, 1.0).width;
            draw_rectangle((w - width) * 0.5 - 10., 26., width + 20., 29., INK);
            draw_text(notice, (w - width) * 0.5, 47., 21., CREAM);
        }
        if paused {
            pause_overlay(w, h);
            return;
        }
        self.hotbar(atlas, selected, now, w, h);
        crosshair(w, h);
        draw_rectangle(17., 17., 103., 24., INK);
        draw_text("Esc  Controls", 25., 33., 16., CREAM);
    }

    fn hotbar(&self, atlas: &Texture2D, selected: usize, now: f64, w: f32, h: f32) {
        let size = (w / 15.0).clamp(38., 58.).floor();
        let gap = 4.0;
        let pad = 6.0;
        let count = PALETTE.len() as f32;
        let width = count * size + (count - 1.0) * gap;
        let left = ((w - width) * 0.5).floor();
        let top = (h - size - 22.).floor();

        // Panel behind the slots.
        draw_rectangle(
            left - pad,
            top - pad,
            width + pad * 2.,
            size + pad * 2.,
            INK,
        );
        draw_rectangle(left - pad, top - pad, width + pad * 2., 2., BEVEL_LIGHT);
        draw_rectangle(
            left - pad,
            top + size + pad - 2.,
            width + pad * 2.,
            2.,
            BEVEL_DARK,
        );

        let since = (now - self.changed_at) as f32;
        let pop = 1.0 + 0.14 * (1.0 - (since / 0.18).clamp(0.0, 1.0)).powi(2);

        for (i, &block) in PALETTE.iter().enumerate() {
            let x = left + i as f32 * (size + gap);
            let active = i == selected;
            draw_rectangle(x, top, size, size, if active { SLOT_ACTIVE } else { SLOT });
            // Inset bevel: light top-left, dark bottom-right.
            draw_rectangle(x, top, size, 2., BEVEL_DARK);
            draw_rectangle(x, top, 2., size, BEVEL_DARK);
            draw_rectangle(x, top + size - 2., size, 2., BEVEL_LIGHT);
            draw_rectangle(x + size - 2., top, 2., size, BEVEL_LIGHT);

            let scale = if active { 0.62 * pop } else { 0.56 };
            block_icon(
                atlas,
                block,
                vec2(x + size * 0.5, top + size * 0.53),
                size * scale,
            );

            let number = (i + 1).to_string();
            draw_text(
                &number,
                x + 5.,
                top + 14.,
                16.,
                if active { CREAM } else { MUTED },
            );

            if active {
                let t = 3.0;
                let (fx, fy, fs) = (x - t - 1., top - t - 1., size + (t + 1.) * 2.);
                draw_rectangle_lines(fx - 1., fy - 1., fs + 2., fs + 2., 2., INK);
                draw_rectangle_lines(fx, fy, fs, fs, t * 2., CREAM);
                // Corner studs make the frame read as chunky and blocky.
                for (cx, cy) in [
                    (fx, fy),
                    (fx + fs - 6., fy),
                    (fx, fy + fs - 6.),
                    (fx + fs - 6., fy + fs - 6.),
                ] {
                    draw_rectangle(cx, cy, 6., 6., WHITE);
                }
            }
        }

        // Selected block name, fading out after a moment.
        let fade = if since < LABEL_HOLD as f32 {
            1.0
        } else {
            1.0 - ((since - LABEL_HOLD as f32) / LABEL_FADE as f32).clamp(0.0, 1.0)
        };
        if fade > 0.0 {
            let label = PALETTE[selected].name();
            let label_w = measure_text(label, None, 22, 1.0).width;
            let lx = ((w - label_w) * 0.5).floor();
            let ly = top - pad - 16.;
            let mut ink = INK;
            ink.a *= fade;
            let mut text = CREAM;
            text.a = fade;
            draw_rectangle(lx - 10., ly - 20., label_w + 20., 27., ink);
            draw_text(
                label,
                lx + 1.,
                ly + 1.,
                22.,
                Color::new(0., 0., 0., 0.5 * fade),
            );
            draw_text(label, lx, ly, 22., text);
        }
    }
}

/// An isometric cube using the block's real top and side textures.
fn block_icon(atlas: &Texture2D, block: Block, center: Vec2, size: f32) {
    let half = size * 0.5;
    let rise = half * 0.5774;
    let edge = size * 0.6;
    let lift = (rise * 2.0 + edge) * 0.5;
    let north = center + vec2(0.0, -lift);
    let east = north + vec2(half, rise);
    let south = north + vec2(0.0, rise * 2.0);
    let west = north + vec2(-half, rise);
    let down = vec2(0.0, edge);

    let quad = |corners: [Vec2; 4], tile: usize, shade: f32| {
        let color = Color::new(shade, shade, shade, 1.0);
        let uvs = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
        let vertices = corners
            .iter()
            .zip(uvs)
            .map(|(p, (u, v))| Vertex::new2(p.extend(0.0), blocks::uv(tile, u, v), color))
            .collect();
        draw_mesh(&Mesh {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(atlas.clone()),
        });
    };
    quad([north, east, south, west], block.tile(IVec3::Y), 1.0);
    quad(
        [west, south, south + down, west + down],
        block.tile(IVec3::Z),
        0.8,
    );
    quad(
        [south, east, east + down, south + down],
        block.tile(IVec3::X),
        0.6,
    );
}

fn crosshair(w: f32, h: f32) {
    for (dx, dy, rw, rh) in [(-7., -1., 14., 2.), (-1., -7., 2., 14.)] {
        let x = (w * 0.5 + dx).floor();
        let y = (h * 0.5 + dy).floor();
        draw_rectangle(x - 1., y - 1., rw + 2., rh + 2., INK);
        draw_rectangle(x, y, rw, rh, WHITE);
    }
}

fn pause_overlay(w: f32, h: f32) {
    draw_rectangle(0., 0., w, h, Color::new(0.04, 0.09, 0.12, 0.23));
    let width = (w - 24.).clamp(260., 360.);
    let x = (w - width) * 0.5;
    let y = (h - 282.) * 0.5;
    draw_rectangle(x, y, width, 282., INK);
    draw_rectangle(x, y, width, 3., CREAM);
    draw_text("Create!", x + 22., y + 52., 42., CREAM);
    for (row, (action, input)) in [
        ("Move", "WASD / Arrows"),
        ("Look", "Mouse"),
        ("Jump / Sprint", "Space / Shift"),
        ("Remove / Place", "Left / Right click"),
        ("Select material", "1-8 / Scroll"),
        ("Reset / Fullscreen", "R / F11"),
    ]
    .into_iter()
    .enumerate()
    {
        let baseline = y + 82. + 23. * row as f32;
        let input_width = measure_text(input, None, 16, 1.0).width;
        draw_text(action, x + 22., baseline, 16., WHITE);
        draw_text(input, x + width - 22. - input_width, baseline, 16., MUTED);
    }
    draw_rectangle(x + 22., y + 224., width - 44., 36., CREAM);
    let text = "Click or press Enter to play";
    let text_width = measure_text(text, None, 18, 1.0).width;
    draw_text(text, x + (width - text_width) * 0.5, y + 247., 18., INK);
}
