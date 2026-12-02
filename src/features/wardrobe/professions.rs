use super::*;

// Verified against the six character-creation portraits in the local client.
pub(super) fn address(character: CharacterId) -> String {
    let index = match character {
        CharacterId::Swordman => 0,
        CharacterId::Fighter => 1,
        CharacterId::Gunner => 2,
        CharacterId::Mage => 3,
        CharacterId::Priest => 4,
        CharacterId::AtGunner => 5,
    };
    format!("ui/atlas/scene/charactercreateui/btn_classportrait_illust_{index:03}.png")
}

impl WardrobeView {
    pub(super) fn load_profession_icons(&mut self, cx: &mut Context<Self>) {
        let Some(resources) = self.resources.clone() else {
            return;
        };
        cx.spawn(async move |view, cx| {
            for character in CharacterId::ALL {
                let source = resources.clone();
                let image = cx
                    .background_executor()
                    .spawn(async move {
                        let texture = source
                            .decode_texture(&address(character))
                            .map_err(|e| e.to_string())?;
                        render_image(texture.width, texture.height, texture.rgba.clone())
                    })
                    .await;
                let current = view
                    .update(cx, |this, cx| {
                        if !this
                            .resources
                            .as_ref()
                            .is_some_and(|r| Arc::ptr_eq(r, &resources))
                        {
                            return false;
                        }
                        if let Ok(image) = image {
                            this.profession_icons.insert(character, image);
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
    }
}
