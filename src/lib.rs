//! McTools: herramientas de IMEI y etiquetas (versión Rust).

pub mod core;
pub mod labels;
pub mod printing;
pub mod updater;

/// Versión de la aplicación (se compara con los tags vX.Y.Z de GitHub Releases).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_OWNER: &str = "MicaelCedano";
pub const REPO_NAME: &str = "McTools";
