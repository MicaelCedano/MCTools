//! Estado del botón "Buscar act." y de la descarga en segundo plano.

use mctools::updater;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking { manual: bool },
    UpToDate,
    /// Hay una versión nueva pero no se puede descargar automáticamente.
    NewNoExe(String),
    Downloading { progress: f32, percent: u32 },
    Ready(PathBuf),
}

pub enum Notice {
    Info(String, String),
    Error(String, String),
}

struct Shared {
    status: Status,
    notices: Vec<Notice>,
    finished_check: bool,
}

pub struct Updater {
    shared: Arc<Mutex<Shared>>,
    next_check: Option<Instant>,
    /// Último estado estable (lo que muestra el botón durante un chequeo automático).
    settled: Status,
}

/// Cada 15 minutos mientras la app está abierta, como la versión original.
const PERIOD: Duration = Duration::from_secs(15 * 60);

impl Updater {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared { status: Status::Idle, notices: Vec::new(), finished_check: false })),
            next_check: Some(Instant::now() + Duration::from_secs(2)),
            settled: Status::Idle,
        }
    }

    pub fn status(&self) -> Status {
        self.shared.lock().unwrap().status.clone()
    }

    /// Estado que debe mostrar el botón.
    pub fn display_status(&self) -> Status {
        match self.status() {
            Status::Checking { manual: false } => self.settled.clone(),
            s => s,
        }
    }

    pub fn take_notices(&self) -> Vec<Notice> {
        std::mem::take(&mut self.shared.lock().unwrap().notices)
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.status(), Status::Checking { .. } | Status::Downloading { .. })
    }

    /// Llamar en cada cuadro: lanza el chequeo periódico cuando toca.
    pub fn tick(&mut self) {
        let st = self.status();
        if !matches!(st, Status::Checking { .. }) {
            self.settled = st;
        }
        {
            let mut s = self.shared.lock().unwrap();
            if s.finished_check {
                s.finished_check = false;
                self.next_check = Some(Instant::now() + PERIOD);
            }
        }
        if let Some(t) = self.next_check {
            if Instant::now() >= t {
                self.next_check = None;
                self.check(false);
            }
        }
    }

    /// `chequear_actualizaciones_async`.
    pub fn check(&mut self, manual: bool) {
        {
            let mut s = self.shared.lock().unwrap();
            match s.status {
                Status::Ready(_) | Status::Checking { .. } | Status::Downloading { .. } => return,
                _ => {}
            }
            s.status = Status::Checking { manual };
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let result = updater::fetch_latest();
            let mut start_download = None;
            {
                let mut s = shared.lock().unwrap();
                match result {
                    Ok(rel) => {
                        if updater::is_newer(&rel.version, mctools::VERSION) {
                            match rel.exe_url {
                                Some(url) => {
                                    s.status = Status::Downloading { progress: 0.0, percent: 0 };
                                    start_download = Some(url);
                                }
                                None => {
                                    s.status = Status::NewNoExe(rel.version.clone());
                                    s.notices.push(Notice::Info(
                                        "Actualización Disponible".into(),
                                        format!(
                                            "McTools v{} está disponible.\n\nTu versión actual: v{}\n\nVisita GitHub para descargar la nueva versión:\nhttps://github.com/{}/{}/releases/tag/{}",
                                            rel.version,
                                            mctools::VERSION,
                                            mctools::REPO_OWNER,
                                            mctools::REPO_NAME,
                                            rel.tag
                                        ),
                                    ));
                                }
                            }
                        } else {
                            s.status = Status::UpToDate;
                            if manual {
                                s.notices.push(Notice::Info(
                                    "Actualizado".into(),
                                    format!("Ya tienes la versión más reciente (v{}).", mctools::VERSION),
                                ));
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Error al buscar actualizaciones en GitHub: {e}");
                        s.status = Status::Idle;
                        if manual {
                            s.notices.push(Notice::Error(
                                "Error".into(),
                                format!("No se pudo buscar actualizaciones:\n{e}"),
                            ));
                        }
                    }
                }
                s.finished_check = true;
            }
            if let Some(url) = start_download {
                let sh = shared.clone();
                let res = updater::download(&url, |done, total| {
                    if total > 0 {
                        let p = done as f32 / total as f32;
                        sh.lock().unwrap().status = Status::Downloading { progress: p, percent: (p * 100.0) as u32 };
                    }
                });
                let mut s = shared.lock().unwrap();
                match res {
                    Ok(path) => s.status = Status::Ready(path),
                    Err(e) => {
                        eprintln!("Error en descarga: {e}");
                        s.status = Status::Idle;
                        s.notices.push(Notice::Error(
                            "Error de Descarga".into(),
                            "No se pudo descargar la actualización. Verifica tu conexión a internet e intenta de nuevo.".into(),
                        ));
                    }
                }
            }
        });
    }
}
