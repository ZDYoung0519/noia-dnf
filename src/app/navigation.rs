use crate::ui::language::text;
use gpui_kit::SharedString;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    RapidFire,
    Dps,
    Character,
    Events,
    Dungeons,
    Rankings,
    ModelPatch,
    Qq,
    WeChat,
    Settings,
    About,
}

impl Page {
    pub fn title(self) -> SharedString {
        text(match self {
            Self::Home => "nav.home",
            Self::RapidFire => "nav.rapid_fire",
            Self::Dps => "nav.dps",
            Self::Character => "nav.character",
            Self::Events => "nav.events",
            Self::Dungeons => "nav.dungeons",
            Self::Rankings => "nav.rankings",
            Self::ModelPatch => "nav.model_patch",
            Self::Qq => "nav.qq",
            Self::WeChat => "nav.wechat",
            Self::Settings => "nav.settings",
            Self::About => "nav.about",
        })
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => "icons/lucide/house.svg",
            Self::RapidFire => "icons/lucide/keyboard.svg",
            Self::Dps => "icons/lucide/chart-no-axes-combined.svg",
            Self::Character => "icons/lucide/backpack.svg",
            Self::Events => "icons/lucide/bell.svg",
            Self::Dungeons => "icons/lucide/scroll-text.svg",
            Self::Rankings => "icons/lucide/trophy.svg",
            Self::ModelPatch => "icons/lucide/box.svg",
            Self::Qq => "icons/lucide/message-circle.svg",
            Self::WeChat => "icons/lucide/messages-square.svg",
            Self::Settings | Self::About => "icons/lucide/settings-2.svg",
        }
    }

    pub fn description(self) -> SharedString {
        text(match self {
            Self::Home => "home.description",
            Self::Qq => "contact.qq",
            Self::WeChat => "contact.wechat",
            Self::Settings => "settings.language",
            Self::ModelPatch => "model_patch.pending",
            _ => "page.pending",
        })
    }
}

pub const IN_GAME: [Page; 4] = [Page::RapidFire, Page::Dps, Page::Character, Page::Events];
pub const RECORDS: [Page; 2] = [Page::Dungeons, Page::Rankings];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowId {
    Wardrobe,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavigationTarget {
    SignIn,
    Page(Page),
    Window(WindowId),
}
impl From<Page> for NavigationTarget {
    fn from(page: Page) -> Self {
        Self::Page(page)
    }
}
impl NavigationTarget {
    pub fn title(self) -> SharedString {
        match self {
            Self::SignIn => text("login.button"),
            Self::Page(page) => page.title(),
            Self::Window(WindowId::Wardrobe) => text("nav.wardrobe"),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::SignIn => "icons/lucide/user-round.svg",
            Self::Page(page) => page.icon(),
            Self::Window(WindowId::Wardrobe) => "icons/lucide/shirt.svg",
        }
    }
}
pub const FASHION: [NavigationTarget; 2] = [
    NavigationTarget::Window(WindowId::Wardrobe),
    NavigationTarget::Page(Page::ModelPatch),
];
