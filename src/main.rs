//! McTools — punto de entrada de la aplicación de escritorio.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;

use eframe::egui;
use std::path::PathBuf;

static ICON_PNG: &[u8] = include_bytes!("../logo.png");

/// `corregir_directorio_trabajo`: la carpeta del ejecutable es la carpeta de
/// trabajo, para que `etiqueta_config.json`, `destinatarios_etiquetas.json`,
/// `logo.png`, `arial.ttf`… se lean del mismo lugar que antes.
fn base_dir() -> PathBuf {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    if cfg!(debug_assertions) {
        // En desarrollo (cargo run) se usa la carpeta actual.
        return std::env::current_dir().unwrap_or(dir);
    }
    dir
}

fn icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_PNG).ok()?.resize(256, 256, image::imageops::FilterType::Lanczos3);
    let rgba = img.to_rgba8();
    Some(egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
}

fn main() -> eframe::Result<()> {
    let dir = base_dir();
    let _ = std::env::set_current_dir(&dir);
    mctools::updater::limpiar_archivos_antiguos();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("McTools v{}", mctools::VERSION))
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([1000.0, 700.0]);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    // OpenGL (glow) arranca más rápido y pesa menos; si el equipo no tiene un
    // controlador OpenGL 2+ (máquinas virtuales, escritorio remoto…), se reintenta
    // con wgpu (DirectX 12 / Vulkan, con adaptador por software si hace falta).
    let make_options = |renderer| eframe::NativeOptions {
        viewport: viewport.clone(),
        centered: true,
        renderer,
        ..Default::default()
    };
    let start = |renderer, dir: PathBuf| {
        eframe::run_native(
            "McTools",
            make_options(renderer),
            Box::new(move |cc| Ok(Box::new(ui::App::new(cc, dir)))),
        )
    };
    match start(eframe::Renderer::Glow, dir.clone()) {
        Ok(()) => Ok(()),
        Err(e) => {
            eprintln!("No se pudo iniciar con OpenGL ({e}); probando con wgpu");
            start(eframe::Renderer::Wgpu, dir)
        }
    }
}
