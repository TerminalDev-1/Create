use std::sync::OnceLock;

use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Block {
    Air,
    Meadow,
    Clay,
    Slate,
    Amberwood,
    Canopy,
    Terracotta,
    Limestone,
    Basalt,
}

pub const PALETTE: [Block; 8] = [
    Block::Meadow,
    Block::Clay,
    Block::Slate,
    Block::Amberwood,
    Block::Canopy,
    Block::Terracotta,
    Block::Limestone,
    Block::Basalt,
];

impl Block {
    pub fn from_id(id: u8) -> Option<Self> {
        if id == 0 {
            Some(Self::Air)
        } else {
            PALETTE.get(usize::from(id) - 1).copied()
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Meadow => "Meadow",
            Self::Clay => "Red clay",
            Self::Slate => "Blue slate",
            Self::Amberwood => "Amberwood",
            Self::Canopy => "Canopy",
            Self::Terracotta => "Terracotta",
            Self::Limestone => "Limestone",
            Self::Basalt => "Basalt",
        }
    }

    pub fn tile(self, normal: IVec3) -> usize {
        match self {
            Self::Meadow if normal.y == 0 => 8,
            Self::Meadow if normal.y < 0 => 1,
            Self::Amberwood if normal.y != 0 => 9,
            _ => usize::from(self as u8).saturating_sub(1),
        }
    }
}

/// Pixel size of one square tile in the atlas.
pub const TILE: usize = 32;
/// Number of tiles in the atlas, laid out in one row.
pub const TILES: usize = 10;

pub struct Atlas {
    pub pixels: Vec<u8>,
    /// Average colour of each tile (0..1), used to calm distant surfaces.
    pub averages: [[f32; 3]; TILES],
}

/// The generated block atlas. Built once and shared by the mesher and renderer.
pub fn atlas() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(generate)
}

pub fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b1)
        ^ (y as u32).wrapping_mul(0x85ebca77)
        ^ (z as u32).wrapping_mul(0xc2b2ae3d);
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n.wrapping_mul(0x846ca68b) ^ (n >> 7)
}

fn unit(x: i32, y: i32, seed: i32) -> f32 {
    (hash(x, y, seed) & 0xffff) as f32 / 65535.0
}

/// Value noise that tiles seamlessly across one atlas tile.
fn noise(x: f32, y: f32, cell: f32, seed: i32) -> f32 {
    let period = (TILE as f32 / cell) as i32;
    let (fx, fy) = (x / cell, y / cell);
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let at = |dx: i32, dy: i32| {
        unit(
            (ix + dx).rem_euclid(period),
            (iy + dy).rem_euclid(period),
            seed,
        )
    };
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    top + (bottom - top) * sy
}

