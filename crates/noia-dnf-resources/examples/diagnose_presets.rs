//! Produce a local report and partial rest-frame previews without repairing or replacing assets.
use noia_dnf_resources::{
    AppearanceLayer, AvatarSlot, DnfResources, DrawCommand, Outfit, PreparedAnimation,
    SlotSelection,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path};

#[derive(Deserialize)]
struct Preset {
    name: String,
    outfit: Outfit,
}

fn preview(
    r: &DnfResources,
    outfit: &Outfit,
    output: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut prepared = r.prepare_preview(outfit, "rest")?;
    prepared.frames.truncate(1);
    save_frame(r, &prepared, output)
}

fn save_frame(
    r: &DnfResources,
    prepared: &PreparedAnimation,
    output: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let rendered = r.render_animation(prepared)?;
    let pixels = image::RgbaImage::from_raw(
        rendered.width,
        rendered.height,
        rendered.frames[0].rgba.clone(),
    )
    .ok_or("invalid frame")?;
    let mut bounds = [pixels.width(), pixels.height(), 0, 0];
    for (x, y, pixel) in pixels.enumerate_pixels() {
        if pixel[3] != 0 {
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x + 1),
                bounds[3].max(y + 1),
            ];
        }
    }
    if bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
        return Err("empty rest frame".into());
    }
    image::imageops::crop_imm(
        &pixels,
        bounds[0],
        bounds[1],
        bounds[2] - bounds[0],
        bounds[3] - bounds[1],
    )
    .to_image()
    .save(output)?;
    Ok(())
}

