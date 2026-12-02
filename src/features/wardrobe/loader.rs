use super::*;

impl WardrobeView {
    pub(super) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        let outfit = self.outfit.clone();
        let action = self.action.clone();
        let transition = self.character_transition();
        self.loading = true;
        if transition {
            self.tick_generation += 1;
            self.playing = false;
            self.status.clear();
        }
        let task = cx.background_executor().spawn(async move {
            let animation = resources
                .prepare_available_preview(&outfit, &action)
                .map_err(|e| e.to_string())?;
            let rendered = resources
                .render_animation(&animation)
                .map_err(|e| e.to_string())?;
            let images = preview_pixels::stage(&rendered)?
                .into_iter()
                .map(|image| {
                    render_image(
                        preview_pixels::STAGE_WIDTH,
                        preview_pixels::STAGE_HEIGHT,
                        image.into_raw(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let durations = rendered
                .frames
                .iter()
                .map(|frame| frame.duration_ms)
                .collect();
            Ok::<_, String>(Frames { images, durations })
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                if generation != this.generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(frames) => {
                        let same_action =
                            this.last_good.as_ref().is_some_and(|(outfit, action)| {
                                outfit.character == this.outfit.character && action == &this.action
                            });
                        this.frame = if same_action {
                            this.frame % frames.images.len()
                        } else {
                            0
                        };
                        this.last_good = Some((this.outfit.clone(), this.action.clone()));
                        this.frames = Some(frames);
                        this.status.clear();
                        this.timer(cx);
                    }
                    Err(e) => {
                        if let Some((outfit, action)) = this.last_good.clone() {
                            this.outfit = outfit;
                            this.action = action;
                            this.status = format!(
                                "{} {e}",
                                label(
                                    "加载失败，已恢复上一组合：",
                                    "Load failed; previous outfit restored:"
                                )
                            );
                            this.load_catalog(cx);
                        } else {
                            this.frames = None;
                            this.status = e;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn load_catalog(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        let generation = self.catalog_generation.fetch_add(1, Ordering::Relaxed) + 1;
        let search = self.search.read(cx).value().to_string();
        let query = ItemQuery {
            character: Some(self.outfit.character),
            slot: self.slot,
            weapons: Some(self.slot.is_none()),
            search: Some(search),
        };
        let all = resources
            .query_items(&query)
            .into_iter()
            .filter(|item| {
                self.slot.is_some()
                    || self.selectors.weapon_type.is_empty()
                    || item.weapon_type() == Some(self.selectors.weapon_type.as_str())
            })
            .collect::<Vec<_>>();
        self.total = all.len();
        if self.page * CATALOG_PAGE_SIZE >= self.total {
            self.page = 0;
        }
        self.items = all
            .into_iter()
            .skip(self.page * CATALOG_PAGE_SIZE)
            .take(CATALOG_PAGE_SIZE)
            .cloned()
            .collect();
        let equipped = self
            .outfit
            .weapon
            .into_iter()
            .chain(
                AvatarSlot::ALL
                    .into_iter()
                    .filter_map(|slot| self.equipped(slot)),
            )
            .collect::<HashSet<_>>();
        let mut needed = HashSet::new();
        let ids = equipped
            .iter()
            .copied()
            .chain(self.items.iter().map(|item| item.id))
            .filter(|id| needed.insert(*id))
            .collect::<Vec<_>>();
        let character = self.outfit.character;
        self.icons.clear();
        self.icon_errors.clear();
        let mut wearing = Vec::new();
        let mut catalog = Vec::new();
        for id in ids {
            if let Some(result) = self.icon_cache.get(character, id) {
                self.publish_icon(id, result);
            } else if equipped.contains(&id) {
                wearing.push(id);
            } else {
                catalog.push(id);
            }
        }
        let request = self.catalog_generation.clone();
        cx.spawn(async move |view, cx| {
            // One worker batch for equipped slots, one for the visible page. No per-icon
            // UI round-trip / repaint; obsolete batches stop between decoded icons.
            for ids in [wearing, catalog] {
                if ids.is_empty() {
                    continue;
                }
                let resources = resources.clone();
                let current = request.clone();
                let results = cx
                    .background_executor()
                    .spawn(async move {
                        let mut results = Vec::with_capacity(ids.len());
                        for id in ids {
                            if current.load(Ordering::Relaxed) != generation {
                                break;
                            }
                            results.push((id, icons::load(&resources, character, id)));
                        }
                        results
                    })
                    .await;
                let keep = view
                    .update(cx, |this, cx| {
                        if !this.active
                            || this.catalog_generation.load(Ordering::Relaxed) != generation
                        {
                            return false;
                        }
                        for (id, result) in results {
                            this.icon_cache.insert(character, id, result.clone());
                            this.publish_icon(id, result);
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    pub(super) fn publish_icon(&mut self, id: ItemId, result: Result<icons::ItemIcon, String>) {
        match result {
            Ok(icon) => {
                self.icons.insert(id, icon);
            }
            Err(error) => {
                self.icon_errors.insert(id, error);
            }
        }
    }
}
