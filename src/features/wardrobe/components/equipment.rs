use super::super::*;
use super::style::choice_button;
use gpui_kit::component::button::ButtonVariants as _;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_equipment_cell(
        &self,
        slot: Option<AvatarSlot>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = slot
            .and_then(|slot| self.equipped(slot))
            .or_else(|| slot.is_none().then_some(self.outfit.weapon).flatten());
        let part = slot
            .map(slot_name)
            .unwrap_or_else(|| label("武器", "Weapon"));
        let name = id
            .map(|id| {
                self.resources
                    .as_ref()
                    .and_then(|r| r.item(id))
                    .and_then(|item| item.name.clone())
                    .unwrap_or_else(|| id.0.to_string())
            })
            .unwrap_or_else(|| label("未穿戴", "Empty"));
        let icon = id.and_then(|id| self.icons.get(&id));
        let mut tip = format!("{part} · {name}");
        if icon.is_some_and(|icon| icon.thumbnail) {
            tip.push_str(&label("\n外观缩略图", "\nAppearance thumbnail"));
        }
        if let Some(id) = id
            && icon.is_none()
        {
            tip.push_str(&if self.icon_errors.contains_key(&id) {
                label("\n图标不可用", "\nIcon unavailable")
            } else {
                label("\n图标加载中…", "\nLoading icon…")
            });
        }
        let content = match icon {
            Some(icon) => img(icon.image.clone()).size(px(44.)).into_any_element(),
            None if id.is_none() || id.is_some_and(|id| self.icon_errors.contains_key(&id)) => {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(part.clone())
                    .into_any_element()
            }
            None => Icon::default()
                .path(
                    if id.is_some_and(|id| !self.icon_errors.contains_key(&id)) {
                        "icons/lucide/loader-circle.svg"
                    } else {
                        "icons/lucide/circle-dashed.svg"
                    },
                )
                .size_4()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        };
        choice_button(
            Button::new(format!(
                "equipped-{}",
                slot.map(|s| s.folder()).unwrap_or("weapon")
            )),
            self.slot == slot,
            cx,
        )
        .accessibility_label(format!("{part} · {name}"))
        .w(px(48.))
        .h(px(48.))
        .p_0()
        .disabled(self.loading && self.character_transition())
        .tooltip(tip)
        .child(content)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.slot = slot;
            this.page = 0;
            this.load_catalog(cx);
        }))
        .into_any_element()
    }

    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_equipment_grid(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = [
            [AvatarSlot::Hat, AvatarSlot::Hair, AvatarSlot::Face],
            [AvatarSlot::Chest, AvatarSlot::Coat, AvatarSlot::Skin],
            [AvatarSlot::Waist, AvatarSlot::Pants, AvatarSlot::Shoes],
        ];
        let mut grid = div().flex().flex_col().gap_1();
        for (index, row) in rows.into_iter().enumerate() {
            let extra = match index {
                0 => self.render_equipment_cell(None, cx),
                1 => Button::new("aura-placeholder")
                    .ghost()
                    .border_1()
                    .border_color(cx.theme().border.opacity(0.5))
                    .bg(cx.theme().muted.opacity(0.35))
                    .disabled(true)
                    .accessibility_label(label("光环 · 暂未接入", "Aura · Not available yet"))
                    .w(px(48.))
                    .h(px(48.))
                    .p_0()
                    .tooltip(label("光环 · 暂未接入", "Aura · Not available yet"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label("光环", "Aura")),
                    )
                    .into_any_element(),
                _ => div().size(px(48.)).flex_shrink_0().into_any_element(),
            };
            grid = grid.child(
                div().flex().gap_1().child(extra).children(
                    row.into_iter()
                        .map(|slot| self.render_equipment_cell(Some(slot), cx)),
                ),
            );
        }
        grid.into_any_element()
    }

    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_slots(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut slots = div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(204.))
            .h_full()
            .justify_center()
            .flex_shrink_0()
            .child(self.render_equipment_grid(cx));
        slots = slots.child(
            Button::new("restore-outfit")
                .ghost()
                .small()
                .label(label("恢复基础装扮", "Restore defaults"))
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    let weapon = this.outfit.weapon;
                    this.outfit = Outfit::defaults(this.outfit.character);
                    this.outfit.weapon = weapon;
                    this.rebuild(cx);
                    this.load_catalog(cx);
                })),
        );
        if let Some(e) = &self.preset_error {
            slots = slots.child(div().text_xs().child(e.clone()));
        }
        slots.into_any_element()
    }
}
