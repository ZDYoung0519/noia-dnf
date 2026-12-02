use super::{AppState, Language, ThemePreference, TitleBarControls, state};
use crate::config::general::AppSettings;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    AppContext, Bounds, Context, Entity, IntoElement, Modifiers, MouseMoveEvent, ParentElement,
    Pixels, PlatformInput, Render, Styled, Window, WindowBounds, WindowOptions, canvas, div, point,
    px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Duration;
use std::{cell::Cell, process::Command, rc::Rc};
use windows_sys::Win32::{
    Foundation::POINT, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*,
};

struct TestBar {
    controls: Entity<TitleBarControls>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for TestBar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.bounds.clone();
        TitleBar::new().h(px(52.)).child(div().flex_1()).child(
            div().relative().child(self.controls.clone()).child(
                canvas(|_, _, _| (), move |rect, _, _, _| bounds.set(rect))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            ),
        )
    }
}

fn pack(point: POINT) -> isize {
    ((point.y as u16 as u32) << 16 | point.x as u16 as u32) as isize
}

#[test]
#[ignore = "Uses an isolated native window to verify title-bar hit testing and mouse clicks"]
fn native_buttons_toggle_and_persist() {
    const CHILD: &str = "NOIA_TITLE_BUTTON_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("title-buttons-test.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        AppSettings {
            theme: ThemePreference::Light,
            ..Default::default()
        }
        .save_to(&dir.path().join("settings/general.json"))
        .unwrap();
        let output = Command::new(exe)
            .env(CHILD, "1")
            .args([
                "--ignored",
                "--exact",
                "ui::components::title_bar_controls::tests::native_buttons_toggle_and_persist",
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            std::fs::read_to_string(dir.path().join("crash.log")).unwrap_or_default()
        );
        return;
    }
    crate::app::diagnostics::install();
    let passed = Rc::new(Cell::new(false));
    let finished = passed.clone();
    gpui_kit::application().with_assets(crate::ui::assets::AppAssets).run(move |cx| {
        gpui_kit::init(cx);
        state::init(cx);
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let measured = bounds.clone();
        let (handle, _) = gpui_kit::open_window(WindowOptions {
            show: true,
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(100.), px(100.)), size(px(640.), px(240.)),
            ))),
            ..TitleBar::window_options()
        }, cx, |_, cx| cx.new(|cx| TestBar {
            controls: cx.new(|_| TitleBarControls::default()),
            bounds: measured,
        })).unwrap();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            // Theme forward/back, then language forward/back; each event uses
            // the actual drawn control bounds, including after a locale change.
            for step in 0..5 {
                let (hwnd, client, screen) = handle.update(cx, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                    let rect = bounds.get();
                    assert!(rect.size.width > px(60.));
                    let position = match step {
                        0 | 1 => point(rect.right() - px(20.), rect.center().y),
                        2 | 3 => point(rect.left() + px(24.), rect.center().y),
                        _ => point(px(100.), rect.center().y),
                    };
                    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent {
                        position, pressed_button: None, modifiers: Modifiers::default(),
                    }), cx);
                    let RawWindowHandle::Win32(raw) = window.window_handle().unwrap().as_raw() else {
                        panic!("Windows window required");
                    };
                    let hwnd = raw.hwnd.get() as *mut std::ffi::c_void;
                    let scale = window.scale_factor();
                    let client = POINT {
                        x: (f32::from(position.x) * scale).round() as i32,
                        y: (f32::from(position.y) * scale).round() as i32,
                    };
                    let mut screen = client;
                    unsafe { ClientToScreen(hwnd, &mut screen); }
                    (hwnd, client, screen)
                }).unwrap();
                // Run outside App/Window updates: native callbacks re-enter GPUI.
                let hit = unsafe { SendMessageW(hwnd, WM_NCHITTEST, 0, pack(screen)) };
                assert_eq!(hit, if step == 4 { HTCAPTION } else { HTCLIENT } as isize,
                    "step {step}: buttons must be client area, blank title bar must remain draggable");
                if step == 4 { break; }
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, 1, pack(client));
                    SendMessageW(hwnd, WM_LBUTTONUP, 0, pack(client));
                }
                cx.background_executor().timer(Duration::from_millis(280)).await;
                cx.update(|cx| {
                    let settings = &cx.global::<AppState>().settings;
                    assert_eq!(settings.theme, if step == 0 { ThemePreference::Dark } else { ThemePreference::Light });
                    assert_eq!(settings.language, if step == 2 { Language::English } else { Language::Chinese });
                    assert_eq!(AppSettings::load().unwrap(), *settings);
                    assert_eq!(cx.theme().is_dark(), step == 0);
                });
            }
            cx.update(|cx| { finished.set(true); cx.quit(); });
        }).detach();
    });
    assert!(passed.get());
}
