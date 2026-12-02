use super::super::*;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut canvas = div()
            .relative()
            .w_full()
            .h(px(192.))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(rgb(0x19212c))
            .rounded_md();
        if let Some(image) = self.frames.as_ref().and_then(|f| f.images.get(self.frame)) {
            canvas = canvas.child(
                img(image.clone())
                    .w(px(preview_pixels::WIDTH as f32))
                    .h(px(preview_pixels::HEIGHT as f32)),
            );
        }
        if self.loading {
            canvas = canvas.child(
                div()
                    .absolute()
                    .top_2()
                    .right_2()
                    .p_1()
                    .rounded_md()
                    .bg(rgb(0x273444))
                    .text_color(rgb(0xffffff))
                    .child(
                        gpui_kit::component::spinner::Spinner::new()
                            .icon(Icon::default().path("icons/lucide/loader-circle.svg"))
                            .small(),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .gap_2()
            .child(canvas)
            .child(
                Button::new("play-animation")
                    .small()
                    .label(if self.playing {
                        label("暂停", "Pause")
                    } else {
                        label("播放", "Play")
                    })
                    .disabled(busy || self.frames.is_none())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playing = !this.playing;
                        this.timer(cx);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}
