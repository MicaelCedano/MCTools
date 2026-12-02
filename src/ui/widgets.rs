//! Controles con el aspecto de CustomTkinter (botones, switches, combos, tarjetas…).

use super::theme::{self, *};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui,
};

/// Color del texto de un botón deshabilitado ("gray60" del tema de CustomTkinter).
const TEXT_DISABLED: Color32 = hex(0x999999);

pub struct Btn<'a> {
    pub text: &'a str,
    pub fill: Color32,
    pub hover: Color32,
    pub text_color: Color32,
    pub font: FontId,
    pub height: f32,
    pub width: Option<f32>,
    pub radius: u8,
    pub enabled: bool,
}

impl<'a> Btn<'a> {
    /// Botón gris secundario (#334155).
    pub fn gray(text: &'a str) -> Self {
        Self {
            text,
            fill: GRAY,
            hover: GRAY_H,
            text_color: TEXT,
            font: theme::bold(11.0),
            height: 32.0,
            width: None,
            radius: 8,
            enabled: true,
        }
    }
    /// Botón principal grande (Imprimir, Extraer…).
    pub fn primary(text: &'a str, fill: Color32, hover: Color32) -> Self {
        Self {
            text,
            fill,
            hover,
            text_color: WHITE,
            font: theme::bold(13.0),
            height: 40.0,
            width: None,
            radius: 10,
            enabled: true,
        }
    }
    pub fn colors(mut self, fill: Color32, hover: Color32, text: Color32) -> Self {
        self.fill = fill;
        self.hover = hover;
        self.text_color = text;
        self
    }
    pub fn size(mut self, font: f32, height: f32) -> Self {
        self.font = theme::bold(font);
        self.height = height;
        self
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn radius(mut self, r: u8) -> Self {
        self.radius = r;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, self.height), sense);
        let fill = if self.enabled && resp.hovered() { self.hover } else { self.fill };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(self.radius), fill);
        let color = if self.enabled { self.text_color } else { TEXT_DISABLED };
        painter.text(rect.center(), Align2::CENTER_CENTER, self.text, self.font, color);
        if self.enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

/// Distribuye `n` elementos de igual ancho en una fila con `gap` entre ellos.
pub fn row<R>(ui: &mut Ui, n: usize, gap: f32, mut f: impl FnMut(&mut Ui, usize, f32) -> R) -> Vec<R> {
    let total = ui.available_width();
    let w = ((total - gap * (n as f32 - 1.0)) / n as f32).floor();
    let mut out = Vec::with_capacity(n);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for i in 0..n {
            out.push(f(ui, i, w));
        }
    });
    out
}

/// Tarjeta (#0F172A con borde #334155 y esquinas de 12 px).
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12)
        .inner_margin(Margin { left: 12, right: 12, top: 6, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Tarjeta de configuración (márgenes de la pestaña Configuración).
pub fn card_cfg<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12)
        .inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 12 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn label(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    ui.label(RichText::new(text).font(font).color(color))
}

/// Título de campo dentro de una tarjeta ("Modelo", "IMEI"…). Como un CTkLabel,
/// ocupa 28 px de alto con el texto centrado.
pub fn field_title(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, text, theme::bold(11.0), MUTED);
    ui.add_space(2.0);
}

pub fn wrapped(ui: &mut Ui, text: &str, font: FontId, color: Color32, width: f32) {
    ui.scope(|ui| {
        ui.set_max_width(width);
        ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).wrap());
    });
}

/// Campo de texto de una línea (alto 32, como CTkEntry).
pub fn entry(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let font = theme::regular(12.0);
    let row_h = ui.fonts(|f| f.row_height(&font));
    let pad_y = ((32.0 - 4.0 - row_h) / 2.0).max(0.0);
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(2.0_f32, INPUT_BORDER))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(8, pad_y.round() as i8))
        .show(ui, |ui| {
            ui.set_width(width - 20.0);
            ui.add(
                TextEdit::singleline(text)
                    .frame(false)
                    .font(font)
                    .text_color(TEXT)
                    .hint_text(RichText::new(hint).color(DIM))
                    .desired_width(width - 20.0)
                    .margin(Margin::ZERO),
            )
        })
        .inner
}

pub fn textbox_id(id: &str) -> egui::Id {
    egui::Id::new(("textbox", id))
}

/// Caja de texto multilínea con desplazamiento (como CTkTextbox).
pub fn textbox(ui: &mut Ui, id: &str, text: &mut String, hint: &str, height: f32) -> Response {
    let width = ui.available_width();
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, INPUT_BORDER))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(width - 14.0);
            ui.set_height(height - 10.0);
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(text)
                            .id(textbox_id(id))
                            .frame(false)
                            .font(theme::regular(11.0))
                            .text_color(TEXT)
                            .hint_text(RichText::new(hint).color(PLACEHOLDER).font(theme::regular(11.0)))
                            .desired_width(f32::INFINITY)
                            .min_size(vec2(0.0, height - 12.0))
                            .margin(Margin::symmetric(2, 2)),
                    )
                })
                .inner
        })
        .inner
}

