//! Block state definitions and deterministic per-block state IDs.
//!
//! Property tables here are a small baseline subset of the vanilla 1.21.1
//! blockstate definitions; full generated tables belong to a later task.

use crate::{BlockId, BlockRegistry, REGISTRY_VERSION_1_21_1, RegistryError};
use std::collections::BTreeMap;
use std::fmt;

/// Deterministic state index within one block type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateId(pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyDefinition {
    name: String,
    values: Vec<String>,
}

impl PropertyDefinition {
    fn new(name: &str, values: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            values: values.iter().map(|value| (*value).to_owned()).collect(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn values(&self) -> &[String] {
        &self.values
    }
}

/// A block type together with an explicit value for each of its properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockState {
    block: BlockId,
    properties: BTreeMap<String, String>,
}

impl BlockState {
    pub fn new(block: BlockId) -> Self {
        Self {
            block,
            properties: BTreeMap::new(),
        }
    }

    pub fn block(&self) -> BlockId {
        self.block
    }

    pub fn get(&self, property: &str) -> Option<&str> {
        self.properties.get(property).map(String::as_str)
    }

    pub fn with(mut self, property: &str, value: &str) -> Self {
        self.properties
            .insert(property.to_owned(), value.to_owned());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BlockStateDefinition {
    properties: Vec<PropertyDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRegistry {
    version: String,
    registry: BlockRegistry,
    blocks: BTreeMap<u16, BlockStateDefinition>,
}

impl StateRegistry {
    pub fn for_version(version: &str) -> Result<Self, StateError> {
        if version != REGISTRY_VERSION_1_21_1 {
            return Err(StateError::Registry(RegistryError::UnsupportedVersion {
                expected: REGISTRY_VERSION_1_21_1,
                found: version.to_owned(),
            }));
        }

        let registry = BlockRegistry::for_version(version)?;
        let mut blocks = BTreeMap::new();
        blocks.insert(0, BlockStateDefinition { properties: vec![] });
        blocks.insert(1, BlockStateDefinition { properties: vec![] });
        blocks.insert(2, BlockStateDefinition { properties: vec![] });
        blocks.insert(
            3,
            BlockStateDefinition {
                properties: vec![PropertyDefinition::new("snowy", &["false", "true"])],
            },
        );
        blocks.insert(
            4,
            BlockStateDefinition {
                properties: vec![
                    PropertyDefinition::new("facing", &["north", "south", "west", "east"]),
                    PropertyDefinition::new("waterlogged", &["true", "false"]),
                ],
            },
        );
        blocks.insert(
            5,
            BlockStateDefinition {
                properties: vec![
                    PropertyDefinition::new("facing", &["north", "south", "west", "east"]),
                    PropertyDefinition::new("half", &["bottom", "top"]),
                    PropertyDefinition::new(
                        "shape",
                        &[
                            "straight",
                            "inner_left",
                            "inner_right",
                            "outer_left",
                            "outer_right",
                        ],
                    ),
                    PropertyDefinition::new("waterlogged", &["true", "false"]),
                ],
            },
        );
        blocks.insert(
            6,
            BlockStateDefinition {
                properties: vec![PropertyDefinition::new(
                    "age",
                    &["0", "1", "2", "3", "4", "5", "6", "7"],
                )],
            },
        );

        Ok(Self {
            version: version.to_owned(),
            registry,
            blocks,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn properties(&self, block: BlockId) -> Option<&[PropertyDefinition]> {
        self.blocks
            .get(&block.0)
            .map(|def| def.properties.as_slice())
    }

    pub fn encode(&self, state: &BlockState) -> Result<StateId, StateError> {
        let def = self.definition(state.block)?;
        for name in state.properties.keys() {
            if !def
                .properties
                .iter()
                .any(|property| property.name() == name)
            {
                return Err(StateError::UnknownProperty {
                    block: state.block,
                    property: name.clone(),
                });
            }
        }

        let mut index = 0u32;
        for property in &def.properties {
            let value = state.properties.get(property.name()).ok_or_else(|| {
                StateError::MissingProperty {
                    block: state.block,
                    property: property.name().to_owned(),
                }
            })?;
            let position = property
                .values()
                .iter()
                .position(|candidate| candidate == value)
                .ok_or_else(|| StateError::InvalidValue {
                    block: state.block,
                    property: property.name().to_owned(),
                    value: value.clone(),
                })?;
            index = index * property.values().len() as u32 + position as u32;
        }
        Ok(StateId(index as u16))
    }

    pub fn decode(&self, block: BlockId, id: StateId) -> Result<BlockState, StateError> {
        let def = self.definition(block)?;
        if u32::from(id.0) >= Self::state_count(def) {
            return Err(StateError::InvalidStateId { block, id });
        }

        let mut remaining = u32::from(id.0);
        let mut properties = BTreeMap::new();
        for property in def.properties.iter().rev() {
            let count = property.values().len() as u32;
            let position = (remaining % count) as usize;
            remaining /= count;
            properties.insert(
                property.name().to_owned(),
                property.values()[position].clone(),
            );
        }
        Ok(BlockState { block, properties })
    }

    pub fn parse(&self, text: &str) -> Result<BlockState, StateError> {
        let (name, property_text) = match text.split_once('[') {
            Some((name, rest)) => {
                let properties = rest
                    .strip_suffix(']')
                    .ok_or_else(|| StateError::InvalidSyntax(text.to_owned()))?;
                (name.trim(), Some(properties))
            }
            None => (text.trim(), None),
        };

        let definition = self
            .registry
            .definition_by_name(name)
            .ok_or_else(|| StateError::UnknownName(name.to_owned()))?;
        let mut state = BlockState::new(definition.id());
        if let Some(property_text) = property_text {
            for entry in property_text
                .split(',')
                .filter(|entry| !entry.trim().is_empty())
            {
                let (key, value) = entry
                    .split_once('=')
                    .ok_or_else(|| StateError::InvalidSyntax(text.to_owned()))?;
                state = state.with(key.trim(), value.trim());
            }
        }

        self.encode(&state)?;
        Ok(state)
    }

    pub fn format(&self, state: &BlockState) -> Result<String, StateError> {
        self.encode(state)?;
        let name = self
            .registry
            .definition_by_id(state.block)
            .ok_or(StateError::UnknownBlock(state.block))?
            .name()
            .to_owned();
        let def = self.definition(state.block)?;
        let properties: Vec<String> = def
            .properties
            .iter()
            .map(|property| format!("{}={}", property.name(), state.properties[property.name()]))
            .collect();
        if properties.is_empty() {
            Ok(name)
        } else {
            Ok(format!("{}[{}]", name, properties.join(",")))
        }
    }

    fn definition(&self, block: BlockId) -> Result<&BlockStateDefinition, StateError> {
        self.blocks
            .get(&block.0)
            .ok_or(StateError::UnknownBlock(block))
    }

    fn state_count(def: &BlockStateDefinition) -> u32 {
        def.properties.iter().fold(1u32, |total, property| {
            total * property.values().len() as u32
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    Registry(RegistryError),
    UnknownBlock(BlockId),
    UnknownName(String),
    UnknownProperty {
        block: BlockId,
        property: String,
    },
    MissingProperty {
        block: BlockId,
        property: String,
    },
    InvalidValue {
        block: BlockId,
        property: String,
        value: String,
    },
    InvalidStateId {
        block: BlockId,
        id: StateId,
    },
    InvalidSyntax(String),
}

impl From<RegistryError> for StateError {
    fn from(error: RegistryError) -> Self {
        Self::Registry(error)
    }
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registry(error) => write!(f, "{error}"),
            Self::UnknownBlock(block) => write!(f, "unknown block for state: {block}"),
            Self::UnknownName(name) => write!(f, "unknown block name for state: {name}"),
            Self::UnknownProperty { block, property } => {
                write!(f, "block {block} has no property: {property}")
            }
            Self::MissingProperty { block, property } => {
                write!(f, "block {block} is missing property: {property}")
            }
            Self::InvalidValue {
                block,
                property,
                value,
            } => write!(
                f,
                "block {block} property {property} has invalid value: {value}"
            ),
            Self::InvalidStateId { block, id } => {
                write!(f, "invalid state ID {} for block {block}", id.0)
            }
            Self::InvalidSyntax(text) => write!(f, "invalid block state syntax: {text}"),
        }
    }
}

impl std::error::Error for StateError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> StateRegistry {
        StateRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap()
    }

    #[test]
    fn known_states_have_stable_ids() {
        let registry = registry();
        assert_eq!(registry.version(), "1.21.1");
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(0))),
            Ok(StateId(0))
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(3)).with("snowy", "false")),
            Ok(StateId(0))
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(3)).with("snowy", "true")),
            Ok(StateId(1))
        );
        assert_eq!(
            registry.encode(
                &BlockState::new(BlockId(4))
                    .with("facing", "north")
                    .with("waterlogged", "true")
            ),
            Ok(StateId(0))
        );
        assert_eq!(
            registry.encode(
                &BlockState::new(BlockId(4))
                    .with("facing", "east")
                    .with("waterlogged", "false")
            ),
            Ok(StateId(7))
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(6)).with("age", "7")),
            Ok(StateId(7))
        );
        assert_eq!(
            registry.encode(
                &BlockState::new(BlockId(5))
                    .with("facing", "south")
                    .with("half", "bottom")
                    .with("shape", "straight")
                    .with("waterlogged", "false")
            ),
            Ok(StateId(21))
        );
    }

    #[test]
    fn every_state_round_trips_losslessly() {
        let registry = registry();
        for block_id in 0..=6u16 {
            let block = BlockId(block_id);
            let count = registry
                .properties(block)
                .unwrap()
                .iter()
                .fold(1usize, |total, property| total * property.values().len());
            for index in 0..count {
                let state = registry.decode(block, StateId(index as u16)).unwrap();
                assert_eq!(registry.encode(&state), Ok(StateId(index as u16)));
                let text = registry.format(&state).unwrap();
                assert_eq!(registry.parse(&text).unwrap(), state);
            }
        }
    }

    #[test]
    fn invalid_states_are_rejected() {
        let registry = registry();
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(99))),
            Err(StateError::UnknownBlock(BlockId(99)))
        );
        assert_eq!(
            registry.decode(BlockId(99), StateId(0)),
            Err(StateError::UnknownBlock(BlockId(99)))
        );
        assert_eq!(
            registry.decode(BlockId(5), StateId(80)),
            Err(StateError::InvalidStateId {
                block: BlockId(5),
                id: StateId(80)
            })
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(3))),
            Err(StateError::MissingProperty {
                block: BlockId(3),
                property: "snowy".to_owned()
            })
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(3)).with("snowy", "yes")),
            Err(StateError::InvalidValue {
                block: BlockId(3),
                property: "snowy".to_owned(),
                value: "yes".to_owned()
            })
        );
        assert_eq!(
            registry.encode(&BlockState::new(BlockId(1)).with("facing", "north")),
            Err(StateError::UnknownProperty {
                block: BlockId(1),
                property: "facing".to_owned()
            })
        );
    }

    #[test]
    fn parse_accepts_shuffled_properties_and_formats_canonically() {
        let registry = registry();
        let shuffled =
            "minecraft:oak_stairs[waterlogged=false,shape=straight,half=bottom,facing=north]";
        let canonical =
            "minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]";
        let state = registry.parse(shuffled).unwrap();
        assert_eq!(state.get("facing"), Some("north"));
        assert_eq!(registry.parse(canonical).unwrap(), state);
        assert_eq!(registry.format(&state).unwrap(), canonical);
        assert_eq!(
            registry.format(&BlockState::new(BlockId(1))).unwrap(),
            "minecraft:stone"
        );
    }

    #[test]
    fn malformed_state_text_is_rejected() {
        let registry = registry();
        assert_eq!(
            registry.parse("minecraft:unknown[facing=north]"),
            Err(StateError::UnknownName("minecraft:unknown".to_owned()))
        );
        assert!(matches!(
            registry.parse("minecraft:oak_stairs[facing=north"),
            Err(StateError::InvalidSyntax(_))
        ));
        assert!(matches!(
            registry.parse("minecraft:oak_stairs[facing]"),
            Err(StateError::InvalidSyntax(_))
        ));
    }

    #[test]
    fn unsupported_version_is_rejected() {
        assert_eq!(
            StateRegistry::for_version("1.20.1"),
            Err(StateError::Registry(RegistryError::UnsupportedVersion {
                expected: "1.21.1",
                found: "1.20.1".to_owned()
            }))
        );
    }
}
