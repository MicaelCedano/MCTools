//! Genera las mismas etiquetas que `python_reference.py` y compara los PDF
//! rasterizados con `pdftoppm` (Poppler) contra los PDF de la versión original.
//! Si `pdftoppm` no está instalado, la prueba se omite.

use mctools::labels::fonts::LabelFonts;
use mctools::labels::layout::{self, LabelOptions};
use mctools::labels::pdf;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rasterize(pdf: &Path, out_prefix: &Path) -> Vec<image::RgbImage> {
    let status = Command::new("pdftoppm")
        .args(["-r", "150", "-png"])
        .arg(pdf)
        .arg(out_prefix)
        .status()
        .expect("pdftoppm");
    assert!(status.success());
    let dir = out_prefix.parent().unwrap();
    let stem = out_prefix.file_name().unwrap().to_string_lossy().to_string();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.starts_with(&format!("{stem}-")) && n.ends_with(".png")
        })
        .collect();
    files.sort();
    files.iter().map(|f| image::open(f).unwrap().to_rgb8()).collect()
}

#[test]
fn pdf_equivalentes_a_la_version_original() {
    if Command::new("pdftoppm").arg("-v").output().is_err() {
        eprintln!("pdftoppm no disponible: se omite la comparación de PDF");
        return;
    }
    let g: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("tests/equivalence/golden.json")).unwrap(),
    )
    .unwrap();
    let out = root().join("tests/out");
    std::fs::create_dir_all(&out).unwrap();
    let fonts = LabelFonts::from_paths(
        &root().join("assets/fonts/LiberationSans-Bold.ttf"),
        &root().join("assets/fonts/LiberationSans-Regular.ttf"),
    );
    let logo = layout::cargar_logo(root().join("tests/equivalence/logo_test.png").to_str().unwrap());
    assert!(logo.is_some());

    let mut report = Vec::new();
    for case in g["pdfs"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let a = &case["args"];
        let opts = LabelOptions {
            fonts: fonts.clone(),
            logo: if a["logo"].as_bool().unwrap_or(false) { logo.clone() } else { None },
            fecha: Some("01/12/2026 10:30".into()),
            quitar_simbolos: true,
        };
        let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let pages = match case["kind"].as_str().unwrap() {
            "barcode" => vec![layout::barcode_page(&s("modelo"), &s("serial"), &opts)],
            "masivo" => {
                let seriales: Vec<String> =
                    a["seriales"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
                layout::barcode_batch(&s("modelo"), &seriales, &opts)
            }
            "qr" => {
                let imeis: Vec<String> =
                    a["imeis"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
                vec![layout::qr_page(&s("modelo"), &imeis, &opts)]
            }
            _ => layout::envio_pages(&s("dest"), &s("origen"), &s("destino"), a["cantidad"].as_u64().unwrap() as usize),
        };
        let rust_pdf = out.join(format!("{name}_rust.pdf"));
        std::fs::write(&rust_pdf, pdf::write_pdf(&pages)).unwrap();

        let py_imgs = rasterize(&root().join(format!("tests/equivalence/golden_pdf/{name}.pdf")), &out.join(format!("{name}_py")));
        let rs_imgs = rasterize(&rust_pdf, &out.join(format!("{name}_rs")));
        assert_eq!(py_imgs.len(), rs_imgs.len(), "{name}: número de páginas");
        for (i, (p, r)) in py_imgs.iter().zip(&rs_imgs).enumerate() {
            assert_eq!(p.dimensions(), r.dimensions(), "{name} pág {i}: tamaño");
            let total = (p.width() * p.height()) as f64;
            let mut distintos = 0usize;
            let mut max = 0u8;
            for (a, b) in p.pixels().zip(r.pixels()) {
                let d = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap();
                max = max.max(d);
                if d > 64 {
                    distintos += 1;
                }
            }
            let pct = distintos as f64 / total * 100.0;
            report.push(format!("{name} pág {i}: {pct:.4}% píxeles distintos (máx diff {max})"));
            assert!(pct < 0.05, "{name} pág {i}: {pct:.3}% píxeles distintos");
        }
    }
    eprintln!("{}", report.join("\n"));
}
