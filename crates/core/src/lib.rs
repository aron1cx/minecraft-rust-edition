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

/// Minecraft simulation rate: 20 ticks per second (50 ms per tick).
pub const TICKS_PER_SECOND: u64 = 20;
/// Fixed simulation step in seconds.
pub const TICK_DT_SECONDS: f64 = 1.0 / TICKS_PER_SECOND as f64;
/// Upper bound on ticks produced by one [`FixedStepLoop::advance`] call, so a
/// suspended window cannot cause an unbounded catch-up burst.
pub const MAX_TICKS_PER_ADVANCE: u64 = 5;

/// Converts real elapsed time into deterministic fixed simulation ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct FixedStepLoop {
    accumulator: f64,
    next_tick: u64,
}

impl Default for FixedStepLoop {
    fn default() -> Self {
        Self {
            accumulator: 0.0,
            next_tick: 0,
        }
    }
}

impl FixedStepLoop {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seconds accumulated toward the next fixed tick (interpolation alpha source).
    pub fn accumulator(&self) -> f64 {
        self.accumulator.clamp(0.0, TICK_DT_SECONDS)
    }

    /// Returns the ticks that must be simulated for `elapsed_seconds`.
    /// Fractional time is carried into the next call; whole-tick backlog beyond
    /// [`MAX_TICKS_PER_ADVANCE`] is dropped to avoid a catch-up spiral.
    pub fn advance(&mut self, elapsed_seconds: f64) -> Result<Vec<Tick>, EngineError> {
        if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
            return Err(EngineError::InvalidElapsedSeconds(elapsed_seconds));
        }

        let bounded = elapsed_seconds.min(TICK_DT_SECONDS * MAX_TICKS_PER_ADVANCE as f64);
        self.accumulator += bounded;

        let mut ticks = Vec::with_capacity(MAX_TICKS_PER_ADVANCE as usize);
        // epsilon avoids dropping a tick from floating-point accumulation (e.g. 120 * 1/120).
        let step = TICK_DT_SECONDS - 1e-9;
        while self.accumulator >= step && (ticks.len() as u64) < MAX_TICKS_PER_ADVANCE {
            let tick = Tick::new(self.next_tick, TICK_DT_SECONDS as f32)?;
            let next_tick = self
                .next_tick
                .checked_add(1)
                .ok_or(EngineError::TickOverflow)?;
            self.accumulator -= TICK_DT_SECONDS;
            self.next_tick = next_tick;
            ticks.push(tick);
        }
        if (ticks.len() as u64) == MAX_TICKS_PER_ADVANCE {
            self.accumulator = self.accumulator.rem_euclid(TICK_DT_SECONDS);
        }
        Ok(ticks)
    }
}

#[derive(Debug, PartialEq)]
pub enum EngineError {
    InvalidTickDt(f32),
    InvalidElapsedSeconds(f64),
    TickOverflow,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickDt(dt) => write!(f, "tick delta must be finite and > 0, got {dt}"),
            Self::InvalidElapsedSeconds(seconds) => {
                write!(f, "elapsed seconds must be finite and >= 0, got {seconds}")
            }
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

    #[test]
    fn one_second_produces_twenty_ticks() {
        let mut clock = FixedStepLoop::new();
        let mut numbers = Vec::new();
        for _ in 0..TICKS_PER_SECOND {
            let ticks = clock.advance(TICK_DT_SECONDS).unwrap();
            assert_eq!(ticks.len(), 1);
            numbers.push(ticks[0].number);
        }
        assert_eq!(numbers, (0..TICKS_PER_SECOND).collect::<Vec<_>>());
        assert!(clock.advance(0.0).unwrap().is_empty());
    }

    #[test]
    fn fractional_time_is_carried_between_calls() {
        let mut clock = FixedStepLoop::new();
        assert!(clock.advance(TICK_DT_SECONDS * 0.5).unwrap().is_empty());
        assert!(clock.advance(TICK_DT_SECONDS * 0.4).unwrap().is_empty());
        let ticks = clock.advance(TICK_DT_SECONDS * 0.2).unwrap();
        assert_eq!(ticks.len(), 1);
        assert_eq!(ticks[0].number, 0);
    }

    #[test]
    fn sixty_fps_frames_yield_twenty_ticks_per_second() {
        let mut clock = FixedStepLoop::new();
        let mut count = 0usize;
        for _ in 0..60 {
            count += clock.advance(1.0 / 60.0).unwrap().len();
        }
        assert_eq!(count, 20);
    }

    #[test]
    fn oversized_elapsed_is_bounded() {
        let mut clock = FixedStepLoop::new();
        let ticks = clock.advance(1000.0).unwrap();
        assert_eq!(ticks.len(), MAX_TICKS_PER_ADVANCE as usize);
        assert_eq!(ticks[0].number, 0);
        assert_eq!(ticks.last().unwrap().number, MAX_TICKS_PER_ADVANCE - 1);
        assert!(clock.advance(0.0).unwrap().is_empty());
    }

    #[test]
    fn rejects_invalid_elapsed_without_changing_state() {
        let mut clock = FixedStepLoop::new();
        assert_eq!(
            clock.advance(-1.0),
            Err(EngineError::InvalidElapsedSeconds(-1.0))
        );
        assert!(matches!(
            clock.advance(f64::NAN),
            Err(EngineError::InvalidElapsedSeconds(_))
        ));
        assert!(matches!(
            clock.advance(f64::INFINITY),
            Err(EngineError::InvalidElapsedSeconds(_))
        ));
        assert!(clock.advance(TICK_DT_SECONDS).unwrap()[0].number == 0);
    }
}
