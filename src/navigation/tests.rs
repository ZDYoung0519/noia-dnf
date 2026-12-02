use super::AppView;
use gpui_kit::{AnyWindowHandle, App, AppContext, Entity, WindowOptions};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{process::Command, time::Duration};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
    UI::{Accessibility::NotifyWinEvent, WindowsAndMessaging::*},
};

#[test]
#[ignore = "Requires DNFC_CLIENT and an interactive Windows desktop; uses an isolated hidden window"]
fn wardrobe_navigation_loads_and_draws() {
    const CHILD: &str = "NOIA_WARDROBE_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("wardrobe-test.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let client_path = std::path::PathBuf::from(
            std::env::var_os("DNFC_CLIENT").expect("DNFC_CLIENT required"),
        );
        crate::settings::save(
            &dir.path().join("settings/client.json"),
            &crate::client_settings::ClientSettings {
                client_path: Some(client_path),
            },
        )
        .unwrap();
        let output = Command::new(exe)
            .env(CHILD, "1")
            // Match the executable's Windows main-thread stack. The default
            // 2 MiB Rust test thread masked the wardrobe's oversized render frame.
            .env("RUST_MIN_STACK", "1048576")
            .args([
                "--ignored",
                "--exact",
                "navigation::tests::wardrobe_navigation_loads_and_draws",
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
        return;
    }
    crate::diagnostics::install();
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let finished = passed.clone();
    gpui_kit::application()
        .with_assets(crate::assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            crate::language::init();
            let (main, view) = gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
                        gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)),
                        gpui_kit::size(gpui_kit::px(1440.), gpui_kit::px(860.)),
                    ))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| AppView::new(window, cx)),
            )
            .unwrap();
            view.update(cx, |this, cx| this.select_page(super::Page::Wardrobe, cx));
            cx.spawn(async move |cx| {
                let started = std::time::Instant::now();
                let mut ready_frames = 0;
                let mut testing_attack = false;
                let mut attack_started = None;
                let mut seen = [false; 10];
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(25))
                        .await;
                    cx.update(|cx| {
                        let arena = main
                            .update(cx, |_, window, cx| {
                                window.refresh();
                                window.draw(cx)
                            })
                            .unwrap();
                        arena.clear(cx);
                    });
                    let result =
                        cx.update(|cx| view.read(cx).wardrobe.read(cx).preview_test_result());
                    match result {
                        Some(Ok(count)) if count > 0 => ready_frames += 1,
                        Some(Err(error)) => panic!("wardrobe load failed: {error}"),
                        _ => {}
                    }
                    if ready_frames >= 10 && !testing_attack {
                        cx.update(|cx| {
                            let wardrobe = view.read(cx).wardrobe.clone();
                            wardrobe.update(cx, |this, cx| this.test_gunner_attack(cx));
                        });
                        testing_attack = true;
                    }
                    let mut cycled = false;
                    if testing_attack
                        && let Some((frame, count)) =
                            cx.update(|cx| view.read(cx).wardrobe.read(cx).test_animation_frame())
                    {
                        assert_eq!(count, 10);
                        let start = attack_started.get_or_insert_with(std::time::Instant::now);
                        cycled = frame == 0 && seen.iter().all(|&visited| visited);
                        seen[frame] = true;
                        assert!(
                            start.elapsed() < Duration::from_secs(4),
                            "gunner attack stalled; visited={seen:?}"
                        );
                    }
                    if cycled {
                        cx.update(|cx| {
                            view.update(cx, |this, cx| this.select_page(super::Page::Settings, cx))
                        });
                        finished.set(true);
                        cx.update(|cx| cx.quit());
                        break;
                    }
                    assert!(
                        started.elapsed() < Duration::from_secs(90),
                        "wardrobe loading timed out"
                    );
                }
            })
            .detach();
        });
    assert!(passed.get());
}

fn native_handle(window: AnyWindowHandle, cx: &mut App) -> HWND {
    window
        .update(cx, |_, window, _| {
            let RawWindowHandle::Win32(raw) =
                HasWindowHandle::window_handle(window).unwrap().as_raw()
            else {
                unreachable!()
            };
            raw.hwnd.get() as HWND
        })
        .unwrap()
}

