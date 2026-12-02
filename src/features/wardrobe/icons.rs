use super::*;

#[derive(Clone)]
pub(super) struct ItemIcon {
    pub image: Arc<RenderImage>,
    pub thumbnail: bool,
    bytes: usize,
}

/// Retain recent pages without holding every icon in the client. Keys include profession
/// because shared weapons / fallback appearance thumbnails can differ by profession.
#[derive(Default)]
pub(super) struct Cache {
    entries: std::collections::VecDeque<((CharacterId, ItemId), Result<ItemIcon, String>)>,
    bytes: usize,
}
impl Cache {
    fn cost(value: &Result<ItemIcon, String>) -> usize {
        match value {
            Ok(icon) => icon.bytes,
            Err(error) => error.len(),
        }
    }
    pub fn get(&mut self, character: CharacterId, id: ItemId) -> Option<Result<ItemIcon, String>> {
        let index = self
            .entries
            .iter()
            .position(|(key, _)| *key == (character, id))?;
        let entry = self.entries.remove(index)?;
        let result = entry.1.clone();
        self.entries.push_back(entry);
        Some(result)
    }
    pub fn insert(&mut self, character: CharacterId, id: ItemId, result: Result<ItemIcon, String>) {
        const BUDGET: usize = 4 * 1024 * 1024;
        let size = Self::cost(&result);
        if size > BUDGET {
            return;
        }
        if let Some(index) = self
            .entries
            .iter()
            .position(|(key, _)| *key == (character, id))
        {
            self.bytes -= Self::cost(&self.entries.remove(index).unwrap().1);
        }
        while self.bytes > BUDGET - size || self.entries.len() >= 512 {
            if let Some((_, old)) = self.entries.pop_front() {
                self.bytes -= Self::cost(&old);
            } else {
                break;
            }
        }
        self.bytes += size;
        self.entries.push_back(((character, id), result));
    }
}

/// Run on a worker. Prefer original icons, including known starter-item references.
pub(super) fn load(
    resources: &DnfResources,
    character: CharacterId,
    id: ItemId,
) -> Result<ItemIcon, String> {
    let basic_character = resources
        .characters()
        .iter()
        .find(|c| c.base_items.values().any(|&base| base == id))
        .map(|c| c.id);
    // Female-gunner zero-index icons in this client contain male-gunner art.
    // Use her actual appearance for those basic items until correct icons are identified.
    if basic_character != Some(CharacterId::AtGunner)
        && let Ok(Some(texture)) = resources.decode_icon(id)
        && texture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != 0)
    {
        return Ok(ItemIcon {
            bytes: texture.rgba.len(),
            image: render_image(texture.width, texture.height, texture.rgba.clone())?,
            thumbnail: false,
        });
    }
    if basic_character.is_some_and(|c| c != CharacterId::AtGunner) {
        return Err("No confirmed original icon for this basic outfit".into());
    }
    let item = resources.item(id).ok_or("Unknown icon item")?;
    let mut outfit = Outfit::defaults(character);
    for slot in AvatarSlot::ALL {
        if slot != AvatarSlot::Skin {
            outfit.set(slot, SlotSelection::Empty);
        }
    }
    if item.weapon {
        outfit.set_weapon(Some(id));
    } else {
        outfit.set(
            item.slot.ok_or("Item has no appearance slot")?,
            SlotSelection::Item(id),
        );
    }
    let mut preview = resources
        .prepare_preview(&outfit, "stay")
        .map_err(|e| e.to_string())?;
    preview.frames.truncate(1);
    preview.layers.retain(|layer| layer.item == Some(id));
    for frame in &mut preview.frames {
        frame.commands.retain(|command| command.item == Some(id));
    }
    let rendered = resources
        .render_animation(&preview)
        .map_err(|e| e.to_string())?;
    let frame = rendered
        .frames
        .into_iter()
        .next()
        .ok_or("Empty icon preview")?;
    let pixels = image::RgbaImage::from_raw(rendered.width, rendered.height, frame.rgba)
        .ok_or("Invalid icon pixels")?;
    let (mut left, mut top, mut right, mut bottom) = (pixels.width(), pixels.height(), 0, 0);
    for (x, y, pixel) in pixels.enumerate_pixels() {
        if pixel[3] != 0 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    if right <= left || bottom <= top {
        return Err("Item appearance has no visible pixels".into());
    }
    let crop = image::imageops::crop_imm(&pixels, left, top, right - left, bottom - top).to_image();
    let longest = crop.width().max(crop.height());
    let width = (crop.width() * 26 / longest).max(1);
    let height = (crop.height() * 26 / longest).max(1);
    let scaled =
        image::imageops::resize(&crop, width, height, image::imageops::FilterType::Nearest);
    let mut icon = image::RgbaImage::new(28, 28);
    image::imageops::overlay(
        &mut icon,
        &scaled,
        i64::from((28 - width) / 2),
        i64::from((28 - height) / 2),
    );
    Ok(ItemIcon {
        bytes: 28 * 28 * 4,
        image: render_image(28, 28, icon.into_raw())?,
        thumbnail: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn icon_cache_is_bounded_and_profession_scoped() {
        let mut cache = Cache::default();
        let icon = ItemIcon {
            image: render_image(128, 128, vec![0; 128 * 128 * 4]).unwrap(),
            bytes: 128 * 128 * 4,
            thumbnail: true,
        };
        for id in 0..100 {
            cache.insert(CharacterId::Swordman, ItemId(id), Ok(icon.clone()));
        }
        assert_eq!(cache.bytes, 4 * 1024 * 1024);
        assert!(cache.get(CharacterId::Swordman, ItemId(0)).is_none());
        assert!(
            cache
                .get(CharacterId::Swordman, ItemId(99))
                .unwrap()
                .is_ok()
        );
        assert!(cache.get(CharacterId::AtGunner, ItemId(99)).is_none());
        cache.insert(
            CharacterId::AtGunner,
            ItemId(99),
            Err("female fallback unavailable".into()),
        );
        assert!(
            cache
                .get(CharacterId::Swordman, ItemId(99))
                .unwrap()
                .is_ok()
        );
        assert!(
            cache
                .get(CharacterId::AtGunner, ItemId(99))
                .unwrap()
                .is_err()
        );
        for id in 100..1000 {
            cache.insert(CharacterId::Swordman, ItemId(id), Err("absent".into()));
        }
        assert!(cache.entries.len() <= 512);
        assert!(cache.bytes <= 4 * 1024 * 1024);
    }
}
