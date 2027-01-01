//! Mapa de rectángulos ("squarified treemap"): el área de cada uno es su peso en disco.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// `pesos` de mayor a menor. Devuelve una caja por peso, hasta que ya no se alcanzarían a ver.
pub fn repartir(pesos: &[u64], mut r: Caja, area_minima: f32) -> Vec<Caja> {
    let total: f64 = pesos.iter().map(|p| *p as f64).sum();
    let mut cajas = vec![];
    if total <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
        return cajas;
    }
    let escala = (r.w as f64 * r.h as f64) / total;
    let areas: Vec<f64> = pesos.iter().map(|p| *p as f64 * escala).take_while(|a| *a >= area_minima as f64).collect();
    let mut i = 0;
    while i < areas.len() {
        let lado = r.w.min(r.h).max(0.001) as f64;
        let (mut j, mut suma, mut peor) = (i, 0.0, f64::INFINITY);
        while j < areas.len() {
            let s = suma + areas[j];
            let p = (lado * lado * areas[i] / (s * s)).max(s * s / (lado * lado * areas[j]));
            if p > peor {
                break;
            }
            (suma, peor, j) = (s, p, j + 1);
        }
        let grosor = (suma / lado) as f32;
        let mut avance = 0.0;
        for a in &areas[i..j] {
            let l = (a / suma * lado) as f32;
            cajas.push(if r.w >= r.h {
                Caja { x: r.x, y: r.y + avance, w: grosor, h: l }
            } else {
                Caja { x: r.x + avance, y: r.y, w: l, h: grosor }
            });
            avance += l;
        }
        if r.w >= r.h {
            r.x += grosor;
            r.w -= grosor;
        } else {
            r.y += grosor;
            r.h -= grosor;
        }
        i = j;
    }
    cajas
}
