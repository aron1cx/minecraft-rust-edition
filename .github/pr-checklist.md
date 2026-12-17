## Pull Request Checklist (MRE)

Before requesting review:

- [ ] Scope is a small vertical slice; crate boundaries remain explicit.
- [ ] Read relevant `AGENTS.md` / `docs/ARCHITECTURE.md` / `specs/*.md` for the change.
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo check --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] Added/updated tests for deterministic logic or regression fixes (or explained why not).
- [ ] No secrets, logs with secrets, or build artifacts committed.
- [ ] No new dependencies without justification; no `unsafe` without safety rationale + tests.
- [ ] No Java Edition compatibility claims without executable tests.
