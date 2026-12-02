use super::navigation::{FASHION, IN_GAME, NavigationTarget, Page, RECORDS, WindowId};
use crate::ui::components::page_header::page_header;
use crate::ui::language::text;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{
        ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
    },
    *,
};

mod sidebar;

const NAV_TRANSITION: std::time::Duration = std::time::Duration::from_millis(180);

pub struct AppView {
    wardrobe: Option<WeakEntity<crate::features::wardrobe::WardrobeView>>,
    wardrobe_window: Option<AnyWindowHandle>,
    main_window: AnyWindowHandle,
    settings: Entity<crate::features::settings::SettingsView>,
    selected: Page,
    title_controls: Entity<crate::ui::components::title_bar_controls::TitleBarControls>,
    sidebar_expansion: super::sidebar_motion::SidebarExpansion,
    nav_transition: Option<(std::time::Instant, Page)>,
    sidebar_motion: std::rc::Rc<std::cell::RefCell<super::sidebar_motion::SidebarMotion>>,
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
            title_controls: cx.new(|_| Default::default()),
            sidebar_expansion: Default::default(),
            nav_transition: None,
            sidebar_motion: Default::default(),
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
        if self.selected == page {
            return;
        }
        self.nav_transition =
            (!cx.reduce_motion()).then(|| (std::time::Instant::now(), self.selected));
        self.selected = page;
        cx.notify();
    }

    fn transition_progress(&self) -> f32 {
        self.nav_transition.map_or(1.0, |(started, _)| {
            let t = (started.elapsed().as_secs_f32() / NAV_TRANSITION.as_secs_f32()).min(1.0);
            1.0 - (1.0 - t).powi(3)
        })
    }

    fn navigate(&mut self, target: NavigationTarget, cx: &mut Context<Self>) {
        match target {
            NavigationTarget::SignIn => {
                use gpui_kit::component::WindowExt as _;
                let main_window = self.main_window;
                cx.defer(move |cx| {
                    let _ = main_window.update(cx, |_, window, cx| {
                        window.push_notification(text("login.pending"), cx)
                    });
                });
            }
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
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.selected;
        let (expansion, moving) = self
            .sidebar_expansion
            .sample(std::time::Instant::now(), cx.reduce_motion());
        if moving {
            let view = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |_, cx| cx.notify());
            });
        }
        if self
            .nav_transition
            .is_some_and(|(started, _)| started.elapsed() >= NAV_TRANSITION)
            || cx.reduce_motion()
        {
            self.nav_transition = None;
        }
        if self.nav_transition.is_some() {
            // Request frames only while transitioning. No timer or queued animation survives a switch.
            let view = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |_, cx| cx.notify());
            });
        }
        div()
            .flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(64.0
                        + (f32::from(
                            crate::ui::components::title_bar::SIDEBAR_WIDTH,
                        ) - 64.0)
                            * expansion))
                    .overflow_hidden()
                    .h_full()
                    .flex_shrink_0()
                    .bg(cx.theme().tokens.sidebar)
                    .child(
                        div()
                            .w(crate::ui::components::title_bar::SIDEBAR_WIDTH)
                            .flex_shrink_0()
                            .child(crate::ui::components::title_bar::brand(expansion, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .w(crate::ui::components::title_bar::SIDEBAR_WIDTH)
                            .child(self.sidebar(expansion, window, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(crate::ui::components::title_bar::title_bar(
                        self.title_controls.clone(),
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .map(|column| {
                                #[cfg(windows)]
                                if page == Page::Dps {
                                    let switch = gpui_kit::component::switch::Switch::new(
                                        "dps-overlay-toggle",
                                    )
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
                                    return column.child(self.settings.clone());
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
                    ),
            )
    }
}

#[cfg(all(test, windows))]
mod tests;
