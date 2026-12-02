//! Optional CPU reference composition, independent of image encoders and UI frameworks.
use crate::{BlendMode, DnfResources, DrawCommand, Error, PreparedAnimation, Result, Texture};
use std::{collections::HashMap, sync::Arc};

pub struct RenderedFrame {
    pub duration_ms: u32,
    pub rgba: Vec<u8>,
}
pub struct RenderedAnimation {
    pub width: u32,
    pub height: u32,
    /// Position of the character origin in the output canvas; identical for every frame.
    pub origin: [f32; 2],
    pub frames: Vec<RenderedFrame>,
}

impl DnfResources {
    /// Pre-renders a supported animation on a shared canvas. Run this on a worker.
    /// Caps retained output at 128 MiB and referenced decoded textures at 256 MiB.
    pub fn render_animation(&self, preview: &PreparedAnimation) -> Result<RenderedAnimation> {
        if preview.frames.is_empty() {
            return Err(Error::invalid("cannot render an empty animation"));
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (0f32, 0f32, 0f32, 0f32);
        for c in preview.frames.iter().flat_map(|f| &f.commands) {
            let [x, y, w, h] = c.destination;
            if ![x, y, w, h].iter().all(|v| v.is_finite()) || w < 0. || h < 0. {
                return Err(Error::invalid("render destination"));
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + w);
            max_y = max_y.max(y + h);
        }
        min_x = min_x.floor() - 16.;
        min_y = min_y.floor() - 16.;
        max_x = max_x.ceil() + 16.;
        max_y = max_y.ceil() + 16.;
        let wf = max_x - min_x;
        let hf = max_y - min_y;
        if !wf.is_finite()
            || !hf.is_finite()
            || !(1.0..=8192.0).contains(&wf)
            || !(1.0..=8192.0).contains(&hf)
        {
            return Err(Error::unsupported("animation canvas exceeds 8192 pixels"));
        }
        let width = wf as u32;
        let height = hf as u32;
        let bytes = width as usize * height as usize * 4;
        if preview.frames.len() > 128 * 1024 * 1024 / bytes {
            return Err(Error::unsupported("animation RGBA output exceeds 128 MiB"));
        }
        let mut textures: HashMap<String, Arc<Texture>> = HashMap::new();
        let mut texture_bytes = 0usize;
        for c in preview.frames.iter().flat_map(|f| &f.commands) {
            if !textures.contains_key(&c.texture) {
                let t = self.decode_texture(&c.texture)?;
                texture_bytes = texture_bytes
                    .checked_add(t.rgba.len())
                    .ok_or_else(|| Error::invalid("texture byte total overflow"))?;
                if texture_bytes > 256 * 1024 * 1024 {
                    return Err(Error::unsupported(
                        "animation referenced textures exceed 256 MiB",
                    ));
                }
                textures.insert(c.texture.clone(), t);
            }
        }
        let mut frames = Vec::with_capacity(preview.frames.len());
        for f in &preview.frames {
            if f.duration_ms == 0 {
                return Err(Error::invalid("zero animation frame duration"));
            }
            let mut rgba = vec![0; bytes];
            for c in &f.commands {
                let t = textures
                    .get(&c.texture)
                    .ok_or_else(|| Error::missing(&c.texture))?;
                composite(&mut rgba, width, height, [-min_x, -min_y], c, t)?;
            }
            frames.push(RenderedFrame {
                duration_ms: f.duration_ms,
                rgba,
            });
        }
        Ok(RenderedAnimation {
            width,
            height,
            origin: [-min_x, -min_y],
            frames,
        })
    }
}

fn composite(
    out: &mut [u8],
    width: u32,
    height: u32,
    origin: [f32; 2],
    c: &DrawCommand,
    t: &Texture,
) -> Result<()> {
    let [sx, sy, w, h] = c.source_rect;
    let [dx, dy, dw, dh] = c.destination;
    if w != dw
        || h != dh
        || [sx, sy, w, h, dx, dy]
            .iter()
            .any(|v| !v.is_finite() || v.fract() != 0.)
    {
        return Err(Error::unsupported(
            "CPU compositor requires integer unscaled rectangles",
        ));
    }
    let x = dx + origin[0];
    let y = dy + origin[1];
    if sx < 0.
        || sy < 0.
        || w < 0.
        || h < 0.
        || sx + w > t.width as f32
        || sy + h > t.height as f32
        || x < 0.
        || y < 0.
        || x + w > width as f32
        || y + h > height as f32
    {
        return Err(Error::invalid(
            "texture or destination rectangle outside image",
        ));
    }
    for row in 0..h as usize {
        for col in 0..w as usize {
            let si = ((sy as usize + row) * t.width as usize + sx as usize + col) * 4;
            let di = ((y as usize + row) * width as usize + x as usize + col) * 4;
            let src = t
                .rgba
                .get(si..si + 4)
                .ok_or_else(|| Error::invalid("short source texture"))?;
            let dst = out
                .get_mut(di..di + 4)
                .ok_or_else(|| Error::invalid("short destination texture"))?;
            blend_pixel(dst, src, c.blend, c.opacity);
        }
    }
    Ok(())
}

fn blend_pixel(dst: &mut [u8], src: &[u8], blend: BlendMode, opacity: u8) {
    let sa = f32::from(src[3]) / 255. * (f32::from(opacity) / 255.);
    let da = f32::from(dst[3]) / 255.;
    let additive = matches!(blend, BlendMode::Additive);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layer_opacity_is_applied_to_straight_alpha() {
        let mut out = [0u8; 4];
        blend_pixel(&mut out, &[10, 100, 200, 255], BlendMode::Normal, 170);
        assert_eq!(out, [10, 100, 200, 170]);
        let mut out = [0, 0, 255, 255];
        blend_pixel(&mut out, &[255, 0, 0, 255], BlendMode::Normal, 128);
        assert_eq!(out, [128, 0, 127, 255]);
    }
    #[test]
    fn additive_blending_uses_alpha() {
        let mut out = [40, 40, 40, 255];
        blend_pixel(&mut out, &[100, 60, 20, 255], BlendMode::Additive, 255);
        assert_eq!(out, [140, 100, 60, 255]);
    }
}
