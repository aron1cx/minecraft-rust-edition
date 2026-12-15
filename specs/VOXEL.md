# Voxel specification

Initial scope:
- Stable block/voxel identifiers.
- Compact chunk storage only after correctness baseline.
- Explicit face/neighbor boundary handling.
- CPU-side mesh input/output types.
- Deterministic tests for indexing and boundary cases.

Do not start with greedy meshing, compression, fluids, lighting or a full block
registry simultaneously. Establish a correct naive mesher first.
