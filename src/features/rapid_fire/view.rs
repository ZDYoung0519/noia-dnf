use super::settings::{MAX_INTERVAL_MS, MIN_INTERVAL_MS, Settings};
use crate::features::rapid_fire::engine::{Worker, WorkerStatus};
use crate::ui::language::text;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _,
        button::Button,
        input::{InputEvent, InputState, NumberInput},
        scroll::ScrollableElement as _,
        slider::{Slider, SliderEvent, SliderState},
        switch::Switch,
    },
    *,
};
use std::sync::{Arc, atomic::Ordering};

use super::keyboard::{Key, ROWS};

pub struct Keyboard {
    slider: Entity<SliderState>,
    interval_input: Entity<InputState>,
    config: Settings,
    worker: Option<Worker>,
    status: Arc<WorkerStatus>,
    load_failed: bool,
}

impl Keyboard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::bounded(1);
        cx.spawn(async move |this, cx| {
            while rx.recv().await.is_ok() {
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        let loaded = Settings::load();
        let load_failed = loaded.is_err();
        let config = loaded.unwrap_or_default();
        let slider = cx.new(|_| {
            SliderState::new()
                .min(MIN_INTERVAL_MS as f32)
                .max(MAX_INTERVAL_MS as f32)
                .step(1.)
                .default_value(config.interval_ms as f32)
        });
        let interval_input = cx.new(|cx| {
            InputState::new(window, cx)
                .min(MIN_INTERVAL_MS as f64)
                .max(MAX_INTERVAL_MS as f64)
                .step(1.)
                .validate(|s, _| s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit()))
                .default_value(config.interval_ms.to_string())
        });
        cx.subscribe_in(&slider, window, |this, _, event, window, cx| match event {
            SliderEvent::Change(value) => this.display_interval(value.end() as u64, window, cx),
            SliderEvent::Release(value) => this.commit_interval(value.end() as u64, window, cx),
        })
        .detach();
        cx.subscribe_in(
            &interval_input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let ms = input
                        .read(cx)
                        .value()
                        .parse()
                        .unwrap_or(this.config.interval_ms);
                    this.commit_interval(ms, window, cx);
                }
            },
        )
        .detach();
        let mut this = Self {
            config,
            slider,
            interval_input,
            worker: None,
            status: Arc::new(WorkerStatus::new(tx)),
            load_failed,
        };
        this.restart();
        this
    }

    fn display_interval(&self, ms: u64, window: &mut Window, cx: &mut Context<Self>) {
        let value = ms.to_string();
        if self.interval_input.read(cx).value().as_ref() != value.as_str() {
            self.interval_input
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
    }

    fn commit_interval(&mut self, ms: u64, window: &mut Window, cx: &mut Context<Self>) {
        let ms = ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS);
        if self.config.interval_ms != ms {
            self.change(window, cx, |config| config.interval_ms = ms);
        }
        let saved = self.config.interval_ms;
        self.display_interval(saved, window, cx);
        self.slider
            .update(cx, |slider, cx| slider.set_value(saved as f32, window, cx));
    }

    #[inline(never)]
    fn controls(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_sm()
                    .child(div().font_medium().child(text("repeat.interval")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(text("repeat.interval_hint")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(div().w(px(160.)).child(
                        Slider::new(&self.slider).accessibility_label(text("repeat.interval")),
                    ))
                    .child(
                        div().w(px(96.)).child(
                            NumberInput::new(&self.interval_input)
                                .small()
                                .stepper(false)
                                .accessibility_label(text("repeat.interval"))
                                .suffix(div().text_xs().child("ms")),
                        ),
                    ),
            )
    }

    #[inline(never)]
    fn keyboard_case(&self, board: Div, unit: Pixels, cx: &Context<Self>) -> Div {
        // Static shell: a raised rim and recessed plate, with one shadow for the whole keyboard.
        let mut shell = div()
            .relative()
            .mx_auto()
            .w(unit * 23. + px(48.))
            .p_3()
            .rounded_xl()
            .border_1()
            .border_b_4()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .shadow_sm()
            .child(
                div()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .child(board),
            );
        for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
            let screw = div()
                .absolute()
                .size(px(3.))
                .rounded_full()
                .bg(cx.theme().border);
            let screw = if left {
                screw.left(px(5.))
            } else {
                screw.right(px(5.))
            };
            let screw = if top {
                screw.top(px(5.))
            } else {
                screw.bottom(px(5.))
            };
            shell = shell.child(screw);
        }
        shell
    }

    fn toggle_key(&mut self, scan: u16, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |config| {
            if !config.keys.remove(&scan) {
                config.keys.insert(scan);
            }
        });
    }

    fn restart(&mut self) {
        self.worker.take();
        self.status.higher_integrity.store(false, Ordering::Relaxed);
        self.status.failed.store(false, Ordering::Relaxed);
        if self.config.enabled && !self.config.keys.is_empty() {
            match Worker::start(self.config.clone(), self.status.clone()) {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    self.status.report_failure();
                    eprintln!("Key repeat unavailable: {error}");
                }
            }
        }
    }

    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Settings),
    ) {
        let mut config = self.config.clone();
        edit(&mut config);
        if let Err(error) = config.save() {
            eprintln!("Saving key repeat settings: {error}");
            window.push_notification(text("repeat.save_error"), cx);
            // Always honor an explicit stop for this session.
            if (self.config.enabled && !config.enabled) || config.keys.is_empty() {
                self.config.enabled = config.enabled;
                self.config.keys = config.keys;
                self.restart();
            }
        } else {
            self.load_failed = false;
            self.config = config;
            self.restart();
        }
        cx.notify();
    }
}

