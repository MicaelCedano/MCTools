//! Colores y fuentes de la interfaz (los mismos de la versión CustomTkinter).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const BG: Color32 = hex(0x0F172A); // Slate-900: ventana y tarjetas
pub const PANEL: Color32 = hex(0x1E293B); // Slate-800: paneles y campos
pub const BORDER: Color32 = hex(0x334155);
pub const INPUT_BORDER: Color32 = hex(0x475569);
pub const TEXT: Color32 = hex(0xF8FAFC);
pub const MUTED: Color32 = hex(0x94A3B8);
pub const DIM: Color32 = hex(0x64748B);
pub const CYAN: Color32 = hex(0x06B6D4);
pub const CYAN_H: Color32 = hex(0x0891B2);
pub const INDIGO: Color32 = hex(0x6366F1);
pub const INDIGO_H: Color32 = hex(0x4F46E5);
pub const GREEN: Color32 = hex(0x10B981);
pub const GREEN_H: Color32 = hex(0x059669);
pub const RED: Color32 = hex(0xEF4444);
pub const RED_H: Color32 = hex(0xDC2626);
pub const TEAL: Color32 = hex(0x0F766E);
pub const TEAL_H: Color32 = hex(0x115E59);
pub const GRAY: Color32 = hex(0x334155);
pub const GRAY_H: Color32 = hex(0x475569);
pub const SKY: Color32 = hex(0x38BDF8);
pub const DOWNLOAD: Color32 = hex(0x0284C7);
pub const INFO_TEXT: Color32 = hex(0xE2E8F0);
pub const OK_BG: Color32 = hex(0x064E3B);
pub const OK_TEXT: Color32 = hex(0x34D399);
pub const WARN_BG: Color32 = hex(0x78350F);
pub const WARN_TEXT: Color32 = hex(0xFBBF24);
pub const ERR_TEXT: Color32 = hex(0xF87171);
pub const WHITE: Color32 = Color32::WHITE;
/// Texto del placeholder de las cajas de texto ("gray" en Tk).
pub const PLACEHOLDER: Color32 = hex(0x8A8F98);
/// Pista y perilla de los switches de CustomTkinter (tema oscuro).
pub const SWITCH_OFF: Color32 = hex(0x4A4D50);
pub const SWITCH_KNOB: Color32 = hex(0xD5D9DE);

static INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.otf");
static INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.otf");
static INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.otf");
static INTER_ITALIC: &[u8] = include_bytes!("../../assets/fonts/Inter-Italic.otf");

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("italic".into()))
}

/// Fuente Inter (la del diseño original) con los emojis de egui como respaldo.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallbacks: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, data) in [
        ("inter", INTER_REGULAR),
        ("inter-medium", INTER_MEDIUM),
        ("inter-bold", INTER_BOLD),
        ("inter-italic", INTER_ITALIC),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    // En Windows, Segoe UI Symbol aporta los íconos que usa la interfaz (🖨, 📥, 💾…)
    // con el mismo estilo que tenía la versión original.
    let mut extra = Vec::new();
    if cfg!(windows) {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let path = std::path::Path::new(&windir).join("Fonts").join("seguisym.ttf");
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("segoe-symbol".into(), Arc::new(FontData::from_owned(bytes)));
            extra.push("segoe-symbol".to_string());
        }
    }
    let family = |main: &str| {
        let mut v = vec![main.to_string()];
        v.extend(extra.iter().cloned());
        v.extend(fallbacks.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, family("inter"));
    fonts.families.insert(FontFamily::Name("medium".into()), family("inter-medium"));
    fonts.families.insert(FontFamily::Name("bold".into()), family("inter-bold"));
    fonts.families.insert(FontFamily::Name("italic".into()), family("inter-italic"));
    ctx.set_fonts(fonts);

    ctx.style_mut(|style| {
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = PANEL;
        v.override_text_color = None;
        v.selection.bg_fill = hex(0x1F6AA5);
        v.selection.stroke.color = TEXT;
        v.text_cursor.stroke.color = TEXT;
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.inactive.fg_stroke.color = TEXT;
        v.widgets.hovered.fg_stroke.color = TEXT;
        v.widgets.active.fg_stroke.color = TEXT;
        v.window_stroke.color = BORDER;
        style.spacing.item_spacing = egui::vec2(0.0, 0.0);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = false;
        style.text_styles.insert(egui::TextStyle::Body, regular(12.0));
        style.text_styles.insert(egui::TextStyle::Button, bold(11.0));
    });
}
