//! Destinatarios guardados (`destinatarios_etiquetas.json`), mismo formato que la
//! versión original (`json.dump(..., indent=4, ensure_ascii=False)`).

use super::pyjson;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const DESTINATARIOS_FILE: &str = "destinatarios_etiquetas.json";

/// Copia incluida en el ejecutable, usada si no existe el archivo junto al .exe
/// (igual que el recurso empaquetado por PyInstaller).
pub const DESTINATARIOS_POR_DEFECTO: &str = include_str!("../../destinatarios_etiquetas.json");

#[derive(Debug, Clone, PartialEq)]
pub struct Destinatario {
    pub nombre_destinatario: String,
    pub origen: String,
    pub destino: String,
}

pub struct DestinatariosStore {
    path: PathBuf,
    pub data: Map<String, Value>,
}

impl DestinatariosStore {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(DESTINATARIOS_FILE);
        let text = match std::fs::read(&path) {
            Ok(b) => String::from_utf8_lossy(&b).to_string(),
            Err(_) => DESTINATARIOS_POR_DEFECTO.to_string(),
        };
        let data = match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        Self { path, data }
    }

    pub fn save(&self) -> Result<(), String> {
        let text = pyjson::dumps(&Value::Object(self.data.clone()), false);
        std::fs::write(&self.path, text).map_err(|e| e.to_string())
    }

    /// Nombres clave ordenados (`sorted(keys)` de Python: orden por puntos de código).
    pub fn nombres(&self) -> Vec<String> {
        let mut n: Vec<String> = self.data.keys().cloned().collect();
        n.sort();
        n
    }

    pub fn get(&self, clave: &str) -> Option<Destinatario> {
        let datos = self.data.get(clave)?;
        let s = |k: &str, d: &str| -> String {
            match datos.get(k) {
                Some(Value::String(v)) => v.clone(),
                Some(Value::Null) | None => d.to_string(),
                Some(other) => other.to_string(),
            }
        };
        Some(Destinatario {
            nombre_destinatario: s("nombre_destinatario", clave),
            origen: s("origen", ""),
            destino: s("destino", ""),
        })
    }

    pub fn contains(&self, clave: &str) -> bool {
        self.data.contains_key(clave)
    }

    pub fn set(&mut self, clave: &str, d: &Destinatario) {
        let mut m = Map::new();
        m.insert("nombre_destinatario".into(), Value::String(d.nombre_destinatario.clone()));
        m.insert("origen".into(), Value::String(d.origen.clone()));
        m.insert("destino".into(), Value::String(d.destino.clone()));
        self.data.insert(clave.to_string(), Value::Object(m));
    }

    pub fn remove(&mut self, clave: &str) {
        self.data.shift_remove(clave);
    }
}
