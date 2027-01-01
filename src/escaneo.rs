//! Recorre el disco en paralelo y guarda el resultado en un arreglo compacto.
use crate::util::ahora;
use rayon::prelude::*;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::Metadata;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::UNIX_EPOCH;

pub type Id = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clase {
    Carpeta,
    Archivo,
    Otro,
}

#[derive(Debug)]
pub struct Nodo {
    pub nombre: Box<OsStr>,
    pub padre: Id,
    primer_hijo: Id,
    n_hijos: u32,
    /// Espacio que ocupa de verdad en disco (bloques), no el tamaño aparente.
    pub disco: u64,
    pub largo: u64,
    pub archivos: u32,
    pub modificado: i64,
    /// Última señal de uso: abrir, modificar o crear. En carpetas, la más reciente de su contenido.
    pub usado: i64,
    pub clase: Clase,
    /// Hubo algo adentro que no se pudo leer o que está en otro disco.
    pub incompleto: bool,
    pub quitado: bool,
}

#[derive(Default)]
pub struct Progreso {
    pub archivos: AtomicU64,
    pub bytes: AtomicU64,
    pub cancelar: AtomicBool,
}

#[derive(Debug)]
pub struct Arbol {
    pub raiz: PathBuf,
    pub nodos: Vec<Nodo>,
    pub sin_leer: u64,
    pub cuando: i64,
}

struct Crudo {
    nodo: Nodo,
    hijos: Vec<Crudo>,
}

struct Ctx<'a> {
    dev: u64,
    vistos: Mutex<HashSet<u64>>,
    sin_leer: AtomicU64,
    progreso: &'a Progreso,
    ahora: i64,
}

pub fn fecha_de_uso(m: &Metadata, ahora: i64) -> i64 {
    // Sin fecha de creación (algunos sistemas de archivos no la guardan) sirve la del último cambio de estado.
    let creado =
        m.created().ok().and_then(|c| c.duration_since(UNIX_EPOCH).ok()).map_or(m.ctime(), |d| d.as_secs() as i64);
    // Una fecha en el futuro es un reloj mal puesto; se trata como uso reciente.
    m.atime().max(m.mtime()).max(creado).min(ahora)
}

pub fn escanear(raiz: &Path, progreso: &Progreso) -> io::Result<Arbol> {
    let raiz = raiz.canonicalize()?;
    let m = raiz.symlink_metadata()?;
    if !m.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, "la ruta no es una carpeta"));
    }
    std::fs::read_dir(&raiz)?;
    let ctx = Ctx { dev: m.dev(), vistos: Mutex::default(), sin_leer: AtomicU64::new(0), progreso, ahora: ahora() };
    let hilos = rayon::ThreadPoolBuilder::new()
        .num_threads(std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16))
        .stack_size(16 << 20)
        .build()
        .map_err(io::Error::other)?;
    let crudo = hilos.install(|| carpeta(&raiz, raiz.as_os_str().into(), &m, &ctx));
    if progreso.cancelar.load(Relaxed) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
    }
    Ok(Arbol { raiz, nodos: aplanar(crudo), sin_leer: ctx.sin_leer.into_inner(), cuando: ctx.ahora })
}

fn carpeta(ruta: &Path, nombre: Box<OsStr>, m: &Metadata, ctx: &Ctx) -> Crudo {
    let mut nodo = Nodo {
        nombre,
        padre: 0,
        primer_hijo: 0,
        n_hijos: 0,
        disco: m.blocks() * 512,
        largo: 0,
        archivos: 0,
        modificado: m.mtime(),
        usado: 0,
        clase: Clase::Carpeta,
        incompleto: false,
        quitado: false,
    };
    if ctx.progreso.cancelar.load(Relaxed) {
        return Crudo { nodo, hijos: vec![] };
    }
    let mut hijos = vec![];
    let mut carpetas: Vec<(OsString, Metadata)> = vec![];
    match std::fs::read_dir(ruta) {
        Err(_) => {
            ctx.sin_leer.fetch_add(1, Relaxed);
            nodo.incompleto = true;
        }
        Ok(entradas) => {
            for e in entradas {
                // DirEntry::metadata no sigue enlaces simbólicos.
                let Ok((e, m)) = e.and_then(|e| e.metadata().map(|m| (e, m))) else {
                    nodo.incompleto = true;
                    continue;
                };
                if m.is_dir() {
                    if m.dev() == ctx.dev {
                        carpetas.push((e.file_name(), m));
                    } else {
                        nodo.incompleto = true;
                    }
                    continue;
                }
                // Un archivo con varios enlaces duros ocupa espacio una sola vez.
                let repetido = m.nlink() > 1 && !ctx.vistos.lock().unwrap().insert(m.ino());
                let disco = if repetido { 0 } else { m.blocks() * 512 };
                ctx.progreso.archivos.fetch_add(1, Relaxed);
                ctx.progreso.bytes.fetch_add(disco, Relaxed);
                hijos.push(Crudo {
                    nodo: Nodo {
                        nombre: e.file_name().into(),
                        padre: 0,
                        primer_hijo: 0,
                        n_hijos: 0,
                        disco,
                        largo: m.len(),
                        archivos: 1,
                        modificado: m.mtime(),
                        usado: fecha_de_uso(&m, ctx.ahora),
                        clase: if m.is_file() { Clase::Archivo } else { Clase::Otro },
                        incompleto: false,
                        quitado: false,
                    },
                    hijos: vec![],
                });
            }
        }
    }
    hijos.par_extend(carpetas.into_par_iter().map(|(n, m)| carpeta(&ruta.join(&n), n.into(), &m, ctx)));
    for h in &hijos {
        nodo.disco += h.nodo.disco;
        nodo.largo += h.nodo.largo;
        nodo.archivos += h.nodo.archivos;
        nodo.modificado = nodo.modificado.max(h.nodo.modificado);
        nodo.usado = nodo.usado.max(h.nodo.usado);
        nodo.incompleto |= h.nodo.incompleto;
    }
    if nodo.archivos == 0 {
        nodo.usado = nodo.modificado.min(ctx.ahora);
    }
    hijos.sort_unstable_by(|a, b| b.nodo.disco.cmp(&a.nodo.disco).then_with(|| a.nodo.nombre.cmp(&b.nodo.nombre)));
    Crudo { nodo, hijos }
}

