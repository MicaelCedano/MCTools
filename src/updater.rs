//! Actualización automática desde GitHub Releases.
//!
//! Usa el mismo origen y las mismas reglas que la versión original
//! (`releases/latest`, comparación con `parse_version`, primer asset `.exe`), así
//! que la versión vieja (Python) también detecta e instala esta versión. La nueva
//! ya no necesita `updater.exe`: el propio ejecutable se reemplaza a sí mismo.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";

/// `parse_version` de la versión original: conserva dígitos y puntos, convierte
/// cada parte a entero (0 si no se puede) y rellena hasta 3 partes.
pub fn parse_version(v: &str) -> (u64, u64, u64) {
    let cleaned: String = v.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    let mut parts: Vec<u64> = cleaned.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    (parts[0], parts[1], parts[2])
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// Tag (o título si el tag no tiene dígitos), p. ej. "v4.0.1".
    pub tag: String,
    /// Versión sin la "v" inicial.
    pub version: String,
    /// URL del primer asset que termina en ".exe".
    pub exe_url: Option<String>,
    pub html_url: String,
}

/// Interpreta la respuesta JSON de `releases/latest` igual que la versión original.
pub fn parse_release(data: &serde_json::Value) -> Release {
    let s = |k: &str| data.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut tag = s("tag_name");
    let mut version = tag.trim_start_matches('v').to_string();
    if !version.chars().any(|c| c.is_ascii_digit()) {
        let title = s("name");
        if !title.is_empty() {
            tag = title.clone();
            version = title.trim_start_matches('v').to_string();
        }
    }
    let exe_url = data
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find(|a| a.get("name").and_then(|n| n.as_str()).unwrap_or("").ends_with(".exe"))
        })
        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
        .map(|s| s.to_string());
    let html_url = {
        let h = s("html_url");
        if h.is_empty() {
            format!("https://github.com/{}/{}/releases", crate::REPO_OWNER, crate::REPO_NAME)
        } else {
            h
        }
    };
    Release { tag, version, exe_url, html_url }
}

/// ¿`latest` es más nueva que `current`?
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current.trim_start_matches('v'))
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(timeout).try_proxy_from_env(true).user_agent(USER_AGENT).build()
}

/// Consulta la última versión publicada.
pub fn fetch_latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/{}/releases/latest", crate::REPO_OWNER, crate::REPO_NAME);
    let resp = agent(Duration::from_secs(10)).get(&url).call().map_err(|e| e.to_string())?;
    let data: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    Ok(parse_release(&data))
}

/// Descarga el nuevo ejecutable a la carpeta temporal, informando el progreso
/// (bytes descargados, total). Comprueba que el archivo esté completo y que sea
/// un ejecutable de Windows antes de darlo por bueno.
pub fn download(url: &str, mut progress: impl FnMut(u64, u64)) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = std::env::temp_dir().join(format!("mctools_update_{stamp}.exe"));
    let resp = agent(Duration::from_secs(300)).get(url).call().map_err(|e| e.to_string())?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let check = verify_download(&dest, total);
    if let Err(e) = check {
        let _ = std::fs::remove_file(&dest);
        return Err(e);
    }
    Ok(dest)
}

/// El archivo descargado debe estar completo y empezar con la firma "MZ".
pub fn verify_download(path: &Path, expected_len: u64) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if expected_len > 0 && meta.len() != expected_len {
        return Err(format!("Descarga incompleta ({} de {} bytes)", meta.len(), expected_len));
    }
    let mut head = [0u8; 2];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).map_err(|e| e.to_string())?;
    if &head != b"MZ" {
        return Err("El archivo descargado no es un ejecutable válido".into());
    }
    Ok(())
}

/// Reemplaza el ejecutable actual por `new_exe` y abre la nueva versión.
/// Si todo sale bien, termina el proceso actual.
pub fn install_and_restart(new_exe: &Path) -> Result<(), String> {
    if !new_exe.is_file() {
        return Err("No se encontró el archivo de actualización listo para instalar.".into());
    }
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    self_replace::self_replace(new_exe).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(new_exe);
    std::process::Command::new(&current)
        .current_dir(current.parent().unwrap_or(Path::new(".")))
        .spawn()
        .map_err(|e| e.to_string())?;
    std::process::exit(0);
}

/// Borra `McTools.exe.old` si quedó de una actualización hecha por la versión vieja.
pub fn limpiar_archivos_antiguos() {
    if let Ok(exe) = std::env::current_exe() {
        let mut old = exe.into_os_string();
        old.push(".old");
        let old = PathBuf::from(old);
        if old.exists() {
            let _ = std::fs::remove_file(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versiones_como_python() {
        assert_eq!(parse_version("3.9.1"), (3, 9, 1));
        assert_eq!(parse_version("v4.0"), (4, 0, 0));
        assert_eq!(parse_version("4..1"), (4, 0, 1));
        assert_eq!(parse_version("EtiquetaPro"), (0, 0, 0));
        assert_eq!(parse_version("4.0.0.7"), (4, 0, 0));
        assert!(is_newer("4.0.0", "3.9.1"));
        assert!(!is_newer("4.0.0", "4.0.0"));
        assert!(is_newer("4.0.1", "v4.0.0"));
    }

    #[test]
    fn release_json() {
        let data = serde_json::json!({
            "tag_name": "v4.0.0",
            "html_url": "https://github.com/MicaelCedano/McTools/releases/tag/v4.0.0",
            "assets": [
                {"name": "notas.txt", "browser_download_url": "x"},
                {"name": "McTools.exe", "browser_download_url": "https://e/McTools.exe"},
                {"name": "otro.exe", "browser_download_url": "https://e/otro.exe"}
            ]
        });
        let r = parse_release(&data);
        assert_eq!(r.tag, "v4.0.0");
        assert_eq!(r.version, "4.0.0");
        assert_eq!(r.exe_url.as_deref(), Some("https://e/McTools.exe"));
        // La versión vieja (3.9.1) también vería esta versión como nueva.
        assert!(is_newer(&r.version, "3.9.1"));

        let sin_digitos = serde_json::json!({"tag_name": "EtiquetaPro", "name": "v4.1.0"});
        let r = parse_release(&sin_digitos);
        assert_eq!(r.tag, "v4.1.0");
        assert_eq!(r.version, "4.1.0");
        assert_eq!(r.exe_url, None);
    }
}
