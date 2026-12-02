use gpui_kit::SharedString;
use rust_i18n::t;

pub fn text(key: &str) -> SharedString {
    t!(key).into_owned().into()
}
