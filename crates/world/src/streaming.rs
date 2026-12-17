use core::ChunkPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChunkDistanceTier {
    Near,
    Mid,
    Far,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamConfig {
    pub near_radius: i32,
    pub mid_radius: i32,
    pub far_radius: i32,
    pub max_queue: usize,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            near_radius: 2,
            mid_radius: 4,
            far_radius: 8,
            max_queue: 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLoadRequest {
    pub pos: ChunkPos,
    pub tier: ChunkDistanceTier,
    pub distance_sq: i32,
}

#[derive(Debug, Default)]
pub struct ChunkWorkQueue {
    pending: BTreeSet<(i32, i32)>,
    queue: VecDeque<ChunkLoadRequest>,
    max_queue: usize,
}

impl ChunkWorkQueue {
    pub fn new(max_queue: usize) -> Self {
        Self {
            pending: BTreeSet::new(),
            queue: VecDeque::new(),
            max_queue: max_queue.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn enqueue(&mut self, req: ChunkLoadRequest) -> bool {
        if self.pending.contains(&(req.pos.x, req.pos.z)) {
            return false;
        }
        if self.queue.len() >= self.max_queue {
            return false; // backpressure
        }
        self.pending.insert((req.pos.x, req.pos.z));
        self.queue.push_back(req);
        true
    }

    pub fn pop_front(&mut self) -> Option<ChunkLoadRequest> {
        let req = self.queue.pop_front()?;
        self.pending.remove(&(req.pos.x, req.pos.z));
        Some(req)
    }
}

pub fn distance_sq(a: ChunkPos, b: ChunkPos) -> i32 {
    let dx = a.x - b.x;
    let dz = a.z - b.z;
    dx * dx + dz * dz
}

pub fn tier_for_distance_sq(d2: i32, cfg: StreamConfig) -> Option<ChunkDistanceTier> {
    let near = cfg.near_radius * cfg.near_radius;
    let mid = cfg.mid_radius * cfg.mid_radius;
    let far = cfg.far_radius * cfg.far_radius;
    if d2 <= near {
        Some(ChunkDistanceTier::Near)
    } else if d2 <= mid {
        Some(ChunkDistanceTier::Mid)
    } else if d2 <= far {
        Some(ChunkDistanceTier::Far)
    } else {
        None
    }
}

/// Deterministic streaming plan around player chunk.
pub fn plan_streaming(
    player: ChunkPos,
    cfg: StreamConfig,
    loaded: &BTreeMap<(i32, i32), ()>,
) -> Vec<ChunkLoadRequest> {
    let mut out = Vec::new();
    let r = cfg.far_radius;
    for dz in -r..=r {
        for dx in -r..=r {
            let pos = ChunkPos {
                x: player.x + dx,
                z: player.z + dz,
            };
            if loaded.contains_key(&(pos.x, pos.z)) {
                continue;
            }
            let d2 = distance_sq(player, pos);
            if let Some(tier) = tier_for_distance_sq(d2, cfg) {
                out.push(ChunkLoadRequest {
                    pos,
                    tier,
                    distance_sq: d2,
                });
            }
        }
    }
    out.sort_by_key(|r| (r.tier as u8, r.distance_sq, r.pos.x, r.pos.z));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_backpressure_and_dedupe() {
        let mut q = ChunkWorkQueue::new(2);
        let r1 = ChunkLoadRequest {
            pos: ChunkPos { x: 0, z: 0 },
            tier: ChunkDistanceTier::Near,
            distance_sq: 0,
        };
        assert!(q.enqueue(r1));
        assert!(!q.enqueue(r1)); // dedupe
        assert!(q.enqueue(ChunkLoadRequest {
            pos: ChunkPos { x: 1, z: 0 },
            ..r1
        }));
        assert!(!q.enqueue(ChunkLoadRequest {
            pos: ChunkPos { x: 2, z: 0 },
            ..r1
        })); // backpressure
        assert_eq!(q.len(), 2);
        assert_eq!(q.pop_front().unwrap().pos, ChunkPos { x: 0, z: 0 });
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn streaming_plan_is_deterministic_and_tiered() {
        let cfg = StreamConfig {
            near_radius: 1,
            mid_radius: 2,
            far_radius: 3,
            max_queue: 64,
        };
        let mut loaded = BTreeMap::new();
        loaded.insert((0, 0), ());
        let a = plan_streaming(ChunkPos { x: 0, z: 0 }, cfg, &loaded);
        let b = plan_streaming(ChunkPos { x: 0, z: 0 }, cfg, &loaded);
        assert_eq!(a, b);
        assert!(a.iter().all(|r| !(r.pos.x == 0 && r.pos.z == 0)));
        assert_eq!(a.first().unwrap().tier, ChunkDistanceTier::Near);
        assert!(a.iter().any(|r| r.tier == ChunkDistanceTier::Far));
    }
}
