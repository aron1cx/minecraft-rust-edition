//! Versioned block registry contracts.
//!
//! Numeric IDs here are MRE-local stable IDs for the pinned reference version.
//! They are not claimed to match Java Edition's internal registry IDs.

use crate::BlockId;
use std::collections::BTreeMap;
use std::fmt;

pub const REGISTRY_VERSION_1_21_1: &str = "1.21.1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDefinition {
    id: BlockId,
    name: String,
}

impl BlockDefinition {
    pub fn id(&self) -> BlockId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRegistry {
    version: String,
    by_id: BTreeMap<u16, String>,
    by_name: BTreeMap<String, BlockId>,
}

impl BlockRegistry {
    /// Returns the small baseline registry for the pinned reference version.
    pub fn for_version(version: &str) -> Result<Self, RegistryError> {
        if version != REGISTRY_VERSION_1_21_1 {
            return Err(RegistryError::UnsupportedVersion {
                expected: REGISTRY_VERSION_1_21_1,
                found: version.to_owned(),
            });
        }

        let mut registry = Self {
            version: version.to_owned(),
            by_id: BTreeMap::new(),
            by_name: BTreeMap::new(),
        };
        registry.insert(BlockId(0), "minecraft:air")?;
        registry.insert(BlockId(1), "minecraft:stone")?;
        registry.insert(BlockId(2), "minecraft:dirt")?;
        registry.insert(BlockId(3), "minecraft:grass_block")?;
        registry.insert(BlockId(4), "minecraft:ladder")?;
        registry.insert(BlockId(5), "minecraft:oak_stairs")?;
        registry.insert(BlockId(6), "minecraft:wheat")?;
        Ok(registry)
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Definitions in ascending ID order.
    pub fn definitions(&self) -> impl Iterator<Item = BlockDefinition> + '_ {
        self.by_id.iter().map(|(&id, name)| BlockDefinition {
            id: BlockId(id),
            name: name.clone(),
        })
    }

    pub fn from_entries(version: &str, entries: &[(BlockId, &str)]) -> Result<Self, RegistryError> {
        if version != REGISTRY_VERSION_1_21_1 {
            return Err(RegistryError::UnsupportedVersion {
                expected: REGISTRY_VERSION_1_21_1,
                found: version.to_owned(),
            });
        }
        let mut registry = Self {
            version: version.to_owned(),
            by_id: BTreeMap::new(),
            by_name: BTreeMap::new(),
        };
        for &(id, name) in entries {
            registry.insert(id, name)?;
        }
        Ok(registry)
    }

    pub fn definition_by_name(&self, name: &str) -> Option<BlockDefinition> {
        self.by_name.get(name).map(|&id| BlockDefinition {
            id,
            name: name.to_owned(),
        })
    }

    pub fn definition_by_id(&self, id: BlockId) -> Option<BlockDefinition> {
        self.by_id.get(&id.0).map(|name| BlockDefinition {
            id,
            name: name.clone(),
        })
    }

    fn insert(&mut self, id: BlockId, name: &str) -> Result<(), RegistryError> {
        if self.by_id.contains_key(&id.0) {
            return Err(RegistryError::DuplicateId(id));
        }
        if self.by_name.contains_key(name) {
            return Err(RegistryError::DuplicateName(name.to_owned()));
        }
        self.by_id.insert(id.0, name.to_owned());
        self.by_name.insert(name.to_owned(), id);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    UnsupportedVersion {
        expected: &'static str,
        found: String,
    },
    DuplicateId(BlockId),
    DuplicateName(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion { expected, found } => write!(
                f,
                "unsupported block registry version: expected {expected}, found {found}"
            ),
            Self::DuplicateId(id) => write!(f, "duplicate block ID: {id}"),
            Self::DuplicateName(name) => write!(f, "duplicate block name: {name}"),
        }
    }
}

impl std::error::Error for RegistryError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_ids_are_stable_for_reference_version() {
        let registry = BlockRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(registry.version(), "1.21.1");
        for (id, name) in [
            (0, "minecraft:air"),
            (1, "minecraft:stone"),
            (2, "minecraft:dirt"),
            (3, "minecraft:grass_block"),
            (4, "minecraft:ladder"),
            (5, "minecraft:oak_stairs"),
            (6, "minecraft:wheat"),
        ] {
            assert_eq!(registry.definition_by_name(name).unwrap().id(), BlockId(id));
            assert_eq!(registry.definition_by_id(BlockId(id)).unwrap().name(), name);
        }
    }

    #[test]
    fn unsupported_version_is_rejected() {
        assert_eq!(
            BlockRegistry::for_version("1.20.1"),
            Err(RegistryError::UnsupportedVersion {
                expected: "1.21.1",
                found: "1.20.1".to_owned(),
            })
        );
    }

    #[test]
    fn duplicate_id_and_name_are_rejected() {
        let mut registry = BlockRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(
            registry.insert(BlockId(1), "minecraft:cobblestone"),
            Err(RegistryError::DuplicateId(BlockId(1)))
        );
        assert_eq!(
            registry.insert(BlockId(7), "minecraft:stone"),
            Err(RegistryError::DuplicateName("minecraft:stone".to_owned()))
        );
    }

    #[test]
    fn unknown_lookup_returns_none() {
        let registry = BlockRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(registry.definition_by_name("minecraft:bedrock"), None);
        assert_eq!(registry.definition_by_id(BlockId(999)), None);
    }
}
