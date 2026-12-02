use super::*;

pub(super) struct ItemIcon {
    pub image: Arc<RenderImage>,
    pub thumbnail: bool,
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
        image: render_image(28, 28, icon.into_raw())?,
        thumbnail: true,
    })
}
