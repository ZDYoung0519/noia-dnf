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
    sync::Arc,
};

mod icons;
mod playback;

pub struct OpenSettings;
impl EventEmitter<OpenSettings> for WardrobeView {}
#[derive(Clone, Serialize, Deserialize)]
struct Preset {
    name: String,
    outfit: Outfit,
}
struct Frames {
    images: Vec<Arc<RenderImage>>,
    durations: Vec<u32>,
    width: u32,
    height: u32,
    anchor: [f32; 2],
}
pub struct WardrobeView {
    active: bool,
    path: Option<PathBuf>,
    resources: Option<Arc<DnfResources>>,
    generation: u64,
    catalog_generation: u64,
    tick_generation: u64,
    loading: bool,
    status: String,
    last_good: Option<(Outfit, String)>,
    outfit: Outfit,
    action: String,
    frames: Option<Frames>,
    frame: usize,
    playing: bool,
    speed: f32,
    zoom: f32,
    slot: Option<AvatarSlot>,
    page: usize,
    total: usize,
    items: Vec<Item>,
    icons: HashMap<ItemId, icons::ItemIcon>,
    icon_errors: HashMap<ItemId, String>,
    search: Entity<InputState>,
    preset_name: Entity<InputState>,
    presets: Vec<Preset>,
    builtins: Vec<Preset>,
    preset_error: Option<String>,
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
impl WardrobeView {
    #[cfg(test)]
    pub(crate) fn test_gunner_attack(&mut self, cx: &mut Context<Self>) {
        self.outfit = Outfit::defaults(CharacterId::Gunner);
        self.action = "attack".into();
        self.rebuild(cx);
        self.load_catalog(cx);
    }
    #[cfg(test)]
    pub(crate) fn test_animation_frame(&self) -> Option<(usize, usize)> {
        (!self.loading)
            .then(|| self.frames.as_ref().map(|f| (self.frame, f.images.len())))
            .flatten()
    }
    #[cfg(test)]
    pub(crate) fn preview_test_result(&self) -> Option<Result<usize, String>> {
        if self.loading {
            return None;
        }
        for id in AvatarSlot::ALL
            .into_iter()
            .filter_map(|slot| self.equipped(slot))
            .chain(self.outfit.weapon)
        {
            if let Some(error) = self.icon_errors.get(&id) {
                return Some(Err(error.clone()));
            }
            if !self.icons.contains_key(&id) {
                return None;
            }
        }
        Some(
            self.frames
                .as_ref()
                .map(|frames| frames.images.len())
                .ok_or_else(|| self.status.clone()),
        )
    }
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(label("名称 / ID", "Name / ID")));
        let preset_name =
            cx.new(|cx| InputState::new(window, cx).placeholder(label("套装名称", "Outfit name")));
        let saved = crate::settings::path("wardrobe-presets.json")
            .and_then(|p| crate::settings::read_or_create(&p, Vec::<Preset>::new()));
        let (presets, preset_error) = match saved {
            Ok(p) => (p, None),
            Err(e) => (vec![], Some(e.to_string())),
        };
        Self {
            active: false,
            path: None,
            resources: None,
            generation: 0,
            catalog_generation: 0,
            tick_generation: 0,
            loading: false,
            status: String::new(),
            last_good: None,
            outfit: Outfit::defaults(CharacterId::Swordman),
            action: "stay".into(),
            frames: None,
            frame: 0,
            playing: false,
            speed: 1.,
            zoom: 2.,
            slot: Some(AvatarSlot::Coat),
            page: 0,
            total: 0,
            items: vec![],
            icons: HashMap::new(),
            icon_errors: HashMap::new(),
            search,
            preset_name,
            presets,
            builtins: serde_json::from_str(include_str!("wardrobe/presets.json"))
                .unwrap_or_default(),
            preset_error,
        }
    }
    pub fn activate(
        &mut self,
        settings: crate::client_settings::ClientSettings,
        cx: &mut Context<Self>,
    ) {
        self.active = true;
        if self.path == settings.client_path && self.resources.is_some() {
            cx.notify();
            return;
        }
        self.path = settings.client_path;
        self.generation += 1;
        self.catalog_generation += 1;
        self.tick_generation += 1;
        self.resources = None;
        self.frames = None;
        self.last_good = None;
        self.items.clear();
        self.icons.clear();
        self.icon_errors.clear();
        self.playing = false;
        self.loading = false;
        let Some(path) = self.path.clone() else {
            self.status = label(
                "请先在设置中选择客户端目录。",
                "Select the client directory in Settings first.",
            );
            cx.notify();
            return;
        };
        self.loading = true;
        self.status = label("正在读取客户端资源…", "Reading client resources…");
        let generation = self.generation;
        let task = cx.background_executor().spawn(async move {
            DnfResources::open(path)
                .map(Arc::new)
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                if generation != this.generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(r) => {
                        this.resources = Some(r);
                        this.outfit = Outfit::defaults(CharacterId::Swordman);
                        this.action = "stay".into();
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    }
                    Err(e) => {
                        this.status = e;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub fn deactivate(&mut self, cx: &mut Context<Self>) {
        self.active = false;
        self.playing = false;
        self.tick_generation += 1;
        cx.notify();
    }
    fn timer(&mut self, cx: &mut Context<Self>) {
        self.tick_generation += 1;
        let generation = self.tick_generation;
        cx.spawn(async move |view, cx| {
            loop {
                let delay = view
                    .update(cx, |this, _| {
                        if !this.active || !this.playing || generation != this.tick_generation {
                            return None;
                        }
                        this.frames
                            .as_ref()
                            .and_then(|f| f.durations.get(this.frame))
                            .map(|d| playback::frame_delay(*d, this.speed))
                    })
                    .ok()
                    .flatten();
                let Some(delay) = delay else {
                    break;
                };
                cx.background_executor().timer(delay).await;
                let keep = view
                    .update(cx, |this, cx| {
                        if !this.active || !this.playing || generation != this.tick_generation {
                            return false;
                        }
                        if let Some(f) = &this.frames {
                            this.frame = (this.frame + 1) % f.images.len();
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        let outfit = self.outfit.clone();
        let action = self.action.clone();
        let transition = self.character_transition();
        self.loading = true;
        if transition {
            self.tick_generation += 1;
            self.playing = false;
            self.status = label("正在加载职业…", "Loading character…");
        }
        let task = cx.background_executor().spawn(async move {
            let animation = resources
                .prepare_preview(&outfit, &action)
                .map_err(|e| e.to_string())?;
            let rendered = resources
                .render_animation(&animation)
                .map_err(|e| e.to_string())?;
            // Use the base body's idle foot position, not the outfit's image bounds.
            let mut reference_outfit = Outfit::defaults(outfit.character);
            for slot in AvatarSlot::ALL {
                if slot != AvatarSlot::Skin {
                    reference_outfit.set(slot, SlotSelection::Empty);
                }
            }
            let reference = resources
                .prepare_preview(&reference_outfit, "stay")
                .map_err(|e| e.to_string())?;
            let body = reference
                .frames
                .first()
                .and_then(|frame| frame.commands.iter().find(|c| c.layer == "skin"))
                .ok_or("Missing character body anchor")?;
            let [x, y, width, height] = body.destination;
            let anchor = [
                rendered.origin[0] + x + width / 2.,
                rendered.origin[1] + y + height,
            ];
            let mut images = vec![];
            let mut durations = vec![];
            for f in rendered.frames {
                durations.push(f.duration_ms);
                images.push(render_image(rendered.width, rendered.height, f.rgba)?);
            }
            Ok::<_, String>(Frames {
                images,
                durations,
                width: rendered.width,
                height: rendered.height,
                anchor,
            })
        });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |this, cx| {
                if generation != this.generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(frames) => {
                        let same_action =
                            this.last_good.as_ref().is_some_and(|(outfit, action)| {
                                outfit.character == this.outfit.character && action == &this.action
                            });
                        this.frame = if same_action {
                            this.frame % frames.images.len()
                        } else {
                            0
                        };
                        this.last_good = Some((this.outfit.clone(), this.action.clone()));
                        this.frames = Some(frames);
                        if transition {
                            this.playing = this.active;
                        }
                        this.status = label(
                            "已加载，请检验预览效果。",
                            "Loaded. Preview ready for inspection.",
                        );
                        this.timer(cx);
                    }
                    Err(e) => {
                        if let Some((outfit, action)) = this.last_good.clone() {
                            this.outfit = outfit;
                            this.action = action;
                            this.status = format!(
                                "{} {e}",
                                label(
                                    "加载失败，已恢复上一组合：",
                                    "Load failed; previous outfit restored:"
                                )
                            );
                            this.load_catalog(cx);
                        } else {
                            this.frames = None;
                            this.status = e;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn load_catalog(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        self.catalog_generation += 1;
        let generation = self.catalog_generation;
        let search = self.search.read(cx).value().to_string();
        let query = ItemQuery {
            character: Some(self.outfit.character),
            slot: self.slot,
            weapons: Some(self.slot.is_none()),
            search: Some(search),
        };
        let all = resources.query_items(&query);
        self.total = all.len();
        if self.page * 30 >= self.total {
            self.page = 0;
        }
        self.items = all
            .into_iter()
            .skip(self.page * 30)
            .take(30)
            .cloned()
            .collect();
        let mut needed = HashSet::new();
        let ids = self
            .outfit
            .weapon
            .into_iter()
            .chain(
                AvatarSlot::ALL
                    .into_iter()
                    .filter_map(|slot| self.equipped(slot)),
            )
            .chain(self.items.iter().map(|item| item.id))
            .filter(|id| needed.insert(*id))
            .collect::<Vec<_>>();
        self.icons.retain(|id, _| needed.contains(id));
        self.icon_errors.retain(|id, _| needed.contains(id));
        let ids = ids
            .into_iter()
            .filter(|id| !self.icons.contains_key(id) && !self.icon_errors.contains_key(id))
            .collect::<Vec<_>>();
        let character = self.outfit.character;
        cx.spawn(async move |view, cx| {
            // Publish each equipped icon first, without waiting for the catalog.
            for id in ids {
                if !view
                    .update(cx, |this, _| this.catalog_generation == generation)
                    .unwrap_or(false)
                {
                    break;
                }
                let resources = resources.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { icons::load(&resources, character, id) })
                    .await;
                let current = view
                    .update(cx, |this, cx| {
                        if this.catalog_generation != generation {
                            return false;
                        }
                        match result {
                            Ok(icon) => {
                                this.icons.insert(id, icon);
                            }
                            Err(error) => {
                                this.icon_errors.insert(id, error);
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !current {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    fn equipped(&self, slot: AvatarSlot) -> Option<ItemId> {
        match self
            .outfit
            .slots
            .get(&slot)
            .copied()
            .unwrap_or(SlotSelection::Default)
        {
            SlotSelection::Empty => None,
            SlotSelection::Item(i) => Some(i),
            SlotSelection::Default => self
                .resources
                .as_ref()?
                .characters()
                .iter()
                .find(|c| c.id == self.outfit.character)?
                .base_items
                .get(&slot)
                .copied(),
        }
    }
    fn character_transition(&self) -> bool {
        self.frames.is_none()
            || self
                .last_good
                .as_ref()
                .is_none_or(|(outfit, _)| outfit.character != self.outfit.character)
    }
    fn wear(&mut self, item: Item, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        if item.weapon {
            self.outfit.set_weapon(Some(item.id));
        } else if let Some(slot) = item.slot {
            self.outfit.set(slot, SlotSelection::Item(item.id));
        }
        self.rebuild(cx);
        self.load_catalog(cx);
    }
    fn save_preset(&mut self, cx: &mut Context<Self>) {
        if self.loading || self.frames.is_none() {
            return;
        }
        let name = self.preset_name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            self.status = label("请填写套装名称。", "Enter an outfit name.");
            cx.notify();
            return;
        }
        let mut next = self.presets.clone();
        next.push(Preset {
            name,
            outfit: self.outfit.clone(),
        });
        match crate::settings::path("wardrobe-presets.json")
            .and_then(|p| crate::settings::save(&p, &next))
        {
            Ok(()) => {
                self.presets = next;
                self.status = label("套装已保存到本地。", "Outfit saved locally.");
            }
            Err(e) => self.status = e.to_string(),
        }
        cx.notify();
    }
}
impl WardrobeView {
    // Separate builder lifetimes to fit the Windows 1 MiB main-thread stack.
    #[inline(never)]
    fn render_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let classes = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(CharacterId::ALL.into_iter().map(|c| {
                Button::new(format!("class-{}", c.key()))
                    .small()
                    .label(character_name(c))
                    .toggled(self.outfit.character == c)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.outfit = Outfit::defaults(c);
                        this.action = "stay".into();
                        this.page = 0;
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    }))
            }));
        let raw_actions = self
            .resources
            .as_ref()
            .unwrap()
            .characters()
            .iter()
            .find(|c| c.id == self.outfit.character)
            .unwrap()
            .actions
            .clone();
        let mut actions = Vec::new();
        let mut groups = HashSet::new();
        for action in &raw_actions {
            let group = ["attack", "damage"].into_iter().find(|prefix| {
                action
                    .id
                    .strip_prefix(prefix)
                    .is_some_and(|suffix| suffix.parse::<u32>().is_ok())
            });
            if let Some(group) = group {
                if !groups.insert(group) {
                    continue;
                }
                let members = raw_actions
                    .iter()
                    .filter(|action| {
                        action
                            .id
                            .strip_prefix(group)
                            .is_some_and(|suffix| suffix.parse::<u32>().is_ok())
                    })
                    .collect::<Vec<_>>();
                let mut merged = action.clone();
                merged.id = group.into();
                merged.unsupported = members.iter().find_map(|action| action.unsupported.clone());
                merged.frame_count = members.iter().try_fold(0, |count, action| {
                    action.frame_count.map(|frames| count + frames)
                });
                actions.push(merged);
            } else {
                actions.push(action.clone());
            }
        }
        let actions = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(actions.into_iter().map(|a| {
                let action = a.id.clone();
                Button::new(format!("action-{}", a.id))
                    .xsmall()
                    .label(action_name(&a.id))
                    .toggled(self.action == action)
                    .disabled(busy || a.unsupported.is_some())
                    .tooltip(a.unsupported.unwrap_or_default())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.action = action.clone();
                        this.rebuild(cx);
                    }))
            }));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(classes)
            .child(actions)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.status.clone()),
            )
            .into_any_element()
    }
    #[inline(never)]
    fn render_equipment_cell(
        &self,
        slot: Option<AvatarSlot>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = slot
            .and_then(|slot| self.equipped(slot))
            .or_else(|| slot.is_none().then_some(self.outfit.weapon).flatten());
        let part = slot
            .map(slot_name)
            .unwrap_or_else(|| label("武器", "Weapon"));
        let name = id
            .map(|id| {
                self.resources
                    .as_ref()
                    .and_then(|r| r.item(id))
                    .and_then(|item| item.name.clone())
                    .unwrap_or_else(|| id.0.to_string())
            })
            .unwrap_or_else(|| label("未穿戴", "Empty"));
        let icon = id.and_then(|id| self.icons.get(&id));
        let mut tip = format!("{part} · {name}");
        if icon.is_some_and(|icon| icon.thumbnail) {
            tip.push_str(&label("\n外观缩略图", "\nAppearance thumbnail"));
        }
        if let Some(id) = id
            && icon.is_none()
        {
            tip.push_str(&if self.icon_errors.contains_key(&id) {
                label("\n图标不可用", "\nIcon unavailable")
            } else {
                label("\n图标加载中…", "\nLoading icon…")
            });
        }
        let content = match icon {
            Some(icon) => img(icon.image.clone()).size(px(28.)).into_any_element(),
            None if id.is_none() || id.is_some_and(|id| self.icon_errors.contains_key(&id)) => {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(part.clone())
                    .into_any_element()
            }
            None => Icon::default()
                .path(
                    if id.is_some_and(|id| !self.icon_errors.contains_key(&id)) {
                        "icons/lucide/loader-circle.svg"
                    } else {
                        "icons/lucide/circle-dashed.svg"
                    },
                )
                .size_4()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
        };
        Button::new(format!(
            "equipped-{}",
            slot.map(|s| s.folder()).unwrap_or("weapon")
        ))
        .accessibility_label(format!("{part} · {name}"))
        .w(px(42.))
        .h(px(42.))
        .p_0()
        .toggled(self.slot == slot)
        .tooltip(tip)
        .child(content)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.slot = slot;
            this.page = 0;
            this.load_catalog(cx);
        }))
        .into_any_element()
    }

    #[inline(never)]
    fn render_equipment_grid(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = [
            [AvatarSlot::Hat, AvatarSlot::Hair, AvatarSlot::Face],
            [AvatarSlot::Chest, AvatarSlot::Coat, AvatarSlot::Skin],
            [AvatarSlot::Waist, AvatarSlot::Pants, AvatarSlot::Shoes],
        ];
        let mut grid = div().flex().flex_col().gap_2();
        for (index, row) in rows.into_iter().enumerate() {
            let extra = match index {
                0 => self.render_equipment_cell(None, cx),
                1 => Button::new("aura-placeholder")
                    .accessibility_label(label("光环 · 暂未接入", "Aura · Not available yet"))
                    .w(px(42.))
                    .h(px(42.))
                    .p_0()
                    .tooltip(label("光环 · 暂未接入", "Aura · Not available yet"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label("光环", "Aura")),
                    )
                    .into_any_element(),
                _ => div().size(px(42.)).flex_shrink_0().into_any_element(),
            };
            grid = grid.child(
                div().flex().gap_2().child(extra).children(
                    row.into_iter()
                        .map(|slot| self.render_equipment_cell(Some(slot), cx)),
                ),
            );
        }
        grid.into_any_element()
    }

    #[inline(never)]
    fn render_slots(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut slots = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(208.))
            .flex_shrink_0()
            .child(self.render_equipment_grid(cx));
        slots = slots
            .child(
                Button::new("restore-outfit")
                    .label(label("恢复基础装扮", "Restore defaults"))
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let weapon = this.outfit.weapon;
                        this.outfit = Outfit::defaults(this.outfit.character);
                        this.outfit.weapon = weapon;
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    })),
            )
            .child(Input::new(&self.preset_name))
            .child(
                Button::new("save-outfit")
                    .label(label("保存当前套装", "Save outfit"))
                    .disabled(busy || self.preset_error.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.save_preset(cx))),
            );
        slots = slots.child(div().text_xs().child(label(
            "套装预设（按名称整理）",
            "Preset outfits (grouped by name)",
        )));
        for (i, preset) in self
            .builtins
            .iter()
            .enumerate()
            .filter(|(_, p)| p.outfit.character == self.outfit.character)
        {
            let outfit = preset.outfit.clone();
            slots = slots.child(
                Button::new(format!("builtin-{i}"))
                    .small()
                    .label(preset.name.clone())
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let weapon = this.outfit.weapon;
                        this.outfit = outfit.clone();
                        this.outfit.weapon = weapon;
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    })),
            );
        }
        slots = slots.child(
            div()
                .text_xs()
                .child(label("我的本地套装", "My local outfits")),
        );
        for (i, preset) in self
            .presets
            .iter()
            .enumerate()
            .filter(|(_, p)| p.outfit.character == self.outfit.character)
        {
            let outfit = preset.outfit.clone();
            slots = slots.child(
                div()
                    .flex()
                    .gap_1()
                    .child(
                        Button::new(format!("preset-{i}"))
                            .small()
                            .label(preset.name.clone())
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.outfit = outfit.clone();
                                this.rebuild(cx);
                                this.load_catalog(cx);
                            })),
                    )
                    .child(
                        Button::new(format!("delete-preset-{i}"))
                            .small()
                            .label("×")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let mut next = this.presets.clone();
                                next.remove(i);
                                match crate::settings::path("wardrobe-presets.json")
                                    .and_then(|p| crate::settings::save(&p, &next))
                                {
                                    Ok(()) => this.presets = next,
                                    Err(e) => this.status = e.to_string(),
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        if let Some(e) = &self.preset_error {
            slots = slots.child(div().text_xs().child(e.clone()));
        }
        slots.into_any_element()
    }
    #[inline(never)]
    fn render_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut stage = div().flex().flex_col().flex_1().min_w_0().gap_2();
        let mut canvas = div()
            .relative()
            .flex_1()
            .min_h(px(220.))
            .overflow_hidden()
            .bg(rgb(0x19212c))
            .rounded_md();
        if let Some(f) = &self.frames
            && let Some(image) = f.images.get(self.frame)
        {
            canvas = canvas.child(
                div()
                    .absolute()
                    .left(relative(0.5))
                    .top(relative(0.65))
                    .child(
                        img(image.clone())
                            .absolute()
                            .left(px(-f.anchor[0] * self.zoom))
                            .top(px(-f.anchor[1] * self.zoom))
                            .w(px(f.width as f32 * self.zoom))
                            .h(px(f.height as f32 * self.zoom)),
                    ),
            );
        }
        stage = stage.child(canvas).child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    Button::new("previous-frame")
                        .label("◀")
                        .disabled(busy || self.frames.is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = false;
                            this.tick_generation += 1;
                            if let Some(f) = &this.frames {
                                this.frame = (this.frame + f.images.len() - 1) % f.images.len();
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("play-animation")
                        .label(if self.playing {
                            label("暂停", "Pause")
                        } else {
                            label("播放", "Play")
                        })
                        .disabled(busy || self.frames.is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = !this.playing;
                            this.timer(cx);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("next-frame")
                        .label("▶")
                        .disabled(busy || self.frames.is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = false;
                            this.tick_generation += 1;
                            if let Some(f) = &this.frames {
                                this.frame = (this.frame + 1) % f.images.len();
                            }
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("animation-speed")
                        .label(format!("{}×", self.speed))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.speed = if this.speed == 0.5 {
                                1.
                            } else if this.speed == 1. {
                                2.
                            } else {
                                0.5
                            };
                            this.timer(cx);
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("animation-zoom")
                        .label(format!("{} {}×", label("缩放", "Zoom"), self.zoom))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.zoom = if this.zoom >= 3. { 1. } else { this.zoom + 1. };
                            cx.notify();
                        })),
                )
                .child(div().text_xs().child(format!(
                    "{} / {}",
                    self.frame + 1,
                    self.frames.as_ref().map_or(0, |f| f.images.len())
                ))),
        );
        stage.into_any_element()
    }
    #[inline(never)]
    fn render_catalog(&self, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.loading && self.character_transition();
        let mut catalog = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(270.))
            .flex_shrink_0()
            .child(
                div().font_weight(FontWeight::SEMIBOLD).child(
                    self.slot
                        .map(slot_name)
                        .unwrap_or_else(|| label("武器", "Weapon")),
                ),
            )
            .child(Input::new(&self.search))
            .child(
                Button::new("search-items")
                    .label(label("搜索", "Search"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = 0;
                        this.load_catalog(cx);
                    })),
            )
            .child(
                Button::new("clear-slot")
                    .label(label("卸下当前部位", "Unequip slot"))
                    .disabled(busy || self.slot == Some(AvatarSlot::Skin))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.slot {
                            this.outfit.set(s, SlotSelection::Empty);
                        } else {
                            this.outfit.set_weapon(None);
                        }
                        this.rebuild(cx);
                        this.load_catalog(cx);
                    })),
            );
        let grid = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(self.items.iter().cloned().map(|item| {
                let icon = self.icons.get(&item.id);
                let selected = if item.weapon {
                    self.outfit.weapon == Some(item.id)
                } else {
                    item.slot.and_then(|s| self.equipped(s)) == Some(item.id)
                };
                let title = item.name.clone().unwrap_or_else(|| item.id.0.to_string());
                let mut tip = format!("{title}\nID: {}", item.id.0);
                if icon.is_some_and(|icon| icon.thumbnail) {
                    tip.push_str(&label("\n外观缩略图", "\nAppearance thumbnail"));
                }
                if let Some(error) = self.icon_errors.get(&item.id) {
                    tip.push_str(&format!(
                        "\n{}: {error}",
                        label("图标不可用", "Icon unavailable")
                    ));
                }
                let content = match icon {
                    Some(icon) => img(icon.image.clone()).size(px(28.)).into_any_element(),
                    None => Icon::default()
                        .path(if self.icon_errors.contains_key(&item.id) {
                            "icons/lucide/circle-dashed.svg"
                        } else {
                            "icons/lucide/loader-circle.svg"
                        })
                        .size_4()
                        .text_color(cx.theme().muted_foreground)
                        .into_any_element(),
                };
                Button::new(format!("item-{}", item.id.0))
                    .accessibility_label(format!("{title} · {}", item.id.0))
                    .w(px(42.))
                    .h(px(42.))
                    .p_0()
                    .flex_shrink_0()
                    .toggled(selected)
                    .disabled(busy)
                    .tooltip(tip)
                    .child(content)
                    .on_click(cx.listener(move |this, _, _, cx| this.wear(item.clone(), cx)))
                    .into_any_element()
            }));
        let list = div()
            .id("wardrobe-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(grid);
        catalog = catalog.child(list).child(
            div()
                .flex()
                .gap_2()
                .child(
                    Button::new("items-prev")
                        .small()
                        .label("◀")
                        .disabled(self.page == 0)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page = this.page.saturating_sub(1);
                            this.load_catalog(cx);
                        })),
                )
                .child(div().text_xs().child(format!(
                    "{} / {}",
                    self.page + 1,
                    self.total.div_ceil(30).max(1)
                )))
                .child(
                    Button::new("items-next")
                        .small()
                        .label("▶")
                        .disabled((self.page + 1) * 30 >= self.total)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.page += 1;
                            this.load_catalog(cx);
                        })),
                ),
        );
        catalog.into_any_element()
    }
}
impl Render for WardrobeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div().flex().flex_col().size_full().min_h_0().gap_3().p_4();
        if self.resources.is_none() {
            return body
                .child(div().child(self.status.clone()))
                .child(
                    Button::new("wardrobe-settings")
                        .label(label("前往设置", "Open Settings"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenSettings))),
                )
                .child(
                    Button::new("wardrobe-retry")
                        .label(label("重试读取", "Retry"))
                        .disabled(self.loading || self.path.is_none())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.activate(
                                crate::client_settings::ClientSettings {
                                    client_path: this.path.clone(),
                                },
                                cx,
                            )
                        })),
                )
                .into_any_element();
        }
        body = body.child(self.render_controls(cx));
        body.child(
            div()
                .id("wardrobe-layout-scroll")
                .flex_1()
                .min_h_0()
                .overflow_x_scroll()
                .child(
                    div()
                        .flex()
                        .h_full()
                        .min_w(px(850.))
                        .gap_3()
                        .child(
                            div()
                                .id("wardrobe-slots")
                                .overflow_y_scroll()
                                .child(self.render_slots(cx)),
                        )
                        .child(self.render_stage(cx))
                        .child(self.render_catalog(cx)),
                ),
        )
        .into_any_element()
    }
}
