//! Compara la versión Rust con los resultados de referencia generados por la
//! versión original en Python (`tests/equivalence/python_reference.py`).

use mctools::core::{imei, importer, pyjson};
use mctools::labels::{code128, qr};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn golden() -> Value {
    let text = std::fs::read_to_string(root().join("tests/equivalence/golden.json")).expect("golden.json");
    serde_json::from_str(&text).unwrap()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

fn opt_str(v: &Value) -> Option<String> {
    v.as_str().map(|s| s.to_string())
}

#[test]
fn procesador_y_textos_identicos() {
    let g = golden();
    let mut fallos = Vec::new();
    for case in g["textos"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        // Tk devuelve el texto con "\n" final y luego se aplica strip().
        let stripped = mctools::core::pycompat::strip(input);
        for omitir in [false, true] {
            for quitar in [false, true] {
                let key = format!("{}{}", omitir as u8, quitar as u8);
                let esperado = strs(&case["procesar"][&key]);
                let obtenido = imei::procesar_imeis(stripped, omitir, quitar);
                if esperado != obtenido {
                    fallos.push(format!("procesar[{key}] {input:?}: {esperado:?} != {obtenido:?}"));
                }
            }
        }
        for quitar in [false, true] {
            let k = (quitar as u8).to_string();
            let esp = strs(&case["qr_lineas"][&k]);
            let obt = imei::imeis_del_texto(stripped, quitar);
            if esp != obt {
                fallos.push(format!("qr_lineas[{k}] {input:?}: {esp:?} != {obt:?}"));
            }
            let esp = strs(&case["masivo"][&k]);
            let obt = imei::seriales_masivos_del_texto(stripped, quitar);
            if esp != obt {
                fallos.push(format!("masivo[{k}] {input:?}: {esp:?} != {obt:?}"));
            }
        }
        let esp = case["sanitizar"].as_str().unwrap();
        let obt = imei::sanitizar_serial_tableta(input);
        if esp != obt {
            fallos.push(format!("sanitizar {input:?}: {esp:?} != {obt:?}"));
        }
    }
    assert!(fallos.is_empty(), "{} diferencias:\n{}", fallos.len(), fallos.join("\n"));
}

#[test]
fn importacion_de_archivos_identica() {
    let g = golden();
    let mut fallos = Vec::new();
    for case in g["archivos"].as_array().unwrap() {
        let name = case["file"].as_str().unwrap();
        let path = root().join("tests/equivalence/fixtures").join(name);
        let (imeis, modelo) = importer::extraer_imeis_y_modelo(&path);
        if imeis != strs(&case["imeis"]) || modelo != opt_str(&case["modelo_imeis"]) {
            fallos.push(format!("{name} imeis: {:?}/{:?} != {imeis:?}/{modelo:?}", case["imeis"], case["modelo_imeis"]));
        }
        for quitar in [false, true] {
            let (s, m) = importer::extraer_seriales_y_modelo(&path, quitar);
            let k = quitar as u8;
            if s != strs(&case[format!("seriales_{k}")]) || m != opt_str(&case[format!("modelo_seriales_{k}")]) {
                fallos.push(format!(
                    "{name} seriales_{k}: {:?}/{:?} != {s:?}/{m:?}",
                    case[format!("seriales_{k}")],
                    case[format!("modelo_seriales_{k}")]
                ));
            }
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

#[test]
fn pegar_modelo_identico() {
    for case in golden()["modelos"].as_array().unwrap() {
        assert_eq!(
            imei::limpiar_modelo_pegado(case["input"].as_str().unwrap()),
            case["output"].as_str().unwrap()
        );
    }
}

#[test]
fn code128_identico_pixel_a_pixel() {
    for case in golden()["code128"].as_array().unwrap() {
        let code = case["code"].as_str().unwrap();
        if case.get("error").is_some() {
            assert!(code128::build_modules(code).is_none(), "{code} debería fallar");
            continue;
        }
        assert_eq!(code128::build_modules(code).as_deref(), case["modules"].as_str(), "módulos de {code}");
        let img = code128::render(code).unwrap();
        assert_eq!(
            [img.width as u64, img.height as u64],
            [case["size"][0].as_u64().unwrap(), case["size"][1].as_u64().unwrap()],
            "tamaño de {code}"
        );
        let hash = format!("{:x}", Sha256::digest(&img.pixels));
        assert_eq!(hash, case["sha256"].as_str().unwrap(), "píxeles de {code}");
    }
}

#[test]
fn qr_identico_modulo_a_modulo() {
    for case in golden()["qr"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let start = case["start"].as_u64().unwrap() as usize;
        let m = qr::encode(text, qr::Ecc::L, start).expect("qr");
        assert_eq!(m.version as u64, case["version"].as_u64().unwrap(), "versión de {text:?}");
        let rows: Vec<String> = m
            .modules
            .iter()
            .map(|r| r.iter().map(|b| if *b { '1' } else { '0' }).collect())
            .collect();
        assert_eq!(rows, strs(&case["rows"]), "matriz de {text:?}");
        let img = m.to_image(case["box"].as_u64().unwrap() as u32, case["border"].as_u64().unwrap() as u32);
        let hash = format!("{:x}", Sha256::digest(&img.pixels));
        assert_eq!(hash, case["sha256"].as_str().unwrap(), "imagen de {text:?}");
    }
}

#[test]
fn json_identico_byte_a_byte() {
    for case in golden()["json"].as_array().unwrap() {
        assert_eq!(pyjson::dumps(&case["value"], true), case["ascii"].as_str().unwrap());
        assert_eq!(pyjson::dumps(&case["value"], false), case["unicode"].as_str().unwrap());
    }
}
