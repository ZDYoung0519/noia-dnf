use super::super::*;
use gpui_kit::component::{button::ButtonVariants as _, select::Select, spinner::Spinner};

pub(super) const PANEL_HEIGHT: f32 = preview_pixels::STAGE_HEIGHT as f32 + 42.;

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let play_label = if self.playing {
            label("暂停", "Pause")
        } else {
            label("播放", "Play")
        };
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(40.))
            .px_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("play-animation")
                    .primary()
                    .w(px(30.))
                    .h(px(30.))
                    .p_0()
                    .tooltip(play_label.clone())
                    .accessibility_label(play_label)
                    .icon(
                        Icon::default()
                            .size(px(17.))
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
            )
            .child(
                div().w(px(138.)).child(
                    Select::new(&self.selectors.action)
                        .small()
                        .placeholder(label("动作", "Animation"))
                        .accessibility_label(label("预览动作", "Preview animation"))
                        .disabled(busy),
                ),
            );
        let mut stage = div()
            .relative()
            .w_full()
            .h(px(preview_pixels::STAGE_HEIGHT as f32))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();
        if let Some(image) = self.frames.as_ref().and_then(|f| f.images.get(self.frame)) {
            stage = stage.child(
                img(image.clone())
                    .w(px(preview_pixels::STAGE_WIDTH as f32))
                    .h(px(preview_pixels::STAGE_HEIGHT as f32)),
            );
        }
        if self.loading {
            stage = stage.child(
                div()
                    .absolute()
                    .bottom_2()
                    .left_2()
                    .p_1()
                    .rounded_md()
                    .bg(cx.theme().background)
                    .text_color(cx.theme().link)
                    .child(
                        Spinner::new()
                            .small()
                            .icon(Icon::default().path("icons/lucide/loader-circle.svg")),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .w(px(preview_pixels::STAGE_WIDTH as f32))
            .h(px(PANEL_HEIGHT))
            .flex_shrink_0()
            .bg(cx.theme().muted.opacity(0.55))
            .border_1()
            .border_color(cx.theme().border)
            .rounded_lg()
            .overflow_hidden()
            .child(toolbar)
            .child(stage)
            .into_any_element()
    }
}
