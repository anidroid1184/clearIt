//! Qué conviene revisar. Cada sugerencia dice por qué aparece; ninguna borra nada.
use crate::escaneo::{Arbol, Clase, Id};
use crate::util::{DIA, MB, descargas};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Riesgo {
    SeRegenera,
    Revisar,
}

pub struct Grupo {
    pub titulo: &'static str,
    pub porque: &'static str,
    pub riesgo: Riesgo,
    pub items: Vec<Id>,
}

pub struct Sistema {
    pub titulo: &'static str,
    pub porque: &'static str,
    pub bytes: u64,
    pub orden: &'static str,
}

pub fn extension(a: &Arbol, id: Id) -> String {
    Path::new(&a.n(id).nombre).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn oculto(a: &Arbol, id: Id) -> bool {
    id != 0 && a.n(id).nombre.as_encoded_bytes().starts_with(b".")
}

pub fn es_proyecto(a: &Arbol, id: Id) -> bool {
    const SENAS: [&str; 9] =
        [".git", "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "pom.xml", "build.gradle", "CMakeLists.txt", "platformio.ini"];
    id != 0 && a.n(id).clase == Clase::Carpeta && a.hijos(id).any(|h| SENAS.iter().any(|s| *a.n(h).nombre == **s))
}

/// Carpetas donde las aplicaciones guardan lo suyo: no son archivos personales.
fn de_aplicaciones(a: &Arbol, id: Id) -> bool {
    oculto(a, id) || (a.n(id).padre == 0 && *a.n(id).nombre == *"snap")
}

/// Carpetas generadas por herramientas de programación, que se rehacen con un comando.
fn generada(a: &Arbol, id: Id) -> bool {
    let n = a.n(id);
    if n.clase != Clase::Carpeta || id == 0 {
        return false;
    }
    let hermano = |s| a.hijo(n.padre, s).is_some();
    match n.nombre.to_str() {
        Some("node_modules") => hermano("package.json"),
        Some("target") => hermano("Cargo.toml") && a.hijo(id, "CACHEDIR.TAG").is_some(),
        Some(".venv" | "venv" | "env") => a.hijo(id, "pyvenv.cfg").is_some(),
        Some(".next") => hermano("package.json"),
        Some(".pio") => hermano("platformio.ini"),
        Some("__pycache__") => true,
        _ => false,
    }
}

fn por_tamano(a: &Arbol, v: &mut [Id]) {
    v.sort_by_key(|i| std::cmp::Reverse(a.n(*i).disco));
}

pub fn recomendar(a: &Arbol, home: &Path) -> Vec<Grupo> {
    let mut caches = vec![];
    let junta = |ruta: &str, v: &mut Vec<Id>| {
        if let Some(c) = a.buscar_ruta(&home.join(ruta)) {
            v.extend(a.hijos(c));
        }
    };
    junta(".cache", &mut caches);
    for r in [".npm/_cacache", ".cargo/registry", ".gradle/caches", ".bun/install/cache"] {
        caches.extend(a.buscar_ruta(&home.join(r)));
    }
    if let Some(s) = a.buscar_ruta(&home.join("snap")) {
        for app in a.hijos(s) {
            caches.extend(a.hijo(app, "common").and_then(|c| a.hijo(c, ".cache")));
        }
    }
    caches.retain(|i| a.n(*i).disco >= 5 * MB);

    let limite = a.cuando - 30 * DIA;
    let (mut generadas, mut a_medias) = (vec![], vec![]);
    a.recorrer(0, &mut |id| {
        if generada(a, id) {
            if a.n(id).disco >= MB && a.n(a.n(id).padre).usado < limite {
                generadas.push(id);
            }
            return false;
        }
        if a.n(id).clase == Clase::Archivo
            && matches!(extension(a, id).as_str(), "crdownload" | "part" | "partial")
            && a.n(id).usado < a.cuando - 7 * DIA
        {
            a_medias.push(id);
        }
        !de_aplicaciones(a, id)
    });

    // Al analizar todo el disco aparecen también las del sistema, que no se tocan.
    for v in [&mut generadas, &mut a_medias] {
        v.retain(|i| crate::limpieza::permitido(&a.ruta(*i), home).is_ok());
    }

    let (mut instaladores, mut extraidos) = (vec![], vec![]);
    if let Some(d) = a.buscar_ruta(&descargas(home)) {
        a.recorrer(d, &mut |id| {
            if id != d && (oculto(a, id) || es_proyecto(a, id)) {
                return false;
            }
            let n = a.n(id);
            if n.clase == Clase::Archivo && n.disco >= MB {
                let ext = extension(a, id);
                if matches!(ext.as_str(), "deb" | "rpm" | "iso" | "img" | "exe" | "msi" | "dmg" | "flatpakref") && n.usado < limite {
                    instaladores.push(id);
                }
                if matches!(ext.as_str(), "zip" | "rar" | "7z" | "tgz" | "gz" | "xz" | "zst") {
                    let base = a.nombre(id);
                    let base = base.trim_end_matches(&format!(".{ext}")).trim_end_matches(".tar");
                    let sacada = a.hijo(n.padre, base).filter(|h| a.n(*h).clase == Clase::Carpeta && a.n(*h).archivos > 0);
                    if sacada.is_some() {
                        extraidos.push(id);
                    }
                }
            }
            true
        });
    }

    let g = |titulo, porque, riesgo, mut items: Vec<Id>| {
        por_tamano(a, &mut items);
        Grupo { titulo, porque, riesgo, items }
    };
    let mut v = vec![
        g(
            "Caché de tus aplicaciones",
            "Copias temporales que cada aplicación vuelve a crear. Cierra la aplicación antes; puede abrir más lento la primera vez.",
            Riesgo::SeRegenera,
            caches,
        ),
        g(
            "Dependencias de proyectos quietos",
            "node_modules, target, entornos de Python y similares, en proyectos sin uso hace más de 30 días. Vuelven al instalar o compilar.",
            Riesgo::SeRegenera,
            generadas,
        ),
        g(
            "Instaladores viejos",
            "Archivos .deb, .iso y similares en Descargas, sin abrir hace más de 30 días. Si ya instalaste el programa, sobran.",
            Riesgo::Revisar,
            instaladores,
        ),
        g(
            "Comprimidos que ya extrajiste",
            "Al lado hay una carpeta con el mismo nombre. Confirma que la carpeta esté completa.",
            Riesgo::Revisar,
            extraidos,
        ),
        g(
            "Descargas a medias",
            "Descargas del navegador que no terminaron y llevan más de una semana quietas.",
            Riesgo::Revisar,
            a_medias,
        ),
    ];
    v.retain(|g| !g.items.is_empty());
    v
}

/// Archivos personales sin uso desde `corte`. Si toda una carpeta está olvidada sale una sola
/// vez, entera. No mira dentro de carpetas ocultas ni del código de proyectos en uso.
pub fn olvidados(a: &Arbol, home: &Path, corte: i64, minimo: u64) -> Vec<Id> {
    let mut v = vec![];
    a.recorrer(0, &mut |id| {
        let n = a.n(id);
        if n.disco < minimo || (id != 0 && (de_aplicaciones(a, id) || generada(a, id))) {
            return false;
        }
        let viejo = n.usado < corte;
        match n.clase {
            Clase::Carpeta => {
                let entera = viejo && !n.incompleto && crate::limpieza::permitido(&a.ruta(id), home).is_ok();
                if entera {
                    v.push(id);
                }
                !entera && !es_proyecto(a, id)
            }
            Clase::Archivo => {
                if viejo && crate::limpieza::permitido(&a.ruta(id), home).is_ok() {
                    v.push(id);
                }
                false
            }
            Clase::Otro => false,
        }
    });
    por_tamano(a, &mut v);
    v
}

fn pesar(ruta: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let Ok(es) = std::fs::read_dir(ruta) else { return 0 };
    es.flatten()
        .filter_map(|e| e.metadata().ok().map(|m| (e, m)))
        .map(|(e, m)| if m.is_dir() { pesar(&e.path()) } else { m.blocks() * 512 })
        .sum()
}

/// Versiones de snap que ya fueron reemplazadas y siguen ocupando espacio.
fn snaps_viejos() -> u64 {
    let Ok(s) = std::process::Command::new("snap").args(["list", "--all"]).env("LC_ALL", "C").output() else { return 0 };
    String::from_utf8_lossy(&s.stdout)
        .lines()
        .filter(|l| l.contains("disabled"))
        .filter_map(|l| {
            let mut c = l.split_whitespace();
            let (nombre, rev) = (c.next()?, c.nth(1)?);
            std::fs::metadata(format!("/var/lib/snapd/snaps/{nombre}_{rev}.snap")).ok().map(|m| m.len())
        })
        .sum()
}

/// Cosas del sistema: clearIt solo muestra la orden, nunca pide la contraseña ni la ejecuta.
pub fn del_sistema() -> Vec<Sistema> {
    let mut v = vec![
        Sistema {
            titulo: "Paquetes descargados por apt",
            porque: "Instaladores que apt ya usó. Los vuelve a bajar si hacen falta.",
            bytes: pesar(&PathBuf::from("/var/cache/apt/archives")),
            orden: "sudo apt clean",
        },
        Sistema {
            titulo: "Registros del sistema",
            porque: "El historial de mensajes de Ubuntu. La orden conserva los 200 MB más recientes.",
            bytes: pesar(&PathBuf::from("/var/log/journal")).saturating_sub(200 * MB),
            orden: "sudo journalctl --vacuum-size=200M",
        },
        Sistema {
            titulo: "Versiones viejas de snap",
            porque: "Snap guarda la versión anterior de cada aplicación. Al quitarla no podrás volver a ella con un solo comando.",
            bytes: snaps_viejos(),
            orden: "LC_ALL=C snap list --all | awk '/disabled/{print $1, $3}' | while read n r; do sudo snap remove \"$n\" --revision=\"$r\"; done",
        },
    ];
    v.retain(|s| s.bytes >= 20 * MB);
    v
}
