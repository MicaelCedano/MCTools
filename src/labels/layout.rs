//! Composición de las etiquetas, traducida línea por línea de las funciones de
//! ReportLab de la versión original. Todas las medidas están en puntos PDF con
//! origen abajo a la izquierda (como ReportLab). El mismo resultado se usa para
//! generar el PDF y para dibujar la vista previa, así nunca difieren.

use super::code128;
use super::fonts::{Face, LabelFonts, StdFont};
use super::qr::{self, Ecc};
use super::raster::GrayImage;
use crate::core::imei::{generar_texto_qr, sanitizar_serial_tableta};
use crate::core::pycompat as py;
use std::sync::Arc;

pub const INCH: f64 = 72.0;
pub const LABEL_WIDTH: f64 = 4.0 * INCH;
pub const LABEL_HEIGHT: f64 = 3.0 * INCH;

/// Imagen a colocar en el PDF.
#[derive(Clone)]
pub enum ImageData {
    /// Escala de grises sin transparencia (códigos de barras y QR).
    Gray(Arc<GrayImage>),
    /// Imagen en color con posible transparencia (logo).
    Rgba(Arc<image::RgbaImage>),
}

impl ImageData {
    pub fn size(&self) -> (u32, u32) {
        match self {
            ImageData::Gray(g) => (g.width, g.height),
            ImageData::Rgba(i) => (i.width(), i.height()),
        }
    }

    /// Identificador para reutilizar la misma imagen entre páginas.
    pub fn key(&self) -> usize {
        match self {
            ImageData::Gray(g) => Arc::as_ptr(g) as usize,
            ImageData::Rgba(i) => Arc::as_ptr(i) as usize,
        }
    }
}

#[derive(Clone)]
pub enum Op {
    Image { image: ImageData, x: f64, y: f64, w: f64, h: f64 },
    Text { face: Face, size: f64, x: f64, y: f64, text: String, gray: f64 },
}

#[derive(Clone)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub ops: Vec<Op>,
}

impl Page {
    fn new() -> Self {
        Self { width: LABEL_WIDTH, height: LABEL_HEIGHT, ops: Vec::new() }
    }

    fn text(&mut self, face: &Face, size: f64, x: f64, y: f64, text: &str) {
        self.ops.push(Op::Text { face: face.clone(), size, x, y, text: text.to_string(), gray: 0.0 });
    }

    fn text_gray(&mut self, face: &Face, size: f64, x: f64, y: f64, text: &str, gray: f64) {
        self.ops.push(Op::Text { face: face.clone(), size, x, y, text: text.to_string(), gray });
    }

    /// `drawCentredString`.
    fn centred(&mut self, face: &Face, size: f64, cx: f64, y: f64, text: &str) {
        let w = face.string_width(text, size);
        self.text(face, size, cx - w / 2.0, y, text);
    }

    fn image(&mut self, image: ImageData, x: f64, y: f64, w: f64, h: f64) {
        self.ops.push(Op::Image { image, x, y, w, h });
    }
}

/// Parámetros comunes a las etiquetas de código de barras y QR.
#[derive(Clone)]
pub struct LabelOptions {
    pub fonts: LabelFonts,
    /// Logo ya cargado (None si está desactivado o no existe).
    pub logo: Option<Arc<image::RgbaImage>>,
    /// Texto de fecha (None si la fecha está desactivada).
    pub fecha: Option<String>,
    pub quitar_simbolos: bool,
}

/// Fecha con el formato de la versión original.
pub fn texto_fecha_actual() -> String {
    chrono::Local::now().format("%d/%m/%Y %H:%M").to_string()
}

/// Carga un logo como lo hace PIL (`Image.open(path)`), en RGBA.
pub fn cargar_logo(path: &str) -> Option<Arc<image::RgbaImage>> {
    let p = py::strip(path);
    if p.is_empty() || !std::path::Path::new(p).exists() {
        return None;
    }
    match image::open(p) {
        Ok(img) => Some(Arc::new(img.to_rgba8())),
        Err(e) => {
            eprintln!("Error al cargar logo: {e}");
            None
        }
    }
}

