use crate::{
    BlockId, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, SECTION_HEIGHT, SECTION_VOLUME,
    SECTIONS_PER_CHUNK, VoxelError,
};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSection {
    palette: Vec<BlockId>,
    indices: Vec<u16>,
    non_air: u16,
}

impl Default for ChunkSection {
    fn default() -> Self {
        Self {
            palette: vec![BlockId::AIR],
            indices: vec![0; SECTION_VOLUME],
            non_air: 0,
        }
    }
}

impl ChunkSection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, local: usize) -> BlockId {
        let idx = self.indices[local] as usize;
        self.palette[idx]
    }

    pub fn set(&mut self, local: usize, block: BlockId) {
        let old = self.get(local);
        if old == block {
            return;
        }
        if old.is_air() {
            self.non_air += 1;
        } else if block.is_air() {
            self.non_air -= 1;
        }
        let palette_index = self.palette_index_for(block);
        self.indices[local] = palette_index;
        self.maybe_shrink();
    }

    fn palette_index_for(&mut self, block: BlockId) -> u16 {
        if let Some((i, _)) = self.palette.iter().enumerate().find(|(_, b)| **b == block) {
            return i as u16;
        }
        self.palette.push(block);
        (self.palette.len() - 1) as u16
    }

    fn maybe_shrink(&mut self) {
        let mut used = vec![false; self.palette.len()];
        for &idx in &self.indices {
            used[idx as usize] = true;
        }
        if used.iter().all(|u| *u) {
            return;
        }
        let mut new_palette = Vec::with_capacity(self.palette.len());
        let mut remap = vec![0u16; self.palette.len()];
        for (i, &block) in self.palette.iter().enumerate() {
            if used[i] {
                remap[i] = new_palette.len() as u16;
                new_palette.push(block);
            }
        }
        for idx in &mut self.indices {
            *idx = remap[*idx as usize];
        }
        self.palette = new_palette;
    }

    pub fn is_empty(&self) -> bool {
        self.non_air == 0
    }

    pub fn palette_len(&self) -> usize {
        self.palette.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkStorage {
    sections: Box<[ChunkSection; SECTIONS_PER_CHUNK]>,
}

impl Default for ChunkStorage {
    fn default() -> Self {
        Self {
            sections: std::array::from_fn(|_| ChunkSection::new()).into(),
        }
    }
}

impl ChunkStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Result<BlockId, VoxelError> {
        let (section, local) = coords(x, y, z)?;
        Ok(self.sections[section].get(local))
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: BlockId) -> Result<(), VoxelError> {
        let (section, local) = coords(x, y, z)?;
        self.sections[section].set(local, block);
        Ok(())
    }

    pub fn section(&self, index: usize) -> Option<&ChunkSection> {
        self.sections.get(index)
    }

    pub fn sections(&self) -> &[ChunkSection; SECTIONS_PER_CHUNK] {
        &self.sections
    }
}

fn coords(x: i32, y: i32, z: i32) -> Result<(usize, usize), VoxelError> {
    if !(0..CHUNK_WIDTH as i32).contains(&x)
        || !(0..CHUNK_HEIGHT as i32).contains(&y)
        || !(0..CHUNK_DEPTH as i32).contains(&z)
    {
        return Err(VoxelError::OutOfBounds { x, y, z });
    }
    let x = x as usize;
    let y = y as usize;
    let z = z as usize;
    let section = y / SECTION_HEIGHT;
    let ly = y % SECTION_HEIGHT;
    let local = ly * (CHUNK_WIDTH * CHUNK_DEPTH) + z * CHUNK_WIDTH + x;
    Ok((section, local))
}

impl fmt::Display for ChunkStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let non_empty = self.sections.iter().filter(|s| !s.is_empty()).count();
        write!(
            f,
            "chunk(sections={SECTIONS_PER_CHUNK}, non_empty={non_empty})"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_layout_constants_match() {
        assert_eq!(SECTIONS_PER_CHUNK, 24);
        assert_eq!(SECTION_HEIGHT, 16);
        assert_eq!(SECTION_VOLUME, 4096);
    }

    #[test]
    fn storage_round_trip_and_palette() {
        let mut s = ChunkStorage::new();
        assert_eq!(s.get(0, 0, 0).unwrap(), BlockId::AIR);
        assert!(s.section(0).unwrap().is_empty());
        s.set(1, 2, 3, BlockId(5)).unwrap();
        assert_eq!(s.get(1, 2, 3).unwrap(), BlockId(5));
        assert!(!s.section(0).unwrap().is_empty());
        assert!(s.section(0).unwrap().palette_len() >= 2);
        s.set(1, 2, 3, BlockId::AIR).unwrap();
        assert_eq!(s.get(1, 2, 3).unwrap(), BlockId::AIR);
        assert!(s.section(0).unwrap().is_empty());
    }

    #[test]
    fn storage_crosses_sections() {
        let mut s = ChunkStorage::new();
        s.set(0, 15, 0, BlockId(1)).unwrap();
        s.set(0, 16, 0, BlockId(2)).unwrap();
        assert_eq!(s.get(0, 15, 0).unwrap(), BlockId(1));
        assert_eq!(s.get(0, 16, 0).unwrap(), BlockId(2));
        assert!(!s.section(0).unwrap().is_empty());
        assert!(!s.section(1).unwrap().is_empty());
        assert!(s.section(2).unwrap().is_empty());
    }

    #[test]
    fn out_of_bounds_rejected() {
        let mut s = ChunkStorage::new();
        assert!(s.get(-1, 0, 0).is_err());
        assert!(s.set(0, CHUNK_HEIGHT as i32, 0, BlockId(1)).is_err());
    }
}
