//! Lectura y escritura de `etiqueta_config.json` con el mismo formato y claves
//! que la versión original. Cada operación lee el archivo completo, cambia una
//! clave y lo vuelve a escribir, igual que antes, así se conservan las claves
//! que esta versión no conozca.

use super::pyjson;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Marca de que ya se quitaron los modelos de ejemplo de versiones antiguas.
const EJEMPLOS_LIMPIADOS: &str = "modelos_ejemplo_limpiados";

pub const CONFIG_FILE_NAME: &str = "etiqueta_config.json";

/// Modelos de ejemplo de versiones antiguas que se limpian de la configuración.
pub const PREPOPULATED_DEFAULTS: &[&str] = &[
    "iphone 16 pro max", "iphone 16 pro", "iphone 16 plus", "iphone 16",
    "iphone 15 pro max", "iphone 15 pro", "iphone 15 plus", "iphone 15",
    "iphone 14 pro max", "iphone 14 pro", "iphone 14 plus", "iphone 14",
    "iphone 13 pro max", "iphone 13 pro", "iphone 13 mini", "iphone 13",
    "iphone 12 pro max", "iphone 12 pro", "iphone 12 mini", "iphone 12",
    "iphone 11 pro max", "iphone 11 pro", "iphone 11",
    "ipad pro", "ipad air",
    "samsung galaxy s24 ultra", "samsung galaxy s23 ultra", "xiaomi redmi note",
];

fn is_prepopulated(m: &str) -> bool {
    let key = super::pycompat::lower(super::pycompat::strip(m));
    PREPOPULATED_DEFAULTS.contains(&key.as_str())
}

/// Un registro del historial del procesador de IMEIs.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub input_text: String,
    pub count: i64,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(dir: &Path) -> Self {
        Self { path: dir.join(CONFIG_FILE_NAME) }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `_read_config()`: devuelve `{}` si el archivo no existe o no es JSON válido.
    pub fn read(&self) -> Map<String, Value> {
        let Ok(bytes) = std::fs::read(&self.path) else {
            return Map::new();
        };
        let text = String::from_utf8_lossy(&bytes);
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }

    /// `_write_config()`: escribe con `json.dump(..., indent=4)`.
    pub fn write(&self, data: &Map<String, Value>) {
        let text = pyjson::dumps(&Value::Object(data.clone()), true);
        if let Err(e) = std::fs::write(&self.path, text) {
            eprintln!("Error al guardar configuración: {e}");
        }
    }

    fn set(&self, key: &str, value: Value) {
        let mut cfg = self.read();
        cfg.insert(key.to_string(), value);
        self.write(&cfg);
    }

    fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.read().get(key) {
            None => default,
            Some(v) => py_truthy(v),
        }
    }

    // --- Modelos aprendidos ---

    /// Modelos aprendidos.
    ///
    /// La versión original quitaba en cada lectura los modelos de ejemplo de
    /// versiones antiguas ("iphone 15 pro", "ipad air"…), así que si el usuario
    /// guardaba uno de esos nombres desaparecía de la lista. Ahora esa limpieza se
    /// hace una sola vez (se marca con `modelos_ejemplo_limpiados`) y después se
    /// respeta lo que el usuario guarde.
    pub fn obtener_lista_modelos(&self) -> Vec<String> {
        let mut cfg = self.read();
        let modelos: Vec<Value> = match cfg.get("custom_modelos") {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        let ya_limpio = matches!(cfg.get(EJEMPLOS_LIMPIADOS), Some(Value::Bool(true)));
        let limpios: Vec<String> = modelos
            .iter()
            .filter_map(|m| m.as_str())
            .filter(|m| ya_limpio || !is_prepopulated(m))
            .map(|m| m.to_string())
            .collect();
        if !ya_limpio {
            if limpios.len() != modelos.len() {
                cfg.insert(
                    "custom_modelos".into(),
                    Value::Array(limpios.iter().cloned().map(Value::String).collect()),
                );
            }
            cfg.insert(EJEMPLOS_LIMPIADOS.into(), Value::Bool(true));
            self.write(&cfg);
        }
        limpios
    }

    /// Agrega un modelo al inicio de la lista si no existe (sin distinguir mayúsculas).
    pub fn guardar_nuevo_modelo(&self, modelo_texto: &str) -> bool {
        let modelo_clean = super::pycompat::strip(modelo_texto);
        if modelo_clean.chars().count() < 2 {
            return false;
        }
        // Aplica la limpieza única de ejemplos antes de agregar.
        let mut modelos = self.obtener_lista_modelos();
        let lower = super::pycompat::lower(modelo_clean);
        if modelos.iter().any(|m| super::pycompat::lower(m) == lower) {
            return false;
        }
        modelos.insert(0, modelo_clean.to_string());
        let mut cfg = self.read();
        cfg.insert(
            "custom_modelos".into(),
            Value::Array(modelos.into_iter().map(Value::String).collect()),
        );
        self.write(&cfg);
        true
    }

    // --- Logo ---

    /// Ruta del logo guardada, o "logo.png" si no existe.
    pub fn cargar_logo_path(&self) -> String {
        if let Some(Value::String(p)) = self.read().get("logo_path") {
            if !p.is_empty() && Path::new(p).is_file() {
                return p.clone();
            }
        }
        "logo.png".into()
    }

    pub fn guardar_logo_path(&self, logo_path: &str) {
        if !logo_path.is_empty() {
            self.set("logo_path", Value::String(logo_path.into()));
        }
    }

    pub fn logo_enabled(&self) -> bool {
        self.get_bool("logo_enabled", true)
    }

    pub fn set_logo_enabled(&self, enabled: bool) {
        self.set("logo_enabled", Value::Bool(enabled));
    }

    // --- Fecha ---

    pub fn fecha_enabled(&self) -> bool {
        self.get_bool("fecha_enabled", true)
    }

    pub fn set_fecha_enabled(&self, enabled: bool) {
        self.set("fecha_enabled", Value::Bool(enabled));
    }

    // --- Seriales de tabletas ---

    pub fn quitar_simbolos_tabletas(&self) -> bool {
        self.get_bool("quitar_simbolos_tabletas", true)
    }

    pub fn set_quitar_simbolos_tabletas(&self, enabled: bool) {
        self.set("quitar_simbolos_tabletas", Value::Bool(enabled));
    }

    // --- Impresora ---

    pub fn printer_name(&self) -> String {
        match self.read().get("printer_name") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        }
    }

    pub fn set_printer_name(&self, name: &str) {
        self.set("printer_name", Value::String(name.into()));
    }

    // --- SumatraPDF ---

    pub fn sumatra_path(&self) -> Option<String> {
        match self.read().get("sumatra_pdf_path") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn set_sumatra_path(&self, path: &str) {
        self.set("sumatra_pdf_path", Value::String(path.into()));
    }

    // --- Historial del procesador ---

    pub fn imei_history(&self) -> Vec<HistoryEntry> {
        let cfg = self.read();
        let Some(Value::Array(items)) = cfg.get("imei_history") else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|v| v.as_object())
            .map(|o| HistoryEntry {
                timestamp: o.get("timestamp").and_then(|v| v.as_str()).unwrap_or("").into(),
                input_text: o.get("input_text").and_then(|v| v.as_str()).unwrap_or("").into(),
                count: o.get("count").and_then(|v| v.as_i64()).unwrap_or(0),
                preview: o.get("preview").and_then(|v| v.as_str()).unwrap_or("").into(),
            })
            .collect()
    }

    /// `proc_guardar_en_historial`: inserta al inicio y conserva los últimos 10.
    pub fn guardar_en_historial(&self, texto_crudo: &str, imeis_unicos: &[String], now: &str) {
        if texto_crudo.is_empty() {
            return;
        }
        let mut preview = imeis_unicos.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
        if imeis_unicos.len() > 3 {
            preview.push_str("...");
        }
        let mut cfg = self.read();
        let mut historial: Vec<Value> = match cfg.get("imei_history") {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        if let Some(first) = historial.first() {
            if first.get("input_text").and_then(|v| v.as_str()) == Some(texto_crudo) {
                return;
            }
        }
        let mut registro = Map::new();
        registro.insert("timestamp".into(), Value::String(now.into()));
        registro.insert("input_text".into(), Value::String(texto_crudo.into()));
        registro.insert("count".into(), Value::from(imeis_unicos.len() as i64));
        registro.insert("preview".into(), Value::String(preview));
        historial.insert(0, Value::Object(registro));
        historial.truncate(10);
        cfg.insert("imei_history".into(), Value::Array(historial));
        self.write(&cfg);
    }

    /// `eliminar_registro(index)` de la ventana de historial.
    pub fn eliminar_de_historial(&self, index: usize) {
        let mut cfg = self.read();
        if let Some(Value::Array(a)) = cfg.get_mut("imei_history") {
            if index < a.len() {
                a.remove(index);
                self.write(&cfg);
            }
        }
    }
}

