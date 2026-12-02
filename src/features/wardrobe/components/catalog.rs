use super::super::*;
use super::style::{Pager, choice_button};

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
        choice_button(Button::new(format!("item-{}", item.id.0)), selected, cx)
            .accessibility_label(format!("{title} · {}", item.id.0))
            .w(px(32.))
            .h(px(32.))
            .p_0()
            .flex_shrink_0()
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
        use gpui_kit::component::{button::ButtonVariants as _, select::Select};
        let busy = self.loading && self.character_transition();
        let title = self
            .slot
            .map(slot_name)
            .unwrap_or_else(|| label("武器", "Weapon"));
        let heading = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(32.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(if self.slot.is_none() {
                div()
                    .w(px(162.))
                    .child(
                        Select::new(&self.selectors.weapon)
                            .small()
                            .accessibility_label(label("武器类型", "Weapon type"))
                            .disabled(busy),
                    )
                    .into_any_element()
            } else {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label("点击图标试穿", "Select an item to try on"))
                    .into_any_element()
            });
        let toolbar = div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.search).small()),
            )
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
                    .ghost()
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
        let mut grid = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .h_full()
            .min_h(px((CATALOG_ROWS * 32 + (CATALOG_ROWS - 1) * 4) as f32))
            .justify_between();
        for row in 0..CATALOG_ROWS {
            let mut cells = div().flex().gap_2().flex_shrink_0();
            for column in 0..CATALOG_COLUMNS {
                let index = row * CATALOG_COLUMNS + column;
                cells = if let Some(item) = self.items.get(index) {
                    cells.child(self.render_catalog_item(item.clone(), cx))
                } else {
                    cells.child(div().size(px(32.)).flex_shrink_0())
                };
            }
            grid = grid.child(cells);
        }
        let list = div()
            .id("wardrobe-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(if self.total == 0 {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .h(px(276.))
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(label("没有匹配的装扮", "No matching items"))
                    .child(div().mt_2().text_xs().child(label(
                        "尝试其他关键词或武器类型",
                        "Try another search or weapon type",
                    )))
                    .into_any_element()
            } else {
                grid.into_any_element()
            });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(heading)
            .child(toolbar)
            .child(list)
            .child(self.render_pagination(
                Pager::Items,
                self.page,
                self.total,
                CATALOG_PAGE_SIZE,
                cx,
            ))
            .into_any_element()
    }
}
