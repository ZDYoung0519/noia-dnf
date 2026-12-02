pub mod diagnostics;
pub(crate) mod navigation;
mod shell;
mod sidebar_motion;
pub mod state;
#[cfg(windows)]
pub mod tray;
pub mod windows;
use gpui_kit::{component::TitleBar, *};

pub fn run() -> Result<()> {
    let autostart = cfg!(windows) && std::env::args_os().skip(1).any(|arg| arg == "--autostart");
    #[cfg(windows)]
    let Some(instance) =
        crate::platform::windows::single_instance::SingleInstance::acquire(!autostart)?
    else {
        return Ok(());
    };
    #[cfg(windows)]
    let activations = instance.listen()?;

    gpui_kit::application()
        .with_assets(crate::ui::assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            state::init(cx);

            let options = WindowOptions {
                show: !autostart,
                focus: !autostart,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1440.0), px(860.0)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Noia DNF".into()),
                    ..TitleBar::title_bar_options()
                }),
                window_min_size: Some(size(px(720.0), px(520.0))),
                ..TitleBar::window_options()
            };

            let (_window, _) = gpui_kit::open_window(options, cx, |window, cx| {
                state::observe_appearance(window, cx);
                cx.new(|cx| shell::AppView::new(window, cx))
            })
            .expect("Failed to open the Noia DNF window");
            cx.on_window_closed(move |cx, id| {
                if id == _window.window_id() {
                    cx.quit();
                }
            })
            .detach();
            #[cfg(windows)]
            match tray::init(_window, cx) {
                Ok(()) => {
                    if let Err(error) = windows::close_to_tray(_window, cx) {
                        eprintln!("Failed to configure close to tray: {error:#}");
                    }
                }
                Err(error) => {
                    eprintln!("Failed to create system tray icon: {error:#}");
                    if autostart {
                        windows::show(_window, cx);
                    }
                }
            }
            #[cfg(windows)]
            cx.spawn(async move |cx| {
                while activations.recv().await.is_ok() {
                    cx.update(|cx| windows::show(_window, cx));
                }
            })
            .detach();
            if !autostart {
                windows::show(_window, cx);
            }
        });
    // Keep the named mutex alive until GPUI's event loop has stopped.
    #[cfg(windows)]
    drop(instance);
    Ok(())
}
