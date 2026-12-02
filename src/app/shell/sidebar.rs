use super::*;
use gpui_kit::component::tooltip::Tooltip;

impl AppView {
    fn menu_item(
        &self,
        target: NavigationTarget,
        expansion: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let active = matches!(target, NavigationTarget::Page(page) if self.selected == page);
        let progress = if cx.reduce_motion() {
            1.0
        } else {
            self.transition_progress()
        };
        let highlight = if active {
            progress
        } else if matches!(target, NavigationTarget::Page(page) if self.nav_transition.is_some_and(|(_, previous)| previous == page))
        {
            1.0 - progress
        } else {
            0.0
        };
        let marker = self.sidebar_motion.clone();
        let title = target.title();
        div()
            .id(SharedString::from(format!("nav-{}", target.icon())))
            .role(Role::Button)
            .aria_label(title.clone())
            .flex()
            .items_center()
            .w_full()
            .h(px(36.))
            .flex_shrink_0()
            .px(px(12.))
            .gap(px(8.))
            .overflow_hidden()
            .rounded_md()
            .cursor_pointer()
            .bg(cx.theme().sidebar_accent.opacity(highlight))
            .hover(|s| s.bg(cx.theme().sidebar_accent))
            .text_sm()
            .text_color(cx.theme().sidebar_foreground)
            .child(
                div()
                    .relative()
                    .size(px(24.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::default()
                            .path(target.icon())
                            .size(px(18.))
                            .text_color(
                                cx.theme()
                                    .muted_foreground
                                    .blend(cx.theme().link.opacity(highlight)),
                            ),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                if active && window.content_mask().bounds.contains(&bounds.center())
                                {
                                    marker.borrow_mut().target =
                                        Some(f32::from(bounds.center().y) - 12.);
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .whitespace_nowrap()
                    .flex_shrink_0()
                    .opacity(expansion)
                    .child(title.clone()),
            )
            .when(self.sidebar_expansion.collapsed, |s| {
                s.tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(target, cx)))
    }

    fn group_heading(&self, title: SharedString, expansion: f32, cx: &App) -> impl IntoElement {
        // Keep exactly the same vertical space in both states.
        div()
            .relative()
            .h(px(32.))
            .w_full()
            .flex_shrink_0()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(12.))
                    .top(px(15.))
                    .w(px(24.))
                    .h(px(1.))
                    .bg(cx.theme().sidebar_border)
                    .opacity(1.0 - expansion),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .opacity(expansion)
                    .child(title),
            )
    }

    pub(super) fn sidebar(
        &self,
        expansion: f32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.sidebar_motion.borrow_mut().target = None;
        let marker = self.sidebar_motion.clone();
        let view = cx.weak_entity();
        let page = self.selected;
        let mut content = div()
            .id("sidebar-navigation")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_2();
        for (title, entries) in [
            (
                text("nav.in_game"),
                IN_GAME.map(NavigationTarget::from).to_vec(),
            ),
            (
                text("nav.records"),
                RECORDS.map(NavigationTarget::from).to_vec(),
            ),
            (text("nav.fashion"), FASHION.to_vec()),
        ] {
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .child(self.group_heading(title, expansion, cx))
                    .child(
                        div().flex().flex_col().gap_1().children(
                            entries
                                .into_iter()
                                .map(|p| self.menu_item(p, expansion, cx)),
                        ),
                    ),
            );
        }
        let collapsed = self.sidebar_expansion.collapsed;
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .px_2()
            .py_2()
            .gap_2()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(self.menu_item(Page::Home.into(), expansion, cx))
            .child(content)
            .child(
                div().flex().flex_col().flex_shrink_0().gap_1().children(
                    [
                        Page::Qq.into(),
                        NavigationTarget::SignIn,
                        Page::WeChat.into(),
                        Page::Settings.into(),
                    ]
                    .map(|p| self.menu_item(p, expansion, cx)),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(
                        Button::new("sidebar-toggle")
                            .ghost()
                            .w(px(48.))
                            .h(px(32.))
                            .flex_shrink_0()
                            .icon(
                                Icon::default()
                                    .path(if collapsed {
                                        "icons/lucide/chevrons-right.svg"
                                    } else {
                                        "icons/lucide/chevrons-left.svg"
                                    })
                                    .size(px(18.)),
                            )
                            .tooltip(text(if collapsed {
                                "nav.expand"
                            } else {
                                "nav.collapse"
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sidebar_expansion
                                    .toggle(std::time::Instant::now(), cx.reduce_motion());
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_shrink_0()
                            .opacity(expansion)
                            .child(
                                Button::new("about-version")
                                    .ghost()
                                    .xsmall()
                                    .compact()
                                    .label(concat!("v", env!("CARGO_PKG_VERSION")))
                                    .tooltip(text("nav.about"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.select_page(Page::About, cx)
                                    })),
                            )
                            .map(|row| {
                                #[cfg(windows)]
                                let row = row.child(self.updater.clone());
                                row
                            }),
                    ),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        if let Some((y, moving)) = marker.borrow_mut().position(
                            page,
                            cx.reduce_motion(),
                            std::time::Instant::now(),
                        ) {
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(bounds.left() + px(8.), px(y)),
                                        size(px(3.), px(24.)),
                                    ),
                                    cx.theme().link,
                                )
                                .corner_radii(px(2.)),
                            );
                            if moving {
                                window.on_next_frame(move |_, cx| {
                                    let _ = view.update(cx, |_, cx| cx.notify());
                                });
                            }
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}
