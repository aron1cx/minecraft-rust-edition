# World specification

- World coordinates and chunk coordinates must use documented integer types.
- Chunk dimensions must be a named constant/configuration, not duplicated literals.
- World storage is authoritative and independent of rendering.
- Chunk lifecycle states must be explicit.
- Generation must be deterministic from a world seed and coordinates.
- Persistence format must be versioned before being considered stable.
