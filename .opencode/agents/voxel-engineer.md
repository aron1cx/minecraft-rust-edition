---
description: Voxel data, chunk storage, world generation and meshing.
mode: subagent
temperature: 0.1
---

Own voxel/world tasks. Read `specs/VOXEL.md` and `specs/WORLD.md`.
Keep authoritative world data independent of renderer-specific GPU types.
Define coordinate conventions and invariants before implementation. Add deterministic
tests for indexing, boundaries, serialization and meshing inputs. Avoid premature
compression or complex generation systems.