fn draw_logo(page: &mut Page, logo: &Arc<image::RgbaImage>, current_y: &mut f64, gap: f64) {
    let margin_sides = 0.15 * INCH;
    let max_w = page.width - 2.0 * margin_sides;
    let max_h = 0.28 * page.height;
    let (w_px, h_px) = (logo.width() as f64, logo.height() as f64);
    let aspect = if w_px > 0.0 { h_px / w_px } else { 0.0 };
    let mut logo_w = max_w;
    let mut logo_h = logo_w * aspect;
    if logo_h > max_h {
        logo_h = max_h;
        logo_w = if aspect > 0.0 { logo_h / aspect } else { 0.0 };
    }
    *current_y -= logo_h;
    page.image(ImageData::Rgba(logo.clone()), (page.width - logo_w) / 2.0, *current_y, logo_w, logo_h);
    *current_y -= gap;
}

/// `_dibujar_etiqueta_barcode_canvas`.
pub fn barcode_page(modelo: &str, numero_serie: &str, opts: &LabelOptions) -> Page {
    let mut page = Page::new();
    let numero_serie = if opts.quitar_simbolos && !numero_serie.is_empty() {
        sanitizar_serial_tableta(numero_serie)
    } else {
        numero_serie.to_string()
    };
    let (width, height) = (page.width, page.height);
    let margin_top = 0.20 * INCH;
    let margin_sides = 0.15 * INCH;
    let margin_bottom = 0.20 * INCH;
    let mut current_y = height - margin_top;

    if let Some(logo) = &opts.logo {
        draw_logo(&mut page, logo, &mut current_y, 0.1 * INCH);
    }

    let bold = &opts.fonts.bold;
    for (texto, valor) in [
        (format!("Modelo: {modelo}"), modelo),
        (format!("IMEI: {numero_serie}"), numero_serie.as_str()),
    ] {
        if py::strip(valor).is_empty() {
            continue;
        }
        current_y -= 12.0;
        page.centred(bold, 12.0, width / 2.0, current_y, &texto);
        current_y -= 4.0;
    }

    if !numero_serie.is_empty() {
        current_y -= 0.1 * INCH;
        if let Some(bc) = code128::render(&numero_serie) {
            let (mut bc_w, mut bc_h) = (bc.width as f64, bc.height as f64);
            let max_bc_w = width - 2.0 * margin_sides;
            if bc_w > max_bc_w {
                let ratio = max_bc_w / bc_w;
                bc_w *= ratio;
                bc_h *= ratio;
            }
            current_y -= bc_h;
            page.image(ImageData::Gray(Arc::new(bc)), (width - bc_w) / 2.0, current_y, bc_w, bc_h);
            current_y -= 3.0;
            current_y -= 9.0;
            page.centred(&opts.fonts.regular, 9.0, width / 2.0, current_y, &numero_serie);
            if let Some(f) = &opts.fecha {
                page.text_gray(&opts.fonts.regular, 6.0, margin_sides + 2.0, margin_bottom - 2.0, f, 0.5);
            }
        } else {
            eprintln!("Error generando código de barras para PDF");
        }
    }
    page
}

/// `_generar_lote_etiquetas_barcode_pdf_temporal`: una página por serial.
pub fn barcode_batch(modelo: &str, seriales: &[String], opts: &LabelOptions) -> Vec<Page> {
    seriales.iter().map(|s| barcode_page(modelo, s, opts)).collect()
}

