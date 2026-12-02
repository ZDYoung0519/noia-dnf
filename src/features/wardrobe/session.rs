use super::*;

impl WardrobeView {
    #[cfg(test)]
    pub(crate) fn test_gunner_attack(&mut self, cx: &mut Context<Self>) {
        self.outfit = Outfit::defaults(CharacterId::Gunner);
        self.action = "attack".into();
        self.rebuild(cx);
        // Exercise playback as an explicit user play action; previews now start paused.
        self.playing = true;
        self.timer(cx);
        self.load_catalog(cx);
        self.load_gallery(cx);
    }
    #[cfg(test)]
    pub(crate) fn test_animation_frame(&self) -> Option<(usize, usize)> {
        (!self.loading)
            .then(|| self.frames.as_ref().map(|f| (self.frame, f.images.len())))
            .flatten()
    }
    #[cfg(test)]
    pub(crate) fn preview_test_result(&self) -> Option<Result<usize, String>> {
        if self.loading || !self.gallery_ready_for_test() {
            return None;
        }
        if self.items.iter().any(|item| {
            !self.icons.contains_key(&item.id) && !self.icon_errors.contains_key(&item.id)
        }) {
            return None;
        }
        for id in AvatarSlot::ALL
            .into_iter()
            .filter_map(|slot| self.equipped(slot))
            .chain(self.outfit.weapon)
        {
            if let Some(error) = self.icon_errors.get(&id) {
                return Some(Err(error.clone()));
            }
            if !self.icons.contains_key(&id) {
                return None;
            }
        }
        Some(
            self.frames
                .as_ref()
                .map(|frames| frames.images.len())
                .ok_or_else(|| self.status.clone()),
        )
    }
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(label("名称 / ID", "Name / ID")));
        let saved = settings::WardrobeSettings::load().map(|settings| settings.presets);
        let (presets, preset_error) = match saved {
            Ok(p) => (p, None),
            Err(e) => (vec![], Some(e.to_string())),
        };
        Self {
            active: false,
            path: None,
            resources: None,
            generation: 0,
            catalog_generation: Arc::new(AtomicU64::new(0)),
            tick_generation: 0,
            loading: false,
            status: String::new(),
            last_good: None,
            outfit: Outfit::defaults(CharacterId::Swordman),
            action: "rest".into(),
            frames: None,
            frame: 0,
            playing: false,
            slot: Some(AvatarSlot::Coat),
            page: 0,
            total: 0,
            items: vec![],
            icons: HashMap::new(),
            icon_cache: icons::Cache::default(),
            profession_icons: HashMap::new(),
            icon_errors: HashMap::new(),
            search,
            selectors: selectors::Selectors::new(window, cx),
            presets,
            builtins: serde_json::from_str(include_str!("presets.json")).unwrap_or_default(),
            preset_error,
            gallery: gallery::Gallery::new(window, cx),
        }
    }
    pub fn activate(&mut self, client_path: Option<PathBuf>, cx: &mut Context<Self>) {
        self.active = true;
        if self.path == client_path && self.resources.is_some() {
            self.load_gallery(cx);
            self.load_catalog(cx);
            cx.notify();
            return;
        }
        self.path = client_path;
        self.generation += 1;
        self.catalog_generation.fetch_add(1, Ordering::Relaxed);
        self.tick_generation += 1;
        self.gallery.reset_client();
        self.resources = None;
        self.selectors.character = None;
        self.frames = None;
        self.last_good = None;
        self.items.clear();
        self.icons.clear();
        self.icon_cache = icons::Cache::default();
        self.profession_icons.clear();
        self.icon_errors.clear();
        self.playing = false;
        self.loading = false;
        let Some(path) = self.path.clone() else {
            self.status = label(
                "请先在设置中选择客户端目录。",
                "Select the client directory in Settings first.",
            );
            cx.notify();
            return;
        };
        self.loading = true;
        self.status = label("正在读取客户端资源…", "Reading client resources…");
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move {
            DnfResources::open(path)
                .map(|resources| {
                    let cache = thumbnail_cache::ThumbnailCache::session(&resources);
                    (Arc::new(resources), cache)
                })
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                if generation != this.generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((r, cache)) => {
                        this.gallery.set_cache(cache);
                        this.resources = Some(r);
                        this.load_profession_icons(cx);
                        this.outfit = Outfit::defaults(CharacterId::Swordman);
                        this.action = "rest".into();
                        this.selectors.weapon_type.clear();
                        this.rebuild(cx);
                        this.load_catalog(cx);
                        this.load_gallery(cx);
                    }
                    Err(e) => {
                        this.status = e;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub fn shutdown(&mut self, cx: &mut Context<Self>) {
        self.active = false;
        self.generation += 1;
        self.catalog_generation.fetch_add(1, Ordering::Relaxed);
        self.gallery.reset_client();
        self.resources = None;
        self.frames = None;
        self.last_good = None;
        self.items.clear();
        self.icons.clear();
        self.icon_errors.clear();
        self.profession_icons.clear();
        self.icon_cache = icons::Cache::default();
        self.playing = false;
        self.tick_generation += 1;
        cx.notify();
    }
    pub(super) fn timer(&mut self, cx: &mut Context<Self>) {
        self.tick_generation += 1;
        if !self.active || !self.playing || self.frames.is_none() {
            return;
        }
        let generation = self.tick_generation;
        cx.spawn(async move |view, cx| {
            loop {
                let delay = view
                    .update(cx, |this, _| {
                        if !this.active || !this.playing || generation != this.tick_generation {
                            return None;
                        }
                        this.frames
                            .as_ref()
                            .and_then(|f| f.durations.get(this.frame))
                            .map(|d| playback::frame_delay(*d, 1.))
                    })
                    .ok()
                    .flatten();
                let Some(delay) = delay else {
                    break;
                };
                cx.background_executor().timer(delay).await;
                let keep = view
                    .update(cx, |this, cx| {
                        if !this.active || !this.playing || generation != this.tick_generation {
                            return false;
                        }
                        if let Some(f) = &this.frames {
                            this.frame = (this.frame + 1) % f.images.len();
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }
    pub(super) fn equipped(&self, slot: AvatarSlot) -> Option<ItemId> {
        match self
            .outfit
            .slots
            .get(&slot)
            .copied()
            .unwrap_or(SlotSelection::Default)
        {
            SlotSelection::Empty => None,
            SlotSelection::Item(i) => Some(i),
            SlotSelection::Default => self
                .resources
                .as_ref()?
                .characters()
                .iter()
                .find(|c| c.id == self.outfit.character)?
                .base_items
                .get(&slot)
                .copied(),
        }
    }
    pub(super) fn character_transition(&self) -> bool {
        self.frames.is_none()
            || self
                .last_good
                .as_ref()
                .is_none_or(|(outfit, _)| outfit.character != self.outfit.character)
    }
    pub(super) fn wear(&mut self, item: Item, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if item.weapon {
            self.outfit.set_weapon(Some(item.id));
        } else if let Some(slot) = item.slot {
            self.outfit.set(slot, SlotSelection::Item(item.id));
        }
        self.rebuild(cx);
        self.load_catalog(cx);
    }
}
impl Drop for WardrobeView {
    fn drop(&mut self) {
        self.catalog_generation.fetch_add(1, Ordering::Relaxed);
        // The last worker clone drops the session TempDir, after any pending write.
        // Also remove only recognizable PNG cache files from the old persistent format.
        if let Ok(base) = crate::config::store::path("cache/wardrobe") {
            std::thread::spawn(move || {
                if let Err(error) = thumbnail_cache::purge_legacy(&base) {
                    eprintln!("Failed to clear wardrobe PNG cache: {error}");
                }
            });
        }
    }
}
