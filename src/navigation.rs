use crate::language::{self, text};
#[cfg(all(test, windows))]
mod tests;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        sidebar::*,
    },
    *,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    RapidFire,
    Dps,
    Character,
    Events,
    Dungeons,
    Rankings,
    Wardrobe,
    ModelPatch,
    Qq,
    WeChat,
    Settings,
    About,
}

impl Page {
    pub fn title(self) -> SharedString {
        text(match self {
            Self::Home => "nav.home",
            Self::RapidFire => "nav.rapid_fire",
            Self::Dps => "nav.dps",
            Self::Character => "nav.character",
            Self::Events => "nav.events",
            Self::Dungeons => "nav.dungeons",
            Self::Rankings => "nav.rankings",
            Self::Wardrobe => "nav.wardrobe",
            Self::ModelPatch => "nav.model_patch",
            Self::Qq => "nav.qq",
            Self::WeChat => "nav.wechat",
            Self::Settings => "nav.settings",
            Self::About => "nav.about",
        })
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => "icons/lucide/house.svg",
            Self::RapidFire => "icons/lucide/keyboard.svg",
            Self::Dps => "icons/lucide/chart-no-axes-combined.svg",
            Self::Character => "icons/lucide/backpack.svg",
            Self::Events => "icons/lucide/bell.svg",
            Self::Dungeons => "icons/lucide/scroll-text.svg",
            Self::Rankings => "icons/lucide/trophy.svg",
            Self::Wardrobe => "icons/lucide/shirt.svg",
            Self::ModelPatch => "icons/lucide/box.svg",
            Self::Qq => "icons/lucide/message-circle.svg",
            Self::WeChat => "icons/lucide/messages-square.svg",
            Self::Settings | Self::About => "icons/lucide/settings-2.svg",
        }
    }

    pub fn description(self) -> SharedString {
        text(match self {
            Self::Home => "home.description",
            Self::Qq => "contact.qq",
            Self::WeChat => "contact.wechat",
            Self::Settings => "settings.language",
            Self::ModelPatch => "model_patch.pending",
            _ => "page.pending",
        })
    }
}

pub const IN_GAME: [Page; 4] = [Page::RapidFire, Page::Dps, Page::Character, Page::Events];
pub const RECORDS: [Page; 2] = [Page::Dungeons, Page::Rankings];

pub const FASHION: [Page; 2] = [Page::Wardrobe, Page::ModelPatch];

