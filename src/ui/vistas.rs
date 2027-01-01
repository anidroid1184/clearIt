use super::piezas::{a_la_derecha, casilla, icono_de, linea, peligro, principal, titulo, vacio};
use super::tema::{TRAMOS, Tema, fuerte, normal, t, tinta_sobre};
use super::{App, Destino, Dialogo, Vista, abrir_fuera, vivos};
use clearit::duplicados;
use clearit::escaneo::{Arbol, Clase, Id};
use clearit::mapa::{Caja, repartir};
use clearit::reglas::{Riesgo, extension, olvidados};
use clearit::util::{DIA, MB, cuantos, hace, tam};
use eframe::egui::{
    self, Align, CornerRadius, Frame, Layout, Margin, Modal, Panel, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, Ui, pos2, vec2,
};
use egui_phosphor::regular as i;
use std::sync::atomic::Ordering::Relaxed;

const ALTO: f32 = 46.0;

fn rect(c: Caja) -> Rect {
    Rect::from_min_size(pos2(c.x, c.y), vec2(c.w, c.h))
}

impl App {
    pub fn contenido(&mut self, ui: &mut Ui) {
        if let Some(p) = self.escaneo.clone() {
            vacio(
                ui,
                i::MAGNIFYING_GLASS,
                &format!("Revisando {}", self.carpeta.display()),
                &format!("{} archivos, {}", p.archivos.load(Relaxed), tam(p.bytes.load(Relaxed))),
            );
            return;
        }
        if let Some(e) = self.error.clone() {
            vacio(ui, i::WARNING_CIRCLE, "No se pudo analizar", &e);
            ui.vertical_centered(|ui| {
                if ui.button("Elegir otra carpeta").clicked() {
                    self.elegir(Destino::Analizar, self.home.clone());
                }
            });
            return;
        }
        let Some(a) = self.arbol.clone() else { return };
        match self.vista {
            Vista::Mapa => self.ver_mapa(ui, &a),
            Vista::Recomendado => self.ver_recomendado(ui, &a),
            Vista::Olvidados => self.ver_olvidados(ui, &a),
            Vista::Duplicados => self.ver_duplicados(ui, &a),
            Vista::Ordenar => self.ver_ordenar(ui),
            Vista::Papelera => self.ver_la_papelera(ui),
        }
    }

    fn menu(&mut self, r: &Response, a: &Arbol, id: Id) {
        r.context_menu(|ui| {
            if ui.button(format!("{}  Abrir", i::ARROW_SQUARE_OUT)).clicked() {
                abrir_fuera(a.ruta(id));
                ui.close();
            }
            if ui.button(format!("{}  Ver en su carpeta", i::FOLDER_OPEN)).clicked() {
                abrir_fuera(a.ruta(a.n(id).padre));
                ui.close();
            }
            if ui.button(format!("{}  Copiar ruta", i::CLIPBOARD_TEXT)).clicked() {
                ui.ctx().copy_text(a.ruta(id).display().to_string());
                ui.close();
            }
            match self.no_marcable(id) {
                Some(m) => _ = ui.add_enabled(false, egui::Button::new(format!("{}  {m}", i::LOCK_SIMPLE))),
                None => {
                    let s = if self.sel.contains(&id) { "Desmarcar" } else { "Marcar para la papelera" };
                    if ui.button(format!("{}  {s}", i::TRASH)).clicked() {
                        self.marcar(id);
                        ui.close();
                    }
                }
            }
        });
    }