fn aplanar(raiz: Crudo) -> Vec<Nodo> {
    let mut nodos = vec![raiz.nodo];
    let mut cola = std::collections::VecDeque::from([(0 as Id, raiz.hijos)]);
    while let Some((padre, hijos)) = cola.pop_front() {
        let primero = nodos.len() as Id;
        nodos[padre as usize].primer_hijo = primero;
        nodos[padre as usize].n_hijos = hijos.len() as u32;
        for (i, mut h) in hijos.into_iter().enumerate() {
            h.nodo.padre = padre;
            nodos.push(h.nodo);
            if !h.hijos.is_empty() {
                cola.push_back((primero + i as Id, h.hijos));
            }
        }
    }
    nodos
}

impl Arbol {
    pub fn n(&self, id: Id) -> &Nodo {
        &self.nodos[id as usize]
    }

    /// Hijos que siguen en su sitio, del más grande al más pequeño.
    pub fn hijos(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let n = self.n(id);
        (n.primer_hijo..n.primer_hijo + n.n_hijos).filter(|h| !self.n(*h).quitado)
    }

    pub fn hijo(&self, id: Id, nombre: &str) -> Option<Id> {
        self.hijos(id).find(|h| &*self.n(*h).nombre == OsStr::new(nombre))
    }

    pub fn ruta(&self, mut id: Id) -> PathBuf {
        let mut partes = vec![];
        while id != 0 {
            partes.push(Path::new(&*self.n(id).nombre));
            id = self.n(id).padre;
        }
        let mut p = self.raiz.clone();
        p.extend(partes.into_iter().rev());
        p
    }

    pub fn buscar_ruta(&self, ruta: &Path) -> Option<Id> {
        let mut id = 0;
        for c in ruta.strip_prefix(&self.raiz).ok()?.components() {
            id = self.hijos(id).find(|h| &*self.n(*h).nombre == c.as_os_str())?;
        }
        Some(id)
    }

    pub fn nombre(&self, id: Id) -> String {
        self.n(id).nombre.to_string_lossy().into_owned()
    }

    pub fn es_ancestro(&self, mayor: Id, mut id: Id) -> bool {
        while id != 0 {
            id = self.n(id).padre;
            if id == mayor {
                return true;
            }
        }
        false
    }

    /// Visita el subárbol; si `f` devuelve false no entra en esa carpeta.
    pub fn recorrer(&self, desde: Id, f: &mut impl FnMut(Id) -> bool) {
        let mut pila = vec![desde];
        while let Some(id) = pila.pop() {
            if f(id) {
                pila.extend(self.hijos(id));
            }
        }
    }

    /// Descuenta del mapa algo que ya se movió a la papelera.
    pub fn quitar(&mut self, id: Id) {
        if id == 0 || self.n(id).quitado {
            return;
        }
        let (disco, largo, archivos) = (self.n(id).disco, self.n(id).largo, self.n(id).archivos);
        self.nodos[id as usize].quitado = true;
        let mut p = self.n(id).padre;
        loop {
            let n = &mut self.nodos[p as usize];
            n.disco -= disco;
            n.largo -= largo;
            n.archivos -= archivos;
            if p == 0 {
                break;
            }
            p = n.padre;
        }
    }
}
