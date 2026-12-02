//! Impresión de PDFs y detección de SumatraPDF / impresoras.
//!
//! Mismo comportamiento que la versión original:
//! - SumatraPDF (`-print-to "<impresora>" -silent` o `-print-to-default -silent`).
//! - Sin SumatraPDF: verbo `printto` de Windows (o `print` si falla).
//! - En macOS / Linux: `lpr` / `lp`.

use std::path::{Path, PathBuf};

/// Texto que la interfaz usa cuando no hay impresoras o se quiere la del sistema.
pub const DEFAULT_PRINTER_LABEL: &str = "Impresora Predeterminada";

/// `os.path.exists(p) and os.path.isfile(p)`.
pub fn is_file(p: &str) -> bool {
    !p.is_empty() && Path::new(p).is_file()
}

/// Lista de impresoras instaladas (locales y conexiones).
pub fn list_printers() -> Vec<String> {
    #[cfg(windows)]
    {
        win::list_printers()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Impresora predeterminada del sistema ("" si no hay).
pub fn default_printer() -> String {
    #[cfg(windows)]
    {
        win::default_printer()
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

/// Impresora activa al iniciar: la guardada si existe, si no la predeterminada,
/// si no la primera, si no "Impresora Predeterminada".
pub fn initial_printer(saved: &str, printers: &[String], system_default: &str) -> String {
    if !saved.is_empty() && printers.iter().any(|p| p == saved) {
        saved.to_string()
    } else if !system_default.is_empty() {
        system_default.to_string()
    } else {
        printers.first().cloned().unwrap_or_else(|| DEFAULT_PRINTER_LABEL.to_string())
    }
}

/// Rutas donde se busca SumatraPDF (en el mismo orden que la versión original).
pub fn sumatra_candidates(exe_dir: &Path) -> Vec<PathBuf> {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let user_profile = env("USERPROFILE", "");
    let program_files = env("ProgramFiles", "C:\\Program Files");
    let program_files_x86 = env("ProgramFiles(x86)", "C:\\Program Files (x86)");
    let local_app_data = env("LOCALAPPDATA", "");
    let app_data = env("APPDATA", "");
    let j = |base: &str, parts: &[&str]| {
        let mut p = PathBuf::from(base);
        for part in parts {
            p.push(part);
        }
        p
    };
    vec![
        exe_dir.join("SumatraPDF.exe"),
        j(&local_app_data, &["SumatraPDF", "SumatraPDF.exe"]),
        j(&program_files, &["SumatraPDF", "SumatraPDF.exe"]),
        j(&program_files_x86, &["SumatraPDF", "SumatraPDF.exe"]),
        j(&app_data, &["SumatraPDF", "SumatraPDF.exe"]),
        j(&user_profile, &["Downloads", "SumatraPDF.exe"]),
        j(&user_profile, &["Desktop", "SumatraPDF.exe"]),
        PathBuf::from("C:\\SumatraPDF\\SumatraPDF.exe"),
        PathBuf::from("SumatraPDF.exe"),
    ]
}

/// `detectar_sumatra_si_no_configurado`: candidatos, PATH (`where`) y registro.
pub fn detect_sumatra(exe_dir: &Path) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    for c in sumatra_candidates(exe_dir) {
        let s = c.to_string_lossy().to_string();
        if c.is_file() {
            return Some(s);
        }
    }
    #[cfg(windows)]
    {
        if let Some(p) = win::where_sumatra() {
            return Some(p);
        }
        if let Some(p) = win::registry_sumatra() {
            return Some(p);
        }
    }
    None
}

/// Envía un PDF a imprimir. `sumatra` es la ruta de SumatraPDF si está configurado.
pub fn print_pdf(file: &Path, printer: &str, sumatra: Option<&str>) -> Result<(), String> {
    if !file.exists() {
        return Err(format!("El archivo a imprimir no fue encontrado: {}", file.display()));
    }
    let printer = printer.trim();
    #[cfg(windows)]
    {
        win::print(file, printer, sumatra)
    }
    #[cfg(not(windows))]
    {
        let _ = sumatra;
        let mac = cfg!(target_os = "macos");
        let mut cmd = std::process::Command::new(if mac { "lpr" } else { "lp" });
        if printer != DEFAULT_PRINTER_LABEL {
            cmd.arg(if mac { "-P" } else { "-d" }).arg(printer);
        }
        cmd.arg(file);
        match cmd.status() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("El comando de impresión terminó con {s}")),
            Err(_) => Err(
                "Comando de impresión no encontrado. Asegúrate de tener SumatraPDF configurado en Windows o lpr/lp en Unix."
                    .into(),
            ),
        }
    }
}

#[cfg(windows)]
mod win {
    use super::DEFAULT_PRINTER_LABEL;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use windows_sys::Win32::Graphics::Printing::{
        EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
    };
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe fn from_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }

    pub fn list_printers() -> Vec<String> {
        unsafe {
            let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
            let mut needed = 0u32;
            let mut returned = 0u32;
            EnumPrintersW(flags, std::ptr::null(), 4, std::ptr::null_mut(), 0, &mut needed, &mut returned);
            if needed == 0 {
                return Vec::new();
            }
            let mut buf = vec![0u8; needed as usize];
            if EnumPrintersW(flags, std::ptr::null(), 4, buf.as_mut_ptr(), needed, &mut needed, &mut returned) == 0 {
                return Vec::new();
            }
            let infos = std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, returned as usize);
            infos.iter().map(|i| from_wide(i.pPrinterName)).filter(|s| !s.is_empty()).collect()
        }
    }

    pub fn default_printer() -> String {
        unsafe {
            let mut size = 0u32;
            GetDefaultPrinterW(std::ptr::null_mut(), &mut size);
            if size == 0 {
                return String::new();
            }
            let mut buf = vec![0u16; size as usize];
            if GetDefaultPrinterW(buf.as_mut_ptr(), &mut size) == 0 {
                return String::new();
            }
            from_wide(buf.as_ptr())
        }
    }

    pub fn where_sumatra() -> Option<String> {
        let out = std::process::Command::new("where")
            .arg("SumatraPDF.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let first = text.trim().lines().next()?.trim().to_string();
        super::is_file(&first).then_some(first)
    }

    fn reg_default_value(root: HKEY, subkey: &str) -> Option<String> {
        unsafe {
            let sub = wide(subkey);
            let mut size = 0u32;
            let rc = RegGetValueW(root, sub.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size);
            if rc != 0 || size == 0 {
                return None;
            }
            let mut buf = vec![0u16; (size as usize).div_ceil(2)];
            let rc = RegGetValueW(
                root,
                sub.as_ptr(),
                std::ptr::null(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut _,
                &mut size,
            );
            if rc != 0 {
                return None;
            }
            Some(from_wide(buf.as_ptr()))
        }
    }

    pub fn registry_sumatra() -> Option<String> {
        let keys = [
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\SumatraPDF.exe"),
            (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\SumatraPDF.exe"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\SumatraPDF"),
            (HKEY_CURRENT_USER, r"SOFTWARE\SumatraPDF"),
        ];
        keys.iter()
            .filter_map(|(root, sub)| reg_default_value(*root, sub))
            .find(|v| super::is_file(v))
    }

    fn shell_execute(verb: &str, file: &Path, params: Option<&str>) -> Result<(), String> {
        let verb_w = wide(verb);
        let file_w = wide(&file.to_string_lossy());
        let params_w = params.map(wide);
        let dir_w = wide(".");
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb_w.as_ptr(),
                file_w.as_ptr(),
                params_w.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                dir_w.as_ptr(),
                0,
            )
        };
        if (r as isize) > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute '{verb}' falló (código {})", r as isize))
        }
    }

    pub fn print(file: &Path, printer: &str, sumatra: Option<&str>) -> Result<(), String> {
        let sumatra = sumatra.filter(|s| super::is_file(s));
        if printer == DEFAULT_PRINTER_LABEL {
            if let Some(s) = sumatra {
                std::process::Command::new(s)
                    .arg("-print-to-default")
                    .arg("-silent")
                    .arg(file)
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            } else {
                shell_execute("print", file, None)
            }
        } else if let Some(s) = sumatra {
            std::process::Command::new(s)
                .arg("-print-to")
                .arg(printer)
                .arg("-silent")
                .arg(file)
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        } else {
            shell_execute("printto", file, Some(&format!("\"{printer}\"")))
                .or_else(|_| shell_execute("print", file, None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impresora_inicial() {
        let ps = vec!["A".to_string(), "B".to_string()];
        assert_eq!(initial_printer("B", &ps, "A"), "B");
        assert_eq!(initial_printer("X", &ps, "A"), "A");
        assert_eq!(initial_printer("", &ps, ""), "A");
        assert_eq!(initial_printer("", &[], ""), DEFAULT_PRINTER_LABEL);
    }
}
