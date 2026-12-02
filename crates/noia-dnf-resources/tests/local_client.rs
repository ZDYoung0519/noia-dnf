use noia_dnf_resources::{
    AvatarSlot, CharacterId, DnfResources, ItemId, ItemQuery, Outfit, SlotSelection,
};
use std::{path::PathBuf, sync::Arc};

#[test]
#[ignore = "requires DNFC_CLIENT; verifies available-layer previews for the nine incomplete outfits"]
fn available_layers_preserve_parts_and_actions() -> Result<(), Box<dyn std::error::Error>> {
    let r = DnfResources::open(PathBuf::from(
        std::env::var_os("DNFC_CLIENT").ok_or("DNFC_CLIENT")?,
    ))?;
    #[derive(serde::Deserialize)]
    struct Preset {
        name: String,
        outfit: Outfit,
    }
    let presets: Vec<Preset> = serde_json::from_str(include_str!(
        "../../../tools/wardrobe-diagnostics/presets.json"
    ))?;
    assert_eq!(presets.len(), 9);
    for preset in presets {
        assert!(r.prepare_preview(&preset.outfit, "rest").is_err());
        for action in ["rest", "stay", "attack", "damage"] {
            let mut preview = r.prepare_available_preview(&preset.outfit, action)?;
            assert!(
                preview
                    .diagnostics
                    .iter()
                    .any(|d| d.starts_with("Preview omitted unavailable atlas"))
            );
            for selection in preset.outfit.slots.values() {
                if let SlotSelection::Item(id) = selection {
                    let references = r
                        .wardrobe()
                        .appearance_references(preset.outfit.character, *id)?;
                    for layer in references
                        .iter()
                        .filter(|l| r.archive().contains_atlas(&l.atlas))
                    {
                        assert!(
                            preview.layers.iter().any(|p| p.atlas == layer.atlas),
                            "{} {}",
                            preset.name,
                            layer.atlas
                        );
                    }
                }
            }
            if matches!(action, "rest" | "stay") {
                preview.frames.truncate(1);
                let rendered = r.render_animation(&preview)?;
                assert!(
                    rendered.frames[0]
                        .rgba
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[3] > 0)
                );
            }
        }
        eprintln!("available layers verified: {}", preset.name);
    }
    Ok(())
}

