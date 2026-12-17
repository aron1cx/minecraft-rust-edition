# Minecraft Rust Edition вЂ” Development Roadmap

This document is the authoritative development plan for **Minecraft Rust Edition**. `AGENTS.md` defines the engineering rules; `docs/ARCHITECTURE.md` and `specs/*.md` define the boundaries and initial contracts.

## Product identity and scope

- The product name is **Minecraft Rust Edition**. "MRE" is never a product name, crate prefix, package prefix, namespace or brand.
- "Univee" is the organization behind the project and is only used for organizational attribution, never as the game or window title.
- Minecraft Rust Edition is an independent standalone product with its own architecture, roadmap and release lifecycle. Launcher and mod-loader products are out of scope; only engine-facing licensing/asset-acquisition contracts are built here (Phase 23).
- The goal is a faithful alternative implementation of the original Minecraft: original appearance, content and gameplay on a modern Rust engine. Fidelity takes priority over performance claims.

## Reference version

- **Minecraft Java Edition 1.21.1** is the behavioral and visual reference until this roadmap explicitly changes it.
- Version-specific constants (block IDs, data version, protocol, NBT/region schema, mechanic details) must be verified against a legitimate 1.21.1 installation before they are encoded. Do not mix mechanics from other versions unintentionally.
- Visual/audio assets must come from a legitimate installation through the Phase 23 acquisition boundary. Never bundle or redistribute proprietary Minecraft assets in this repository.

## Compatibility policy

Compatibility is an adapter boundary, not a promise of internal Java Edition parity. Any claim of world, resource-pack, datapack, protocol or server compatibility requires executable fixtures and tests. See `docs/COMPATIBILITY.md`.

## Status legend

- `[x]` вЂ” implemented, verified, and committed.
- `[~]` вЂ” active, in progress.
- `[!]` вЂ” blocked, with the blocker recorded on the task.
- `[ ]` вЂ” not started.

A task is only marked `[x]` after implementation, verification (tests, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, Clippy where applicable) and a pushed Conventional Commit.

## Audited starting state (Phase 0)

The workspace builds and renders a colored triangle. Verified on the current tree: `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` all exit 0. Do not rebuild this foundation.

---

## Phase 0 вЂ” Foundation and rendering smoke (complete)

**Objective:** A compiling Rust workspace with a real window and a GPU smoke frame.

- [x] Rust 2024 workspace with `core`, `world`, `voxel`, `renderer`, `client`, `server`, `network`, `assets`, `platform` and no circular dependencies.
- [x] `winit 0.30` client window with clean close/resize handling.
- [x] `wgpu` surface/device/queue, render pipeline and WGSL triangle.
- [x] Headless `server` bootstrap without GPU/window dependencies.
- [x] Baseline deterministic tests (core tick primitives, platform name, renderer shader smoke check).

**Technical considerations:** `renderer` owns GPU resources; world/core/network store CPU-side data only. Surface loss, timeout and OOM are handled without panics.

**Dependencies:** None (starting point).

**Acceptance criteria:** `cargo run` opens a window and presents a triangle; headless `cargo run -p server` starts and exits cleanly.

**Testing requirements:** Workspace format/check/test/Clippy green; manual window smoke performed.

---

## Phase 1 вЂ” Core runtime and reference baseline

**Objective:** Establish the deterministic simulation foundation shared by client and server, and pin the 1.21.1 reference.

- [x] Audit Phase 0 and pin Minecraft Java Edition 1.21.1 as the reference version in roadmap and ADRs.
- [x] Implement a deterministic fixed-step 20-TPS simulation clock in `core` with unit tests (20 ticks/second, accumulator, bounded catch-up, overflow and invalid-input errors).
- [x] Drive the headless `server` from the core clock with a bounded tick loop and tick-rate smoke check.
- [x] Drive the `client` frame loop from the core clock, separating simulation ticks from redraws.
- [x] Rename user-facing product strings from "Univee" to "Minecraft Rust Edition".
- [x] Define minimal `BlockId` and chunk-coordinate/storage contracts in `voxel` and `world` with deterministic tests.

