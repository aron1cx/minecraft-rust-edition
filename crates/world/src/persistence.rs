use crate::{World, WorldError};
use core::ChunkPos;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use voxel::{BlockId, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkBlocks};

pub const CHUNK_FILE_MAGIC: &[u8; 8] = b"MRECHK1\0";
pub const CHUNK_FILE_VERSION: u32 = 1;

#[derive(Debug)]
pub enum PersistenceError {
    Io(io::Error),
    InvalidMagic,
    UnsupportedVersion(u32),
    InvalidSize { expected: usize, got: usize },
    World(WorldError),
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::InvalidMagic => write!(f, "invalid chunk file magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported chunk file version: {v}"),
            Self::InvalidSize { expected, got } => {
                write!(
                    f,
                    "invalid chunk payload size: expected {expected}, got {got}"
                )
            }
            Self::World(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PersistenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::World(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for PersistenceError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<WorldError> for PersistenceError {
    fn from(value: WorldError) -> Self {
        Self::World(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord {
    pub pos: ChunkPos,
    pub blocks: Vec<u16>, // y,z,x linearized
}

impl ChunkRecord {
    pub fn from_chunk(pos: ChunkPos, chunk: &ChunkBlocks) -> Self {
        let mut blocks = Vec::with_capacity(CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH);
        for y in 0..CHUNK_HEIGHT as i32 {
            for z in 0..CHUNK_DEPTH as i32 {
                for x in 0..CHUNK_WIDTH as i32 {
                    blocks.push(chunk.get(x, y, z).unwrap_or(BlockId::AIR).0);
                }
            }
        }
        Self { pos, blocks }
    }

    pub fn into_chunk(self) -> Result<ChunkBlocks, PersistenceError> {
        let expected = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH;
        if self.blocks.len() != expected {
            return Err(PersistenceError::InvalidSize {
                expected,
                got: self.blocks.len(),
            });
        }
        let mut chunk = ChunkBlocks::new();
        let mut i = 0usize;
        for y in 0..CHUNK_HEIGHT as i32 {
            for z in 0..CHUNK_DEPTH as i32 {
                for x in 0..CHUNK_WIDTH as i32 {
                    let id = BlockId(self.blocks[i]);
                    i += 1;
                    if id != BlockId::AIR {
                        chunk.set(x, y, z, id).map_err(WorldError::from)?;
                    }
                }
            }
        }
        Ok(chunk)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + 4 + 8 + 4 + self.blocks.len() * 2);
        out.extend_from_slice(CHUNK_FILE_MAGIC);
        out.extend_from_slice(&CHUNK_FILE_VERSION.to_le_bytes());
        out.extend_from_slice(&self.pos.x.to_le_bytes());
        out.extend_from_slice(&self.pos.z.to_le_bytes());
        out.extend_from_slice(&(self.blocks.len() as u32).to_le_bytes());
        for b in &self.blocks {
            out.extend_from_slice(&b.to_le_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, PersistenceError> {
        let min = 8 + 4 + 4 + 4 + 4;
        if bytes.len() < min {
            return Err(PersistenceError::InvalidSize {
                expected: min,
                got: bytes.len(),
            });
        }
        if &bytes[0..8] != CHUNK_FILE_MAGIC {
            return Err(PersistenceError::InvalidMagic);
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if version != CHUNK_FILE_VERSION {
            return Err(PersistenceError::UnsupportedVersion(version));
        }
        let x = i32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let z = i32::from_le_bytes(bytes[16..20].try_into().unwrap());
        let len = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
        let expected_bytes = 24 + len * 2;
        if bytes.len() != expected_bytes {
            return Err(PersistenceError::InvalidSize {
                expected: expected_bytes,
                got: bytes.len(),
            });
        }
        let mut blocks = Vec::with_capacity(len);
        let mut off = 24;
        for _ in 0..len {
            blocks.push(u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()));
            off += 2;
        }
        Ok(Self {
            pos: ChunkPos { x, z },
            blocks,
        })
    }
}

pub fn chunk_path(dir: &Path, pos: ChunkPos) -> PathBuf {
    dir.join(format!("chunk_{}_{}.mrech", pos.x, pos.z))
}

pub fn save_chunk_atomic(
    dir: &Path,
    pos: ChunkPos,
    chunk: &ChunkBlocks,
) -> Result<PathBuf, PersistenceError> {
    fs::create_dir_all(dir)?;
    let path = chunk_path(dir, pos);
    let tmp = path.with_extension("tmp");
    let bytes = ChunkRecord::from_chunk(pos, chunk).encode();
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    fs::rename(tmp, &path)?;
    Ok(path)
}

pub fn load_chunk(path: &Path) -> Result<ChunkRecord, PersistenceError> {
    let bytes = fs::read(path)?;
    ChunkRecord::decode(&bytes)
}

pub fn load_chunk_into_world(
    world: &mut World,
    dir: &Path,
    pos: ChunkPos,
) -> Result<(), PersistenceError> {
    let rec = load_chunk(&chunk_path(dir, pos))?;
    let chunk = rec.into_chunk()?;
    world.insert_chunk(pos, chunk)?;
    Ok(())
}

/// Simple dirty-chunk save scheduler: saves up to `max_per_tick` dirty chunks.
pub fn save_dirty_chunks(
    world: &mut World,
    dir: &Path,
    max_per_tick: usize,
) -> Result<usize, PersistenceError> {
    let mut saved = 0usize;
    for pos in world.dirty_chunks().into_iter().take(max_per_tick) {
        if let Some(chunk) = world.chunk(pos) {
            save_chunk_atomic(dir, pos, chunk)?;
            world.mark_clean(pos);
            saved += 1;
        }
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("mre_{name}_{nanos}"))
    }

    #[test]
    fn chunk_record_round_trip_bytes() {
        let mut chunk = ChunkBlocks::new();
        chunk.set(1, 2, 3, BlockId(5)).unwrap();
        chunk.set(15, 200, 0, BlockId(1)).unwrap();
        let rec = ChunkRecord::from_chunk(ChunkPos { x: -2, z: 7 }, &chunk);
        let bytes = rec.encode();
        let dec = ChunkRecord::decode(&bytes).unwrap();
        assert_eq!(dec.pos, ChunkPos { x: -2, z: 7 });
        let chunk2 = dec.into_chunk().unwrap();
        assert_eq!(chunk2.get(1, 2, 3).unwrap(), BlockId(5));
        assert_eq!(chunk2.get(15, 200, 0).unwrap(), BlockId(1));
        assert_eq!(chunk2.get(0, 0, 0).unwrap(), BlockId::AIR);
    }

    #[test]
    fn corrupt_magic_fails_typed() {
        let mut bytes =
            ChunkRecord::from_chunk(ChunkPos { x: 0, z: 0 }, &ChunkBlocks::new()).encode();
        bytes[0] = b'X';
        let err = ChunkRecord::decode(&bytes).unwrap_err();
        assert!(matches!(err, PersistenceError::InvalidMagic));
    }

    #[test]
    fn atomic_save_load_round_trip() {
        let dir = temp_dir("persist");
        let mut world = World::new();
        let pos = ChunkPos { x: 3, z: -4 };
        world.load_chunk(pos).unwrap();
        world.set_block(pos, 0, 64, 0, BlockId(3)).unwrap();
        let chunk = world.chunk(pos).unwrap();
        save_chunk_atomic(&dir, pos, chunk).unwrap();
        let mut world2 = World::new();
        load_chunk_into_world(&mut world2, &dir, pos).unwrap();
        assert_eq!(world2.get_block(pos, 0, 64, 0).unwrap(), BlockId(3));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn save_dirty_chunks_clears_dirty_flag() {
        let mut world = World::new();
        let pos = ChunkPos { x: 1, z: 2 };
        world.load_chunk(pos).unwrap();
        world.set_block(pos, 0, 0, 0, BlockId(2)).unwrap();
        assert!(world.is_dirty(pos));
        let dir = temp_dir("dirty");
        let saved = save_dirty_chunks(&mut world, &dir, 8).unwrap();
        assert_eq!(saved, 1);
        assert!(!world.is_dirty(pos));
        let _ = fs::remove_dir_all(dir);
    }
}
