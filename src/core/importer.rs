//! Importación de IMEIs/seriales desde .xlsx, .csv, .tsv y .txt con la misma
//! lógica que `extraer_imeis_y_modelo_de_archivo` y
//! `extraer_seriales_y_modelo_de_archivo` de la versión original.

use super::imei::{buscar_seriales, sanitizar_serial_tableta};
use super::pycompat::{self as py};
use std::io::Read;
use std::path::Path;

const MODEL_KEYWORDS: &[&str] = &["iphone", "ipad", "samsung", "xiaomi", "redmi", "pixel"];
const NS_MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

fn parece_modelo(cell: &str) -> bool {
    let l = py::lower(cell);
    MODEL_KEYWORDS.iter().any(|kw| l.contains(kw))
}

fn extension(path: &Path) -> String {
    // os.path.splitext: la extensión es lo que sigue al último punto del nombre
    // (ignorando puntos iniciales).
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let trimmed = name.trim_start_matches('.');
    match trimmed.rfind('.') {
        Some(i) => py::lower(&trimmed[i..]),
        None => String::new(),
    }
}

/// Resultado de leer filas de un archivo: las líneas crudas y el modelo detectado.
struct Lectura {
    lines_raw: Vec<String>,
    modelo: Option<String>,
}

fn registrar_fila(lect: &mut Lectura, fila: &[String]) {
    lect.lines_raw.push(fila.join(" "));
    for cell in fila {
        let c = py::strip(cell);
        if parece_modelo(c) && lect.modelo.is_none() {
            lect.modelo = Some(c.to_string());
        }
    }
}

// ---------------------------------------------------------------------------
// XLSX (mismo recorrido que zipfile + ElementTree en la versión original)
// ---------------------------------------------------------------------------

fn is_main(node: &roxmltree::Node, local: &str) -> bool {
    node.is_element() && node.tag_name().name() == local && node.tag_name().namespace() == Some(NS_MAIN)
}

/// `''.join(t.text for t in node.findall('.//ns:t') if t.text)`
fn join_t_texts(node: &roxmltree::Node) -> String {
    let mut s = String::new();
    for d in node.descendants().skip(1) {
        if is_main(&d, "t") {
            if let Some(t) = element_text(&d) {
                s.push_str(&t);
            }
        }
    }
    s
}

/// `element.text` de ElementTree: el texto antes del primer hijo elemento.
fn element_text(node: &roxmltree::Node) -> Option<String> {
    let mut s = String::new();
    let mut any = false;
    for child in node.children() {
        if child.is_text() {
            s.push_str(child.text().unwrap_or(""));
            any = true;
        } else if child.is_element() {
            break;
        }
    }
    if any && !s.is_empty() {
        Some(s)
    } else {
        None
    }
}

