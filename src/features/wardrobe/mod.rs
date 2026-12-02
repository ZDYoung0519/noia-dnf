use gpui_kit::{
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
        button::Button,
        input::{Input, InputState},
    },
    *,
};
use noia_dnf_resources::{
    AvatarSlot, CharacterId, DnfResources, Item, ItemId, ItemQuery, Outfit, SlotSelection,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

mod components;
mod gallery;
mod icons;
mod playback;
mod preview_pixels;
mod professions;
mod selectors;
mod session;
mod settings;
mod thumbnail_cache;
mod view;
mod window;

pub(crate) use window::open as open_window;

const CATALOG_COLUMNS: usize = 12;
const CATALOG_ROWS: usize = 8;
const CATALOG_PAGE_SIZE: usize = CATALOG_COLUMNS * CATALOG_ROWS;

pub struct OpenSettings;
impl EventEmitter<OpenSettings> for WardrobeView {}
#[derive(Clone, Serialize, Deserialize)]
struct Preset {
    name: String,
    outfit: Outfit,
    #[serde(default)]
    category: String,
    #[serde(default)]
    source: String,
}
struct Frames {
    images: Vec<Arc<RenderImage>>,
    durations: Vec<u32>,
}
pub struct WardrobeView {
    active: bool,
    path: Option<PathBuf>,
    resources: Option<Arc<DnfResources>>,
    generation: u64,
    catalog_generation: Arc<AtomicU64>,
    tick_generation: u64,
    loading: bool,
    status: String,
    last_good: Option<(Outfit, String)>,
    outfit: Outfit,
    action: String,
    frames: Option<Frames>,
    frame: usize,
    playing: bool,
    slot: Option<AvatarSlot>,
    page: usize,
    total: usize,
    items: Vec<Item>,
    icons: HashMap<ItemId, icons::ItemIcon>,
    icon_cache: icons::Cache,
    profession_icons: HashMap<CharacterId, Arc<RenderImage>>,
    icon_errors: HashMap<ItemId, String>,
    search: Entity<InputState>,
    selectors: selectors::Selectors,
    presets: Vec<Preset>,
    builtins: Vec<Preset>,
    preset_error: Option<String>,
    gallery: gallery::Gallery,
}
fn label(zh: &str, en: &str) -> String {
    if gpui_kit::component::locale().starts_with("en") {
        en
    } else {
        zh
    }
    .into()
}
fn character_name(c: CharacterId) -> String {
    match c {
        CharacterId::Swordman => label("鬼剑士（男）", "Slayer (M)"),
        CharacterId::Fighter => label("格斗家（女）", "Fighter (F)"),
        CharacterId::Gunner => label("神枪手（男）", "Gunner (M)"),
        CharacterId::Mage => label("魔法师（女）", "Mage (F)"),
        CharacterId::Priest => label("圣职者（男）", "Priest (M)"),
        CharacterId::AtGunner => label("神枪手（女）", "Gunner (F)"),
    }
}
fn slot_name(s: AvatarSlot) -> String {
    match s {
        AvatarSlot::Hat => label("帽子", "Hat"),
        AvatarSlot::Hair => label("头发", "Hair"),
        AvatarSlot::Face => label("脸部", "Face"),
        AvatarSlot::Chest => label("胸部", "Neck"),
        AvatarSlot::Coat => label("上衣", "Top"),
        AvatarSlot::Waist => label("腰部", "Waist"),
        AvatarSlot::Pants => label("下装", "Bottom"),
        AvatarSlot::Shoes => label("鞋子", "Shoes"),
        AvatarSlot::Skin => label("皮肤", "Skin"),
    }
}
fn action_name(action: &str) -> String {
    match action {
        "stay" => label("站立", "Idle"),
        "move" => label("行走", "Walk"),
        "dash" => label("奔跑", "Run"),
        "attack" => label("攻击", "Attack"),
        "damage" => label("受击", "Hit"),
        "attack1" => label("攻击 1", "Attack 1"),
        "attack2" => label("攻击 2", "Attack 2"),
        "attack3" => label("攻击 3", "Attack 3"),
        "attack4" => label("攻击 4", "Attack 4"),
        "sit" => label("蹲伏", "Crouch"),
        "damage1" => label("受击 1", "Hit 1"),
        "damage2" => label("受击 2", "Hit 2"),
        "down" => label("倒地", "Down"),
        "jump" => label("跳跃", "Jump"),
        "jumpattack" => label("跳跃攻击", "Jump attack"),
        "getitem" => label("拾取", "Pick up"),
        "buff" => label("施放", "Cast"),
        "rest" => label("休息", "Rest"),
        other => other.into(),
    }
}
fn render_image(width: u32, height: u32, mut rgba: Vec<u8>) -> Result<Arc<RenderImage>, String> {
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    let pixels =
        image::RgbaImage::from_raw(width, height, rgba).ok_or("Invalid RGBA dimensions")?;
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

mod loader;
