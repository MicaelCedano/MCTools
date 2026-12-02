//! Code 128 idéntico a `python-barcode` (mismo algoritmo de cambio de juego de
//! caracteres) y a su `ImageWriter` (mismos píxeles a 300 ppp).

use super::raster::GrayImage;

const START_A: usize = 103;
const START_B: usize = 104;
const START_C: usize = 105;
const STOP: &str = "11000111010";

static CODES: [&str; 106] = [
    "11011001100", "11001101100", "11001100110", "10010011000", "10010001100", "10001001100",
    "10011001000", "10011000100", "10001100100", "11001001000", "11001000100", "11000100100",
    "10110011100", "10011011100", "10011001110", "10111001100", "10011101100", "10011100110",
    "11001110010", "11001011100", "11001001110", "11011100100", "11001110100", "11101101110",
    "11101001100", "11100101100", "11100100110", "11101100100", "11100110100", "11100110010",
    "11011011000", "11011000110", "11000110110", "10100011000", "10001011000", "10001000110",
    "10110001000", "10001101000", "10001100010", "11010001000", "11000101000", "11000100010",
    "10110111000", "10110001110", "10001101110", "10111011000", "10111000110", "10001110110",
    "11101110110", "11010001110", "11000101110", "11011101000", "11011100010", "11011101110",
    "11101011000", "11101000110", "11100010110", "11101101000", "11101100010", "11100011010",
    "11101111010", "11001000010", "11110001010", "10100110000", "10100001100", "10010110000",
    "10010000110", "10000101100", "10000100110", "10110010000", "10110000100", "10011010000",
    "10011000010", "10000110100", "10000110010", "11000010010", "11001010000", "11110111010",
    "11000010100", "10001111010", "10100111100", "10010111100", "10010011110", "10111100100",
    "10011110100", "10011110010", "11110100100", "11110010100", "11110010010", "11011011110",
    "11011110110", "11110110110", "10101111000", "10100011110", "10001011110", "10111101000",
    "10111100010", "11110101000", "11110100010", "10111011110", "10111101110", "11101011110",
    "11110101110", "11010000100", "11010010000", "11010011100",
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Charset {
    A,
    B,
    C,
}

/// Índice en el juego A (`code128.A`), incluyendo los caracteres especiales
/// ó ò ô ñ que python-barcode asigna a FNC3/FNC2/FNC4/FNC1.
fn index_a(c: char) -> Option<usize> {
    let cp = c as u32;
    match c {
        ' '..='_' => Some((cp - 32) as usize),
        '\0'..='\x1f' => Some((cp + 64) as usize),
        'ó' => Some(96),
        'ò' => Some(97),
        'ô' => Some(101),
        'ñ' => Some(102),
        _ => None,
    }
}

fn index_b(c: char) -> Option<usize> {
    let cp = c as u32;
    match c {
        ' '..='\x7f' => Some((cp - 32) as usize),
        'ó' => Some(96),
        'ò' => Some(97),
        'ô' => Some(100),
        'ñ' => Some(102),
        _ => None,
    }
}

/// `check_code`: caracteres admitidos (`code128.ALL`).
pub fn is_valid(code: &str) -> bool {
    code.chars().all(|c| index_a(c).is_some() || index_b(c).is_some())
}

struct Encoder {
    code: Vec<char>,
    charset: Charset,
    buffer: String,
}

impl Encoder {
    fn new_charset(&mut self, which: Charset) -> Vec<usize> {
        let code = match which {
            Charset::A => self.convert_special("TO_A"),
            Charset::B => self.convert_special("TO_B"),
            Charset::C => self.convert_special("TO_C"),
        };
        self.charset = which;
        vec![code]
    }

    fn convert_special(&self, name: &str) -> usize {
        match (self.charset, name) {
            (Charset::A, "TO_C") => 99,
            (Charset::A, "TO_B") => 100,
            (Charset::B, "TO_C") => 99,
            (Charset::B, "TO_A") => 101,
            (Charset::C, "TO_B") => 100,
            (Charset::C, "TO_A") => 101,
            _ => panic!("cambio de juego inválido"),
        }
    }

    fn convert(&mut self, c: char) -> Option<usize> {
        match self.charset {
            Charset::A => Some(index_a(c).expect("carácter no válido en juego A")),
            Charset::B => Some(index_b(c).expect("carácter no válido en juego B")),
            Charset::C => {
                if c == 'ñ' {
                    return Some(102);
                }
                if c.is_ascii_digit() || super::super::core::pycompat::is_digit(c) {
                    self.buffer.push(c);
                    if self.buffer.chars().count() == 2 {
                        // int(buffer): falla con dígitos que no son decimales (p.ej. '²').
                        if !self.buffer.chars().all(super::super::core::pycompat::is_decimal) {
                            panic!("invalid literal for int()");
                        }
                        let v: usize = self
                            .buffer
                            .chars()
                            .map(|d| super::super::core::pycompat::decimal_value(d) as usize)
                            .fold(0, |a, d| a * 10 + d);
                        self.buffer.clear();
                        return Some(v);
                    }
                    return None;
                }
                panic!("carácter no convertible en juego C")
            }
        }
    }

    fn maybe_switch(&mut self, pos: usize) -> Vec<usize> {
        let ch = self.code[pos];
        let next: Vec<char> = self.code[pos..(pos + 10).min(self.code.len())].to_vec();
        let look_next = || {
            let mut digits = 0;
            for c in &next {
                if super::super::core::pycompat::is_digit(*c) {
                    digits += 1;
                } else {
                    break;
                }
            }
            digits > 3
        };
        let is_digit = super::super::core::pycompat::is_digit(ch);
        let mut codes = Vec::new();
        match self.charset {
            Charset::C if !is_digit => {
                if index_b(ch).is_some() {
                    codes = self.new_charset(Charset::B);
                } else if index_a(ch).is_some() {
                    codes = self.new_charset(Charset::A);
                }
                if self.buffer.chars().count() == 1 {
                    let b = self.buffer.chars().next().unwrap();
                    self.buffer.clear();
                    if let Some(v) = self.convert(b) {
                        codes.push(v);
                    }
                }
            }
            Charset::B => {
                if look_next() {
                    codes = self.new_charset(Charset::C);
                } else if index_b(ch).is_none() && index_a(ch).is_some() {
                    codes = self.new_charset(Charset::A);
                }
            }
            Charset::A => {
                if look_next() {
                    codes = self.new_charset(Charset::C);
                } else if index_a(ch).is_none() && index_b(ch).is_some() {
                    codes = self.new_charset(Charset::B);
                }
            }
            _ => {}
        }
        codes
    }

    fn build(&mut self) -> Vec<usize> {
        let mut encoded = vec![START_C];
        for i in 0..self.code.len() {
            let sw = self.maybe_switch(i);
            encoded.extend(sw);
            let c = self.code[i];
            if let Some(v) = self.convert(c) {
                encoded.push(v);
            }
        }
        if self.buffer.chars().count() == 1 {
            let sw = self.new_charset(Charset::B);
            encoded.extend(sw);
            let b = self.buffer.chars().next().unwrap();
            self.buffer.clear();
            if let Some(v) = self.convert(b) {
                encoded.push(v);
            }
        }
        // _try_to_optimize
        if encoded.len() > 1 {
            let to = match encoded[1] {
                101 => Some(START_A),
                100 => Some(START_B),
                99 => Some(START_C),
                _ => None,
            };
            if let Some(start) = to {
                encoded.splice(0..2, [start]);
            }
        }
        encoded
    }
}

/// Devuelve la cadena de módulos ("1"/"0") igual que `Code128(code).build()[0]`,
/// o `None` si el código contiene caracteres no admitidos.
pub fn build_modules(code: &str) -> Option<String> {
    if !is_valid(code) {
        return None;
    }
    let mut enc = Encoder { code: code.chars().collect(), charset: Charset::C, buffer: String::new() };
    let mut encoded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| enc.build())).ok()?;
    let mut checksum = encoded[0];
    for (i, v) in encoded.iter().enumerate().skip(1) {
        checksum += i * v;
    }
    encoded.push(checksum % 103);
    let mut s = String::new();
    for v in encoded {
        s.push_str(CODES[v]);
    }
    s.push_str(STOP);
    s.push_str("11");
    Some(s)
}