// Explicit diagnostic experiment: keep existing layers of the failed items.
// Does not change the resource facade's strict policy or infer replacement paths.
fn retained_preview(
    r: &DnfResources,
    partial: &Outfit,
    layers: &[AppearanceLayer],
    output: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut prepared = r.prepare_preview(partial, "rest")?;
    prepared.frames.truncate(1);
    let frame = &mut prepared.frames[0];
    let body = frame
        .commands
        .iter()
        .find(|c| c.layer == "skin")
        .ok_or("missing body anchor")?;
    let body_atlas = r.archive().atlas(&body.atlas)?;
    let body_frame = body_atlas
        .frames
        .iter()
        .find(|f| f.index == frame.atlas_frame)
        .ok_or("missing body frame")?;
    let pose = [
        body.destination[0] - body_frame.offset_x as f32,
        body.destination[1] - body_frame.offset_y as f32,
    ];
    for layer in layers {
        let atlas = r.archive().atlas(&layer.atlas)?;
        if atlas.pages.len() != 1 || atlas.scale != 1. {
            return Err("unsupported diagnostic atlas layout".into());
        }
        let page = &atlas.pages[0];
        let f = atlas
            .frames
            .iter()
            .find(|f| f.index == frame.atlas_frame)
            .ok_or("missing rest frame in retained layer")?;
        if page.path.is_empty()
            || f.w == 0.
            || f.h == 0.
            || (f.w == 1. && f.h == 1. && (f.x < 0. || f.y < 0.))
        {
            continue;
        }
        let texture = page.path.replace('\\', "/").to_lowercase();
        frame.commands.push(DrawCommand {
            layer: layer.id.clone(),
            item: layer.item,
            texture: texture
                .strip_prefix("assets/bundle/")
                .unwrap_or(&texture)
                .into(),
            atlas: layer.atlas.clone(),
            atlas_frame: f.index,
            linked_frame: (f.link >= 0).then_some(f.link),
            source_rect: [f.x, page.height as f32 - f.y - f.h, f.w, f.h],
            destination: [
                pose[0] + f.offset_x as f32,
                pose[1] + f.offset_y as f32,
                f.w,
                f.h,
            ],
            order: layer.order,
            blend: layer.blend,
            opacity: layer.opacity,
        });
    }
    frame.commands.sort_by_key(|c| c.order);
    save_frame(r, &prepared, output)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("usage: diagnose_presets CLIENT_ROOT PRESETS_JSON OUTPUT_DIR".into());
    }
    let r = DnfResources::open(Path::new(&args[0]))?;
    let presets: Vec<Preset> = serde_json::from_slice(&fs::read(&args[1])?)?;
    let output = Path::new(&args[2]);
    fs::create_dir_all(output)?;
    let mut rows = Vec::new();
    let mut defaults = std::collections::HashSet::new();
    for (index, preset) in presets.into_iter().enumerate() {
        let mut partial = preset.outfit.clone();
        let mut parts = Vec::new();
        let mut retained = Vec::new();
        for (slot, selection) in &preset.outfit.slots {
            let id = match selection {
                SlotSelection::Item(id) => Some(*id),
                SlotSelection::Default => r
                    .characters()
                    .iter()
                    .find(|c| c.id == preset.outfit.character)
                    .and_then(|c| c.base_items.get(slot))
                    .copied(),
                SlotSelection::Empty => None,
            };
            let Some(id) = id else {
                continue;
            };
            let item = r.item(id).ok_or("missing item")?;
            let layers = r
                .wardrobe()
                .appearance_references(preset.outfit.character, id)?;
            let mut missing = false;
            let references = layers.iter().map(|layer| {
                let present = r.archive().contains_atlas(&layer.atlas);
                missing |= !present;
                let stem = layer.atlas.strip_suffix(".img").unwrap_or(&layer.atlas);
                let prefix = &stem[..stem.len().saturating_sub(1)];
                let mut siblings = r.archive().atlas_paths().filter(|p| p.starts_with(prefix)).collect::<Vec<_>>();
                siblings.sort_unstable();
                json!({"path":layer.atlas,"present":present,"layer":layer.id,"sourceOffset":layer.source_offset,"siblings":siblings})
            }).collect::<Vec<_>>();
            let mut icon: Option<String> = None;
            let mut icon_error: Option<String> = None;
            if missing {
                retained.extend(
                    layers
                        .iter()
                        .filter(|l| r.archive().contains_atlas(&l.atlas))
                        .cloned(),
                );
                assert_ne!(*slot, AvatarSlot::Skin, "diagnostic cannot remove body");
                partial.set(*slot, SlotSelection::Empty);
                match r.decode_icon(id) {
                    Ok(Some(t)) => {
                        let name = format!("icon-{}.png", id.0);
                        image::save_buffer(
                            output.join(&name),
                            &t.rgba,
                            t.width,
                            t.height,
                            image::ColorType::Rgba8,
                        )?;
                        icon = Some(name);
                    }
                    Ok(None) => icon_error = Some("物品没有图标引用".into()),
                    Err(e) => icon_error = Some(e.to_string()),
                }
            }
            parts.push(json!({"slot":slot,"id":id,"name":item.name,"script":item.path,"references":references,"missing":missing,"icon":icon,"iconError":icon_error}));
        }
        let name = format!("partial-{index}.png");
        let result = preview(&r, &partial, &output.join(&name));
        let (preview_file, preview_error) = match result {
            Ok(()) => (Some(name), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let retained_file = format!("retained-{index}.png");
        let (retained_file, retained_error) =
            match retained_preview(&r, &partial, &retained, &output.join(&retained_file)) {
                Ok(()) => (Some(retained_file), None),
                Err(e) => (None, Some(e.to_string())),
            };
        let default = format!("default-{}.png", preset.outfit.character.key());
        if defaults.insert(preset.outfit.character.key()) {
            preview(
                &r,
                &Outfit::defaults(preset.outfit.character),
                &output.join(&default),
            )?;
        }
        let missing_count = parts
            .iter()
            .flat_map(|p| p["references"].as_array().unwrap())
            .filter(|p| p["present"] == false)
            .count();
        eprintln!("{}: {missing_count} absent atlas references", preset.name);
        rows.push(json!({"name":preset.name,"character":preset.outfit.character,"parts":parts,"partialPreview":preview_file,"previewError":preview_error,"defaultPreview":default,"outfit":preset.outfit,"missingCount":missing_count,"retainedPreview":retained_file,"retainedError":retained_error,"retainedLayers":retained.iter().map(|l| &l.atlas).collect::<Vec<_>>()}));
    }
    let paths = rows
        .iter()
        .flat_map(|p| p["parts"].as_array().unwrap())
        .flat_map(|p| p["references"].as_array().unwrap())
        .filter(|p| p["present"] == false)
        .map(|p| p["path"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    let generated = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let report: Value = json!({"generatedAtUnixSeconds":generated,"scope":"patch_main/dnfatlasbin_header.bytes","missingPaths":paths,"presets":rows});
    fs::write(
        output.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
