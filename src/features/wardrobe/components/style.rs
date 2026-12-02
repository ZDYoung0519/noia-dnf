use super::super::*;
use gpui_kit::component::button::{ButtonCustomVariant, ButtonVariants as _};

/// Consistent hover/selection treatment for slots, portraits, presets and filters.
pub(super) fn choice_button(button: Button, selected: bool, cx: &App) -> Button {
    button
        .custom(
            ButtonCustomVariant::new(cx)
                .color(cx.theme().link)
                .hover(cx.theme().link.opacity(0.09))
                .active(cx.theme().link.opacity(0.2)),
        )
        .rounded_md()
        .border_1()
        .border_color(if selected {
            cx.theme().link
        } else {
            cx.theme().border.opacity(0.7)
        })
        .bg(if selected {
            cx.theme().link.opacity(0.14)
        } else {
            cx.theme().background
        })
        .text_color(if selected {
            cx.theme().link
        } else {
            cx.theme().foreground
        })
        .toggled(selected)
}

#[derive(Clone, Copy)]
pub(super) enum Pager {
    Items,
    Outfits,
}

impl WardrobeView {
    pub(super) fn render_pagination(
        &self,
        kind: Pager,
        page: usize,
        total: usize,
        size: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pages = total.div_ceil(size).max(1);
        let prefix = match kind {
            Pager::Items => "items",
            Pager::Outfits => "outfits",
        };
        let button = |suffix: &str, path: &'static str, tip: String, disabled: bool| {
            Button::new(format!("{prefix}-{suffix}"))
                .ghost()
                .small()
                .w(px(30.))
                .h(px(30.))
                .rounded_md()
                .icon(Icon::default().path(path).size(px(16.)))
                .tooltip(tip.clone())
                .accessibility_label(tip)
                .disabled(disabled)
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} {total}", label("共", "Total"))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p_1()
                    .rounded_lg()
                    .bg(cx.theme().muted.opacity(0.6))
                    .child(
                        button(
                            "prev",
                            "icons/lucide/chevron-left.svg",
                            label("上一页", "Previous page"),
                            page == 0,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.change_page(kind, page.saturating_sub(1), cx)
                        })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_center()
                            .min_w(px(62.))
                            .child(format!("{} / {pages}", page + 1)),
                    )
                    .child(
                        button(
                            "next",
                            "icons/lucide/chevron-right.svg",
                            label("下一页", "Next page"),
                            page + 1 >= pages,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.change_page(kind, page + 1, cx)),
                        ),
                    ),
            )
            .into_any_element()
    }
    fn change_page(&mut self, kind: Pager, page: usize, cx: &mut Context<Self>) {
        match kind {
            Pager::Items => {
                self.page = page;
                self.load_catalog(cx);
            }
            Pager::Outfits => {
                self.gallery.page = page;
                self.load_gallery(cx);
            }
        }
    }
}