#[test]
#[ignore = "requires DNFC_CLIENT; reads but never modifies the installed client"]
fn facade_preview_texture_cache_and_slot_semantics() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var_os("DNFC_CLIENT").ok_or("DNFC_CLIENT required")?);
    let r = DnfResources::open(root)?;
    assert_eq!(r.info().equipment_records, 29475);
    assert_eq!(r.info().atlas_records, 50214);
    assert_eq!(r.info().script_records, 155376);
    let mut outfit = Outfit::defaults(CharacterId::Fighter);
    outfit.set(AvatarSlot::Face, SlotSelection::Item(ItemId(1010020000)));
    outfit.set_weapon(Some(ItemId(1011110000)));
    let preview = r.prepare_preview(&outfit, "stay")?;
    assert_eq!(preview.frames.len(), 4);
    assert_eq!(preview.frames[0].atlas_frame, 132);
    assert_eq!(preview.frames[0].duration_ms, 120);
    let rendered = r.render_animation(&preview)?;
    assert_eq!(rendered.frames.len(), 4);
    assert!(rendered.width > 32 && rendered.height > 32);
    for frame in &rendered.frames {
        assert_eq!(
            frame.rgba.len(),
            (rendered.width * rendered.height * 4) as usize
        );
        assert!(frame.duration_ms > 0);
        assert!(
            frame
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] != 0)
        );
    }
    let face = preview.frames[0]
        .commands
        .iter()
        .find(|c| c.layer == "face:face_b")
        .ok_or("face missing")?;
    assert_eq!(face.destination, [-4., -92., 10., 6.]);
    assert_eq!(face.source_rect, [21., 193., 10., 6.]);
    let first = r.decode_texture(&face.texture)?;
    let again = r.decode_texture(&face.texture)?;
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!((first.width, first.height), (256, 256));
    let icon = r.decode_icon(ItemId(1010030002))?.ok_or("icon missing")?;
    assert_eq!((icon.width, icon.height), (28, 28));
    for character in r
        .characters()
        .iter()
        .filter(|c| c.id != CharacterId::AtGunner)
    {
        for slot in [
            AvatarSlot::Hair,
            AvatarSlot::Coat,
            AvatarSlot::Pants,
            AvatarSlot::Shoes,
            AvatarSlot::Skin,
        ] {
            let id = character.base_items[&slot];
            let reference = r
                .icon_reference(id)?
                .ok_or("starter icon reference missing")?;
            assert_eq!(
                reference.source_item,
                if character.id == CharacterId::Gunner {
                    id
                } else {
                    ItemId(id.0 + 1)
                }
            );
            assert!(reference.address.ends_with("/0.png"));
            let icon = r.decode_icon(id)?.ok_or("starter icon missing")?;
            assert_eq!((icon.width, icon.height), (28, 28));
            assert!(
                icon.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] != 0)
            );
        }
    }
    // A real basic-face record has no corresponding icon. Never substitute the
    // adjacent gold-earring item, which uses a different face appearance.
    assert!(r.icon_reference(ItemId(1040020000))?.is_none());
    for (address, size) in [
        ("ui/atlas/equipmentslot/ui_equipmentslot_05.png", (42, 42)),
        (
            "ui/atlas/scene/inventorypopupui/ui_inventory_equip_slot_02.png",
            (52, 52),
        ),
    ] {
        let icon = r.decode_texture(address)?;
        assert_eq!((icon.width, icon.height), size);
        assert!(
            icon.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] != 0)
        );
    }
    let report = r.validate_outfit(&outfit);
    assert!(report.supported_actions_pass);
    outfit.set(AvatarSlot::Hair, SlotSelection::Empty);
    let empty = r.prepare_preview(&outfit, "stay")?;
    assert!(!empty.layers.iter().any(|l| l.id.starts_with("hair:")));
    outfit.set(AvatarSlot::Skin, SlotSelection::Empty);
    assert!(r.prepare_preview(&outfit, "stay").is_err());
    let gun = ItemId(1021100000);
    let male = r.wardrobe().appearance(CharacterId::Gunner, gun)?;
    let female = r.wardrobe().appearance(CharacterId::AtGunner, gun)?;
    assert_ne!(male[0].atlas, female[0].atlas);
    assert!(female.iter().all(|l| l.atlas.contains("/atequipment/")));
    assert!(r.wardrobe().appearance(CharacterId::Fighter, gun).is_err());
    let supported = &r
        .item(gun)
        .ok_or("shared gun missing")?
        .supported_characters;
    assert!(supported.contains(&CharacterId::Gunner));
    assert!(supported.contains(&CharacterId::AtGunner));
    let goggles = r
        .wardrobe()
        .appearance(CharacterId::Swordman, ItemId(1000020167))?;
    assert!(
        goggles
            .iter()
            .any(|l| l.id == "face:face_g" && l.opacity == 170)
    );
    let items = r.query_items(&ItemQuery {
        character: Some(CharacterId::AtGunner),
        weapons: Some(true),
        ..Default::default()
    });
    assert_eq!(items.len(), 812);
    #[derive(serde::Deserialize)]
    struct Preset {
        name: String,
        outfit: Outfit,
    }
    let presets: Vec<Preset> =
        serde_json::from_str(include_str!("../../../src/features/wardrobe/presets.json"))?;
    assert_eq!(presets.len(), 85);
    let mut failures = Vec::new();
    for preset in presets {
        eprintln!("rendering preset: {}", preset.name);
        assert_eq!(preset.outfit.slots.len(), 9, "{}", preset.name);
        for (slot, selection) in &preset.outfit.slots {
            if let SlotSelection::Item(id) = selection {
                let item = r.item(*id).ok_or("preset item missing")?;
                assert_eq!(item.slot, Some(*slot));
                assert!(item.supported_characters.contains(&preset.outfit.character));
            }
        }
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let mut preview = r.prepare_available_preview(&preset.outfit, "rest")?;
            preview.frames.truncate(1);
            assert!(!preview.frames.is_empty(), "{}", preset.name);
            let rendered = r.render_animation(&preview)?;
            assert_eq!(rendered.frames.len(), 1, "{}", preset.name);
            assert!(
                rendered.frames[0]
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] != 0),
                "{}",
                preset.name
            );
            Ok(())
        })();
        if let Err(error) = result {
            failures.push(format!("{}: {error}", preset.name));
        }
    }
    assert!(
        failures.is_empty(),
        "Invalid presets:\n{}",
        failures.join("\n")
    );
    Ok(())
}