/// Caja de solo lectura (salida del procesador).
pub fn readonly_box(ui: &mut Ui, text: &str, size: egui::Vec2) {
    let mut s: &str = text;
    Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(size.x - 18.0);
            ui.set_height(size.y - 14.0);
            egui::ScrollArea::vertical().id_salt("proc_out").auto_shrink([false, false]).show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut s)
                        .frame(false)
                        .font(theme::regular(12.0))
                        .text_color(TEXT)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(2, 2)),
                );
            });
        });
}

/// Switch de CustomTkinter. Devuelve `true` si cambió.
pub fn switch(ui: &mut Ui, value: &mut bool, text: &str, text_color: Color32, font: FontId, on_color: Color32) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, text_color);
    let track = vec2(36.0, 18.0);
    let size = vec2(track.x + 8.0 + galley.size().x, track.y.max(galley.size().y) + 4.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *value, 0.12);
    let track_rect = Rect::from_min_size(pos2(rect.left(), rect.center().y - track.y / 2.0), track);
    let painter = ui.painter();
    let track_color = if *value { on_color } else { SWITCH_OFF };
    painter.rect_filled(track_rect.shrink2(vec2(0.0, 2.0)), CornerRadius::same(8), track_color);
    let r = track.y / 2.0 + 1.0;
    let cx = egui::lerp(track_rect.left() + r - 1.0..=track_rect.right() - r + 1.0, t);
    painter.circle_filled(pos2(cx, track_rect.center().y), r, SWITCH_KNOB);
    painter.galley(pos2(track_rect.right() + 8.0, rect.center().y - galley.size().y / 2.0), galley, text_color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    changed
}

/// Casilla de verificación de CustomTkinter. Devuelve `true` si cambió.
pub fn checkbox(ui: &mut Ui, value: &mut bool, text: &str) -> bool {
    let font = theme::regular(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, MUTED);
    let bx = 24.0;
    let size = vec2(bx + 6.0 + galley.size().x, bx.max(galley.size().y));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }
    let box_rect = Rect::from_min_size(pos2(rect.left(), rect.center().y - bx / 2.0), vec2(bx, bx));
    let painter = ui.painter();
    if *value {
        let fill = if resp.hovered() { CYAN_H } else { CYAN };
        painter.rect_filled(box_rect, CornerRadius::same(6), fill);
        let c = box_rect.center();
        let pts = vec![pos2(c.x - 6.0, c.y + 0.5), pos2(c.x - 2.0, c.y + 4.5), pos2(c.x + 6.0, c.y - 5.0)];
        painter.add(egui::Shape::line(pts, Stroke::new(2.2_f32, WHITE)));
    } else {
        let fill = if resp.hovered() { CYAN_H.gamma_multiply(0.25) } else { Color32::TRANSPARENT };
        painter.rect(box_rect, CornerRadius::same(6), fill, Stroke::new(3.0_f32, INPUT_BORDER), StrokeKind::Inside);
    }
    painter.galley(pos2(box_rect.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    changed
}

fn chevron(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let pts = vec![pos2(center.x - 4.5, center.y - 2.0), pos2(center.x, center.y + 2.5), pos2(center.x + 4.5, center.y - 2.0)];
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
}

#[allow(dead_code)]
pub struct ComboOut {
    /// El texto cambió (por escritura o por selección).
    pub changed: bool,
    /// Valor elegido en la lista desplegable.
    pub selected: Option<String>,
    pub response: Response,
}

/// Combo de CustomTkinter: texto (editable o no) + botón de lista.
pub fn combo(ui: &mut Ui, id: &str, text: &mut String, options: &[String], editable: bool, width: f32) -> ComboOut {
    let popup_id = ui.make_persistent_id(("combo_popup", id));
    let height = 32.0;
    let (rect, bg_resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let btn_w = 30.0;
    let btn_rect = Rect::from_min_max(pos2(rect.right() - btn_w, rect.top()), rect.max);
    let btn_resp = ui.interact(btn_rect, ui.make_persistent_id(("combo_btn", id)), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(8), PANEL);
    let btn_fill = if btn_resp.hovered() { GRAY_H } else { GRAY };
    painter.rect_filled(
        btn_rect,
        CornerRadius { nw: 0, sw: 0, ne: 8, se: 8 },
        btn_fill,
    );
    painter.rect_stroke(rect, CornerRadius::same(8), Stroke::new(2.0_f32, INPUT_BORDER), StrokeKind::Inside);
    chevron(painter, btn_rect.center(), TEXT);

    let mut changed = false;
    let text_rect = Rect::from_min_max(pos2(rect.left() + 8.0, rect.top() + 2.0), pos2(btn_rect.left() - 4.0, rect.bottom() - 2.0));
    let font = theme::regular(11.0);
    let mut open_clicked = btn_resp.clicked();
    if editable {
        let row_h = ui.fonts(|f| f.row_height(&font));
        let pad = ((text_rect.height() - row_h) / 2.0).max(0.0);
        let edit_rect = text_rect.shrink2(vec2(0.0, pad));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect).id_salt(("combo_child", id)));
        let r = child.add(
            TextEdit::singleline(text)
                .id_salt(("combo_text", id))
                .frame(false)
                .font(font.clone())
                .text_color(TEXT)
                .desired_width(edit_rect.width())
                .margin(Margin::ZERO),
        );
        changed |= r.changed();
    } else {
        painter.text(pos2(text_rect.left(), text_rect.center().y), Align2::LEFT_CENTER, text.as_str(), font.clone(), TEXT);
        open_clicked |= bg_resp.clicked();
    }
    if open_clicked {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    let mut selected = None;
    let anchor = bg_resp.union(btn_resp);
    egui::popup_below_widget(ui, popup_id, &anchor, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(width - 8.0);
        ui.style_mut().visuals.widgets.hovered.weak_bg_fill = GRAY;
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            if options.is_empty() {
                ui.add_space(4.0);
            }
            for opt in options {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(4), GRAY);
                }
                ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, opt, theme::regular(11.0), TEXT);
                if resp.clicked() {
                    selected = Some(opt.clone());
                }
            }
        });
    });
    if let Some(s) = &selected {
        if *text != *s {
            *text = s.clone();
            changed = true;
        }
    }
    ComboOut { changed, selected, response: anchor }
}

