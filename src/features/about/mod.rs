use super::update::VERSION;
use crate::ui::language::text;
use gpui_kit::{
    component::{ActiveTheme as _, StyledExt as _, scroll::ScrollableElement as _},
    *,
};
use noia_updater::Changelog;
pub struct About {
    bundled: Vec<Changelog>,
    pub(crate) recent: Option<Changelog>,
}

impl About {
    pub fn new() -> Self {
        #[derive(serde::Deserialize)]
        struct History {
            releases: Vec<Changelog>,
        }
        let history: History = serde_json::from_str(include_str!("../../../change_log.json"))
            .expect("Bundled changelog");
        Self {
            bundled: history
                .releases
                .into_iter()
                .skip_while(|log| log.version != env!("CARGO_PKG_VERSION"))
                .collect(),
            recent: None,
        }
    }
}

impl Render for About {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = gpui_kit::component::locale();
        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .p_8()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(img(crate::ui::assets::APP_LOGO).size(px(64.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_2xl().font_semibold().child("Noia DNF"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(VERSION),
                            ),
                    ),
            )
            .child(div().pt_4().font_semibold().child(text("about.changelog")));
        let logs = self.recent.iter().chain(self.bundled.iter().filter(|log| {
            self.recent
                .as_ref()
                .is_none_or(|latest| latest.version != log.version)
        }));
        for log in logs {
            content = content.child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(format!("v{}", log.version)),
            );
            for item in &log.items {
                if let Some(line) = item.get(&*locale).or_else(|| item.get("zh-CN")) {
                    content = content.child(div().text_sm().child(format!("• {line}")));
                }
            }
        }
        div()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(content)
    }
}
