use gpui_kit::{AnyWindowHandle, App};

/// Shared activation path for tray clicks and subsequent process launches.
pub fn show(window: AnyWindowHandle, cx: &mut App) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IsIconic, SW_RESTORE, SW_SHOW, ShowWindow,
        };
        // GPUI activates/minimizes windows, but does not unhide a window hidden by SW_HIDE.
        let native = window.update(cx, |_, window, _| {
            let RawWindowHandle::Win32(raw) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            Some(raw.hwnd.get())
        });
        if let Ok(Some(hwnd)) = native {
            unsafe {
                ShowWindow(
                    hwnd as _,
                    if IsIconic(hwnd as _) != 0 {
                        SW_RESTORE
                    } else {
                        SW_SHOW
                    },
                );
            }
        }
    }
    if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
        eprintln!("Failed to activate the main window: {error:#}");
    }
    cx.activate(true);
}

/// Keep the main view and background services alive when X / Alt+F4 is used.
/// Install only after a tray icon exists, so the hidden window stays reachable.
#[cfg(windows)]
pub fn close_to_tray(handle: AnyWindowHandle, cx: &mut App) -> gpui_kit::Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            let Ok(native) = window.window_handle() else {
                return true;
            };
            let RawWindowHandle::Win32(raw) = native.as_raw() else {
                return true;
            };
            let hwnd = raw.hwnd.get();
            // Do not re-enter GPUI's native message handling inside its close callback.
            cx.defer(move |_| unsafe {
                ShowWindow(hwnd as _, SW_HIDE);
            });
            false
        });
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use gpui_kit::{AppContext, Context, IntoElement, Render, Window, WindowOptions, div};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{cell::Cell, rc::Rc, time::Duration};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct TestView;
    impl Render for TestView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[test]
    #[ignore = "Uses an interactive Windows desktop to verify native close, tray restore and explicit quit"]
    fn close_hides_and_restore_preserves_window() {
        let passed = Rc::new(Cell::new(false));
        let finished = passed.clone();
        gpui_kit::application()
            .with_assets(crate::ui::assets::AppAssets)
            .run(move |cx| {
                gpui_kit::init(cx);
                crate::app::state::init(cx);
                let handle = cx
                    .open_window(
                        WindowOptions {
                            show: false,
                            focus: false,
                            ..Default::default()
                        },
                        |_, cx| cx.new(|_| TestView),
                    )
                    .unwrap()
                    .into();
                crate::app::tray::init(handle, cx).unwrap();
                close_to_tray(handle, cx).unwrap();
                let hwnd = handle
                    .update(cx, |_, window, _| {
                        let RawWindowHandle::Win32(raw) = window.window_handle().unwrap().as_raw()
                        else {
                            unreachable!()
                        };
                        raw.hwnd.get()
                    })
                    .unwrap();
                unsafe {
                    ShowWindow(hwnd as _, SW_SHOWNOACTIVATE);
                }
                cx.spawn(async move |cx| {
                    for _ in 0..2 {
                        unsafe {
                            assert_ne!(IsWindowVisible(hwnd as _), 0);
                            assert_ne!(PostMessageW(hwnd as _, WM_CLOSE, 0, 0), 0);
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(200))
                            .await;
                        unsafe {
                            assert_ne!(IsWindow(hwnd as _), 0);
                            assert_eq!(IsWindowVisible(hwnd as _), 0);
                        }
                        cx.update(|cx| show(handle, cx));
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        unsafe {
                            assert_ne!(IsWindowVisible(hwnd as _), 0);
                        }
                    }
                    finished.set(true);
                    // Same explicit quit path used by the tray's Exit command.
                    cx.update(|cx| cx.quit());
                })
                .detach();
            });
        assert!(passed.get());
    }
}
