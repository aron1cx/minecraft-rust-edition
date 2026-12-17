//! World/chunk storage and lifecycle contracts.

pub mod worldgen;

use std::collections::BTreeMap;
use std::fmt;

pub use core::ChunkPos;
use voxel::{
    BlockId, ChunkBlocks, ChunkNeighbors, Mesh, VoxelError, mesh_chunk_greedy, mesh_chunk_naive,
};
pub use worldgen::{Biome, WorldGenConfig, WorldGenerator};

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

#[derive(Debug, Clone, PartialEq)]
struct MeshCacheEntry {
    key: MeshCacheKey,
    mesh: Mesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeshCacheKey {
    chunk_version: u64,
    neg_x: u64,
    pos_x: u64,
    neg_z: u64,
    pos_z: u64,
    greedy: bool,
}

/// Minimal in-memory world store (authoritative CPU data; no rendering state).
#[derive(Debug, Default)]
pub struct World {
    chunks: BTreeMap<(i32, i32), ChunkBlocks>,
    mesh_cache: BTreeMap<(i32, i32), MeshCacheEntry>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_chunk(&mut self, pos: ChunkPos) -> Result<(), WorldError> {
        self.insert_chunk(pos, ChunkBlocks::new())
    }

    pub fn insert_chunk(&mut self, pos: ChunkPos, chunk: ChunkBlocks) -> Result<(), WorldError> {
        if self.chunks.contains_key(&(pos.x, pos.z)) {
            return Err(WorldError::ChunkAlreadyLoaded(pos));
        }
        self.chunks.insert((pos.x, pos.z), chunk);
        Ok(())
    }

    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&(pos.x, pos.z))
    }

    pub fn unload_chunk(&mut self, pos: ChunkPos) -> Result<(), WorldError> {
        self.chunks
            .remove(&(pos.x, pos.z))
            .map(|_| ())
            .ok_or(WorldError::ChunkNotLoaded(pos))?;
        self.mesh_cache.remove(&(pos.x, pos.z));
        Ok(())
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
        self.mesh_cache.remove(&(pos.x, pos.z));
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            self.mesh_cache.remove(&(pos.x + dx, pos.z + dz));
        }
        Ok(())
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&ChunkBlocks> {
        self.chunks.get(&(pos.x, pos.z))
    }

    fn neighbor_version(&self, x: i32, z: i32) -> u64 {
        self.chunks
            .get(&(x, z))
            .map(|c| c.content_version())
            .unwrap_or(0)
    }

    pub fn mesh_chunk(&mut self, pos: ChunkPos, greedy: bool) -> Result<Mesh, WorldError> {
        let chunk = self
            .chunks
            .get(&(pos.x, pos.z))
            .ok_or(WorldError::ChunkNotLoaded(pos))?;
        let key = MeshCacheKey {
            chunk_version: chunk.content_version(),
            neg_x: self.neighbor_version(pos.x - 1, pos.z),
            pos_x: self.neighbor_version(pos.x + 1, pos.z),
            neg_z: self.neighbor_version(pos.x, pos.z - 1),
            pos_z: self.neighbor_version(pos.x, pos.z + 1),
            greedy,
        };
        if let Some(entry) = self.mesh_cache.get(&(pos.x, pos.z))
            && entry.key == key
        {
            return Ok(entry.mesh.clone());
        }
        let neighbors = ChunkNeighbors {
            neg_x: self.chunks.get(&(pos.x - 1, pos.z)),
            pos_x: self.chunks.get(&(pos.x + 1, pos.z)),
            neg_z: self.chunks.get(&(pos.x, pos.z - 1)),
            pos_z: self.chunks.get(&(pos.x, pos.z + 1)),
        };
        let chunk = self.chunks.get(&(pos.x, pos.z)).unwrap();
        let mesh = if greedy {
            mesh_chunk_greedy(chunk, &neighbors)
        } else {
            mesh_chunk_naive(chunk, &neighbors)
        };
        self.mesh_cache.insert(
            (pos.x, pos.z),
            MeshCacheEntry {
                key,
                mesh: mesh.clone(),
            },
        );
        Ok(mesh)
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

    #[test]
    fn mesh_is_deterministic_across_runs() {
        let mut world = World::new();
        let pos = ChunkPos { x: 0, z: 0 };
        world.load_chunk(pos).unwrap();
        world.set_block(pos, 1, 1, 1, BlockId(1)).unwrap();
        world.set_block(pos, 2, 1, 1, BlockId(1)).unwrap();
        let a = world.mesh_chunk(pos, false).unwrap();
        let mut world2 = World::new();
        world2.load_chunk(pos).unwrap();
        world2.set_block(pos, 1, 1, 1, BlockId(1)).unwrap();
        world2.set_block(pos, 2, 1, 1, BlockId(1)).unwrap();
        let b = world2.mesh_chunk(pos, false).unwrap();
        assert_eq!(a.vertex_bytes(), b.vertex_bytes());
        assert_eq!(a.index_bytes(), b.index_bytes());
    }

    #[test]
    fn mesh_cache_invalidated_on_neighbor_border_change() {
        let mut world = World::new();
        let a = ChunkPos { x: 0, z: 0 };
        let b = ChunkPos { x: -1, z: 0 };
        world.load_chunk(a).unwrap();
        world.load_chunk(b).unwrap();
        world.set_block(a, 0, 1, 1, BlockId(1)).unwrap();
        let m1 = world.mesh_chunk(a, false).unwrap();
        world.set_block(b, 15, 1, 1, BlockId(2)).unwrap();
        let m2 = world.mesh_chunk(a, false).unwrap();
        assert_ne!(m1.indices.len(), m2.indices.len());
        assert_eq!(m2.indices.len(), m1.indices.len() - 6);
    }
}