/// Opciones fijas que usa McTools.
const MODULE_WIDTH: f64 = 0.3;
const MODULE_HEIGHT: f64 = 15.0;
const QUIET_ZONE: f64 = 6.5;
const MARGIN_TOP: f64 = 1.0;
const MARGIN_BOTTOM: f64 = 1.0;
const DPI: f64 = 300.0;

fn mm2px(mm: f64) -> f64 {
    (mm * DPI) / 25.4
}

/// Rasteriza como `ImageWriter().render(...)` con `write_text=False`.
pub fn render(code: &str) -> Option<GrayImage> {
    let line = build_modules(code)?;
    let width_mm = 2.0 * QUIET_ZONE + line.len() as f64 * MODULE_WIDTH;
    let height_mm = MARGIN_BOTTOM + MARGIN_TOP + MODULE_HEIGHT;
    let w = mm2px(width_mm) as u32;
    let h = mm2px(height_mm) as u32;
    let mut img = GrayImage::new(w, h, 255);

    // `packed`: rachas de módulos iguales.
    let bytes = line.as_bytes();
    let mut runs: Vec<(i64, u8)> = Vec::new();
    let mut count = 1i64;
    for i in 0..bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == bytes[i + 1] {
            count += 1;
        } else {
            if bytes[i] == b'1' {
                runs.push((count, 0));
            } else {
                runs.push((-count, 255));
            }
            count = 1;
        }
    }

    let ypos = MARGIN_TOP;
    let mut xpos = QUIET_ZONE;
    for (m, color) in runs {
        let width = MODULE_WIDTH * m.unsigned_abs() as f64;
        // ImageDraw.rectangle([(x0, y0), (x1, y1)]) con coordenadas reales.
        let x0 = mm2px(xpos);
        let y0 = mm2px(ypos);
        let x1 = mm2px(xpos + width) - 1.0;
        let y1 = mm2px(ypos + MODULE_HEIGHT);
        img.fill_rect_pil(x0, y0, x1, y1, color);
        xpos += width;
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digitos_en_c() {
        // 15 dígitos: C para 14 y luego B para el último.
        let m = build_modules("350123456789012").unwrap();
        assert!(m.starts_with(CODES[START_C]));
        assert!(m.ends_with("1100011101011"));
    }

    #[test]
    fn invalido() {
        assert!(build_modules("ÑANDÚ").is_none());
    }
}
