//! Interfaz gráfica (egui) con el mismo diseño y flujo que la versión CustomTkinter.

mod app;
mod dialogs;
mod theme;
mod update;
mod views;
mod widgets;

pub use app::App;
pub use theme::install as install_theme;
