use crate::config::general::{AppSettings, ThemePreference};
use gpui_kit::{
    App, BorrowAppContext, Global, Window, WindowAppearance,
    component::{Theme, ThemeMode},
};
use std::io;

#[cfg(all(test, windows))]
mod tests;

#[derive(Clone)]
pub struct AppState {
    pub settings: AppSettings,
    pub error: Option<String>,
    pub startup_busy: bool,
}
impl Global for AppState {}

pub fn init(cx: &mut App) {
    if cx.has_global::<AppState>() {
        return;
    }
    let (settings, error) = match AppSettings::load() {
        Ok(settings) => (settings, None),
        Err(error) => (AppSettings::default(), Some(error.to_string())),
    };
    let valid = error.is_none();
    let autostart = settings.autostart;
    cx.set_global(AppState {
        settings,
        error,
        startup_busy: false,
    });
    apply(cx);
    // The JSON file is the source of truth. Tests never change the OS startup task.
    if valid && !cfg!(test) {
        set_autostart(autostart, cx);
    }
}

pub fn update(edit: impl FnOnce(&mut AppSettings), cx: &mut App) -> io::Result<()> {
    let mut state = cx.global::<AppState>().clone();
    edit(&mut state.settings);
    state.settings.save()?;
    state.error = None;
    cx.set_global(state);
    apply(cx);
    Ok(())
}

pub fn apply_system_appearance(appearance: WindowAppearance, cx: &mut App) {
    if cx.global::<AppState>().settings.theme == ThemePreference::System {
        Theme::change(appearance, None, cx);
    }
}

pub fn observe_appearance(window: &Window, _cx: &mut App) {
    window
        .observe_window_appearance(|window, cx| {
            apply_system_appearance(window.appearance(), cx);
        })
        .detach();
}

fn apply(cx: &mut App) {
    let settings = cx.global::<AppState>().settings.clone();
    gpui_kit::component::set_locale(settings.language.code());
    match settings.theme {
        ThemePreference::Dark => Theme::change(ThemeMode::Dark, None, cx),
        ThemePreference::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemePreference::System => Theme::sync_system_appearance(None, cx),
    }
    #[cfg(windows)]
    super::tray::refresh_labels(cx);
    cx.refresh_windows();
}

pub fn set_autostart(enabled: bool, cx: &mut App) {
    if cx.global::<AppState>().startup_busy {
        return;
    }
    let previous = cx.global::<AppState>().settings.autostart;
    cx.update_global::<AppState, _>(|state, _| {
        state.startup_busy = true;
        state.error = None;
    });
    cx.refresh_windows();
    let task = cx.background_executor().spawn(async move {
        #[cfg(windows)]
        {
            crate::platform::windows::autostart::configure(Some(enabled))
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        #[cfg(not(windows))]
        {
            Err::<(), _>("Autostart is only supported on Windows".to_owned())
        }
    });
    cx.spawn(async move |cx| {
        let outcome = task.await;
        let rollback = cx.update(|cx| {
            let mut state = cx.global::<AppState>().clone();
            let mut rollback = false;
            match outcome {
                Ok(()) => {
                    let mut settings = state.settings.clone();
                    settings.autostart = enabled;
                    match settings.save() {
                        Ok(()) => state.settings = settings,
                        Err(error) => {
                            state.error = Some(error.to_string());
                            rollback = true;
                        }
                    }
                }
                Err(error) => state.error = Some(error),
            }
            state.startup_busy = rollback;
            cx.set_global(state);
            cx.refresh_windows();
            rollback
        });
        if rollback {
            #[cfg(windows)]
            let restored = cx
                .background_executor()
                .spawn(async move {
                    crate::platform::windows::autostart::configure(Some(previous))
                        .map_err(|e| e.to_string())
                })
                .await;
            cx.update(|cx| {
                cx.update_global::<AppState, _>(|state, _| {
                    state.startup_busy = false;
                    #[cfg(windows)]
                    if let Err(error) = restored {
                        state.error = Some(format!(
                            "{}; startup rollback: {error}",
                            state.error.as_deref().unwrap_or_default()
                        ));
                    }
                });
                cx.refresh_windows();
            });
        }
    })
    .detach();
}
