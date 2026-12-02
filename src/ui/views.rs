//! Dibujo de la interfaz: panel de controles (izquierda) y panel de vista previa
//! / resultados (derecha), con las mismas medidas y colores que la versión original.

use super::app::{App, Tab, PLACEHOLDER_MASIVO, PLACEHOLDER_PROC, PLACEHOLDER_QR, TABS};
use super::dialogs;
use super::theme::{self, *};
use super::update::{Notice, Status};
use super::widgets::{self, Btn};
use eframe::egui::{self, vec2, Align, Frame, Key, Layout, Margin, Modifiers, Stroke, Ui};
use mctools::labels::preview;
use mctools::printing;
use mctools::updater;
use std::time::Duration;

/// Tamaño máximo de la vista previa (PREVIEW_MAX_WIDTH x PREVIEW_MAX_HEIGHT).
const PREVIEW_MAX: egui::Vec2 = egui::Vec2::new(440.0, 330.0);

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.updater.tick();
        for n in self.updater.take_notices() {
            match n {
                Notice::Info(t, m) => dialogs::info(&t, &m),
                Notice::Error(t, m) => dialogs::error(&t, &m),
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            // Si hay una actualización descargada, se instala al cerrar (como antes).
            if let Status::Ready(path) = self.updater.status() {
                self.cleanup_temp_files();
                if let Err(e) = updater::install_and_restart(&path) {
                    dialogs::error("Error de Instalación", &format!("No se pudo instalar la actualización:\n{e}"));
                }
            }
        }

        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::P)) {
            self.imprimir();
        }

        let tab_names: Vec<&str> = TABS.iter().map(|(n, _)| *n).collect();
        let panel_w = (widgets::segmented_width(ctx, &tab_names) + 56.0).max(380.0);

        egui::SidePanel::left("controls")
            .exact_width(panel_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, BORDER)))
            .show(ctx, |ui| self.controls(ui, &tab_names));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::same(25)))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(16)
                    .inner_margin(Margin::same(20))
                    .show(ui, |ui| {
                        let size = ui.available_size();
                        ui.set_min_size(size);
                        match self.tab {
                            Tab::Procesador => self.procesador_output(ui),
                            Tab::Config => self.config_output(ui),
                            _ => self.preview_panel(ui),
                        }
                    });
            });

        self.history_modal(ctx);
        self.save_dest_modal(ctx);

        if let Some(t) = self.proc_copied_at {
            if t.elapsed() >= Duration::from_millis(1500) {
                self.proc_copied_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let busy = self.updater.is_busy();
        ctx.request_repaint_after(if busy { Duration::from_millis(150) } else { Duration::from_secs(1) });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cleanup_temp_files();
    }
}

impl App {
    // ==================================================================
    // Panel izquierdo
    // ==================================================================

