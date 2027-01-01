//! Archivos idénticos: primero por tamaño, luego por el comienzo y al final por todo el contenido.
use crate::escaneo::{Arbol, Clase, Id};
use crate::reglas::{es_proyecto, oculto};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[derive(Default)]
pub struct Avance {
    pub leidos: AtomicU64,
    pub total: AtomicU64,
    pub cancelar: AtomicBool,
}

/// Abre sin dejar huella: leer un archivo normalmente cambiaría su fecha de acceso y clearIt
/// dejaría de saber cuáles están olvidados. Si el sistema no lo permite, el archivo se omite.
fn abrir(ruta: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).custom_flags(libc::O_NOATIME | libc::O_NOFOLLOW).open(ruta)
}

fn huella(ruta: &Path, limite: u64, av: &Avance) -> Option<blake3::Hash> {
    let mut f = abrir(ruta).ok()?.take(limite);
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0; 1 << 18];
    loop {
        if av.cancelar.load(Relaxed) {
            return None;
        }
        match f.read(&mut buf).ok()? {
            0 => return Some(h.finalize()),
            n => {
                h.update(&buf[..n]);
                av.leidos.fetch_add(n as u64, Relaxed);
            }
        }
    }
}

fn agrupar<K: std::hash::Hash + Eq>(pares: impl IntoIterator<Item = (K, Id)>) -> Vec<Vec<Id>> {
    let mut m: HashMap<K, Vec<Id>> = HashMap::new();
    for (k, id) in pares {
        m.entry(k).or_default().push(id);
    }
    m.into_values().filter(|v| v.len() > 1).collect()
}

/// Grupos de copias; en cada grupo la primera es la que se sugiere conservar (la más antigua).
pub fn buscar(a: &Arbol, home: &Path, minimo: u64, av: &Avance) -> Vec<Vec<Id>> {
    let mut candidatos = vec![];
    a.recorrer(0, &mut |id| {
        let n = a.n(id);
        if n.clase == Clase::Archivo && n.largo >= minimo.max(1) && !oculto(a, id) {
            candidatos.push((n.largo, id));
        }
        !oculto(a, id) && !es_proyecto(a, id) && !(n.padre == 0 && *n.nombre == *"snap")
    });
    candidatos.retain(|(_, i)| crate::limpieza::permitido(&a.ruta(*i), home).is_ok());
    const INICIO: u64 = 64 << 10;
    let por_largo = agrupar(candidatos);
    let iguales_al_inicio: Vec<Vec<Id>> = por_largo
        .into_par_iter()
        .flat_map_iter(|g| {
            let mut inodos = HashSet::new();
            // Dos enlaces duros son el mismo archivo: borrar uno no libera nada.
            let g = g.into_iter().filter(|i| a.ruta(*i).symlink_metadata().is_ok_and(|m| inodos.insert(m.ino()))).collect::<Vec<_>>();
            agrupar(g.into_iter().filter_map(|i| huella(&a.ruta(i), INICIO, av).map(|h| (h, i))))
        })
        .collect();
    av.leidos.store(0, Relaxed);
    av.total.store(iguales_al_inicio.iter().flatten().map(|i| a.n(*i).largo).sum(), Relaxed);
    let mut grupos: Vec<Vec<Id>> = iguales_al_inicio
        .into_par_iter()
        .flat_map_iter(|g| agrupar(g.into_iter().filter_map(|i| huella(&a.ruta(i), u64::MAX, av).map(|h| (h, i)))))
        .collect();
    for g in &mut grupos {
        g.sort_by_key(|i| (a.n(*i).modificado, a.ruta(*i).as_os_str().len()));
    }
    grupos.sort_by_key(|g| std::cmp::Reverse(sobra(a, g)));
    grupos
}

pub fn sobra(a: &Arbol, grupo: &[Id]) -> u64 {
    grupo.iter().skip(1).map(|i| a.n(*i).disco).sum()
}
