//! Lo único que toca archivos. Siempre hacia la papelera, y con reglas que no se pueden saltar.
use crate::escaneo::{Arbol, Clase, Id};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// ¿Se puede mover esta ruta a la papelera? El error explica por qué no.
pub fn permitido(ruta: &Path, home: &Path) -> Result<(), &'static str> {
    const EXTERNOS: [&str; 3] = ["/media", "/mnt", "/run/media"];
    let limpia = ruta.is_absolute() && ruta.components().all(|c| !matches!(c, std::path::Component::ParentDir));
    if !limpia {
        return Err("ruta no válida");
    }
    let Ok(rel) = ruta.strip_prefix(home) else {
        return match EXTERNOS.iter().find_map(|e| ruta.strip_prefix(e).ok()) {
            Some(r) if r.components().count() > 2 => Ok(()),
            _ => Err("es del sistema"),
        };
    };
    let partes: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect();
    let Some(primera) = partes.first() else { return Err("es tu carpeta personal") };
    // Ocultas: solo cachés conocidas y piezas concretas; nunca configuración, claves ni perfiles.
    if primera.starts_with('.') {
        let dentro = |base: &[&str], min: usize| partes.len() >= min && partes.iter().zip(base).all(|(a, b)| a == b);
        let ok = dentro(&[".cache"], 2)
            || dentro(&[".npm", "_cacache"], 2)
            || dentro(&[".cargo", "registry"], 2)
            || dentro(&[".gradle", "caches"], 2)
            || dentro(&[".bun", "install", "cache"], 3);
        return if ok { Ok(()) } else { Err("guarda configuración o datos de una aplicación") };
    }
    if primera == "snap" {
        let ok = partes.len() >= 4 && partes[2] == "common" && partes[3] == ".cache";
        return if ok { Ok(()) } else { Err("guarda datos de una aplicación snap") };
    }
    if partes.iter().any(|p| p == ".git") {
        return Err("es el historial de un proyecto git");
    }
    if partes.len() == 1 {
        const XDG: [(&str, &str); 8] = [
            ("DESKTOP", "Escritorio"),
            ("DOWNLOAD", "Descargas"),
            ("TEMPLATES", "Plantillas"),
            ("PUBLICSHARE", "Público"),
            ("DOCUMENTS", "Documentos"),
            ("MUSIC", "Música"),
            ("PICTURES", "Imágenes"),
            ("VIDEOS", "Vídeos"),
        ];
        if XDG.iter().any(|(k, r)| crate::util::carpeta_xdg(home, k, r) == ruta) {
            return Err("es una de tus carpetas principales");
        }
    }
    Ok(())
}

pub fn es_cache(ruta: &Path, home: &Path) -> bool {
    ruta.strip_prefix(home).is_ok_and(|r| {
        [".cache", ".npm", ".cargo", ".gradle", ".bun", "snap"].iter().any(|c| r.starts_with(c))
    })
}

/// Quita de la selección lo que ya va incluido en una carpeta también seleccionada.
pub fn sin_repetir(a: &Arbol, sel: impl IntoIterator<Item = Id>) -> Vec<Id> {
    let todos: std::collections::BTreeSet<Id> = sel.into_iter().filter(|i| !a.n(*i).quitado).collect();
    todos
        .iter()
        .copied()
        .filter(|i| {
            let mut p = *i;
            while p != 0 {
                p = a.n(p).padre;
                if todos.contains(&p) {
                    return false;
                }
            }
            true
        })
        .collect()
}

/// (archivos, bytes, última modificación) de lo que hay ahora mismo en el disco.
fn medir(ruta: &Path) -> std::io::Result<(u32, u64, i64)> {
    let m = ruta.symlink_metadata()?;
    if !m.is_dir() {
        return Ok((1, m.len(), m.mtime()));
    }
    let mut t = (0, 0, m.mtime());
    for e in std::fs::read_dir(ruta)? {
        let (n, b, f) = medir(&e?.path())?;
        t = (t.0 + n, t.1 + b, t.2.max(f));
    }
    Ok(t)
}

#[derive(Debug, PartialEq)]
pub enum Resultado {
    Movido,
    Omitido(String),
}

/// Pieza lista para mover, con lo que se sabía de ella al analizar.
#[derive(Clone)]
pub struct Pieza {
    pub id: Id,
    pub ruta: PathBuf,
    visto: (u32, u64, i64),
    carpeta: bool,
    incompleto: bool,
}

pub fn pieza(a: &Arbol, id: Id) -> Pieza {
    let n = a.n(id);
    Pieza {
        id,
        ruta: a.ruta(id),
        visto: (n.archivos, n.largo, n.modificado),
        carpeta: n.clase == Clase::Carpeta,
        incompleto: n.incompleto,
    }
}

pub fn a_la_papelera(p: &Pieza, home: &Path) -> Resultado {
    let omitir = |s: &str| Resultado::Omitido(s.into());
    if let Err(e) = permitido(&p.ruta, home) {
        return omitir(e);
    }
    // Si una carpeta intermedia ahora es un enlace, la ruta podría llevar a otro lugar.
    match p.ruta.parent().map(|d| (d, d.canonicalize())) {
        Some((d, Ok(real))) if d == real => {}
        _ => return omitir("la ruta cambió desde el análisis"),
    }
    if p.incompleto {
        return omitir("tiene partes que no se pudieron revisar");
    }
    match medir(&p.ruta) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return omitir("ya no existe"),
        Err(_) => return omitir("no se pudo revisar"),
        // Una caché cambia todo el tiempo; lo demás debe estar igual que cuando se mostró.
        Ok(hoy) if hoy != p.visto && !es_cache(&p.ruta, home) => return omitir("cambió desde el análisis"),
        Ok(_) if p.ruta.is_dir() != p.carpeta && !p.ruta.is_symlink() => return omitir("cambió desde el análisis"),
        Ok(_) => {}
    }
    match trash::delete(&p.ruta) {
        Ok(()) => Resultado::Movido,
        Err(e) => Resultado::Omitido(format!("no se pudo mover: {e}")),
    }
}

pub struct EnPapelera {
    pub item: trash::TrashItem,
    pub bytes: u64,
}

pub fn papelera() -> Vec<EnPapelera> {
    let mut v: Vec<_> = trash::os_limited::list()
        .unwrap_or_default()
        .into_iter()
        .map(|item| {
            // El id es …/info/nombre.trashinfo y el contenido está en …/files/nombre.
            let info = PathBuf::from(&item.id);
            let dentro = info.parent().and_then(Path::parent).zip(info.file_stem()).map(|(b, n)| b.join("files").join(n));
            EnPapelera { bytes: dentro.map_or(0, |d| en_disco(&d)), item }
        })
        .collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.item.time_deleted));
    v
}

fn en_disco(ruta: &Path) -> u64 {
    let Ok(m) = ruta.symlink_metadata() else { return 0 };
    let dentro = if m.is_dir() {
        std::fs::read_dir(ruta).map_or(0, |es| es.flatten().map(|e| en_disco(&e.path())).sum())
    } else {
        0
    };
    m.blocks() * 512 + dentro
}

pub fn restaurar(items: Vec<trash::TrashItem>) -> Result<(), String> {
    trash::os_limited::restore_all(items).map_err(|e| match e {
        trash::Error::RestoreCollision { path, .. } => format!("ya existe {}", path.display()),
        e => e.to_string(),
    })
}

/// Lo único irreversible de todo el programa.
pub fn borrar_para_siempre(items: Vec<trash::TrashItem>) -> Result<(), String> {
    trash::os_limited::purge_all(items).map_err(|e| e.to_string())
}
