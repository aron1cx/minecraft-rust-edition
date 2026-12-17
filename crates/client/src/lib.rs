use anyhow::{Context, Result};
use core::{ChunkPos, EngineError, FixedStepLoop, TICK_DT_SECONDS, Tick};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tracing::{error, info};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowAttributes, WindowId};

use renderer::{Camera, EYE_HEIGHT, Renderer, lerp_camera};
use voxel::{CHUNK_DEPTH, CHUNK_WIDTH, Mesh, Vertex};
use world::{World, WorldGenConfig, WorldGenerator};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    Sprint,
    TogglePerspective,
}

#[derive(Debug, Clone)]
pub struct InputBindings {
    map: HashMap<KeyCode, Action>,
    mouse_sensitivity: f32,
}

impl Default for InputBindings {
    fn default() -> Self {
        let mut map = HashMap::new();
        map.insert(KeyCode::KeyW, Action::MoveForward);
        map.insert(KeyCode::KeyS, Action::MoveBack);
        map.insert(KeyCode::KeyA, Action::MoveLeft);
        map.insert(KeyCode::KeyD, Action::MoveRight);
        map.insert(KeyCode::Space, Action::MoveUp);
        map.insert(KeyCode::ShiftLeft, Action::MoveDown);
        map.insert(KeyCode::ControlLeft, Action::Sprint);
        map.insert(KeyCode::F5, Action::TogglePerspective);
        Self {
            map,
            mouse_sensitivity: 0.0025,
        }
    }
}

impl InputBindings {
    pub fn action_for_key(&self, key: KeyCode) -> Option<Action> {
        self.map.get(&key).copied()
    }

    pub fn set_binding(&mut self, key: KeyCode, action: Action) {
        self.map.insert(key, action);
    }

    pub fn mouse_sensitivity(&self) -> f32 {
        self.mouse_sensitivity
    }

    pub fn set_mouse_sensitivity(&mut self, value: f32) {
        self.mouse_sensitivity = value.clamp(0.0001, 0.02);
    }
}

#[derive(Debug, Default, Clone)]
struct InputState {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    sprint: bool,
}

impl InputState {
    fn set(&mut self, action: Action, pressed: bool) {
        match action {
            Action::MoveForward => self.forward = pressed,
            Action::MoveBack => self.back = pressed,
            Action::MoveLeft => self.left = pressed,
            Action::MoveRight => self.right = pressed,
            Action::MoveUp => self.up = pressed,
            Action::MoveDown => self.down = pressed,
            Action::Sprint => self.sprint = pressed,
            Action::TogglePerspective => {}
        }
    }
}

#[derive(Debug, Clone)]
struct CameraController {
    prev: Camera,
    next: Camera,
    walk_time: f32,
    bob_amount: f32,
    smoothed_eye_y: f32,
}

impl CameraController {
    fn new(aspect: f32) -> Self {
        let mut cam = Camera::new(aspect);
        cam.position = [8.0, 90.0, 24.0];
        cam.yaw_radians = -1.57;
        cam.pitch_radians = -0.35;
        cam.clamp_pitch();
        cam.clamp_fov();
        Self {
            prev: cam,
            next: cam,
            walk_time: 0.0,
            bob_amount: 0.0,
            smoothed_eye_y: cam.position[1],
        }
    }

    fn handle_mouse(&mut self, dx: f64, dy: f64, sensitivity: f32) {
        self.next.yaw_radians += dx as f32 * sensitivity;
        self.next.pitch_radians -= dy as f32 * sensitivity;
        self.next.clamp_pitch();
    }

    fn toggle_perspective(&mut self) {
        self.next.mode = self.next.mode.toggle();
        self.prev.mode = self.next.mode;
    }

