//! Extracción de IMEIs/seriales y operaciones de texto de las pestañas, con la
//! misma lógica que la versión original.

use super::pycompat::{self as py};

/// `sanitizar_serial_tableta`: quita ' ’ ‘ ` ´ " y luego `strip()`.
pub fn sanitizar_serial_tableta(s: &str) -> String {
    let limpio: String = s
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{b4}' | '"'))
        .collect();
    py::strip(&limpio).to_string()
}

/// Caracteres que dispara la limpieza automática al activar el switch.
pub fn contiene_simbolos(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{b4}' | '"'))
}

fn serial_class_con_apostrofe(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '\''
}

fn serial_class(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// Lógica de `proc_extraer_imeis` (pestaña Procesador).
/// `texto_crudo` es el contenido ya pasado por `strip()`.
pub fn procesar_imeis(texto_crudo: &str, omitir_pares: bool, quitar_simbolos: bool) -> Vec<String> {
    let texto = if quitar_simbolos {
        sanitizar_serial_tableta(texto_crudo)
    } else {
        texto_crudo.to_string()
    };

    let mut todos = py::find_imeis_regex(&texto);

    if todos.is_empty() {
        for line in py::splitlines(&texto) {
            for token in py::split_whitespace(line) {
                let cleaned: String = token.chars().filter(|c| py::is_digit(*c)).collect();
                if cleaned.chars().count() == 15 {
                    todos.push(cleaned);
                }
            }
        }
    }

    if todos.is_empty() && quitar_simbolos {
        todos = py::find_word_tokens(&texto, serial_class, 8, 22)
            .into_iter()
            .map(|s| py::upper(&s))
            .collect();
    }

    let filtrados: Vec<String> = if omitir_pares {
        todos.into_iter().step_by(2).collect()
    } else {
        todos
    };

    dedup(filtrados)
}

fn dedup(items: Vec<String>) -> Vec<String> {
    let mut vistos = std::collections::HashSet::new();
    items.into_iter().filter(|s| vistos.insert(s.clone())).collect()
}

/// `obtener_imeis_del_texto` (pestaña Código QR). `texto` es el contenido ya con `strip()`.
pub fn imeis_del_texto(texto: &str, quitar_simbolos: bool) -> Vec<String> {
    let mut out = Vec::new();
    for line in texto.split('\n') {
        let mut l = py::strip(line).to_string();
        if !l.is_empty() {
            if quitar_simbolos {
                l = sanitizar_serial_tableta(&l);
            }
            out.push(l);
        }
    }
    out
}

/// `obtener_seriales_masivos_del_texto` (pestaña Impresión Masiva).
pub fn seriales_masivos_del_texto(texto: &str, quitar_simbolos: bool) -> Vec<String> {
    let mut out = Vec::new();
    for line in texto.split('\n') {
        let mut l = py::upper(py::strip(line));
        if !l.is_empty() {
            if quitar_simbolos {
                l = py::upper(&sanitizar_serial_tableta(&l));
            }
            out.push(l);
        }
    }
    out
}

/// Contenido a insertar al pegar en la pestaña masiva (`pegar_seriales_masivos`).
/// `contenido` ya viene con `strip()`.
pub fn preparar_pegado_masivo(contenido: &str, quitar_simbolos: bool) -> String {
    if quitar_simbolos {
        contenido
            .split('\n')
            .filter(|l| !py::strip(l).is_empty())
            .map(|l| py::upper(&sanitizar_serial_tableta(l)))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        contenido.to_string()
    }
}

/// `limpiar_simbolos_masivos`: devuelve (nuevo texto, cantidad de líneas modificadas).
pub fn limpiar_simbolos_masivos(texto: &str) -> (String, usize) {
    let mut modificados = 0;
    let mut nuevas = Vec::new();
    for line in texto.split('\n') {
        let s = py::strip(line);
        if s.is_empty() {
            continue;
        }
        let limpia = py::upper(&sanitizar_serial_tableta(s));
        if limpia != s {
            modificados += 1;
        }
        nuevas.push(limpia);
    }
    (nuevas.join("\n") + "\n", modificados)
}

/// Colores de iPhone que `pegar_modelo` elimina del texto pegado (en el mismo orden).
pub const COLORES_IPHONE: &[&str] = &[
    "Pro Blue Titanium", "pro blue titanium",
    "Natural Titanium", "natural titanium",
    "White Titanium", "white titanium",
    "Black Titanium", "black titanium",
    "Space Gray", "Space Grey", "space gray", "space grey",
    "Space Black", "space black",
    "Sierra Blue", "sierra blue",
    "Deep Purple", "deep purple",
    "Rose Gold", "rose gold",
    "Product Red", "product red",
    "Titanium", "titanium",
    "Midnight", "midnight",
    "Starlight", "starlight",
    "Silver", "silver",
    "White", "white",
    "Gold", "gold",
    "Graphite", "graphite",
    "Blue", "blue",
    "Purple", "purple",
    "Red", "red",
    "Yellow", "yellow",
    "Green", "green",
    "Pink", "pink",
];

/// `pegar_modelo`: limpia colores del texto del portapapeles.
pub fn limpiar_modelo_pegado(contenido: &str) -> String {
    let mut t = py::strip(contenido).to_string();
    for color in COLORES_IPHONE {
        t = py::strip(&t.replace(color, "")).to_string();
        while t.contains("  ") {
            t = t.replace("  ", " ");
        }
    }
    t
}

/// `generar_texto_qr`.
pub fn generar_texto_qr(imeis: &[String]) -> String {
    imeis
        .iter()
        .map(|i| py::strip(i))
        .filter(|i| !i.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Patrón de seriales de importación: `\b(?=[A-Za-z0-9']*[\d])[A-Za-z0-9']{8,22}\b`.
pub fn buscar_seriales(texto: &str) -> Vec<String> {
    py::find_word_tokens(texto, serial_class_con_apostrofe, 8, 22)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procesador_basico() {
        let t = "IMEI 350123456789012 y 350123456789013\n350123456789012";
        assert_eq!(procesar_imeis(t, false, true), vec!["350123456789012", "350123456789013"]);
        assert_eq!(procesar_imeis(t, true, true), vec!["350123456789012"]);
    }

    #[test]
    fn procesador_fallback() {
        let t = "35012-34567-89012";
        assert_eq!(procesar_imeis(t, false, false), vec!["350123456789012"]);
        assert_eq!(procesar_imeis("TRG'220144785", false, true), vec!["TRG220144785"]);
    }

    #[test]
    fn modelo_pegado() {
        assert_eq!(limpiar_modelo_pegado("iPhone 15 Pro Natural Titanium"), "iPhone 15 Pro");
    }
}
