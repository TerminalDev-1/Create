use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use macroquad::prelude::*;

use crate::blocks::Block;
use crate::world::World;

const HEADER: &str = "CREATE! 1";
pub const PATH: &str = "saves/meadow.txt";

#[derive(Default)]
pub struct Edits(BTreeMap<(i32, i32, i32), Block>);

impl Edits {
    pub fn read(path: &Path, world: &mut World) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid Create! world file");
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(invalid());
        }
        let mut edits = Self::default();
        for line in lines {
            let mut numbers = line.split_whitespace().map(str::parse::<i32>);
            let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), Some(Ok(id)), None) = (
                numbers.next(),
                numbers.next(),
                numbers.next(),
                numbers.next(),
                numbers.next(),
            ) else {
                return Err(invalid());
            };
            let cell = ivec3(x, y, z);
            let block = u8::try_from(id)
                .ok()
                .and_then(Block::from_id)
                .ok_or_else(invalid)?;
            if !World::contains(cell) || y == 0 {
                return Err(invalid());
            }
            edits.record(cell, block);
        }
        for (&(x, y, z), &block) in &edits.0 {
            world.set(ivec3(x, y, z), block);
        }
        Ok(edits)
    }

    pub fn record(&mut self, cell: IVec3, block: Block) {
        self.0.insert((cell.x, cell.y, cell.z), block);
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("tmp");
        let mut text = format!("{HEADER}\n");
        for (&(x, y, z), &block) in &self.0 {
            use std::fmt::Write as _;
            writeln!(text, "{x} {y} {z} {}", block as u8).unwrap();
        }
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads_placement_and_removal() {
        let path = std::env::temp_dir().join(format!("create-test-{}.txt", std::process::id()));
        let mut edits = Edits::default();
        let added = ivec3(10, 38, 10);
        let removed = ivec3(10, 1, 10);
        edits.record(added, Block::Terracotta);
        edits.write(&path).unwrap();
        edits.record(removed, Block::Air);
        edits.write(&path).unwrap();
        let mut world = World::generate();
        Edits::read(&path, &mut world).unwrap();
        assert_eq!(world.get(added), Block::Terracotta);
        assert_eq!(world.get(removed), Block::Air);
        fs::remove_file(path).unwrap();
    }
}
