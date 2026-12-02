//! Fuentes de las etiquetas.
//!
//! Igual que la versión original: Arial y Arial Negrita se buscan primero en la
//! carpeta de trabajo y luego en `C:\Windows\Fonts`. Si no existen, el PDF usa
//! Helvetica / Helvetica-Bold (fuentes estándar de PDF). La etiqueta de envío usa
//! Times-Bold y Helvetica estándar.
//!
//! Las fuentes estándar no se incrustan en el PDF; para dibujarlas en la vista
//! previa se usan las fuentes Liberation incluidas (métricamente compatibles),
//! colocando cada letra con los anchos AFM exactos de ReportLab.

use super::afm;
use std::path::{Path, PathBuf};
use std::sync::Arc;

static LIBERATION_SANS: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf");
static LIBERATION_SANS_BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf");
static LIBERATION_SERIF_BOLD: &[u8] = include_bytes!("../../assets/fonts/LiberationSerif-Bold.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StdFont {
    TimesBold,
    Helvetica,
    HelveticaBold,
}

impl StdFont {
    pub fn base_name(self) -> &'static str {
        match self {
            StdFont::TimesBold => "Times-Bold",
            StdFont::Helvetica => "Helvetica",
            StdFont::HelveticaBold => "Helvetica-Bold",
        }
    }

    fn widths(self) -> &'static [u16; 256] {
        match self {
            StdFont::TimesBold => &afm::TIMES_BOLD,
            StdFont::Helvetica => &afm::HELVETICA,
            StdFont::HelveticaBold => &afm::HELVETICA_BOLD,
        }
    }

    fn raster_data(self) -> &'static [u8] {
        match self {
            StdFont::TimesBold => LIBERATION_SERIF_BOLD,
            StdFont::Helvetica => LIBERATION_SANS,
            StdFont::HelveticaBold => LIBERATION_SANS_BOLD,
        }
    }
}

/// Ancho del glifo de sustitución (ZapfDingbats "a71") que ReportLab usa para
/// caracteres que no existen en WinAnsi.
pub const MISSING_STD_WIDTH: f64 = 761.0;

/// Codifica un carácter a WinAnsi (cp1252).
pub fn cp1252(c: char) -> Option<u8> {
    let cp = c as u32;
    if cp < 0x80 || (0xA0..=0xFF).contains(&cp) {
        return Some(cp as u8);
    }
    let table: [(u32, u8); 27] = [
        (0x20AC, 0x80), (0x201A, 0x82), (0x0192, 0x83), (0x201E, 0x84), (0x2026, 0x85),
        (0x2020, 0x86), (0x2021, 0x87), (0x02C6, 0x88), (0x2030, 0x89), (0x0160, 0x8A),
        (0x2039, 0x8B), (0x0152, 0x8C), (0x017D, 0x8E), (0x2018, 0x91), (0x2019, 0x92),
        (0x201C, 0x93), (0x201D, 0x94), (0x2022, 0x95), (0x2013, 0x96), (0x2014, 0x97),
        (0x02DC, 0x98), (0x2122, 0x99), (0x0161, 0x9A), (0x203A, 0x9B), (0x0153, 0x9C),
        (0x017E, 0x9E), (0x0178, 0x9F),
    ];
    table.iter().find(|(u, _)| *u == cp).map(|(_, b)| *b)
}

/// Fuente TrueType cargada desde disco (Arial).
pub struct TtfFont {
    pub data: Vec<u8>,
    pub name: String,
    units_per_em: f64,
}

impl TtfFont {
    pub fn load(path: &Path, name: &str) -> Option<Self> {
        let data = std::fs::read(path).ok()?;
        let face = ttf_parser::Face::parse(&data, 0).ok()?;
        let upem = face.units_per_em() as f64;
        Some(Self { data, name: name.to_string(), units_per_em: upem })
    }

