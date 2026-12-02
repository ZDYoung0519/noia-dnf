//! Compare cold decoding and deterministic pixel fingerprints for one visible icon page.
use noia_dnf_resources::{AvatarSlot, CharacterId, DnfResources, ItemQuery};
use std::{path::PathBuf, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let r = DnfResources::open(PathBuf::from(
        std::env::args_os().nth(1).ok_or("CLIENT_ROOT")?,
    ))?;
    let items = r.query_items(&ItemQuery {
        character: Some(CharacterId::Swordman),
        slot: Some(AvatarSlot::Coat),
        weapons: Some(false),
        search: None,
    });
    let start = Instant::now();
    let mut count = 0;
    let mut hash = 0xcbf29ce484222325u64;
    for item in items.into_iter().take(84) {
        if let Some(image) = r.decode_icon(item.id)? {
            for byte in image
                .rgba
                .iter()
                .copied()
                .chain(image.width.to_le_bytes())
                .chain(image.height.to_le_bytes())
            {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
            count += 1;
        }
    }
    println!(
        "icons={count}, cold={:?}, pixels={hash:016x}",
        start.elapsed()
    );
    Ok(())
}
