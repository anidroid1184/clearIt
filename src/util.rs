use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DIA: i64 = 86_400;
pub const MB: u64 = 1_000_000;

pub fn ahora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Tamaño legible en unidades decimales, como las muestra Archivos de Ubuntu.
pub fn tam(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 999.5 && i < U.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i < 2 || v >= 99.95 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i]).replace('.', ",")
    }
}

pub fn hace(t: i64, ahora: i64) -> String {
    let d = (ahora - t).max(0) / DIA;
    let plural = |n: i64, uno: &str, varios: &str| format!("hace {n} {}", if n == 1 { uno } else { varios });
    match d {
        0 => "hoy".into(),
        1 => "ayer".into(),
        2..=29 => plural(d, "día", "días"),
        30..=364 => plural((d / 30).min(11), "mes", "meses"),
        _ => plural(d / 365, "año", "años"),
    }
}

pub fn cuantos(n: usize, uno: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { varios })
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}

/// Carpetas personales según ~/.config/user-dirs.dirs, que en Ubuntu dependen del idioma.
pub fn carpeta_xdg(home: &Path, clave: &str, respaldo: &str) -> PathBuf {
    let texto = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let prefijo = format!("XDG_{clave}_DIR=");
    texto
        .lines()
        .find_map(|l| l.trim().strip_prefix(&prefijo))
        .map(|v| v.trim_matches('"'))
        .map(|v| match v.strip_prefix("$HOME/") {
            Some(r) => home.join(r),
            None => PathBuf::from(v),
        })
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(respaldo))
}

pub fn descargas(home: &Path) -> PathBuf {
    let p = carpeta_xdg(home, "DOWNLOAD", "Descargas");
    if p.is_dir() { p } else { home.join("Downloads") }
}

/// (total, usado, libre para el usuario) del sistema de archivos que contiene la ruta.
pub fn disco(ruta: &Path) -> Option<(u64, u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(ruta.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let f = s.f_frsize as u64;
    let (total, libre, disp) = (s.f_blocks as u64 * f, s.f_bfree as u64 * f, s.f_bavail as u64 * f);
    Some((total, total.saturating_sub(libre), disp))
}

/// Con `noatime` el sistema no anota cuándo se abrió un archivo.
pub fn sin_fecha_de_acceso(ruta: &Path) -> bool {
    let Ok(t) = std::fs::read_to_string("/proc/self/mounts") else { return false };
    t.lines()
        .filter_map(|l| {
            let mut c = l.split(' ').skip(1);
            let punto = c.next()?.replace("\\040", " ");
            let opciones = c.nth(1)?;
            ruta.starts_with(&punto).then(|| (punto.len(), opciones.split(',').any(|o| o == "noatime")))
        })
        .max_by_key(|(n, _)| *n)
        .is_some_and(|(_, no)| no)
}