pub struct AppView {
    wardrobe: Entity<crate::wardrobe::WardrobeView>,
    client_settings: crate::client_settings::ClientSettings,
    client_error: Option<String>,
    client_busy: bool,
    selected: Page,
    #[cfg(windows)]
    startup: Option<Result<bool, String>>,
    #[cfg(windows)]
    startup_busy: bool,
    keyboard: Entity<crate::keyboard::Keyboard>,
    #[cfg(windows)]
    dps_window: Option<AnyWindowHandle>,
    #[cfg(windows)]
    updater: Entity<crate::updater::Updater>,
    #[cfg(windows)]
    about: Entity<crate::updater::About>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(windows)]
        {
            let view = cx.weak_entity();
            cx.on_window_closed(move |cx, id| {
                let view = view.clone();
                cx.defer(move |cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.dps_window.is_some_and(|w| w.window_id() == id) {
                            this.dps_window = None;
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
            cx.defer_in(
                window,
                |this, window, cx| match crate::dps_overlay::Preferences::load() {
                    Ok(prefs) if prefs.enabled => this.set_dps_open(true, false, window, cx),
                    Ok(_) => {}
                    Err(err) => Self::dps_error(err, window, cx),
                },
            );
        }
        #[cfg(windows)]
        let about = cx.new(|_| crate::updater::About::new());
        let wardrobe = cx.new(|cx| crate::wardrobe::WardrobeView::new(window, cx));
        cx.subscribe(
            &wardrobe,
            |this, _, _: &crate::wardrobe::OpenSettings, cx| this.select_page(Page::Settings, cx),
        )
        .detach();
        let (client_settings, client_error) = match crate::client_settings::ClientSettings::load() {
            Ok(value) => (value, None),
            Err(error) => (Default::default(), Some(error.to_string())),
        };
        Self {
            wardrobe,
            client_settings,
            client_error,
            client_busy: false,
            selected: Page::Home,
            #[cfg(windows)]
            startup: None,
            #[cfg(windows)]
            startup_busy: false,
            keyboard: cx.new(|cx| crate::keyboard::Keyboard::new(window, cx)),
            #[cfg(windows)]
            dps_window: None,
            #[cfg(windows)]
            updater: cx.new(|cx| crate::updater::Updater::new(about.clone(), cx)),
            #[cfg(windows)]
            about,
        }
    }

    fn select_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.selected == Page::Wardrobe && page != Page::Wardrobe {
            self.wardrobe.update(cx, |view, cx| view.deactivate(cx));
        }
        self.selected = page;
        if page == Page::Wardrobe {
            let settings = self.client_settings.clone();
            self.wardrobe
                .update(cx, |view, cx| view.activate(settings, cx));
        }
        #[cfg(windows)]
        if page == Page::Settings {
            self.configure_startup(None, cx);
        }
        cx.notify();
    }

    fn choose_client(&mut self, cx: &mut Context<Self>) {
        if self.client_busy {
            return;
        }
        self.client_busy = true;
        cx.notify();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(text("settings.client.choose")),
        });
        cx.spawn(async move |view, cx| {
            let chosen = match picker.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next().map(Ok),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => Some(Err(error.to_string())),
                Err(error) => Some(Err(error.to_string())),
            };
            let outcome = if let Some(path) = chosen {
                Some(
                    cx.background_executor()
                        .spawn(async move {
                            let path = path?;
                            let path = crate::client_settings::validate_path(&path)
                                .map_err(|e| e.to_string())?;
                            let settings = crate::client_settings::ClientSettings {
                                client_path: Some(path),
                            };
                            settings.save().map_err(|e| e.to_string())?;
                            Ok::<_, String>(settings)
                        })
                        .await,
                )
            } else {
                None
            };
            let _ = view.update(cx, |this, cx| {
                this.client_busy = false;
                if let Some(result) = outcome {
                    match result {
                        Ok(settings) => {
                            this.client_settings = settings;
                            this.client_error = None;
                            if this.selected == Page::Wardrobe {
                                let settings = this.client_settings.clone();
                                this.wardrobe
                                    .update(cx, |view, cx| view.activate(settings, cx));
                            }
                        }
                        Err(error) => this.client_error = Some(error),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn clear_client(&mut self, cx: &mut Context<Self>) {
        if self.client_busy {
            return;
        }
        let settings = crate::client_settings::ClientSettings::default();
        match settings.save() {
            Ok(()) => {
                self.client_settings = settings;
                self.client_error = None;
            }
            Err(error) => self.client_error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("app-settings-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_8()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_semibold()
                            .child(text("settings.client.title")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(text("settings.client.hint")),
                    )
                    .child(
                        div().text_sm().child(
                            self.client_settings
                                .client_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| text("settings.client.empty").to_string()),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("choose-client")
                                    .label(if self.client_busy {
                                        text("settings.client.loading")
                                    } else {
                                        text("settings.client.choose")
                                    })
                                    .disabled(self.client_busy)
                                    .on_click(cx.listener(|this, _, _, cx| this.choose_client(cx))),
                            )
                            .child(
                                Button::new("clear-client")
                                    .label(text("settings.client.clear"))
                                    .disabled(
                                        self.client_busy
                                            || self.client_settings.client_path.is_none(),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| this.clear_client(cx))),
                            ),
                    )
                    .when_some(self.client_error.as_ref(), |v, error| {
                        v.child(
                            div()
                                .text_sm()
                                .child(format!("{} {error}", text("settings.client.error"))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(text("settings.language"))
                    .child(language::picker()),
            )
            .map(|view| {
                #[cfg(windows)]
                let view = view.child(self.startup_control(cx)).child(
                    Button::new("settings-check-updates")
                        .small()
                        .label(text("update.check"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.updater.update(cx, |updater, cx| updater.check(cx))
                        })),
                );
                view
            })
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
            match crate::dps_overlay::open(window, cx) {
                Ok(handle) => self.dps_window = Some(handle),
                Err(err) => {
                    Self::dps_error(err, window, cx);
                    return;
                }
            }
        } else if let Some(handle) = self.dps_window.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        if save && let Err(err) = crate::dps_overlay::Preferences::set_enabled(open) {
            Self::dps_error(err, window, cx);
        }
        cx.notify();
    }
    #[cfg(windows)]
    fn configure_startup(&mut self, enabled: Option<bool>, cx: &mut Context<Self>) {
        if self.startup_busy {
            return;
        }
        self.startup_busy = true;
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            crate::autostart::configure(enabled).map_err(|error| error.to_string())
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                this.startup = Some(result);
                this.startup_busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(windows)]
    fn startup_control(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::{Disableable as _, switch::Switch};
        let state = self.startup.as_ref();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .child(
                Switch::new("autostart")
                    .label(text("startup.label"))
                    .checked(matches!(state, Some(Ok(true))))
                    .disabled(self.startup_busy || !matches!(state, Some(Ok(_))))
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.configure_startup(Some(*checked), cx)
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(text("startup.hint")),
            )
            .when_some(state.and_then(|s| s.as_ref().err()), |view, err| {
                view.child(
                    div()
                        .text_sm()
                        .child(format!("{} {err}", text("startup.error"))),
                )
                .child(
                    Button::new("retry-startup")
                        .small()
                        .label(text("startup.retry"))
                        .on_click(cx.listener(|this, _, _, cx| this.configure_startup(None, cx))),
                )
            })
    }

    fn menu_item(&self, page: Page, cx: &Context<Self>) -> SidebarMenuItem {
        let active = self.selected == page;
        SidebarMenuItem::new(page.title())
            .icon(
                Icon::default()
                    .path(page.icon())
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
                this.select_page(page, cx);
            }))
    }

    fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let home = SidebarMenu::new().child(self.menu_item(Page::Home, cx));
        let footer_menu = SidebarMenu::new().children(
            [Page::Qq, Page::WeChat, Page::Settings].map(|page| self.menu_item(page, cx)),
        );
        Sidebar::new("main-sidebar")
            .w(crate::title_bar::SIDEBAR_WIDTH)
            .collapsible(false)
            .header(home.render("home-navigation", window, cx))
            .child(
                SidebarGroup::new(text("nav.in_game")).child(
                    SidebarMenu::new().children(IN_GAME.map(|page| self.menu_item(page, cx))),
                ),
            )
            .child(
                SidebarGroup::new(text("nav.records")).child(
                    SidebarMenu::new().children(RECORDS.map(|page| self.menu_item(page, cx))),
                ),
            )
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
                    .w(crate::title_bar::SIDEBAR_WIDTH)
                    .h_full()
                    .flex_shrink_0()
                    .bg(cx.theme().tokens.sidebar)
                    .child(crate::title_bar::brand(cx))
                    .child(div().flex_1().min_h_0().child(self.sidebar(window, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(crate::title_bar::title_bar(cx))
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
                        if page == Page::Wardrobe {
                            return column
                                .child(page_header(page, cx))
                                .child(self.wardrobe.clone());
                        }
                        if page == Page::Settings {
                            return column
                                .child(page_header(page, cx))
                                .child(self.settings_page(cx));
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
                                    .child(img(crate::assets::APP_LOGO).size(px(72.0)))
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
