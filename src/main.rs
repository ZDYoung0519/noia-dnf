#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod config;
mod features;
mod platform;
mod ui;
rust_i18n::i18n!("locales", fallback = "zh-CN");

fn main() -> gpui_kit::Result<()> {
    app::diagnostics::install();
    let result = app::run();
    if let Err(error) = &result {
        app::diagnostics::record(&format!("Application error: {error:#}"));
    }
    result
}
