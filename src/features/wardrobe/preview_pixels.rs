use noia_dnf_resources::RenderedAnimation;

pub const WIDTH: u32 = 136;
pub const HEIGHT: u32 = 176;

/// One shared transform per animation keeps motion stable inside the same area as preset cards.
pub fn fit(animation: &RenderedAnimation) -> Result<Vec<image::RgbaImage>, String> {
    let mut bounds = [animation.width, animation.height, 0, 0];
    for frame in &animation.frames {
        for (index, pixel) in frame.rgba.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] != 0 {
                let x = index as u32 % animation.width;
                let y = index as u32 / animation.width;
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x + 1),
                    bounds[3].max(y + 1),
                ];
            }
        }
    }
    if bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
        return Err("Empty preview image".into());
    }
    let width = bounds[2] - bounds[0];
    let height = bounds[3] - bounds[1];
    let scale = (128. / width as f32).min(164. / height as f32).min(2.);
    let size = [
        (width as f32 * scale).round().max(1.) as u32,
        (height as f32 * scale).round().max(1.) as u32,
    ];
    animation
        .frames
        .iter()
        .map(|frame| {
            let source =
                image::RgbaImage::from_raw(animation.width, animation.height, frame.rgba.clone())
                    .ok_or("Invalid preview pixels")?;
            let crop =
                image::imageops::crop_imm(&source, bounds[0], bounds[1], width, height).to_image();
            let fitted = image::imageops::resize(
                &crop,
                size[0],
                size[1],
                image::imageops::FilterType::Nearest,
            );
            let mut canvas = image::RgbaImage::new(WIDTH, HEIGHT);
            image::imageops::overlay(
                &mut canvas,
                &fitted,
                ((WIDTH - size[0]) / 2).into(),
                (170 - size[1]).into(),
            );
            Ok(canvas)
        })
        .collect()
}
