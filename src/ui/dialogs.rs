//! Cuadros de mensaje y de archivos nativos (como `messagebox` y `filedialog` de Tk).

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::path::PathBuf;

fn show(level: MessageLevel, title: &str, text: &str, buttons: MessageButtons) -> MessageDialogResult {
    MessageDialog::new().set_level(level).set_title(title).set_description(text).set_buttons(buttons).show()
}

pub fn error(title: &str, text: &str) {
    show(MessageLevel::Error, title, text, MessageButtons::Ok);
}

pub fn warning(title: &str, text: &str) {
    show(MessageLevel::Warning, title, text, MessageButtons::Ok);
}

pub fn info(title: &str, text: &str) {
    show(MessageLevel::Info, title, text, MessageButtons::Ok);
}

/// `askyesno`.
pub fn ask_yes_no(title: &str, text: &str) -> bool {
    matches!(show(MessageLevel::Warning, title, text, MessageButtons::YesNo), MessageDialogResult::Yes)
}

/// `askyesnocancel`: Some(true) = Sí, Some(false) = No, None = Cancelar.
pub fn ask_yes_no_cancel(title: &str, text: &str) -> Option<bool> {
    match show(MessageLevel::Info, title, text, MessageButtons::YesNoCancel) {
        MessageDialogResult::Yes => Some(true),
        MessageDialogResult::No => Some(false),
        _ => None,
    }
}

/// Filtros de "Archivos de Datos" usados al importar IMEIs / seriales.
pub fn pick_data_file(title: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title(title)
        .add_filter("Archivos de Datos", &["xlsx", "csv", "tsv", "txt"])
        .add_filter("Excel (*.xlsx)", &["xlsx"])
        .add_filter("CSV / TSV (*.csv, *.tsv)", &["csv", "tsv"])
        .add_filter("Texto (*.txt)", &["txt"])
        .add_filter("Todos los archivos", &["*"])
        .pick_file()
}

pub fn pick_image(title: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title(title)
        .add_filter("Archivos de Imagen", &["png", "jpg", "jpeg"])
        .add_filter("Todos los archivos", &["*"])
        .pick_file()
}

pub fn pick_exe(title: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title(title)
        .add_filter("Ejecutables (*.exe)", &["exe"])
        .add_filter("Todos los archivos", &["*"])
        .pick_file()
}

pub fn save_pdf(title: &str, initial: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title(title)
        .set_file_name(initial)
        .add_filter("Archivos PDF", &["pdf"])
        .add_filter("Todos", &["*"])
        .save_file()
        .map(|p| if p.extension().is_none() { p.with_extension("pdf") } else { p })
}
