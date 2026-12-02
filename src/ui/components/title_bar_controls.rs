use crate::{
    app::state::{self, AppState},
    config::general::{Language, ThemePreference},
    ui::language::text,
};
use gpui_kit::{
    component::{
        ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    *,
};
use std::time::{Duration, Instant};

const TRANSITION: Duration = Duration::from_millis(240);

#[cfg(all(test, windows))]
mod tests;

/// Owns the small icon animation; it never notifies the application shell.
#[derive(Default)]
pub struct TitleBarControls {
    target: Option<bool>,
    from: f32,
    to: f32,
    started: Option<Instant>,
}

impl TitleBarControls {
    fn sample(&self, now: Instant) -> (f32, bool) {
        let t = self.started.map_or(1.0, |s| {
            (now.duration_since(s).as_secs_f32() / TRANSITION.as_secs_f32()).min(1.0)
        });
        (
            self.from + (self.to - self.from) * (1.0 - (1.0 - t).powi(3)),
            t < 1.0,
        )
    }
}

impl Render for TitleBarControls {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        let now = Instant::now();
        if self.target != Some(dark) {
            self.from = self.sample(now).0;
            self.to = if dark { 1.0 } else { 0.0 };
            self.started = (self.target.is_some() && !cx.reduce_motion()).then_some(now);
            self.target = Some(dark);
        }
        if cx.reduce_motion() {
            self.started = None;
        }
        let (progress, moving) = self.sample(now);
        if moving {
            let view = cx.weak_entity();
            _window.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |_, cx| cx.notify());
            });
        }
        let language = cx.global::<AppState>().settings.language;
        let next_language = if language == Language::Chinese {
            Language::English
        } else {
            Language::Chinese
        };
        let next_theme = if dark {
            ThemePreference::Light
        } else {
            ThemePreference::Dark
        };
        div()
            // Exclude these controls from the surrounding native title-bar drag
            // hitbox, so Windows delivers both mouse-down and mouse-up to GPUI.
            .occlude()
            .flex()
            .items_center()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().sidebar_accent.opacity(0.6))
            .child(
                Button::new("title-language")
                    .ghost()
                    .small()
                    .icon(
                        Icon::default()
                            .path("icons/lucide/languages.svg")
                            .size(px(16.)),
                    )
                    .label(if language == Language::Chinese {
                        "中文"
                    } else {
                        "EN"
                    })
                    .tooltip(text("title.switch_language"))
                    .on_click(move |_, window, cx| {
                        if let Err(error) = state::update(|s| s.language = next_language, cx) {
                            window.push_notification(
                                format!("{} {error}", text("settings.save_error")),
                                cx,
                            );
                        }
                    }),
            )
            .child(div().w(px(1.)).h(px(16.)).bg(cx.theme().border))
            .child(
                Button::new("title-theme")
                    .ghost()
                    .small()
                    .w(px(32.))
                    .h(px(32.))
                    .accessibility_label(text(if dark {
                        "title.switch_light"
                    } else {
                        "title.switch_dark"
                    }))
                    .tooltip(text(if dark {
                        "title.switch_light"
                    } else {
                        "title.switch_dark"
                    }))
                    .child(
                        div()
                            .relative()
                            .size(px(18.))
                            .child(
                                div().absolute().size_full().opacity(1.0 - progress).child(
                                    Icon::default()
                                        .path("icons/lucide/sun.svg")
                                        .size(px(18.))
                                        .rotate(radians(progress * std::f32::consts::FRAC_PI_2)),
                                ),
                            )
                            .child(
                                div().absolute().size_full().opacity(progress).child(
                                    Icon::default()
                                        .path("icons/lucide/moon.svg")
                                        .size(px(18.))
                                        .rotate(radians(
                                            (progress - 1.0) * std::f32::consts::FRAC_PI_2,
                                        )),
                                ),
                            ),
                    )
                    .on_click(move |_, window, cx| {
                        if let Err(error) = state::update(|s| s.theme = next_theme, cx) {
                            window.push_notification(
                                format!("{} {error}", text("settings.save_error")),
                                cx,
                            );
                        }
                    }),
            )
    }
}
