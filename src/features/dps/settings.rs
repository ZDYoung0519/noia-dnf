use crate::config::store;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub(super) positions: BTreeMap<String, [f32; 2]>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            positions: BTreeMap::new(),
        }
    }
}
impl Preferences {
    pub fn load() -> io::Result<Self> {
        store::read_or_create(&store::path("dps.json")?, Self::default())
    }
    pub(super) fn update(edit: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut value = Self::load()?;
        edit(&mut value);
        store::save(&store::path("dps.json")?, &value)
    }
    pub fn set_enabled(enabled: bool) -> io::Result<()> {
        Self::update(|value| value.enabled = enabled)
    }
}