fn leer_xlsx(path: &Path, lect: &mut Lectura) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let names: Vec<String> = (0..zip.len())
        .filter_map(|i| zip.by_index_raw(i).ok().map(|f| f.name().to_string()))
        .collect();

    let read_entry = |zip: &mut zip::ZipArchive<std::fs::File>, name: &str| -> Result<String, String> {
        let mut f = zip.by_name(name).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        String::from_utf8(buf).map_err(|e| e.to_string())
    };

    let mut shared: Vec<String> = Vec::new();
    if names.iter().any(|n| n == "xl/sharedStrings.xml") {
        let xml = read_entry(&mut zip, "xl/sharedStrings.xml")?;
        let doc = roxmltree::Document::parse(&xml).map_err(|e| e.to_string())?;
        for si in doc.root_element().descendants().skip(1) {
            if is_main(&si, "si") {
                shared.push(join_t_texts(&si));
            }
        }
    }

    let Some(sheet) = names.iter().find(|n| n.starts_with("xl/worksheets/sheet")).cloned() else {
        return Ok(());
    };
    let xml = read_entry(&mut zip, &sheet)?;
    let doc = roxmltree::Document::parse(&xml).map_err(|e| e.to_string())?;
    for row in doc.root_element().descendants().skip(1).filter(|n| is_main(n, "row")) {
        let mut fila: Vec<String> = Vec::new();
        for c in row.descendants().skip(1).filter(|n| is_main(n, "c")) {
            let t_attr = c.attribute("t").unwrap_or("");
            let v_node = c.children().find(|n| is_main(n, "v"));
            let mut val = String::new();
            match v_node.and_then(|v| element_text(&v)) {
                Some(text) => {
                    val = text;
                    if t_attr == "s" && !val.is_empty() && val.chars().all(py::is_digit) {
                        // int(val): falla con dígitos no decimales (igual que en Python).
                        if !val.chars().all(py::is_decimal) {
                            return Err("invalid literal for int()".into());
                        }
                        let ascii: String = val
                            .chars()
                            .map(|ch| char::from_digit(py::decimal_value(ch), 10).unwrap())
                            .collect();
                        if let Ok(idx) = ascii.parse::<usize>() {
                            if idx < shared.len() {
                                val = shared[idx].clone();
                            }
                        }
                    }
                }
                None => {
                    if let Some(is_node) = c.children().find(|n| is_main(n, "is")) {
                        val = join_t_texts(&is_node);
                    }
                }
            }
            if !val.is_empty() {
                fila.push(val);
            }
        }
        if !fila.is_empty() {
            registrar_fila(lect, &fila);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// CSV: port del lector de `_csv.c` de CPython (dialecto excel, strict=False)
// ---------------------------------------------------------------------------

#[derive(PartialEq, Clone, Copy)]
enum St {
    StartRecord,
    StartField,
    InField,
    InQuotedField,
    QuoteInQuotedField,
    EatCrnl,
}

/// Lee todas las filas como `csv.reader(lines, delimiter=delim)`.
pub fn py_csv_rows(text: &str, delim: char) -> Vec<Vec<String>> {
    const QUOTE: char = '"';
    let mut rows = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut state = St::StartRecord;
    let lines = py::file_lines(text);
    let mut idx = 0;
    loop {
        if idx >= lines.len() {
            if !field.is_empty() || state == St::InQuotedField {
                fields.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut fields));
            }
            break;
        }
        let line = lines[idx];
        idx += 1;
        // Cada carácter, seguido del marcador de fin de línea (EOL = None).
        let chars = line.chars().map(Some).chain(std::iter::once(None));
        for c in chars {
            let is_nl = matches!(c, Some('\n') | Some('\r'));
            let mut st = state;
            loop {
                match st {
                    St::StartRecord => {
                        if c.is_none() {
                            break;
                        }
                        if is_nl {
                            st = St::EatCrnl;
                            break;
                        }
                        st = St::StartField;
                        continue;
                    }
                    St::StartField => {
                        if is_nl || c.is_none() {
                            fields.push(std::mem::take(&mut field));
                            st = if c.is_none() { St::StartRecord } else { St::EatCrnl };
                        } else if c == Some(QUOTE) {
                            st = St::InQuotedField;
                        } else if c == Some(delim) {
                            fields.push(std::mem::take(&mut field));
                        } else {
                            field.push(c.unwrap());
                            st = St::InField;
                        }
                        break;
                    }
                    St::InField => {
                        if is_nl || c.is_none() {
                            fields.push(std::mem::take(&mut field));
                            st = if c.is_none() { St::StartRecord } else { St::EatCrnl };
                        } else if c == Some(delim) {
                            fields.push(std::mem::take(&mut field));
                            st = St::StartField;
                        } else {
                            field.push(c.unwrap());
                        }
                        break;
                    }
                    St::InQuotedField => {
                        if c.is_none() {
                        } else if c == Some(QUOTE) {
                            st = St::QuoteInQuotedField;
                        } else {
                            field.push(c.unwrap());
                        }
                        break;
                    }
                    St::QuoteInQuotedField => {
                        if c == Some(QUOTE) {
                            field.push(QUOTE);
                            st = St::InQuotedField;
                        } else if c == Some(delim) {
                            fields.push(std::mem::take(&mut field));
                            st = St::StartField;
                        } else if is_nl || c.is_none() {
                            fields.push(std::mem::take(&mut field));
                            st = if c.is_none() { St::StartRecord } else { St::EatCrnl };
                        } else {
                            field.push(c.unwrap());
                            st = St::InField;
                        }
                        break;
                    }
                    St::EatCrnl => {
                        if is_nl {
                        } else if c.is_none() {
                            st = St::StartRecord;
                        } else {
                            // En Python esto lanza csv.Error; con universal newlines no ocurre.
                            st = St::StartField;
                            continue;
                        }
                        break;
                    }
                }
            }
            state = st;
        }
        if state == St::StartRecord {
            rows.push(std::mem::take(&mut fields));
        }
    }
    rows
}