/// Insignia de texto con fondo (versión, estado de SumatraPDF…).
pub fn badge(ui: &mut Ui, text: &str, font: FontId, fill: Color32, color: Color32, height: f32, min_w: f32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let w = (galley.size().x + 12.0).max(min_w);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// Barra de pestañas (CTkSegmentedButton). Devuelve el índice pulsado.
pub fn segmented(ui: &mut Ui, tabs: &[&str], current: usize) -> Option<usize> {
    let font = theme::medium(12.0);
    let pad_x = 10.0;
    let h = 24.0;
    let gap = 6.0;
    let galleys: Vec<_> = tabs.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), TEXT)).collect();
    let total: f32 = galleys.iter().map(|g| g.size().x + 2.0 * pad_x).sum::<f32>() + gap * (tabs.len() as f32 - 1.0) + 6.0;
    let avail = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(vec2(avail, h + 6.0), Sense::hover());
    let painter = ui.painter().clone();
    let start = outer.center().x - total / 2.0;
    painter.rect_filled(Rect::from_min_size(pos2(start, outer.top()), vec2(total, h + 6.0)), CornerRadius::same(12), BG);
    let mut x = start + 3.0;
    let mut clicked = None;
    for (i, g) in galleys.into_iter().enumerate() {
        let w = g.size().x + 2.0 * pad_x;
        let r = Rect::from_min_size(pos2(x, outer.top() + 3.0), vec2(w, h));
        let resp = ui.interact(r, ui.make_persistent_id(("tab", i)), Sense::click());
        let fill = match (i == current, resp.hovered()) {
            (true, true) => CYAN_H,
            (true, false) => CYAN,
            (false, true) => GRAY,
            (false, false) => PANEL,
        };
        painter.rect_filled(r, CornerRadius::same(10), fill);
        painter.galley(r.center() - g.size() / 2.0, g, TEXT);
        if resp.clicked() {
            clicked = Some(i);
        }
        x += w + gap;
    }
    clicked
}

/// Ancho natural de la barra de pestañas.
pub fn segmented_width(ctx: &egui::Context, tabs: &[&str]) -> f32 {
    let font = theme::medium(12.0);
    ctx.fonts(|f| {
        tabs.iter()
            .map(|t| f.layout_no_wrap(t.to_string(), font.clone(), TEXT).size().x + 20.0)
            .sum::<f32>()
            + 6.0 * (tabs.len() as f32 - 1.0)
            + 6.0
    })
}

/// Barra de progreso fina (descarga de actualizaciones).
pub fn progress_bar(ui: &mut Ui, value: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), BG);
    let mut fill = rect;
    fill.set_width(rect.width() * value.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, CornerRadius::same(3), CYAN);
}
