use crate::{
    Error, Result,
    archive::ResourceArchive,
    unity::{Texture, UnityAssets},
    wardrobe::{Character, Item, ItemId, ItemQuery, Outfit, PreparedAnimation, Wardrobe},
};
use serde::Serialize;
use std::{
    collections::{HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Debug, Clone)]
pub struct OpenOptions {
    /// Budget for retained decoded RGBA textures. References held by callers are separate.
    pub texture_cache_bytes: usize,
}
impl Default for OpenOptions {
    fn default() -> Self {
        Self {
            texture_cache_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ClientInfo {
    pub resources_path: PathBuf,
    pub format_profile: String,
    pub parser_version: String,
    pub script_records: usize,
    pub atlas_records: usize,
    pub equipment_records: usize,
    pub texture_addresses: usize,
}
struct TextureCache {
    entries: VecDeque<(String, Arc<Texture>)>,
    bytes: usize,
    budget: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct ActionValidation {
    pub action: String,
    pub checked_frames: usize,
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub supported_actions_pass: bool,
    pub actions: Vec<ActionValidation>,
    pub unsupported_actions: Vec<(String, String)>,
}

/// Immutable resource dataset with synchronized, bounded decoding caches.
/// Do resource loading on an application worker, not in the UI's draw callback.
pub struct DnfResources {
    info: ClientInfo,
    archive: Arc<ResourceArchive>,
    assets: UnityAssets,
    wardrobe: Wardrobe,
    textures: Mutex<TextureCache>,
}

impl DnfResources {
    /// Accepts a game installation root, its DNFC_Data directory, or its aa directory.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_options(path, OpenOptions::default())
    }
    pub fn open_with_options(path: impl AsRef<Path>, options: OpenOptions) -> Result<Self> {
        let path = path.as_ref();
        let aa = [
            path.join("DNFC_Data/StreamingAssets/aa"),
            path.join("StreamingAssets/aa"),
            path.to_owned(),
        ]
        .into_iter()
        .find(|p| p.join("patch_main/sh.bytes").is_file() && p.join("catalog.bundle").is_file())
        .ok_or_else(|| {
            Error::unsupported(format!(
                "{} is not a supported Classic Unity client",
                path.display()
            ))
        })?;
        let aa = fs::canonicalize(aa)?;
        let archive = Arc::new(ResourceArchive::open(&aa)?);
        let assets = UnityAssets::open(&aa)?;
        let wardrobe = Wardrobe::open(Arc::clone(&archive))?;
        let info = ClientInfo {
            resources_path: aa,
            format_profile: "classic-unity-2022.3/serialized-22/atlas-1/ani-visual-events".into(),
            parser_version: env!("CARGO_PKG_VERSION").into(),
            script_records: archive.script_count(),
            atlas_records: archive.atlas_count(),
            equipment_records: wardrobe.items().len(),
            texture_addresses: assets.address_count(),
        };
        Ok(Self {
            info,
            archive,
            assets,
            wardrobe,
            textures: Mutex::new(TextureCache {
                entries: VecDeque::new(),
                bytes: 0,
                budget: options.texture_cache_bytes,
            }),
        })
    }
    pub fn info(&self) -> &ClientInfo {
        &self.info
    }
    pub fn archive(&self) -> &ResourceArchive {
        &self.archive
    }
    pub fn wardrobe(&self) -> &Wardrobe {
        &self.wardrobe
    }
    pub fn characters(&self) -> &[Character] {
        self.wardrobe.characters()
    }
    pub fn items(&self) -> &[Item] {
        self.wardrobe.items()
    }
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.wardrobe.item(id)
    }
    pub fn query_items(&self, query: &ItemQuery) -> Vec<&Item> {
        self.wardrobe.query_items(query)
    }

    /// Resolves frame commands; pixel decoding is separate and can be prepared off-thread.
    pub fn prepare_preview(&self, outfit: &Outfit, action: &str) -> Result<PreparedAnimation> {
        let preview = self.wardrobe.prepare_preview(outfit, action)?;
        self.check_preview_textures(preview)
    }
    /// Render available atlas layers for the wardrobe without replacing missing artwork.
    pub fn prepare_available_preview(
        &self,
        outfit: &Outfit,
        action: &str,
    ) -> Result<PreparedAnimation> {
        let preview = self.wardrobe.prepare_available_preview(outfit, action)?;
        self.check_preview_textures(preview)
    }
    fn check_preview_textures(&self, preview: PreparedAnimation) -> Result<PreparedAnimation> {
        let mut checked = HashSet::new();
        for command in preview.frames.iter().flat_map(|f| &f.commands) {
            if checked.insert(&command.texture) && !self.assets.contains(&command.texture) {
                return Err(Error::missing(format!(
                    "texture {} for {}",
                    command.texture, command.layer
                )));
            }
        }
        Ok(preview)
    }
    pub fn validate_outfit(&self, outfit: &Outfit) -> ValidationReport {
        let mut actions = Vec::new();
        let mut unsupported_actions = Vec::new();
        if let Some(character) = self.characters().iter().find(|c| c.id == outfit.character) {
            for a in &character.actions {
                if let Some(reason) = &a.unsupported {
                    unsupported_actions.push((a.id.clone(), reason.clone()));
                    continue;
                }
                match self.prepare_preview(outfit, &a.id) {
                    Ok(p) => actions.push(ActionValidation {
                        action: a.id.clone(),
                        checked_frames: p.frames.len(),
                        error: None,
                    }),
                    Err(e) => actions.push(ActionValidation {
                        action: a.id.clone(),
                        checked_frames: 0,
                        error: Some(e.to_string()),
                    }),
                }
            }
        }
        ValidationReport {
            supported_actions_pass: !actions.is_empty()
                && actions.iter().all(|a| a.error.is_none()),
            actions,
            unsupported_actions,
        }
    }
    /// Returns top-left-origin, straight-alpha RGBA8. Cache keys are scoped to this dataset.
    pub fn decode_texture(&self, address: &str) -> Result<Arc<Texture>> {
        let key = address.to_ascii_lowercase();
        {
            let mut cache = self
                .textures
                .lock()
                .map_err(|_| Error::invalid("texture cache poisoned"))?;
            if let Some(i) = cache.entries.iter().position(|(k, _)| k == &key) {
                let entry = cache
                    .entries
                    .remove(i)
                    .ok_or_else(|| Error::invalid("cache entry disappeared"))?;
                let texture = Arc::clone(&entry.1);
                cache.entries.push_back(entry);
                return Ok(texture);
            }
        }
        let texture = Arc::new(self.assets.decode_texture(&key)?);
        let size = texture.rgba.len();
        let mut cache = self
            .textures
            .lock()
            .map_err(|_| Error::invalid("texture cache poisoned"))?;
        if size <= cache.budget && !cache.entries.iter().any(|(k, _)| k == &key) {
            while cache.bytes > cache.budget - size {
                if let Some((_, old)) = cache.entries.pop_front() {
                    cache.bytes -= old.rgba.len();
                } else {
                    break;
                }
            }
            cache.bytes += size;
            cache.entries.push_back((key, Arc::clone(&texture)));
        }
        Ok(texture)
    }
    pub fn icon_reference(&self, id: ItemId) -> Result<Option<crate::IconReference>> {
        self.wardrobe.icon_reference(id)
    }
    /// Original client icon; known basic-outfit equivalents are resolved with provenance.
    /// Unknown or absent icons remain None.
    pub fn decode_icon(&self, id: ItemId) -> Result<Option<Arc<Texture>>> {
        self.icon_reference(id)?
            .map(|icon| self.decode_texture(&icon.address))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resource_handle_is_send_and_sync() {
        fn assert_traits<T: Send + Sync>() {}
        assert_traits::<DnfResources>();
    }
    #[test]
    fn unknown_layout_is_explicit() {
        assert!(matches!(
            DnfResources::open("path-that-does-not-exist-noia-resources"),
            Err(Error::Unsupported(_))
        ));
    }
}
