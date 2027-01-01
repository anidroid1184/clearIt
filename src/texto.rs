//! `clearit --texto`: el mismo análisis para la terminal o por SSH. Solo lee.
use crate::escaneo::{Arbol, Clase, Id, Progreso, escanear};
use crate::reglas::{Riesgo, del_sistema, olvidados, recomendar};
use crate::util::{DIA, MB, hace, home, tam};
use std::fmt::Write;
use std::path::Path;

fn rama(a: &Arbol, id: Id, sangria: &str, nivel: usize, s: &mut String) {
    let total = a.n(0).disco.max(1);
    let hijos: Vec<Id> = a.hijos(id).filter(|h| a.n(*h).disco * 100 >= total).take(8).collect();
    for (i, h) in hijos.iter().enumerate() {
        let n = a.n(*h);
        let ultimo = i + 1 == hijos.len();
        let barra = "█".repeat((n.disco * 20 / total) as usize);
        let final_ = if n.clase == Clase::Carpeta { "/" } else { "" };
        let izq = format!("{sangria}{} {}{final_}", if ultimo { "└─" } else { "├─" }, a.nombre(*h));
        let _ = writeln!(s, "{:>8}  {barra:<20}  {izq}  · {}", tam(n.disco), hace(n.usado, a.cuando));
        if nivel > 1 {
            rama(a, *h, &format!("{sangria}{}", if ultimo { "   " } else { "│  " }), nivel - 1, s);
        }
    }
}

pub fn informe(ruta: &Path) -> std::io::Result<String> {
    let a = escanear(ruta, &Progreso::default())?;
    let home = home();
    let mut s = String::new();
    let _ = writeln!(s, "{}  {}  ({} archivos)\n", a.raiz.display(), tam(a.n(0).disco), a.n(0).archivos);
    rama(&a, 0, "", 3, &mut s);
    let _ = writeln!(s, "\nPara revisar");
    for g in recomendar(&a, &home) {
        let suma = g.items.iter().map(|i| a.n(*i).disco).sum();
        let nota = if g.riesgo == Riesgo::SeRegenera { "se regenera solo" } else { "revísalo antes" };
        let _ = writeln!(s, "{:>8}  {} ({nota})", tam(suma), g.titulo);
    }
    let o = olvidados(&a, &home, a.cuando - 365 * DIA, 10 * MB);
    let _ = writeln!(s, "{:>8}  Sin uso hace más de un año", tam(o.iter().map(|i| a.n(*i).disco).sum()));
    for i in o.iter().take(10) {
        let _ = writeln!(s, "{:>20}  {}  · {}", tam(a.n(*i).disco), a.ruta(*i).display(), hace(a.n(*i).usado, a.cuando));
    }
    for x in del_sistema() {
        let _ = writeln!(s, "{:>8}  {}: {}", tam(x.bytes), x.titulo, x.orden);
    }
    if a.sin_leer > 0 {
        let _ = writeln!(s, "\n{} carpetas sin permiso de lectura no se contaron.", a.sin_leer);
    }
    s.push_str("\nclearIt no borró ni movió nada.\n");
    Ok(s)
}
