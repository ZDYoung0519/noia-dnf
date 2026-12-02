use crate::{
    app::state::{self, AppState},
    config::general::{AppSettings, Language, ThemePreference},
    ui::language::text,
};
use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        switch::Switch,
    },
    prelude::FluentBuilder as _,
    *,
};

pub struct SettingsView {
    client_busy: bool,
    error: Option<String>,
}
impl EventEmitter<super::ClientChanged> for SettingsView {}
impl SettingsView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<AppState>(|_, cx| cx.notify()).detach();
        Self {
            client_busy: false,
            error: None,
        }
    }
    fn save(&mut self, edit: impl FnOnce(&mut AppSettings), cx: &mut Context<Self>) -> bool {
        match state::update(edit, cx) {
            Ok(()) => {
                self.error = None;
                cx.notify();
                true
            }
            Err(error) => {
                self.error = Some(error.to_string());
                cx.notify();
                false
            }
        }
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
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        cx.background_executor()
                            .spawn(async move {
                                crate::config::client_path::validate_path(&path)
                                    .map(Some)
                                    .map_err(|e| e.to_string())
                            })
                            .await
                    } else {
                        Ok(None)
                    }
                }
                Ok(Ok(None)) => Ok(None),
                Ok(Err(error)) => Err(error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = view.update(cx, |this, cx| {
                this.client_busy = false;
                match result {
                    Ok(Some(path)) => {
                        if this.save(|settings| settings.client_path = Some(path), cx) {
                            cx.emit(super::ClientChanged);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[inline(never)]
    fn general(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = cx.global::<AppState>().settings.clone();
        let themes = div()
            .flex()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().muted)
            .children(
                [
                    (ThemePreference::Dark, "settings.theme.dark"),
                    (ThemePreference::Light, "settings.theme.light"),
                    (ThemePreference::System, "settings.theme.system"),
                ]
                .into_iter()
                .map(|(theme, name)| {
                    Button::new(name)
                        .small()
                        .ghost()
                        .label(text(name))
                        .toggled(settings.theme == theme)
                        .when(settings.theme == theme, |button| button.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.save(|s| s.theme = theme, cx);
                        }))
                }),
            )
            .into_any_element();
        let languages = div()
            .flex()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().muted)
            .children(
                [
                    (Language::Chinese, "简体中文"),
                    (Language::English, "English"),
                ]
                .into_iter()
                .map(|(language, label)| {
                    Button::new(language.code())
                        .small()
                        .ghost()
                        .label(label)
                        .toggled(settings.language == language)
                        .when(settings.language == language, |button| button.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.save(|s| s.language = language, cx);
                        }))
                }),
            )
            .into_any_element();
        let startup = Switch::new("autostart")
            .accessibility_label(text("startup.label"))
            .checked(settings.autostart)
            .disabled(cx.global::<AppState>().startup_busy)
            .on_change(cx.listener(|_, enabled, _, cx| state::set_autostart(*enabled, cx)))
            .into_any_element();
        section("settings.general", "icons/lucide/settings-2.svg", cx)
            .child(
                card(cx)
                    .child(row(
                        "settings.theme",
                        "settings.theme.hint",
                        themes,
                        true,
                        cx,
                    ))
                    .child(row(
                        "settings.language",
                        "settings.language.hint",
                        languages,
                        true,
                        cx,
                    ))
                    .child(row("startup.label", "startup.hint", startup, false, cx)),
            )
            .into_any_element()
    }
    #[inline(never)]
    fn client(&self, cx: &mut Context<Self>) -> AnyElement {
        let path = cx.global::<AppState>().settings.client_path.clone();
        let path_text = path
            .as_ref()
            .map(|p| super::path::display(p))
            .unwrap_or_else(|| text("settings.client.empty").to_string());
        section("settings.resources", "icons/lucide/folder.svg", cx)
            .child(
                card(cx).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .p_5()
                        .child(description(
                            "settings.client.title",
                            "settings.client.hint",
                            cx,
                        ))
                        .child(
                            div()
                                .id("client-path")
                                .w_full()
                                .min_w_0()
                                .px_4()
                                .py_3()
                                .rounded_md()
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().background)
                                .text_sm()
                                .overflow_x_scroll()
                                .whitespace_nowrap()
                                .child(path_text),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .w_full()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("choose-client")
                                        .primary()
                                        .icon(Icon::default().path("icons/lucide/folder-open.svg"))
                                        .label(text(if self.client_busy {
                                            "settings.client.loading"
                                        } else {
                                            "settings.client.choose"
                                        }))
                                        .disabled(self.client_busy)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.choose_client(cx)),
                                        ),
                                )
                                .child(
                                    Button::new("clear-client")
                                        .ghost()
                                        .label(text("settings.client.clear"))
                                        .disabled(self.client_busy || path.is_none())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.save(|s| s.client_path = None, cx) {
                                                cx.emit(super::ClientChanged);
                                            }
                                        })),
                                ),
                        ),
                ),
            )
            .into_any_element()
    }
}

fn section(title: &'static str, icon: &'static str, cx: &App) -> Div {
    div().flex().flex_col().w_full().gap_3().child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .font_semibold()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::default().path(icon).size(px(14.)))
            .child(text(title)),
    )
}
fn card(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().sidebar)
}
fn description(title: &'static str, hint: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .text_sm()
        .child(div().font_medium().child(text(title)))
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(text(hint)),
        )
}
#[inline(never)]
fn row(
    title: &'static str,
    hint: &'static str,
    control: AnyElement,
    border: bool,
    cx: &App,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_4()
        .p_5()
        .when(border, |row| {
            row.border_b_1().border_color(cx.theme().border)
        })
        .child(
            div()
                .flex_1()
                .min_w(px(200.))
                .child(description(title, hint, cx)),
        )
        .child(div().flex_shrink_0().child(control))
}
impl Render for SettingsView {
    #[inline(never)]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self
            .error
            .clone()
            .or_else(|| cx.global::<AppState>().error.clone());
        div()
            .id("app-settings-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px_6()
            .py_8()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_w(px(800.))
                    .mx_auto()
                    .gap_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .mb_2()
                            .child(div().text_2xl().font_semibold().child(text("nav.settings")))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(text("settings.description")),
                            ),
                    )
                    .child(self.general(cx))
                    .child(self.client(cx))
                    .children(error.map(|error| {
                        div()
                            .p_4()
                            .rounded_lg()
                            .border_1()
                            .border_color(cx.theme().danger)
                            .text_color(cx.theme().danger)
                            .text_sm()
                            .child(format!("{} {error}", text("settings.save_error")))
                    })),
            )
    }
}
