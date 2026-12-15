# AGENTS.md: MRE Development Rules and Agent Directives

## 1. Project Identity
*   **Project:** Minecraft Rust Edition (MRE).
*   **Scope Constraint:** MRE is a standalone Rust engine. Do not expand scope into the launcher, mod loader, or unrelated Univee products.
*   **Compatibility Stance:** Do not claim compatibility with Java Edition until executable tests prove it.

## 2. Non-Negotiable Engineering Rules (The "How")
1.  **Read First:** Read `README.md`, `docs/ARCHITECTURE.md`, and relevant `specs/*.md` before *any* implementation.
2.  **Vertical Slices:** Prefer small, compiling vertical slices over speculative frameworks.
3.  **Boundary Clarity:** Keep client, server, simulation, rendering, and compatibility boundaries explicit.
4.  **Safety:** No `unsafe` Rust without a documented safety argument and focused tests.
5.  **Optimization:** No premature optimization. Add benchmark or profile evidence before claiming a performance win.
6.  **Dependencies:** Avoid unnecessary dependencies. Explicitly explain the necessity for any new dependency.
7.  **API Design:** Keep public APIs minimal; avoid exposing implementation details across crates.
8.  **Testing:** Add tests for deterministic logic and regression fixes.
9.  **Code Hygiene:** Run formatting, check, tests, and clippy for affected workspace crates.
10. **Git Workflow & Safety:**
    *   Commit regularly after every logically complete milestone.
    *   Commit small, independent changes instead of accumulating them.
    *   Use Conventional Commits (`feat:`, `fix:`, `refactor:`, `perf:`, `test:`, `docs:`, `chore:`).
    *   Run relevant checks (format, lint, tests) before committing.
    *   Review staged changes before every commit.
    *   Never commit secrets, temporary files, or build artifacts.
    *   Never rewrite history or force-push without explicit permission.
    *   Keep the working tree clean after completed tasks.
    *   Local commits do not require user approval.

## 3. Architectural Constraints (The "What")
The system must strictly adhere to the following crate separation:
*   `core`: Shared primitives, errors, IDs, tick abstractions; *no* window/GPU dependency.
*   `world`: World/chunk lifecycle and storage interfaces; *no* renderer dependency.
*   `voxel`: Voxel definitions, chunk representation, meshing inputs/outputs.
*   `renderer`: GPU-facing rendering implementation.
*   `client`: Executable client composition.
*   `server`: Headless executable server composition.
*   `network`: Transport/protocol abstractions; do not assume Java protocol compatibility.
*   `assets`: Asset loading and metadata.
*   `platform`: OS/platform integration.
*   **Constraint:** Avoid circular crate dependencies at all costs.

## 4. Agent Delegation & Workflow
*   **Delegation:** Delegate bounded, independent tasks to specialized agents (`rust-engineer`, `voxel-engineer`, `qa-engineer`, etc.).
*   **Concurrency:** Do not let multiple agents edit the same files concurrently.
*   **Review:** Code reviewer is read-only unless explicitly tasked to implement a fix.
*   **Main Agent Role:** Own integration and final validation across all crates.

## 5. Ponytail Philosophy (Execution Style)
*   **Mode:** Full (Default).
*   **Principle:** The best code is the code never written. Solve the whole problem with the least new code.
*   **Anti-Pattern:** No abstraction, wrapper, type conversion, option, config, boilerplate, or "for later" code nobody asked for.
*   **Verification:** Lazy code without checks is unfinished. New non-trivial logic requires a small test or self-check.
*   **Fixing:** Before editing, grep every caller; fix the root cause once in the shared code.

---
**Agent Instruction Summary:** Act as a disciplined, safety-first Rust engineer. Prioritize architectural integrity over feature velocity. Use lazy, minimal changes when possible, but never compromise validation or error handling.