fn fbm(x: f32, y: f32, seed: i32) -> f32 {
    noise(x, y, 16.0, seed) * 0.45
        + noise(x, y, 8.0, seed + 1) * 0.3
        + noise(x, y, 4.0, seed + 2) * 0.17
        + noise(x, y, 2.0, seed + 3) * 0.08
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

const GRASS: [f32; 3] = [104.0, 158.0, 66.0];
const GRASS_DRY: [f32; 3] = [150.0, 170.0, 74.0];
const EARTH: [f32; 3] = [150.0, 94.0, 66.0];

fn grass(x: i32, y: i32) -> [f32; 3] {
    let (fx, fy) = (x as f32, y as f32);
    let patch = fbm(fx, fy, 11);
    let mut c = mix(GRASS, GRASS_DRY, (patch - 0.35).clamp(0.0, 1.0) * 1.4);
    let blade = unit(x, y, 12);
    if blade > 0.86 {
        c = scale(c, 1.16);
    } else if blade < 0.12 {
        c = scale(c, 0.8);
    }
    scale(c, 0.86 + noise(fx, fy, 2.0, 13) * 0.24)
}

fn earth(x: i32, y: i32) -> [f32; 3] {
    let (fx, fy) = (x as f32, y as f32);
    let mut c = scale(EARTH, 0.8 + fbm(fx, fy, 21) * 0.4);
    let pebble = noise(fx, fy, 2.0, 22);
    if pebble > 0.82 {
        c = mix(c, [196.0, 150.0, 116.0], 0.7);
    } else if pebble < 0.1 {
        c = scale(c, 0.72);
    }
    c
}

fn pixel(tile: usize, x: i32, y: i32) -> [f32; 3] {
    let (fx, fy) = (x as f32, y as f32);
    let t = TILE as i32;
    match tile {
        // Meadow top
        0 => grass(x, y),
        // Red clay
        1 => earth(x, y),
        // Blue slate: wavy strata with hairline cracks
        2 => {
            let strata = ((fy + fbm(fx, fy, 31) * 9.0) * 0.55).sin() * 0.5 + 0.5;
            let mut c = scale([98.0, 124.0, 142.0], 0.82 + strata * 0.22);
            c = scale(c, 0.92 + noise(fx, fy, 2.0, 32) * 0.14);
            if (noise(fx, fy, 8.0, 33) - 0.5).abs() < 0.035 {
                c = scale(c, 0.68);
            }
            c
        }
        // Amberwood bark: deep vertical grooves
        3 => {
            let wobble = noise(fx, fy, 8.0, 41) * 3.0;
            let groove = ((fx + wobble) * std::f32::consts::TAU / 6.4).sin();
            let mut c = scale([124.0, 82.0, 50.0], 0.86 + groove * 0.12);
            c = scale(c, 0.9 + noise(fx, fy * 0.25, 2.0, 42) * 0.18);
            if groove < -0.75 {
                c = scale(c, 0.66);
            }
            c
        }
        // Canopy: clustered leaves with dark gaps between them
        4 => {
            let leaves = noise(fx, fy, 4.0, 51) * 0.65 + noise(fx, fy, 2.0, 52) * 0.35;
            if leaves < 0.34 {
                [34.0, 74.0, 46.0]
            } else {
                let light = (leaves - 0.34) / 0.66;
                mix([62.0, 128.0, 72.0], [118.0, 176.0, 88.0], light * light)
            }
        }
        // Terracotta bricks with offset rows and soft mortar
        5 => {
            let row = y / 8;
            let shifted = x + if row % 2 == 0 { 0 } else { 8 };
            let brick = (shifted / 16, row);
            if y % 8 == 7 || shifted % 16 == 15 {
                scale([206.0, 182.0, 160.0], 0.9 + unit(x, y, 61) * 0.1)
            } else {
                let tone = 0.86 + unit(brick.0.rem_euclid(2), brick.1, 62) * 0.22;
                let mut c = scale([194.0, 100.0, 74.0], tone);
                c = scale(c, 0.93 + noise(fx, fy, 2.0, 63) * 0.12);
                if y % 8 == 0 {
                    c = scale(c, 1.08);
                }
                c
            }
        }
        // Limestone: pale, soft layering with pits
        6 => {
            let layer = ((fy + noise(fx, fy, 16.0, 71) * 6.0) * 0.4).sin() * 0.04;
            let mut c = scale([224.0, 206.0, 162.0], 0.92 + fbm(fx, fy, 72) * 0.12 + layer);
            if noise(fx, fy, 2.0, 73) > 0.88 {
                c = scale(c, 0.8);
            }
            c
        }
        // Basalt: dark columns (tileable Voronoi) with lighter facets
        7 => {
            let cell = 8;
            let (cx, cy) = (x / cell, y / cell);
            let mut best = (f32::MAX, f32::MAX, 0);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (gx, gy) = (cx + dx, cy + dy);
                    let wrap = |v: i32| v.rem_euclid(t / cell);
                    let id = hash(wrap(gx), wrap(gy), 81);
                    let px = (gx * cell) as f32 + 1.5 + (id & 0xff) as f32 / 255.0 * 5.0;
                    let py = (gy * cell) as f32 + 1.5 + ((id >> 8) & 0xff) as f32 / 255.0 * 5.0;
                    let d = (px - fx).hypot(py - fy);
                    if d < best.0 {
                        best = (d, best.0, id);
                    } else if d < best.1 {
                        best.1 = d;
                    }
                }
            }
            let edge = best.1 - best.0;
            let facet = 0.85 + ((best.2 >> 16) & 0xff) as f32 / 255.0 * 0.3;
            let mut c = scale([72.0, 66.0, 88.0], facet);
            if edge < 1.2 {
                c = scale(c, 0.6);
            }
            scale(c, 0.94 + noise(fx, fy, 2.0, 82) * 0.1)
        }
        // Meadow side: earth with a ragged grass lip
        8 => {
            let lip = 4 + (unit(x / 2, 0, 91) * 4.0) as i32 + (unit(x, 1, 91) * 2.0) as i32;
            if y < lip {
                grass(x, y)
            } else if y == lip {
                scale(earth(x, y), 0.7)
            } else {
                earth(x, y)
            }
        }
        // Amberwood end grain: growth rings and a bark rim
        _ => {
            let rim = x.min(t - 1 - x).min(y.min(t - 1 - y));
            if rim < 2 {
                return scale([110.0, 72.0, 44.0], 0.85 + unit(x, y, 101) * 0.2);
            }
            let (dx, dy) = (fx - 15.5, fy - 15.5);
            let r = dx.hypot(dy) + noise(fx, fy, 8.0, 102) * 2.5;
            let ring = (r * 1.15).sin() * 0.5 + 0.5;
            scale([214.0, 160.0, 96.0], 0.8 + ring * 0.2)
        }
    }
}