**Technical considerations:** Minecraft's simulation tick is 50 ms (20 TPS). Time must be injected, never read from globals (`specs/ENGINE.md`). Accumulated real time must be bounded so a suspended window cannot cause an unbounded catch-up burst. Client/server share the same clock type; rendering never defines simulation truth.

**Dependencies:** Phase 0.

**Acceptance criteria:** A fixed 1.0 s of elapsed time delivered in frame-sized increments produces exactly 20 deterministic ticks; a single oversized delta is bounded to `MAX_TICKS_PER_ADVANCE` ticks; server ticks headlessly; client ticks independently of frame rate.

**Testing requirements:** Unit tests for accumulator boundaries, invalid/NaN/negative elapsed input and tick overflow; workspace checks green after each task.

---

## Phase 2 вЂ” Rendering engine (GPU foundation)

**Objective:** Replace the triangle smoke frame with a real 3D rendering substrate.

- [x] Perspective camera and view/projection matrices (right-handed, Minecraft-like FOV).
- [x] Vertex/index buffers, uniform buffers and bind groups.
- [x] Depth buffer, backface culling and correct surface reconfiguration.
- [x] A drawable test cube driven by CPU-side mesh data from `voxel`.
- [x] Frame CPU/GPU timing counters behind a debug flag (MRE_FRAME_TIMING).

**Technical considerations:** No GPU types leak into `world`/`core`/`voxel`/`network`. wgpu backend must remain vendor-agnostic. Validate shaders during development.

**Dependencies:** Phase 1 clock for frame timing; Phase 5 mesh output for real geometry.

**Acceptance criteria:** A textured cube renders with correct depth and culling; resize and surface loss recover without panics.

**Testing requirements:** Mesh data unit tests; manual visual smoke at multiple resolutions; workspace checks green.

---

## Phase 3 вЂ” Original asset loading and resource pipeline

**Objective:** Load original assets from a legitimate installation without bundling them.

- [x] Asset root discovery contract and manifest of required 1.21.1 assets.
- [x] Texture atlas builder with deterministic ordering and stable UV mapping.
- [x] Block/item model JSON parsing for the reference version.
- [x] Resource-pack layering order and override semantics.
- [x] Clear, actionable errors for missing or wrong-version assets.

**Technical considerations:** Asset acquisition stays separate from the engine (Phase 23). No proprietary bytes in the repository or test fixtures; tests use generated placeholders with the same shape.

**Dependencies:** Phase 2 renderer for atlas upload; Phase 23 for acquisition.

**Acceptance criteria:** With a legitimate 1.21.1 asset root, a texture atlas and block models load deterministically; missing assets produce a typed error.

**Testing requirements:** Atlas/model parser unit tests with generated fixtures; workspace checks green.

---

## Phase 4 вЂ” Voxel and block architecture

**Objective:** Faithful 1.21.1 block/block-state representation with deterministic IDs.

- [x] Block registry with stable names and versioned numeric IDs.
- [x] Block states (properties such as facing, half, age, waterlogged).
- [x] Block behavior hooks (hardness, harvest tool, light emission/absorption, collision shape key).
- [x] Item IDs and the blockв†”item mapping for placement.
- [x] Registry/state serialization with version tags.

**Technical considerations:** Prefer proven data-generation from the reference version over hand-maintained tables; every generated table needs provenance and a reproducibility test. Compact storage only after correctness.

**Dependencies:** Phase 1 contracts; Phase 3 model metadata for visual properties.

**Acceptance criteria:** Round-tripping block states is lossless; IDs remain stable across builds for the pinned version.

**Testing requirements:** Property/state round-trip tests, ID stability tests; workspace checks green.

