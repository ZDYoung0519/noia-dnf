//! Measure visible default character bounds in the client's common pixel coordinate system.
use noia_dnf_resources::{CharacterId, DnfResources, Outfit};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let resources = DnfResources::open(std::path::PathBuf::from(
        std::env::args_os().nth(1).ok_or("CLIENT_ROOT")?,
    ))?;
    for character in CharacterId::ALL {
        let mut prepared =
            resources.prepare_available_preview(&Outfit::defaults(character), "stay")?;
        prepared.frames.truncate(1);
        let animation = resources.render_animation(&prepared)?;
        let mut bounds = [animation.width, animation.height, 0, 0];
        for (i, p) in animation.frames[0]
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            if p[3] == 0 {
                continue;
            }
            let (x, y) = (i as u32 % animation.width, i as u32 / animation.width);
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x + 1),
                bounds[3].max(y + 1),
            ];
        }
        println!(
            "{}: visible={}x{}, top={}, bottom={}, origin={:?}",
            character.key(),
            bounds[2] - bounds[0],
            bounds[3] - bounds[1],
            bounds[1] as f32 - animation.origin[1],
            bounds[3] as f32 - animation.origin[1],
            animation.origin
        );
    }
    Ok(())
}
