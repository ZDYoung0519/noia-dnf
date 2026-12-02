use noia_dnf_resources::{
    AvatarSlot, CharacterId, DnfResources, ItemId, ItemQuery, Outfit, SlotSelection,
};
use std::{path::PathBuf, sync::Arc};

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
        serde_json::from_str(include_str!("../../../src/wardrobe/presets.json"))?;
    assert_eq!(presets.len(), 14);
    for preset in presets {
        eprintln!("rendering preset: {}", preset.name);
        assert_eq!(preset.outfit.slots.len(), 9, "{}", preset.name);
        let preview = r.prepare_preview(&preset.outfit, "stay")?;
        assert!(!preview.frames.is_empty(), "{}", preset.name);
        let rendered = r.render_animation(&preview)?;
        assert!(!rendered.frames.is_empty(), "{}", preset.name);
    }
    Ok(())
}