/// Valor de verdad de Python (`bool(x)`).
pub fn py_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modelos_y_flags() {
        let dir = std::env::temp_dir().join(format!("mct_cfg_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ConfigStore::new(&dir);
        let _ = std::fs::remove_file(store.path());
        assert!(store.logo_enabled());
        store.set_logo_enabled(false);
        assert!(!store.logo_enabled());
        assert!(store.guardar_nuevo_modelo(" Galaxy A55 "));
        assert!(!store.guardar_nuevo_modelo("galaxy a55"));
        assert_eq!(store.obtener_lista_modelos(), vec!["Galaxy A55"]);
        let text = std::fs::read_to_string(store.path()).unwrap();
        assert_eq!(
            text,
            "{\n    \"logo_enabled\": false,\n    \"modelos_ejemplo_limpiados\": true,\n    \"custom_modelos\": [\n        \"Galaxy A55\"\n    ]\n}"
        );
    }

    #[test]
    fn modelos_de_ejemplo_se_limpian_una_sola_vez() {
        let dir = std::env::temp_dir().join(format!("mct_cfg_ej_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ConfigStore::new(&dir);
        // Configuración vieja con modelos de ejemplo mezclados con uno propio.
        std::fs::write(
            store.path(),
            "{\"custom_modelos\": [\"iphone 16 pro\", \"Moto G84\", \"ipad air\"]}",
        )
        .unwrap();
        assert_eq!(store.obtener_lista_modelos(), vec!["Moto G84"]);
        // Después de la limpieza, un modelo con nombre de ejemplo se conserva.
        assert!(store.guardar_nuevo_modelo("iPhone 15 Pro"));
        assert_eq!(store.obtener_lista_modelos(), vec!["iPhone 15 Pro", "Moto G84"]);
        assert_eq!(store.obtener_lista_modelos(), vec!["iPhone 15 Pro", "Moto G84"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
