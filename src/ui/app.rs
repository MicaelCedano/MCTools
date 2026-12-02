//! Estado de la aplicación y acciones (equivalentes a los métodos de
//! `AppGeneradorEtiquetas` en la versión original).

use super::dialogs;
use super::update::Updater;
use eframe::egui;
use mctools::core::config::ConfigStore;
use mctools::core::destinatarios::{Destinatario, DestinatariosStore};
use mctools::core::{imei, importer, pycompat as py};
use mctools::labels::fonts::LabelFonts;
use mctools::labels::layout::{self, LabelOptions, Page};
use mctools::labels::pdf;
use mctools::printing;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tab {
    Procesador,
    Barcode,
    Masivo,
    Qr,
    Envio,
    Config,
}

pub const TABS: [(&str, Tab); 6] = [
    ("Procesador", Tab::Procesador),
    ("Código de Barras", Tab::Barcode),
    ("Impresión Masiva", Tab::Masivo),
    ("Código QR", Tab::Qr),
    ("Gestión de Destinatario", Tab::Envio),
    ("Configuración", Tab::Config),
];

pub const PLACEHOLDER_QR: &str = "Pegue aquí todos los IMEIs, uno por línea...";
pub const PLACEHOLDER_MASIVO: &str = "Pegue aquí todos los seriales o IMEIs, uno por línea...";
pub const PLACEHOLDER_PROC: &str = "Pega aquí el texto con IMEIs a extraer...";
const SIN_IMEIS: &str = "No se encontraron IMEIs válidos.";

pub struct Preview {
    pub key: u64,
    pub texture: Option<egui::TextureHandle>,
}

pub struct SaveDestDialog {
    pub name: String,
    pub focus: bool,
}

pub struct App {
    pub base_dir: PathBuf,
    pub cfg: ConfigStore,
    pub dest: DestinatariosStore,
    pub label_fonts: LabelFonts,
    pub tab: Tab,

    // Compartidas
    pub modelo: String,
    pub modelos: Vec<String>,
    pub quitar_simbolos: bool,
    pub logo_enabled: bool,
    pub logo_path: String,
    pub fecha_enabled: bool,
    logo_cache: Option<Arc<image::RgbaImage>>,
    logo_cache_key: Option<(bool, String)>,

    // Código de barras
    pub imei: String,
    // Impresión masiva
    pub masivo_text: String,
    // QR
    pub qr_text: String,
    // Procesador
    pub proc_input: String,
    pub proc_output: String,
    pub proc_count: usize,
    pub proc_copy_enabled: bool,
    pub proc_copied_at: Option<Instant>,
    pub proc_omit: bool,
    pub proc_focus_input: bool,
    pub history_open: bool,
    // Envío
    pub envio_destinatario: String,
    pub envio_origen: String,
    pub envio_destino: String,
    pub envio_cantidad: String,
    pub dest_selected: String,
    pub save_dest_dialog: Option<SaveDestDialog>,
    // Configuración
    pub printers: Vec<String>,
    pub printer: String,
    pub sumatra: Option<String>,

