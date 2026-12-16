//! Asset loading and metadata.
//!
//! This crate defines the contract for locating a legitimate Minecraft
//! Java Edition 1.21.1 asset root. It does not bundle proprietary assets.

use std::fmt;
use std::path::{Path, PathBuf};

/// Pinned reference version for asset compatibility.
pub const REFERENCE_ASSET_VERSION: &str = "1.21.1";

/// A required asset path relative to an asset root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredAsset {
    pub relative_path: &'static str,
    pub kind: &'static str,
}

/// Manifest of assets required by MRE for a specific reference version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetManifest {
    pub version: &'static str,
    pub required: &'static [RequiredAsset],
}

/// Minimal 1.21.1 manifest contract. Paths are relative to the asset root
/// (the directory that contains `assets/`).
pub const MANIFEST_1_21_1: AssetManifest = AssetManifest {
    version: REFERENCE_ASSET_VERSION,
    required: &[
        RequiredAsset {
            relative_path: "assets/minecraft/blockstates/stone.json",
            kind: "blockstate",
        },
        RequiredAsset {
            relative_path: "assets/minecraft/models/block/block.json",
            kind: "block_model",
        },
        RequiredAsset {
            relative_path: "assets/minecraft/models/block/stone.json",
            kind: "block_model",
        },
        RequiredAsset {
            relative_path: "assets/minecraft/textures/block/stone.png",
            kind: "texture",
        },
    ],
};

/// A validated asset root location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRoot {
    path: PathBuf,
}

impl AssetRoot {
    /// Uses an explicit path if provided, otherwise the `MRE_ASSET_ROOT`
    /// environment variable. Returns an actionable error when no root can be
    /// discovered or the path is invalid.
    pub fn discover(explicit: Option<&Path>) -> Result<Self, AssetError> {
        let from_env = std::env::var_os("MRE_ASSET_ROOT").map(PathBuf::from);
        let path = explicit
            .map(PathBuf::from)
            .or(from_env)
            .ok_or_else(|| AssetError::NotFound {
                searched: vec![
                    "explicit path (none provided)".to_owned(),
                    "MRE_ASSET_ROOT environment variable (unset)".to_owned(),
                ],
                hint: "pass --assets <path> or set MRE_ASSET_ROOT to a legitimate Minecraft 1.21.1 assets root (directory containing assets/minecraft/).".to_owned(),
            })?;
        Self::from_path(path)
    }