/// `_generar_etiqueta_qr_pdf_temporal`.
pub fn qr_page(modelo: &str, imeis: &[String], opts: &LabelOptions) -> Page {
    let mut page = Page::new();
    let (width, height) = (page.width, page.height);
    let margin_top = 0.20 * INCH;
    let margin_sides = 0.15 * INCH;
    let margin_bottom = 0.25 * INCH;
    let mut current_y = height - margin_top;

    if let Some(logo) = &opts.logo {
        draw_logo(&mut page, logo, &mut current_y, 0.15 * INCH);
    }

    let validos: Vec<String> = imeis
        .iter()
        .map(|i| py::strip(i).to_string())
        .filter(|i| !i.is_empty())
        .collect();
    let cantidad = validos.len();
    let bold = &opts.fonts.bold;

    if !py::strip(modelo).is_empty() {
        let texto = format!("Modelo: {modelo} - QTY {cantidad}");
        let ancho = width - 2.0 * margin_sides;
        let mut font_size = 12.0;
        if bold.string_width(&texto, 12.0) > ancho {
            for size in [11.0, 10.0, 9.0, 8.0] {
                if bold.string_width(&texto, size) <= ancho {
                    font_size = size;
                    break;
                }
            }
        }
        current_y -= 0.1 * INCH;
        current_y -= font_size;
        page.centred(bold, font_size, width / 2.0, current_y, &texto);
        current_y -= 0.05 * INCH;
    }

    if !validos.is_empty() {
        current_y -= 0.05 * INCH;
        let espacio = current_y - margin_bottom;
        let texto_qr = generar_texto_qr(&validos);
        if let Some(m) = qr::encode(&texto_qr, Ecc::L, 1) {
            let img = m.to_image(8, 4);
            let (mut qr_w, mut qr_h) = (img.width as f64, img.height as f64);
            let max_w = width - 2.0 * margin_sides;
            let max_h = espacio - 0.05 * INCH;
            let ratio_w = if qr_w > max_w { max_w / qr_w } else { 1.0 };
            let ratio_h = if qr_h > max_h { max_h / qr_h } else { 1.0 };
            let ratio = ratio_w.min(ratio_h);
            qr_w *= ratio;
            qr_h *= ratio;
            if current_y - qr_h < margin_bottom {
                let ajuste = (current_y - margin_bottom) / qr_h;
                qr_w *= ajuste;
                qr_h *= ajuste;
            }
            current_y -= qr_h;
            page.image(ImageData::Gray(Arc::new(img)), (width - qr_w) / 2.0, current_y, qr_w, qr_h);
        } else {
            eprintln!("Error generando código QR para PDF: demasiados datos");
        }
    }

    if let Some(f) = &opts.fecha {
        page.text_gray(&opts.fonts.regular, 6.0, margin_sides + 2.0, margin_bottom - 2.0, f, 0.5);
    }
    page
}

/// `_generar_google_maps_link`.
pub fn google_maps_link(ubicacion: &str) -> Option<String> {
    let u = py::strip(ubicacion);
    if u.is_empty() {
        return None;
    }
    Some(format!("https://www.google.com/maps/search/?api=1&query={}", py::quote_plus(u)))
}

/// `_dibujar_etiqueta_2x4_canvas` (etiqueta de envío).
pub fn envio_page(destinatario: &str, origen: &str, destino: &str) -> Page {
    let mut page = Page::new();
    let w = page.width;
    let h = page.height;
    let times = Face::Std(StdFont::TimesBold);
    let helv = Face::Std(StdFont::Helvetica);

    let mut y = h - 45.0;
    page.centred(&times, 14.0, w / 2.0, y, "DESTINATARIO:");
    y -= 10.0 + 14.0 * 0.9;
    let nombre = py::upper(destinatario);
    let max_ancho = w - 2.0 * 15.0;
    let mut tam = 30.0;
    while tam >= 10.0 {
        if times.string_width(&nombre, tam) <= max_ancho {
            break;
        }
        tam -= 1.0;
    }
    y -= tam * 0.9;
    page.centred(&times, tam, w / 2.0, y, &nombre);

    let destino_s = py::strip(destino);
    let ubicacion = if !destino_s.is_empty() { destino_s } else { py::strip(origen) };
    if !ubicacion.is_empty() {
        if let Some(link) = google_maps_link(ubicacion) {
            if let Some(m) = qr::encode(&link, Ecc::L, 1) {
                let img = m.to_image(3, 1);
                let size = 95.0;
                let qr_x = (w - size) / 2.0;
                let y_qr = y - tam * 0.3 - 15.0 - size;
                page.image(ImageData::Gray(Arc::new(img)), qr_x, y_qr, size, size);
                page.centred(&helv, 8.0, w / 2.0, y_qr - 10.0, "Escanear para ver envío");
            }
        }
    }
    page
}

/// `_generar_etiqueta_2x4_pdf_temporal`: `cantidad` copias.
pub fn envio_pages(destinatario: &str, origen: &str, destino: &str, cantidad: usize) -> Vec<Page> {
    let p = envio_page(destinatario, origen, destino);
    vec![p; cantidad]
}
