# Roadmap

## Phase 0 — Foundation & Rendering (complete)
- [x] Workspace + shared deps configured (Rust 2024, stable).
- [x] `winit` window created (Univee), clean close handling.
- [x] `wgpu` surface/device/queue + render pipeline.
- [x] First frame: colored triangle rendered.
- [x] Resize reconfigures surface; render errors handled (no panic).
- [x] Baseline tests (`core` tick primitives, `platform`, renderer shader smoke check).
- [x] Manual smoke: `cargo run` starts the Univee window and initializes wgpu (Vulkan warnings from third-party layers are non-fatal).

## Phase 1 — Core engine & state
- Fixed-step tick loop integrated with client/server.
- Chunk/world state skeleton in `world`/`voxel`.

## Phase 2 — Voxel & meshing
- Voxel/chunk data model, greedy meshing, basic world generation.

## Phase 3 — Interaction & polish
- Camera/input, asset loading, profiling, and rendering polish.

Notes: scope stays within the engine (no launcher/mod-loader). Compatibility claims require executable proof.
