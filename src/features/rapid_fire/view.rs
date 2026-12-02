use super::settings::{MAX_INTERVAL_MS, MIN_INTERVAL_MS, Settings};
use crate::features::rapid_fire::engine::{Worker, WorkerStatus};
use crate::ui::language::text;
use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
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

    fn controls(&self, window: &Window, cx: &Context<Self>) -> Div {
        let slider_width = (window.viewport_size().width
            - crate::ui::components::title_bar::SIDEBAR_WIDTH
            - px(410.))
        .clamp(px(58.), px(180.));
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap_3()
            .child(text("repeat.interval"))
            .child(
                div()
                    .w(slider_width)
                    .child(Slider::new(&self.slider).accessibility_label(text("repeat.interval"))),
            )
            .child(
                div().w(px(83.)).child(
                    NumberInput::new(&self.interval_input)
                        .small()
                        .stepper(false)
                        .accessibility_label(text("repeat.interval"))
                        .suffix(div().text_xs().child("ms")),
                ),
            )
            .child(
                Switch::new("enable-repeat")
                    .small()
                    .checked(self.config.enabled)
                    .label(text(if self.config.enabled {
                        "repeat.on"
                    } else {
                        "repeat.off"
                    }))
                    .on_change(cx.listener(|this, checked, window, cx| {
                        this.change(window, cx, |config| config.enabled = *checked);
                    })),
            )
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
            if self.config.enabled && !config.enabled {
                self.config.enabled = false;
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
            - px(64.);
        let unit = (available / 23.).clamp(px(40.), px(54.));
        let mut board = div().relative().flex_shrink_0().w(unit * 23.).h(unit * 6.5);
        for (row, &(start, top, keys)) in ROWS.iter().enumerate() {
            let mut left = start;
            for (column, &Key(label, scan, width, height)) in keys.iter().enumerate() {
                let active = self.config.keys.contains(&scan);
                let button = Button::new(("key", row * 32 + column))
                    .xsmall()
                    .compact()
                    .disabled(scan == 0)
                    .label(label)
                    .toggled(active);
                let button = if active {
                    button.info()
                } else {
                    button.outline()
                };
                board = board.child(
                    div().absolute().left(unit * left).top(unit * top).child(
                        button
                            .w(unit * width - px(4.))
                            .h(unit * height - px(4.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.change(window, cx, |config| {
                                    if !config.keys.remove(&scan) {
                                        config.keys.insert(scan);
                                    }
                                });
                            })),
                    ),
                );
                left += width;
            }
        }
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_6()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(div().text_sm().child(text("keyboard.hint")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                rust_i18n::t!("keyboard.count", count = self.config.keys.len())
                                    .into_owned(),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .child(board)
                    .overflow_x_scrollbar(),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_end()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .children(if self.load_failed {
                        Some(text("repeat.load_error"))
                    } else if self.status.higher_integrity.load(Ordering::Relaxed) {
                        Some(text("repeat.higher_integrity"))
                    } else if self.status.failed.load(Ordering::Relaxed) {
                        Some(text("repeat.failed"))
                    } else {
                        None
                    }),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                crate::ui::components::page_header::page_header(
                    crate::app::navigation::Page::RapidFire,
                    cx,
                )
                .flex_wrap()
                .child(self.controls(window, cx)),
            )
            .child(content)
    }
}
