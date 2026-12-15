# Minecraft Rust Edition

Standalone Rust voxel engine. This repository is the engine only (no launcher/mod-loader scope). Reference version: Minecraft Java Edition 1.21.1.

## Workspace crates
- `core` — shared primitives (IDs, tick, errors), no window/GPU deps.
- `world` — world/chunk lifecycle and storage contracts.
- `voxel` — voxel/chunk data and meshing contracts.
- `renderer` — `wgpu` renderer (window surface + render pipeline).
- `client` — executable client (winit window + renderer).
- `server` — headless executable server bootstrap.
- `network` — transport/protocol contracts.
- `assets` — asset loading/metadata.
- `platform` — OS/platform integration boundary.

## Prerequisites
- Rust stable (see `rust-toolchain.toml`, MSVC toolchain on Windows).
- A GPU/driver with a `wgpu`-supported backend (Vulkan/Metal/DX12/OpenGL).

## Build and run
```powershell
cargo build --workspace
cargo run             # opens the game window and renders a triangle
cargo run -p server   # headless bootstrap
```

## Validation
```powershell
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Notes
- Read `AGENTS.md` before changing code.
- No Java-Edition compatibility claims without executable proof/tests.
- Architecture boundaries: `docs/ARCHITECTURE.md`. Roadmap: `ROADMAP.md`.

License: MIT OR Apache-2.0.
