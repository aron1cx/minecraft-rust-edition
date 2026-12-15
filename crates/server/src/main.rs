use core::{EngineError, FixedStepLoop, Tick};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{error, info, trace};
use tracing_subscriber::EnvFilter;

fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    info!("Minecraft Rust Edition headless server starting");

    let mut last = Instant::now();
    let mut last_report = last;
    let mut ticks = 0u64;
    if let Err(err) = run_server(
        || {
            thread::sleep(Duration::from_millis(1));
            let now = Instant::now();
            let elapsed = now.duration_since(last).as_secs_f64();
            last = now;
            elapsed
        },
        || false,
        |tick| {
            trace!(tick = tick.number, "server tick");
            ticks += 1;
            let now = Instant::now();
            if now.duration_since(last_report) >= Duration::from_secs(1) {
                info!(ticks, "server tick rate");
                ticks = 0;
                last_report = now;
            }
        },
    ) {
        error!("server stopped: {err}");
        std::process::exit(1);
    }
}

/// Drives authoritative ticks from injected elapsed time and shutdown signals.
fn run_server(
    mut elapsed_seconds: impl FnMut() -> f64,
    mut shutdown: impl FnMut() -> bool,
    mut on_tick: impl FnMut(Tick),
) -> Result<(), EngineError> {
    let mut clock = FixedStepLoop::new();
    while !shutdown() {
        for tick in clock.advance(elapsed_seconds())? {
            on_tick(tick);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::TICK_DT_SECONDS;

    #[test]
    fn runs_twenty_ticks_per_second() {
        let mut polls = 20usize;
        let mut numbers = Vec::new();
        run_server(
            || TICK_DT_SECONDS,
            || {
                if polls == 0 {
                    return true;
                }
                polls -= 1;
                false
            },
            |tick| numbers.push(tick.number),
        )
        .unwrap();
        assert_eq!(numbers, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn propagates_invalid_elapsed() {
        let mut first = true;
        let result = run_server(
            || {
                if first {
                    first = false;
                    -1.0
                } else {
                    0.0
                }
            },
            || false,
            |_| {},
        );
        assert_eq!(result, Err(EngineError::InvalidElapsedSeconds(-1.0)));
    }
}
