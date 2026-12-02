use noia_dnf_resources::archive::ResourceArchive;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: inspect_archive CLIENT_ROOT")?;
    let archive = ResourceArchive::open(&root.join("DNFC_Data/StreamingAssets/aa"))?;
    println!(
        "scripts={} atlases={}",
        archive.script_count(),
        archive.atlas_count()
    );
    let atlas = archive.atlas("character/fighter/equipment/avatar/skin/ft_body0000.img")?;
    println!(
        "body={} frames={} pages={}",
        atlas.name,
        atlas.frames.len(),
        atlas.pages.len()
    );
    println!(
        "character definition: {} bytes",
        archive
            .read_script("script/character/fighter/fighter.chr")?
            .len()
    );
    Ok(())
}
