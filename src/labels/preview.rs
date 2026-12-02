//! Dibuja una página de etiqueta en una imagen para la vista previa.

use super::layout::{ImageData, Op, Page};
use super::raster::Canvas;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

/// Renderiza `page` con `scale` píxeles por punto.
pub fn render_page(page: &Page, scale: f64) -> image::RgbaImage {
    let w = (page.width * scale).round() as u32;
    let h = (page.height * scale).round() as u32;
    let mut canvas = Canvas::new(w, h);
    for op in &page.ops {
        match op {
            Op::Image { image, x, y, w: iw, h: ih } => {
                let px = x * scale;
                let py = (page.height - y - ih) * scale;
                let rgba = match image {
                    ImageData::Rgba(img) => (**img).clone(),
                    ImageData::Gray(g) => {
                        let mut out = image::RgbaImage::new(g.width, g.height);
                        for (i, v) in g.pixels.iter().enumerate() {
                            let xx = i as u32 % g.width;
                            let yy = i as u32 / g.width;
                            out.put_pixel(xx, yy, image::Rgba([*v, *v, *v, 255]));
                        }
                        out
                    }
                };
                canvas.draw_image(&rgba, px, py, iw * scale, ih * scale);
            }
            Op::Text { face, size, x, y, text, gray } => {
                let Ok(font) = FontRef::try_from_slice(face.raster_data()) else { continue };
                // Tamaño en píxeles: ab_glyph escala por "altura" (ascent-descent); se
                // convierte para que 1 em = size puntos, como en el PDF.
                let units = font.units_per_em().unwrap_or(1000.0);
                let height_units = font.height_unscaled();
                let px_size = (*size * scale) as f32 * height_units / units;
                let sf = font.as_scaled(PxScale::from(px_size));
                let advances = face.char_advances(text);
                let mut pen_x = x * scale;
                let baseline = (page.height - y) * scale;
                let color = [*gray as f32; 3];
                for (c, adv) in text.chars().zip(advances) {
                    let cp = c as u32;
                    let missing_std = matches!(face, super::fonts::Face::Std(_))
                        && super::fonts::cp1252(c).is_none();
                    if missing_std {
                        // Cuadro negro como el glifo de ZapfDingbats de ReportLab.
                        let side = 0.7 * size * scale;
                        for yy in 0..side as i64 {
                            for xx in 0..side as i64 {
                                canvas.blend(
                                    (pen_x + 0.05 * size * scale) as i64 + xx,
                                    (baseline - side) as i64 + yy,
                                    color,
                                    1.0,
                                );
                            }
                        }
                    } else if cp != 0x20 {
                        let gid = font.glyph_id(c);
                        let glyph = gid.with_scale_and_position(
                            sf.scale(),
                            ab_glyph::point(pen_x as f32, baseline as f32),
                        );
                        if let Some(outlined) = font.outline_glyph(glyph) {
                            let bounds = outlined.px_bounds();
                            outlined.draw(|gx, gy, cov| {
                                canvas.blend(
                                    bounds.min.x as i64 + gx as i64,
                                    bounds.min.y as i64 + gy as i64,
                                    color,
                                    cov,
                                );
                            });
                        }
                    }
                    pen_x += adv * 0.001 * size * scale;
                }
            }
        }
    }
    canvas.to_rgba()
}
