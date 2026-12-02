use super::*;
use gpui_kit::component::TitleBar;

struct WardrobeWindow {
    wardrobe: Entity<WardrobeView>,
}
impl Render for WardrobeWindow {
    #[inline(never)]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                TitleBar::new()
                    .h(px(40.))
                    .bg(cx.theme().tokens.sidebar)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(img(crate::ui::assets::APP_LOGO).size(px(20.)))
                            .child(
                                div()
                                    .text_sm()
                                    .child(label("Noia DNF · 试衣间", "Noia DNF · Wardrobe")),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.wardrobe.clone()))
    }
}

pub(crate) fn open(
    client_path: Option<PathBuf>,
    cx: &mut App,
) -> gpui_kit::Result<(AnyWindowHandle, WeakEntity<WardrobeView>)> {
    let mut view = None;
    let (handle, _) = gpui_kit::open_window(
        WindowOptions {
            show: !cfg!(test),
            focus: !cfg!(test),
            titlebar: Some(TitlebarOptions {
                title: Some(label("Noia DNF · 试衣间", "Noia DNF · Wardrobe").into()),
                ..TitleBar::title_bar_options()
            }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1200.), px(800.)),
                cx,
            ))),
            window_min_size: Some(size(px(760.), px(600.))),
            ..TitleBar::window_options()
        },
        cx,
        |window, cx| {
            let wardrobe = cx.new(|cx| WardrobeView::new(window, cx));
            let weak = wardrobe.downgrade();
            view = Some(weak.clone());
            window.on_window_should_close(cx, move |_, cx| {
                let _ = weak.update(cx, |view, cx| view.shutdown(cx));
                true
            });
            wardrobe.update(cx, |view, cx| view.activate(client_path, cx));
            cx.new(|_| WardrobeWindow { wardrobe })
        },
    )?;
    Ok((handle, view.expect("wardrobe window initialized")))
}
