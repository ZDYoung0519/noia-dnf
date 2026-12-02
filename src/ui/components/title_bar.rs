use crate::ui::language::text;
use gpui_kit::{
    component::{ActiveTheme as _, StyledExt as _, TitleBar},
    *,
};

pub const HEIGHT: Pixels = px(52.0);
pub const SIDEBAR_WIDTH: Pixels = px(224.0);

/// The sidebar owns the top-left branding, aligned with the content title bar.
pub fn brand(expansion: f32, cx: &App) -> impl IntoElement + use<> {
    div()
        .id("sidebar-brand")
        .window_control_area(WindowControlArea::Drag)
        .flex()
        .items_center()
        .h(HEIGHT)
        .w_full()
        .flex_shrink_0()
        .px_5()
        .gap_3()
        .border_r_1()
        .border_b_1()
        .border_color(cx.theme().sidebar_border)
        .bg(cx.theme().tokens.sidebar)
        .text_color(cx.theme().sidebar_foreground)
        .text_sm()
        .font_semibold()
        .child(
            img(crate::ui::assets::APP_LOGO)
                .size(px(24.0))
                .flex_shrink_0(),
        )
        .child(
            div()
                .whitespace_nowrap()
                .flex_shrink_0()
                .opacity(expansion)
                .child("Noia DNF"),
        )
}

/// Only spans the content column. Official controls retain Windows hit testing.
pub fn title_bar(
    controls: Entity<super::title_bar_controls::TitleBarControls>,
    cx: &App,
) -> TitleBar {
    TitleBar::new()
        .h(HEIGHT)
        .bg(cx.theme().tokens.sidebar)
        .border_color(cx.theme().sidebar_border)
        .child(
            div()
                .flex()
                .w_full()
                .h_full()
                .items_center()
                .justify_end()
                .pr_4()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(cx.theme().tokens.sidebar_accent)
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            div()
                                .size(px(6.0))
                                .rounded_full()
                                .bg(cx.theme().muted_foreground),
                        )
                        .child(text("game.unknown")),
                )
                .child(controls),
        )
}
