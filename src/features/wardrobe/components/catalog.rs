use super::super::*;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_catalog_item(
        &self,
        item: Item,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let icon = self.icons.get(&item.id);
        let selected = if item.weapon {
            self.outfit.weapon == Some(item.id)
        } else {
            item.slot.and_then(|s| self.equipped(s)) == Some(item.id)
        };
        let title = item.name.clone().unwrap_or_else(|| item.id.0.to_string());
        let mut tip = format!("{title}\nID: {}", item.id.0);
        if icon.is_some_and(|icon| icon.thumbnail) {
            tip.push_str(&label("\n外观缩略图", "\nAppearance thumbnail"));
        }
        if let Some(error) = self.icon_errors.get(&item.id) {
            tip.push_str(&format!(
                "\n{}: {error}",
                label("图标不可用", "Icon unavailable")
            ));
        }
        let content = match icon {
            Some(icon) => img(icon.image.clone()).size(px(28.)).into_any_element(),
            None => Icon::default()
                .path(if self.icon_errors.contains_key(&item.id) {
                    "icons/lucide/circle-dashed.svg"
                } else {
                    "icons/lucide/loader-circle.svg"
                })
                .size_4()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        };
        Button::new(format!("item-{}", item.id.0))
            .accessibility_label(format!("{title} · {}", item.id.0))
            .w(px(36.))
            .h(px(36.))
            .p_0()
            .flex_shrink_0()
            .toggled(selected)
            .disabled(busy)
            .tooltip(tip)
            .child(content)
            .on_click(cx.listener(move |this, _, _, cx| this.wear(item.clone(), cx)))
            .into_any_element()
    }
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_catalog(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let toolbar = div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                div().text_sm().flex_shrink_0().child(
                    self.slot
                        .map(slot_name)
                        .unwrap_or_else(|| label("武器", "Weapon")),
                ),
            )
            .child(div().flex_1().child(Input::new(&self.search)))
            .child(
                Button::new("search-items")
                    .small()
                    .label(label("搜索", "Search"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = 0;
                        this.load_catalog(cx);
                    })),
            )
            .child(
                Button::new("clear-slot")
                    .small()
                    .label(label("卸下", "Unequip"))
                    .disabled(busy || self.slot == Some(AvatarSlot::Skin))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.slot {
                            this.outfit.set(s, SlotSelection::Empty);
                        } else {
                            this.outfit.set_weapon(None);
                        }
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    })),
            );
        let mut catalog = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        let mut grid = div().flex().flex_col().items_center().gap_1();
        for row in 0..CATALOG_ROWS {
            let mut cells = div().flex().gap_1();
            for column in 0..CATALOG_COLUMNS {
                let index = row * CATALOG_COLUMNS + column;
                cells = if let Some(item) = self.items.get(index) {
                    cells.child(self.render_catalog_item(item.clone(), cx))
                } else {
                    cells.child(div().size(px(36.)).flex_shrink_0())
                };
            }
            grid = grid.child(cells);
        }
        let list = div()
            .id("wardrobe-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(grid);
        catalog = catalog.child(list).child(
            div()
                .flex()
                .gap_2()
                .child(
                    Button::new("items-prev")
                        .small()
                        .label("◀")
                        .disabled(self.page == 0)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = this.page.saturating_sub(1);
                            this.load_catalog(cx);
                        })),
                )
                .child(div().text_xs().child(format!(
                    "{} / {}",
                    self.page + 1,
                    self.total.div_ceil(CATALOG_PAGE_SIZE).max(1)
                )))
                .child(
                    Button::new("items-next")
                        .small()
                        .label("▶")
                        .disabled((self.page + 1) * CATALOG_PAGE_SIZE >= self.total)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page += 1;
                            this.load_catalog(cx);
                        })),
                ),
        );
        catalog.into_any_element()
    }
}