---

## Phase 5 вЂ” Chunk system and meshing

**Objective:** CPU-side chunk storage and a correct naive mesher, then fidelity-preserving optimization.

- [x] Chunk storage with named dimension constants (16×H×16), palettes and section layout.
- [x] Neighbor-aware face culling including chunk boundaries.
- [x] Deterministic naive mesher producing vertex/index buffers.
- [x] Mesh caching keyed by chunk state and neighbor version.
- [x] Greedy meshing only where it preserves visible vanilla behavior, with parity tests against the naive mesher.

**Technical considerations:** `specs/VOXEL.md` requires a correct naive mesher first. Boundary faces must not leak across chunk edges. Avoid premature optimization without a profile.

**Dependencies:** Phase 4 block states; Phase 2 mesh draw path.

**Acceptance criteria:** A known chunk produces byte-identical mesh output across runs; meshing across chunk borders culls interior faces correctly.

**Testing requirements:** Boundary and determinism unit tests; naive-vs-greedy parity fixtures; workspace checks green.

---

## Phase 6 вЂ” Camera and player controls

**Objective:** First-person client control matching vanilla feel.

- [x] First-person and third-person camera modes with Minecraft-style FOV and pitch clamping.
- [x] Configurable keyboard/mouse bindings with vanilla-like defaults.
- [x] Pointer-lock handling and focus loss behavior.
- [x] Eye height, head bob, and step-up camera smoothing.
- [x] Client-side interpolation between simulation ticks.

**Technical considerations:** Input is explicit simulation input, not a global singleton. Render interpolation must not affect simulation truth.

**Dependencies:** Phase 2 camera, Phase 1 clock, Phase 11 collision for grounded movement.

**Acceptance criteria:** Smooth first-person movement; focus loss releases input cleanly; movement is tick-rate independent.

**Testing requirements:** Input mapping and interpolation unit tests; manual control smoke; workspace checks green.

---

## Phase 7 вЂ” World generation

**Objective:** Deterministic generation matching 1.21.1 terrain, biomes and features.

- [x] Seeded deterministic noise pipeline with versioned parameters.
- [x] Terrain density and biome placement for the reference version.
- [x] Caves, ore distribution and karst/noise caves.
- [x] Vegetation, structures placement and spawn biomes.
- [ ] Dimension-specific generators (overworld, nether, end) with matching 1.21.1 behavior.
- [ ] Generation fixtures captured from a legitimate reference installation.

**Technical considerations:** Generation must be a pure function of seed and coordinates so client and server agree. Do not assume Java's exact algorithm without verified fixtures.

**Dependencies:** Phase 4 blocks, Phase 5 chunk layout.

**Acceptance criteria:** The same seed and coordinates always produce the same chunk; fixture chunks match the reference within documented tolerance.

**Testing requirements:** Determinism and fixture-comparison tests; workspace checks green.

---

## Phase 8 вЂ” Chunk streaming and persistence

**Objective:** Async chunk loading/generation and versioned world storage.

- [x] Chunk lifecycle states (unloaded, queued, generating, generated, meshed, unloadable).
- [x] Worker-based generation and meshing queue with backpressure.
- [x] Radius-based streaming around the player with distance tiers.
- [x] Versioned region/anvil-compatible storage adapter design.
- [x] Dirty-chunk save scheduling and atomic writes.

**Technical considerations:** Never hold GPU resources in world storage. Persistence format must be versioned before being called stable. Preserve user changes on load failure.

**Dependencies:** Phase 5 mesher, Phase 7 generation, Phase 20 for Java world import fixture tests.

**Acceptance criteria:** Chunks stream without stalls; a saved/reloaded world reproduces block state; corrupt data fails with a typed error.

**Testing requirements:** Lifecycle and save/load round-trip tests, concurrency tests; workspace checks green.

---

## Phase 9 вЂ” Lighting and rendering fidelity

