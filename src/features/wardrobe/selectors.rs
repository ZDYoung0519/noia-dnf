use super::*;
use gpui_kit::component::select::{SelectEvent, SelectItem, SelectState};

#[derive(Clone)]
pub(super) struct Choice {
    key: String,
    action: bool,
    unavailable: bool,
}
impl SelectItem for Choice {
    type Value = String;
    fn title(&self) -> SharedString {
        if self.action {
            action_name(&self.key)
        } else {
            weapon_name(&self.key)
        }
        .into()
    }
    fn value(&self) -> &String {
        &self.key
    }
    fn disabled(&self) -> bool {
        self.unavailable
    }
}

pub(super) struct Selectors {
    pub action: Entity<SelectState<Vec<Choice>>>,
    pub weapon: Entity<SelectState<Vec<Choice>>>,
    pub character: Option<CharacterId>,
    pub weapon_type: String,
}
impl Selectors {
    pub fn new(window: &mut Window, cx: &mut Context<WardrobeView>) -> Self {
        let action = cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx));
        let weapon = cx.new(|cx| SelectState::new(Vec::<Choice>::new(), None, window, cx));
        cx.subscribe(&action, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            if let SelectEvent::Confirm(Some(action)) = event
                && this.action != *action
            {
                this.action = action.clone();
                this.rebuild(cx);
            }
        })
        .detach();
        cx.subscribe(&weapon, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            if let SelectEvent::Confirm(Some(kind)) = event
                && this.selectors.weapon_type != *kind
            {
                this.selectors.weapon_type = kind.clone();
                this.page = 0;
                this.load_catalog(cx);
            }
        })
        .detach();
        Self {
            action,
            weapon,
            character: None,
            weapon_type: String::new(),
        }
    }
}

impl WardrobeView {
    /// Rebuild metadata menus only when the client or profession changes, never per animation frame.
    pub(super) fn sync_selectors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selectors.character != Some(self.outfit.character) {
            let Some(resources) = &self.resources else {
                return;
            };
            let Some(character) = resources
                .characters()
                .iter()
                .find(|c| c.id == self.outfit.character)
            else {
                return;
            };
            let mut actions: Vec<Choice> = Vec::new();
            for action in &character.actions {
                let group = ["attack", "damage"].into_iter().find(|prefix| {
                    action
                        .id
                        .strip_prefix(prefix)
                        .is_some_and(|suffix| suffix.parse::<u32>().is_ok())
                });
                let key = group.unwrap_or(&action.id);
                if let Some(choice) = actions.iter_mut().find(|c| c.key == key) {
                    choice.unavailable |= action.unsupported.is_some();
                } else {
                    actions.push(Choice {
                        key: key.into(),
                        action: true,
                        unavailable: action.unsupported.is_some(),
                    });
                }
            }
            actions.sort_by_key(|c| c.key != "rest");
            let mut types = resources
                .query_items(&ItemQuery {
                    character: Some(self.outfit.character),
                    weapons: Some(true),
                    ..Default::default()
                })
                .into_iter()
                .filter_map(|item| item.weapon_type().map(str::to_owned))
                .collect::<Vec<_>>();
            types.sort();
            types.dedup();
            let weapons = std::iter::once(String::new())
                .chain(types)
                .map(|key| Choice {
                    key,
                    action: false,
                    unavailable: false,
                })
                .collect::<Vec<_>>();
            self.selectors
                .action
                .update(cx, |state, cx| state.set_items(actions, window, cx));
            self.selectors
                .weapon
                .update(cx, |state, cx| state.set_items(weapons, window, cx));
            self.selectors.character = Some(self.outfit.character);
        }
        if self.selectors.action.read(cx).selected_value() != Some(&self.action) {
            self.selectors.action.update(cx, |state, cx| {
                state.set_selected_value(&self.action, window, cx)
            });
        }
        if self.selectors.weapon.read(cx).selected_value() != Some(&self.selectors.weapon_type) {
            self.selectors.weapon.update(cx, |state, cx| {
                state.set_selected_value(&self.selectors.weapon_type, window, cx)
            });
        }
    }
}

fn weapon_name(key: &str) -> String {
    let (zh, en) = match key {
        "" => ("全部武器", "All weapons"),
        "ssword" => ("短剑", "Short sword"),
        "katana" => ("太刀", "Katana"),
        "club" => ("钝器", "Bludgeon"),
        "hsword" => ("巨剑", "Great sword"),
        "beamsword" => ("光剑", "Lightsabre"),
        "knuckle" => ("手套", "Knuckle"),
        "gauntlet" => ("臂铠", "Gauntlet"),
        "claw" => ("爪", "Claw"),
        "boxglove" => ("拳套", "Boxing glove"),
        "tonfa" => ("东方棍", "Tonfa"),
        "revolver" => ("左轮枪", "Revolver"),
        "automatic" => ("自动手枪", "Automatic"),
        "musket" => ("步枪", "Musket"),
        "hcannon" => ("手炮", "Hand cannon"),
        "bowgun" => ("手弩", "Bowgun"),
        "spear" => ("矛", "Spear"),
        "pole" => ("棍棒", "Pole"),
        "rod" => ("魔杖", "Rod"),
        "staff" => ("法杖", "Staff"),
        "broom" => ("扫把", "Broom"),
        "cross" => ("十字架", "Cross"),
        "rosary" => ("念珠", "Rosary"),
        "totem" => ("图腾", "Totem"),
        "scythe" => ("镰刀", "Scythe"),
        "axe" => ("战斧", "Battle axe"),
        "dagger" => ("匕首", "Dagger"),
        "twinsword" => ("双剑", "Twin swords"),
        "wand" => ("权杖", "Wand"),
        other => return other.into(),
    };
    label(zh, en)
}