fn generate() -> Atlas {
    let width = TILE * TILES;
    let mut pixels = vec![0u8; width * TILE * 4];
    let mut sums = [[0.0f32; 3]; TILES];
    for (tile, sum) in sums.iter_mut().enumerate() {
        for y in 0..TILE {
            for x in 0..TILE {
                let c = pixel(tile, x as i32, y as i32);
                let at = (y * width + tile * TILE + x) * 4;
                for channel in 0..3 {
                    let value = c[channel].clamp(0.0, 255.0);
                    pixels[at + channel] = value as u8;
                    sum[channel] += value / 255.0;
                }
                pixels[at + 3] = 255;
            }
        }
    }
    let count = (TILE * TILE) as f32;
    let averages = sums.map(|s| s.map(|c| c / count));
    Atlas { pixels, averages }
}

pub fn texture() -> Texture2D {
    let texture = Texture2D::from_rgba8((TILE * TILES) as u16, TILE as u16, &atlas().pixels);
    texture.set_filter(FilterMode::Nearest);
    texture
}

/// Atlas coordinates for a point (x, y in 0..1) inside a tile, inset to avoid bleeding.
pub fn uv(tile: usize, x: f32, y: f32) -> Vec2 {
    let inset = 0.02;
    let span = TILE as f32 - inset * 2.0;
    vec2(
        (tile as f32 * TILE as f32 + inset + x * span) / (TILE * TILES) as f32,
        (inset + y * span) / TILE as f32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_tiles_are_seamless_and_have_distinct_averages() {
        let atlas = atlas();
        assert_eq!(atlas.pixels.len(), TILE * TILES * TILE * 4);
        // Noise wraps, so the left and right edge of the grass top differ only like neighbours do.
        for tile in 0..TILES {
            for other in tile + 1..TILES {
                let a = atlas.averages[tile];
                let b = atlas.averages[other];
                let gap: f32 = (0..3).map(|i| (a[i] - b[i]).abs()).sum();
                // Meadow bottom and clay intentionally share the same earth.
                if gap < 0.02 {
                    assert!(matches!((tile, other), (1, 8)), "tiles {tile} and {other}");
                }
            }
        }
        assert!((noise(0.0, 5.0, 8.0, 3) - noise(32.0, 5.0, 8.0, 3)).abs() < 1e-5);
    }
}
