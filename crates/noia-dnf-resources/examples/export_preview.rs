//! Export a real client's animation commands, referenced textures and first composed frame.
use noia_dnf_resources::{
    BlendMode, CharacterId, DnfResources, ItemId, Outfit, SlotSelection, Texture,
};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 {
        return Err("usage: export_preview CLIENT_ROOT OUTPUT_DIR [fighter] [stay] [ITEM_IDS_CSV] [WEAPON_ID]".into());
    }
    let resources = DnfResources::open(PathBuf::from(&args[0]))?;
    let key = args
        .get(2)
        .map(|s| s.to_string_lossy())
        .unwrap_or("fighter".into());
    let character = CharacterId::ALL
        .into_iter()
        .find(|c| c.key() == key)
        .ok_or("unknown character")?;
    let action = args
        .get(3)
        .map(|s| s.to_string_lossy())
        .unwrap_or("stay".into());
    let mut outfit = Outfit::defaults(character);
    if let Some(ids) = args.get(4) {
        for id in ids.to_string_lossy().split(',').filter(|s| !s.is_empty()) {
            let id = ItemId(id.parse()?);
            let item = resources.item(id).ok_or("unknown item")?;
            let slot = item
                .slot
                .ok_or("ITEM_IDS_CSV must contain avatar items; use final argument for weapon")?;
            if outfit.slots.contains_key(&slot) {
                return Err("duplicate avatar slot".into());
            }
            outfit.set(slot, SlotSelection::Item(id));
        }
    }
    if let Some(id) = args.get(5) {
        outfit.set_weapon(Some(ItemId(id.to_string_lossy().parse()?)));
    }
    let animation = resources.prepare_preview(&outfit, &action)?;
    let output = PathBuf::from(&args[1]);
    std::fs::create_dir_all(output.join("textures"))?;
    let mut textures: BTreeMap<String, Arc<Texture>> = BTreeMap::new();
    for command in animation.frames.iter().flat_map(|f| &f.commands) {
        if !textures.contains_key(&command.texture) {
            textures.insert(
                command.texture.clone(),
                resources.decode_texture(&command.texture)?,
            );
        }
    }
    let mut files = BTreeMap::new();
    for (i, (address, texture)) in textures.iter().enumerate() {
        let filename = format!("textures/{i:03}.png");
        image::save_buffer(
            output.join(&filename),
            &texture.rgba,
            texture.width,
            texture.height,
            image::ColorType::Rgba8,
        )?;
        files.insert(address, filename);
    }
    let frame = animation.frame(0).ok_or("empty animation")?;
    let min_x = frame
        .commands
        .iter()
        .map(|c| c.destination[0])
        .fold(0f32, f32::min)
        .floor()
        - 16.;
    let min_y = frame
        .commands
        .iter()
        .map(|c| c.destination[1])
        .fold(0f32, f32::min)
        .floor()
        - 16.;
    let max_x = frame
        .commands
        .iter()
        .map(|c| c.destination[0] + c.destination[2])
        .fold(0f32, f32::max)
        .ceil()
        + 16.;
    let max_y = frame
        .commands
        .iter()
        .map(|c| c.destination[1] + c.destination[3])
        .fold(0f32, f32::max)
        .ceil()
        + 16.;
    let width = (max_x - min_x) as u32;
    let height = (max_y - min_y) as u32;
    if width > 8192 || height > 8192 {
        return Err("composite dimensions exceed example limit".into());
    }
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    for command in &frame.commands {
        let t = &textures[&command.texture];
        let [sx, sy, w, h] = command.source_rect;
        let [dx, dy, dw, dh] = command.destination;
        if w != dw || h != dh || [sx, sy, w, h, dx, dy].iter().any(|n| n.fract() != 0.) {
            return Err("example compositor supports integer unscaled rectangles only".into());
        }
        if sx < 0. || sy < 0. || sx + w > t.width as f32 || sy + h > t.height as f32 {
            return Err("texture/atlas dimensions disagree".into());
        }
        for y in 0..h as usize {
            for x in 0..w as usize {
                let si = ((sy as usize + y) * t.width as usize + sx as usize + x) * 4;
                let di =
                    (((dy - min_y) as usize + y) * width as usize + (dx - min_x) as usize + x) * 4;
                let src = &t.rgba[si..si + 4];
                let dst = &mut rgba[di..di + 4];
                let sa = f32::from(src[3]) / 255. * (f32::from(command.opacity) / 255.);
                let da = f32::from(dst[3]) / 255.;
                let additive = matches!(command.blend, BlendMode::Additive);
                let alpha = if additive {
                    (sa + da).min(1.)
                } else {
                    sa + da * (1. - sa)
                };
                for k in 0..3 {
                    let premul = if additive {
                        (f32::from(src[k]) * sa + f32::from(dst[k]) * da).min(255.)
                    } else {
                        f32::from(src[k]) * sa + f32::from(dst[k]) * da * (1. - sa)
                    };
                    dst[k] = if alpha > 0. {
                        (premul / alpha).clamp(0., 255.).round() as u8
                    } else {
                        0
                    };
                }
                dst[3] = (alpha * 255.).round() as u8;
            }
        }
    }
    image::save_buffer(
        output.join("first-frame.png"),
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )?;
    let report = resources.validate_outfit(&outfit);
    let manifest = serde_json::json!({"client":resources.info(),"outfit":outfit,"animation":animation,"textures":files,"validation":report,"first_frame_origin":[-min_x,-min_y]});
    std::fs::write(
        output.join("animation.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    println!(
        "{}: {} frames, {} textures, output {}",
        character.key(),
        animation.frames.len(),
        textures.len(),
        output.display()
    );
    println!(
        "Supported actions pass: {}; unsupported: {}",
        report.supported_actions_pass,
        report.unsupported_actions.len()
    );
    // The app can use exactly the same data; PNG and CPU composition are example-only.
    Ok(())
}