#[test]
#[ignore = "Creates a native DPS window on an interactive Windows desktop"]
fn dps_window_lifecycle() {
    // Settings are next to the executable. Give the test its own copy and profile.
    const CHILD: &str = "NOIA_DPS_WINDOW_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("DNF.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        for phase in ["create", "restart"] {
            assert!(
                Command::new(&exe)
                    .env(CHILD, phase)
                    .args([
                        "--ignored",
                        "--exact",
                        "navigation::tests::dps_window_lifecycle",
                        "--nocapture"
                    ])
                    .status()
                    .unwrap()
                    .success()
            );
            let bytes = std::fs::read(dir.path().join("settings/.windows_state.json")).unwrap();
            let state: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(state["dps_overlay"]["enabled"], false);
            assert!(
                !state["dps_overlay"]["positions"]
                    .as_object()
                    .unwrap()
                    .is_empty()
            );
        }
        return;
    }
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let finished = passed.clone();
    gpui_kit::application()
        .with_assets(crate::assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let foreground = unsafe { GetForegroundWindow() };
            let (main, view) = gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| AppView::new(window, cx)),
            )
            .unwrap();
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if std::env::var(CHILD).as_deref() == Ok("restart") {
                    finished.set(cx.update(|cx| view.read(cx).dps_window.is_none()));
                    cx.update(|cx| cx.quit());
                    return;
                }
                let expected = crate::game_window::dnf_process(foreground).is_some()
                    && unsafe { IsIconic(foreground) == 0 };
                // Perturb the native window, then let a foreground notification
                // reconcile it. This exercises the real hook without taking focus.
                let reconciled = cx.update(|cx| unsafe {
                    let first = native_handle(view.read(cx).dps_window.unwrap(), cx);
                    let initial = (IsWindowVisible(first) != 0) == expected;
                    // Our isolated test executable is named DNF.exe. Use its real
                    // HWND and the desktop HWND to exercise both focus policies
                    // without activating either window on the user's desktop.
                    let game = native_handle(main, cx);
                    let desktop = GetDesktopWindow();
                    let mut changed = true;
                    for (candidate, visible) in [
                        (game, true),
                        (desktop, false),
                        (if expected { desktop } else { game }, !expected),
                    ] {
                        changed &= crate::dps_overlay::apply_foreground(first, candidate).is_ok()
                            && (IsWindowVisible(first) != 0) == visible
                            && GetForegroundWindow() == foreground;
                    }
                    NotifyWinEvent(
                        EVENT_SYSTEM_FOREGROUND,
                        foreground,
                        OBJID_WINDOW,
                        CHILDID_SELF as i32,
                    );
                    initial && changed
                });
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    cx.update(|cx| {
                        let native = |view: &Entity<AppView>, cx: &mut App| -> HWND {
                            native_handle(view.read(cx).dps_window.unwrap(), cx)
                        };
                        let toggle = |enabled, cx: &mut App| {
                            main.update(cx, |_, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.set_dps_open(enabled, true, window, cx)
                                })
                            })
                            .unwrap();
                        };
                        let first = native(&view, cx);
                        unsafe {
                            assert_eq!(GetForegroundWindow(), foreground);
                            assert!(reconciled);
                            assert_eq!(IsWindowVisible(first) != 0, expected);
                            assert_eq!(
                                MonitorFromWindow(first, MONITOR_DEFAULTTONEAREST),
                                MonitorFromWindow(
                                    native_handle(main, cx),
                                    MONITOR_DEFAULTTONEAREST
                                )
                            );
                            assert_eq!(
                                GetWindowLongW(first, GWL_STYLE) as u32
                                    & (WS_CAPTION | WS_THICKFRAME),
                                0
                            );
                            let mut rect = RECT::default();
                            let mut client = RECT::default();
                            assert_ne!(GetWindowRect(first, &mut rect), 0);
                            assert_ne!(GetClientRect(first, &mut client), 0);
                            assert_eq!(
                                (rect.right - rect.left, rect.bottom - rect.top),
                                (client.right, client.bottom)
                            );
                            for (x, y) in [
                                (rect.left + 1, rect.top + 1),
                                ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2),
                                (rect.right - 1, rect.bottom - 1),
                            ] {
                                let pos = ((y as u16 as usize) << 16) | x as u16 as usize;
                                assert_eq!(
                                    SendMessageW(first, WM_NCHITTEST, 0, pos as isize),
                                    HTCAPTION as isize
                                );
                            }
                            let (x, y) = (rect.left + 35, rect.top + 41);
                            assert_ne!(
                                SetWindowPos(
                                    first,
                                    std::ptr::null_mut(),
                                    x,
                                    y,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER
                                ),
                                0
                            );
                            SendMessageW(first, WM_EXITSIZEMOVE, 0, 0);
                            toggle(false, cx);
                            assert!(!crate::dps_overlay::Preferences::load().unwrap().enabled);
                            toggle(true, cx);
                            let second = native(&view, cx);
                            toggle(true, cx);
                            assert_eq!(cx.windows().len(), 2);
                            assert_ne!(GetWindowRect(second, &mut rect), 0);
                            assert_eq!((rect.left, rect.top), (x, y));
                            assert_eq!(IsWindowVisible(second) != 0, expected);
                            assert_eq!(GetForegroundWindow(), foreground);
                            toggle(false, cx);
                            (first, second)
                        }
                    })
                }));
                if let Ok((first, second)) = result {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                    finished.set(unsafe { IsWindow(first) == 0 && IsWindow(second) == 0 });
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(passed.get());
}
