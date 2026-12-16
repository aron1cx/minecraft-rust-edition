//! Block behavior hooks for the pinned reference version.
//!
//! This is a baseline subset of vanilla 1.21.1 behavior values. Full generated
//! tables with provenance belong to a later data-generation task.

use crate::{BlockId, BlockRegistry, RegistryError};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HarvestTool {
    None,
    Pickaxe,
    Shovel,
    Axe,
    Hoe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockBehavior {
    hardness: f32,
    harvest_tool: HarvestTool,
    light_emission: u8,
    light_absorption: u8,
    collision_shape_key: String,
}

impl BlockBehavior {
    pub fn new(
        hardness: f32,
        harvest_tool: HarvestTool,
        light_emission: u8,
        light_absorption: u8,
        collision_shape_key: &str,
    ) -> Result<Self, BehaviorError> {
        if !hardness.is_finite() || hardness < 0.0 {
            return Err(BehaviorError::InvalidHardness(hardness));
        }
        if light_emission > 15 || light_absorption > 15 {
            return Err(BehaviorError::InvalidLight {
                emission: light_emission,
                absorption: light_absorption,
            });
        }
        Ok(Self {
            hardness,
            harvest_tool,
            light_emission,
            light_absorption,
            collision_shape_key: collision_shape_key.to_owned(),
        })
    }

    pub fn hardness(&self) -> f32 {
        self.hardness
    }

    pub fn harvest_tool(&self) -> HarvestTool {
        self.harvest_tool
    }

    pub fn light_emission(&self) -> u8 {
        self.light_emission
    }

    pub fn light_absorption(&self) -> u8 {
        self.light_absorption
    }

    pub fn collision_shape_key(&self) -> &str {
        &self.collision_shape_key
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BehaviorRegistry {
    behaviors: BTreeMap<u16, BlockBehavior>,
}

impl BehaviorRegistry {
    pub fn for_version(version: &str) -> Result<Self, BehaviorError> {
        let blocks = BlockRegistry::for_version(version)?;
        let mut behaviors = BTreeMap::new();
        let mut insert = |id: u16, behavior: BlockBehavior| {
            behaviors.insert(id, behavior);
        };
        insert(
            blocks.definition_by_name("minecraft:air").unwrap().id().0,
            BlockBehavior::new(0.0, HarvestTool::None, 0, 0, "none")?,
        );
        insert(
            blocks.definition_by_name("minecraft:stone").unwrap().id().0,
            BlockBehavior::new(1.5, HarvestTool::Pickaxe, 0, 15, "full")?,
        );
        insert(
            blocks.definition_by_name("minecraft:dirt").unwrap().id().0,
            BlockBehavior::new(0.5, HarvestTool::Shovel, 0, 15, "full")?,
        );
        insert(
            blocks
                .definition_by_name("minecraft:grass_block")
                .unwrap()
                .id()
                .0,
            BlockBehavior::new(0.6, HarvestTool::Shovel, 0, 15, "full")?,
        );
        insert(
            blocks
                .definition_by_name("minecraft:ladder")
                .unwrap()
                .id()
                .0,
            BlockBehavior::new(0.4, HarvestTool::Axe, 0, 0, "ladder")?,
        );
        insert(
            blocks
                .definition_by_name("minecraft:oak_stairs")
                .unwrap()
                .id()
                .0,
            BlockBehavior::new(2.0, HarvestTool::Axe, 0, 0, "stairs")?,
        );
        insert(
            blocks.definition_by_name("minecraft:wheat").unwrap().id().0,
            BlockBehavior::new(0.0, HarvestTool::Hoe, 0, 0, "none")?,
        );
        Ok(Self { behaviors })
    }

    pub fn behavior(&self, block: BlockId) -> Option<&BlockBehavior> {
        self.behaviors.get(&block.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BehaviorError {
    Registry(RegistryError),
    InvalidHardness(f32),
    InvalidLight { emission: u8, absorption: u8 },
}

impl From<RegistryError> for BehaviorError {
    fn from(error: RegistryError) -> Self {
        Self::Registry(error)
    }
}

impl fmt::Display for BehaviorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registry(error) => write!(f, "{error}"),
            Self::InvalidHardness(value) => write!(f, "invalid block hardness: {value}"),
            Self::InvalidLight {
                emission,
                absorption,
            } => write!(
                f,
                "light values must be 0..15: emission {emission}, absorption {absorption}"
            ),
        }
    }
}

impl std::error::Error for BehaviorError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::REGISTRY_VERSION_1_21_1;

    #[test]
    fn baseline_behaviors_are_available() {
        let registry = BehaviorRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        let stone = registry.behavior(BlockId(1)).unwrap();
        assert_eq!(stone.hardness(), 1.5);
        assert_eq!(stone.harvest_tool(), HarvestTool::Pickaxe);
        assert_eq!(stone.light_emission(), 0);
        assert_eq!(stone.light_absorption(), 15);
        assert_eq!(stone.collision_shape_key(), "full");
        assert_eq!(registry.behavior(BlockId(0)).unwrap().hardness(), 0.0);
        assert_eq!(
            registry.behavior(BlockId(6)).unwrap().harvest_tool(),
            HarvestTool::Hoe
        );
        assert_eq!(registry.behavior(BlockId(99)), None);
    }

    #[test]
    fn invalid_hardness_is_rejected() {
        for hardness in [-0.1, f32::INFINITY] {
            assert_eq!(
                BlockBehavior::new(hardness, HarvestTool::None, 0, 0, "none"),
                Err(BehaviorError::InvalidHardness(hardness))
            );
        }
        assert!(matches!(
            BlockBehavior::new(f32::NAN, HarvestTool::None, 0, 0, "none"),
            Err(BehaviorError::InvalidHardness(_))
        ));
    }

    #[test]
    fn invalid_light_is_rejected() {
        assert_eq!(
            BlockBehavior::new(1.0, HarvestTool::None, 16, 0, "full"),
            Err(BehaviorError::InvalidLight {
                emission: 16,
                absorption: 0,
            })
        );
        assert_eq!(
            BlockBehavior::new(1.0, HarvestTool::None, 0, 16, "full"),
            Err(BehaviorError::InvalidLight {
                emission: 0,
                absorption: 16,
            })
        );
    }

    #[test]
    fn unsupported_version_is_rejected() {
        assert!(matches!(
            BehaviorRegistry::for_version("1.20.1"),
            Err(BehaviorError::Registry(_))
        ));
    }
}
