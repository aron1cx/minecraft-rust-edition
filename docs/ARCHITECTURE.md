# Architecture

## Product boundary
MRE is the native Rust engine product. The launcher and universal mod loader are
separate products and are out of scope for the initial engine bootstrap.

## Runtime model
The engine should share deterministic simulation/data crates between client and
server. The client owns windowing, input, audio and rendering. The server is headless
and authoritative. Rendering must never be required to load or simulate a world.

## Dependency direction
Executables depend on engine crates. Core/data crates must not depend on executables.
Avoid cycles. GPU types must not leak into world storage or network schemas.

## Compatibility strategy
Compatibility is an adapter boundary, not a promise that internal engine systems
match Java Edition. Define independent layers for:
- world/import-export formats;
- network protocol translation;
- resource and asset conversion;
- behavior/API compatibility (future research only).

Each layer needs fixtures and explicit supported-version declarations.

## Initial milestone
A window opens, wgpu initializes, a frame is presented, and a headless server
starts independently. A later milestone renders a single chunk.
