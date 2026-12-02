use crate::app::navigation::Page;
use gpui_kit::{component::ActiveTheme as _, *};

pub fn page_header(page: Page, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .flex_shrink_0()
        .px_8()
        .py_5()
        .border_b_1()
        .border_color(cx.theme().border)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(div().flex_shrink_0().child(page.title()))
}
