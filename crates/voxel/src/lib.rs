//! Voxel data structures and meshing contracts.

pub mod behavior;
pub mod items;
pub mod mesh;
pub mod registry;
pub mod serialization;
pub mod state;

pub use behavior::{BehaviorError, BehaviorRegistry, BlockBehavior, HarvestTool};
pub use items::{ItemId, ItemRegistry};
pub use mesh::{Mesh, Vertex, unit_cube};
pub use registry::{BlockDefinition, BlockRegistry, REGISTRY_VERSION_1_21_1, RegistryError};
pub use serialization::{SerializationError, VersionedRegistry, VersionedState};
pub use state::{BlockState, PropertyDefinition, StateError, StateId, StateRegistry};

use std::fmt;

/// Stable block type identifier for the pinned reference version.
/// `0` is reserved for air.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BlockId(pub u16);

impl BlockId {
    pub const AIR: Self = Self(0);

    pub const fn is_air(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "block:{}", self.0)
    }
}

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_DEPTH: usize = 16;
/// Overworld vertical size for Minecraft Java Edition 1.21.1 (Y -64..320).
pub const CHUNK_HEIGHT: usize = 384;
pub const SECTION_HEIGHT: usize = 16;
pub const SECTIONS_PER_CHUNK: usize = CHUNK_HEIGHT / SECTION_HEIGHT;
pub const SECTION_VOLUME: usize = CHUNK_WIDTH * CHUNK_DEPTH * SECTION_HEIGHT;
pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_DEPTH * CHUNK_HEIGHT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoxelError {
    OutOfBounds { x: i32, y: i32, z: i32 },
}

impl fmt::Display for VoxelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { x, y, z } => {
                write!(f, "block coordinate out of chunk bounds: ({x}, {y}, {z})")
            }
        }
    }
}

impl std::error::Error for VoxelError {}

/// Flat chunk block storage (correctness baseline; compact palettes come later).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkBlocks {
    blocks: Box<[BlockId; CHUNK_VOLUME]>,
}

impl Default for ChunkBlocks {
    fn default() -> Self {
        Self {
            blocks: Box::new([BlockId::AIR; CHUNK_VOLUME]),
        }
    }
}

impl ChunkBlocks {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Result<BlockId, VoxelError> {
        let index = index(x, y, z)?;
        Ok(self.blocks[index])
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: BlockId) -> Result<(), VoxelError> {
        let index = index(x, y, z)?;
        self.blocks[index] = block;
        Ok(())
    }
}

fn index(x: i32, y: i32, z: i32) -> Result<usize, VoxelError> {
    if !in_bounds(x, y, z) {
        return Err(VoxelError::OutOfBounds { x, y, z });
    }
    let x = x as usize;
    let y = y as usize;
    let z = z as usize;
    Ok(y * (CHUNK_WIDTH * CHUNK_DEPTH) + z * CHUNK_WIDTH + x)
}

fn in_bounds(x: i32, y: i32, z: i32) -> bool {
    (0..CHUNK_WIDTH as i32).contains(&x)
        && (0..CHUNK_HEIGHT as i32).contains(&y)
        && (0..CHUNK_DEPTH as i32).contains(&z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_is_default() {
        let chunk = ChunkBlocks::new();
        assert_eq!(chunk.get(0, 0, 0).unwrap(), BlockId::AIR);
        assert!(BlockId::AIR.is_air());
        assert!(!BlockId(1).is_air());
    }

    #[test]
    fn set_get_round_trip_at_corners() {
        let mut chunk = ChunkBlocks::new();
        let corners = [
            (0, 0, 0),
            (CHUNK_WIDTH as i32 - 1, 0, 0),
            (0, CHUNK_HEIGHT as i32 - 1, 0),
            (0, 0, CHUNK_DEPTH as i32 - 1),
            (
                CHUNK_WIDTH as i32 - 1,
                CHUNK_HEIGHT as i32 - 1,
                CHUNK_DEPTH as i32 - 1,
            ),
        ];
        for (i, &(x, y, z)) in corners.iter().enumerate() {
            let id = BlockId(i as u16 + 1);
            chunk.set(x, y, z, id).unwrap();
            assert_eq!(chunk.get(x, y, z).unwrap(), id);
        }
    }

    #[test]
    fn out_of_bounds_is_rejected() {
        let mut chunk = ChunkBlocks::new();
        let bad = [
            (-1, 0, 0),
            (0, -1, 0),
            (0, 0, -1),
            (CHUNK_WIDTH as i32, 0, 0),
            (0, CHUNK_HEIGHT as i32, 0),
            (0, 0, CHUNK_DEPTH as i32),
        ];
        for (x, y, z) in bad {
            assert_eq!(chunk.get(x, y, z), Err(VoxelError::OutOfBounds { x, y, z }));
            assert_eq!(
                chunk.set(x, y, z, BlockId(1)),
                Err(VoxelError::OutOfBounds { x, y, z })
            );
        }
    }

    #[test]
    fn index_is_deterministic_and_distinct() {
        let a = index(1, 2, 3).unwrap();
        let b = index(1, 2, 3).unwrap();
        let c = index(3, 2, 1).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(index(0, 0, 0).unwrap(), 0);
        assert_eq!(
            index(
                CHUNK_WIDTH as i32 - 1,
                CHUNK_HEIGHT as i32 - 1,
                CHUNK_DEPTH as i32 - 1
            )
            .unwrap(),
            CHUNK_VOLUME - 1
        );
    }

    #[test]
    fn chunk_constants_match_reference_shape() {
        assert_eq!(CHUNK_WIDTH, 16);
        assert_eq!(CHUNK_DEPTH, 16);
        assert_eq!(CHUNK_HEIGHT, 384);
        assert_eq!(SECTION_HEIGHT, 16);
        assert_eq!(SECTIONS_PER_CHUNK, 24);
        assert_eq!(CHUNK_VOLUME, 98_304);
    }
}
