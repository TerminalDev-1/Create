use macroquad::prelude::*;

use crate::blocks::{Block, hash};

pub const WIDTH: i32 = 96;
pub const HEIGHT: i32 = 40;
const TREE_CLEARING: IVec2 = IVec2::new(48, 65);
const SPAWN: IVec2 = IVec2::new(50, 68);

pub struct World {
    blocks: Vec<Block>,
}

impl World {
    pub fn generate() -> Self {
        let mut world = Self {
            blocks: vec![Block::Air; (WIDTH * WIDTH * HEIGHT) as usize],
        };
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                let y_top = surface(x, z);
                for y in 0..=y_top {
                    let block = match y_top - y {
                        _ if y == 0 => Block::Basalt,
                        0 if y_top <= 9 => Block::Limestone,
                        0 => Block::Meadow,
                        1..=3 => Block::Clay,
                        _ => Block::Slate,
                    };
                    world.set(ivec3(x, y, z), block);
                }
            }
        }
        for z in (4..WIDTH - 4).step_by(5) {
            for x in (4..WIDTH - 4).step_by(5) {
                let x = x + (hash(x, 0, z) % 3) as i32 - 1;
                let z = z + (hash(x, 1, z) % 3) as i32 - 1;
                let y = surface(x, z);
                if y > 10
                    && (ivec2(x, z) - TREE_CLEARING).length_squared() > 48
                    && hash(x, 2, z) % 100 < 33
                {
                    world.grow_tree(ivec3(x, y + 1, z));
                }
            }
        }
        world
    }

    fn grow_tree(&mut self, root: IVec3) {
        let crown = 3 + (hash(root.x, 5, root.z) % 3) as i32;
        for dy in crown - 1..=crown + 2 {
            let radius: i32 = if dy > crown { 1 } else { 2 };
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    let cell = root + ivec3(dx, dy, dz);
                    if dx.abs() + dz.abs() <= radius + 1 && self.get(cell) == Block::Air {
                        self.set(cell, Block::Canopy);
                    }
                }
            }
        }
        for dy in 0..=crown {
            self.set(root + IVec3::Y * dy, Block::Amberwood);
        }
    }

    pub fn contains(cell: IVec3) -> bool {
        (0..WIDTH).contains(&cell.x)
            && (0..HEIGHT).contains(&cell.y)
            && (0..WIDTH).contains(&cell.z)
    }

    fn index(cell: IVec3) -> usize {
        ((cell.y * WIDTH + cell.z) * WIDTH + cell.x) as usize
    }

    pub fn get(&self, cell: IVec3) -> Block {
        if Self::contains(cell) {
            self.blocks[Self::index(cell)]
        } else {
            Block::Air
        }
    }

    pub fn set(&mut self, cell: IVec3, block: Block) {
        if Self::contains(cell) {
            self.blocks[Self::index(cell)] = block;
        }
    }

    pub fn solid(&self, cell: IVec3) -> bool {
        cell.y < 0
            || cell.x < 0
            || cell.x >= WIDTH
            || cell.z < 0
            || cell.z >= WIDTH
            || self.get(cell) != Block::Air
    }

    pub fn spawn(&self) -> Vec3 {
        let top = (0..HEIGHT)
            .rev()
            .find(|&y| self.solid(ivec3(SPAWN.x, y, SPAWN.y)));
        vec3(
            SPAWN.x as f32 + 0.5,
            top.map_or(0, |y| y + 1) as f32,
            SPAWN.y as f32 + 0.5,
        )
    }
}

fn surface(x: i32, z: i32) -> i32 {
    let x = x as f32;
    let z = z as f32;
    let basin = 5.0 * (-((x - 46.0).powi(2) / 390.0 + (z - 34.0).powi(2) / 260.0)).exp();
    let hill = 8.0 * (-((x - 48.0).powi(2) + (z - 67.0).powi(2)) / 380.0).exp();
    let waves = (x * 0.11).sin() * 2.7 + (z * 0.08).cos() * 2.7 + ((x + z) * 0.19).sin() * 1.2;
    (13.0 + waves + hill - basin).round().clamp(4.0, 29.0) as i32
}