    pub preview: Preview,
    pub updater: Updater,
    temp_files: Vec<PathBuf>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, base_dir: PathBuf) -> Self {
        super::install_theme(&cc.egui_ctx);
        let cfg = ConfigStore::new(&base_dir);
        let dest = DestinatariosStore::load(&base_dir);
        let printers = printing::list_printers();
        let printer = printing::initial_printer(&cfg.printer_name(), &printers, &printing::default_printer());

        let mut app = Self {
            modelos: cfg.obtener_lista_modelos(),
            quitar_simbolos: cfg.quitar_simbolos_tabletas(),
            logo_enabled: cfg.logo_enabled(),
            logo_path: cfg.cargar_logo_path(),
            fecha_enabled: cfg.fecha_enabled(),
            label_fonts: LabelFonts::system(),
            base_dir,
            cfg,
            dest,
            tab: Tab::Procesador,
            modelo: String::new(),
            logo_cache: None,
            logo_cache_key: None,
            imei: String::new(),
            masivo_text: String::new(),
            qr_text: String::new(),
            proc_input: String::new(),
            proc_output: String::new(),
            proc_count: 0,
            proc_copy_enabled: false,
            proc_copied_at: None,
            proc_omit: false,
            proc_focus_input: false,
            history_open: false,
            envio_destinatario: String::new(),
            envio_origen: String::new(),
            envio_destino: String::new(),
            envio_cantidad: "1".into(),
            dest_selected: String::new(),
            save_dest_dialog: None,
            printers,
            printer,
            sumatra: None,
            preview: Preview { key: 0, texture: None },
            updater: Updater::new(),
            temp_files: Vec::new(),
        };
        app.cargar_config_inicial();
        // Ayuda para desarrollo / capturas: MCTOOLS_TAB=<0..5> abre esa pestaña.
        if let Some(i) = std::env::var("MCTOOLS_TAB").ok().and_then(|v| v.parse::<usize>().ok()) {
            if let Some((_, t)) = TABS.get(i) {
                app.tab = *t;
            }
        }
        app
    }

    // ------------------------------------------------------------------
    // SumatraPDF
    // ------------------------------------------------------------------

    /// `cargar_config_inicial`: ruta guardada o detección automática.
    fn cargar_config_inicial(&mut self) {
        match self.cfg.sumatra_path() {
            Some(p) if printing::is_file(&p) => self.sumatra = Some(p),
            _ => {
                self.detectar_sumatra();
            }
        }
    }

    /// `detectar_sumatra_si_no_configurado`.
    pub fn detectar_sumatra(&mut self) -> Option<String> {
        if let Some(p) = &self.sumatra {
            if printing::is_file(p) {
                return Some(p.clone());
            }
        }
        let found = printing::detect_sumatra(&self.base_dir);
        if let Some(p) = &found {
            self.sumatra = Some(p.clone());
            self.guardar_config_sumatra();
        }
        found
    }

    fn guardar_config_sumatra(&self) {
        if let Some(p) = &self.sumatra {
            if cfg!(windows) {
                self.cfg.set_sumatra_path(p);
            }
        }
    }

    /// `es_sumatra_configurado`.
    pub fn es_sumatra_configurado(&mut self) -> bool {
        if self.sumatra.as_deref().is_some_and(printing::is_file) {
            return true;
        }
        self.detectar_sumatra().is_some()
    }

    pub fn redetectar_sumatra(&mut self) {
        self.sumatra = None;
        match self.detectar_sumatra() {
            Some(p) => dialogs::info(
                "SumatraPDF Detectado",
                &format!("SumatraPDF ha sido detectado exitosamente en:\n{p}"),
            ),
            None => dialogs::warning("No Encontrado", "No se encontró SumatraPDF automáticamente en el sistema."),
        }
    }

    pub fn configurar_ruta_sumatra_manualmente(&mut self) {
        if !cfg!(windows) {
            dialogs::info("Información", "La detección de SumatraPDF es solo para sistemas Windows.");
            return;
        }
        if self.es_sumatra_configurado() {
            let actual = self.sumatra.clone().unwrap_or_default();
            let msg = format!(
                "SumatraPDF está DETECTADO Y CONFIGURADO:\n\nRuta actual:\n{actual}\n\n\
                 • [Sí]: Seleccionar otra ruta de SumatraPDF ejecutable.\n\
                 • [No]: Re-buscar automáticamente en el sistema.\n\
                 • [Cancelar]: Mantener la ruta actual."
            );
            match dialogs::ask_yes_no_cancel("Estado de SumatraPDF", &msg) {
                None => return,
                Some(false) => {
                    self.sumatra = None;
                    match self.detectar_sumatra() {
                        Some(p) => dialogs::info(
                            "SumatraPDF Detectado",
                            &format!("SumatraPDF ha sido detectado exitosamente en:\n{p}"),
                        ),
                        None => dialogs::warning(
                            "No Encontrado",
                            "No se encontró SumatraPDF automáticamente. Selecciona el ejecutable manualmente.",
                        ),
                    }
                    return;
                }
                Some(true) => {}
            }
        }
        if let Some(path) = dialogs::pick_exe("Localizar SumatraPDF.exe") {
            if path.is_file() {
                let s = path.to_string_lossy().to_string();
                if s.to_lowercase().ends_with(".exe") {
                    self.sumatra = Some(s.clone());
                    self.guardar_config_sumatra();
                    dialogs::info("Éxito", &format!("SumatraPDF configurado correctamente en:\n{s}"));
                } else {
                    dialogs::error("Archivo Incorrecto", "Por favor selecciona el ejecutable SumatraPDF.exe.");
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Opciones compartidas
    // ------------------------------------------------------------------

    /// `cargar_y_cachear_logo` (solo recarga si cambió la ruta o el switch).
    fn logo(&mut self) -> Option<Arc<image::RgbaImage>> {
        let key = (self.logo_enabled, self.logo_path.clone());
        if self.logo_cache_key.as_ref() != Some(&key) {
            self.logo_cache = if self.logo_enabled { layout::cargar_logo(&self.logo_path) } else { None };
            self.logo_cache_key = Some(key);
        }
        self.logo_cache.clone()
    }

    fn label_options(&mut self) -> LabelOptions {
        LabelOptions {
            fonts: self.label_fonts.clone(),
            logo: self.logo(),
            fecha: self.fecha_enabled.then(layout::texto_fecha_actual),
            quitar_simbolos: self.quitar_simbolos,
        }
    }

    pub fn al_cambiar_switch_logo(&mut self) {
        self.cfg.set_logo_enabled(self.logo_enabled);
    }

    pub fn on_toggle_fecha(&mut self) {
        self.cfg.set_fecha_enabled(self.fecha_enabled);
    }

    pub fn on_logo_path_change(&mut self) {
        // Mejora: la ruta escrita a mano también se guarda (antes solo con "Buscar Logo").
        let p = py::strip(&self.logo_path).to_string();
        if Path::new(&p).is_file() {
            self.cfg.guardar_logo_path(&p);
        }
    }

    pub fn buscar_logo(&mut self) {
        if let Some(p) = dialogs::pick_image("Seleccionar archivo de logo") {
            self.logo_path = p.to_string_lossy().to_string();
            self.cfg.guardar_logo_path(&self.logo_path);
        }
    }

    pub fn al_seleccionar_impresora(&mut self) {
        self.cfg.set_printer_name(&self.printer);
    }

    /// `al_cambiar_quitar_simbolos`: guarda y limpia lo que ya esté escrito.
    pub fn al_cambiar_quitar_simbolos(&mut self) {
        self.cfg.set_quitar_simbolos_tabletas(self.quitar_simbolos);
        if self.quitar_simbolos {
            if !self.imei.is_empty() && self.imei.chars().any(|c| "'’‘`´\"".contains(c)) {
                self.imei = imei::sanitizar_serial_tableta(&self.imei);
            }
            self.limpiar_simbolos_masivos(true);
        }
    }

    pub fn aprender_modelo_actual(&mut self) {
        if self.cfg.guardar_nuevo_modelo(py::strip(&self.modelo)) {
            self.modelos = self.cfg.obtener_lista_modelos();
        }
    }

    // ------------------------------------------------------------------
    // Portapapeles
    // ------------------------------------------------------------------

    fn clipboard_text() -> Option<String> {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(t) => Some(t),
            Err(_) => {
                dialogs::warning("Portapapeles Vacío", "No hay contenido en el portapapeles para pegar.");
                None
            }
        }
    }

    /// Agrega texto al final de una caja (como `insert(END, …)`), sin pegarlo a la última línea.
    fn append(target: &mut String, text: &str) {
        if !target.is_empty() && !target.ends_with('\n') {
            target.push('\n');
        }
        target.push_str(text);
    }

    pub fn pegar_modelo(&mut self) {
        if let Some(c) = Self::clipboard_text() {
            if !c.is_empty() {
                self.modelo = imei::limpiar_modelo_pegado(&c);
            }
        }
    }

    pub fn pegar_imei(&mut self) {
        if let Some(c) = Self::clipboard_text() {
            if !c.is_empty() {
                let mut t = py::strip(&c).to_string();
                if self.quitar_simbolos {
                    t = imei::sanitizar_serial_tableta(&t);
                }
                self.imei = t;
            }
        }
    }

    // ------------------------------------------------------------------
    // Pestaña Código QR
    // ------------------------------------------------------------------

    pub fn imeis_qr(&self) -> Vec<String> {
        imei::imeis_del_texto(py::strip(&self.qr_text), self.quitar_simbolos)
    }

    pub fn pegar_imeis(&mut self) {
        if let Some(c) = Self::clipboard_text() {
            let c = py::strip(&c).to_string();
            if !c.is_empty() {
                Self::append(&mut self.qr_text, &(c + "\n"));
            }
        }
    }

    pub fn limpiar_imeis(&mut self) {
        self.qr_text.clear();
    }

    pub fn importar_archivo_imeis(&mut self) {
        let Some(path) = dialogs::pick_data_file("Seleccionar archivo de IMEIs (Excel / CSV / TXT)") else { return };
        let (imeis, modelo) = importer::extraer_imeis_y_modelo(&path);
        if imeis.is_empty() {
            dialogs::warning(
                "Sin IMEIs",
                "No se encontraron números de IMEI válidos (15 dígitos) en el archivo seleccionado.",
            );
            return;
        }
        Self::append(&mut self.qr_text, &(imeis.join("\n") + "\n"));
        self.autocompletar_modelo(modelo);
        dialogs::info(
            "Importación Exitosa",
            &format!("Se importaron {} IMEIs correctamente desde:\n{}", imeis.len(), file_name(&path)),
        );
    }

    fn autocompletar_modelo(&mut self, modelo: Option<String>) {
        if let Some(m) = modelo {
            if py::strip(&self.modelo).is_empty() {
                self.modelo = m;
                self.aprender_modelo_actual();
            }
        }
    }

    // ------------------------------------------------------------------
    // Pestaña Impresión Masiva
    // ------------------------------------------------------------------

    pub fn seriales_masivos(&self) -> Vec<String> {
        imei::seriales_masivos_del_texto(py::strip(&self.masivo_text), self.quitar_simbolos)
    }

    pub fn pegar_seriales_masivos(&mut self) {
        if let Some(c) = Self::clipboard_text() {
            let c = py::strip(&c).to_string();
            if !c.is_empty() {
                let contenido = imei::preparar_pegado_masivo(&c, self.quitar_simbolos);
                Self::append(&mut self.masivo_text, &(contenido + "\n"));
            }
        }
    }

    pub fn limpiar_simbolos_masivos(&mut self, silencioso: bool) {
        let texto = py::strip(&self.masivo_text).to_string();
        if texto.is_empty() {
            if !silencioso {
                dialogs::info("Sin Datos", "No hay seriales para procesar.");
            }
            return;
        }
        let (nuevo, modificados) = imei::limpiar_simbolos_masivos(&texto);
        self.masivo_text = nuevo;
        if !silencioso {
            dialogs::info(
                "Símbolos Eliminados",
                &format!("Se limpiaron los símbolos en {modificados} seriales.\n(Ejemplo: TRG'220144785 ➔ TRG220144785)"),
            );
        }
    }

    pub fn limpiar_seriales_masivos(&mut self) {
        self.masivo_text.clear();
    }

    pub fn importar_archivo_seriales_masivos(&mut self) {
        let Some(path) = dialogs::pick_data_file("Seleccionar archivo de Seriales / IMEIs (Excel / CSV / TXT)") else {
            return;
        };
        let (seriales, modelo) = importer::extraer_seriales_y_modelo(&path, self.quitar_simbolos);
        if seriales.is_empty() {
            dialogs::warning(
                "Sin Seriales",
                "No se encontraron números de serie o IMEIs válidos en el archivo seleccionado.",
            );
            return;
        }
        Self::append(&mut self.masivo_text, &(seriales.join("\n") + "\n"));
        self.autocompletar_modelo(modelo);
        dialogs::info(
            "Importación Exitosa",
            &format!("Se importaron {} seriales correctamente desde:\n{}", seriales.len(), file_name(&path)),
        );
    }

    // ------------------------------------------------------------------
    // Pestaña Procesador
    // ------------------------------------------------------------------

    pub fn proc_extraer_imeis(&mut self) {
        let texto = py::strip(&self.proc_input).to_string();
        if texto.is_empty() {
            self.proc_output.clear();
            self.proc_count = 0;
            self.proc_copy_enabled = false;
            return;
        }
        let unicos = imei::procesar_imeis(&texto, self.proc_omit, self.quitar_simbolos);
        if unicos.is_empty() {
            self.proc_output = SIN_IMEIS.into();
            self.proc_count = 0;
            self.proc_copy_enabled = false;
        } else {
            self.proc_output = unicos.join("\n");
            self.proc_count = unicos.len();
            self.proc_copy_enabled = true;
            let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            self.cfg.guardar_en_historial(&texto, &unicos, &now);
        }
    }

    pub fn proc_limpiar_campos(&mut self) {
        self.proc_input.clear();
        self.proc_output.clear();
        self.proc_count = 0;
        self.proc_copy_enabled = false;
        self.proc_focus_input = true;
    }

    pub fn proc_restaurar_desde_historial(&mut self, texto: &str) {
        self.proc_input = texto.to_string();
        self.proc_extraer_imeis();
    }

    pub fn proc_copiar_portapapeles(&mut self, ctx: &egui::Context) {
        let salida = py::strip(&self.proc_output).to_string();
        if !salida.is_empty() && !salida.contains(SIN_IMEIS) {
            ctx.copy_text(salida);
            self.proc_copied_at = Some(Instant::now());
        }
    }

    pub fn proc_importar_archivo(&mut self) {
        let Some(path) = dialogs::pick_data_file("Seleccionar archivo para Procesador (Excel / CSV / TXT)") else {
            return;
        };
        let (imeis, _) = importer::extraer_imeis_y_modelo(&path);
        if imeis.is_empty() {
            dialogs::warning("Sin IMEIs", "No se encontraron IMEIs válidos en el archivo seleccionado.");
            return;
        }
        self.proc_input = imeis.join("\n");
        self.proc_extraer_imeis();
        dialogs::info("Importación Exitosa", &format!("Se cargaron {} IMEIs en el Procesador.", imeis.len()));
    }

    // ------------------------------------------------------------------
    // Pestaña Gestión de Destinatario
    // ------------------------------------------------------------------

    pub fn on_destinatario_selected(&mut self, nombre: &str) {
        if let Some(d) = self.dest.get(nombre) {
            self.envio_destinatario = d.nombre_destinatario;
            self.envio_origen = d.origen;
            self.envio_destino = d.destino;
        }
    }

    pub fn guardar_destinatario_actual(&mut self) {
        if py::strip(&self.envio_destinatario).is_empty() {
            dialogs::warning("Campo Vacío", "El campo 'Nombre del DESTINATARIO' no puede estar vacío.");
            return;
        }
        self.save_dest_dialog = Some(SaveDestDialog { name: String::new(), focus: true });
    }

    /// Continúa `guardar_destinatario_actual` cuando el usuario acepta el nombre clave.
    pub fn confirmar_guardar_destinatario(&mut self, nombre_clave: &str) {
        let clave = py::strip(nombre_clave).to_string();
        if clave.is_empty() {
            return;
        }
        if self.dest.contains(&clave)
            && !dialogs::ask_yes_no(
                "Sobrescribir",
                &format!("El destinatario '{clave}' ya existe.\n¿Deseas sobrescribir?"),
            )
        {
            return;
        }
        self.dest.set(
            &clave,
            &Destinatario {
                nombre_destinatario: py::strip(&self.envio_destinatario).to_string(),
                origen: py::strip(&self.envio_origen).to_string(),
                destino: py::strip(&self.envio_destino).to_string(),
            },
        );
        self.save_destinatarios();
        self.dest_selected = clave;
    }

    fn save_destinatarios(&self) {
        if let Err(e) = self.dest.save() {
            dialogs::error("Error al Guardar", &format!("No se pudo guardar la lista de destinatarios:\n{e}"));
        }
    }

    pub fn eliminar_destinatario_seleccionado(&mut self) {
        let clave = self.dest_selected.clone();
        if clave.is_empty() {
            dialogs::warning("Nada seleccionado", "Selecciona un destinatario de la lista para eliminar.");
            return;
        }
        if self.dest.contains(&clave)
            && dialogs::ask_yes_no("Confirmar", &format!("¿Seguro que quieres eliminar a '{clave}'?"))
        {
            self.dest.remove(&clave);
            self.save_destinatarios();
            self.envio_destinatario.clear();
            self.envio_origen.clear();
            self.envio_destino.clear();
            self.dest_selected.clear();
        }
    }

    pub fn open_gmaps(&self) {
        let ubicacion = py::strip(&self.envio_destino);
        if ubicacion.is_empty() {
            dialogs::warning("Entrada Vacía", "El campo de destino está vacío.");
            return;
        }
        if let Some(link) = layout::google_maps_link(ubicacion) {
            if let Err(e) = open_url(&link) {
                dialogs::error("Error al Abrir Enlace", &format!("No se pudo abrir el enlace:\n{e}"));
            }
        }
    }

    // ------------------------------------------------------------------
    // Generación e impresión
    // ------------------------------------------------------------------

    /// Ctrl+P / botones "Imprimir".
    pub fn imprimir(&mut self) {
        match self.tab {
            Tab::Barcode => self.generar_barcode(false, true),
            Tab::Masivo => self.generar_masiva(false, true),
            Tab::Envio => self.generar_envio(false, true),
            Tab::Qr => self.generar_qr(false, true),
            // Mejora: Ctrl+P en Procesador/Configuración ya no intenta imprimir un QR.
            Tab::Procesador | Tab::Config => {}
        }
    }

    pub fn guardar_pdf_masivo(&mut self) {
        self.generar_masiva(true, false);
    }

    fn generar_barcode(&mut self, guardar: bool, imprimir: bool) {
        let modelo = py::upper(py::strip(&self.modelo));
        let mut serial = py::upper(py::strip(&self.imei));
        if self.quitar_simbolos {
            serial = imei::sanitizar_serial_tableta(&serial);
        }
        if modelo.is_empty() {
            dialogs::error("Campo Obligatorio", "El campo 'Modelo' es obligatorio.");
            return;
        }
        let opts = self.label_options();
        let pages = vec![layout::barcode_page(&modelo, &serial, &opts)];
        self.finalizar(&pages, &modelo, &serial, guardar, imprimir);
    }

    fn generar_masiva(&mut self, guardar: bool, imprimir: bool) {
        let modelo = py::upper(py::strip(&self.modelo));
        let seriales: Vec<String> = self.seriales_masivos().into_iter().filter(|s| !py::strip(s).is_empty()).collect();
        if modelo.is_empty() {
            dialogs::error("Campo Obligatorio", "'Modelo' es un campo obligatorio.");
            return;
        }
        if seriales.is_empty() {
            dialogs::error("Campo Obligatorio", "Debe ingresar al menos un Serial/IMEI.");
            return;
        }
        let opts = self.label_options();
        let pages = layout::barcode_batch(&modelo, &seriales, &opts);
        let ident = format!("lote_{}_se", seriales.len());
        self.finalizar(&pages, &modelo, &ident, guardar, imprimir);
    }

    fn generar_qr(&mut self, guardar: bool, imprimir: bool) {
        let modelo = py::upper(py::strip(&self.modelo));
        let imeis = self.imeis_qr();
        if modelo.is_empty() {
            dialogs::error("Campo Obligatorio", "'Modelo' es un campo obligatorio.");
            return;
        }
        if !imeis.iter().any(|i| !py::strip(i).is_empty()) {
            dialogs::error("Campo Obligatorio", "Debe ingresar al menos un IMEI.");
            return;
        }
        let opts = self.label_options();
        let pages = vec![layout::qr_page(&modelo, &imeis, &opts)];
        self.finalizar(&pages, &modelo, "qr", guardar, imprimir);
    }

    fn generar_envio(&mut self, guardar: bool, imprimir: bool) {
        let destinatario = py::strip(&self.envio_destinatario).to_string();
        let origen = py::strip(&self.envio_origen).to_string();
        let destino = py::strip(&self.envio_destino).to_string();
        if destinatario.is_empty() {
            dialogs::error("Campo Obligatorio", "El campo 'Nombre del DESTINATARIO' es obligatorio.");
            return;
        }
        let cantidad = match py::strip(&self.envio_cantidad).parse::<i64>() {
            Ok(n) if n > 0 => n as usize,
            _ => {
                dialogs::error(
                    "Error en Cantidad",
                    "La cantidad de etiquetas debe ser un número entero mayor que cero.",
                );
                return;
            }
        };
        let pages = layout::envio_pages(&destinatario, &origen, &destino, cantidad);
        self.finalizar(&pages, &destinatario, "ENVIO_2X4", guardar, imprimir);
    }

    /// `_finalizar_generacion`.
    fn finalizar(&mut self, pages: &[Page], modelo: &str, ident: &str, guardar: bool, imprimir: bool) {
        let temp = match pdf::write_temp_pdf(pages, "mctools_") {
            Ok(p) => p,
            Err(_) => {
                dialogs::error("Error de Generación", "No se pudo crear el archivo PDF temporal.");
                return;
            }
        };
        self.temp_files.push(temp.clone());
        self.aprender_modelo_actual();
        let mut to_print = temp.clone();
        if guardar {
            let ident = if py::strip(ident).is_empty() { "sin_imei" } else { ident };
            let initial = format!("etiqueta_{modelo}_{ident}.pdf").replace(' ', "_");
            if let Some(dest) = dialogs::save_pdf("Guardar Etiqueta PDF", &initial) {
                match move_file(&temp, &dest) {
                    Ok(()) => {
                        self.temp_files.retain(|t| t != &temp);
                        to_print = dest.clone();
                        dialogs::info("Éxito", &format!("Etiqueta PDF guardada en:\n'{}'", dest.display()));
                    }
                    Err(e) => dialogs::error("Error al Guardar", &format!("No se pudo guardar el archivo:\n{e}")),
                }
            }
        }
        if imprimir {
            self.imprimir_pdf_directo(&to_print);
        }
    }

    fn imprimir_pdf_directo(&mut self, path: &Path) {
        if cfg!(windows) && !self.es_sumatra_configurado() {
            self.detectar_sumatra();
        }
        let sumatra = self.sumatra.clone();
        if let Err(e) = printing::print_pdf(path, &self.printer, sumatra.as_deref()) {
            dialogs::error("Error de Impresión", &format!("Ocurrió un error inesperado al imprimir:\n\n{e}"));
        }
    }

    // ------------------------------------------------------------------
    // Vista previa
    // ------------------------------------------------------------------

    /// Página que se muestra en la vista previa de la pestaña activa (la misma que se imprime).
    pub fn preview_page(&mut self) -> Option<Page> {
        let modelo = py::upper(py::strip(&self.modelo));
        match self.tab {
            Tab::Barcode => {
                let mut serial = py::upper(py::strip(&self.imei));
                if self.quitar_simbolos {
                    serial = imei::sanitizar_serial_tableta(&serial);
                }
                let opts = self.label_options();
                Some(layout::barcode_page(&modelo, &serial, &opts))
            }
            Tab::Masivo => {
                let primero = self.seriales_masivos().into_iter().next().unwrap_or_else(|| "EJEMPLO12345".into());
                let opts = self.label_options();
                Some(layout::barcode_page(&modelo, &primero, &opts))
            }
            Tab::Qr => {
                let imeis = self.imeis_qr();
                let opts = self.label_options();
                Some(layout::qr_page(&modelo, &imeis, &opts))
            }
            Tab::Envio => {
                // Como la vista previa original: si no hay nombre, muestra "NOMBRE DESTINATARIO".
                let nombre = if py::strip(&self.envio_destinatario).is_empty() {
                    "NOMBRE DESTINATARIO"
                } else {
                    self.envio_destinatario.as_str()
                };
                Some(layout::envio_page(nombre, &self.envio_origen, &self.envio_destino))
            }
            Tab::Procesador | Tab::Config => None,
        }
    }

    /// Clave que cambia cuando cambia algo que afecta a la vista previa.
    pub fn preview_key(&self, px: (u32, u32)) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.tab.hash(&mut h);
        px.hash(&mut h);
        self.quitar_simbolos.hash(&mut h);
        match self.tab {
            Tab::Barcode | Tab::Masivo | Tab::Qr => {
                self.modelo.hash(&mut h);
                self.logo_enabled.hash(&mut h);
                self.logo_path.hash(&mut h);
                if self.fecha_enabled {
                    layout::texto_fecha_actual().hash(&mut h);
                }
                match self.tab {
                    Tab::Barcode => self.imei.hash(&mut h),
                    Tab::Masivo => self.seriales_masivos().first().hash(&mut h),
                    _ => self.qr_text.hash(&mut h),
                }
            }
            Tab::Envio => {
                self.envio_destinatario.hash(&mut h);
                self.envio_origen.hash(&mut h);
                self.envio_destino.hash(&mut h);
            }
            _ => {}
        }
        h.finish()
    }

    pub fn cleanup_temp_files(&mut self) {
        for f in self.temp_files.drain(..) {
            let _ = std::fs::remove_file(f);
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// `shutil.move`: renombra o, si está en otra unidad, copia y borra.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)?;
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// `webbrowser.open`.
pub fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let w = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let (verb, target) = (w("open"), w(url));
        let r = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            )
        };
        if (r as isize) > 32 {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("ShellExecute falló ({})", r as isize)))
        }
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn().map(|_| ())
    }
}