**Objective:** Vanilla-like sky light, block light and visual effects.

- [x] Sky light propagation and column-based skylight.
- [x] Block light propagation from emitters.
- [ ] Light map atlas and smooth lighting interpolation.
- [ ] Sky, clouds, fog, day/night color cycle and weather visuals.
- [ ] Ambient occlusion matching vanilla appearance.

**Technical considerations:** Lighting updates must be incremental and tick-bounded. Visual fidelity outranks faster approximate lighting; any optimization needs parity evidence.

**Dependencies:** Phase 3 assets, Phase 5 mesher, Phase 2 renderer.

**Acceptance criteria:** Reference screenshots match within documented tolerances at several times of day and weather states.

**Testing requirements:** Light propagation unit tests and visual regression fixtures; workspace checks green.

---

## Phase 10 вЂ” Entities and animations

**Objective:** Entity model/animation system using original models.

- [ ] Entity component storage with stable entity IDs.
- [ ] Loading and rendering original entity models.
- [ ] Skeleton/animation playback with vanilla timings.
- [ ] Entity interpolation and rotation smoothing.
- [ ] Client/server entity synchronization contract.

**Technical considerations:** Entity simulation is authoritative on the server; the client only interpolates. Do not invent substitute models when originals are available.

**Dependencies:** Phase 3 assets, Phase 6 camera, Phase 18 networking contract.

**Acceptance criteria:** Vanilla entity models animate at reference speed and interpolate smoothly between ticks.

**Testing requirements:** Animation timing tests and model-load tests; workspace checks green.

---

## Phase 11 вЂ” Physics and collision

**Objective:** Vanilla block collision, gravity and movement behavior.

- [ ] Axis-aligned bounding boxes and block collision shapes.
- [ ] Swept/resolved movement with step-up, sneak and sprint rules.
- [ ] Gravity, terminal velocity, water/lava buoyancy and falling damage.
- [ ] Piston/entity pushing and cramming behavior.
- [ ] Deterministic collision tests against fixed scenarios.

**Technical considerations:** Simulation runs at 20 TPS from the Phase 1 clock; collision order must be deterministic. Client prediction must be reconcilable with server authority.

**Dependencies:** Phase 4 block shapes, Phase 1 clock.

**Acceptance criteria:** Movement matches reference behavior on a documented scenario set; no pass-through at high speed.

**Testing requirements:** Geometry and movement regression tests; workspace checks green.

---

## Phase 12 вЂ” Gameplay mechanics

**Objective:** Core survival/creative systems faithful to 1.21.1.

- [ ] Health, hunger, saturation, exhaustion and regeneration rules.
- [ ] Damage types, invulnerability frames, armor and enchantment modifiers.
- [ ] Mining speed, tool requirements, durability and block drops.
- [ ] Experience, levels, enchanting and anvil behavior.
- [ ] Brewing, potions and status effects.
- [ ] Game modes, difficulty and game rules.

**Technical considerations:** All values must be sourced from the pinned reference and covered by tests; avoid mixing values from other versions.

**Dependencies:** Phase 4 blocks/items, Phase 11 physics, Phase 13 inventory.

**Acceptance criteria:** Documented gameplay scenarios (mining, hunger, damage, enchanting) match reference outcomes.

**Testing requirements:** Deterministic rule tests and scenario fixtures; workspace checks green.

---

## Phase 13 вЂ” Inventory, crafting and UI

**Objective:** Vanilla inventory, containers and HUD/GUI appearance.

- [ ] Player inventory, hotbar, off-hand and creative tabs.
- [ ] Container block entities (chest, furnace, hopper, shulker) with UI.
- [ ] Shaped/shapeless crafting, furnace smelting and recipe registry.
- [ ] HUD, menus, tooltips and GUI rendering with original textures.
- [ ] Deterministic item stack semantics (counts, damage, NBT).

