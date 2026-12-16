//! Asset loading and metadata.
//!
//! This crate defines the contract for locating a legitimate Minecraft
//! Java Edition 1.21.1 asset root. It does not bundle proprietary assets.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

/// Pinned reference version for asset compatibility.
pub const REFERENCE_ASSET_VERSION: &str = "1.21.1";

const ASSET_VERSION_FILE: &str = "version.json";

#[derive(Debug, Deserialize)]
struct AssetVersionMetadata {
    #[serde(default)]
    id: Option<String>,
}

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

/// Minimal Minecraft 1.21.1 block/item model JSON shape.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BlockModel {
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub textures: BTreeMap<String, String>,
    #[serde(default)]
    pub elements: Vec<ModelElement>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ModelElement {
    pub from: [f32; 3],
    pub to: [f32; 3],
    #[serde(default)]
    pub faces: BTreeMap<String, ModelFace>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ModelFace {
    pub texture: String,
    #[serde(default)]
    pub uv: Option<[f32; 4]>,
    #[serde(default)]
    pub cullface: Option<String>,
}

/// Loads a block/item model JSON file.
pub fn load_model_json(path: &Path) -> Result<BlockModel, AssetError> {
    let text = std::fs::read_to_string(path).map_err(|reason| AssetError::ModelRead {
        path: path.to_path_buf(),
        reason: reason.to_string(),
    })?;
    parse_model_json_str(&text, path)
}

/// Parses a block/item model JSON string (used by generated-fixture tests).
pub fn parse_model_json_str(text: &str, source: &Path) -> Result<BlockModel, AssetError> {
    let model: BlockModel =
        serde_json::from_str(text).map_err(|reason| AssetError::ModelParse {
            path: source.to_path_buf(),
            reason: reason.to_string(),
        })?;
    validate_model(&model, source)?;
    Ok(model)
}

fn validate_model(model: &BlockModel, source: &Path) -> Result<(), AssetError> {
    let has_parent = model
        .parent
        .as_ref()
        .is_some_and(|parent| !parent.trim().is_empty());
    if !has_parent && model.elements.is_empty() {
        return Err(AssetError::ModelParse {
            path: source.to_path_buf(),
            reason: "model must declare a parent or at least one element".to_owned(),
        });
    }
    for (index, element) in model.elements.iter().enumerate() {
        for axis in 0..3 {
            if !(0.0..=16.0).contains(&element.from[axis])
                || !(0.0..=16.0).contains(&element.to[axis])
                || element.from[axis] > element.to[axis]
            {
                return Err(AssetError::ModelParse {
                    path: source.to_path_buf(),
                    reason: format!("element {index} has invalid coordinates on axis {axis}"),
                });
            }
        }
        if element.faces.is_empty() {
            return Err(AssetError::ModelParse {
                path: source.to_path_buf(),
                reason: format!("element {index} must declare at least one face"),
            });
        }
        for (name, face) in &element.faces {
            if face.texture.trim().is_empty() {
                return Err(AssetError::ModelParse {
                    path: source.to_path_buf(),
                    reason: format!("element {index} face '{name}' has an empty texture reference"),
                });
            }
        }
    }
    Ok(())
}

/// RGBA8 sprite input for atlas building (CPU-side; no renderer/GPU types).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Sprite {
    pub fn new(
        name: impl Into<String>,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<Self, AssetError> {
        let name = name.into();
        if width == 0 || height == 0 {
            return Err(AssetError::InvalidSprite {
                name,
                reason: "width and height must be non-zero".to_owned(),
            });
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| AssetError::InvalidSprite {
                name: name.clone(),
                reason: "sprite dimensions overflow".to_owned(),
            })?;
        if rgba.len() != expected {
            return Err(AssetError::InvalidSprite {
                name,
                reason: format!(
                    "RGBA byte length mismatch: expected {expected}, got {}",
                    rgba.len()
                ),
            });
        }
        Ok(Self {
            name,
            width,
            height,
            rgba,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtlasEntry {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// Deterministically packed RGBA8 texture atlas.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureAtlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub entries: Vec<AtlasEntry>,
}

impl TextureAtlas {
    pub fn entry(&self, name: &str) -> Option<&AtlasEntry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

fn next_power_of_two(value: u32) -> Result<u32, AssetError> {
    if value == 0 {
        return Ok(1);
    }
    value.checked_next_power_of_two().ok_or_else(|| {
        AssetError::InvalidAtlas(
            "atlas dimension overflow while rounding to power of two".to_owned(),
        )
    })
}

/// Builds a deterministic texture atlas. Sprites are packed by sorted name
/// (then dimensions) into row shelves; atlas size is power-of-two.
pub fn build_texture_atlas(mut sprites: Vec<Sprite>) -> Result<TextureAtlas, AssetError> {
    if sprites.is_empty() {
        return Err(AssetError::InvalidAtlas(
            "at least one sprite is required".to_owned(),
        ));
    }
    sprites.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(a.width.cmp(&b.width))
            .then(a.height.cmp(&b.height))
            .then(a.rgba.cmp(&b.rgba))
    });

    let max_width = sprites.iter().map(|s| s.width).max().unwrap_or(1);
    let total_area: u64 = sprites
        .iter()
        .map(|s| s.width as u64 * s.height as u64)
        .sum();
    let mut atlas_width =
        next_power_of_two(max_width.max((total_area as f64).sqrt().ceil() as u32))?;

    loop {
        let mut x = 0u32;
        let mut y = 0u32;
        let mut row_h = 0u32;
        let mut fits = true;
        for sprite in &sprites {
            if sprite.width > atlas_width {
                fits = false;
                break;
            }
            if x.checked_add(sprite.width)
                .ok_or_else(|| AssetError::InvalidAtlas("atlas layout overflow".to_owned()))?
                > atlas_width
            {
                y = y
                    .checked_add(row_h)
                    .ok_or_else(|| AssetError::InvalidAtlas("atlas layout overflow".to_owned()))?;
                x = 0;
                row_h = 0;
            }
            x = x
                .checked_add(sprite.width)
                .ok_or_else(|| AssetError::InvalidAtlas("atlas layout overflow".to_owned()))?;
            row_h = row_h.max(sprite.height);
        }
        let atlas_height = next_power_of_two(
            y.checked_add(row_h)
                .ok_or_else(|| AssetError::InvalidAtlas("atlas layout overflow".to_owned()))?,
        )?;
        if fits {
            let mut pixels = vec![0u8; (atlas_width as usize) * (atlas_height as usize) * 4];
            let mut entries = Vec::with_capacity(sprites.len());
            let mut x = 0u32;
            let mut y = 0u32;
            let mut row_h = 0u32;
            for sprite in &sprites {
                if x + sprite.width > atlas_width {
                    y += row_h;
                    x = 0;
                    row_h = 0;
                }
                for row in 0..sprite.height {
                    let src_start = (row as usize) * (sprite.width as usize) * 4;
                    let src_end = src_start + (sprite.width as usize) * 4;
                    let dst_x = (x as usize) * 4;
                    let dst_y = ((y as usize) + (row as usize)) * (atlas_width as usize) * 4;
                    let dst_start = dst_y + dst_x;
                    let dst_end = dst_start + (sprite.width as usize) * 4;
                    pixels[dst_start..dst_end].copy_from_slice(&sprite.rgba[src_start..src_end]);
                }
                let u0 = x as f32 / atlas_width as f32;
                let v0 = y as f32 / atlas_height as f32;
                let u1 = (x + sprite.width) as f32 / atlas_width as f32;
                let v1 = (y + sprite.height) as f32 / atlas_height as f32;
                entries.push(AtlasEntry {
                    name: sprite.name.clone(),
                    x,
                    y,
                    width: sprite.width,
                    height: sprite.height,
                    u0,
                    v0,
                    u1,
                    v1,
                });
                x += sprite.width;
                row_h = row_h.max(sprite.height);
            }
            return Ok(TextureAtlas {
                width: atlas_width,
                height: atlas_height,
                pixels,
                entries,
            });
        }
        atlas_width = atlas_width
            .checked_mul(2)
            .ok_or_else(|| AssetError::InvalidAtlas("atlas width overflow".to_owned()))?;
    }
}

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

    /// Checks optional root version metadata when present.
    pub fn validate_reference_version(&self) -> Result<(), AssetError> {
        let path = self.path.join(ASSET_VERSION_FILE);
        if !path.exists() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&path).map_err(|err| AssetError::VersionRead {
            path: path.clone(),
            reason: err.to_string(),
            hint: format!(
                "expected a readable version marker with {{\"id\":\"{REFERENCE_ASSET_VERSION}\"}} at {}.",
                path.display()
            ),
        })?;
        let metadata: AssetVersionMetadata =
            serde_json::from_str(&text).map_err(|err| AssetError::VersionParse {
                path: path.clone(),
                reason: err.to_string(),
                hint: format!(
                    "expected a JSON object with an \"id\" field set to \"{REFERENCE_ASSET_VERSION}\"."
                ),
            })?;
        let found = metadata.id.unwrap_or_else(|| "<missing id>".to_owned());
        if found != REFERENCE_ASSET_VERSION {
            return Err(AssetError::VersionMismatch {
                expected: REFERENCE_ASSET_VERSION.to_owned(),
                found,
                hint: format!(
                    "MRE currently targets Minecraft Java Edition {REFERENCE_ASSET_VERSION}; use a matching asset root or update the reference version ADR."
                ),
            });
        }
        Ok(())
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
        self.validate_reference_version()?;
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

/// A named asset root in an ordered resource-stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcePack {
    name: String,
    root: AssetRoot,
}

impl ResourcePack {
    pub fn new<S: Into<String>>(name: S, root: AssetRoot) -> Self {
        Self {
            name: name.into(),
            root,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn root(&self) -> &AssetRoot {
        &self.root
    }
}

/// The winning location for an asset lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAsset {
    pub relative_path: String,
    pub path: PathBuf,
    pub pack: String,
}

/// Ordered resource layers. Packs listed later override earlier packs.
#[derive(Debug, Clone, Default)]
pub struct ResourceLayers {
    packs: Vec<ResourcePack>,
}

impl ResourceLayers {
    pub fn new(packs: Vec<ResourcePack>) -> Self {
        Self { packs }
    }

    pub fn resolve(&self, relative_path: &str) -> Result<ResolvedAsset, AssetError> {
        validate_relative_asset_path(relative_path)?;
        let mut searched = Vec::with_capacity(self.packs.len());
        for pack in self.packs.iter().rev() {
            let path = pack.root.path().join(relative_path);
            searched.push(path.display().to_string());
            if path.is_file() {
                return Ok(ResolvedAsset {
                    relative_path: relative_path.to_owned(),
                    path,
                    pack: pack.name.clone(),
                });
            }
        }
        Err(AssetError::NotFound {
            searched,
            hint: "add the asset to a resource pack or point MRE_ASSET_ROOT at a complete Minecraft 1.21.1 assets root; proprietary assets are not bundled with MRE.".to_owned(),
        })
    }

    pub fn read(&self, relative_path: &str) -> Result<Vec<u8>, AssetError> {
        let resolved = self.resolve(relative_path)?;
        std::fs::read(&resolved.path).map_err(|err| AssetError::AssetRead {
            path: resolved.path,
            reason: err.to_string(),
        })
    }
}

fn validate_relative_asset_path(relative_path: &str) -> Result<(), AssetError> {
    let invalid = |reason: &str| AssetError::InvalidAssetPath {
        path: relative_path.to_owned(),
        reason: reason.to_owned(),
    };
    let path = Path::new(relative_path);
    if path
        .components()
        .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    {
        return Err(invalid("asset path must be relative"));
    }
    if relative_path.contains('\\') {
        return Err(invalid("asset paths must use '/' separators"));
    }
    if relative_path.split('/').any(|segment| segment.is_empty()) {
        return Err(invalid("empty path segments are not allowed"));
    }
    if relative_path
        .split('/')
        .any(|segment| segment == "." || segment == "..")
    {
        return Err(invalid("'.' and '..' segments are not allowed"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => return Err(invalid("'.' segments are not allowed")),
            Component::ParentDir => return Err(invalid("'..' segments are not allowed")),
            Component::RootDir | Component::Prefix(_) => {
                return Err(invalid("asset path must be relative"));
            }
        }
    }
    Ok(())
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
    VersionRead {
        path: PathBuf,
        reason: String,
        hint: String,
    },
    VersionParse {
        path: PathBuf,
        reason: String,
        hint: String,
    },
    InvalidSprite {
        name: String,
        reason: String,
    },
    InvalidAtlas(String),
    ModelRead {
        path: PathBuf,
        reason: String,
    },
    ModelParse {
        path: PathBuf,
        reason: String,
    },
    InvalidAssetPath {
        path: String,
        reason: String,
    },
    AssetRead {
        path: PathBuf,
        reason: String,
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
            Self::VersionRead { path, reason, hint } => {
                write!(
                    f,
                    "could not read asset version metadata at {}: {reason}. {hint}",
                    path.display()
                )
            }
            Self::VersionParse { path, reason, hint } => {
                write!(
                    f,
                    "invalid asset version metadata at {}: {reason}. {hint}",
                    path.display()
                )
            }
            Self::InvalidSprite { name, reason } => {
                write!(f, "invalid sprite '{name}': {reason}")
            }
            Self::InvalidAtlas(reason) => write!(f, "invalid texture atlas: {reason}"),
            Self::ModelRead { path, reason } => {
                write!(f, "failed to read model JSON {}: {reason}", path.display())
            }
            Self::ModelParse { path, reason } => write!(
                f,
                "failed to parse model JSON {}: {reason}. Expected a Minecraft 1.21.1 block/item model shape.",
                path.display()
            ),
            Self::InvalidAssetPath { path, reason } => {
                write!(f, "invalid relative asset path '{path}': {reason}")
            }
            Self::AssetRead { path, reason } => {
                write!(
                    f,
                    "failed to read resolved asset {}: {reason}",
                    path.display()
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

    fn solid_rgba(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            out.extend_from_slice(&rgba);
        }
        out
    }

    #[test]
    fn texture_atlas_is_deterministic_and_order_independent() {
        let a = Sprite::new("stone", 2, 2, solid_rgba(2, 2, [10, 20, 30, 255])).unwrap();
        let b = Sprite::new("dirt", 1, 1, solid_rgba(1, 1, [200, 100, 0, 255])).unwrap();
        let c = Sprite::new("grass", 2, 1, solid_rgba(2, 1, [0, 200, 0, 255])).unwrap();

        let atlas1 = build_texture_atlas(vec![a.clone(), b.clone(), c.clone()]).unwrap();
        let atlas2 = build_texture_atlas(vec![c, a, b]).unwrap();

        assert_eq!(atlas1.width, atlas2.width);
        assert_eq!(atlas1.height, atlas2.height);
        assert_eq!(atlas1.pixels, atlas2.pixels);
        assert_eq!(atlas1.entries.len(), 3);
        let names1: Vec<&str> = atlas1.entries.iter().map(|e| e.name.as_str()).collect();
        let names2: Vec<&str> = atlas2.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names1, vec!["dirt", "grass", "stone"]);
        assert_eq!(names1, names2);

        let stone = atlas1.entry("stone").unwrap();
        assert_eq!(stone.width, 2);
        assert_eq!(stone.height, 2);
        assert!(stone.u1 > stone.u0);
        assert!(stone.v1 > stone.v0);
        let idx = ((stone.y * atlas1.width + stone.x) * 4) as usize;
        assert_eq!(&atlas1.pixels[idx..idx + 4], &[10, 20, 30, 255]);
    }

    #[test]
    fn sprite_rejects_invalid_rgba_len() {
        let err = Sprite::new("bad", 2, 2, vec![0u8; 3]).unwrap_err();
        match err {
            AssetError::InvalidSprite { name, reason } => {
                assert_eq!(name, "bad");
                assert!(reason.contains("expected 16"));
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn parses_block_model_json_fixture() {
        let json = r##"{
            "parent": "minecraft:block/cube_all",
            "textures": { "all": "minecraft:block/stone" },
            "elements": [{
                "from": [0, 0, 0],
                "to": [16, 16, 16],
                "faces": {
                    "north": { "texture": "#all", "uv": [0,0,16,16], "cullface": "north" },
                    "south": { "texture": "#all" }
                }
            }]
        }"##;
        let model = parse_model_json_str(json, Path::new("stone.json")).unwrap();
        assert_eq!(model.parent.as_deref(), Some("minecraft:block/cube_all"));
        assert_eq!(
            model.textures.get("all").map(String::as_str),
            Some("minecraft:block/stone")
        );
        assert_eq!(model.elements.len(), 1);
        assert_eq!(model.elements[0].from, [0.0, 0.0, 0.0]);
        assert_eq!(model.elements[0].faces["north"].texture, "#all");
        assert_eq!(
            model.elements[0].faces["north"].cullface.as_deref(),
            Some("north")
        );
        assert_eq!(model.elements[0].faces["south"].uv, None);
    }

    #[test]
    fn model_parse_rejects_missing_parent_and_elements() {
        let json = r#"{"textures":{"all":"minecraft:block/stone"}}"#;
        let err = parse_model_json_str(json, Path::new("bad.json")).unwrap_err();
        match err {
            AssetError::ModelParse { path, reason } => {
                assert!(path.ends_with("bad.json"));
                assert!(reason.contains("parent") || reason.contains("element"));
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn load_model_json_reports_missing_file_actionably() {
        let err = load_model_json(Path::new("nope/missing-model.json")).unwrap_err();
        match err {
            AssetError::ModelRead { path, reason } => {
                assert!(path.ends_with("missing-model.json"));
                assert!(!reason.is_empty());
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    fn write_bytes(root: &Path, relative: &str, bytes: &[u8]) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn pack_layer(name: &str, root: &Path) -> ResourcePack {
        ResourcePack::new(name, AssetRoot::from_path(root.to_path_buf()).unwrap())
    }

    #[test]
    fn resource_layers_last_pack_wins_and_order_is_exact() {
        let base = make_valid_root("layers-base");
        let override_root = make_valid_root("layers-override");
        let relative = "assets/minecraft/models/block/stone.json";
        write_bytes(&base, relative, b"base");
        write_bytes(&override_root, relative, b"override");

        let layers = ResourceLayers::new(vec![
            pack_layer("base", &base),
            pack_layer("override", &override_root),
        ]);
        let resolved = layers.resolve(relative).unwrap();
        assert_eq!(resolved.relative_path, relative);
        assert_eq!(resolved.pack, "override");
        assert_eq!(resolved.path, override_root.join(relative));
        assert_eq!(layers.read(relative).unwrap(), b"override".to_vec());

        let reversed = ResourceLayers::new(vec![
            pack_layer("override", &override_root),
            pack_layer("base", &base),
        ]);
        assert_eq!(reversed.resolve(relative).unwrap().pack, "base");

        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(override_root).unwrap();
    }

    #[test]
    fn resource_layers_fall_back_when_override_lacks_asset() {
        let base = temp_dir("layers-fallback-base");
        let override_root = temp_dir("layers-fallback-override");
        fs::create_dir_all(base.join("assets/minecraft")).unwrap();
        fs::create_dir_all(override_root.join("assets/minecraft")).unwrap();
        let relative = "assets/minecraft/textures/block/stone.png";
        write_bytes(&base, relative, b"base-pixels");

        let layers = ResourceLayers::new(vec![
            pack_layer("base", &base),
            pack_layer("override", &override_root),
        ]);
        let resolved = layers.resolve(relative).unwrap();
        assert_eq!(resolved.pack, "base");
        assert_eq!(layers.read(relative).unwrap(), b"base-pixels".to_vec());

        fs::remove_dir_all(base).unwrap();
        fs::remove_dir_all(override_root).unwrap();
    }

    #[test]
    fn resource_layers_missing_asset_lists_searched_candidates() {
        let first = temp_dir("layers-missing-first");
        let second = temp_dir("layers-missing-second");
        fs::create_dir_all(first.join("assets/minecraft")).unwrap();
        fs::create_dir_all(second.join("assets/minecraft")).unwrap();
        let layers = ResourceLayers::new(vec![
            pack_layer("first", &first),
            pack_layer("second", &second),
        ]);

        let err = layers
            .resolve("assets/minecraft/textures/block/missing.png")
            .unwrap_err();
        match err {
            AssetError::NotFound { searched, hint } => {
                assert_eq!(searched.len(), 2);
                assert!(searched[0].contains("layers-missing-second"));
                assert!(searched[1].contains("layers-missing-first"));
                assert!(hint.contains("resource pack") || hint.contains("MRE_ASSET_ROOT"));
            }
            other => panic!("unexpected error: {other}"),
        }

        fs::remove_dir_all(first).unwrap();
        fs::remove_dir_all(second).unwrap();
    }

    #[test]
    fn resource_layers_reject_invalid_asset_paths() {
        let layers = ResourceLayers::default();
        for bad in [
            "../secret",
            "/absolute",
            "assets//minecraft",
            "assets/./minecraft",
            "assets\\minecraft",
        ] {
            match layers.resolve(bad) {
                Err(AssetError::InvalidAssetPath { path, reason }) => {
                    assert_eq!(path, bad);
                    assert!(!reason.is_empty());
                }
                other => panic!("unexpected result for {bad}: {other:?}"),
            }
        }
    }

    #[test]
    fn asset_root_accepts_matching_version_marker() {
        let root = make_valid_root("matching-version");
        fs::write(root.join("version.json"), r#"{"id":"1.21.1"}"#).unwrap();
        let result = AssetRoot::from_path(root.clone())
            .unwrap()
            .validate_manifest(&MANIFEST_1_21_1);
        assert!(result.is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_root_reports_wrong_version_marker_actionably() {
        let root = make_valid_root("wrong-version");
        fs::write(root.join("version.json"), r#"{"id":"1.20.1"}"#).unwrap();
        let result = AssetRoot::from_path(root.clone())
            .unwrap()
            .validate_manifest(&MANIFEST_1_21_1);
        match result {
            Err(AssetError::VersionMismatch {
                expected,
                found,
                hint,
            }) => {
                assert_eq!(expected, "1.21.1");
                assert_eq!(found, "1.20.1");
                assert!(hint.contains("1.21.1"));
            }
            other => panic!("unexpected result: {other:?}"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_root_reports_malformed_version_marker_actionably() {
        let root = make_valid_root("malformed-version");
        fs::write(root.join("version.json"), "{").unwrap();
        let result = AssetRoot::from_path(root.clone())
            .unwrap()
            .validate_manifest(&MANIFEST_1_21_1);
        match result {
            Err(AssetError::VersionParse { path, reason, hint }) => {
                assert!(path.ends_with("version.json"));
                assert!(!reason.is_empty());
                assert!(hint.contains("1.21.1"));
            }
            other => panic!("unexpected result: {other:?}"),
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_root_accepts_missing_version_marker() {
        let root = make_valid_root("missing-version-marker");
        let result = AssetRoot::from_path(root.clone())
            .unwrap()
            .validate_manifest(&MANIFEST_1_21_1);
        assert!(result.is_ok());
        fs::remove_dir_all(root).unwrap();
    }
}
