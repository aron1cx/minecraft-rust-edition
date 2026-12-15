# Architecture Decision Records

Record important decisions here using:
- Context
- Decision
- Alternatives considered
- Consequences
- Revisit conditions

## ADR-0001: Standalone Rust engine
Status: Accepted
Context: The project is an independent engine, not a Java Edition decompilation.
Decision: Minecraft Rust Edition is a native Rust engine with explicit
compatibility adapters, not a direct port of Minecraft Java internals. The
launcher and mod loader are separate products and out of scope here.
Consequences: Compatibility is adapter-based and must be proven with fixtures;
no compatibility claim is implied by engine architecture alone.

## ADR-0002: Reference version
Status: Accepted
Context: Faithful recreation needs one fixed behavioral and visual target;
mixing mechanics across versions would make tests ambiguous.
Decision: Minecraft Java Edition 1.21.1 is the reference version for blocks,
items, mechanics, world generation, visuals and audio until an ADR changes it.
Consequences: Version-specific constants must be verified against a legitimate
1.21.1 installation before use. Asset acquisition must come from a licensed
installation (Phase 23); no proprietary assets are stored in this repository.
Revisit: only by a new ADR with a migration plan and updated fixtures.
