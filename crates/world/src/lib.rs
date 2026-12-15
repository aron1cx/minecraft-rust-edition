//! World/chunk storage and lifecycle contracts.

use std::collections::BTreeMap;
use std::fmt;

pub use core::ChunkPos;
use voxel::{BlockId, ChunkBlocks, VoxelError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldError {
    ChunkNotLoaded(ChunkPos),
    ChunkAlreadyLoaded(ChunkPos),
    Voxel(VoxelError),
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkNotLoaded(pos) => write!(f, "chunk not loaded: ({}, {})", pos.x, pos.z),
            Self::ChunkAlreadyLoaded(pos) => {
                write!(f, "chunk already loaded: ({}, {})", pos.x, pos.z)
            }
            Self::Voxel(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for WorldError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Voxel(err) => Some(err),
            _ => None,
        }
    }
}

impl From<VoxelError> for WorldError {
    fn from(value: VoxelError) -> Self {
        Self::Voxel(value)
    }
}

/// Minimal in-memory world store (authoritative CPU data; no rendering state).
#[derive(Debug, Default)]
pub struct World {
    chunks: BTreeMap<(i32, i32), ChunkBlocks>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_chunk(&mut self, pos: ChunkPos) -> Result<(), WorldError> {
        if self.chunks.contains_key(&(pos.x, pos.z)) {
            return Err(WorldError::ChunkAlreadyLoaded(pos));
        }
        self.chunks.insert((pos.x, pos.z), ChunkBlocks::new());
        Ok(())
    }

    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&(pos.x, pos.z))
    }

    pub fn unload_chunk(&mut self, pos: ChunkPos) -> Result<(), WorldError> {
        self.chunks
            .remove(&(pos.x, pos.z))
            .map(|_| ())
            .ok_or(WorldError::ChunkNotLoaded(pos))
    }

    pub fn get_block(&self, pos: ChunkPos, x: i32, y: i32, z: i32) -> Result<BlockId, WorldError> {
        let chunk = self
            .chunks
            .get(&(pos.x, pos.z))
            .ok_or(WorldError::ChunkNotLoaded(pos))?;
        Ok(chunk.get(x, y, z)?)
    }

    pub fn set_block(
        &mut self,
        pos: ChunkPos,
        x: i32,
        y: i32,
        z: i32,
        block: BlockId,
    ) -> Result<(), WorldError> {
        let chunk = self
            .chunks
            .get_mut(&(pos.x, pos.z))
            .ok_or(WorldError::ChunkNotLoaded(pos))?;
        chunk.set(x, y, z, block)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_set_get_unload_round_trip() {
        let mut world = World::new();
        let pos = ChunkPos { x: 4, z: -3 };
        world.load_chunk(pos).unwrap();
        assert!(world.is_loaded(pos));
        world.set_block(pos, 1, 64, 2, BlockId(7)).unwrap();
        assert_eq!(world.get_block(pos, 1, 64, 2).unwrap(), BlockId(7));
        world.unload_chunk(pos).unwrap();
        assert!(!world.is_loaded(pos));
    }

    #[test]
    fn missing_chunk_is_error() {
        let world = World::new();
        let pos = ChunkPos { x: 0, z: 0 };
        assert_eq!(
            world.get_block(pos, 0, 0, 0),
            Err(WorldError::ChunkNotLoaded(pos))
        );
    }

    #[test]
    fn duplicate_load_is_error() {
        let mut world = World::new();
        let pos = ChunkPos { x: 1, z: 1 };
        world.load_chunk(pos).unwrap();
        assert_eq!(
            world.load_chunk(pos),
            Err(WorldError::ChunkAlreadyLoaded(pos))
        );
    }
}
