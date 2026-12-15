# Engine specification

## Goal
Create a minimal, testable runtime shared by client and server.

## Requirements
- Explicit lifecycle: initialize, tick/update, shutdown.
- Headless operation must not load windowing/GPU dependencies.
- Deterministic systems should accept explicit time/input rather than reading globals.
- Errors should be propagated with context; avoid unexplained unwraps in runtime paths.

## Not in scope
Plugin ABI, scripting runtime, universal mod loader, full game content.
