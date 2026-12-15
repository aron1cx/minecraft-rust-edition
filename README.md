# Minecraft Rust Edition (MRE)

A standalone Rust voxel-engine project with a clean architecture for client/server development. MRE is not a Java-to-Rust rewrite; it's an independent engine designed from the ground up.

## Architecture

MRE uses a modular crate-based architecture:

- **core**: Shared primitives, errors, IDs, and tick abstractions
- **world**: World/chunk lifecycle and storage interfaces  
- **voxel**: Voxel definitions, chunk representation, meshing inputs/outputs
- **renderer**: GPU-facing rendering implementation (wgpu)
- **client**: Executable client composition
- **server**: Headless executable server composition
- **network**: Transport/protocol abstractions
- **assets**: Asset loading and metadata management
- **platform**: OS/platform integration

## Getting Started

### Prerequisites

- Rust 1.85+ (checked via `rustup show`)
- OpenCode IDE with context7 MCP connected
- LM Studio or compatible local LLM provider

### Clone/Setup

```powershell
git clone <repository-url>
cd minecraft-rust-edition
cargo check --workspace
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets
```

## Project Structure

```
minecraft-rust-edition/
├── Cargo.toml                    # Workspace configuration
├── README.md                     # This file
├── AGENTS.md                     # Agent instructions for OpenCode
├── opencode.json                 # OpenCode configuration
├── .github/workflows/rust.yml    # CI/CD pipeline
├── crates/                       # 9 workspace crates (see above)
│   ├── core/src/lib.rs
│   ├── world/src/lib.rs
│   ├── voxel/src/lib.rs
│   ├── renderer/src/lib.rs
│   ├── client/src/main.rs
│   ├── server/src/main.rs
│   ├── network/src/lib.rs
│   ├── assets/src/lib.rs
│   └── platform/src/lib.rs
├── docs/                         # Documentation (coming soon)
└── specs/                        # Technical specifications (coming soon)
```

## Development Workflow

1. **Validate changes**: Run the full validation suite before committing:
   ```powershell
   cargo fmt --all --check
   cargo check --workspace
   cargo clippy --workspace --all-targets
   cargo test --workspace
   ```

2. **Use OpenCode agents**: See `AGENTS.md` for agent instructions and delegation patterns.

3. **CI/CD**: GitHub Actions automatically runs format, check, test, and clippy on push/pull request.

## License

MIT OR Apache-2.0 (see each crate's individual license in Cargo.toml)

---

*Last updated: December 15, 2026*