    /// Fila común de las listas: casilla, icono, nombre, dónde está, último uso y tamaño.
    fn fila(&mut self, ui: &mut Ui, a: &Arbol, id: Id, nota: Option<&str>) {
        let t = t(ui);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ALTO), Sense::click());
        if !ui.is_rect_visible(r) {
            return;
        }
        let (n, marcada) = (a.n(id), self.sel.contains(&id));
        if marcada || resp.hovered() {
            ui.painter().rect_filled(r, 7, if marcada { t.acento.gamma_multiply(0.14) } else { t.sobre.gamma_multiply(0.6) });
        }
        let y = r.center().y;
        let (carpeta, nombre, ruta) = (n.clase == Clase::Carpeta, a.nombre(id), a.ruta(id));
        let motivo = if marcada { None } else { self.no_marcable(id) };
        let clic = casilla(ui, pos2(r.left() + 20.0, y), id, marcada, motivo, &nombre);
        let p = ui.painter();
        linea(p, pos2(r.left() + 42.0, y), icono_de(&extension(a, id), carpeta), normal(20.0), t.suave, 30.0);
        let fin = r.right() - 210.0;
        let x = r.left() + 72.0;
        let w = linea(p, pos2(x, y - 9.0), &nombre, fuerte(14.0), t.tinta, fin - x);
        if let Some(nota) = nota {
            linea(p, pos2(x + w + 10.0, y - 9.0), nota, normal(12.0), t.acento, fin - x - w - 10.0);
        }
        let padre = ruta.parent().unwrap_or(&ruta);
        let corta = padre.strip_prefix(&self.home).map_or_else(|_| padre.display().to_string(), |p| format!("~/{}", p.display()));
        linea(p, pos2(x, y + 10.0), &corta, normal(12.0), t.suave, fin - x);
        // El cuadrito repite el color del mapa; la fecha va escrita al lado.
        p.rect_filled(Rect::from_center_size(pos2(fin + 22.0, y), vec2(9.0, 9.0)), 2, t.por_edad(n.usado, a.cuando));
        linea(p, pos2(fin + 32.0, y), &hace(n.usado, a.cuando), normal(13.0), t.suave, 100.0);
        a_la_derecha(p, pos2(r.right() - 12.0, y), &tam(n.disco), fuerte(14.0), t.tinta);
        self.menu(&resp, a, id);
        if resp.double_clicked() {
            abrir_fuera(ruta);
        } else if clic || resp.clicked() {
            self.marcar(id);
        }
    }

    // ---------- Mapa ----------

    fn ver_mapa(&mut self, ui: &mut Ui, a: &Arbol) {
        ui.horizontal(|ui| {
            let mut camino = vec![self.actual];
            while *camino.last().unwrap() != 0 {
                camino.push(a.n(*camino.last().unwrap()).padre);
            }
            camino.reverse();
            if camino.len() > 5 {
                camino.drain(1..camino.len() - 4);
            }
            for (k, id) in camino.iter().enumerate() {
                if k > 0 {
                    ui.label(RichText::new(i::CARET_RIGHT).color(t(ui).suave));
                }
                let mut s = if *id == 0 && a.raiz == self.home { "Carpeta personal".into() } else { a.nombre(*id) };
                if s.chars().count() > 26 {
                    s = s.chars().take(25).chain(['…']).collect();
                }
                let ultimo = k + 1 == camino.len();
                let texto = RichText::new(s).font(if ultimo { fuerte(16.0) } else { normal(14.0) });
                if ui.add(egui::Button::new(texto).frame(false)).clicked() {
                    self.actual = *id;
                }
            }
            ui.label(RichText::new(tam(a.n(self.actual).disco)).color(t(ui).suave));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Todo el disco").on_hover_text("Ver también los archivos del sistema. Esos no se pueden marcar.").clicked() {
                    self.carpeta = "/".into();
                    self.analizar();
                }
                if ui.button("Otra carpeta").clicked() {
                    self.elegir(Destino::Analizar, self.carpeta.clone());
                }
            });
        });
        ui.add_space(6.0);
        Panel::left("arbol")
            .default_size(300.0)
            .size_range(220.0..=480.0)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { right: 14, ..Margin::ZERO }))
            .show(ui, |ui| self.arbolito(ui, a));
        Panel::bottom("detalle")
            .exact_size(84.0)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { top: 10, ..Margin::ZERO }))
            .show(ui, |ui| self.detalle(ui, a));
        egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            let r = ui.available_rect_before_wrap();
            ui.painter().rect_filled(r, 8, t(ui).panel);
            if a.n(self.actual).disco == 0 || a.hijos(self.actual).next().is_none() {
                vacio(ui, i::FOLDER_DASHED, "Esta carpeta está vacía", "");
                return;
            }
            self.bloques(ui, a, self.actual, r.shrink(3.0), 0);
            ui.allocate_rect(r, Sense::hover());
        });
    }

    fn bloques(&mut self, ui: &mut Ui, a: &Arbol, id: Id, r: Rect, nivel: usize) {
        let hijos: Vec<Id> = a.hijos(id).filter(|h| a.n(*h).disco > 0).collect();
        let pesos: Vec<u64> = hijos.iter().map(|h| a.n(*h).disco).collect();
        let cajas = repartir(&pesos, Caja { x: r.left(), y: r.top(), w: r.width(), h: r.height() }, 40.0);
        for (h, c) in hijos.iter().zip(&cajas) {
            self.bloque(ui, a, *h, rect(*c).shrink(1.0), nivel);
        }
        let faltan = hijos.len() - cajas.len();
        if faltan > 0 && nivel == 0 && cajas.is_empty() {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{faltan} elementos muy pequeños"), normal(13.0), t(ui).suave);
        }
    }

    fn bloque(&mut self, ui: &mut Ui, a: &Arbol, id: Id, r: Rect, nivel: usize) {
        let t: &Tema = t(ui);
        let n = a.n(id);
        let carpeta = n.clase == Clase::Carpeta;
        let resp = ui.interact(r, ui.scope_id().with(("bloque", id)), Sense::click());
        let anidar = carpeta && nivel < 3 && r.width() > 76.0 && r.height() > 58.0 && n.archivos > 0;
        let fondo = if anidar { t.tarjeta } else { t.por_edad(n.usado, a.cuando) };
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let esquina = CornerRadius::same(if r.width().min(r.height()) > 14.0 { 4 } else { 1 });
        p.rect_filled(r, esquina, fondo);
        let tinta = if anidar { t.tinta } else { tinta_sobre(fondo) };
        if r.width() > 44.0 && r.height() > 18.0 {
            let y = r.top() + 11.0;
            let w = linea(&p, pos2(r.left() + 6.0, y), &a.nombre(id), if carpeta { fuerte(12.0) } else { normal(12.0) }, tinta, r.width() - 10.0);
            let peso = tam(n.disco);
            if anidar && w + 70.0 < r.width() {
                a_la_derecha(&p, pos2(r.right() - 6.0, y), &peso, normal(11.0), t.suave);
            } else if !anidar && r.height() > 36.0 {
                linea(&p, pos2(r.left() + 6.0, y + 15.0), &peso, normal(11.0), tinta, r.width() - 10.0);
            }
        }
        if anidar {
            self.bloques(ui, a, id, Rect::from_min_max(pos2(r.left() + 3.0, r.top() + 21.0), r.max - vec2(3.0, 3.0)), nivel + 1);
        }
        let marcada = self.sel.contains(&id);
        if marcada || self.foco == Some(id) || resp.hovered() {
            let ancho = if marcada { 3.0 } else { 2.0 };
            ui.painter().rect_stroke(r, esquina, Stroke::new(ancho, if marcada { t.acento } else { t.tinta }), StrokeKind::Inside);
        }
        if marcada && r.width() > 30.0 && r.height() > 24.0 {
            let c = pos2(r.right() - 13.0, r.bottom() - 13.0);
            ui.painter().circle_filled(c, 9.0, t.acento);
            ui.painter().text(c, egui::Align2::CENTER_CENTER, i::CHECK, normal(11.0), t.sobre_acento);
        }
        self.menu(&resp, a, id);
        if resp.double_clicked() && carpeta {
            self.actual = id;
        } else if resp.clicked() {
            self.foco = Some(id);
        }
        resp.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(a.nombre(id)).font(fuerte(14.0)));
            ui.label(format!("{}, usado {}", tam(n.disco), hace(n.usado, a.cuando)));
            if carpeta {
                ui.label(RichText::new("Doble clic para entrar").small().color(t.suave));
            }
        });
    }

    fn detalle(&mut self, ui: &mut Ui, a: &Arbol) {
        let t = t(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new("Último uso").small().color(t.suave));
            for (c, s) in t.edad.iter().zip(TRAMOS) {
                ui.add_space(5.0);
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().rect(r, 3, *c, Stroke::new(1.0, t.linea), StrokeKind::Inside);
                ui.label(RichText::new(s).small().color(t.suave));
            }
        });
        let Some(id) = self.foco else {
            ui.label(RichText::new("Elige un bloque para ver qué es. Doble clic en una carpeta para entrar.").color(t.suave));
            return;
        };
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match self.no_marcable(id) {
                    Some(m) => _ = ui.label(RichText::new(format!("{} No se puede quitar: {m}", i::LOCK_SIMPLE)).color(t.suave)),
                    None => {
                        let s = if self.sel.contains(&id) { "Desmarcar" } else { "Marcar para la papelera" };
                        if ui.button(s).clicked() {
                            self.marcar(id);
                        }
                    }
                }
                if ui.button("Abrir").clicked() {
                    abrir_fuera(a.ruta(id));
                }
                let r = ui.available_rect_before_wrap();
                let w = linea(ui.painter(), pos2(r.left(), r.center().y), &a.nombre(id), fuerte(14.0), t.tinta, r.width() * 0.6);
                let s = format!("{}, usado {}", tam(a.n(id).disco), hace(a.n(id).usado, a.cuando));
                linea(ui.painter(), pos2(r.left() + w + 10.0, r.center().y), &s, normal(13.0), t.suave, r.width() - w - 14.0);
            });
        });
    }

    fn arbolito(&mut self, ui: &mut Ui, a: &Arbol) {
        let pista = format!("{}  Buscar por nombre", i::MAGNIFYING_GLASS);
        let margen = Margin::symmetric(10, 7);
        if ui.add(TextEdit::singleline(&mut self.busqueda).hint_text(pista).desired_width(f32::INFINITY).margin(margen)).changed() {
            self.buscar();
        }
        ui.add_space(2.0);
        enum F {
            Nodo(Id, usize),
            Mas(usize, usize),
        }
        let buscando = !self.busqueda.trim().is_empty();
        let mut filas = vec![];
        if buscando {
            filas.extend(self.hallados.iter().map(|h| F::Nodo(*h, 0)));
            if filas.is_empty() {
                ui.label(RichText::new("Nada con ese nombre.").color(t(ui).suave));
            }
        } else {
            const TOPE: usize = 300;
            let mut pila: Vec<F> = vec![];
            let meter = |pila: &mut Vec<F>, id: Id, nivel: usize| {
                let total = a.hijos(id).count();
                if total > TOPE {
                    pila.push(F::Mas(total - TOPE, nivel));
                }
                let v: Vec<Id> = a.hijos(id).take(TOPE).collect();
                pila.extend(v.into_iter().rev().map(|h| F::Nodo(h, nivel)));
            };
            meter(&mut pila, 0, 0);
            while let Some(f) = pila.pop() {
                if let F::Nodo(id, nivel) = f
                    && self.abiertas.contains(&id)
                {
                    meter(&mut pila, id, nivel + 1);
                }
                filas.push(f);
            }
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let total = a.n(0).disco.max(1);
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30.0, filas.len(), |ui, rango| {
            let t = t(ui);
            for f in &filas[rango] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                let (id, nivel) = match f {
                    F::Nodo(id, n) => (*id, *n),
                    F::Mas(n, nivel) => {
                        let p = pos2(r.left() + 26.0 + *nivel as f32 * 14.0, r.center().y);
                        linea(ui.painter(), p, &format!("y {n} más pequeños"), normal(12.0), t.suave, 200.0);
                        continue;
                    }
                };
                let n = a.n(id);
                let carpeta = n.clase == Clase::Carpeta;
                if self.foco == Some(id) || resp.hovered() {
                    ui.painter().rect_filled(r, 6, if self.foco == Some(id) { t.sobre } else { t.sobre.gamma_multiply(0.5) });
                }
                let (x, y, p) = (r.left() + 6.0 + nivel as f32 * 14.0, r.center().y, ui.painter());
                let abierta = self.abiertas.contains(&id);
                if carpeta && !buscando && n.archivos > 0 {
                    linea(p, pos2(x, y), if abierta { i::CARET_DOWN } else { i::CARET_RIGHT }, normal(12.0), t.suave, 20.0);
                }
                linea(p, pos2(x + 17.0, y), icono_de(&extension(a, id), carpeta), normal(16.0), if self.sel.contains(&id) { t.acento } else { t.suave }, 20.0);
                // La barrita compara con todo lo analizado, en la misma escala para todas las filas.
                let barra = Rect::from_min_size(pos2(r.right() - 110.0, y - 2.5), vec2(38.0, 5.0));
                p.rect_filled(barra, 2, t.linea);
                let lleno = (38.0 * n.disco as f32 / total as f32).max(1.5);
                p.rect_filled(Rect::from_min_size(barra.min, vec2(lleno, 5.0)), 2, t.acento);
                a_la_derecha(p, pos2(r.right() - 6.0, y), &tam(n.disco), normal(12.0), t.suave);
                linea(p, pos2(x + 39.0, y), &a.nombre(id), normal(13.5), t.tinta, barra.left() - x - 47.0);
                self.menu(&resp, a, id);
                if resp.clicked() {
                    self.foco = Some(id);
                    self.actual = if carpeta { id } else { n.padre };
                    if carpeta && !buscando && !self.abiertas.remove(&id) {
                        self.abiertas.insert(id);
                    }
                }
            }
        });
    }

    // ---------- Recomendado ----------

    fn ver_recomendado(&mut self, ui: &mut Ui, a: &Arbol) {
        titulo(ui, "Recomendado", "Lo que puedes revisar para liberar espacio, y por qué. Nada se marca solo.");
        if self.grupos.is_empty() && self.sistema.is_empty() {
            vacio(ui, i::SPARKLE, "No encontré nada evidente", "Mira en Olvidados y Duplicados.");
            return;
        }
        let grupos = std::mem::take(&mut self.grupos);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let t = t(ui);
            let tarjeta = || Frame::new().fill(t.tarjeta).corner_radius(9).inner_margin(Margin::symmetric(16, 13));
            for (k, g) in grupos.iter().enumerate() {
                tarjeta().show(ui, |ui| {
                    let abierto = self.grupo_abierto.contains(&k);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let todos = g.items.iter().all(|x| self.sel.contains(x));
                            if ui.button(if todos { "Desmarcar" } else { "Marcar todo" }).clicked() {
                                self.marcar_todos(&g.items);
                            }
                            let s = if abierto { "Ocultar".into() } else { format!("Ver {}", g.items.len()) };
                            if ui.button(s).clicked() && !self.grupo_abierto.remove(&k) {
                                self.grupo_abierto.insert(k);
                            }
                            ui.label(RichText::new(tam(g.items.iter().map(|x| a.n(*x).disco).sum())).font(fuerte(18.0)));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(RichText::new(g.titulo).font(fuerte(15.5)));
                                let (ic, s) = match g.riesgo {
                                    Riesgo::SeRegenera => (i::ARROWS_CLOCKWISE, "Se vuelve a crear"),
                                    Riesgo::Revisar => (i::EYE, "Revísalo antes"),
                                };
                                ui.label(RichText::new(format!("{ic} {s}")).small().color(t.suave));
                            });
                        });
                    });
                    ui.label(RichText::new(g.porque).color(t.suave));
                    if abierto {
                        ui.add_space(4.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for id in g.items.iter().take(200) {
                            self.fila(ui, a, *id, None);
                        }
                        if g.items.len() > 200 {
                            ui.label(RichText::new(format!("y {} más pequeños", g.items.len() - 200)).color(t.suave));
                        }
                    }
                });
            }
            if !self.sistema.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Del sistema").font(fuerte(17.0)));
                ui.label(RichText::new("Necesita tu contraseña, así que clearIt no lo toca. Copia la orden y pégala en la terminal.").color(t.suave));
            }
            for s in &self.sistema {
                tarjeta().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(format!("{}  Copiar orden", i::COPY)).clicked() {
                                ui.ctx().copy_text(s.orden.into());
                            }
                            ui.label(RichText::new(tam(s.bytes)).font(fuerte(18.0)));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(RichText::new(s.titulo).font(fuerte(15.5))));
                        });
                    });
                    ui.label(RichText::new(s.porque).color(t.suave));
                    ui.label(RichText::new(s.orden).monospace());
                });
            }
        });
        self.grupos = grupos;
    }

    // ---------- Olvidados ----------

    fn ver_olvidados(&mut self, ui: &mut Ui, a: &Arbol) {
        titulo(ui, "Olvidados", "Archivos y carpetas tuyos que no has abierto ni cambiado en mucho tiempo.");
        let antes = (self.meses, self.minimo);
        ui.horizontal(|ui| {
            ui.label("Sin uso hace más de");
            for (m, s) in [(3, "3 meses"), (6, "6 meses"), (12, "1 año"), (24, "2 años")] {
                ui.selectable_value(&mut self.meses, m, s);
            }
            ui.add_space(14.0);
            ui.label("y de más de");
            for (b, s) in [(MB, "1 MB"), (10 * MB, "10 MB"), (100 * MB, "100 MB")] {
                ui.selectable_value(&mut self.minimo, b, s);
            }
        });
        if antes != (self.meses, self.minimo) {
            self.viejos = olvidados(a, &self.home, a.cuando - self.meses * 365 * DIA / 12, self.minimo);
        }
        if self.sin_acceso {
            let s = "Este disco no anota cuándo se abre un archivo (noatime). Solo cuento cuándo se creó o se cambió: revisa con más cuidado.";
            ui.label(RichText::new(format!("{} {s}", i::WARNING)).color(t(ui).peligro));
        }
        if self.viejos.is_empty() {
            vacio(ui, i::CHECK_CIRCLE, "Nada olvidado con ese filtro", "Prueba con menos tiempo o menor tamaño.");
            return;
        }
        let viejos = std::mem::take(&mut self.viejos);
        ui.horizontal(|ui| {
            let suma = viejos.iter().map(|x| a.n(*x).disco).sum();
            ui.label(RichText::new(format!("{}, {}", cuantos(viejos.len(), "resultado", "resultados"), tam(suma))).font(fuerte(15.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let todos = viejos.iter().all(|x| self.sel.contains(x));
                if ui.button(if todos { "Desmarcar todo" } else { "Marcar todo" }).clicked() {
                    self.marcar_todos(&viejos);
                }
            });
        });
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ALTO, viejos.len(), |ui, rango| {
            for id in &viejos[rango] {
                let carpeta = a.n(*id).clase == Clase::Carpeta;
                let nota = carpeta.then(|| cuantos(a.n(*id).archivos as usize, "archivo", "archivos"));
                self.fila(ui, a, *id, nota.as_deref());
            }
        });
        self.viejos = viejos;
    }

    // ---------- Duplicados ----------

    fn ver_duplicados(&mut self, ui: &mut Ui, a: &Arbol) {
        titulo(ui, "Duplicados", "Archivos con exactamente el mismo contenido, aunque tengan otro nombre. Desde 1 MB.");
        if let Some(av) = &self.dup_avance {
            let (l, total) = (av.leidos.load(Relaxed), av.total.load(Relaxed));
            let s = if total > 0 { format!("{} de {}", tam(l.min(total)), tam(total)) } else { "Buscando candidatos".into() };
            vacio(ui, i::COPY, "Comparando archivos", &s);
            return;
        }
        let Some(dup) = self.dup.take() else {
            vacio(ui, i::COPY, "Todavía no he comparado", "Leer los archivos puede tardar unos minutos en un disco grande.");
            ui.vertical_centered(|ui| {
                if principal(ui, "Buscar duplicados", !self.moviendo).clicked() {
                    self.buscar_duplicados();
                }
            });
            return;
        };
        let grupos: Vec<Vec<Id>> = dup.iter().map(|g| vivos(a, g)).filter(|g| g.len() > 1).collect();
        if grupos.is_empty() {
            vacio(ui, i::CHECK_CIRCLE, "No hay duplicados", "Cada archivo de más de 1 MB es único.");
            self.dup = Some(dup);
            return;
        }
        ui.horizontal(|ui| {
            let suma = grupos.iter().map(|g| duplicados::sobra(a, g)).sum();
            ui.label(RichText::new(format!("{}, sobran {}", cuantos(grupos.len(), "grupo", "grupos"), tam(suma))).font(fuerte(15.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Marcar todas las copias sobrantes").on_hover_text("Deja siempre la copia más antigua de cada grupo").clicked() {
                    for g in &grupos {
                        self.sel.remove(&g[0]);
                        for x in &g[1..] {
                            if self.no_marcable(*x).is_none() {
                                self.sel.insert(*x);
                            }
                        }
                    }
                }
            });
        });
        let filas: Vec<(usize, Option<usize>)> =
            grupos.iter().enumerate().flat_map(|(g, v)| std::iter::once((g, None)).chain((0..v.len()).map(move |k| (g, Some(k))))).collect();
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ALTO, filas.len(), |ui, rango| {
            for (g, k) in &filas[rango] {
                let v = &grupos[*g];
                match k {
                    Some(k) => self.fila(ui, a, v[*k], (*k == 0).then_some("La más antigua")),
                    None => {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ALTO), Sense::hover());
                        let t = t(ui);
                        ui.painter().hline(r.x_range(), r.top() + 6.0, Stroke::new(1.0, t.linea));
                        let s = format!("{} copias, sobran {}", v.len(), tam(duplicados::sobra(a, v)));
                        linea(ui.painter(), pos2(r.left() + 12.0, r.center().y + 7.0), &s, fuerte(13.0), t.suave, r.width());
                    }
                }
            }
        });
        self.dup = Some(dup);
    }

    // ---------- Ordenar ----------

    fn ver_ordenar(&mut self, ui: &mut Ui) {
        titulo(ui, "Ordenar", "Reparte los archivos sueltos de una carpeta en subcarpetas por tipo. Las carpetas que ya tienes no se tocan.");
        let t = t(ui);
        ui.horizontal(|ui| {
            ui.label(RichText::new(i::FOLDER_OPEN).font(normal(18.0)).color(t.suave));
            ui.label(RichText::new(self.orden_carpeta.display().to_string()).font(fuerte(14.0)));
            if ui.button("Cambiar").clicked() {
                self.elegir(Destino::Ordenar, self.orden_carpeta.clone());
            }
            ui.add_space(12.0);
            if ui.add(egui::Button::new("Separar también por año").selected(self.por_ano)).clicked() {
                self.por_ano = !self.por_ano;
                self.replanear();
            }
        });
        if !self.diario.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("La última vez moví {}.", cuantos(self.diario.len(), "archivo", "archivos"))).color(t.suave));
                if ui.button(format!("{}  Deshacer", i::ARROW_COUNTER_CLOCKWISE)).clicked() {
                    self.deshacer_orden();
                }
            });
        }
        ui.add_space(4.0);
        let plan = match &self.plan {
            Err(e) => return vacio(ui, i::LOCK_SIMPLE, "Aquí no", &e.clone()),
            Ok(p) if p.is_empty() => return vacio(ui, i::CHECK_CIRCLE, "Ya está en orden", "No hay archivos sueltos en esta carpeta."),
            Ok(p) => p.clone(),
        };
        if principal(ui, &format!("Ordenar {}", cuantos(plan.len(), "archivo", "archivos")), !self.moviendo).clicked() {
            self.ordenar();
            return;
        }
        ui.add_space(4.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for g in plan.chunk_by(|x, y| x.a.parent() == y.a.parent()) {
                let d = g[0].a.parent().unwrap();
                let nombre = d.strip_prefix(&self.orden_carpeta).unwrap_or(d).display().to_string();
                let abierto = self.plan_abierto.contains(&nombre);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                ui.painter().rect_filled(r, 8, if resp.hovered() { t.sobre } else { t.tarjeta });
                let y = r.center().y;
                let p = ui.painter();
                linea(p, pos2(r.left() + 12.0, y), if abierto { i::CARET_DOWN } else { i::CARET_RIGHT }, normal(13.0), t.suave, 20.0);
                linea(p, pos2(r.left() + 34.0, y), i::FOLDER_SIMPLE, normal(18.0), t.acento, 24.0);
                let w = linea(p, pos2(r.left() + 62.0, y), &nombre, fuerte(14.0), t.tinta, 260.0);
                let ejemplos = g.iter().take(4).filter_map(|m| m.de.file_name()).map(|n| n.to_string_lossy()).collect::<Vec<_>>().join(", ");
                let x = r.left() + 76.0 + w;
                linea(p, pos2(x, y), &ejemplos, normal(13.0), t.suave, r.right() - 90.0 - x);
                a_la_derecha(p, pos2(r.right() - 14.0, y), &cuantos(g.len(), "archivo", "archivos"), normal(13.0), t.tinta);
                if resp.clicked() && !self.plan_abierto.remove(&nombre) {
                    self.plan_abierto.insert(nombre);
                }
                if abierto {
                    for m in g.iter().take(300) {
                        let (de, a) = (m.de.file_name().unwrap_or_default().to_string_lossy(), m.a.file_name().unwrap_or_default().to_string_lossy());
                        let s = if de == a { de.into_owned() } else { format!("{de}  {}  {a}", i::ARROW_RIGHT) };
                        ui.horizontal(|ui| {
                            ui.add_space(62.0);
                            ui.label(RichText::new(s).color(t.suave));
                        });
                    }
                }
            }
        });
    }

    // ---------- Papelera ----------

    fn ver_la_papelera(&mut self, ui: &mut Ui) {
        titulo(ui, "Papelera", "Es la misma papelera de Ubuntu. Lo que está aquí sigue ocupando espacio hasta que lo borres.");
        if self.papelera.is_empty() {
            vacio(ui, i::TRASH, "La papelera está vacía", "");
            return;
        }
        let t = t(ui);
        ui.horizontal(|ui| {
            let (n, total) = (self.papelera.len(), self.papelera.iter().map(|e| e.bytes).sum());
            ui.label(RichText::new(format!("{}, {}", cuantos(n, "elemento", "elementos"), tam(total))).font(fuerte(15.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hay = !self.pap_sel.is_empty() && !self.pap_ocupada;
                if ui.add_enabled(hay, egui::Button::new("Borrar para siempre")).clicked() {
                    self.dialogo = Some(Dialogo::Borrar);
                }
                if ui.add_enabled(hay, egui::Button::new("Restaurar")).clicked() {
                    self.de_papelera(false);
                }
                let todo = self.pap_sel.len() == n;
                if ui.button(if todo { "Desmarcar todo" } else { "Marcar todo" }).clicked() {
                    self.pap_sel = if todo { Default::default() } else { self.papelera.iter().map(|e| e.item.id.clone()).collect() };
                }
            });
        });
        ui.spacing_mut().item_spacing.y = 0.0;
        let ahora = clearit::util::ahora();
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ALTO, self.papelera.len(), |ui, rango| {
            for e in &self.papelera[rango] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ALTO), Sense::click());
                let marcada = self.pap_sel.contains(&e.item.id);
                if marcada || resp.hovered() {
                    ui.painter().rect_filled(r, 7, if marcada { t.acento.gamma_multiply(0.14) } else { t.sobre.gamma_multiply(0.6) });
                }
                let y = r.center().y;
                let nombre = e.item.name.to_string_lossy();
                let clic = casilla(ui, pos2(r.left() + 20.0, y), &e.item.id, marcada, None, &nombre);
                let (p, x, fin) = (ui.painter(), r.left() + 44.0, r.right() - 210.0);
                linea(p, pos2(x, y - 9.0), &nombre, fuerte(14.0), t.tinta, fin - x);
                linea(p, pos2(x, y + 10.0), &format!("Estaba en {}", e.item.original_parent.display()), normal(12.0), t.suave, fin - x);
                linea(p, pos2(fin + 32.0, y), &hace(e.item.time_deleted, ahora), normal(13.0), t.suave, 100.0);
                a_la_derecha(p, pos2(r.right() - 12.0, y), &tam(e.bytes), fuerte(14.0), t.tinta);
                if (clic || resp.clicked()) && !self.pap_sel.remove(&e.item.id) {
                    self.pap_sel.insert(e.item.id.clone());
                }
            }
        });
    }

    // ---------- Confirmaciones ----------

    pub fn dialogos(&mut self, ui: &mut Ui) {
        let Some(d) = self.dialogo.take() else { return };
        let t = t(ui);
        let (mut cerrar, mut seguir) = (false, false);
        let r = Modal::new(egui::Id::unique("dialogo")).frame(Frame::window(ui.style()).inner_margin(22)).show(ui.ctx(), |ui| {
            ui.set_width(540.0);
            let lista = |ui: &mut Ui, filas: Vec<(String, String, u64)>| {
                Frame::new().fill(t.panel).corner_radius(8).inner_margin(6).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ScrollArea::vertical().max_height(260.0).show_rows(ui, 38.0, filas.len(), |ui, rango| {
                        for (n, d, b) in &filas[rango] {
                            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                            let (x, y): (f32, f32) = (r.left() + 8.0, r.center().y);
                            let en = |dy: f32| -> Pos2 { pos2(x, y + dy) };
                            linea(ui.painter(), en(-8.0), n, normal(13.5), t.tinta, r.width() - 100.0);
                            linea(ui.painter(), en(9.0), d, normal(11.5), t.suave, r.width() - 100.0);
                            a_la_derecha(ui.painter(), pos2(r.right() - 10.0, y), &tam(*b), normal(13.0), t.tinta);
                        }
                    });
                });
            };
            match &d {
                Dialogo::Mover { ids, avisos } => {
                    let Some(a) = self.arbol.clone() else { return };
                    let total = ids.iter().map(|x| a.n(*x).disco).sum();
                    ui.heading(format!("¿Mover {} a la papelera?", cuantos(ids.len(), "elemento", "elementos")));
                    ui.label(RichText::new(format!("{} en total. Puedes restaurarlo desde Papelera; el espacio se libera cuando la vacíes.", tam(total))).color(t.suave));
                    lista(ui, ids.iter().map(|x| (a.nombre(*x), a.ruta(*x).display().to_string(), a.n(*x).disco)).collect());
                    for s in avisos.iter().take(4) {
                        ui.label(RichText::new(format!("{}  {s}", i::WARNING)).color(t.peligro));
                    }
                    if avisos.len() > 4 {
                        ui.label(RichText::new(format!("y {} advertencias más", avisos.len() - 4)).color(t.peligro));
                    }
                }
                Dialogo::Borrar => {
                    let v: Vec<_> = self.papelera.iter().filter(|e| self.pap_sel.contains(&e.item.id)).collect();
                    ui.heading(format!("¿Borrar {} para siempre?", cuantos(v.len(), "elemento", "elementos")));
                    let total = v.iter().map(|e| e.bytes).sum();
                    ui.label(RichText::new(format!("Libera {}. Esto no se puede deshacer.", tam(total))).color(t.peligro));
                    lista(ui, v.iter().map(|e| (e.item.name.to_string_lossy().into(), e.item.original_path().display().to_string(), e.bytes)).collect());
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                seguir = match d {
                    Dialogo::Mover { .. } => principal(ui, "Mover a la papelera", true).clicked(),
                    Dialogo::Borrar => peligro(ui, "Borrar para siempre").clicked(),
                };
                cerrar = ui.button("Cancelar").clicked();
            });
            });
        });
        if seguir {
            match d {
                Dialogo::Mover { ids, .. } => self.mover(ids),
                Dialogo::Borrar => self.de_papelera(true),
            }
        } else if !cerrar && !r.should_close() {
            self.dialogo = Some(d);
        }
    }
}
