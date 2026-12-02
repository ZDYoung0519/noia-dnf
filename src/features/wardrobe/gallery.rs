use super::*;

const COLUMNS: usize = 4;
const ROWS: usize = 2;
const PAGE_SIZE: usize = COLUMNS * ROWS;
const MEMORY_LIMIT: usize = 32;

pub(super) struct Gallery {
    search: Entity<InputState>,
    category: String,
    pub page: usize,
    total: usize,
    generation: u64,
    entries: Vec<(Preset, Option<usize>)>,
    images: HashMap<usize, Arc<RenderImage>>,
    errors: HashMap<usize, String>,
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

    #[inline(never)]
    pub(super) fn render_workbench(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .w(px(480.))
            .flex_shrink_0()
            .min_h_0()
            .gap_3()
            .child(
                div()
                    .flex()
                    .h(px(preview_pixels::STAGE_HEIGHT as f32))
                    .flex_shrink_0()
                    .gap_3()
                    .child(self.render_stage(cx))
                    .child(self.render_slots(cx)),
            )
            .child(div().border_b_1().border_color(cx.theme().border))
            .child(self.render_catalog(cx))
            .into_any_element()
    }

    #[inline(never)]
    fn render_preset_card(
        &self,
        index: usize,
        preset: &Preset,
        local: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = if let Some(image) = self.gallery.images.get(&index) {
            img(image.clone())
                .w(px(136.))
                .h(px(176.))
                .into_any_element()
        } else {
            div()
                .w(px(136.))
                .h(px(176.))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .child(if self.gallery.errors.contains_key(&index) {
                    label("预览不可用", "Preview unavailable")
                } else {
                    label("加载预览…", "Loading preview…")
                })
                .into_any_element()
        };
        let outfit = preset.outfit.clone();
        let tip = self
            .gallery
            .errors
            .get(&index)
            .cloned()
            .unwrap_or_else(|| preset.source.clone());
        let card = Button::new(format!("outfit-card-{index}"))
            .w(px(144.))
            .h(px(212.))
            .p_1()
            .disabled(self.loading)
            .tooltip(format!("{}\n{}", preset.name, tip))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .overflow_hidden()
                    .child(content)
                    .child(
                        div()
                            .text_xs()
                            .max_w(px(132.))
                            .truncate()
                            .child(preset.name.clone()),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let weapon = this.outfit.weapon;
                this.outfit = outfit.clone();
                if local.is_none() {
                    this.outfit.weapon = weapon;
                }
                this.rebuild(cx);
                this.load_catalog(cx);
            }));
        let mut wrapper = div().flex().flex_col().gap_1().child(card);
        if let Some(local) = local {
            wrapper = wrapper.child(
                Button::new(format!("remove-outfit-{index}"))
                    .xsmall()
                    .label(label("删除", "Delete"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut next = this.presets.clone();
                        next.remove(local);
                        match (settings::WardrobeSettings {
                            presets: next.clone(),
                        })
                        .save()
                        {
                            Ok(()) => {
                                this.presets = next;
                                this.load_gallery(cx);
                            }
                            Err(e) => {
                                this.status = e.to_string();
                                cx.notify();
                            }
                        }
                    })),
            );
        }
        wrapper.into_any_element()
    }

    #[inline(never)]
    pub(super) fn render_gallery(&self, cx: &mut Context<Self>) -> AnyElement {
        let filters = div().flex().flex_wrap().gap_1().children(
            [
                ("", "全部", "All"),
                ("default", "默认", "Default"),
                ("shop", "商城搭配", "Shop"),
                ("rare", "稀有", "Rare"),
                ("festival", "节日 / 主题", "Themes"),
                ("local", "我的套装", "My outfits"),
            ]
            .into_iter()
            .map(|(key, zh, en)| {
                Button::new(format!("outfit-filter-{key}"))
                    .xsmall()
                    .label(label(zh, en))
                    .toggled(self.gallery.category == key)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.gallery.category = key.into();
                        this.gallery.page = 0;
                        this.load_gallery(cx);
                    }))
            }),
        );
        let cards = div().flex().flex_col().gap_2().children(
            (0..ROWS)
                .map(|row| {
                    div().flex().gap_2().children(
                        (0..COLUMNS)
                            .map(|column| {
                                let index = row * COLUMNS + column;
                                if let Some((preset, local)) = self.gallery.entries.get(index) {
                                    self.render_preset_card(index, preset, *local, cx)
                                } else {
                                    div().w(px(144.)).h(px(212.)).into_any_element()
                                }
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>(),
        );
        let toolbar = div()
            .flex()
            .gap_2()
            .items_center()
            .child(div().flex_1().child(Input::new(&self.gallery.search)))
            .child(
                Button::new("search-outfits")
                    .small()
                    .label(label("搜索", "Search"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.page = 0;
                        this.load_gallery(cx);
                    })),
            );
        let pagination = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("outfits-prev")
                    .small()
                    .label("◀")
                    .disabled(self.gallery.page == 0)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.page = this.gallery.page.saturating_sub(1);
                        this.load_gallery(cx);
                    })),
            )
            .child(div().text_xs().child(format!(
                "{} / {} · {}",
                self.gallery.page + 1,
                self.gallery.total.div_ceil(PAGE_SIZE).max(1),
                self.gallery.total
            )))
            .child(
                Button::new("outfits-next")
                    .small()
                    .label("▶")
                    .disabled((self.gallery.page + 1) * PAGE_SIZE >= self.gallery.total)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.page += 1;
                        this.load_gallery(cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(600.))
            .min_h_0()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label("套装预览 · 休息首帧", "Outfits · first rest frame")),
            )
            .child(toolbar)
            .child(filters)
            .child(
                div()
                    .id("outfit-gallery")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(cards),
            )
            .child(pagination)
            .into_any_element()
    }
}
