use std::fmt;

/// Unique identifier for an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityId(pub u64);

/// Chunk coordinate in the world grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

/// Fixed-step simulation tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    pub number: u64,
    pub dt_seconds: f32,
}

impl Tick {
    pub fn new(number: u64, dt_seconds: f32) -> Result<Self, EngineError> {
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return Err(EngineError::InvalidTickDt(dt_seconds));
        }
        Ok(Self { number, dt_seconds })
    }

    pub fn advance(self) -> Result<Self, EngineError> {
        let next = self
            .number
            .checked_add(1)
            .ok_or(EngineError::TickOverflow)?;
        Self::new(next, self.dt_seconds)
    }
}

#[derive(Debug, PartialEq)]
pub enum EngineError {
    InvalidTickDt(f32),
    TickOverflow,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickDt(dt) => write!(f, "tick delta must be finite and > 0, got {dt}"),
            Self::TickOverflow => f.write_str("tick counter overflow"),
        }
    }
}

impl std::error::Error for EngineError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_pos_equality() {
        assert_eq!(ChunkPos { x: 1, z: -2 }, ChunkPos { x: 1, z: -2 });
        assert_ne!(ChunkPos { x: 1, z: -2 }, ChunkPos { x: 0, z: -2 });
    }

    #[test]
    fn tick_advance() {
        let tick = Tick::new(0, 1.0 / 20.0).unwrap();
        let next = tick.advance().unwrap();
        assert_eq!(next.number, 1);
        assert_eq!(next.dt_seconds, tick.dt_seconds);
    }

    #[test]
    fn tick_rejects_bad_dt() {
        assert!(Tick::new(0, 0.0).is_err());
        assert!(Tick::new(0, -1.0).is_err());
        assert!(Tick::new(0, f32::NAN).is_err());
    }
}
