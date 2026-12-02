use super::super::*;
use super::style::choice_button;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_controls(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.loading && self.character_transition();
        div()
            .id("wardrobe-professions")
            .flex()
            .flex_col()
            .w(px(80.))
            .h_full()
            .flex_shrink_0()
            .p_2()
            .gap_2()
            .overflow_y_scroll()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .py_2()
                    .text_center()
                    .child(label("职业", "Class")),
            )
            .children(CharacterId::ALL.into_iter().map(|c| {
                let short = match c {
                    CharacterId::Swordman => label("男鬼剑", "Slayer"),
                    CharacterId::Fighter => label("女格斗", "Fighter"),
                    CharacterId::Gunner => label("男枪手", "Gunner M"),
                    CharacterId::Mage => label("女法师", "Mage"),
                    CharacterId::Priest => label("圣职者", "Priest"),
                    CharacterId::AtGunner => label("女枪手", "Gunner F"),
                };
                choice_button(
                    Button::new(format!("class-{}", c.key())),
                    self.outfit.character == c,
                    cx,
                )
                .w(px(64.))
                .h(px(72.))
                .p_1()
                .flex_shrink_0()
                .accessibility_label(character_name(c))
                .tooltip(character_name(c))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(match self.profession_icons.get(&c) {
                            Some(image) => {
                                img(image.clone()).w(px(56.)).h(px(36.)).into_any_element()
                            }
                            None => div().w(px(56.)).h(px(36.)).into_any_element(),
                        })
                        .child(div().text_xs().child(short)),
                )
                .disabled(busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.outfit.character == c {
                        return;
                    }
                    this.outfit = Outfit::defaults(c);
                    this.selectors.weapon_type.clear();
                    this.gallery.page = 0;
                    this.load_gallery(cx);
                    this.action = "rest".into();
                    this.page = 0;
                    this.rebuild(cx);
                    this.load_catalog(cx);
                }))
            }))
            .into_any_element()
    }
}
