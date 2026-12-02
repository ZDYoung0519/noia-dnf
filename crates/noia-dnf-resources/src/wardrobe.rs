use crate::{Error, Result, archive::ResourceArchive, binary::Reader};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CharacterId {
    Swordman,
    Fighter,
    Gunner,
    Mage,
    Priest,
    AtGunner,
}
impl CharacterId {
    pub const ALL: [Self; 6] = [
        Self::Swordman,
        Self::Fighter,
        Self::Gunner,
        Self::Mage,
        Self::Priest,
        Self::AtGunner,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Swordman => "swordman",
            Self::Fighter => "fighter",
            Self::Gunner => "gunner",
            Self::Mage => "mage",
            Self::Priest => "priest",
            Self::AtGunner => "atgunner",
        }
    }
    fn job(self) -> i32 {
        match self {
            Self::Swordman => 0,
            Self::Fighter => 1,
            Self::Gunner => 2,
            Self::Mage => 3,
            Self::Priest => 4,
            Self::AtGunner => 5,
        }
    }
    fn folder(self) -> &'static str {
        if self == Self::AtGunner {
            "gunner"
        } else {
            self.key()
        }
    }
    fn equip_dir(self) -> String {
        format!(
            "script/equipment/character/{}/{}/",
            self.folder(),
            if self == Self::AtGunner {
                "at_avatar"
            } else {
                "avatar"
            }
        )
    }
    fn weapon_dir(self) -> String {
        format!("script/equipment/character/{}/weapon/", self.folder())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AvatarSlot {
    Hat,
    Hair,
    Face,
    Chest,
    Coat,
    Waist,
    Pants,
    Shoes,
    Skin,
}
impl AvatarSlot {
    pub const ALL: [Self; 9] = [
        Self::Hat,
        Self::Hair,
        Self::Face,
        Self::Chest,
        Self::Coat,
        Self::Waist,
        Self::Pants,
        Self::Shoes,
        Self::Skin,
    ];
    pub fn folder(self) -> &'static str {
        match self {
            Self::Hat => "cap",
            Self::Hair => "hair",
            Self::Face => "face",
            Self::Chest => "neck",
            Self::Coat => "coat",
            Self::Waist => "belt",
            Self::Pants => "pants",
            Self::Shoes => "shoes",
            Self::Skin => "skin",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|x| x.folder() == s)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub path: String,
    pub name: Option<String>,
    pub icon: Option<String>,
    /// Characters with an appearance group in this client family (not gameplay equip rules).
    pub supported_characters: Vec<CharacterId>,
    pub slot: Option<AvatarSlot>,
    pub weapon: bool,
}
impl Item {
    /// Client weapon category directory, independent of localized item names.
    pub fn weapon_type(&self) -> Option<&str> {
        self.weapon.then_some(())?;
        let (_, rest) = self.path.split_once("/weapon/")?;
        let (category, _) = rest.split_once('/')?;
        (!category.is_empty()).then_some(category)
    }
}
/// An original client icon, including the equipment record that supplies its address.
/// `source_item` can differ for a basic outfit whose own icon field is empty.
#[derive(Debug, Clone, Serialize)]
pub struct IconReference {
    pub address: String,
    pub source_item: ItemId,
}
#[derive(Debug, Default)]
pub struct ItemQuery {
    pub character: Option<CharacterId>,
    pub slot: Option<AvatarSlot>,
    pub weapons: Option<bool>,
    pub search: Option<String>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum SlotSelection {
    Default,
    Empty,
    Item(ItemId),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outfit {
    pub character: CharacterId,
    pub slots: BTreeMap<AvatarSlot, SlotSelection>,
    pub weapon: Option<ItemId>,
}
impl Outfit {
    pub fn defaults(character: CharacterId) -> Self {
        Self {
            character,
            slots: BTreeMap::new(),
            weapon: None,
        }
    }
    pub fn set(&mut self, slot: AvatarSlot, value: SlotSelection) {
        self.slots.insert(slot, value);
    }
    pub fn set_weapon(&mut self, weapon: Option<ItemId>) {
        self.weapon = weapon;
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct ActionInfo {
    pub id: String,
    pub source: String,
    pub frame_count: Option<usize>,
    pub unsupported: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Character {
    pub id: CharacterId,
    pub name: String,
    pub actions: Vec<ActionInfo>,
    pub base_items: BTreeMap<AvatarSlot, ItemId>,
    pub default_policy: String,
    folder: String,
    prefix: String,
    body: String,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Additive,
}
#[derive(Debug, Clone, Serialize)]
pub struct AppearanceLayer {
    pub id: String,
    pub item: Option<ItemId>,
    pub atlas: String,
    pub raw_priority: Option<i32>,
    pub order: i32,
    pub blend: BlendMode,
    pub opacity: u8,
    pub source: String,
    pub source_offset: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct DrawCommand {
    pub layer: String,
    pub item: Option<ItemId>,
    pub texture: String,
    pub atlas: String,
    pub atlas_frame: i32,
    pub linked_frame: Option<i32>,
    pub source_rect: [f32; 4],
    pub destination: [f32; 4],
    pub order: i32,
    pub blend: BlendMode,
    pub opacity: u8,
}
#[derive(Debug, Clone, Serialize)]
pub struct AnimationFrame {
    pub atlas_frame: i32,
    pub duration_ms: u32,
    pub commands: Vec<DrawCommand>,
}
#[derive(Debug, Clone, Serialize)]
pub struct PreparedAnimation {
    pub character: CharacterId,
    pub action: String,
    pub source: String,
    pub frames: Vec<AnimationFrame>,
    pub layers: Vec<AppearanceLayer>,
    pub diagnostics: Vec<String>,
}
impl PreparedAnimation {
    pub fn frame(&self, index: usize) -> Option<&AnimationFrame> {
        self.frames.get(index)
    }
}
#[derive(Clone)]
struct Spec {
    folder: String,
    pattern: String,
    prefix: bool,
    blend: BlendMode,
    opacity: u8,
}
#[derive(Debug, Clone)]
enum Token {
    Section(String),
    String(String),
    Number(f64),
}
impl Token {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Section(s) | Self::String(s) => Some(s),
            _ => None,
        }
    }
    fn number(&self) -> Option<f64> {
        if let Self::Number(n) = self {
            Some(*n)
        } else {
            None
        }
    }
}
fn tokens(data: &[u8]) -> Result<Vec<Token>> {
    let mut r = Reader::new(data);
    let n = r.u32()? as usize;
    if n > 1_000_000 {
        return Err(Error::invalid("token count"));
    }
    let mut out = Vec::new();
    for _ in 0..n {
        out.push(match r.i32()? {
            0 => Token::Section(r.str7()?),
            1 => Token::String(r.str7()?),
            2 => Token::Number(r.f64()?),
            _ => return Err(Error::unsupported("script token type")),
        });
    }
    r.finish()?;
    Ok(out)
}
fn text_at(t: &[Token], i: usize) -> Result<&str> {
    t.get(i)
        .and_then(Token::text)
        .ok_or_else(|| Error::invalid("expected string token"))
}
fn marker(t: &[Token], s: &str) -> Result<usize> {
    t.iter()
        .position(|t| t.text() == Some(s))
        .ok_or_else(|| Error::missing(s))
}
fn int_at(b: &[u8], p: usize) -> Result<i32> {
    let mut r = Reader::new(b);
    r.seek(p)?;
    r.i32()
}
fn text_reference(b: &[u8], prefix: &str) -> Option<String> {
    let p = b
        .windows(prefix.len())
        .position(|w| w == prefix.as_bytes())?
        + prefix.len();
    let n = b[p..].iter().position(|&v| v == b'>')?;
    String::from_utf8(b[p..p + n].to_vec()).ok()
}
fn icon_address(b: &[u8]) -> Option<String> {
    let prefix = b"sprite/item/";
    let p = b.windows(prefix.len()).position(|w| w == prefix)?;
    let n = b[p..]
        .iter()
        .take_while(|&&v| v.is_ascii_alphanumeric() || b"_./()-".contains(&v))
        .count();
    let mut s = String::from_utf8(b[p..p + n].to_vec()).ok()?;
    s.push_str(".png");
    Some(s)
}
#[derive(Clone)]
struct Pose {
    index: i32,
    duration: u32,
    x: i16,
    y: i16,
}
// Visual frame profile plus variable-length, nonvisual sound/tag payloads.
fn parse_pose_at(
    b: &[u8],
    start: usize,
    end: usize,
    sound: bool,
    additional: bool,
) -> Result<Pose> {
    let mut r = Reader::new(b);
    r.seek(start)?;
    let x = r.i16()?;
    let y = r.i16()?;
    let duration = r.u16()? as u32;
    r.skip(47)?;
    let extra = r.u8()?;
    if extra > 1 || (extra == 1) != additional {
        return Err(Error::unsupported("ANI additional-tag layout"));
    }
    if extra == 1 {
        let count = r.u32()? as usize;
        if count > 64 {
            return Err(Error::invalid("ANI additional-tag count"));
        }
        r.skip(count * 4)?;
    }
    r.skip(7)?;
    let sounds = r.u32()?;
    if sounds > 64 || (sounds != 0) != sound {
        return Err(Error::unsupported("ANI sound layout"));
    }
    for _ in 0..sounds {
        r.str7()?;
        r.skip(2)?;
    }
    r.skip(13)?;
    let image = r.u16()?;
    let index = r.u16()? as i32;
    if r.position() != end
        || image != 0
        || duration == 0
        || i32::from(x).abs() > 2000
        || i32::from(y).abs() > 2000
    {
        return Err(Error::unsupported("ANI frame outside validated profile"));
    }
    Ok(Pose {
        index,
        duration,
        x,
        y,
    })
}
fn parse_animation(b: &[u8]) -> Result<Vec<Pose>> {
    let declared = int_at(b, 31)?;
    if !(1..=10000).contains(&declared) {
        return Err(Error::invalid("ANI frame count"));
    }
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = b[cursor..].windows(7).position(|w| w == b"[IMAGE]") {
        let at = cursor + relative;
        let k = at
            .checked_sub(5)
            .ok_or_else(|| Error::invalid("ANI tag offset"))?;
        if k < cursor {
            return Err(Error::invalid("overlapping ANI tag table"));
        }
        let count = int_at(b, k)?;
        if !(3..=6).contains(&count) {
            return Err(Error::unsupported("ANI property count"));
        }
        let mut r = Reader::new(b);
        r.seek(k + 4)?;
        let mut tags = Vec::new();
        for _ in 0..count {
            tags.push(r.str7()?);
        }
        if tags[..3] != ["[IMAGE]", "[IMAGE POS]", "[DELAY]"]
            || tags[3..].iter().any(|tag| {
                !matches!(
                    tag.as_str(),
                    "[PLAY SOUND]" | "[ADDITIONAL TAG]" | "[SET FLAG]"
                )
            })
        {
            return Err(Error::unsupported(
                "ANI visual property/order not supported",
            ));
        }
        if tags.iter().collect::<HashSet<_>>().len() != tags.len() {
            return Err(Error::invalid("duplicate ANI property"));
        }
        let sound = tags.iter().any(|tag| tag == "[PLAY SOUND]");
        let additional = tags.iter().any(|tag| tag == "[ADDITIONAL TAG]");
        let pose = if !sound && !additional {
            parse_pose_at(
                b,
                k.checked_sub(82)
                    .ok_or_else(|| Error::invalid("ANI frame offset"))?,
                k,
                false,
                false,
            )?
        } else {
            // The fixed visual core follows the observed image-property marker;
            // parse its variable payloads and require an exact end at the tag table.
            let mut candidates = Vec::new();
            for (offset, marker) in b[cursor..k].windows(5).enumerate() {
                if marker == [1, 2, 0, 0, 0]
                    && let Ok(pose) = parse_pose_at(b, cursor + offset + 5, k, sound, additional)
                {
                    candidates.push(pose);
                }
            }
            if candidates.len() != 1 {
                return Err(Error::unsupported(
                    "ANI variable visual core is missing or ambiguous",
                ));
            }
            candidates.remove(0)
        };
        out.push(pose);
        cursor = r.position();
    }
    if out.len() != declared as usize {
        return Err(Error::invalid("ANI declared/decoded frame count mismatch"));
    }
    Ok(out)
}

pub struct Wardrobe {
    archive: Arc<ResourceArchive>,
    items: Vec<Item>,
    by_id: HashMap<ItemId, usize>,
    characters: Vec<Character>,
    specs: HashMap<String, Spec>,
    animations: HashMap<(CharacterId, String), Vec<Pose>>,
}
impl Wardrobe {
    pub fn open(archive: Arc<ResourceArchive>) -> Result<Self> {
        let loc = archive.read_key(-1169043118, 31)?;
        let loc = std::str::from_utf8(&loc)
            .map_err(|e| Error::invalid(format!("localization UTF-8: {e}")))?;
        let names: HashMap<&str, &str> = loc.lines().filter_map(|s| s.split_once('>')).collect();
        let dict = archive.read_key(1178362752, 25)?;
        let mut r = Reader::new(&dict);
        let count = r.u32()?;
        if count > 1_000_000 {
            return Err(Error::invalid("equipment count"));
        }
        let mut items = Vec::new();
        let mut by_id = HashMap::new();
        for _ in 0..count {
            let id = ItemId(r.u32()?);
            let path = r.str7()?;
            let data = archive.read_script(&path)?;
            let name = text_reference(&data, "<3::name_").and_then(|key| {
                names
                    .get(format!("name_{key}").as_str())
                    .map(|s| s.to_string())
            });
            let icon = icon_address(&data);
            let weapon = path.contains("/weapon/");
            let supported_characters = CharacterId::ALL
                .into_iter()
                .filter(|c| path.starts_with(&c.equip_dir()) || path.starts_with(&c.weapon_dir()))
                .collect();
            let slot = if weapon {
                None
            } else {
                path.rsplit('/').nth(1).and_then(AvatarSlot::parse)
            };
            if by_id.insert(id, items.len()).is_some() {
                return Err(Error::invalid("duplicate equipment ID"));
            }
            items.push(Item {
                id,
                path,
                name,
                icon,
                supported_characters,
                slot,
                weapon,
            });
        }
        if r.remaining() != 4 {
            return Err(Error::invalid("equipment dictionary trailer"));
        }
        r.skip(4)?;
        let details = tokens(&archive.read_key(933804608, 37)?)?;
        let mut specs = HashMap::new();
        let mut i = marker(&details, "[draw detail specification]")? + 1;
        while text_at(&details, i)? != "[/draw detail specification]" {
            let blend = match text_at(&details, i + 1)? {
                "NONE" => BlendMode::Normal,
                "LINEARDODGE" => BlendMode::Additive,
                _ => return Err(Error::unsupported("draw blend mode")),
            };
            let alpha = details
                .get(i + 2)
                .and_then(Token::number)
                .filter(|n| n.is_finite() && n.fract() == 0. && (0.0..=255.0).contains(n))
                .ok_or_else(|| Error::invalid("draw specification opacity"))?
                as u8;
            specs.insert(
                text_at(&details, i)?.to_owned(),
                Spec {
                    folder: text_at(&details, i + 3)?.to_owned(),
                    pattern: text_at(&details, i + 4)?.to_owned(),
                    prefix: details.get(i + 5).and_then(Token::number) == Some(1.0),
                    blend,
                    opacity: alpha,
                },
            );
            i += 7;
        }
        let mut characters = Vec::new();
        let mut animations = HashMap::new();
        for id in CharacterId::ALL {
            let job = if id == CharacterId::AtGunner {
                "at gunner"
            } else {
                id.key()
            };
            let d = marker(&details, &format!("[{job}]"))?;
            let folder = text_at(&details, d + 1)?.to_lowercase();
            let prefix = text_at(&details, d + 2)?.to_owned();
            let script_dir = format!("script/character/{}/", id.folder());
            let def = tokens(&archive.read_script(&format!("{script_dir}{}.chr", id.key()))?)?;
            let body = format!(
                "{}.img",
                text_at(&def, marker(&def, "[body image path]")? + 1)?
                    .replace("{0}", "0000")
                    .to_lowercase()
            );
            let mut actions = Vec::new();
            for action in [
                "stay",
                "move",
                "dash",
                "attack1",
                "attack2",
                "attack3",
                "attack4",
                "sit",
                "damage1",
                "damage2",
                "down",
                "jump",
                "jumpattack",
                "getitem",
                "buff",
                "rest",
            ] {
                let suffix = format!("/{action}.ani");
                if let Some(token) = def
                    .iter()
                    .filter_map(Token::text)
                    .find(|s| s.to_lowercase().ends_with(&suffix))
                {
                    let source = format!("{script_dir}{}", token.to_lowercase());
                    let parsed = archive
                        .read_script(&source)
                        .and_then(|b| parse_animation(&b));
                    let (frame_count, unsupported) = match parsed {
                        Ok(poses) => {
                            let n = poses.len();
                            animations.insert((id, action.into()), poses);
                            (Some(n), None)
                        }
                        Err(e) => (None, Some(e.to_string())),
                    };
                    actions.push(ActionInfo {
                        id: action.into(),
                        source,
                        frame_count,
                        unsupported,
                    });
                }
            }
            let base_items = items
                .iter()
                .filter(|e| {
                    e.path.starts_with(&id.equip_dir())
                        && (id != CharacterId::Mage
                            || matches!(
                                e.slot,
                                Some(
                                    AvatarSlot::Hair
                                        | AvatarSlot::Coat
                                        | AvatarSlot::Pants
                                        | AvatarSlot::Shoes
                                        | AvatarSlot::Skin
                                )
                            ))
                        && e.id.0 % 10000 == 0
                        && e.id.0 != 1000000000
                        && (e.name.as_deref().is_some_and(|s| s.contains("基础"))
                            || e.slot == Some(AvatarSlot::Skin))
                })
                .filter_map(|e| e.slot.map(|s| (s, e.id)))
                .collect();
            characters.push(Character{id,name:job.into(),actions,base_items,default_policy:"Preview defaults: named basic items and base skin; mage starts with hair, coat, pants, shoes and skin, without optional hat/face/chest/waist accessories; missing swordman cap is not substituted".into(),folder,prefix,body});
        }
        Ok(Self {
            archive,
            items,
            by_id,
            characters,
            specs,
            animations,
        })
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn characters(&self) -> &[Character] {
        &self.characters
    }
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.by_id.get(&id).map(|&i| &self.items[i])
    }
    pub fn icon_reference(&self, id: ItemId) -> Result<Option<IconReference>> {
        let item = self
            .item(id)
            .ok_or_else(|| Error::missing(format!("item {}", id.0)))?;
        if let Some(address) = &item.icon {
            return Ok(Some(IconReference {
                address: address.clone(),
                source_item: id,
            }));
        }
        // This client's core basic records (…0000) omit the icon. Their named
        // starter equivalents (…0001) carry it. Only apply this observed rule
        // to identified base items, matching character/slot and shared base art.
        let Some(
            slot @ (AvatarSlot::Hair
            | AvatarSlot::Coat
            | AvatarSlot::Pants
            | AvatarSlot::Shoes
            | AvatarSlot::Skin),
        ) = item.slot
        else {
            return Ok(None);
        };
        let Some(character) = self
            .characters
            .iter()
            .find(|c| c.id != CharacterId::AtGunner && c.base_items.get(&slot) == Some(&id))
        else {
            return Ok(None);
        };
        let Some(source) =
            id.0.checked_add(1)
                .and_then(|id| self.item(ItemId(id)))
                .filter(|source| {
                    source.slot == Some(slot) && source.supported_characters.contains(&character.id)
                })
        else {
            return Ok(None);
        };
        let Some(address) = &source.icon else {
            return Ok(None);
        };
        let basic = self.appearance(character.id, id)?;
        let equivalent = self.appearance(character.id, source.id)?;
        if !basic
            .iter()
            .any(|base| equivalent.iter().any(|other| base.atlas == other.atlas))
        {
            return Ok(None);
        }
        Ok(Some(IconReference {
            address: address.clone(),
            source_item: source.id,
        }))
    }
    pub fn query_items(&self, q: &ItemQuery) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|e| {
                q.character.is_none_or(|c| {
                    e.path.starts_with(&c.equip_dir()) || e.path.starts_with(&c.weapon_dir())
                }) && q.slot.is_none_or(|s| e.slot == Some(s))
                    && q.weapons.is_none_or(|w| w == e.weapon)
                    && q.search.as_ref().is_none_or(|s| {
                        format!("{} {}", e.id.0, e.name.as_deref().unwrap_or(""))
                            .to_lowercase()
                            .contains(&s.to_lowercase())
                    })
            })
            .collect()
    }
    fn character(&self, id: CharacterId) -> &Character {
        self.characters
            .iter()
            .find(|c| c.id == id)
            .expect("all six characters initialized")
    }
    pub fn appearance(&self, id: CharacterId, item: ItemId) -> Result<Vec<AppearanceLayer>> {
        let layers = self.appearance_references(id, item)?;
        for layer in &layers {
            if !self.archive.contains_atlas(&layer.atlas) {
                return Err(Error::missing(&layer.atlas));
            }
        }
        Ok(layers)
    }
    /// Decode all declared draw layers, including references absent from the atlas index.
    /// For diagnostics only: an emitted path does not imply that the asset exists.
    pub fn appearance_references(
        &self,
        id: CharacterId,
        item: ItemId,
    ) -> Result<Vec<AppearanceLayer>> {
        let c = self.character(id);
        let e = self
            .item(item)
            .ok_or_else(|| Error::missing(format!("item {}", item.0)))?;
        let weapon = e.weapon;
        if !(if weapon {
            e.path.starts_with(&id.weapon_dir())
        } else {
            e.path.starts_with(&id.equip_dir())
        }) {
            return Err(Error::invalid("item belongs to another character"));
        }
        let b = self.archive.read_script(&e.path)?;
        let directory = e
            .path
            .rsplit_once('/')
            .ok_or_else(|| Error::invalid("equipment directory"))?
            .0
            .to_owned()
            + "/";
        if e.slot == Some(AvatarSlot::Skin) {
            let p = b
                .windows(directory.len())
                .position(|w| w == directory.as_bytes())
                .and_then(|p| p.checked_sub(1))
                .ok_or_else(|| Error::invalid("skin directory anchor"))?;
            if p < 53 || usize::from(b[p]) != directory.len() || int_at(&b, p - 53)? != 1 {
                return Err(Error::unsupported("skin profile"));
            }
            let code = int_at(&b, p - 37)?;
            if !(0..=9999).contains(&code) {
                return Err(Error::invalid("skin code"));
            }
            return Ok(vec![AppearanceLayer {
                id: "skin".into(),
                item: Some(item),
                atlas: c.body.replace("0000.img", &format!("{code:04}.img")),
                raw_priority: None,
                order: 0,
                blend: BlendMode::Normal,
                opacity: 255,
                source: e.path.clone(),
                source_offset: p - 37,
            }]);
        }
        struct Found<'a> {
            p: usize,
            end: usize,
            key: String,
            spec: &'a Spec,
            priority: i32,
        }
        let part = e.slot.map(|s| s.folder()).unwrap_or("weapon");
        let mut found = Vec::new();
        for p in 34..b.len() {
            let len = usize::from(b[p]);
            if !(3..=60).contains(&len) {
                continue;
            }
            let Some(keybytes) = b.get(p + 1..p + 1 + len) else {
                continue;
            };
            let Ok(key) = std::str::from_utf8(keybytes) else {
                continue;
            };
            let Some(spec) = self.specs.get(key) else {
                continue;
            };
            if !(if weapon {
                spec.folder.to_lowercase().starts_with("weapon/")
            } else {
                spec.folder.to_lowercase() == format!("avatar/{part}/")
            }) {
                continue;
            }
            let Some(&n) = b.get(p + 1 + len) else {
                continue;
            };
            let end = p + 2 + len + usize::from(n);
            if b.get(p + 2 + len..end) != Some(directory.as_bytes()) {
                continue;
            }
            let priority = int_at(&b, p - 26)?;
            if !(0..=20000).contains(&priority) {
                return Err(Error::invalid("draw priority"));
            }
            found.push(Found {
                p,
                end,
                key: key.into(),
                spec,
                priority,
            });
        }
        if found.is_empty() {
            return Err(Error::unsupported(format!(
                "item {} has no supported draw layers",
                item.0
            )));
        }
        let selected = if weapon {
            let mut selected = None;
            let mut i = 0;
            while i < found.len() {
                let n = int_at(&b, found[i].p - 30)?;
                if !(1..=100).contains(&n) || i + n as usize > found.len() {
                    return Err(Error::invalid("weapon group count"));
                }
                let group = &found[i..i + n as usize];
                for pair in group.windows(2) {
                    if pair[1].p != pair[0].end + 34 {
                        return Err(Error::invalid("weapon group layout"));
                    }
                }
                if int_at(&b, found[i].p - 34)? == id.job() {
                    if selected.is_some() {
                        return Err(Error::invalid("duplicate weapon character group"));
                    }
                    selected = Some(group);
                }
                i += n as usize;
            }
            selected.ok_or_else(|| Error::unsupported("weapon has no character draw group"))?
        } else {
            if int_at(&b, found[0].p - 30)? != found.len() as i32 {
                return Err(Error::invalid("avatar layer count"));
            }
            &found[..]
        };
        let offset = selected
            .last()
            .ok_or_else(|| Error::invalid("empty layers"))?
            .end
            + 8;
        let style = int_at(&b, offset)?;
        let color = int_at(&b, offset + 4)?;
        if !(0..=999999).contains(&style) || !(0..=9999).contains(&color) {
            return Err(Error::invalid("appearance code"));
        }
        let code = format!("{style:02}{color:02}");
        selected
            .iter()
            .map(|l| {
                let prefix = if !weapon || l.spec.prefix {
                    c.prefix.as_str()
                } else {
                    ""
                };
                let name = l.spec.pattern.replace("{0}", &code).replace("{1}", "");
                if name.contains('%') || name.contains('{') {
                    return Err(Error::unsupported("appearance filename template"));
                }
                let atlas =
                    format!("{}{}{prefix}{name}.img", c.folder, l.spec.folder).to_lowercase();
                Ok(AppearanceLayer {
                    id: format!("{part}:{}", l.key),
                    item: Some(item),
                    atlas,
                    raw_priority: Some(l.priority),
                    order: l.priority,
                    blend: l.spec.blend,
                    opacity: l.spec.opacity,
                    source: e.path.clone(),
                    source_offset: l.p,
                })
            })
            .collect()
    }
    pub fn prepare_preview(&self, outfit: &Outfit, action: &str) -> Result<PreparedAnimation> {
        self.prepare_preview_impl(outfit, action, false)
    }
    /// Preview policy: retain readable layers when an atlas address is absent.
    /// Missing layers remain in diagnostics; corrupt atlases/textures still fail normally.
    pub fn prepare_available_preview(
        &self,
        outfit: &Outfit,
        action: &str,
    ) -> Result<PreparedAnimation> {
        self.prepare_preview_impl(outfit, action, true)
    }
    fn prepare_preview_impl(
        &self,
        outfit: &Outfit,
        action: &str,
        allow_missing: bool,
    ) -> Result<PreparedAnimation> {
        let c = self.character(outfit.character);
        if matches!(action, "attack" | "damage") {
            let mut segments = c
                .actions
                .iter()
                .filter_map(|info| {
                    info.id
                        .strip_prefix(action)
                        .and_then(|suffix| suffix.parse::<u32>().ok())
                        .map(|number| (number, info.id.as_str()))
                })
                .collect::<Vec<_>>();
            segments.sort_by_key(|(number, _)| *number);
            let mut result: Option<PreparedAnimation> = None;
            for (_, segment) in segments {
                let mut animation = self.prepare_preview_impl(outfit, segment, allow_missing)?;
                if let Some(result) = &mut result {
                    result.frames.append(&mut animation.frames);
                    result.source.push_str("; ");
                    result.source.push_str(&animation.source);
                } else {
                    result = Some(animation);
                }
            }
            let mut result =
                result.ok_or_else(|| Error::missing(format!("action group {action}")))?;
            result.action = action.to_owned();
            return Ok(result);
        }
        let info = c
            .actions
            .iter()
            .find(|a| a.id == action)
            .ok_or_else(|| Error::missing(format!("action {action}")))?;
        let poses = self.animations.get(&(c.id, action.into())).ok_or_else(|| {
            Error::unsupported(info.unsupported.as_deref().unwrap_or("action profile"))
        })?;
        let mut layers = Vec::new();
        let mut has_skin = false;
        for slot in AvatarSlot::ALL {
            let selected = outfit
                .slots
                .get(&slot)
                .copied()
                .unwrap_or(SlotSelection::Default);
            let id = match selected {
                SlotSelection::Default => c.base_items.get(&slot).copied(),
                SlotSelection::Empty => {
                    if slot == AvatarSlot::Skin {
                        return Err(Error::invalid("body skin cannot be empty"));
                    }
                    None
                }
                SlotSelection::Item(id) => Some(id),
            };
            if let Some(id) = id {
                let item = self
                    .item(id)
                    .ok_or_else(|| Error::missing(format!("item {}", id.0)))?;
                if item.slot != Some(slot) || item.weapon {
                    return Err(Error::invalid("item does not match outfit slot"));
                }
                layers.extend(self.appearance_references(c.id, id)?);
                if slot == AvatarSlot::Skin {
                    has_skin = true;
                }
            }
        }
        if !has_skin {
            layers.push(AppearanceLayer {
                id: "skin".into(),
                item: None,
                atlas: c.body.clone(),
                raw_priority: None,
                order: 0,
                blend: BlendMode::Normal,
                opacity: 255,
                source: "character body definition".into(),
                source_offset: 0,
            });
        }
        if let Some(id) = outfit.weapon {
            if !self.item(id).is_some_and(|e| e.weapon) {
                return Err(Error::invalid("weapon selection is not a weapon"));
            }
            layers.extend(self.appearance_references(c.id, id)?);
        }
        let mut missing = Vec::new();
        if allow_missing {
            layers.retain(|layer| {
                if self.archive.contains_atlas(&layer.atlas) {
                    true
                } else {
                    missing.push(format!("Preview omitted unavailable atlas {}", layer.atlas));
                    false
                }
            });
        }
        layers.sort_by_key(|l| l.order);
        let mut atlases = HashMap::new();
        for layer in &layers {
            if !atlases.contains_key(&layer.atlas) {
                let a = self.archive.atlas(&layer.atlas)?;
                if a.pages.len() > 1 || (a.scale - 1.0).abs() > f32::EPSILON {
                    return Err(Error::unsupported(format!(
                        "multi-page or scaled atlas {}",
                        layer.atlas
                    )));
                }
                atlases.insert(layer.atlas.clone(), a);
            }
        }
        let mut frames = Vec::new();
        let mut diagnostics=vec!["Body uses preview base-layer policy (order 0); this is not a decoded body priority. Default outfit is a preview policy. ANI visual fields are decoded; sound, additional-tag and set-flag events are not executed.".into()];
        diagnostics.extend(missing);
        for pose in poses {
            let mut commands = Vec::new();
            for layer in &layers {
                let a = &atlases[&layer.atlas];
                let f = a
                    .frames
                    .iter()
                    .find(|f| f.index == pose.index)
                    .ok_or_else(|| {
                        Error::missing(format!(
                            "{} action {action} frame {}",
                            layer.atlas, pose.index
                        ))
                    })?;
                let mut seen = HashSet::new();
                let mut link = f.link;
                seen.insert(f.index);
                while link >= 0 {
                    if !seen.insert(link) {
                        return Err(Error::invalid(format!(
                            "atlas linked-frame cycle {}",
                            layer.atlas
                        )));
                    }
                    let target = a
                        .frames
                        .iter()
                        .find(|f| f.index == link)
                        .ok_or_else(|| Error::missing(format!("linked frame {link}")))?;
                    link = target.link;
                }
                let Some(page) = a.pages.first() else {
                    continue;
                };
                if page.path.is_empty()
                    || f.w == 0.0
                    || f.h == 0.0
                    || (f.w == 1.0 && f.h == 1.0 && (f.x < 0.0 || f.y < 0.0))
                {
                    continue;
                }
                if ![f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite())
                    || f.x < 0.0
                    || f.y < 0.0
                    || f.w < 0.0
                    || f.h < 0.0
                    || f.x + f.w > page.width as f32
                    || f.y + f.h > page.height as f32
                {
                    return Err(Error::invalid(format!(
                        "atlas rectangle {} frame {}",
                        layer.atlas, pose.index
                    )));
                }
                let texture = page.path.replace('\\', "/").to_lowercase();
                let texture = texture
                    .strip_prefix("assets/bundle/")
                    .unwrap_or(&texture)
                    .to_owned();
                commands.push(DrawCommand {
                    layer: layer.id.clone(),
                    item: layer.item,
                    texture,
                    atlas: layer.atlas.clone(),
                    atlas_frame: f.index,
                    linked_frame: (f.link >= 0).then_some(f.link),
                    source_rect: [f.x, page.height as f32 - f.y - f.h, f.w, f.h],
                    destination: [
                        f32::from(pose.x) + f.offset_x as f32,
                        f32::from(pose.y) + f.offset_y as f32,
                        f.w,
                        f.h,
                    ],
                    order: layer.order,
                    blend: layer.blend,
                    opacity: layer.opacity,
                });
            }
            if pose.duration >= 10000 {
                diagnostics.push(format!(
                    "Frame {} waits {} ms; game state events may terminate the wait",
                    pose.index, pose.duration
                ));
            }
            frames.push(AnimationFrame {
                atlas_frame: pose.index,
                duration_ms: pose.duration,
                commands,
            });
        }
        Ok(PreparedAnimation {
            character: c.id,
            action: action.into(),
            source: info.source.clone(),
            frames,
            layers,
            diagnostics,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weapon_category_uses_client_directory_not_item_name() {
        let mut item = Item {
            id: ItemId(1001110000),
            path: "script/equipment/character/swordman/weapon/katana/1001110000.equ".into(),
            name: Some("名称不含武器类型".into()),
            icon: None,
            supported_characters: vec![CharacterId::Swordman],
            slot: None,
            weapon: true,
        };
        assert_eq!(item.weapon_type(), Some("katana"));
        item.path = "script/equipment/character/gunner/weapon/revolver/100.equ".into();
        assert_eq!(item.weapon_type(), Some("revolver"));
        item.weapon = false;
        assert_eq!(item.weapon_type(), None);
        item.weapon = true;
        for invalid in [
            "weapon/katana",
            "script/weapon//item.equ",
            "script/avatar/coat/item.equ",
        ] {
            item.path = invalid.into();
            assert_eq!(item.weapon_type(), None);
        }
    }
    #[test]
    fn nonvisual_payloads_preserve_visual_frame_offsets() {
        for (sound, additional) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut bytes = vec![0; 35];
            bytes[31..35].copy_from_slice(&1i32.to_le_bytes());
            bytes.extend([1, 2, 0, 0, 0]);
            let mut core = vec![0; 53];
            core[0..2].copy_from_slice(&(-248i16).to_le_bytes());
            core[2..4].copy_from_slice(&(-378i16).to_le_bytes());
            core[4..6].copy_from_slice(&130u16.to_le_bytes());
            bytes.extend(core);
            bytes.push(u8::from(additional));
            if additional {
                bytes.extend(1u32.to_le_bytes());
                bytes.extend(3i32.to_le_bytes());
            }
            bytes.extend([0; 7]);
            bytes.extend(u32::from(sound).to_le_bytes());
            if sound {
                bytes.push(8);
                bytes.extend(b"R_WZ_ATK");
                bytes.extend([0, 1]);
            }
            bytes.extend([0; 13]);
            bytes.extend(0u16.to_le_bytes());
            bytes.extend(109u16.to_le_bytes());
            let mut tags = vec!["[IMAGE]", "[IMAGE POS]", "[DELAY]", "[SET FLAG]"];
            if sound {
                tags.push("[PLAY SOUND]");
            }
            if additional {
                tags.push("[ADDITIONAL TAG]");
            }
            bytes.extend((tags.len() as i32).to_le_bytes());
            for tag in tags {
                bytes.push(tag.len() as u8);
                bytes.extend(tag.as_bytes());
            }
            let frames = parse_animation(&bytes).unwrap();
            assert_eq!(frames.len(), 1);
            assert_eq!(
                (
                    frames[0].x,
                    frames[0].y,
                    frames[0].duration,
                    frames[0].index
                ),
                (-248, -378, 130, 109)
            );
            bytes.pop();
            assert!(parse_animation(&bytes).is_err());
        }
    }
    #[test]
    fn truncated_scripts_and_animations_reject() {
        for n in 0..40 {
            assert!(parse_animation(&vec![0; n]).is_err());
        }
        assert!(tokens(&[1, 0, 0, 0, 9, 0, 0, 0]).is_err());
    }
    #[test]
    fn empty_and_default_are_distinct() {
        let mut outfit = Outfit::defaults(CharacterId::Fighter);
        outfit.set(AvatarSlot::Hat, SlotSelection::Empty);
        assert!(matches!(
            outfit.slots[&AvatarSlot::Hat],
            SlotSelection::Empty
        ));
        assert!(!outfit.slots.contains_key(&AvatarSlot::Skin));
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    #[ignore = "requires DNFC_CLIENT pointing to a locally installed client"]
    fn local_client_all_characters_and_face_weapon_actions() -> Result<()> {
        let root = std::path::PathBuf::from(
            std::env::var_os("DNFC_CLIENT").ok_or_else(|| Error::missing("DNFC_CLIENT"))?,
        );
        let aa = root.join("DNFC_Data/StreamingAssets/aa");
        let wardrobe = Wardrobe::open(Arc::new(ResourceArchive::open(&aa)?))?;
        assert_eq!(wardrobe.items().len(), 29475);
        assert_eq!(wardrobe.characters().len(), 6);
        let faces = [
            1000020000, 1010020000, 1020020000, 1030020001, 1040020005, 1050020009,
        ];
        let mut checked = 0;
        for (character, face) in CharacterId::ALL.into_iter().zip(faces) {
            let weapon = wardrobe.query_items(&ItemQuery {
                character: Some(character),
                weapons: Some(true),
                ..Default::default()
            })[0]
                .id;
            let mut outfit = Outfit::defaults(character);
            outfit.set(AvatarSlot::Face, SlotSelection::Item(ItemId(face)));
            outfit.set_weapon(Some(weapon));
            for group in ["attack", "damage"] {
                let grouped = wardrobe.prepare_preview(&outfit, group)?;
                let count: usize = wardrobe
                    .character(character)
                    .actions
                    .iter()
                    .filter(|action| action.id.starts_with(group))
                    .map(|action| action.frame_count.expect("basic action must be supported"))
                    .sum();
                assert_eq!(grouped.frames.len(), count);
            }
            for action in &wardrobe.character(character).actions {
                if action.unsupported.is_some() {
                    continue;
                }
                let result = wardrobe.prepare_preview(&outfit, &action.id)?;
                assert!(!result.frames.is_empty());
                for frame in &result.frames {
                    let body = frame.commands.iter().position(|c| c.layer == "skin");
                    let face = frame.commands.iter().position(|c| c.layer == "face:face_b");
                    if let (Some(body), Some(face)) = (body, face) {
                        assert!(body < face);
                    }
                }
                checked += 1;
            }
            outfit.set(AvatarSlot::Coat, SlotSelection::Item(ItemId(face)));
            assert!(wardrobe.prepare_preview(&outfit, "stay").is_err());
        }
        eprintln!("{checked} live character/action combinations passed");
        let mage = wardrobe.character(CharacterId::Mage);
        let gunner = wardrobe.prepare_preview(&Outfit::defaults(CharacterId::Gunner), "attack")?;
        assert_eq!(gunner.frames.len(), 10);
        assert_eq!(
            gunner
                .frames
                .iter()
                .map(|f| f.duration_ms)
                .collect::<Vec<_>>(),
            [100, 100, 10_000, 100, 200, 50, 50, 50, 50, 10_000]
        );
        assert_eq!(mage.base_items.len(), 5);
        assert!(!mage.base_items.contains_key(&AvatarSlot::Hat));
        let attack = wardrobe.prepare_preview(&Outfit::defaults(CharacterId::Mage), "attack")?;
        assert_eq!(attack.frames.len(), 18);
        assert_eq!(
            (attack.frames[0].atlas_frame, attack.frames[0].duration_ms),
            (109, 130)
        );
        assert_eq!(
            (attack.frames[5].atlas_frame, attack.frames[5].duration_ms),
            (114, 160)
        );
        assert_eq!(
            (attack.frames[10].atlas_frame, attack.frames[10].duration_ms),
            (120, 50)
        );
        Ok(())
    }
}
