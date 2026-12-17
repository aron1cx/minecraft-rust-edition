use voxel::{BlockId, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkBlocks};

pub const MAX_LIGHT: u8 = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkLight {
    pub sky: Vec<u8>,
    pub block: Vec<u8>,
}

impl ChunkLight {
    fn new() -> Self {
        let n = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH;
        Self {
            sky: vec![0; n],
            block: vec![0; n],
        }
    }

    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_DEPTH + z) * CHUNK_WIDTH + x
    }

    pub fn sky_get(&self, x: usize, y: usize, z: usize) -> u8 {
        self.sky[Self::idx(x, y, z)]
    }

    pub fn block_get(&self, x: usize, y: usize, z: usize) -> u8 {
        self.block[Self::idx(x, y, z)]
    }
}

fn is_opaque(id: BlockId) -> bool {
    // Minimal baseline: air and wheat are transparent; all current solid ids opaque.
    // (Future: consult block registry/light opacity.)
    !matches!(id.0, 0 | 6)
}

fn light_emission(id: BlockId) -> u8 {
    // Minimal deterministic baseline hook. Existing block IDs (0-6) emit none.
    // ID 7 is reserved as a placeholder emitter for tests/future light-source blocks.
    match id.0 {
        7 => MAX_LIGHT,
        _ => 0,
    }
}

/// Compute deterministic per-chunk sky/block light (0..=15).
/// Baseline: column-based skylight + BFS flood propagation, block emitter BFS.
/// Does not propagate across chunk boundaries (future phase integration).
pub fn compute_light(chunk: &ChunkBlocks) -> ChunkLight {
    let mut out = ChunkLight::new();
    let mut queue: std::collections::VecDeque<(usize, usize, usize)> =
        std::collections::VecDeque::new();

    // Column-based skylight: sunlight enters from top.
    for z in 0..CHUNK_DEPTH {
        for x in 0..CHUNK_WIDTH {
            let mut level = MAX_LIGHT;
            for y in (0..CHUNK_HEIGHT).rev() {
                let id = chunk
                    .get(x as i32, y as i32, z as i32)
                    .unwrap_or(BlockId::AIR);
                if is_opaque(id) {
                    level = 0;
                }
                let i = ChunkLight::idx(x, y, z);
                out.sky[i] = level;
                if level > 0 && !is_opaque(id) {
                    queue.push_back((x, y, z));
                }
            }
        }
    }

    // Flood skylight into cavities.
    propagate(&mut out.sky, chunk, &mut queue);

    // Block light emitters.
    let mut bq: std::collections::VecDeque<(usize, usize, usize)> =
        std::collections::VecDeque::new();
    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_DEPTH {
            for x in 0..CHUNK_WIDTH {
                let id = chunk
                    .get(x as i32, y as i32, z as i32)
                    .unwrap_or(BlockId::AIR);
                let em = light_emission(id);
                if em > 0 {
                    let i = ChunkLight::idx(x, y, z);
                    if em > out.block[i] {
                        out.block[i] = em;
                        bq.push_back((x, y, z));
                    }
                }
            }
        }
    }
    propagate(&mut out.block, chunk, &mut bq);

    out
}

fn propagate(
    levels: &mut [u8],
    chunk: &ChunkBlocks,
    queue: &mut std::collections::VecDeque<(usize, usize, usize)>,
) {
    const DIRS: [(i32, i32, i32); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    while let Some((x, y, z)) = queue.pop_front() {
        let level = levels[ChunkLight::idx(x, y, z)];
        if level <= 1 {
            continue;
        }
        for (dx, dy, dz) in DIRS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            let nz = z as i32 + dz;
            if nx < 0
                || ny < 0
                || nz < 0
                || nx >= CHUNK_WIDTH as i32
                || ny >= CHUNK_HEIGHT as i32
                || nz >= CHUNK_DEPTH as i32
            {
                continue;
            }
            let (nxu, nyu, nzu) = (nx as usize, ny as usize, nz as usize);
            let nid = chunk.get(nx, ny, nz).unwrap_or(BlockId::AIR);
            if is_opaque(nid) {
                continue;
            }
            let ni = ChunkLight::idx(nxu, nyu, nzu);
            let next = level - 1;
            if next > levels[ni] {
                levels[ni] = next;
                queue.push_back((nxu, nyu, nzu));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chunk_has_full_skylight() {
        let chunk = ChunkBlocks::new();
        let light = compute_light(&chunk);
        assert_eq!(light.sky_get(0, 0, 0), MAX_LIGHT);
        assert_eq!(light.sky_get(8, 200, 8), MAX_LIGHT);
        assert_eq!(light.block_get(0, 0, 0), 0);
    }

    #[test]
    fn solid_roof_blocks_skylight_below() {
        let mut chunk = ChunkBlocks::new();
        for z in 0..CHUNK_DEPTH as i32 {
            for x in 0..CHUNK_WIDTH as i32 {
                chunk.set(x, 100, z, BlockId(1)).unwrap();
            }
        }
        let light = compute_light(&chunk);
        assert_eq!(light.sky_get(5, 100, 5), 0);
        assert_eq!(light.sky_get(5, 99, 5), 0);
        assert_eq!(light.sky_get(5, 101, 5), MAX_LIGHT);
    }

    #[test]
    fn skylight_floods_into_cave_opening() {
        let mut chunk = ChunkBlocks::new();
        // solid roof at y=100
        for z in 0..CHUNK_DEPTH as i32 {
            for x in 0..CHUNK_WIDTH as i32 {
                chunk.set(x, 100, z, BlockId(1)).unwrap();
            }
        }
        // single opening
        chunk.set(5, 100, 5, BlockId::AIR).unwrap();
        let light = compute_light(&chunk);
        // directly under opening is full skylight
        assert_eq!(light.sky_get(5, 99, 5), MAX_LIGHT);
        // adjacent under roof receives some flood (diminished)
        let near = light.sky_get(4, 99, 5);
        assert!(near > 0 && near < MAX_LIGHT);
        // far corner under solid roof stays dark
        assert_eq!(light.sky_get(15, 99, 15), 0);
    }

    #[test]
    fn block_light_emitter_propagates() {
        let mut chunk = ChunkBlocks::new();
        chunk.set(8, 64, 8, BlockId(7)).unwrap();
        let light = compute_light(&chunk);
        assert_eq!(light.block_get(8, 64, 8), MAX_LIGHT);
        assert_eq!(light.block_get(8, 65, 8), MAX_LIGHT - 1);
        assert_eq!(light.block_get(8, 64, 9), MAX_LIGHT - 1);
        assert_eq!(light.block_get(0, 0, 0), 0);
    }

    #[test]
    fn light_is_deterministic() {
        let mut chunk = ChunkBlocks::new();
        chunk.set(1, 50, 1, BlockId(1)).unwrap();
        chunk.set(2, 50, 2, BlockId(7)).unwrap();
        let a = compute_light(&chunk);
        let b = compute_light(&chunk);
        assert_eq!(a, b);
    }
}
