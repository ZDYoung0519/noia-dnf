use super::Preset;
use crate::config::store;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct WardrobeSettings {
    pub presets: Vec<Preset>,
}
impl WardrobeSettings {
    pub fn load() -> io::Result<Self> {
        store::read_or_create(&store::path("wardrobe.json")?, Self::default())
    }
    pub fn save(&self) -> io::Result<()> {
        store::save(&store::path("wardrobe.json")?, self)
    }
}
