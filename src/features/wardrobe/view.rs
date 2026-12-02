use super::*;

impl Render for WardrobeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.resources.is_none() {
            return self.render_loading(cx);
        }
        self.sync_selectors(window, cx);
        div()
            .flex()
            .size_full()
            .min_h_0()
            .child(self.render_controls(cx))
            .child(
                div()
                    .id("wardrobe-layout-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .h_full()
                            .min_w(px(1116.))
                            .p_3()
                            .gap_3()
                            .child(self.render_workbench(cx))
                            .child(self.render_gallery(cx)),
                    ),
            )
            .into_any_element()
    }
}