**Technical considerations:** UI state is client-side presentation of authoritative server inventory state. GUI layout uses reference dimensions.

**Dependencies:** Phase 3 assets, Phase 4 items, Phase 18 networking.

**Acceptance criteria:** Recipe and stack behavior matches reference fixtures; HUD/GUI renders with original look and correct scaling.

**Testing requirements:** Recipe, stack and container unit tests; visual GUI smoke; workspace checks green.

---

## Phase 14 вЂ” Redstone and fluids

**Objective:** Vanilla redstone circuits and fluid behavior.

- [ ] Redstone wire power levels and connectivity.
- [ ] Comparators, repeaters, pistons, observers and block update semantics.
- [ ] Scheduled block ticks and update order faithful to the reference.
- [ ] Water/lava flow, source blocks and fluid tags.
- [ ] Performance-bounded redstone simulation with parity fixtures.

**Technical considerations:** Update order affects observable behavior; deterministic scheduling is required before optimization. Tick budget must be bounded.

**Dependencies:** Phase 4 blocks, Phase 1 clock, Phase 8 persistence.

**Acceptance criteria:** Reference redstone circuits behave identically; fluid spread matches fixture scenarios.

**Testing requirements:** Circuit and fluid scenario tests; workspace checks green.

---

## Phase 15 вЂ” Mobs and AI

**Objective:** Vanilla mob spawning, AI and trading.

- [ ] Mob spawning rules, biomes, light levels and caps.
- [ ] Pathfinding and goal-based AI for hostile/passive mobs.
- [ ] Mob-specific behaviors (creeper, zombie, skeleton, spider, etc.).
- [ ] Villager professions, trading and gossip.
- [ ] Mob drops and experience on death.

**Technical considerations:** AI decisions are server-authoritative and tick-bounded; pathfinding must be deterministic from world state and seed where applicable.

**Dependencies:** Phase 10 entities, Phase 11 physics, Phase 7 generation.

**Acceptance criteria:** Reference spawning/AI scenarios produce expected outcomes; pathfinding stays within tick budgets.

**Testing requirements:** Spawning and AI unit/integration tests; workspace checks green.

---

## Phase 16 вЂ” Structures, dimensions and world features

**Objective:** Generated structures and dimension travel.

- [ ] Structure templates and placement rules for 1.21.1.
- [ ] Loot tables and chest generation.
- [ ] Nether portals and coordinate scaling.
- [ ] End portal, strongholds and end dimension behavior.
- [ ] Dimension-specific lighting, fog and gameplay rules.

**Technical considerations:** Structure placement is a pure function of seed and chunk coordinates; loot rolls use seeded randomness.

**Dependencies:** Phase 7 generation, Phase 8 persistence, Phase 9 lighting.

**Acceptance criteria:** Structure locations/loot match reference fixtures; portal travel lands at the expected scaled coordinates.

**Testing requirements:** Placement and loot determinism tests; workspace checks green.

---

## Phase 17 вЂ” Audio and visual effects

**Objective:** Original sounds, music and particles.

- [ ] Ogg/Vorbis decoding and positional audio.
- [ ] Block/item/entity sound events with subtitles.
- [ ] Music and biome ambient sounds.
- [ ] Particle system with vanilla particle types.
- [ ] Damage, rain and environmental visual effects.

**Technical considerations:** Audio assets come from the Phase 23 acquisition path; never bundle proprietary files. Audio must not block simulation ticks.

**Dependencies:** Phase 3 assets, Phase 10 entities, Phase 9 visuals.

**Acceptance criteria:** Reference sound/particle events trigger at the right time and position.

**Testing requirements:** Event mapping tests and manual audio/visual smoke; workspace checks green.

---

## Phase 18 вЂ” Multiplayer and networking

**Objective:** Server-authoritative protocol with a versioned, bounded message format.

