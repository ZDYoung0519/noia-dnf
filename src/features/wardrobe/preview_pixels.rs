use noia_dnf_resources::RenderedAnimation;

pub const WIDTH: u32 = 136;
pub const HEIGHT: u32 = 176;
pub const STAGE_WIDTH: u32 = 264;
pub const STAGE_HEIGHT: u32 = 224;

/// Presets use a common 1:1 scale; the stage uses 1.25:1. Never fit each character independently.
pub fn fit(animation: &RenderedAnimation) -> Result<Vec<image::RgbaImage>, String> {
    compose(animation, WIDTH, HEIGHT, 1.0, [68., 150.])
}
pub fn stage(animation: &RenderedAnimation) -> Result<Vec<image::RgbaImage>, String> {
    compose(animation, STAGE_WIDTH, STAGE_HEIGHT, 1.25, [132., 188.])
}
fn compose(
    animation: &RenderedAnimation,
    width: u32,
    height: u32,
    scale: f32,
    anchor: [f32; 2],
) -> Result<Vec<image::RgbaImage>, String> {
    if animation.width == 0
        || animation.height == 0
        || animation.origin.iter().any(|v| !v.is_finite())
    {
        return Err("Invalid preview geometry".into());
    }
    if animation.frames.len() > 128 * 1024 * 1024 / (width as usize * height as usize * 4) {
        return Err("Preview frames exceed 128 MiB".into());
    }
    animation
        .frames
        .iter()
        .map(|frame| {
            let source =
                image::RgbaImage::from_raw(animation.width, animation.height, frame.rgba.clone())
                    .ok_or("Invalid preview pixels")?;
            let mut canvas = image::RgbaImage::new(width, height);
            // Copy only the visible viewport; large weapon effects do not allocate a scaled full atlas.
            let offset = [
                (anchor[0] - animation.origin[0] * scale).round(),
                (anchor[1] - animation.origin[1] * scale).round(),
            ];
            for (x, y, pixel) in canvas.enumerate_pixels_mut() {
                let sx = ((x as f32 - offset[0]) / scale).floor() as i64;
                let sy = ((y as f32 - offset[1]) / scale).floor() as i64;
                if sx >= 0
                    && sy >= 0
                    && sx < i64::from(animation.width)
                    && sy < i64::from(animation.height)
                {
                    *pixel = *source.get_pixel(sx as u32, sy as u32);
                }
            }
            Ok(canvas)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use noia_dnf_resources::RenderedFrame;
    #[test]
    fn common_scale_preserves_height_and_ground_origin() {
        for height in [60, 120] {
            let animation = RenderedAnimation {
                width: 10,
                height,
                origin: [5., height as f32],
                frames: vec![RenderedFrame {
                    duration_ms: 100,
                    rgba: vec![255; (10 * height * 4) as usize],
                }],
            };
            let frame = stage(&animation).unwrap().remove(0);
            let ys: Vec<_> = frame
                .enumerate_pixels()
                .filter(|(_, _, p)| p[3] != 0)
                .map(|(_, y, _)| y)
                .collect();
            assert_eq!(*ys.iter().max().unwrap(), 187);
            assert_eq!(
                ys.iter().max().unwrap() - ys.iter().min().unwrap() + 1,
                height * 5 / 4
            );
        }
    }
}
