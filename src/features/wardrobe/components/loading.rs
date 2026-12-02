use super::super::*;
use gpui_kit::component::{StyledExt as _, button::ButtonVariants as _, spinner::Spinner};

impl WardrobeView {
    #[inline(never)]
    pub(in crate::features::wardrobe) fn render_loading(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .max_w(px(440.))
            .w_full();
        let content = if self.path.is_none() {
            content
                .child(
                    Icon::default()
                        .path("icons/lucide/folder-open.svg")
                        .size(px(36.))
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    Button::new("wardrobe-settings")
                        .primary()
                        .label(label("前往设置客户端路径", "Set client directory"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettings))),
                )
        } else if self.loading {
            content
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(64.))
                        .rounded_full()
                        .bg(cx.theme().muted)
                        .child(
                            Spinner::new()
                                .icon(Icon::default().path("icons/lucide/loader-circle.svg")),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .child(label("正在读取客户端资源", "Loading client resources")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(label(
                            "正在准备试衣间，请稍候",
                            "Preparing your wardrobe. Please wait.",
                        )),
                )
        } else {
            content
                .child(
                    Icon::default()
                        .path("icons/lucide/circle-alert.svg")
                        .size(px(32.))
                        .text_color(cx.theme().danger),
                )
                .child(div().text_sm().font_medium().child(label(
                    "客户端资源读取失败",
                    "Unable to load client resources",
                )))
                .child(
                    div()
                        .id("client-load-error")
                        .max_h(px(120.))
                        .w_full()
                        .overflow_y_scroll()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.status.clone()),
                )
                .child(
                    Button::new("wardrobe-retry")
                        .outline()
                        .label(label("重新加载", "Retry"))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.activate(this.path.clone(), cx)),
                        ),
                )
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .p_6()
            .child(content)
            .into_any_element()
    }
}