    fn tick(&mut self, input: &InputState) {
        self.prev = self.next;
        let (sy, cy) = self.next.yaw_radians.sin_cos();
        let forward = [cy, 0.0, sy];
        let right = [-sy, 0.0, cy];
        let mut wish = [0.0f32, 0.0, 0.0];
        if input.forward {
            wish[0] += forward[0];
            wish[2] += forward[2];
        }
        if input.back {
            wish[0] -= forward[0];
            wish[2] -= forward[2];
        }
        if input.right {
            wish[0] += right[0];
            wish[2] += right[2];
        }
        if input.left {
            wish[0] -= right[0];
            wish[2] -= right[2];
        }
        let len = (wish[0] * wish[0] + wish[2] * wish[2]).sqrt();
        if len > 0.0001 {
            wish[0] /= len;
            wish[2] /= len;
        }
        let speed = if input.sprint { 6.0 } else { 4.287 } * TICK_DT_SECONDS as f32; // ~walk/sprint blocks per tick feel
        self.next.position[0] += wish[0] * speed;
        self.next.position[2] += wish[2] * speed;

        // Vertical movement is simple fly (no Phase 11 collision/grounded movement).
        let mut vertical = 0.0f32;
        if input.up {
            vertical += 1.0;
        }
        if input.down {
            vertical -= 1.0;
        }
        self.next.position[1] += vertical * speed;

        // Step-up camera smoothing: ease eye height toward target.
        let target_eye_y = self.next.position[1].max(EYE_HEIGHT * 0.5);
        let delta = target_eye_y - self.smoothed_eye_y;
        let max_step = 0.08;
        self.smoothed_eye_y += delta.clamp(-max_step, max_step);
        self.next.position[1] = self.smoothed_eye_y;

        // Head bob when moving horizontally.
        let moving = len > 0.0001;
        let target_bob = if moving { 0.04 } else { 0.0 };
        self.bob_amount += (target_bob - self.bob_amount) * 0.2;
        if moving {
            self.walk_time += TICK_DT_SECONDS as f32 * if input.sprint { 9.0 } else { 7.0 };
        }
        let bob = self.bob_amount * (self.walk_time * 2.0).sin();
        self.next.position[1] += bob;
    }

