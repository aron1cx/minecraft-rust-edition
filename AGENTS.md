# MRE Agent Instructions

## Project identity
- MRE means Minecraft Rust Edition.
- MRE is a standalone Rust engine, not a Moon project.
- Do not silently expand scope into the launcher, mod loader, or unrelated Univee products.
- Do not claim compatibility with Java Edition until there are executable tests proving it.

## Non-negotiable engineering rules
1. Read `README.md`, `docs/ARCHITECTURE.md`, and the relevant `specs/*.md` before implementation.
2. Prefer small, compiling vertical slices over speculative frameworks.
3. Keep client, server, simulation, rendering, and compatibility boundaries explicit.
4. No unsafe Rust without a documented safety argument and focused tests.
5. No premature optimization. Add a benchmark or profile evidence before claiming a performance win.
6. Avoid unnecessary dependencies. Explain why a new dependency is needed.
7. Keep public APIs minimal; avoid exposing implementation details across crates.
8. Add tests for deterministic logic and regression fixes.
9. Run formatting, check, tests, and clippy for affected workspace crates.
10. Never delete or rewrite user work, change branches, amend commits, force-push, or reset Git state without explicit permission.

## Architecture constraints
- `core`: shared primitives, errors, IDs, tick abstractions; no window/GPU dependency.
- `world`: world/chunk lifecycle and storage interfaces; no renderer dependency.
- `voxel`: voxel definitions, chunk representation, meshing inputs/outputs.
- `renderer`: GPU-facing rendering implementation.
- `client`: executable client composition.
- `server`: headless executable server composition.
- `network`: transport/protocol abstractions; do not assume Java protocol compatibility.
- `assets`: asset loading and metadata.
- `platform`: OS/platform integration.
- Avoid circular crate dependencies.

## Agent delegation
- Delegate bounded, independent tasks to specialized agents.
- Do not let multiple agents edit the same files concurrently.
- Researcher agents should return findings and citations, not modify production code.
- Code reviewer is read-only unless explicitly asked to implement a fix.
- Main agent owns integration and final validation.

## Workflow
For every non-trivial task:
1. State the goal and acceptance criteria.
2. Inspect relevant files and current Git status.
3. Propose a short plan.
4. Implement the smallest coherent change.
5. Test and report exact commands/results.
6. List known limitations and next step.

## Communication
Be concise. Distinguish facts, assumptions, and proposals. Never fabricate command output,
benchmark numbers, compatibility, or successful tests.
