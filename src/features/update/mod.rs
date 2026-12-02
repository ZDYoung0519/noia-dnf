use super::about::About;
use crate::ui::language::text;
use gpui_kit::{
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        progress::ProgressCircle,
    },
    *,
};
use noia_updater::{Changelog, Installer};
use std::sync::Arc;

pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

enum State {
    Checking,
    Downloading(u8),
    Current,
    Ready(Arc<Installer>),
    Failed(String),
}

enum Event {
    Notes(Changelog),
    State(State),
    Recovered(Arc<Installer>, bool),
}

enum ReadyAction {
    Prompt,
    Install,
}

pub struct Updater {
    state: State,
    about: Entity<About>,
    pending_action: Option<ReadyAction>,
    startup_check: bool,
}

impl Updater {
    pub fn new(about: Entity<About>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            state: State::Current,
            about,
            pending_action: None,
            startup_check: true,
        };
        this.check(cx);
        this
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.state,
            State::Checking | State::Downloading(_) | State::Ready(_)
        ) {
            return;
        }
        self.state = State::Checking;
        let startup_check = std::mem::take(&mut self.startup_check);
        cx.notify();
        // At most one event per integer percentage, plus status transitions.
        let (tx, rx) = async_channel::unbounded();
        cx.background_executor()
            .spawn(async move {
                // Recover before contacting the network, without blocking the home page.
                match noia_updater::pending(env!("NOIA_RELEASE_URL"), env!("CARGO_PKG_VERSION")) {
                    Ok(Some(installer)) => {
                        let _ = tx.try_send(Event::Recovered(Arc::new(installer), startup_check));
                        return;
                    }
                    Ok(None) => {}
                    Err(error) => crate::app::diagnostics::record(&format!(
                        "Ignoring invalid pending update: {error:#}"
                    )),
                }
                let result =
                    noia_updater::check(env!("NOIA_RELEASE_URL"), env!("CARGO_PKG_VERSION"))
                        .and_then(|check| {
                            if let Some(notes) = check.changelog {
                                let _ = tx.try_send(Event::Notes(notes));
                            }
                            let Some(release) = check.update else {
                                return Ok(State::Current);
                            };
                            let _ = tx.try_send(Event::State(State::Downloading(0)));
                            let installer = noia_updater::download(release, |percent| {
                                let _ = tx.try_send(Event::State(State::Downloading(percent)));
                            })?;
                            Ok(State::Ready(Arc::new(installer)))
                        });
                let state = result.unwrap_or_else(|error| State::Failed(format!("{error:#}")));
                let _ = tx.try_send(Event::State(state));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |this, cx| match event {
                        Event::Notes(notes) => this.about.update(cx, |about, cx| {
                            about.recent = Some(notes);
                            cx.notify();
                        }),
                        Event::State(state) => {
                            this.pending_action =
                                matches!(state, State::Ready(_)).then_some(ReadyAction::Prompt);
                            this.state = state;
                            cx.notify();
                        }
                        Event::Recovered(installer, startup) => {
                            this.state = State::Ready(installer);
                            this.pending_action = Some(if startup {
                                ReadyAction::Install
                            } else {
                                ReadyAction::Prompt
                            });
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Render for Updater {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Consume once, and defer until the window's Root has finished rendering.
        // Dismissing the dialog leaves Ready intact for the manual update button.
        if let Some(action) = self.pending_action.take()
            && let State::Ready(installer) = &self.state
        {
            let installer = installer.clone();
            window.defer(cx, move |window, cx| {
                if matches!(action, ReadyAction::Install) {
                    match noia_updater::launch_automatic(&installer) {
                        Ok(true) => {
                            cx.quit(); // NSIS waits for this PID, installs, then restarts the app.
                            return;
                        }
                        Ok(false) => {} // An earlier attempt failed; offer manual installation.
                        Err(error) => {
                            crate::app::diagnostics::record(&format!(
                                "Automatic update: {error:#}"
                            ));
                            window.push_notification(
                                format!("{} {error}", text("update.launch_error")),
                                cx,
                            );
                        }
                    }
                }
                show_install_dialog(installer, window, cx)
            });
        }
        let ring = ProgressCircle::new("update-progress")
            .small()
            .color(cx.theme().link);
        let tag = Button::new("update-status").xsmall().compact();
        match &self.state {
            State::Checking => ring
                .loading(true)
                .accessibility_label(text("update.checking"))
                .into_any_element(),
            State::Downloading(percent) => div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .child(
                    ring.value(*percent as f32)
                        .accessibility_label(text("update.downloading")),
                )
                .child(format!("{percent}%"))
                .into_any_element(),
            State::Current => tag
                .outline()
                .label(text("update.current"))
                .tooltip(text("update.check"))
                .on_click(cx.listener(|this, _, _, cx| this.check(cx)))
                .into_any_element(),
            State::Failed(reason) => tag
                .outline()
                .label(text("update.retry"))
                .tooltip(reason.clone())
                .on_click(cx.listener(|this, _, _, cx| this.check(cx)))
                .into_any_element(),
            State::Ready(installer) => {
                let installer = installer.clone();
                tag.info()
                    .label(text("update.ready"))
                    .on_click(move |_, window, cx| {
                        show_install_dialog(installer.clone(), window, cx);
                    })
                    .into_any_element()
            }
        }
    }
}

fn show_install_dialog(installer: Arc<Installer>, window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let installer = installer.clone();
        dialog
            .confirm()
            .title(text("update.downloaded"))
            .child(format!(
                "v{} · {}",
                installer.version(),
                text("update.install_hint")
            ))
            .ok_text(text("update.install_now"))
            .cancel_text(text("update.later"))
            .on_ok(
                move |_, window, cx| match noia_updater::launch(&installer) {
                    Ok(()) => {
                        cx.quit();
                        true
                    }
                    Err(error) => {
                        window.push_notification(
                            format!("{} {error}", text("update.launch_error")),
                            cx,
                        );
                        false
                    }
                },
            )
    });
}