    pub fn face(&self) -> ttf_parser::Face<'_> {
        ttf_parser::Face::parse(&self.data, 0).expect("fuente válida")
    }

    /// Glifo usado para un carácter (0 si no existe; 0xA0 usa el de 0x20).
    pub fn glyph(&self, face: &ttf_parser::Face, c: char) -> u16 {
        let lookup = |c: char| face.glyph_index(c).map(|g| g.0);
        match lookup(c) {
            Some(g) => g,
            None if c == '\u{a0}' => lookup(' ').unwrap_or(0),
            None if c == ' ' => lookup('\u{a0}').unwrap_or(0),
            None => 0,
        }
    }

    /// Ancho de un glifo en milésimas de em (como `charWidths` de ReportLab).
    pub fn glyph_width(&self, face: &ttf_parser::Face, gid: u16) -> f64 {
        let adv = face
            .glyph_hor_advance(ttf_parser::GlyphId(gid))
            .unwrap_or(0) as f64;
        if self.units_per_em == 1000.0 {
            adv
        } else {
            adv * (1000.0 / self.units_per_em)
        }
    }
}

#[derive(Clone)]
pub enum Face {
    Ttf(Arc<TtfFont>),
    Std(StdFont),
}

impl Face {
    /// `stringWidth(text, font, size)` de ReportLab.
    pub fn string_width(&self, text: &str, size: f64) -> f64 {
        match self {
            Face::Ttf(f) => {
                let face = f.face();
                let w: f64 = text.chars().map(|c| f.glyph_width(&face, f.glyph(&face, c))).sum();
                w * size * 0.001
            }
            Face::Std(s) => {
                let widths = s.widths();
                let w: f64 = text
                    .chars()
                    .map(|c| match cp1252(c) {
                        Some(b) => widths[b as usize] as f64,
                        None => MISSING_STD_WIDTH,
                    })
                    .sum();
                w * size * 0.001
            }
        }
    }

    /// Anchos individuales (en milésimas de em) de cada carácter.
    pub fn char_advances(&self, text: &str) -> Vec<f64> {
        match self {
            Face::Ttf(f) => {
                let face = f.face();
                text.chars().map(|c| f.glyph_width(&face, f.glyph(&face, c))).collect()
            }
            Face::Std(s) => text
                .chars()
                .map(|c| match cp1252(c) {
                    Some(b) => s.widths()[b as usize] as f64,
                    None => MISSING_STD_WIDTH,
                })
                .collect(),
        }
    }

    /// Datos de la fuente para dibujar en la vista previa.
    pub fn raster_data(&self) -> &[u8] {
        match self {
            Face::Ttf(f) => &f.data,
            Face::Std(s) => s.raster_data(),
        }
    }
}

/// Fuentes de las etiquetas de código de barras y QR.
#[derive(Clone)]
pub struct LabelFonts {
    pub bold: Face,
    pub regular: Face,
}

/// `_obtener_ruta_fuente`: primero la carpeta actual, luego `%WINDIR%\Fonts`.
pub fn resolve_font_path(file_name: &str) -> PathBuf {
    let local = PathBuf::from(file_name);
    if local.exists() {
        return local;
    }
    if cfg!(windows) {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let sys = Path::new(&windir).join("Fonts").join(file_name);
        if sys.exists() {
            return sys;
        }
    }
    local
}

impl LabelFonts {
    /// Arial / Arial Negrita del sistema, o Helvetica estándar si no están.
    pub fn system() -> Self {
        Self::from_paths(&resolve_font_path("arialbd.ttf"), &resolve_font_path("arial.ttf"))
    }

    pub fn from_paths(bold: &Path, regular: &Path) -> Self {
        let bold = TtfFont::load(bold, "ArialBoldRegistered")
            .map(|f| Face::Ttf(Arc::new(f)))
            .unwrap_or(Face::Std(StdFont::HelveticaBold));
        let regular = TtfFont::load(regular, "ArialRegularRegistered")
            .map(|f| Face::Ttf(Arc::new(f)))
            .unwrap_or(Face::Std(StdFont::Helvetica));
        Self { bold, regular }
    }
}
