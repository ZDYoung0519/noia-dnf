use super::{AppState, apply_system_appearance, init, update};
use crate::config::general::{AppSettings, Language, ThemePreference};
use gpui_kit::{AppContext, WindowAppearance, WindowOptions, component::Theme};
use std::{cell::Cell, path::PathBuf, process::Command, rc::Rc, time::Duration};

#[test]
#[ignore = "Draws native settings UI in an isolated process; never changes Windows startup tasks"]
fn settings_apply_persist_and_preserve_state_on_failure() {
    const CHILD: &str = "NOIA_GENERAL_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("settings-test.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        AppSettings {
            theme: ThemePreference::Dark,
            language: Language::English,
            autostart: true,
            client_path: Some(PathBuf::from("E:/测试客户端")),
        }
        .save_to(&dir.path().join("settings/general.json"))
        .unwrap();
        let output = Command::new(exe)
            .env(CHILD, "1")
            .env("RUST_MIN_STACK", "1048576")
            .args([
                "--ignored",
                "--exact",
                "app::state::tests::settings_apply_persist_and_preserve_state_on_failure",
                "--nocapture",
            ])
            .output()
            .unwrap();
        let log = std::fs::read_to_string(dir.path().join("crash.log")).unwrap_or_default();
        assert!(
            output.status.success(),
            "{}\n{}\n{log}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let saved = AppSettings::load_from(&dir.path().join("settings/general.json")).unwrap();
        assert_eq!(saved.theme, ThemePreference::System);
        assert_eq!(saved.language, Language::Chinese);
        assert!(saved.autostart);
        assert_eq!(saved.client_path, Some(PathBuf::from("E:/新客户端")));
        return;
    }
    crate::app::diagnostics::install();
    let passed = Rc::new(Cell::new(false));
    let finished = passed.clone();
    gpui_kit::application()
        .with_assets(crate::ui::assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            init(cx);
            assert!(Theme::global(cx).is_dark());
            assert_eq!(
                crate::ui::language::text("settings.theme").as_str(),
                "Theme"
            );
            assert!(!cx.global::<AppState>().startup_busy);
            let (handle, _view) = gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    super::observe_appearance(window, cx);
                    cx.new(crate::features::settings::SettingsView::new)
                },
            )
            .unwrap();
            cx.spawn(async move |cx| {
                // Draw each preference state on the same 1 MiB stack as the executable.
                for step in 0..4 {
                    cx.update(|cx| {
                        match step {
                            0 => {}
                            1 => {
                                update(
                                    |s| {
                                        s.theme = ThemePreference::Light;
                                        s.language = Language::Chinese;
                                    },
                                    cx,
                                )
                                .unwrap();
                                apply_system_appearance(WindowAppearance::Dark, cx);
                                assert!(!Theme::global(cx).is_dark());
                                assert_eq!(
                                    crate::ui::language::text("settings.theme").as_str(),
                                    "主题"
                                );
                            }
                            2 => {
                                update(
                                    |s| {
                                        s.theme = ThemePreference::System;
                                        s.client_path = Some(PathBuf::from("E:/新客户端"));
                                    },
                                    cx,
                                )
                                .unwrap();
                                apply_system_appearance(WindowAppearance::Dark, cx);
                                assert!(Theme::global(cx).is_dark());
                            }
                            3 => {
                                apply_system_appearance(WindowAppearance::Light, cx);
                                assert!(!Theme::global(cx).is_dark());
                            }
                            _ => unreachable!(),
                        }
                        let arena = handle
                            .update(cx, |_, window, cx| {
                                window.refresh();
                                window.draw(cx)
                            })
                            .unwrap();
                        arena.clear(cx);
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                }
                cx.update(|cx| {
                    let settings = cx.global::<AppState>().settings.clone();
                    assert_eq!(AppSettings::load().unwrap(), settings);
                    // Block replacement of general.json, then confirm memory and UI did not change.
                    let path = crate::config::store::path("general.json").unwrap();
                    let backup = path.with_extension("test-backup");
                    std::fs::rename(&path, &backup).unwrap();
                    std::fs::create_dir(&path).unwrap();
                    let outcome = update(|s| s.theme = ThemePreference::Dark, cx);
                    std::fs::remove_dir(&path).unwrap();
                    std::fs::rename(backup, path).unwrap();
                    assert!(outcome.is_err());
                    assert_eq!(cx.global::<AppState>().settings, settings);
                    assert!(!Theme::global(cx).is_dark());
                    finished.set(true);
                    cx.quit();
                });
            })
            .detach();
        });
    assert!(passed.get());
}