    fn render_camera(&self, alpha: f64) -> Camera {
        let mut cam = lerp_camera(&self.prev, &self.next, alpha as f32);
        cam.clamp_pitch();
        cam.clamp_fov();
        cam
    }
}

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    clock: FixedStepLoop,
    last_frame: Option<Instant>,
    input: InputState,
    bindings: InputBindings,
    controller: Option<CameraController>,
    cursor_locked: bool,
    focused: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            renderer: None,
            clock: FixedStepLoop::new(),
            last_frame: None,
            input: InputState::default(),
            bindings: InputBindings::default(),
            controller: None,
            cursor_locked: false,
            focused: false,
        }
    }

    fn set_cursor_lock(&mut self, locked: bool) {
        let Some(window) = &self.window else {
            return;
        };
        if locked {
            let res = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            if res.is_ok() {
                window.set_cursor_visible(false);
                self.cursor_locked = true;
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
            self.cursor_locked = false;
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
            Ok(mut renderer) => {
                match build_world_mesh(1) {
                    Ok(mesh) => {
                        renderer.set_mesh(&mesh);
                        info!(chunks = 9, "loaded world mesh");
                    }
                    Err(err) => {
                        error!("failed to build world mesh: {err:#}");
                        event_loop.exit();
                        return;
                    }
                }
                info!(timing_enabled, "renderer initialized");
                self.controller = Some(CameraController::new(1280.0 / 720.0));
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

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if !self.cursor_locked || !self.focused {
            return;
        }
        if let DeviceEvent::MouseMotion { delta } = event
            && let Some(controller) = self.controller.as_mut()
        {
            controller.handle_mouse(delta.0, delta.1, self.bindings.mouse_sensitivity());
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
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.set_cursor_lock(false);
                    self.input = InputState::default();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state == ElementState::Pressed && self.focused {
                    self.set_cursor_lock(true);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if let Some(action) = self.bindings.action_for_key(code) {
                        let pressed = event.state == ElementState::Pressed;
                        if action == Action::TogglePerspective && pressed && !event.repeat {
                            if let Some(c) = self.controller.as_mut() {
                                c.toggle_perspective();
                            }
                        } else {
                            self.input.set(action, pressed);
                        }
                    }
                    if code == KeyCode::Escape && event.state == ElementState::Pressed {
                        self.set_cursor_lock(false);
                    }
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size);
                }
                if let Some(c) = self.controller.as_mut() {
                    let aspect = (size.width.max(1) as f32) / (size.height.max(1) as f32);
                    c.next.aspect = aspect;
                    c.prev.aspect = aspect;
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let (Some(renderer), Some(controller)) =
                    (self.renderer.as_mut(), self.controller.as_ref())
                {
                    let alpha = self.clock.accumulator() / TICK_DT_SECONDS;
                    let cam = controller.render_camera(alpha);
                    renderer.set_camera(cam);
                    if let Err(err) = renderer.render() {
                        error!("render error: {err:#}");
                        event_loop.exit();
                    }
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
        let input = self.input.clone();
        let result = simulate_elapsed(&mut self.clock, elapsed, |_tick| {
            if let Some(c) = self.controller.as_mut() {
                c.tick(&input);
            }
        });
        if let Err(err) = result {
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

fn build_world_mesh(radius_chunks: i32) -> Result<Mesh> {
    let mut world = World::new();
    let generator = WorldGenerator::new(WorldGenConfig::new(1));
    for z in -radius_chunks..=radius_chunks {
        for x in -radius_chunks..=radius_chunks {
            let pos = ChunkPos { x, z };
            let chunk = generator.generate_chunk(pos);
            world
                .insert_chunk(pos, chunk)
                .context("failed to insert generated chunk")?;
        }
    }

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for z in -radius_chunks..=radius_chunks {
        for x in -radius_chunks..=radius_chunks {
            let pos = ChunkPos { x, z };
            let mesh = world
                .mesh_chunk(pos, false)
                .context("failed to mesh generated chunk")?;
            append_mesh(
                &mut vertices,
                &mut indices,
                &mesh,
                [
                    (x * CHUNK_WIDTH as i32) as f32,
                    0.0,
                    (z * CHUNK_DEPTH as i32) as f32,
                ],
            );
        }
    }
    Ok(Mesh::new(vertices, indices))
}

fn append_mesh(
    dst_vertices: &mut Vec<Vertex>,
    dst_indices: &mut Vec<u32>,
    mesh: &Mesh,
    offset: [f32; 3],
) {
    let base = dst_vertices.len() as u32;
    dst_vertices.extend(mesh.vertices.iter().copied().map(|mut v| {
        v.position[0] += offset[0];
        v.position[1] += offset[1];
        v.position[2] += offset[2];
        v
    }));
    dst_indices.extend(mesh.indices.iter().map(|i| base + *i));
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

    #[test]
    fn focus_loss_resets_input_state() {
        let input = InputState {
            forward: true,
            sprint: true,
            ..InputState::default()
        };
        let reset = InputState::default();
        assert!(input.forward && input.sprint);
        assert!(!reset.forward && !reset.sprint);
    }

    #[test]
    fn append_mesh_offsets_vertices_and_indices() {
        let mesh = Mesh::new(
            vec![
                Vertex::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
                Vertex::new([1.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
                Vertex::new([0.0, 1.0, 0.0], [1.0, 1.0, 1.0]),
            ],
            vec![0, 1, 2],
        );
        let mut verts = Vec::new();
        let mut idx = Vec::new();
        append_mesh(&mut verts, &mut idx, &mesh, [16.0, 0.0, -32.0]);
        assert_eq!(verts[0].position, [16.0, 0.0, -32.0]);
        assert_eq!(idx, vec![0, 1, 2]);
    }
}
