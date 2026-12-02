use super::navigation::{FASHION, IN_GAME, NavigationTarget, Page, RECORDS, WindowId};
use crate::ui::components::page_header::page_header;
use crate::ui::language::text;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{
        ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        sidebar::*,
    },
    *,
};

pub struct AppView {
    wardrobe: Option<WeakEntity<crate::features::wardrobe::WardrobeView>>,
    wardrobe_window: Option<AnyWindowHandle>,
    main_window: AnyWindowHandle,
    settings: Entity<crate::features::settings::SettingsView>,
    selected: Page,
    keyboard: Entity<crate::features::rapid_fire::view::Keyboard>,
    #[cfg(windows)]
    dps_window: Option<AnyWindowHandle>,
    #[cfg(windows)]
    updater: Entity<crate::features::update::Updater>,
    #[cfg(windows)]
    about: Entity<crate::features::about::About>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        super::state::init(cx);
        #[cfg(windows)]
        {
            let view = cx.weak_entity();
            cx.on_window_closed(move |cx, id| {
                let view = view.clone();
                cx.defer(move |cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.wardrobe_window.is_some_and(|w| w.window_id() == id) {
                            this.wardrobe_window = None;
                            this.wardrobe = None;
                            cx.notify();
                        }
                        if this.dps_window.is_some_and(|w| w.window_id() == id) {
                            this.dps_window = None;
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
            cx.defer_in(window, |this, window, cx| {
                match crate::features::dps::settings::Preferences::load() {
                    Ok(prefs) if prefs.enabled => this.set_dps_open(true, false, window, cx),
                    Ok(_) => {}
                    Err(err) => Self::dps_error(err, window, cx),
                }
            });
        }
        #[cfg(windows)]
        let about = cx.new(|_| crate::features::about::About::new());
        let settings = cx.new(crate::features::settings::SettingsView::new);
        cx.subscribe(
            &settings,
            |this, _, _: &crate::features::settings::ClientChanged, cx| this.refresh_wardrobe(cx),
        )
        .detach();
        Self {
            wardrobe: None,
            wardrobe_window: None,
            main_window: window.window_handle(),
            settings,
            selected: Page::Home,
            keyboard: cx.new(|cx| crate::features::rapid_fire::view::Keyboard::new(window, cx)),
            #[cfg(windows)]
            dps_window: None,
            #[cfg(windows)]
            updater: cx.new(|cx| crate::features::update::Updater::new(about.clone(), cx)),
            #[cfg(windows)]
            about,
        }
    }

    fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.selected = page;
        cx.notify();
    }

    fn navigate(&mut self, target: NavigationTarget, cx: &mut Context<Self>) {
        match target {
            NavigationTarget::Page(page) => self.select_page(page, cx),
            NavigationTarget::Window(WindowId::Wardrobe) => self.open_wardrobe(cx),
        }
    }
    fn open_wardrobe(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.wardrobe_window
            && self
                .wardrobe
                .as_ref()
                .and_then(|weak| weak.upgrade())
                .is_some()
            && handle.update(cx, |_, _, _| ()).is_ok()
        {
            if !cfg!(test) {
                crate::app::windows::show(handle, cx);
            }
            return;
        }
        match crate::features::wardrobe::open_window(
            cx.global::<super::state::AppState>()
                .settings
                .client_path
                .clone(),
            cx,
        ) {
            Ok((handle, weak)) => {
                if let Some(wardrobe) = weak.upgrade() {
                    cx.subscribe(
                        &wardrobe,
                        |this, _, _: &crate::features::wardrobe::OpenSettings, cx| {
                            this.select_page(Page::Settings, cx);
                            crate::app::windows::show(this.main_window, cx);
                        },
                    )
                    .detach();
                }
                self.wardrobe = Some(weak);
                self.wardrobe_window = Some(handle);
            }
            Err(error) => eprintln!("Failed to open wardrobe window: {error:#}"),
        }
        cx.notify();
    }
    fn refresh_wardrobe(&mut self, cx: &mut Context<Self>) {
        if let Some(wardrobe) = self.wardrobe.as_ref().and_then(|weak| weak.upgrade()) {
            wardrobe.update(cx, |view, cx| {
                view.activate(
                    cx.global::<super::state::AppState>()
                        .settings
                        .client_path
                        .clone(),
                    cx,
                )
            });
        }
    }

    #[cfg(windows)]
    fn dps_error(err: impl std::fmt::Display, window: &mut Window, cx: &mut App) {
        use gpui_kit::component::WindowExt as _;
        window.push_notification(format!("{} {err}", text("dps.error")), cx);
    }

    #[cfg(windows)]
    fn set_dps_open(
        &mut self,
        open: bool,
        save: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if open == self.dps_window.is_some() {
            return;
        }
        if open {
            match crate::features::dps::window::open(window, cx) {
                Ok(handle) => self.dps_window = Some(handle),
                Err(err) => {
                    Self::dps_error(err, window, cx);
                    return;
                }
            }
        } else if let Some(handle) = self.dps_window.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        if save && let Err(err) = crate::features::dps::settings::Preferences::set_enabled(open) {
            Self::dps_error(err, window, cx);
        }
        cx.notify();
    }
    fn menu_item(&self, target: NavigationTarget, cx: &Context<Self>) -> SidebarMenuItem {
        let active = match target {
            NavigationTarget::Page(page) => self.selected == page,
            NavigationTarget::Window(WindowId::Wardrobe) => self.wardrobe_window.is_some(),
        };
        SidebarMenuItem::new(target.title())
            .icon(
                Icon::default()
                    .path(target.icon())
                    .size(px(18.0))
                    .text_color(if active {
                        cx.theme().link
                    } else {
                        cx.theme().muted_foreground
                    }),
            )
            .active(active)
            .border_l_2()
            .border_color(if active {
                cx.theme().link
            } else {
                transparent_black()
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.navigate(target, cx);
            }))
    }

    fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let home = SidebarMenu::new().child(self.menu_item(Page::Home.into(), cx));
        let footer_menu = SidebarMenu::new().children(
            [Page::Qq, Page::WeChat, Page::Settings].map(|page| self.menu_item(page.into(), cx)),
        );
        Sidebar::new("main-sidebar")
            .w(crate::ui::components::title_bar::SIDEBAR_WIDTH)
            .collapsible(false)
            .header(home.render("home-navigation", window, cx))
            .child(SidebarGroup::new(text("nav.in_game")).child(
                SidebarMenu::new().children(IN_GAME.map(|page| self.menu_item(page.into(), cx))),
            ))
            .child(SidebarGroup::new(text("nav.records")).child(
                SidebarMenu::new().children(RECORDS.map(|page| self.menu_item(page.into(), cx))),
            ))
            .child(
                SidebarGroup::new(text("nav.fashion")).child(
                    SidebarMenu::new().children(FASHION.map(|page| self.menu_item(page, cx))),
                ),
            )
            .footer(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(cx.theme().sidebar_border)
                    .child(
                        div()
                            .px_2()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(text("nav.contact")),
                    )
                    .child(footer_menu.render("footer-navigation", window, cx))
                    .child(
                        div()
                            .px_2()
                            .pt_2()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                Button::new("about-version")
                                    .ghost()
                                    .xsmall()
                                    .compact()
                                    .label(concat!("v", env!("CARGO_PKG_VERSION")))
                                    .tooltip(text("nav.about"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.select_page(Page::About, cx);
                                    })),
                            )
                            .map(|row| {
                                #[cfg(windows)]
                                let row = row.child(self.updater.clone());
                                row
                            }),
                    ),
            )
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.selected;
        div()
            .flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(crate::ui::components::title_bar::SIDEBAR_WIDTH)
                    .h_full()
                    .flex_shrink_0()
                    .bg(cx.theme().tokens.sidebar)
                    .child(crate::ui::components::title_bar::brand(cx))
                    .child(div().flex_1().min_h_0().child(self.sidebar(window, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(crate::ui::components::title_bar::title_bar(cx))
                    .map(|column| {
                        #[cfg(windows)]
                        if page == Page::Dps {
                            let switch =
                                gpui_kit::component::switch::Switch::new("dps-overlay-toggle")
                                    .label(text("dps.overlay"))
                                    .checked(self.dps_window.is_some())
                                    .on_change(cx.listener(|this, checked, window, cx| {
                                        this.set_dps_open(*checked, true, window, cx);
                                    }));
                            return column.child(page_header(page, cx).child(switch));
                        }
                        #[cfg(windows)]
                        if page == Page::About {
                            return column
                                .child(page_header(page, cx))
                                .child(self.about.clone());
                        }
                        if page == Page::Settings {
                            return column
                                .child(page_header(page, cx))
                                .child(self.settings.clone());
                        }
                        if page == Page::RapidFire {
                            column.child(self.keyboard.clone())
                        } else {
                            column.child(page_header(page, cx)).child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .gap_4()
                                    .p_8()
                                    .child(img(crate::ui::assets::APP_LOGO).size(px(72.0)))
                                    .child(div().text_2xl().font_semibold().child(
                                        if page == Page::Home {
                                            text("home.welcome")
                                        } else {
                                            page.title()
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(page.description()),
                                    ),
                            )
                        }
                    }),
            )
    }
}

#[cfg(all(test, windows))]
mod tests;