    fn controls(&mut self, ui: &mut Ui, tab_names: &[&str]) {
        Frame::new().inner_margin(Margin { left: 20, right: 20, top: 20, bottom: 5 }).show(ui, |ui| {
            self.header(ui);
        });

        Frame::new().inner_margin(Margin { left: 15, right: 15, top: 22, bottom: 0 }).show(ui, |ui| {
            let current = TABS.iter().position(|(_, t)| *t == self.tab).unwrap_or(0);
            if let Some(i) = widgets::segmented(ui, tab_names, current) {
                let nuevo = TABS[i].1;
                if nuevo != self.tab {
                    self.tab = nuevo;
                    if nuevo == Tab::Config {
                        self.es_sumatra_configurado();
                    }
                }
            }
        });

        let footer_h = 34.0;
        ui.add_space(14.0);
        egui::ScrollArea::vertical()
            .id_salt("controls_scroll")
            .max_height((ui.available_height() - footer_h).max(50.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                Frame::new().inner_margin(Margin { left: 27, right: 27, top: 0, bottom: 4 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.tab {
                        Tab::Procesador => self.tab_procesador(ui),
                        Tab::Barcode => self.tab_barcode(ui),
                        Tab::Masivo => self.tab_masivo(ui),
                        Tab::Qr => self.tab_qr(ui),
                        Tab::Envio => self.tab_envio(ui),
                        Tab::Config => self.tab_config(ui),
                    }
                });
            });
        let rest = ui.available_height() - footer_h;
        if rest > 0.0 {
            ui.add_space(rest);
        }
        Frame::new().inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 15 }).show(ui, |ui| {
            widgets::label(ui, "Hecho por Micael", theme::italic(10.0), DIM);
        });
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            widgets::label(ui, "McTools", theme::bold(24.0), CYAN);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                widgets::badge(ui, &format!("v{}", mctools::VERSION), theme::bold(10.0), GRAY, MUTED, 18.0, 40.0);
            });
            ui.vertical(|ui| {
                ui.add_space(6.0);
                self.update_button(ui);
            });
        });
        ui.add_space(6.0);
        widgets::label(ui, "Herramientas de IMEI y Etiquetas", theme::regular(12.0), MUTED);
        if let Status::Downloading { progress, .. } = self.updater.status() {
            ui.add_space(6.0);
            widgets::progress_bar(ui, progress);
        }
    }

    fn update_button(&mut self, ui: &mut Ui) {
        let (text, fill, hover, color, enabled) = match self.updater.display_status() {
            Status::Idle => ("Buscar act.".to_string(), GRAY, GRAY_H, TEXT, true),
            Status::Checking { .. } => ("Buscando...".to_string(), GRAY, GRAY_H, TEXT, false),
            Status::UpToDate => ("Al día".to_string(), GREEN, GRAY_H, TEXT, true),
            Status::NewNoExe(v) => (format!("¡Nueva v{v}!"), RED, GRAY_H, TEXT, true),
            Status::Downloading { percent, .. } => (format!("Descargando {percent}%"), DOWNLOAD, DOWNLOAD, TEXT, false),
            Status::Ready(_) => ("✨ Instalar ahora".to_string(), GREEN, GREEN_H, WHITE, true),
        };
        let clicked = Btn::gray(&text)
            .colors(fill, hover, color)
            .size(10.0, 22.0)
            .width(110.0)
            .radius(6)
            .enabled(enabled)
            .show(ui)
            .clicked();
        if clicked {
            if let Status::Ready(path) = self.updater.status() {
                self.cleanup_temp_files();
                if let Err(e) = updater::install_and_restart(&path) {
                    dialogs::error("Error de Instalación", &format!("No se pudo instalar la actualización:\n{e}"));
                }
            } else {
                self.updater.check(true);
            }
        }
    }

    // ---------------- Tarjetas compartidas ----------------

    fn modelo_card(&mut self, ui: &mut Ui) {
        widgets::card(ui, |ui| {
            widgets::field_title(ui, "Modelo");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = ui.available_width() - 68.0;
                widgets::combo(ui, "modelo", &mut self.modelo, &self.modelos, true, w);
                if Btn::gray("Pegar").width(60.0).show(ui).clicked() {
                    self.pegar_modelo();
                }
            });
        });
    }

    fn quitar_switch(&mut self, ui: &mut Ui, font: egui::FontId) {
        let color = if self.quitar_simbolos { GREEN } else { DIM };
        if widgets::switch(ui, &mut self.quitar_simbolos, "Quitar símbolo (') tabletas (ej. TRG')", color, font, GREEN) {
            self.al_cambiar_quitar_simbolos();
        }
    }

    fn logo_card(&mut self, ui: &mut Ui) {
        Frame::new()
            .fill(BG)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                ui.allocate_ui_with_layout(vec2(w, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    widgets::label(ui, "Logo en Etiqueta", theme::bold(11.0), MUTED);
                    let rest = ui.available_width() - 110.0;
                    if rest > 0.0 {
                        ui.add_space(rest);
                    }
                    let (text, color) = if self.logo_enabled { ("Activado", GREEN) } else { ("Desactivado", DIM) };
                    if widgets::switch(ui, &mut self.logo_enabled, text, color, theme::bold(10.0), GREEN) {
                        self.al_cambiar_switch_logo();
                    }
                });
            });
    }

    // ---------------- Pestaña Procesador ----------------

    fn tab_procesador(&mut self, ui: &mut Ui) {
        ui.add_space(5.0);
        widgets::card(ui, |ui| {
            widgets::field_title(ui, "Pega aquí el texto con IMEIs:");
            let r = widgets::textbox(ui, "proc", &mut self.proc_input, PLACEHOLDER_PROC, 180.0);
            if r.changed() && self.proc_input.trim().is_empty() {
                self.proc_copy_enabled = false;
            }
        });
        if self.proc_focus_input {
            self.proc_focus_input = false;
            ui.memory_mut(|m| m.request_focus(widgets::textbox_id("proc")));
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(5.0);
            if widgets::checkbox(ui, &mut self.proc_omit, "Omitir IMEIs en posiciones pares\n(procesar 1°, 3°, 5°...)") {
                self.proc_extraer_imeis();
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(5.0);
            if widgets::checkbox(ui, &mut self.quitar_simbolos, "Quitar símbolo (') de tabletas (ej. TRG' → TRG)") {
                self.al_cambiar_quitar_simbolos();
            }
        });
        ui.add_space(20.0);
        if Btn::primary("Extraer IMEIs Únicos", INDIGO, INDIGO_H).show(ui).clicked() {
            self.proc_extraer_imeis();
        }
        ui.add_space(8.0);
        let clicks = widgets::row(ui, 3, 4.0, |ui, i, w| {
            let b = match i {
                0 => Btn::gray("Limpiar Todo"),
                1 => Btn::gray("📥 Cargar Excel").colors(GREEN, GREEN_H, WHITE),
                _ => Btn::gray("Ver Historial"),
            };
            b.width(w).show(ui).clicked()
        });
        if clicks[0] {
            self.proc_limpiar_campos();
        }
        if clicks[1] {
            self.proc_importar_archivo();
        }
        if clicks[2] {
            self.history_open = true;
        }
    }

    // ---------------- Pestaña Código de Barras ----------------

    fn tab_barcode(&mut self, ui: &mut Ui) {
        ui.add_space(5.0);
        self.modelo_card(ui);
        ui.add_space(12.0);
        widgets::card(ui, |ui| {
            widgets::field_title(ui, "IMEI");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = ui.available_width() - 68.0;
                widgets::entry(ui, &mut self.imei, "Ej. 350123456789012", w);
                if Btn::gray("Pegar").width(60.0).show(ui).clicked() {
                    self.pegar_imei();
                }
            });
            ui.add_space(8.0);
            self.quitar_switch(ui, theme::bold(10.0));
        });
        ui.add_space(12.0);
        self.logo_card(ui);
        ui.add_space(20.0);
        if Btn::primary("Imprimir", CYAN, CYAN_H).show(ui).clicked() {
            self.imprimir();
        }
    }

    // ---------------- Pestaña Impresión Masiva ----------------

    fn tab_masivo(&mut self, ui: &mut Ui) {
        ui.add_space(5.0);
        self.modelo_card(ui);
        ui.add_space(12.0);
        let count = self.seriales_masivos().len();
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::label(ui, "Seriales / IMEIs (uno por línea)", theme::bold(11.0), MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::label(ui, &format!("{count} Seriales"), theme::regular(10.0), DIM);
                });
            });
            ui.add_space(4.0);
            widgets::textbox(ui, "masivo", &mut self.masivo_text, PLACEHOLDER_MASIVO, 130.0);
            ui.add_space(6.0);
            self.quitar_switch(ui, theme::bold(10.0));
            ui.add_space(6.0);
            let clicks = widgets::row(ui, 4, 4.0, |ui, i, w| {
                let b = match i {
                    0 => Btn::gray("Limpiar"),
                    1 => Btn::gray("Pegar"),
                    2 => Btn::gray("🧹 Quitar (')").colors(GRAY, GRAY_H, SKY),
                    _ => Btn::gray("📥 Archivo").colors(GREEN, GREEN_H, WHITE),
                };
                b.size(10.0, 28.0).radius(6).width(w).show(ui).clicked()
            });
            if clicks[0] {
                self.limpiar_seriales_masivos();
            }
            if clicks[1] {
                self.pegar_seriales_masivos();
            }
            if clicks[2] {
                self.limpiar_simbolos_masivos(false);
            }
            if clicks[3] {
                self.importar_archivo_seriales_masivos();
            }
        });
        ui.add_space(12.0);
        self.logo_card(ui);
        ui.add_space(20.0);
        let clicks = widgets::row(ui, 2, 8.0, |ui, i, w| {
            let b = if i == 0 {
                Btn::primary("🖨 Imprimir Lote", CYAN, CYAN_H)
            } else {
                Btn::primary("💾 Guardar PDF", GREEN, GREEN_H)
            };
            b.width(w).show(ui).clicked()
        });
        if clicks[0] {
            self.imprimir();
        }
        if clicks[1] {
            self.guardar_pdf_masivo();
        }
    }

    // ---------------- Pestaña Código QR ----------------

    fn tab_qr(&mut self, ui: &mut Ui) {
        ui.add_space(5.0);
        self.modelo_card(ui);
        ui.add_space(12.0);
        let count = self.imeis_qr().len();
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::label(ui, "IMEIs (uno por línea)", theme::bold(11.0), MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::label(ui, &format!("{count} IMEIs"), theme::regular(10.0), DIM);
                });
            });
            ui.add_space(4.0);
            widgets::textbox(ui, "qr", &mut self.qr_text, PLACEHOLDER_QR, 140.0);
            ui.add_space(10.0);
            let clicks = widgets::row(ui, 3, 4.0, |ui, i, w| {
                let b = match i {
                    0 => Btn::gray("Limpiar IMEIs"),
                    1 => Btn::gray("Pegar IMEIs"),
                    _ => Btn::gray("📥 Cargar Excel/CSV").colors(GREEN, GREEN_H, WHITE),
                };
                b.size(10.0, 28.0).radius(6).width(w).show(ui).clicked()
            });
            if clicks[0] {
                self.limpiar_imeis();
            }
            if clicks[1] {
                self.pegar_imeis();
            }
            if clicks[2] {
                self.importar_archivo_imeis();
            }
        });
        ui.add_space(12.0);
        self.logo_card(ui);
        ui.add_space(20.0);
        if Btn::primary("Imprimir", CYAN, CYAN_H).show(ui).clicked() {
            self.imprimir();
        }
    }

    // ---------------- Pestaña Gestión de Destinatario ----------------

    fn tab_envio(&mut self, ui: &mut Ui) {
        ui.add_space(5.0);
        widgets::card(ui, |ui| {
            widgets::field_title(ui, "Gestión de Destinatarios");
            let nombres = self.dest.nombres();
            let w = ui.available_width();
            let out = widgets::combo(ui, "destinatarios", &mut self.dest_selected, &nombres, false, w);
            if let Some(sel) = out.selected {
                self.on_destinatario_selected(&sel);
            }
            ui.add_space(6.0);
            let clicks = widgets::row(ui, 2, 8.0, |ui, i, w| {
                let b = if i == 0 {
                    Btn::gray("Guardar Actual").colors(CYAN, CYAN_H, WHITE)
                } else {
                    Btn::gray("Eliminar").colors(RED, RED_H, WHITE)
                };
                b.size(10.0, 28.0).radius(6).width(w).show(ui).clicked()
            });
            if clicks[0] {
                self.guardar_destinatario_actual();
            }
            if clicks[1] {
                self.eliminar_destinatario_seleccionado();
            }
        });
        ui.add_space(12.0);
        widgets::card(ui, |ui| {
            widgets::field_title(ui, "Nombre del DESTINATARIO");
            let w = ui.available_width();
            widgets::entry(ui, &mut self.envio_destinatario, "", w);
            ui.add_space(12.0);
            widgets::field_title(ui, "Ciudad/Dirección de ENVÍO");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = ui.available_width() - 71.0;
                widgets::entry(ui, &mut self.envio_destino, "", w);
                if Btn::gray("📍 Maps").size(10.0, 32.0).width(65.0).show(ui).clicked() {
                    self.open_gmaps();
                }
            });
            ui.add_space(12.0);
            widgets::field_title(ui, "Cantidad de Etiquetas a Imprimir");
            let w = ui.available_width();
            widgets::entry(ui, &mut self.envio_cantidad, "", w);
        });
        ui.add_space(20.0);
        if Btn::primary("Imprimir", CYAN, CYAN_H).show(ui).clicked() {
            self.imprimir();
        }
    }

    // ---------------- Pestaña Configuración ----------------

    fn cfg_title(ui: &mut Ui, text: &str) {
        widgets::label(ui, text, theme::bold(13.0), CYAN);
        ui.add_space(6.0);
    }

    fn tab_config(&mut self, ui: &mut Ui) {
        let sumatra_ok = self.sumatra.as_deref().is_some_and(printing::is_file);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "⚙ Impresión Directa (SumatraPDF)");
            widgets::wrapped(
                ui,
                "Permite la impresión silenciosa e instantánea de etiquetas sin abrir diálogos.",
                theme::regular(10.0),
                MUTED,
                320.0,
            );
            ui.add_space(8.0);
            if sumatra_ok {
                widgets::badge(ui, " SumatraPDF: Detectado ✓ ", theme::bold(11.0), OK_BG, OK_TEXT, 26.0, 0.0);
            } else {
                widgets::badge(ui, " SumatraPDF: No Detectado ⚠ ", theme::bold(11.0), WARN_BG, WARN_TEXT, 26.0, 0.0);
            }
            ui.add_space(8.0);
            let (ruta, color) = match (&self.sumatra, sumatra_ok) {
                (Some(p), true) => (format!("Ruta: {p}"), MUTED),
                _ => ("Ruta: No configurada / No encontrada".to_string(), ERR_TEXT),
            };
            widgets::wrapped(ui, &ruta, theme::regular(10.0), color, 320.0);
            ui.add_space(14.0);
            let clicks = widgets::row(ui, 2, 8.0, |ui, i, w| {
                let b = if i == 0 {
                    Btn::gray("Seleccionar Ruta")
                } else {
                    Btn::gray("Buscar Auto.").colors(TEAL, TEAL_H, TEXT)
                };
                b.width(w).show(ui).clicked()
            });
            if clicks[0] {
                self.configurar_ruta_sumatra_manualmente();
            }
            if clicks[1] {
                self.redetectar_sumatra();
            }
        });
        ui.add_space(10.0);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "🖨 Selección de Impresora");
            let opciones = if self.printers.is_empty() {
                vec![printing::DEFAULT_PRINTER_LABEL.to_string()]
            } else {
                self.printers.clone()
            };
            let w = ui.available_width();
            let out = widgets::combo(ui, "impresora", &mut self.printer, &opciones, true, w);
            if out.selected.is_some() {
                self.al_seleccionar_impresora();
            }
        });
        ui.add_space(10.0);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "🖼 Logo en Etiquetas");
            if widgets::switch(ui, &mut self.logo_enabled, "Incluir logo en etiquetas", TEXT, theme::regular(11.0), CYAN) {
                self.al_cambiar_switch_logo();
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = ui.available_width() - 96.0;
                if widgets::entry(ui, &mut self.logo_path, "logo.png", w).changed() {
                    self.on_logo_path_change();
                }
                if Btn::gray("Buscar Logo").width(90.0).show(ui).clicked() {
                    self.buscar_logo();
                }
            });
        });
        ui.add_space(10.0);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "📅 Fecha en Etiquetas");
            if widgets::switch(
                ui,
                &mut self.fecha_enabled,
                "Incluir fecha en etiquetas impresas",
                TEXT,
                theme::regular(11.0),
                CYAN,
            ) {
                self.on_toggle_fecha();
            }
        });
        ui.add_space(10.0);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "📱 Seriales de Tabletas");
            self.quitar_switch(ui, theme::regular(11.0));
        });
        ui.add_space(10.0);
        widgets::card_cfg(ui, |ui| {
            Self::cfg_title(ui, "ℹ Acerca de");
            widgets::label(ui, &format!("McTools v{}", mctools::VERSION), theme::bold(12.0), TEXT);
            ui.add_space(4.0);
            widgets::label(ui, "Hecho en Rust (interfaz egui)", theme::regular(11.0), GREEN);
            ui.add_space(4.0);
            widgets::label(ui, "Herramientas de IMEI y Etiquetas · Hecho por Micael", theme::regular(10.0), MUTED);
        });
        ui.add_space(10.0);
    }

    // ==================================================================
    // Panel derecho
    // ==================================================================

    fn preview_panel(&mut self, ui: &mut Ui) {
        let avail = ui.available_size();
        let mut disp = PREVIEW_MAX;
        let fit = (avail.x / disp.x).min(avail.y / disp.y).min(1.0);
        disp *= fit;
        let ppp = ui.ctx().pixels_per_point();
        let px = ((disp.x * ppp).round().max(1.0) as u32, (disp.y * ppp).round().max(1.0) as u32);
        let key = self.preview_key(px);
        if key != self.preview.key || self.preview.texture.is_none() {
            if let Some(page) = self.preview_page() {
                let img = preview::render_page(&page, px.0 as f64 / page.width);
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                match &mut self.preview.texture {
                    Some(t) => t.set(color, egui::TextureOptions::LINEAR),
                    None => {
                        self.preview.texture =
                            Some(ui.ctx().load_texture("preview", color, egui::TextureOptions::LINEAR));
                    }
                }
                self.preview.key = key;
            }
        }
        ui.centered_and_justified(|ui| {
            if let Some(t) = &self.preview.texture {
                ui.add(egui::Image::new((t.id(), disp)).fit_to_exact_size(disp));
            }
        });
    }

    fn procesador_output(&mut self, ui: &mut Ui) {
        Frame::new().inner_margin(Margin { left: 15, right: 15, top: 10, bottom: 15 }).show(ui, |ui| {
            let full = ui.available_size();
            ui.horizontal(|ui| {
                widgets::label(ui, "IMEIs Únicos Extraídos", theme::bold(16.0), CYAN);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::label(ui, &format!("{} IMEIs", self.proc_count), theme::regular(12.0), MUTED);
                });
            });
            ui.add_space(10.0);
            let box_h = (ui.available_height() - 40.0 - 10.0).max(60.0);
            widgets::readonly_box(ui, &self.proc_output, vec2(full.x, box_h));
            ui.add_space(10.0);
            let copied = self.proc_copied_at.is_some();
            let b = if copied {
                Btn::primary("¡Copiado!", GREEN, GREEN_H)
            } else {
                Btn::primary("Copiar al Portapapeles", CYAN, CYAN_H)
            };
            if b.enabled(self.proc_copy_enabled).show(ui).clicked() {
                let ctx = ui.ctx().clone();
                self.proc_copiar_portapapeles(&ctx);
            }
        });
    }

    fn config_output(&mut self, ui: &mut Ui) {
        Frame::new().inner_margin(Margin { left: 15, right: 15, top: 15, bottom: 10 }).show(ui, |ui| {
            widgets::label(ui, "⚙ Ajustes del Sistema y Estado", theme::bold(18.0), CYAN);
            ui.add_space(14.0);
            Frame::new()
                .fill(BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(12)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    egui::ScrollArea::vertical().id_salt("guia").auto_shrink([false, false]).show(ui, |ui| {
                        Frame::new().inner_margin(Margin { left: 10, right: 10, top: 5, bottom: 0 }).show(ui, |ui| {
                            widgets::label(ui, "Guía de Ajustes y Herramientas", theme::bold(15.0), TEXT);
                        });
                        ui.add_space(12.0);
                        for (titulo, texto) in GUIA {
                            Frame::new()
                                .fill(PANEL)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .corner_radius(10)
                                .outer_margin(Margin { left: 5, right: 5, top: 0, bottom: 10 })
                                .inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 10 })
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    widgets::label(ui, titulo, theme::bold(12.0), SKY);
                                    ui.add_space(4.0);
                                    let w = ui.available_width();
                                    widgets::wrapped(ui, texto, theme::regular(11.0), INFO_TEXT, w);
                                });
                        }
                    });
                });
        });
    }

    // ==================================================================
    // Ventanas emergentes
    // ==================================================================

    fn history_modal(&mut self, ctx: &egui::Context) {
        if !self.history_open {
            return;
        }
        let historial = self.cfg.imei_history();
        let mut importar = None;
        let mut borrar = None;
        let resp = egui::Modal::new(egui::Id::new("historial"))
            .frame(Frame::new().fill(BG).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(10))
            .show(ctx, |ui| {
                ui.set_width(550.0);
                Frame::new().fill(PANEL).corner_radius(egui::CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }).inner_margin(Margin::symmetric(20, 15)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        widgets::label(ui, "Historial de Procesos", theme::bold(16.0), CYAN);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if Btn::gray("✕").width(28.0).size(12.0, 26.0).radius(6).show(ui).clicked() {
                                self.history_open = false;
                            }
                        });
                    });
                });
                Frame::new().inner_margin(Margin::same(15)).show(ui, |ui| {
                    ui.set_height(360.0);
                    egui::ScrollArea::vertical().id_salt("hist").auto_shrink([false, false]).show(ui, |ui| {
                        if historial.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                widgets::label(ui, "No hay registros en el historial.", theme::italic(13.0), DIM);
                            });
                            return;
                        }
                        for (i, reg) in historial.iter().enumerate() {
                            Frame::new()
                                .fill(PANEL)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .corner_radius(10)
                                .outer_margin(Margin { left: 5, right: 5, top: 6, bottom: 6 })
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            let ts = if reg.timestamp.is_empty() { "Fecha desconocida" } else { &reg.timestamp };
                                            widgets::label(ui, ts, theme::bold(10.0), MUTED);
                                            ui.add_space(2.0);
                                            let mut detalles = format!("IMEIs extraídos: {}", reg.count);
                                            if !reg.preview.is_empty() {
                                                detalles.push_str(&format!(" ({})", reg.preview));
                                            }
                                            ui.set_max_width(320.0);
                                            ui.add(egui::Label::new(egui::RichText::new(detalles).font(theme::regular(11.0)).color(TEXT)).truncate());
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if Btn::gray("Borrar").colors(RED, RED_H, WHITE).size(11.0, 28.0).width(60.0).radius(6).show(ui).clicked() {
                                                borrar = Some(i);
                                            }
                                            if Btn::gray("Importar").colors(CYAN, CYAN_H, WHITE).size(11.0, 28.0).width(80.0).radius(6).show(ui).clicked() {
                                                importar = Some(reg.input_text.clone());
                                            }
                                        });
                                    });
                                });
                        }
                    });
                });
            });
        if resp.should_close() {
            self.history_open = false;
        }
        if let Some(i) = borrar {
            self.cfg.eliminar_de_historial(i);
        }
        if let Some(t) = importar {
            self.history_open = false;
            self.proc_restaurar_desde_historial(&t);
        }
    }

    fn save_dest_modal(&mut self, ctx: &egui::Context) {
        let Some(dlg) = &mut self.save_dest_dialog else { return };
        let mut ok = false;
        let mut cancel = false;
        let resp = egui::Modal::new(egui::Id::new("guardar_destinatario"))
            .frame(Frame::new().fill(BG).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(10).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width(300.0);
                widgets::label(ui, "Guardar Destinatario", theme::bold(14.0), CYAN);
                ui.add_space(12.0);
                widgets::label(ui, "Ingresa un nombre clave para este destinatario:", theme::regular(12.0), TEXT);
                ui.add_space(10.0);
                let r = widgets::entry(ui, &mut dlg.name, "", 300.0);
                if dlg.focus {
                    r.request_focus();
                    dlg.focus = false;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    ok = true;
                }
                ui.add_space(16.0);
                let clicks = widgets::row(ui, 2, 10.0, |ui, i, w| {
                    let b = if i == 0 { Btn::gray("Ok").colors(CYAN, CYAN_H, WHITE) } else { Btn::gray("Cancel") };
                    b.width(w).show(ui).clicked()
                });
                ok |= clicks[0];
                cancel |= clicks[1];
            });
        if resp.should_close() {
            cancel = true;
        }
        if ok {
            let name = dlg.name.clone();
            self.save_dest_dialog = None;
            self.confirmar_guardar_destinatario(&name);
        } else if cancel {
            self.save_dest_dialog = None;
        }
    }
}

const GUIA: [(&str, &str); 4] = [
    (
        "📄 Impresión Directa (SumatraPDF)",
        "Permite la impresión silenciosa en segundo plano. Se detecta automáticamente en Windows o puedes seleccionar la ruta ejecutable manualmente en el panel izquierdo.",
    ),
    (
        "🖨 Impresora Predeterminada",
        "Selecciona la impresora de destino. Si seleccionas 'Impresora Predeterminada', McTools usará la impresora por defecto de tu sistema Windows.",
    ),
    (
        "🖼 Logo de Etiquetas",
        "Especifica la ruta del archivo de imagen de tu logo (.png / .jpg). Luego puedes activarlo o desactivarlo fácilmente en las pestañas de Código de Barras y Código QR.",
    ),
    (
        "📱 Seriales de Tabletas (Quitar Símbolo')",
        "Elimina automáticamente los apóstrofes y comillas de los seriales de tabletas (ejemplo: convierte TRG'220144785 en TRG220144785) para generar códigos de barras válidos y etiquetas limpias sin signos molestos.",
    ),
];