impl Render for Keyboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let available = window.viewport_size().width
            - crate::ui::components::title_bar::SIDEBAR_WIDTH
            - px(112.);
        let unit = (available / 23.).clamp(px(40.), px(54.));
        let mut board = div()
            .mx_auto()
            .relative()
            .flex_shrink_0()
            .w(unit * 23.)
            .h(unit * 6.5);
        for (row, &(start, top, keys)) in ROWS.iter().enumerate() {
            let mut left = start;
            for (column, &Key(label, scan, width, height)) in keys.iter().enumerate() {
                let active = self.config.keys.contains(&scan);
                // Keycaps only need a flat face and toggle interaction. Avoid building
                // the general Button's label/icon/loading layout for every key each frame.
                let face = if active {
                    cx.theme().info
                } else {
                    cx.theme().background
                };
                let keycap = div()
                    .id(("key", row * 32 + column))
                    .absolute()
                    .left(unit * left)
                    .top(unit * top)
                    .w(unit * width - px(4.))
                    .h(unit * height - px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .border_1()
                    .border_b_2()
                    .border_color(if active {
                        cx.theme().info
                    } else {
                        cx.theme().border
                    })
                    .bg(if scan == 0 { cx.theme().muted } else { face })
                    .text_xs()
                    .text_color(if scan == 0 {
                        cx.theme().muted_foreground
                    } else if active {
                        cx.theme().info_foreground
                    } else {
                        cx.theme().foreground
                    })
                    .aria_label(label)
                    .child(label)
                    .when(scan != 0, |keycap| {
                        keycap
                            .role(Role::Button)
                            .aria_toggled(if active {
                                accesskit::Toggled::True
                            } else {
                                accesskit::Toggled::False
                            })
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .focus_visible(|s| s.border_color(cx.theme().ring))
                            .hover(|s| s.bg(face.blend(cx.theme().foreground.opacity(0.08))))
                            .active(|s| s.bg(face.blend(cx.theme().foreground.opacity(0.16))))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.toggle_key(scan, window, cx)
                            }))
                            .on_key_down(cx.listener(
                                move |this, event: &KeyDownEvent, window, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                        if !event.is_held {
                                            this.toggle_key(scan, window, cx);
                                        }
                                        cx.stop_propagation();
                                    }
                                },
                            ))
                    });
                board = board.child(keycap);
                left += width;
            }
        }
        let board = self.keyboard_case(board, unit, cx);
        let error = if self.load_failed {
            Some(text("repeat.load_error"))
        } else if self.status.higher_integrity.load(Ordering::Relaxed) {
            Some(text("repeat.higher_integrity"))
        } else if self.status.failed.load(Ordering::Relaxed) {
            Some(text("repeat.failed"))
        } else {
            None
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p_6()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_2xl()
                            .font_semibold()
                            .child(text("nav.rapid_fire")),
                    )
                    .child(
                        Switch::new("enable-repeat")
                            .checked(self.config.enabled)
                            .label(text(if self.config.enabled {
                                "repeat.on"
                            } else {
                                "repeat.off"
                            }))
                            .on_change(cx.listener(|this, checked, window, cx| {
                                this.change(window, cx, |config| config.enabled = *checked);
                            })),
                    ),
            )
            .child(self.controls(cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(text("keyboard.hint")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(cx.theme().muted)
                                    .text_xs()
                                    .child(
                                        rust_i18n::t!(
                                            "keyboard.count",
                                            count = self.config.keys.len()
                                        )
                                        .into_owned(),
                                    ),
                            )
                            .child(
                                Button::new("clear-all-keys")
                                    .small()
                                    .outline()
                                    .label(text("keyboard.clear_all"))
                                    .disabled(self.config.keys.is_empty())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.change(window, cx, |config| config.keys.clear());
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("keyboard-area")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .my_auto()
                            .w_full()
                            .flex_shrink_0()
                            .py_6()
                            .child(div().w_full().child(board).overflow_x_scrollbar()),
                    ),
            )
            .children(error.map(|message| {
                div()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().danger)
                    .text_color(cx.theme().danger)
                    .text_sm()
                    .child(message)
            }))
    }
}
