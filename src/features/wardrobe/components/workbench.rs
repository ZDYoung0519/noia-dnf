use super::super::*;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_workbench(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .w(px(498.))
            .flex_shrink_0()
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
                    .h(px(super::preview::PANEL_HEIGHT))
                    .flex_shrink_0()
                    .gap_2()
                    .child(self.render_stage(cx))
                    .child(self.render_slots(cx)),
            )
            .children((!self.status.is_empty()).then(|| {
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(self.status.clone())
            }))
            .child(div().border_b_1().border_color(cx.theme().border))
            .child(self.render_catalog(cx))
            .into_any_element()
    }
}
