//! Versioned item IDs and the block-to-item mapping used for placement.
//!
//! IDs are MRE-local stable IDs for the pinned reference version, not Java
//! Edition internal IDs. This is a baseline subset; generated tables belong to
//! a later data-generation task.

use crate::{BlockId, BlockRegistry, RegistryError};
use std::collections::BTreeMap;
use std::fmt;

/// Stable item identifier for the pinned reference version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ItemId(pub u16);

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "item:{}", self.0)
    }
}

/// Bidirectional placement mapping for one reference version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRegistry {
    version: String,
    by_block: BTreeMap<u16, ItemId>,
    by_item: BTreeMap<u16, BlockId>,
}

impl ItemRegistry {
    /// Builds the baseline mapping for a supported version.
    ///
    /// Air has no item. Item IDs are assigned sequentially in block-ID order.
    pub fn for_version(version: &str) -> Result<Self, RegistryError> {
        let blocks = BlockRegistry::for_version(version)?;
        let mut registry = Self {
            version: version.to_owned(),
            by_block: BTreeMap::new(),
            by_item: BTreeMap::new(),
        };
        let mut next = 1;
        for id in 0..=6 {
            let block = BlockId(id);
            if block.is_air() {
                continue;
            }
            if blocks.definition_by_id(block).is_none() {
                continue;
            }
            let item = ItemId(next);
            next += 1;
            registry.by_block.insert(block.0, item);
            registry.by_item.insert(item.0, block);
        }
        Ok(registry)
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// Returns the item that places `block`, if one exists.
    pub fn item_id_for_block(&self, block: BlockId) -> Option<ItemId> {
        self.by_block.get(&block.0).copied()
    }

    /// Returns the block placed by `item`, if one exists.
    pub fn block_for_item(&self, item: ItemId) -> Option<BlockId> {
        self.by_item.get(&item.0).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::REGISTRY_VERSION_1_21_1;

    #[test]
    fn stable_item_ids_and_inverse_mapping() {
        let items = ItemRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(items.version(), "1.21.1");
        for (block, item) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)] {
            let block = BlockId(block);
            let item = ItemId(item);
            assert_eq!(items.item_id_for_block(block), Some(item));
            assert_eq!(items.block_for_item(item), Some(block));
        }
    }

    #[test]
    fn air_has_no_placement_item() {
        let items = ItemRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(items.item_id_for_block(BlockId::AIR), None);
    }

    #[test]
    fn unknown_ids_return_none() {
        let items = ItemRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        assert_eq!(items.item_id_for_block(BlockId(999)), None);
        assert_eq!(items.block_for_item(ItemId(999)), None);
    }

    #[test]
    fn unsupported_version_is_rejected() {
        assert_eq!(
            ItemRegistry::for_version("1.20.1"),
            Err(RegistryError::UnsupportedVersion {
                expected: "1.21.1",
                found: "1.20.1".to_owned(),
            })
        );
    }
}
