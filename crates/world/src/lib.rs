//! World/chunk storage and lifecycle contracts.

pub mod lighting;
pub mod persistence;
pub mod streaming;
pub mod worldgen;

use std::collections::BTreeMap;
use std::fmt;

pub use core::ChunkPos;
pub use lighting::{ChunkLight, MAX_LIGHT, compute_light};
pub use persistence::{
    CHUNK_FILE_MAGIC, CHUNK_FILE_VERSION, ChunkRecord, PersistenceError, chunk_path, load_chunk,
    load_chunk_into_world, save_chunk_atomic, save_dirty_chunks,
};
pub use streaming::{
    ChunkDistanceTier, ChunkLoadRequest, ChunkWorkQueue, StreamConfig, plan_streaming,
};
use voxel::{
    BlockId, ChunkBlocks, ChunkLightView, ChunkNeighbors, Mesh, VoxelError, mesh_chunk_greedy_lit,
    mesh_chunk_naive_lit,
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

/// Chunk lifecycle state (authoritative server-side scheduling state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkState {
    Unloaded,
    Queued,
    Generating,
    Generated,
    Meshed,
    Unloadable,
}

/// Minimal in-memory world store (authoritative CPU data; no rendering state).
#[derive(Debug, Default)]
pub struct World {
    chunks: BTreeMap<(i32, i32), ChunkBlocks>,
    mesh_cache: BTreeMap<(i32, i32), MeshCacheEntry>,
    states: BTreeMap<(i32, i32), ChunkState>,
    dirty: BTreeMap<(i32, i32), bool>,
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
        self.states.insert((pos.x, pos.z), ChunkState::Generated);
        self.dirty.entry((pos.x, pos.z)).or_insert(false);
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
        self.states.insert((pos.x, pos.z), ChunkState::Unloaded);
        self.dirty.remove(&(pos.x, pos.z));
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
        self.dirty.insert((pos.x, pos.z), true);
        self.states.insert((pos.x, pos.z), ChunkState::Generated);
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            self.mesh_cache.remove(&(pos.x + dx, pos.z + dz));
        }
        Ok(())
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&ChunkBlocks> {
        self.chunks.get(&(pos.x, pos.z))
    }

    pub fn chunk_state(&self, pos: ChunkPos) -> ChunkState {
        self.states
            .get(&(pos.x, pos.z))
            .copied()
            .unwrap_or(ChunkState::Unloaded)
    }

    pub fn set_chunk_state(&mut self, pos: ChunkPos, state: ChunkState) {
        self.states.insert((pos.x, pos.z), state);
    }

    pub fn is_dirty(&self, pos: ChunkPos) -> bool {
        self.dirty.get(&(pos.x, pos.z)).copied().unwrap_or(false)
    }

    pub fn mark_clean(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&(pos.x, pos.z)) {
            self.dirty.insert((pos.x, pos.z), false);
        }
    }

    pub fn dirty_chunks(&self) -> Vec<ChunkPos> {
        self.dirty
            .iter()
            .filter_map(|((x, z), dirty)| {
                if *dirty {
                    Some(ChunkPos { x: *x, z: *z })
                } else {
                    None
                }
            })
            .collect()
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
        let light = compute_light(chunk);
        let light_view = ChunkLightView {
            sky: &light.sky,
            block: &light.block,
        };
        let mesh = if greedy {
            mesh_chunk_greedy_lit(chunk, &neighbors, Some(light_view))
        } else {
            mesh_chunk_naive_lit(chunk, &neighbors, Some(light_view))
        };
        self.mesh_cache.insert(
            (pos.x, pos.z),
            MeshCacheEntry {
                key,
                mesh: mesh.clone(),
            },
        );
        self.states.insert((pos.x, pos.z), ChunkState::Meshed);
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

    #[test]
    fn chunk_lifecycle_and_dirty_tracking() {
        let mut world = World::new();
        let pos = ChunkPos { x: 2, z: 5 };
        assert_eq!(world.chunk_state(pos), ChunkState::Unloaded);
        world.set_chunk_state(pos, ChunkState::Queued);
        assert_eq!(world.chunk_state(pos), ChunkState::Queued);
        world.load_chunk(pos).unwrap();
        assert_eq!(world.chunk_state(pos), ChunkState::Generated);
        assert!(!world.is_dirty(pos));
        world.set_block(pos, 0, 0, 0, BlockId(1)).unwrap();
        assert!(world.is_dirty(pos));
        let _ = world.mesh_chunk(pos, false).unwrap();
        assert_eq!(world.chunk_state(pos), ChunkState::Meshed);
        world.mark_clean(pos);
        assert!(!world.is_dirty(pos));
    }
}
