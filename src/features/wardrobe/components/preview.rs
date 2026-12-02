use super::super::*;
use gpui_kit::component::button::ButtonVariants as _;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut canvas = div()
            .relative()
            .w(px(preview_pixels::STAGE_WIDTH as f32))
            .flex_shrink_0()
            .h(px(preview_pixels::STAGE_HEIGHT as f32))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(rgb(0x19212c))
            .rounded_md();
        if let Some(image) = self.frames.as_ref().and_then(|f| f.images.get(self.frame)) {
            canvas = canvas.child(
                img(image.clone())
                    .w(px(preview_pixels::STAGE_WIDTH as f32))
                    .h(px(preview_pixels::STAGE_HEIGHT as f32)),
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
        canvas
            .child(
                div().absolute().top_2().left_2().child(
                    Button::new("play-animation")
                        .primary()
                        .w(px(32.))
                        .h(px(32.))
                        .p_0()
                        .tooltip(if self.playing {
                            label("暂停", "Pause")
                        } else {
                            label("播放", "Play")
                        })
                        .accessibility_label(if self.playing {
                            label("暂停", "Pause")
                        } else {
                            label("播放", "Play")
                        })
                        .icon(
                            Icon::default()
                                .size(px(18.))
                                .text_color(cx.theme().primary_foreground)
                                .path(if self.playing {
                                    "icons/lucide/pause.svg"
                                } else {
                                    "icons/lucide/play.svg"
                                }),
                        )
                        .disabled(busy || self.frames.is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = !this.playing;
                            this.timer(cx);
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }
}