- [ ] Transport abstraction independent of application protocol.
- [ ] Handshake/login state machine and version negotiation.
- [ ] Chunk, block update, entity and player state synchronization.
- [ ] Input/latency compensation and reconciliation.
- [ ] Timeout, disconnect and backpressure handling (`specs/NETWORK.md`).

**Technical considerations:** A custom protocol is not Java protocol compatibility. All messages are versioned and length-bounded; validate IDs, coordinates and state transitions.

**Dependencies:** Phase 1 clock, Phase 8 chunks, Phase 10 entities.

**Acceptance criteria:** Two clients stay in sync with authoritative server state under documented latency; malformed messages are rejected without panics.

**Testing requirements:** Protocol serde and state-machine tests, integration tests with simulated clients; workspace checks green.

---

## Phase 19 вЂ” Dedicated server

**Objective:** Headless, configurable server executable.

- [ ] Server config (seed, difficulty, spawn protection, view distance).
- [ ] Tick loop, chunk generation and world saves without window/GPU dependencies.
- [ ] Admin commands, permissions and remote console.
- [ ] Player join/leave lifecycle and kick/ban handling.
- [ ] Health/logging/observability endpoints.

**Technical considerations:** Server must never link windowing/GPU crates. Authoritative simulation is the only source of world truth.

**Dependencies:** Phase 1 clock, Phase 8 persistence, Phase 18 networking.

**Acceptance criteria:** A headless server runs a stable 20 TPS under a documented load profile and persists worlds across restarts.

**Testing requirements:** Headless integration tests and tick-rate measurement; workspace checks green.

---

## Phase 20 вЂ” Java Edition compatibility

**Objective:** Verified compatibility adapters, not internal parity claims.

- [ ] 1.21.1 world import/export adapter with fixture worlds.
- [ ] Resource-pack conversion/validation adapter.
- [ ] Datapack loading and validation adapter.
- [ ] Java protocol proxy/translation research and bounded implementation.
- [ ] Published support matrix with explicit versions and limitations.

**Technical considerations:** Each track needs a scope document, fixtures, automated tests and a support matrix. Licensing/Mojang terms require separate review. No compatibility claim without executable proof.

**Dependencies:** Phases 3, 8, 18, 19.

**Acceptance criteria:** Fixture worlds/packs load with documented fidelity; unsupported cases fail with typed errors.

**Testing requirements:** Fixture-driven integration tests per track; workspace checks green.

---

## Phase 21 вЂ” Bedrock compatibility research

**Objective:** Research Bedrock as a separate compatibility target.

- [ ] Document Bedrock world/protocol/asset differences from Java.
- [ ] Determine feasible shared-core components.
- [ ] Prototype read-only Bedrock world inspection with fixtures.
- [ ] Publish a feasibility decision and scope boundary.

**Technical considerations:** Bedrock is a separate target; do not mix its mechanics into the Java reference. No claims of support without tests.

**Dependencies:** Phase 20 adapter patterns.

**Acceptance criteria:** A written feasibility report and a read-only fixture test exist.

**Testing requirements:** Fixture parser tests; workspace checks green.

---

## Phase 22 вЂ” Modding and datapack compatibility

**Objective:** Compatibility layers for existing modding ecosystems, researched before implementation.

- [ ] Catalog target ecosystems and their 1.21.1 APIs.
- [ ] Define a stable engine-side extension boundary that does not expose internals.
- [ ] Datapack namespace/resource resolution.
- [ ] Prototype adapter with a small permissionless test mod/datapack.
- [ ] Security and versioning policy for extensions.

**Technical considerations:** No universal mod loader or plugin ABI is in scope for the engine itself. Keep public APIs minimal (`AGENTS.md`).

**Dependencies:** Phases 20, 4, 13.

**Acceptance criteria:** A documented extension boundary and a working prototype adapter exist with tests.

**Testing requirements:** Adapter integration tests and API stability tests; workspace checks green.

---

