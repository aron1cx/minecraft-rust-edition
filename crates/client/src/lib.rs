use anyhow::{Context, Result};
use core::{EngineError, FixedStepLoop, Tick};
use std::sync::Arc;
use std::time::Instant;
use tracing::{error, info, trace};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

use renderer::Renderer;

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    clock: FixedStepLoop,
    last_frame: Option<Instant>,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            clock: FixedStepLoop::new(),
            last_frame: None,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title("Minecraft Rust Edition")
            .with_inner_size(PhysicalSize::new(1280_u32, 720_u32));
        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                error!("failed to create window: {err:#}");
                event_loop.exit();
                return;
            }
        };

        let timing_enabled = std::env::var_os("MRE_FRAME_TIMING").is_some();
        match pollster::block_on(Renderer::new_with_timing(window.clone(), timing_enabled)) {
            Ok(renderer) => {
                info!(timing_enabled, "renderer initialized");
                self.last_frame = Some(Instant::now());
                window.request_redraw();
                self.renderer = Some(renderer);
                self.window = Some(window);
            }
            Err(err) => {
                error!("renderer init failed: {err:#}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if window.id() != id {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                info!("close requested");
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Some(renderer) = self.renderer.as_mut()
                    && let Err(err) = renderer.render()
                {
                    error!("render error: {err:#}");
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some(last_frame) = self.last_frame.as_mut() else {
            return;
        };
        let now = Instant::now();
        let elapsed = now.duration_since(*last_frame).as_secs_f64();
        *last_frame = now;
        if let Err(err) = simulate_elapsed(&mut self.clock, elapsed, |tick| {
            trace!(tick = tick.number, "client tick");
        }) {
            error!("simulation error: {err}");
            event_loop.exit();
            return;
        }
        window.request_redraw();
    }
}

pub fn run() -> Result<()> {
    init_tracing();
    info!("starting Minecraft Rust Edition client");

    let event_loop = EventLoop::new().context("failed to create event loop")?;
    let mut app = App::new();
    event_loop
        .run_app(&mut app)
        .context("event loop terminated with error")?;

    info!("client exited cleanly");
    Ok(())
}

/// Advances the fixed simulation clock for one frame's elapsed time.
fn simulate_elapsed(
    clock: &mut FixedStepLoop,
    elapsed_seconds: f64,
    mut on_tick: impl FnMut(Tick),
) -> Result<(), EngineError> {
    for tick in clock.advance(elapsed_seconds)? {
        on_tick(tick);
    }
    Ok(())
}

fn init_tracing() {
    // Avoid panic if a subscriber was already installed (e.g. tests).
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,wgpu=warn,naga=warn"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::TICK_DT_SECONDS;

    #[test]
    fn one_second_at_60fps_produces_twenty_ticks() {
        let mut clock = FixedStepLoop::new();
        let mut count = 0u64;
        for _ in 0..60 {
            simulate_elapsed(&mut clock, 1.0 / 60.0, |_| count += 1).unwrap();
        }
        assert_eq!(count, 20);
    }

    #[test]
    fn fractional_frames_accumulate() {
        let mut clock = FixedStepLoop::new();
        let mut count = 0u64;
        for _ in 0..120 {
            simulate_elapsed(&mut clock, 1.0 / 120.0, |_| count += 1).unwrap();
        }
        assert_eq!(count, 20);
    }

    #[test]
    fn oversized_frame_is_bounded() {
        let mut clock = FixedStepLoop::new();
        let mut count = 0u64;
        simulate_elapsed(&mut clock, 1000.0, |_| count += 1).unwrap();
        assert_eq!(count, core::MAX_TICKS_PER_ADVANCE);
    }

    #[test]
    fn rejects_negative_elapsed() {
        let mut clock = FixedStepLoop::new();
        assert_eq!(
            simulate_elapsed(&mut clock, -1.0, |_| {}),
            Err(EngineError::InvalidElapsedSeconds(-1.0))
        );
    }

    #[test]
    fn tick_dt_matches_minecraft_rate() {
        let mut clock = FixedStepLoop::new();
        let mut dt = None;
        simulate_elapsed(&mut clock, TICK_DT_SECONDS, |tick| {
            dt = Some(tick.dt_seconds)
        })
        .unwrap();
        assert_eq!(dt, Some(0.05));
    }
}
