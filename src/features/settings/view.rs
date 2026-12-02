use crate::{
    app::state::{self, AppState},
    config::general::{AppSettings, Language, ThemePreference},
    ui::language::text,
};
use gpui_kit::{
    component::{ActiveTheme as _, Disableable as _, button::Button, switch::Switch},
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
        let busy = cx.global::<AppState>().startup_busy;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_lg().child(text("settings.general")))
            .child(div().child(text("settings.theme")))
            .child(
                div().flex().gap_2().children(
                    [
                        (ThemePreference::Dark, "settings.theme.dark"),
                        (ThemePreference::Light, "settings.theme.light"),
                        (ThemePreference::System, "settings.theme.system"),
                    ]
                    .into_iter()
                    .map(|(theme, name)| {
                        Button::new(name)
                            .label(text(name))
                            .toggled(settings.theme == theme)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.save(|settings| settings.theme = theme, cx);
                            }))
                    }),
                ),
            )
            .child(div().child(text("settings.language")))
            .child(
                div().flex().gap_2().children(
                    [
                        (Language::Chinese, "简体中文"),
                        (Language::English, "English"),
                    ]
                    .into_iter()
                    .map(|(language, label)| {
                        Button::new(language.code())
                            .label(label)
                            .toggled(settings.language == language)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.save(|settings| settings.language = language, cx);
                            }))
                    }),
                ),
            )
            .child(
                Switch::new("autostart")
                    .label(text("startup.label"))
                    .checked(settings.autostart)
                    .disabled(busy)
                    .on_change(cx.listener(|_, enabled, _, cx| state::set_autostart(*enabled, cx))),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(text("startup.hint")),
            )
            .into_any_element()
    }
    #[inline(never)]
    fn client(&self, cx: &mut Context<Self>) -> AnyElement {
        let path = cx.global::<AppState>().settings.client_path.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_lg().child(text("settings.client.title")))
            .child(div().text_sm().child(text("settings.client.hint")))
            .child(
                div().text_sm().child(
                    path.as_ref()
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
                            .label(text(if self.client_busy {
                                "settings.client.loading"
                            } else {
                                "settings.client.choose"
                            }))
                            .disabled(self.client_busy)
                            .on_click(cx.listener(|this, _, _, cx| this.choose_client(cx))),
                    )
                    .child(
                        Button::new("clear-client")
                            .label(text("settings.client.clear"))
                            .disabled(self.client_busy || path.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.save(|settings| settings.client_path = None, cx) {
                                    cx.emit(super::ClientChanged);
                                }
                            })),
                    ),
            )
            .into_any_element()
    }
}
impl Render for SettingsView {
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
            .overflow_y_scroll()
            .p_8()
            .gap_6()
            .child(self.general(cx))
            .child(self.client(cx))
            .children(error.map(|error| {
                div()
                    .text_sm()
                    .child(format!("{} {error}", text("settings.save_error")))
            }))
    }
}
