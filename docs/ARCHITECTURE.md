# Architecture

## Product boundary
Minecraft Rust Edition is the native Rust engine product. Launcher/mod loader are separate products and out of scope.

## Runtime model
- Shared deterministic simulation/data crates (`core`, `world`, `voxel`) used by both client and server.
- `client` owns windowing, input, and rendering. It composes `renderer` + platform/window via `winit`.
- `server` is headless and authoritative. Rendering is never required to load/simulate a world.
- `renderer` depends on `wgpu`/`winit` types only at its boundary (surface from a window); no GPU types leak into world/network/core storage.

## Dependency direction
Executables depend on engine crates. Core/data crates must not depend on executables or GPU/windowing.
No circular crate dependencies.

## Rendering (Phase 0)
- `renderer::Renderer` owns the wgpu `Surface/Device/Queue/RenderPipeline`.
- The client drives the event loop (`winit 0.30` `ApplicationHandler`) and calls `resize`/`render`.
- A WGSL shader draws a single colored triangle (no vertex buffer) as the Phase 0 smoke frame.

## Compatibility strategy
Compatibility is an adapter boundary, not a promise of internal parity with Java Edition.
Independent layers (future): world/import-export formats; network protocol translation; resource/asset conversion; behavior/API compatibility. Each needs fixtures and explicit supported-version declarations.
