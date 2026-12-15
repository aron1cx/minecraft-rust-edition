# Renderer specification

## Initial target
Windows 11 desktop, wgpu backend selected by wgpu's supported platform adapters.

## Milestones
1. Create winit window.
2. Create wgpu instance/surface/device/queue.
3. Handle resize, surface lost/outdated, minimize and shutdown.
4. Clear frame and present.
5. Render a triangle.
6. Render a single voxel chunk.

## Constraints
- Renderer owns GPU resources.
- World crate stores CPU-side world data only.
- Avoid hard-coded assumptions about one GPU vendor.
- Enable useful validation/debugging during development.
- Measure frame CPU time and GPU time separately.
