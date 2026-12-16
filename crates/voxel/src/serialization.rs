//! Version-tagged serialization for block registries and block states.
//!
//! The text format is deterministic and dependency-free. It is a baseline
//! interchange format, not a claim of Java Edition format compatibility.

use crate::{
    BlockId, BlockRegistry, BlockState, RegistryError, StateError, StateId, StateRegistry,
};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    id: BlockId,
    name: String,
}

impl RegistryEntry {
    pub fn id(&self) -> BlockId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionedRegistry {
    version: String,
    entries: Vec<RegistryEntry>,
}

impl VersionedRegistry {
    pub fn from_registry(registry: &BlockRegistry) -> Self {
        Self {
            version: registry.version().to_owned(),
            entries: registry
                .definitions()
                .map(|definition| RegistryEntry {
                    id: definition.id(),
                    name: definition.name().to_owned(),
                })
                .collect(),
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn entries(&self) -> &[RegistryEntry] {
        &self.entries
    }

    pub fn to_text(&self) -> String {
        let mut text = format!("version={}\n", self.version);
        for entry in &self.entries {
            text.push_str(&format!("block={}:{}\n", entry.id.0, entry.name));
        }
        text
    }

    pub fn from_text(text: &str) -> Result<Self, SerializationError> {
        let mut lines = text.lines();
        let version = tagged_line(lines.next(), "version=")?;
        if version.is_empty() {
            return Err(SerializationError::InvalidFormat(
                "empty version tag".to_owned(),
            ));
        }

        let mut entries = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let body = line
                .strip_prefix("block=")
                .ok_or_else(|| SerializationError::InvalidFormat(line.to_owned()))?;
            let (id, name) = body
                .split_once(':')
                .ok_or_else(|| SerializationError::InvalidFormat(line.to_owned()))?;
            let id: u16 = id
                .parse()
                .map_err(|_| SerializationError::InvalidFormat(line.to_owned()))?;
            if name.is_empty() {
                return Err(SerializationError::InvalidFormat(line.to_owned()));
            }
            if entries.iter().any(|entry: &RegistryEntry| entry.id.0 == id) {
                return Err(SerializationError::InvalidFormat(format!(
                    "duplicate block id: {id}"
                )));
            }
            if entries
                .iter()
                .any(|entry: &RegistryEntry| entry.name == name)
            {
                return Err(SerializationError::InvalidFormat(format!(
                    "duplicate block name: {name}"
                )));
            }
            entries.push(RegistryEntry {
                id: BlockId(id),
                name: name.to_owned(),
            });
        }

        Ok(Self {
            version: version.to_owned(),
            entries,
        })
    }

    pub fn to_registry(&self) -> Result<BlockRegistry, RegistryError> {
        let entries: Vec<_> = self
            .entries
            .iter()
            .map(|entry| (entry.id, entry.name.as_str()))
            .collect();
        BlockRegistry::from_entries(&self.version, &entries)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionedState {
    version: String,
    state: String,
    id: StateId,
}

impl VersionedState {
    pub fn from_state(
        states: &StateRegistry,
        state: &BlockState,
    ) -> Result<Self, SerializationError> {
        Ok(Self {
            version: states.version().to_owned(),
            state: states.format(state)?,
            id: states.encode(state)?,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn id(&self) -> StateId {
        self.id
    }

    pub fn to_text(&self) -> String {
        format!(
            "version={}\nstate={}\nid={}\n",
            self.version, self.state, self.id.0
        )
    }

    pub fn from_text(text: &str) -> Result<Self, SerializationError> {
        let mut lines = text.lines();
        let version = tagged_line(lines.next(), "version=")?;
        let state = tagged_line(lines.next(), "state=")?;
        let id_text = tagged_line(lines.next(), "id=")?;
        if lines.next().is_some() {
            return Err(SerializationError::InvalidFormat(
                "unexpected trailing line".to_owned(),
            ));
        }
        let id: u16 = id_text
            .parse()
            .map_err(|_| SerializationError::InvalidFormat("invalid state id".to_owned()))?;
        Ok(Self {
            version: version.to_owned(),
            state: state.to_owned(),
            id: StateId(id),
        })
    }

    pub fn to_state(&self, states: &StateRegistry) -> Result<BlockState, SerializationError> {
        if self.version != states.version() {
            return Err(SerializationError::VersionMismatch {
                expected: states.version().to_owned(),
                found: self.version.clone(),
            });
        }
        let state = states.parse(&self.state)?;
        if states.encode(&state)? != self.id {
            return Err(SerializationError::InvalidFormat(
                "state id does not match state text".to_owned(),
            ));
        }
        Ok(state)
    }
}

fn tagged_line<'a>(line: Option<&'a str>, tag: &str) -> Result<&'a str, SerializationError> {
    let line = line.ok_or_else(|| SerializationError::InvalidFormat("missing line".to_owned()))?;
    line.strip_prefix(tag)
        .ok_or_else(|| SerializationError::InvalidFormat(line.to_owned()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerializationError {
    InvalidFormat(String),
    VersionMismatch { expected: String, found: String },
    State(StateError),
    Registry(RegistryError),
}

impl From<StateError> for SerializationError {
    fn from(error: StateError) -> Self {
        Self::State(error)
    }
}

impl From<RegistryError> for SerializationError {
    fn from(error: RegistryError) -> Self {
        Self::Registry(error)
    }
}

impl fmt::Display for SerializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat(detail) => write!(f, "invalid serialized data: {detail}"),
            Self::VersionMismatch { expected, found } => {
                write!(
                    f,
                    "serialized version mismatch: expected {expected}, found {found}"
                )
            }
            Self::State(error) => write!(f, "invalid serialized state: {error}"),
            Self::Registry(error) => write!(f, "invalid serialized registry: {error}"),
        }
    }
}

impl std::error::Error for SerializationError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockId, REGISTRY_VERSION_1_21_1};

    #[test]
    fn registry_text_round_trip_preserves_registry() {
        let registry = BlockRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        let snapshot = VersionedRegistry::from_registry(&registry);
        let text = snapshot.to_text();
        assert_eq!(
            text,
            "version=1.21.1\nblock=0:minecraft:air\nblock=1:minecraft:stone\nblock=2:minecraft:dirt\nblock=3:minecraft:grass_block\nblock=4:minecraft:ladder\nblock=5:minecraft:oak_stairs\nblock=6:minecraft:wheat\n"
        );
        let parsed = VersionedRegistry::from_text(&text).unwrap();
        assert_eq!(parsed, snapshot);
        assert_eq!(parsed.to_registry().unwrap(), registry);
        assert_eq!(snapshot.entries().len(), 7);
        assert_eq!(snapshot.entries()[3].id(), BlockId(3));
        assert_eq!(snapshot.entries()[3].name(), "minecraft:grass_block");
    }

    #[test]
    fn state_text_round_trip_preserves_state_and_id() {
        let states = StateRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        let stairs = BlockState::new(BlockId(5))
            .with("facing", "south")
            .with("half", "bottom")
            .with("shape", "straight")
            .with("waterlogged", "false");
        let air = BlockState::new(BlockId::AIR);

        for state in [air, stairs] {
            let versioned = VersionedState::from_state(&states, &state).unwrap();
            let parsed = VersionedState::from_text(&versioned.to_text()).unwrap();
            assert_eq!(parsed, versioned);
            assert_eq!(parsed.version(), "1.21.1");
            assert_eq!(parsed.to_state(&states).unwrap(), state);
        }
    }

    #[test]
    fn version_mismatch_is_rejected() {
        let states = StateRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        let versioned =
            VersionedState::from_text("version=1.20.1\nstate=minecraft:stone\nid=0\n").unwrap();
        assert_eq!(
            versioned.to_state(&states),
            Err(SerializationError::VersionMismatch {
                expected: "1.21.1".to_owned(),
                found: "1.20.1".to_owned(),
            })
        );

        let registry =
            VersionedRegistry::from_text("version=1.20.1\nblock=0:minecraft:air\n").unwrap();
        assert!(matches!(
            registry.to_registry(),
            Err(RegistryError::UnsupportedVersion { .. })
        ));
    }

    #[test]
    fn malformed_text_is_rejected() {
        assert!(VersionedRegistry::from_text("block=0:minecraft:air\n").is_err());
        assert!(VersionedRegistry::from_text("version=1.21.1\nblock=0\n").is_err());
        assert!(
            VersionedRegistry::from_text(
                "version=1.21.1\nblock=0:minecraft:air\nblock=0:minecraft:stone\n"
            )
            .is_err()
        );
        assert!(
            VersionedState::from_text("version=1.21.1\nstate=minecraft:stone\nid=x\n").is_err()
        );
        assert!(
            VersionedState::from_text("version=1.21.1\nstate=minecraft:stone\nid=9\nextra\n")
                .is_err()
        );

        let states = StateRegistry::for_version(REGISTRY_VERSION_1_21_1).unwrap();
        let bad_id =
            VersionedState::from_text("version=1.21.1\nstate=minecraft:stone\nid=9\n").unwrap();
        assert!(matches!(
            bad_id.to_state(&states),
            Err(SerializationError::InvalidFormat(_))
        ));
    }
}
