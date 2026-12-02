use super::*;

pub(super) const COLUMNS: usize = 4;
pub(super) const ROWS: usize = 3;
pub(super) const PAGE_SIZE: usize = COLUMNS * ROWS;
const MEMORY_LIMIT: usize = 32;

pub(super) struct Gallery {
    pub(super) search: Entity<InputState>,
    pub(super) category: String,
    pub page: usize,
    pub(super) total: usize,
    generation: u64,
    pub(super) entries: Vec<(Preset, Option<usize>)>,
    pub(super) images: HashMap<usize, Arc<RenderImage>>,
    pub(super) errors: HashMap<usize, String>,
    cache: Option<thumbnail_cache::ThumbnailCache>,
    memory: std::collections::VecDeque<(String, Arc<RenderImage>)>,
}

impl Gallery {
    pub fn new(window: &mut Window, cx: &mut Context<WardrobeView>) -> Self {
        Self {
            search: cx.new(|cx| {
                InputState::new(window, cx).placeholder(label("搜索套装", "Search outfits"))
            }),
            category: String::new(),
            page: 0,
            total: 0,
            generation: 0,
            entries: vec![],
            images: HashMap::new(),
            errors: HashMap::new(),
            cache: None,
            memory: Default::default(),
        }
    }
    pub fn reset_client(&mut self) {
        self.invalidate();
        self.memory.clear();
        self.cache = None;
    }
    pub fn set_cache(&mut self, cache: thumbnail_cache::ThumbnailCache) {
        self.cache = Some(cache);
    }
    fn cached(&mut self, key: &str) -> Option<Arc<RenderImage>> {
        let position = self.memory.iter().position(|(k, _)| k == key)?;
        let entry = self.memory.remove(position)?;
        let image = entry.1.clone();
        self.memory.push_back(entry);
        Some(image)
    }
    fn remember(&mut self, key: String, image: Arc<RenderImage>) {
        self.memory.retain(|(k, _)| k != &key);
        self.memory.push_back((key, image));
        while self.memory.len() > MEMORY_LIMIT {
            self.memory.pop_front();
        }
    }
    pub fn invalidate(&mut self) {
        self.generation += 1;
        self.images.clear();
        self.errors.clear();
    }
}

impl WardrobeView {
    #[cfg(test)]
    pub(crate) fn release_handles_for_test(
        &self,
    ) -> (std::sync::Weak<DnfResources>, std::path::PathBuf) {
        (
            Arc::downgrade(self.resources.as_ref().unwrap()),
            self.gallery
                .cache
                .as_ref()
                .unwrap()
                .directory_for_test()
                .unwrap(),
        )
    }
    #[cfg(test)]
    pub(super) fn gallery_ready_for_test(&self) -> bool {
        assert!(self.gallery.entries.len() <= PAGE_SIZE);
        assert!(self.gallery.errors.is_empty(), "{:?}", self.gallery.errors);
        !self.gallery.entries.is_empty() && self.gallery.images.len() == self.gallery.entries.len()
    }

    #[cfg(test)]
    pub(crate) fn test_apply_preset(&mut self, cx: &mut Context<Self>) {
        assert!(!self.playing, "wardrobe must start paused");
        assert_eq!(self.frame, 0, "paused preview stays on its first frame");
        let icons = self
            .icons
            .iter()
            .map(|(id, icon)| (*id, icon.image.clone()))
            .collect::<Vec<_>>();
        // Rapid navigation cancels the old page; revisiting a loaded page restores
        // the same images immediately, without another per-icon worker sequence.
        if self.total > CATALOG_PAGE_SIZE {
            self.page = 1;
            self.load_catalog(cx);
            self.page = 0;
        }
        self.load_catalog(cx);
        assert_eq!(icons.len(), self.icons.len());
        for (id, image) in icons {
            assert!(Arc::ptr_eq(&image, &self.icons[&id].image));
        }
        // Reopening an already drawn page must reuse its images synchronously.
        let cached = self.gallery.images.clone();
        self.load_gallery(cx);
        assert_eq!(cached.len(), self.gallery.images.len());
        for (index, image) in cached {
            assert!(Arc::ptr_eq(&image, &self.gallery.images[&index]));
        }
        let old_image = self.frames.as_ref().unwrap().images[0].clone();
        self.outfit = self.gallery.entries[1].0.outfit.clone();
        self.rebuild(cx);
        self.load_catalog(cx);
        assert!(self.loading);
        assert!(!self.character_transition());
        assert!(Arc::ptr_eq(
            &old_image,
            &self.frames.as_ref().unwrap().images[0]
        ));
    }

    #[cfg(test)]
    pub(crate) fn test_apply_item(&mut self, cx: &mut Context<Self>) {
        let old_image = self.frames.as_ref().unwrap().images[0].clone();
        let item = self
            .items
            .iter()
            .find(|item| Some(item.id) != self.equipped(AvatarSlot::Coat))
            .expect("catalog coat")
            .clone();
        self.wear(item, cx);
        assert!(self.loading);
        assert!(!self.character_transition());
        assert!(Arc::ptr_eq(
            &old_image,
            &self.frames.as_ref().unwrap().images[0]
        ));
    }

    pub(super) fn load_gallery(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        self.gallery.invalidate();
        let generation = self.gallery.generation;
        let search = self.gallery.search.read(cx).value().to_lowercase();
        let default = Preset {
            name: label("默认装扮", "Default outfit"),
            outfit: Outfit::defaults(self.outfit.character),
            category: "default".into(),
            source: label("客户端基础装扮", "Client base outfit"),
        };
        let entries = std::iter::once((default, None))
            .chain(self.builtins.iter().cloned().map(|p| (p, None)))
            .chain(self.presets.iter().cloned().enumerate().map(|(i, mut p)| {
                p.category = "local".into();
                (p, Some(i))
            }))
            .filter(|(p, _)| {
                p.outfit.character == self.outfit.character
                    && (self.gallery.category.is_empty() || p.category == self.gallery.category)
                    && p.name.to_lowercase().contains(&search)
            })
            .collect::<Vec<_>>();
        self.gallery.total = entries.len();
        if self.gallery.page * PAGE_SIZE >= entries.len() {
            self.gallery.page = 0;
        }
        self.gallery.entries = entries
            .into_iter()
            .skip(self.gallery.page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .collect();
        let outfits = self
            .gallery
            .entries
            .iter()
            .map(|(p, _)| p.outfit.clone())
            .collect::<Vec<_>>();
        let mut pending = Vec::new();
        for (index, outfit) in outfits.into_iter().enumerate() {
            let key = thumbnail_cache::key(&outfit);
            if let Some(image) = self.gallery.cached(&key) {
                self.gallery.images.insert(index, image);
            } else {
                pending.push((index, outfit, key));
            }
        }
        let Some(cache) = self.gallery.cache.clone() else {
            return;
        };
        cx.spawn(async move |view, cx| {
            for (index, outfit, key) in pending {
                if !view
                    .update(cx, |this, _| {
                        this.active && this.gallery.generation == generation
                    })
                    .unwrap_or(false)
                {
                    break;
                }
                let resources = resources.clone();
                let cache = cache.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let (image, _) = cache.load(&resources, &outfit)?;
                        render_image(image.width(), image.height(), image.into_raw())
                    })
                    .await;
                let current = view
                    .update(cx, |this, cx| {
                        if this.gallery.generation != generation {
                            return false;
                        }
                        match result {
                            Ok(image) => {
                                this.gallery.remember(key, image.clone());
                                this.gallery.images.insert(index, image);
                            }
                            Err(error) => {
                                this.gallery.errors.insert(index, error);
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !current {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
}
