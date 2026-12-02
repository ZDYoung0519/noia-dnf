use super::super::*;
use super::style::{Pager, choice_button};
use crate::features::wardrobe::gallery::{COLUMNS, PAGE_SIZE, ROWS};
use gpui_kit::component::{button::ButtonVariants as _, spinner::Spinner};

impl WardrobeView {
    fn preset_selected(&self, preset: &Preset, local: bool) -> bool {
        if self.outfit.character != preset.outfit.character
            || (local && self.outfit.weapon != preset.outfit.weapon)
        {
            return false;
        }
        let base = self.resources.as_ref().and_then(|r| {
            r.characters()
                .iter()
                .find(|c| c.id == self.outfit.character)
        });
        AvatarSlot::ALL.into_iter().all(|slot| {
            let expected = match preset
                .outfit
                .slots
                .get(&slot)
                .copied()
                .unwrap_or(SlotSelection::Default)
            {
                SlotSelection::Item(id) => Some(id),
                SlotSelection::Empty => None,
                SlotSelection::Default => base.and_then(|c| c.base_items.get(&slot).copied()),
            };
            self.equipped(slot) == expected
        })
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
                .w(px(114.))
                .h(px(148.))
                .into_any_element()
        } else {
            div()
                .w(px(114.))
                .h(px(148.))
                .flex()
                .flex_col()
                .gap_2()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .children((!self.gallery.errors.contains_key(&index)).then(|| {
                    Spinner::new()
                        .small()
                        .icon(Icon::default().path("icons/lucide/loader-circle.svg"))
                }))
                .child(if self.gallery.errors.contains_key(&index) {
                    label("预览不可用", "Preview unavailable")
                } else {
                    label("加载预览", "Loading preview")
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
        let card = choice_button(
            Button::new(format!("outfit-card-{index}")),
            self.preset_selected(preset, local.is_some()),
            cx,
        )
        .w(px(138.))
        .h(px(176.))
        .p_0()
        .overflow_hidden()
        .disabled(self.loading)
        .tooltip(format!("{}\n{}", preset.name, tip))
        .accessibility_label(preset.name.clone())
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(content)
                .child(
                    div()
                        .text_xs()
                        .w(px(124.))
                        .truncate()
                        .text_center()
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
                    .ghost()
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
    pub(in crate::features::wardrobe) fn render_gallery(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filters = div()
            .flex()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().muted.opacity(0.6))
            .children(
                [
                    ("", "全部", "All"),
                    ("default", "基础", "Base"),
                    ("shop", "商城", "Shop"),
                    ("rare", "稀有", "Rare"),
                    ("festival", "节日", "Themes"),
                    ("local", "我的", "Saved"),
                ]
                .into_iter()
                .map(|(key, zh, en)| {
                    choice_button(
                        Button::new(format!("outfit-filter-{key}")),
                        self.gallery.category == key,
                        cx,
                    )
                    .small()
                    .flex_1()
                    .min_w_0()
                    .label(label(zh, en))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.gallery.category == key {
                            return;
                        }
                        this.gallery.category = key.into();
                        this.gallery.page = 0;
                        this.load_gallery(cx);
                    }))
                }),
            );
        let cards = div().flex().flex_col().items_center().gap_2().children(
            (0..ROWS)
                .map(|row| {
                    div().flex().gap_1().children(
                        (0..COLUMNS)
                            .map(|column| {
                                let index = row * COLUMNS + column;
                                if let Some((preset, local)) = self.gallery.entries.get(index) {
                                    self.render_preset_card(index, preset, *local, cx)
                                } else {
                                    div().w(px(138.)).h(px(176.)).into_any_element()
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.gallery.search).small()),
            )
            .child(
                Button::new("search-outfits")
                    .small()
                    .label(label("搜索", "Search"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.page = 0;
                        this.load_gallery(cx);
                    })),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(582.))
            .min_h_0()
            .p_2()
            .gap_3()
            .rounded_xl()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(32.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label("套装搭配", "Outfit collection")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label("休息姿态预览", "Rest pose previews")),
                    ),
            )
            .child(toolbar)
            .child(filters)
            .child(
                div()
                    .id("outfit-gallery")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(if self.gallery.total == 0 {
                        div()
                            .h(px(320.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(label(
                                "没有匹配的套装，试试其他分类或关键词",
                                "No outfits match. Try another category or search.",
                            ))
                            .into_any_element()
                    } else {
                        cards.into_any_element()
                    }),
            )
            .child(self.render_pagination(
                Pager::Outfits,
                self.gallery.page,
                self.gallery.total,
                PAGE_SIZE,
                cx,
            ))
            .into_any_element()
    }
}
