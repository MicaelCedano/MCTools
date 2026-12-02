//! Imágenes en memoria: mapas de grises (códigos de barras y QR, como los
//! genera PIL) y el lienzo RGBA de la vista previa.

#[derive(Clone, Debug, PartialEq)]
pub struct GrayImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl GrayImage {
    pub fn new(width: u32, height: u32, value: u8) -> Self {
        Self { width, height, pixels: vec![value; (width * height) as usize] }
    }

    pub fn get(&self, x: u32, y: u32) -> u8 {
        self.pixels[(y * self.width + x) as usize]
    }

    /// Rectángulo relleno con coordenadas enteras inclusivas, recortado a la imagen.
    pub fn fill_rect_i(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, value: u8) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let x1 = x1.min(self.width - 1);
        let y1 = y1.min(self.height - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.pixels[(y * self.width + x) as usize] = value;
            }
        }
    }

    /// `ImageDraw.rectangle([(x0, y0), (x1, y1)], fill=v, outline=v)` con
    /// coordenadas reales: PIL convierte cada coordenada a entero truncando.
    pub fn fill_rect_pil(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, value: u8) {
        let (x0, y0, x1, y1) = (x0 as i64, y0 as i64, x1 as i64, y1 as i64);
        if x1 < x0 || y1 < y0 || x1 < 0 || y1 < 0 {
            return;
        }
        self.fill_rect_i(x0.max(0) as u32, y0.max(0) as u32, x1 as u32, y1 as u32, value);
    }

    /// Codifica como PNG en escala de grises (8 bits).
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        use image::ImageEncoder;
        enc.write_image(&self.pixels, self.width, self.height, image::ExtendedColorType::L8)
            .expect("PNG");
        out
    }
}

/// Lienzo RGBA para dibujar la vista previa de una etiqueta.
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 3]>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![[1.0, 1.0, 1.0]; (width * height) as usize] }
    }

    #[inline]
    pub fn blend(&mut self, x: i64, y: i64, color: [f32; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let p = &mut self.pixels[(y as u32 * self.width + x as u32) as usize];
        for i in 0..3 {
            p[i] = p[i] * (1.0 - a) + color[i] * a;
        }
    }

    /// Dibuja una imagen RGBA escalada al rectángulo (x, y, w, h) en píxeles del
    /// lienzo usando muestreo por área (supersampling) para que se vea nítida.
    pub fn draw_image(&mut self, img: &image::RgbaImage, x: f64, y: f64, w: f64, h: f64) {
        if w <= 0.0 || h <= 0.0 || img.width() == 0 || img.height() == 0 {
            return;
        }
        let x0 = x.floor().max(0.0) as i64;
        let y0 = y.floor().max(0.0) as i64;
        let x1 = ((x + w).ceil() as i64).min(self.width as i64);
        let y1 = ((y + h).ceil() as i64).min(self.height as i64);
        let sx = img.width() as f64 / w;
        let sy = img.height() as f64 / h;
        const SS: i64 = 3;
        for py in y0..y1 {
            for px in x0..x1 {
                let mut acc = [0f32; 3];
                let mut acc_a = 0f32;
                let mut samples = 0f32;
                for sy_i in 0..SS {
                    for sx_i in 0..SS {
                        let fx = px as f64 + (sx_i as f64 + 0.5) / SS as f64;
                        let fy = py as f64 + (sy_i as f64 + 0.5) / SS as f64;
                        samples += 1.0;
                        if fx < x || fy < y || fx >= x + w || fy >= y + h {
                            continue;
                        }
                        let ix = (((fx - x) * sx) as u32).min(img.width() - 1);
                        let iy = (((fy - y) * sy) as u32).min(img.height() - 1);
                        let p = img.get_pixel(ix, iy).0;
                        let a = p[3] as f32 / 255.0;
                        for i in 0..3 {
                            acc[i] += p[i] as f32 / 255.0 * a;
                        }
                        acc_a += a;
                    }
                }
                if acc_a > 0.0 {
                    let color = [acc[0] / acc_a, acc[1] / acc_a, acc[2] / acc_a];
                    self.blend(px, py, color, acc_a / samples);
                }
            }
        }
    }

    pub fn to_rgba(&self) -> image::RgbaImage {
        let mut img = image::RgbaImage::new(self.width, self.height);
        for (i, p) in self.pixels.iter().enumerate() {
            let x = i as u32 % self.width;
            let y = i as u32 / self.width;
            img.put_pixel(
                x,
                y,
                image::Rgba([
                    (p[0] * 255.0).round() as u8,
                    (p[1] * 255.0).round() as u8,
                    (p[2] * 255.0).round() as u8,
                    255,
                ]),
            );
        }
        img
    }
}
