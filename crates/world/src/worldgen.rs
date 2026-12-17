use core::ChunkPos;
use voxel::{BlockId, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH, ChunkBlocks};

/// Versioned world-generation parameters for the pinned 1.21.1 reference baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldGenConfig {
    pub version: u32,
    pub seed: u64,
}

impl WorldGenConfig {
    pub const VERSION_1_21_1_BASELINE: u32 = 1;

    pub fn new(seed: u64) -> Self {
        Self {
            version: Self::VERSION_1_21_1_BASELINE,
            seed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Biome {
    Plains,
    Desert,
    Forest,
    Mountains,
}

impl Biome {
    pub fn surface_block(self) -> BlockId {
        match self {
            Self::Plains | Self::Forest => BlockId(3), // grass_block (mre baseline id)
            Self::Desert => BlockId(1), // stone placeholder for sand in small registry
            Self::Mountains => BlockId(1),
        }
    }
    pub fn sub_surface_block(self) -> BlockId {
        match self {
            Self::Desert => BlockId(1),
            _ => BlockId(2), // dirt
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Column {
    lx: i32,
    lz: i32,
    wx: i32,
    wz: i32,
    height: i32,
    biome: Biome,
}

#[derive(Debug, Clone)]
pub struct WorldGenerator {
    cfg: WorldGenConfig,
}

impl WorldGenerator {
    pub fn new(cfg: WorldGenConfig) -> Self {
        Self { cfg }
    }

    pub fn config(&self) -> WorldGenConfig {
        self.cfg
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Biome {
        let t = self.noise2(x, z, 101);
        let m = self.noise2(x, z, 131);
        let h = self.noise2(x, z, 151);
        if h > 0.72 {
            Biome::Mountains
        } else if t > 0.65 && m < 0.45 {
            Biome::Desert
        } else if m > 0.55 {
            Biome::Forest
        } else {
            Biome::Plains
        }
    }

    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        let biome = self.biome_at(x, z);
        let base = 64i32;
        let cont = (self.fbm2(x as f32 * 0.01, z as f32 * 0.01, 201) * 20.0) as i32;
        let detail = (self.fbm2(x as f32 * 0.05, z as f32 * 0.05, 211) * 6.0) as i32;
        let mountain = if biome == Biome::Mountains {
            (self.fbm2(x as f32 * 0.02, z as f32 * 0.02, 221) * 40.0) as i32
        } else {
            0
        };
        (base + cont + detail + mountain).clamp(1, CHUNK_HEIGHT as i32 - 2)
    }

    pub fn generate_chunk(&self, pos: ChunkPos) -> ChunkBlocks {
        let mut chunk = ChunkBlocks::new();
        let world_x0 = pos.x * CHUNK_WIDTH as i32;
        let world_z0 = pos.z * CHUNK_DEPTH as i32;
        for lz in 0..CHUNK_DEPTH as i32 {
            for lx in 0..CHUNK_WIDTH as i32 {
                let wx = world_x0 + lx;
                let wz = world_z0 + lz;
                let biome = self.biome_at(wx, wz);
                let h = self.surface_height(wx, wz);
                for y in 0..CHUNK_HEIGHT as i32 {
                    let mut block = BlockId::AIR;
                    if y == 0 {
                        block = BlockId(1); // bedrock placeholder
                    } else if y < h - 4 {
                        block = BlockId(1); // stone
                        let ore = self.ore_at(wx, y, wz);
                        if ore != BlockId::AIR {
                            block = ore;
                        }
                    } else if y < h {
                        block = biome.sub_surface_block();
                    } else if y == h {
                        block = biome.surface_block();
                    }

                    // caves / karst / noise caves (simple deterministic carve)
                    if y > 5 && y < h - 1 && self.is_cave(wx, y, wz) {
                        block = BlockId::AIR;
                    }
                    if block != BlockId::AIR {
                        let _ = chunk.set(lx, y, lz, block);
                    }
                }
                self.place_features(
                    &mut chunk,
                    Column {
                        lx,
                        lz,
                        wx,
                        wz,
                        height: h,
                        biome,
                    },
                );
            }
        }
        chunk
    }

    fn place_features(&self, chunk: &mut ChunkBlocks, col: Column) {
        let (lx, lz, wx, wz, h, biome) = (col.lx, col.lz, col.wx, col.wz, col.height, col.biome);
        if h <= 1 || h >= CHUNK_HEIGHT as i32 - 5 {
            return;
        }
        let r = self.hash3(wx, h, wz, 301);
        match biome {
            Biome::Forest => {
                if r.is_multiple_of(29) {
                    let _ = chunk.set(lx, h + 1, lz, BlockId(2));
                    let _ = chunk.set(lx, h + 2, lz, BlockId(3));
                }
            }
            Biome::Plains => {
                if r.is_multiple_of(97) {
                    let _ = chunk.set(lx, h + 1, lz, BlockId(3)); // tall-grass placeholder
                }
            }
            Biome::Desert => {
                if r.is_multiple_of(113) {
                    let _ = chunk.set(lx, h + 1, lz, BlockId(1)); // cactus/structure placeholder
                }
            }
            Biome::Mountains => {
                if r.is_multiple_of(79) {
                    let _ = chunk.set(lx, h + 1, lz, BlockId(1)); // rock feature
                }
            }
        }
        if wx == 8 && wz == 8 && biome != Biome::Desert {
            let _ = chunk.set(lx, h + 1, lz, BlockId(2));
        }
    }

    fn ore_at(&self, x: i32, y: i32, z: i32) -> BlockId {
        let n = self.hash3(x, y, z, 401);
        // limited registry: use dirt pockets as deterministic ore-distribution markers
        if y < 60 && n.is_multiple_of(97) {
            return BlockId(2);
        }
        if y < 30 && n.is_multiple_of(89) {
            return BlockId(2);
        }
        BlockId::AIR
    }

    fn is_cave(&self, x: i32, y: i32, z: i32) -> bool {
        let a = self.fbm3(x as f32 * 0.07, y as f32 * 0.09, z as f32 * 0.07, 501);
        let b = self.fbm3(
            x as f32 * 0.07 + 100.0,
            y as f32 * 0.09,
            z as f32 * 0.07 + 100.0,
            503,
        );
        let cheese = (a - 0.5).abs() + (b - 0.5).abs();
        let karst = self.fbm3(x as f32 * 0.025, y as f32 * 0.02, z as f32 * 0.025, 509);
        cheese < 0.22 || karst > 0.74
    }

    fn noise2(&self, x: i32, z: i32, salt: u64) -> f32 {
        (self.hash2(x, z, salt) as f32) / (u32::MAX as f32)
    }

    fn hash2(&self, x: i32, z: i32, salt: u64) -> u32 {
        let mut v = self.cfg.seed ^ salt;
        v ^= (x as i64 as u64).wrapping_mul(0x9E37_79B1_85EB_6B93);
        v ^= (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        mix64(v) as u32
    }

    fn hash3(&self, x: i32, y: i32, z: i32, salt: u64) -> u32 {
        let mut v = self.cfg.seed ^ salt;
        v ^= (x as i64 as u64).wrapping_mul(0x9E37_79B1_85EB_6B93);
        v ^= (y as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        v ^= (z as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        mix64(v) as u32
    }

    fn value_noise2(&self, x: f32, z: f32, salt: u64) -> f32 {
        let x0 = x.floor() as i32;
        let z0 = z.floor() as i32;
        let x1 = x0 + 1;
        let z1 = z0 + 1;
        let tx = x - x0 as f32;
        let tz = z - z0 as f32;
        let sx = tx * tx * (3.0 - 2.0 * tx);
        let sz = tz * tz * (3.0 - 2.0 * tz);
        let n00 = self.noise2(x0, z0, salt);
        let n10 = self.noise2(x1, z0, salt);
        let n01 = self.noise2(x0, z1, salt);
        let n11 = self.noise2(x1, z1, salt);
        let a = n00 + (n10 - n00) * sx;
        let b = n01 + (n11 - n01) * sx;
        a + (b - a) * sz
    }

    fn fbm2(&self, x: f32, z: f32, salt: u64) -> f32 {
        let mut amp = 0.5f32;
        let mut freq = 1.0f32;
        let mut sum = 0.0f32;
        let mut norm = 0.0f32;
        for i in 0..4 {
            sum += self.value_noise2(x * freq, z * freq, salt + i as u64) * amp;
            norm += amp;
            freq *= 2.0;
            amp *= 0.5;
        }
        if norm == 0.0 { 0.0 } else { sum / norm }
    }

    fn value_noise3(&self, x: f32, y: f32, z: f32, salt: u64) -> f32 {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let z0 = z.floor() as i32;
        let x1 = x0 + 1;
        let y1 = y0 + 1;
        let z1 = z0 + 1;
        let tx = smooth(x - x0 as f32);
        let ty = smooth(y - y0 as f32);
        let tz = smooth(z - z0 as f32);
        let c000 = self.hash3f(x0, y0, z0, salt);
        let c100 = self.hash3f(x1, y0, z0, salt);
        let c010 = self.hash3f(x0, y1, z0, salt);
        let c110 = self.hash3f(x1, y1, z0, salt);
        let c001 = self.hash3f(x0, y0, z1, salt);
        let c101 = self.hash3f(x1, y0, z1, salt);
        let c011 = self.hash3f(x0, y1, z1, salt);
        let c111 = self.hash3f(x1, y1, z1, salt);
        let x00 = lerp(c000, c100, tx);
        let x10 = lerp(c010, c110, tx);
        let x01 = lerp(c001, c101, tx);
        let x11 = lerp(c011, c111, tx);
        let y0v = lerp(x00, x10, ty);
        let y1v = lerp(x01, x11, ty);
        lerp(y0v, y1v, tz)
    }

    fn hash3f(&self, x: i32, y: i32, z: i32, salt: u64) -> f32 {
        (self.hash3(x, y, z, salt) as f32) / (u32::MAX as f32)
    }

    fn fbm3(&self, x: f32, y: f32, z: f32, salt: u64) -> f32 {
        let mut amp = 0.5f32;
        let mut freq = 1.0f32;
        let mut sum = 0.0f32;
        let mut norm = 0.0f32;
        for i in 0..3 {
            sum += self.value_noise3(x * freq, y * freq, z * freq, salt + i as u64) * amp;
            norm += amp;
            freq *= 2.0;
            amp *= 0.5;
        }
        if norm == 0.0 { 0.0 } else { sum / norm }
    }

    pub fn spawn_point(&self) -> (i32, i32, i32) {
        for dz in -32..=32 {
            for dx in -32..=32 {
                let h = self.surface_height(dx, dz);
                let biome = self.biome_at(dx, dz);
                if matches!(biome, Biome::Plains | Biome::Forest) {
                    return (dx, h + 1, dz);
                }
            }
        }
        let h = self.surface_height(0, 0);
        (0, h + 1, 0)
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_column(chunk: &ChunkBlocks, x: i32, z: i32) -> Vec<u16> {
        (0..CHUNK_HEIGHT as i32)
            .map(|y| chunk.get(x, y, z).unwrap().0)
            .collect()
    }

    #[test]
    fn deterministic_for_same_seed_and_chunk() {
        let g1 = WorldGenerator::new(WorldGenConfig::new(12345));
        let g2 = WorldGenerator::new(WorldGenConfig::new(12345));
        let pos = ChunkPos { x: 2, z: -1 };
        let a = g1.generate_chunk(pos);
        let b = g2.generate_chunk(pos);
        assert_eq!(a.content_version(), b.content_version());
        assert_eq!(sample_column(&a, 0, 0), sample_column(&b, 0, 0));
        assert_eq!(sample_column(&a, 15, 15), sample_column(&b, 15, 15));
    }

    #[test]
    fn different_seed_changes_generation() {
        let a = WorldGenerator::new(WorldGenConfig::new(1)).generate_chunk(ChunkPos { x: 0, z: 0 });
        let b = WorldGenerator::new(WorldGenConfig::new(2)).generate_chunk(ChunkPos { x: 0, z: 0 });
        assert_ne!(a.content_version(), b.content_version());
    }

    #[test]
    fn terrain_has_ground_and_air() {
        let g = WorldGenerator::new(WorldGenConfig::new(42));
        let chunk = g.generate_chunk(ChunkPos { x: 0, z: 0 });
        let mut has_air = false;
        let mut has_solid = false;
        for y in 0..CHUNK_HEIGHT as i32 {
            let id = chunk.get(8, y, 8).unwrap();
            if id.is_air() {
                has_air = true;
            } else {
                has_solid = true;
            }
        }
        assert!(has_air && has_solid);
        assert!(!chunk.get(0, 0, 0).unwrap().is_air());
    }

    #[test]
    fn biome_and_spawn_are_deterministic() {
        let g = WorldGenerator::new(WorldGenConfig::new(99));
        assert_eq!(g.biome_at(10, 10), g.biome_at(10, 10));
        assert_eq!(g.spawn_point(), g.spawn_point());
    }

    #[test]
    fn caves_carve_some_air_underground() {
        let g = WorldGenerator::new(WorldGenConfig::new(7));
        let chunk = g.generate_chunk(ChunkPos { x: 0, z: 0 });
        let mut carved = 0;
        for x in 0..CHUNK_WIDTH as i32 {
            for z in 0..CHUNK_DEPTH as i32 {
                let h = g.surface_height(x, z);
                for y in 2..(h - 5).max(2) {
                    if chunk.get(x, y, z).unwrap().is_air() {
                        carved += 1;
                    }
                }
            }
        }
        assert!(carved > 0);
    }
}
