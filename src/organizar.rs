//! Ordena los archivos sueltos de una carpeta. Primero propone, después mueve, y se puede deshacer.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Movimiento {
    pub de: PathBuf,
    pub a: PathBuf,
}

pub fn tipo(ruta: &Path) -> &'static str {
    let e = ruta.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match e.as_str() {
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "epub" | "mobi" | "tex" => "Documentos",
        "xls" | "xlsx" | "ods" | "csv" | "tsv" | "ppt" | "pptx" | "odp" => "Hojas y presentaciones",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "heic" | "bmp" | "tif" | "tiff" | "avif" | "xcf" | "psd" | "cr2" | "cr3" | "nef" | "arw" | "dng" => "Imágenes",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "Videos",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus" | "aac" => "Audio",
        "zip" | "rar" | "7z" | "gz" | "xz" | "bz2" | "zst" | "tgz" | "tar" => "Comprimidos",
        "deb" | "rpm" | "iso" | "img" | "appimage" | "exe" | "msi" | "run" | "flatpakref" | "apk" => "Instaladores",
        "stl" | "step" | "stp" | "3mf" | "obj" | "glb" | "dxf" | "dwg" | "gcode" | "kicad_pcb" | "kicad_sch" => "Diseño y 3D",
        "py" | "js" | "ts" | "rs" | "c" | "cpp" | "h" | "ino" | "java" | "go" | "sh" | "html" | "css" | "json" | "ipynb" | "sql"
        | "yaml" | "yml" | "xml" => "Código y datos",
        _ => "Otros",
    }
}

/// Solo archivos sueltos: no entra en carpetas ni toca ocultos, enlaces o descargas en curso.
pub fn proponer(carpeta: &Path, por_ano: bool) -> io::Result<Vec<Movimiento>> {
    let mut v = vec![];
    let mut usados = HashSet::new();
    for e in std::fs::read_dir(carpeta)? {
        let e = e?;
        let (nombre, ruta) = (e.file_name(), e.path());
        let Ok(m) = e.metadata() else { continue };
        let texto = nombre.to_string_lossy();
        let en_curso = [".crdownload", ".part", ".partial", ".tmp"].iter().any(|x| texto.ends_with(x));
        if !m.is_file() || texto.starts_with('.') || en_curso {
            continue;
        }
        let mut destino = carpeta.join(tipo(&ruta));
        if por_ano {
            let t = m.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            destino.push(ano(t).to_string());
        }
        let mut a = destino.join(&nombre);
        let mut i = 2;
        while a.symlink_metadata().is_ok() || usados.contains(&a) {
            let base = ruta.file_stem().unwrap_or_default().to_string_lossy();
            let ext = ruta.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
            a = destino.join(format!("{base} ({i}){ext}"));
            i += 1;
        }
        usados.insert(a.clone());
        v.push(Movimiento { de: ruta, a });
    }
    v.sort_by(|x, y| x.a.cmp(&y.a));
    Ok(v)
}

fn ano(t: i64) -> i32 {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&(t as libc::time_t), &mut tm) };
    tm.tm_year + 1900
}

/// Renombra sin pisar nunca un archivo existente, aunque aparezca en el último instante.
pub fn mover(de: &Path, a: &Path) -> io::Result<()> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (x, y) = (c(de)?, c(a)?);
    let r = unsafe { libc::renameat2(libc::AT_FDCWD, x.as_ptr(), libc::AT_FDCWD, y.as_ptr(), libc::RENAME_NOREPLACE) };
    if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Devuelve lo que sí se movió y cuántos fallaron.
pub fn aplicar(plan: &[Movimiento]) -> (Vec<Movimiento>, usize) {
    let hechos: Vec<_> = plan
        .iter()
        .filter(|m| m.a.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && mover(&m.de, &m.a).is_ok())
        .cloned()
        .collect();
    let fallos = plan.len() - hechos.len();
    (hechos, fallos)
}

/// Devuelve cada archivo a su sitio y quita las carpetas que queden vacías.
/// Lo que no se pudo devolver queda en la respuesta para intentarlo otra vez.
pub fn deshacer(hechos: &[Movimiento]) -> Vec<Movimiento> {
    let pendientes: Vec<_> = hechos.iter().filter(|m| mover(&m.a, &m.de).is_err()).cloned().collect();
    for m in hechos {
        let raiz = m.de.parent();
        let mut d = m.a.parent();
        while let Some(x) = d {
            if Some(x) == raiz || std::fs::remove_dir(x).is_err() {
                break;
            }
            d = x.parent();
        }
    }
    pendientes
}

fn diario(home: &Path) -> PathBuf {
    home.join(".local/share/clearit/ultimo-orden.json")
}

pub fn guardar_diario(home: &Path, m: &[Movimiento]) -> io::Result<()> {
    let p = diario(home);
    if m.is_empty() {
        return std::fs::remove_file(p);
    }
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(p, serde_json::to_vec_pretty(m)?)
}

pub fn leer_diario(home: &Path) -> Vec<Movimiento> {
    std::fs::read(diario(home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Solo tiene sentido en carpetas personales: nunca en el sistema, en ocultas ni dentro de un proyecto.
pub fn admite(carpeta: &Path, home: &Path) -> Result<(), &'static str> {
    if carpeta != home
        && let Err(e) = crate::limpieza::permitido(&carpeta.join("x"), home)
    {
        return Err(e);
    }
    let proyecto = carpeta.ancestors().take_while(|p| *p != home).any(|p| {
        [".git", "package.json", "Cargo.toml", "pyproject.toml"].iter().any(|s| p.join(s).exists())
    });
    if proyecto { Err("es un proyecto de código y moverle archivos lo dañaría") } else { Ok(()) }
}