## Phase 23 вЂ” Launcher and licensing integration (engine boundary only)

**Objective:** Licensing-aware asset acquisition kept separate from the engine.

- [ ] Detect legitimate Minecraft installations and required 1.21.1 version.
- [ ] Verify asset availability and integrity without bypassing authentication.
- [ ] Acquire original assets from legitimate installs or authorized endpoints.
- [ ] Clear typed errors for missing assets or unmet license requirements.
- [ ] License/auth integration designed to evolve independently of the engine.
- [ ] Document applicable licensing and distribution requirements.

**Technical considerations:** The launcher product itself is out of scope (`AGENTS.md`). Do not invent an unofficial licensing API or bypass Microsoft/Mojang authentication. Never bundle or redistribute proprietary assets.

**Dependencies:** Phase 3 asset contracts, Phase 20 licensing review.

**Acceptance criteria:** With a legitimate installation, required assets are acquired and loaded; without one, the game exits with an actionable error.

**Testing requirements:** Acquisition contract tests using generated placeholders; no proprietary bytes in fixtures; workspace checks green.

---

## Phase 24 вЂ” Performance optimization

**Objective:** Measure, then optimize without changing observable behavior.

- [ ] Establish target workloads and record hardware/compiler/profile/resolution.
- [ ] Separate CPU frame, GPU frame, simulation tick, generation and meshing timings.
- [ ] Profile chunk generation/meshing/upload and tick hotspots.
- [ ] Optimize only with before/after measurements and parity tests.
- [ ] Memory-usage tracking and allocation reduction where measured.

**Technical considerations:** No optimization claim without reproducible measurements (`docs/PERFORMANCE.md`). Fidelity regressions block promotion.

**Dependencies:** Phases 19, 5, 7, 9.

**Acceptance criteria:** Documented benchmark improvements with unchanged behavior fixtures.

**Testing requirements:** Benchmark runs and parity fixtures; workspace checks green.

---

## Phase 25 вЂ” Cross-platform support

**Objective:** Run on Windows, Linux and macOS without vendor assumptions.

- [ ] Platform abstraction for paths, input and windowing (`platform`).
- [ ] CI builds for supported targets.
- [ ] wgpu backend validation on each target.
- [ ] Asset-root discovery per platform.
- [ ] Documented platform support matrix and known limitations.

**Technical considerations:** Keep platform-specific code behind the `platform` crate. No hard-coded GPU vendor assumptions.

**Dependencies:** Phases 23, 2, 19.

**Acceptance criteria:** Client and server build and run on each documented target.

**Testing requirements:** CI builds and smoke runs per target; workspace checks green.

---

## Phase 26 вЂ” Testing and release engineering

**Objective:** Repeatable verification and release process.

- [ ] Unit/integration coverage в‰Ґ80% for deterministic logic.
- [ ] Fixture suite for fidelity-sensitive behavior (blocks, generation, mechanics, visuals).
- [ ] E2E smoke flows for client startup, world load and multiplayer join.
- [ ] Security review, secret scan and dependency audit before releases.
- [ ] Versioned changelog and release checklist.

**Technical considerations:** Compatibility claims require executable evidence. Never commit secrets, credentials build artifacts or proprietary assets.

**Dependencies:** All previous phases.

**Acceptance criteria:** A release candidate passes the full verification matrix with evidence recorded.

**Testing requirements:** Full workspace checks, coverage report, E2E suite and security review; target acceptance recorded separately from local checks.

---

## Execution order

Work strictly by dependency: Phase 0 в†’ 1 в†’ 2/4 (parallel contracts) в†’ 3/5 в†’ 6/7/8 в†’ 9/11 в†’ 10/12/13 в†’ 14/15/16 в†’ 17/18/19 в†’ 20/21/22/23 в†’ 24/25 в†’ 26. Within each phase, complete the lowest unfinished task first, verify it, update this file, commit and push, then continue.