    /// Validates that `path` exists and looks like an asset root.
    pub fn from_path(path: PathBuf) -> Result<Self, AssetError> {
        if !path.exists() {
            return Err(AssetError::NotFound {
                searched: vec![path.display().to_string()],
                hint: "provide a path to a legitimate Minecraft 1.21.1 assets root (directory containing assets/minecraft/).".to_owned(),
            });
        }
        if !path.is_dir() {
            return Err(AssetError::InvalidRoot {
                path,
                reason: "asset root must be a directory".to_owned(),
            });
        }
        let minecraft = path.join("assets").join("minecraft");
        if !minecraft.is_dir() {
            return Err(AssetError::InvalidRoot {
                path,
                reason: "missing assets/minecraft directory; expected a Minecraft assets root"
                    .to_owned(),
            });
        }
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Verifies every required manifest entry exists under this root.
    pub fn validate_manifest(&self, manifest: &AssetManifest) -> Result<(), AssetError> {
        if manifest.version != REFERENCE_ASSET_VERSION {
            return Err(AssetError::VersionMismatch {
                expected: REFERENCE_ASSET_VERSION.to_owned(),
                found: manifest.version.to_owned(),
                hint: format!(
                    "MRE currently targets Minecraft Java Edition {REFERENCE_ASSET_VERSION}; update the manifest or the reference version ADR."
                ),
            });
        }
        for asset in manifest.required {
            let full = self.path.join(asset.relative_path);
            if !full.exists() {
                return Err(AssetError::MissingAsset {
                    relative_path: asset.relative_path.to_owned(),
                    kind: asset.kind.to_owned(),
                    expected_under: self.path.display().to_string(),
                    hint: "ensure the asset root points to a complete Minecraft 1.21.1 installation/assets directory; proprietary assets are not bundled with MRE.".to_owned(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    NotFound {
        searched: Vec<String>,
        hint: String,
    },
    InvalidRoot {
        path: PathBuf,
        reason: String,
    },
    MissingAsset {
        relative_path: String,
        kind: String,
        expected_under: String,
        hint: String,
    },
    VersionMismatch {
        expected: String,
        found: String,
        hint: String,
    },
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { searched, hint } => {
                write!(
                    f,
                    "asset root not found; searched: {}. {hint}",
                    searched.join("; ")
                )
            }
            Self::InvalidRoot { path, reason } => {
                write!(f, "invalid asset root {}: {reason}", path.display())
            }
            Self::MissingAsset {
                relative_path,
                kind,
                expected_under,
                hint,
            } => write!(
                f,
                "missing required {kind} asset '{relative_path}' under {expected_under}. {hint}"
            ),
            Self::VersionMismatch {
                expected,
                found,
                hint,
            } => {
                write!(
                    f,
                    "asset version mismatch: expected {expected}, found {found}. {hint}"
                )
            }
        }
    }
}

impl std::error::Error for AssetError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mre-assets-{name}-{nanos}-{id}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_placeholder(root: &Path, relative: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"placeholder").unwrap();
    }

    fn make_valid_root(name: &str) -> PathBuf {
        let root = temp_dir(name);
        fs::create_dir_all(root.join("assets/minecraft")).unwrap();
        for asset in MANIFEST_1_21_1.required {
            write_placeholder(&root, asset.relative_path);
        }
        root
    }

    #[test]
    fn manifest_is_pinned_to_reference_version() {
        assert_eq!(MANIFEST_1_21_1.version, REFERENCE_ASSET_VERSION);
        assert!(!MANIFEST_1_21_1.required.is_empty());
    }

    #[test]
    fn from_path_accepts_valid_root() {
        let root = make_valid_root("valid");
        let asset_root = AssetRoot::from_path(root.clone()).unwrap();
        assert_eq!(asset_root.path(), root.as_path());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn from_path_rejects_missing_directory() {
        let missing = std::env::temp_dir().join("mre-assets-missing-definitely");
        let err = AssetRoot::from_path(missing.clone()).unwrap_err();
        match err {
            AssetError::NotFound { searched, hint } => {
                assert!(searched[0].contains("mre-assets-missing-definitely"));
                assert!(hint.contains("1.21.1"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn from_path_rejects_root_without_minecraft_assets() {
        let root = temp_dir("no-minecraft");
        let err = AssetRoot::from_path(root.clone()).unwrap_err();
        match err {
            AssetError::InvalidRoot { path, reason } => {
                assert_eq!(path, root);
                assert!(reason.contains("assets/minecraft"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validate_manifest_reports_missing_asset_actionably() {
        let root = temp_dir("missing-asset");
        fs::create_dir_all(root.join("assets/minecraft")).unwrap();
        // Intentionally omit one required file.
        for asset in MANIFEST_1_21_1.required.iter().skip(1) {
            write_placeholder(&root, asset.relative_path);
        }
        let asset_root = AssetRoot::from_path(root.clone()).unwrap();
        let err = asset_root.validate_manifest(&MANIFEST_1_21_1).unwrap_err();
        match err {
            AssetError::MissingAsset {
                relative_path,
                kind,
                hint,
                ..
            } => {
                assert_eq!(relative_path, MANIFEST_1_21_1.required[0].relative_path);
                assert_eq!(kind, "blockstate");
                assert!(hint.contains("1.21.1"));
                assert!(hint.contains("not bundled"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validate_manifest_rejects_wrong_version_manifest() {
        let root = make_valid_root("wrong-version");
        let asset_root = AssetRoot::from_path(root.clone()).unwrap();
        let wrong = AssetManifest {
            version: "1.20.1",
            required: MANIFEST_1_21_1.required,
        };
        let err = asset_root.validate_manifest(&wrong).unwrap_err();
        match err {
            AssetError::VersionMismatch {
                expected,
                found,
                hint,
            } => {
                assert_eq!(expected, REFERENCE_ASSET_VERSION);
                assert_eq!(found, "1.20.1");
                assert!(hint.contains("1.21.1"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discover_uses_explicit_path() {
        let root = make_valid_root("discover");
        let asset_root = AssetRoot::discover(Some(root.as_path())).unwrap();
        assert_eq!(asset_root.path(), root.as_path());
        fs::remove_dir_all(root).unwrap();
    }
}
