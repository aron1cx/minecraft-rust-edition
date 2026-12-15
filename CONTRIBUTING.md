# Contributing to Minecraft Rust Edition (MRE)

Thank you for your interest in contributing! This document outlines the guidelines and processes for contributing to MRE.

## Code Style & Quality

All code must pass the following checks before being merged:

```powershell
cargo fmt --all --check    # Formatting
cargo check --workspace    # Type checking
cargo clippy --workspace --all-targets  # Linting
cargo test --workspace     # Testing
```

### Rust Edition

- Use Rust 2024 edition
- Follow the Rust style guide (rustfmt)
- Enable `clippy` warnings as errors in CI
- Write tests for deterministic logic and regression fixes

## Pull Request Process

1. **Fork** the repository
2. **Create a branch** from `main`:
   ```powershell
   git checkout main
   git pull origin main
   git checkout -b feature/your-feature-name
   ```
3. **Make your changes** following the architecture constraints in `AGENTS.md`
4. **Run validation**: All checks must pass locally
5. **Push to branch**:
   ```powershell
   git add .
   git commit -m "feat: describe your change"
   git push origin feature/your-feature-name
   ```
6. **Open a Pull Request** with a clear description

## Commit Message Guidelines

Use conventional commits format:

- `feat:` New feature
- `fix:` Bug fix  
- `docs:` Documentation changes
- `refactor:` Code refactoring
- `test:` Test additions/updates
- `chore:` Build process or auxiliary tool changes

Example:
```
feat(core): add tick synchronization primitives
```

## Architecture Constraints

See `AGENTS.md` for architecture constraints and agent delegation rules. Key points:

- Keep client/server boundaries explicit
- No unsafe Rust without documented safety arguments
- Avoid unnecessary dependencies
- Maintain minimal public APIs
- Never change branches or force-push without explicit permission

## Reporting Issues

When reporting bugs or issues:

1. Check existing issues first
2. Provide a minimal reproduction case
3. Include your OS, Rust version, and steps to reproduce
4. Attach relevant logs or error messages

## Security

See `SECURITY.md` for security policies and vulnerability reporting procedures.

---

*Last updated: December 15, 2026*
