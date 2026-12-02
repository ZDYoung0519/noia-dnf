//! Inspect local action definitions and UI icon addresses without copying game assets into the app.
use noia_dnf_resources::{archive::ResourceArchive, unity::UnityAssets};
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(
        args.next()
            .ok_or("expected CLIENT_ROOT OUTPUT_DIR [TEXTURE_ADDRESS]")?,
    );
    let output = PathBuf::from(args.next().ok_or("expected OUTPUT_DIR")?);
    let aa = root.join("DNFC_Data/StreamingAssets/aa");
    fs::create_dir_all(&output)?;
    let assets = UnityAssets::open(&aa)?;
    if let Some(address) = args.next() {
        if address == "--slots" || address == "--base-icons" {
            let bases = address == "--base-icons";
            if bases {
                let resources = noia_dnf_resources::DnfResources::open(&root)?;
                for character in resources.characters() {
                    for (slot, id) in &character.base_items {
                        let item = resources.item(*id).ok_or("missing base item")?;
                        fs::write(
                            output.join(format!("{}-{}.equ", character.id.key(), slot.folder())),
                            resources.archive().read_script(&item.path)?,
                        )?;
                        println!(
                            "BASE {:?} {:?} {} {:?} icon={:?} {}",
                            character.id, slot, id.0, item.name, item.icon, item.path
                        );
                        println!(
                            "APPEARANCE {:?}",
                            resources
                                .wardrobe()
                                .appearance(character.id, *id)?
                                .iter()
                                .map(|l| &l.atlas)
                                .collect::<Vec<_>>()
                        );
                        if let Some(other) = resources.item(noia_dnf_resources::ItemId(id.0 + 1)) {
                            println!(
                                "NEXT {} {:?} {:?} {:?}",
                                other.id.0,
                                other.name,
                                other.icon,
                                resources
                                    .wardrobe()
                                    .appearance(character.id, other.id)?
                                    .iter()
                                    .map(|l| &l.atlas)
                                    .collect::<Vec<_>>()
                            );
                        }
                    }
                }
                for item in resources.items().iter().filter(|item| {
                    item.icon.as_ref().is_some_and(|s| {
                        s.starts_with("sprite/item/avatar/") && s.ends_with("/0.png")
                    })
                }) {
                    println!("ICON0 {} {:?} {:?}", item.id.0, item.name, item.icon);
                }
            }
            let mut addresses: Vec<_> = assets
                .addresses()
                .filter(|s| {
                    if bases {
                        s.starts_with("sprite/item/avatar/") && s.ends_with("/0.png")
                    } else {
                        s.starts_with("ui/atlas/equipmentslot/")
                            || s.starts_with("ui/atlas/scene/inventorypopupui/")
                    }
                })
                .collect();
            addresses.sort_unstable();
            let mut sheet = image::RgbaImage::from_pixel(
                6 * 150,
                addresses.len().div_ceil(6) as u32 * 150,
                image::Rgba([40, 44, 52, 255]),
            );
            for (i, address) in addresses.iter().enumerate() {
                let texture = match assets.decode_texture(address) {
                    Ok(texture) => texture,
                    Err(e) => {
                        eprintln!("{i:02} {address}: {e}");
                        continue;
                    }
                };
                let pixels =
                    image::RgbaImage::from_raw(texture.width, texture.height, texture.rgba)
                        .ok_or("invalid texture")?;
                pixels.save(output.join(format!("{i:02}.png")))?;
                let thumb = image::imageops::thumbnail(&pixels, 140, 140);
                image::imageops::overlay(
                    &mut sheet,
                    &thumb,
                    (i % 6 * 150 + 5) as i64,
                    (i / 6 * 150 + 5) as i64,
                );
                println!("{i:02} {address} {}x{}", pixels.width(), pixels.height());
            }
            sheet.save(output.join("sheet.png"))?;
            return Ok(());
        }
        let texture = assets.decode_texture(&address.to_string_lossy())?;
        image::save_buffer(
            output.join("texture.png"),
            &texture.rgba,
            texture.width,
            texture.height,
            image::ColorType::Rgba8,
        )?;
        return Ok(());
    }
    let mut addresses: Vec<_> = assets.addresses().collect();
    addresses.sort_unstable();
    fs::write(output.join("addresses.txt"), addresses.join("\n"))?;
    let archive = ResourceArchive::open(&aa)?;
    for (folder, name) in [("gunner", "gunner"), ("gunner", "atgunner")] {
        fs::write(
            output.join(format!("{name}.chr")),
            archive.read_script(&format!("script/character/{folder}/{name}.chr"))?,
        )?;
        for action in ["attack1", "attack2"] {
            let dir = if name == "atgunner" {
                "atanimation"
            } else {
                "animation"
            };
            fs::write(
                output.join(format!("{name}-{action}.ani")),
                archive.read_script(&format!("script/character/{folder}/{dir}/{action}.ani"))?,
            )?;
        }
    }
    Ok(())
}
