//! Utilidades que reproducen exactamente el comportamiento de Python 3 usado por
//! la versión original (str.strip, str.split, str.splitlines, str.isdigit,
//! límites de palabra `\b` de `re`, lectura de texto con `errors='ignore'`...).
//!
//! La versión original está escrita en Python y varios resultados dependen de
//! esos detalles (por ejemplo qué caracteres cuentan como "dígito" o como
//! "espacio"). Para que los resultados sean idénticos, se usan tablas Unicode
//! generadas directamente desde Python (ver `tools/gen_unicode_tables.py`).

use super::unitables::{ALNUM, DECIMAL, DIGIT, SPACE};

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let cp = c as u32;
    table
        .binary_search_by(|&(lo, hi)| {
            if cp < lo {
                std::cmp::Ordering::Greater
            } else if cp > hi {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `str.isspace()` de Python.
pub fn is_space(c: char) -> bool {
    if c.is_ascii() {
        return matches!(c, '\t' | '\n' | '\x0b' | '\x0c' | '\r' | '\x1c'..='\x1f' | ' ');
    }
    in_table(SPACE, c)
}

/// `str.isdigit()` de Python (incluye superíndices, dígitos encerrados, etc.).
pub fn is_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    in_table(DIGIT, c)
}

/// `str.isdecimal()` de Python; equivale a `\d` en las expresiones regulares de `re`.
pub fn is_decimal(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    in_table(DECIMAL, c)
}

/// Valor numérico de un dígito decimal Unicode (`int()` de Python).
pub fn decimal_value(c: char) -> u32 {
    let cp = c as u32;
    for &(lo, hi) in DECIMAL {
        if cp >= lo && cp <= hi {
            return (cp - lo) % 10;
        }
    }
    0
}

/// Carácter de palabra (`\w`) para `re` de Python: `isalnum()` o `_`.
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    in_table(ALNUM, c)
}

/// `str.strip()` sin argumentos.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `str.split()` sin argumentos.
pub fn split_whitespace(s: &str) -> Vec<&str> {
    s.split(is_space).filter(|t| !t.is_empty()).collect()
}

/// `str.splitlines()` sin argumentos.
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes: Vec<(usize, char)> = s.char_indices().collect();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let (pos, c) = bytes[i];
        let is_break = matches!(
            c,
            '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if is_break {
            out.push(&s[start..pos]);
            let mut next = pos + c.len_utf8();
            if c == '\r' && i + 1 < bytes.len() && bytes[i + 1].1 == '\n' {
                next += 1;
                i += 1;
            }
            start = next;
        }
        i += 1;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// `str.upper()`.
pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// `str.lower()`.
pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Decodifica bytes como `open(..., encoding='utf-8', errors='ignore')`:
/// descarta las secuencias inválidas (no las reemplaza).
pub fn decode_utf8_ignore(mut bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    loop {
        match std::str::from_utf8(bytes) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(std::str::from_utf8(&bytes[..valid]).unwrap());
                match e.error_len() {
                    Some(n) => bytes = &bytes[valid + n..],
                    None => break,
                }
            }
        }
    }
    out
}

/// Aplica la traducción de "universal newlines" del modo texto de Python
/// (`\r\n` y `\r` se convierten en `\n`).
pub fn universal_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Lee un archivo como texto, igual que `open(path, 'r', encoding='utf-8', errors='ignore').read()`.
pub fn read_text_ignore(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(universal_newlines(&decode_utf8_ignore(&bytes)))
}

/// Itera las líneas como `for line in f:` (cada línea conserva su `\n`).
pub fn file_lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// `urllib.parse.quote_plus` con los valores por defecto.
pub fn quote_plus(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => out.push(*b as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

/// Busca coincidencias de un patrón del tipo
/// `\b(?=[CLASE]*\d)[CLASE]{min,max}\b` con la semántica exacta de `re.findall`.
pub fn find_word_tokens(
    text: &str,
    class: impl Fn(char) -> bool,
    min: usize,
    max: usize,
) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let word_at = |i: isize| -> bool {
        if i < 0 || i as usize >= n {
            false
        } else {
            is_word(chars[i as usize])
        }
    };
    let boundary = |i: usize| -> bool { word_at(i as isize - 1) != word_at(i as isize) };
    let mut out = Vec::new();
    let mut i = 0usize;
    while i <= n {
        let mut matched: Option<usize> = None;
        if boundary(i) {
            // Longitud de la racha de caracteres de la clase desde i.
            let mut run = 0usize;
            while i + run < n && class(chars[i + run]) {
                run += 1;
            }
            // Lookahead: existe un \d tras cero o más caracteres de la clase.
            let lookahead = (0..run).any(|k| is_decimal(chars[i + k]))
                || (i + run < n && is_decimal(chars[i + run]));
            if lookahead && run >= min {
                let mut len = run.min(max);
                while len >= min {
                    if boundary(i + len) {
                        matched = Some(len);
                        break;
                    }
                    len -= 1;
                }
            }
        }
        match matched {
            Some(len) => {
                out.push(chars[i..i + len].iter().collect());
                i += len;
            }
            None => i += 1,
        }
    }
    out
}

/// `re.findall(r'\b\d{15}\b', text)`.
pub fn find_imeis_regex(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        if is_word(chars[i]) {
            let start = i;
            while i < n && is_word(chars[i]) {
                i += 1;
            }
            // La palabra completa debe ser exactamente 15 dígitos decimales:
            // `\b` antes y después impide coincidir dentro de una palabra más larga.
            // Excepción: una palabra más larga cuyo prefijo de 15 decimales termina en
            // un carácter que no es de palabra no existe, porque la palabra es maximal.
            let word = &chars[start..i];
            if word.len() == 15 && word.iter().all(|c| is_decimal(*c)) {
                out.push(word.iter().collect());
            }
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_and_split() {
        assert_eq!(strip("\x1c  hola \u{3000}"), "hola");
        assert_eq!(split_whitespace(" a  b\tc "), vec!["a", "b", "c"]);
        assert_eq!(splitlines("a\r\nb\rc\nd\x0be"), vec!["a", "b", "c", "d", "e"]);
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert_eq!(splitlines(""), Vec::<&str>::new());
    }

    #[test]
    fn imeis() {
        assert_eq!(
            find_imeis_regex("x 350123456789012, 3501234567890123 a350123456789012"),
            vec!["350123456789012"]
        );
    }

    #[test]
    fn serial_tokens() {
        let c = |c: char| c.is_ascii_alphanumeric() || c == '\'';
        assert_eq!(find_word_tokens("TRG'220144785", c, 8, 22), vec!["TRG'220144785"]);
        assert_eq!(find_word_tokens("abcdefgh", c, 8, 22), Vec::<String>::new());
    }

    #[test]
    fn quote() {
        assert_eq!(quote_plus("a b/ñ"), "a+b%2F%C3%B1");
    }
}
