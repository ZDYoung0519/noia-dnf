use super::*;

impl Render for WardrobeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div().flex().flex_col().size_full().min_h_0().gap_3().p_4();
        if self.resources.is_none() {
            return self.render_loading(cx);
        }
        body = body.child(self.render_controls(cx));
        body.child(
            div()
                .id("wardrobe-layout-scroll")
                .flex_1()
                .min_h_0()
                .overflow_x_scroll()
                .child(
                    div()
                        .flex()
                        .h_full()
                        .min_w(px(1096.))
                        .gap_4()
                        .child(self.render_workbench(cx))
                        .child(self.render_gallery(cx)),
                ),
        )
        .into_any_element()
    }
}
