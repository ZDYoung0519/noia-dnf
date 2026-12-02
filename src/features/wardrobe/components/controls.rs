use super::super::*;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_controls(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let classes = div()
            .flex()
            .gap_1()
            .children(CharacterId::ALL.into_iter().map(|c| {
                Button::new(format!("class-{}", c.key()))
                    .w(px(92.))
                    .h(px(62.))
                    .p_1()
                    .accessibility_label(character_name(c))
                    .tooltip(character_name(c))
                    .child(match self.profession_icons.get(&c) {
                        Some(image) => img(image.clone()).w(px(84.)).h(px(54.)).into_any_element(),
                        None => div().text_xs().child(character_name(c)).into_any_element(),
                    })
                    .toggled(self.outfit.character == c)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.outfit = Outfit::defaults(c);
                        this.gallery.page = 0;
                        this.load_gallery(cx);
                        this.action = "stay".into();
                        this.page = 0;
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    }))
            }));
        let raw_actions = self
            .resources
            .as_ref()
            .unwrap()
            .characters()
            .iter()
            .find(|c| c.id == self.outfit.character)
            .unwrap()
            .actions
            .clone();
        let mut actions = Vec::new();
        let mut groups = HashSet::new();
        for action in &raw_actions {
            let group = ["attack", "damage"].into_iter().find(|prefix| {
                action
                    .id
                    .strip_prefix(prefix)
                    .is_some_and(|suffix| suffix.parse::<u32>().is_ok())
            });
            if let Some(group) = group {
                if !groups.insert(group) {
                    continue;
                }
                let members = raw_actions
                    .iter()
                    .filter(|action| {
                        action
                            .id
                            .strip_prefix(group)
                            .is_some_and(|suffix| suffix.parse::<u32>().is_ok())
                    })
                    .collect::<Vec<_>>();
                let mut merged = action.clone();
                merged.id = group.into();
                merged.unsupported = members.iter().find_map(|action| action.unsupported.clone());
                merged.frame_count = members.iter().try_fold(0, |count, action| {
                    action.frame_count.map(|frames| count + frames)
                });
                actions.push(merged);
            } else {
                actions.push(action.clone());
            }
        }
        let actions = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(actions.into_iter().map(|a| {
                let action = a.id.clone();
                Button::new(format!("action-{}", a.id))
                    .xsmall()
                    .label(action_name(&a.id))
                    .toggled(self.action == action)
                    .disabled(busy || a.unsupported.is_some())
                    .tooltip(a.unsupported.unwrap_or_default())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.action = action.clone();
                        this.rebuild(cx);
                    }))
            }));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(classes)
            .child(actions)
            .children((!self.status.is_empty()).then(|| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.status.clone())
            }))
            .into_any_element()
    }
}