fn leer_csv(path: &Path, ext: &str, lect: &mut Lectura) -> Result<(), String> {
    let text = py::read_text_ignore(path).map_err(|e| e.to_string())?;
    let sample: String = text.chars().take(2048).collect();
    let delim = if ext == ".tsv" || sample.contains('\t') {
        '\t'
    } else if sample.contains(',') {
        ','
    } else {
        ';'
    };
    for row in py_csv_rows(&text, delim) {
        lect.lines_raw.push(row.join(" "));
        for cell in &row {
            let c = py::strip(cell);
            if parece_modelo(c) && lect.modelo.is_none() {
                lect.modelo = Some(c.to_string());
            }
        }
    }
    Ok(())
}

fn leer_archivo(path: &Path, detectar_modelo_en_txt: bool) -> Lectura {
    let ext = extension(path);
    let mut lect = Lectura { lines_raw: Vec::new(), modelo: None };
    let res = if ext == ".xlsx" {
        leer_xlsx(path, &mut lect)
    } else if ext == ".csv" || ext == ".tsv" {
        leer_csv(path, &ext, &mut lect)
    } else {
        match py::read_text_ignore(path) {
            Ok(text) => {
                for line in py::file_lines(&text) {
                    let cleaned = py::strip(line);
                    lect.lines_raw.push(cleaned.to_string());
                    if detectar_modelo_en_txt && parece_modelo(cleaned) && lect.modelo.is_none() {
                        lect.modelo = Some(cleaned.to_string());
                    }
                }
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    };
    if let Err(e) = res {
        eprintln!("Error al leer archivo: {e}");
    }
    lect
}

/// `extraer_imeis_y_modelo_de_archivo`.
pub fn extraer_imeis_y_modelo(path: &Path) -> (Vec<String>, Option<String>) {
    let lect = leer_archivo(path, false);
    let texto = lect.lines_raw.join("\n");
    let mut encontrados = py::find_imeis_regex(&texto);
    if encontrados.is_empty() {
        for line in &lect.lines_raw {
            let cleaned: String = line.chars().filter(|c| py::is_digit(*c)).collect();
            if cleaned.chars().count() == 15 {
                encontrados.push(cleaned);
            }
        }
    }
    let mut vistos = std::collections::HashSet::new();
    let imeis = encontrados.into_iter().filter(|i| vistos.insert(i.clone())).collect();
    (imeis, lect.modelo)
}

/// `extraer_seriales_y_modelo_de_archivo`.
pub fn extraer_seriales_y_modelo(path: &Path, quitar_simbolos: bool) -> (Vec<String>, Option<String>) {
    let lect = leer_archivo(path, true);
    let texto = lect.lines_raw.join("\n");
    let mut encontrados = buscar_seriales(&texto);
    if encontrados.is_empty() {
        for line in &lect.lines_raw {
            let cleaned = py::strip(line);
            let n = cleaned.chars().count();
            if !cleaned.is_empty() && (8..=22).contains(&n) && !cleaned.contains(' ') {
                encontrados.push(cleaned.to_string());
            }
        }
    }
    let mut vistos = std::collections::HashSet::new();
    let mut seriales = Vec::new();
    for s in encontrados {
        let proc = if quitar_simbolos { sanitizar_serial_tableta(&s) } else { s };
        let up = py::upper(&proc);
        if vistos.insert(up.clone()) {
            seriales.push(up);
        }
    }
    (seriales, lect.modelo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_basico() {
        let rows = py_csv_rows("a,\"b,c\",d\n\n\"x\"\"y\"\n\"multi\nline\",z\n", ',');
        assert_eq!(
            rows,
            vec![
                vec!["a".to_string(), "b,c".into(), "d".into()],
                vec![],
                vec!["x\"y".to_string()],
                vec!["multi\nline".to_string(), "z".into()],
            ]
        );
    }

    #[test]
    fn csv_sin_salto_final() {
        assert_eq!(py_csv_rows("a;b", ';'), vec![vec!["a".to_string(), "b".into()]]);
        assert_eq!(py_csv_rows("\"abc", ','), vec![vec!["abc".to_string()]]);
    }
}
