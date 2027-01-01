mod piezas;
mod tema;
mod vistas;

use clearit::escaneo::{Arbol, Id, Progreso, escanear};
use clearit::limpieza::{self, EnPapelera, Resultado};
use clearit::organizar::{self, Movimiento};
use clearit::reglas::{Grupo, Sistema, del_sistema, olvidados, recomendar};
use clearit::util::{self, DIA, MB, cuantos, tam};
use clearit::{duplicados, util::descargas};
use eframe::egui::{self, Context, Frame, Margin, Panel, RichText, Sense, Ui, ViewportBuilder, pos2, vec2};
use egui_phosphor::regular as i;
use piezas::{a_la_derecha, linea, principal};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use tema::{fuerte, normal, t};

pub fn abrir(carpeta: PathBuf) -> eframe::Result {
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../../recursos/clearit.png")).unwrap_or_default();
    let opciones = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("clearIt")
            .with_app_id("clearit")
            .with_icon(icono)
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "clearit",
        opciones,
        Box::new(|cc| {
            tema::instalar(&cc.egui_ctx);
            Ok(Box::new(App::nueva(carpeta, cc.egui_ctx.clone())))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vista {
    Mapa,
    Recomendado,
    Olvidados,
    Duplicados,
    Ordenar,
    Papelera,
}

enum Aviso {
    Arbol(u64, std::io::Result<Arbol>, Vec<Sistema>),
    Duplicados(u64, Vec<Vec<Id>>),
    Movidos(Vec<(Id, String, Resultado)>),
    Carpeta(Destino, PathBuf),
    Papelera(Vec<EnPapelera>),
    PapeleraLista(Result<(), String>, bool),
}

#[derive(Clone, Copy)]
enum Destino {
    Analizar,
    Ordenar,
}

enum Dialogo {
    Mover { ids: Vec<Id>, avisos: Vec<String> },
    Borrar,
}

struct App {
    ctx: Context,
    home: PathBuf,
    carpeta: PathBuf,
    vista: Vista,
    tx: Sender<Aviso>,
    rx: Receiver<Aviso>,
    vuelta: u64,

    arbol: Option<Arc<Arbol>>,
    escaneo: Option<Arc<Progreso>>,
    error: Option<String>,
    disco: Option<(u64, u64, u64)>,
    sin_acceso: bool,

    sel: BTreeSet<Id>,
    moviendo: bool,
    dialogo: Option<Dialogo>,
    mensaje: Option<(String, Vec<String>)>,

    actual: Id,
    foco: Option<Id>,
    abiertas: HashSet<Id>,
    busqueda: String,
    hallados: Vec<Id>,

    grupos: Vec<Grupo>,
    grupo_abierto: HashSet<usize>,
    sistema: Vec<Sistema>,

    meses: i64,
    minimo: u64,
    viejos: Vec<Id>,

    dup: Option<Vec<Vec<Id>>>,
    dup_avance: Option<Arc<duplicados::Avance>>,

    orden_carpeta: PathBuf,
    por_ano: bool,
    plan: Result<Vec<Movimiento>, String>,
    plan_abierto: HashSet<String>,
    diario: Vec<Movimiento>,

    papelera: Vec<EnPapelera>,
    pap_sel: HashSet<std::ffi::OsString>,
    pap_ocupada: bool,
}

impl App {
    fn nueva(carpeta: PathBuf, ctx: Context) -> Self {
        let (tx, rx) = channel();
        let home = util::home();
        let home = home.canonicalize().unwrap_or(home);
        let mut a = App {
            ctx,
            carpeta,
            vista: Vista::Mapa,
            tx,
            rx,
            vuelta: 0,
            arbol: None,
            escaneo: None,
            error: None,
            disco: None,
            sin_acceso: false,
            sel: BTreeSet::new(),
            moviendo: false,
            dialogo: None,
            mensaje: None,
            actual: 0,
            foco: None,
            abiertas: HashSet::new(),
            busqueda: String::new(),
            hallados: vec![],
            grupos: vec![],
            grupo_abierto: HashSet::new(),
            sistema: vec![],
            meses: 12,
            minimo: 10 * MB,
            viejos: vec![],
            dup: None,
            dup_avance: None,
            orden_carpeta: descargas(&home),
            por_ano: false,
            plan: Ok(vec![]),
            plan_abierto: HashSet::new(),
            diario: organizar::leer_diario(&home),
            papelera: vec![],
            pap_sel: HashSet::new(),
            pap_ocupada: false,
            home,
        };
        a.analizar();
        a.replanear();
        a
    }

    /// Trabajo fuera del hilo de la ventana; el resultado vuelve como `Aviso`.
    fn aparte(&self, f: impl FnOnce() -> Option<Aviso> + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if let Some(a) = f() {
                let _ = tx.send(a);
                ctx.request_repaint();
            }
        });
    }

    fn analizar(&mut self) {
        if let Some(p) = &self.escaneo {
            p.cancelar.store(true, Relaxed);
        }
        self.parar_duplicados();
        self.vuelta += 1;
        self.sel.clear();
        self.error = None;
        let (v, ruta, p) = (self.vuelta, self.carpeta.clone(), Arc::new(Progreso::default()));
        self.escaneo = Some(p.clone());
        self.aparte(move || Some(Aviso::Arbol(v, escanear(&ruta, &p), del_sistema())));
        self.ver_papelera();
    }

    fn ver_papelera(&self) {
        self.aparte(|| Some(Aviso::Papelera(limpieza::papelera())));
    }

    fn parar_duplicados(&mut self) {
        if let Some(d) = self.dup_avance.take() {
            d.cancelar.store(true, Relaxed);
        }
        self.dup = None;
    }

    fn buscar_duplicados(&mut self) {
        let Some(a) = self.arbol.clone() else { return };
        let (v, av, home) = (self.vuelta, Arc::new(duplicados::Avance::default()), self.home.clone());
        self.dup_avance = Some(av.clone());
        self.aparte(move || {
            let g = duplicados::buscar(&a, &home, MB, &av);
            (!av.cancelar.load(Relaxed)).then_some(Aviso::Duplicados(v, g))
        });
    }

    fn elegir(&self, para: Destino, desde: PathBuf) {
        self.aparte(move || rfd::FileDialog::new().set_directory(desde).pick_folder().map(|p| Aviso::Carpeta(para, p)));
    }

    fn recalcular(&mut self) {
        let Some(a) = &self.arbol else { return };
        self.grupos = recomendar(a, &self.home);
        self.viejos = olvidados(a, &self.home, a.cuando - self.meses * 365 * DIA / 12, self.minimo);
        self.sel.retain(|s| !a.n(*s).quitado);
        self.foco = self.foco.filter(|f| !a.n(*f).quitado);
        self.disco = util::disco(&a.raiz);
        self.buscar();
    }

    fn buscar(&mut self) {
        let Some(a) = &self.arbol else { return };
        self.hallados.clear();
        let q = self.busqueda.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        let v = &mut self.hallados;
        a.recorrer(0, &mut |id| {
            if id != 0 && a.n(id).nombre.to_string_lossy().to_lowercase().contains(&q) {
                v.push(id);
            }
            true
        });
        v.sort_by_key(|x| std::cmp::Reverse(a.n(*x).disco));
        v.truncate(500);
    }

    fn replanear(&mut self) {
        self.plan = organizar::admite(&self.orden_carpeta, &self.home)
            .map_err(|e| format!("Esta carpeta no se puede ordenar: {e}."))
            .and_then(|()| organizar::proponer(&self.orden_carpeta, self.por_ano).map_err(|e| format!("No pude leerla: {e}.")));
    }

    fn no_marcable(&self, id: Id) -> Option<&'static str> {
        let a = self.arbol.as_ref()?;
        if a.n(id).incompleto {
            return Some("tiene partes que no se pudieron revisar");
        }
        limpieza::permitido(&a.ruta(id), &self.home).err()
    }

    fn marcar(&mut self, id: Id) {
        if !self.sel.remove(&id) && self.no_marcable(id).is_none() {
            self.sel.insert(id);
        }
    }

    fn marcar_todos(&mut self, ids: &[Id]) {
        let todos = ids.iter().all(|x| self.sel.contains(x) || self.no_marcable(*x).is_some());
        for x in ids {
            if todos {
                self.sel.remove(x);
            } else if self.no_marcable(*x).is_none() {
                self.sel.insert(*x);
            }
        }
    }

    fn preguntar(&mut self) {
        let Some(a) = &self.arbol else { return };
        let ids = limpieza::sin_repetir(a, self.sel.iter().copied());
        let mut avisos = vec![];
        for x in &ids {
            let mut git = false;
            a.recorrer(*x, &mut |h| {
                git |= *a.n(h).nombre == *".git";
                !git
            });
            if git {
                avisos.push(format!("«{}» tiene un proyecto git. Confirma que esté subido antes de moverlo.", a.nombre(*x)));
            }
        }
        for g in self.dup.iter().flatten() {
            let quedan: Vec<_> = g.iter().filter(|c| !a.n(**c).quitado).collect();
            let se_va = |c: Id| ids.iter().any(|x| *x == c || a.es_ancestro(*x, c));
            if quedan.len() > 1 && quedan.iter().all(|c| se_va(**c)) {
                avisos.push(format!("Marcaste todas las copias de «{}»: no quedaría ninguna.", a.nombre(g[0])));
            }
        }
        if !ids.is_empty() {
            self.dialogo = Some(Dialogo::Mover { ids, avisos });
        }
    }

    fn mover(&mut self, ids: Vec<Id>) {
        let Some(a) = &self.arbol else { return };
        let piezas: Vec<_> = ids.iter().map(|x| (limpieza::pieza(a, *x), a.nombre(*x))).collect();
        let home = self.home.clone();
        self.moviendo = true;
        self.aparte(move || {
            Some(Aviso::Movidos(piezas.into_iter().map(|(p, n)| (p.id, n, limpieza::a_la_papelera(&p, &home))).collect()))
        });
    }

    fn de_papelera(&mut self, borrar: bool) {
        let items: Vec<_> =
            self.papelera.iter().filter(|e| self.pap_sel.contains(&e.item.id)).map(|e| e.item.clone()).collect();
        self.pap_ocupada = true;
        self.aparte(move || {
            let r = if borrar { limpieza::borrar_para_siempre(items) } else { limpieza::restaurar(items) };
            Some(Aviso::PapeleraLista(r, borrar))
        });
    }

    fn ordenar(&mut self) {
        let Ok(plan) = &self.plan else { return };
        let (hechos, fallos) = organizar::aplicar(plan);
        if let Err(e) = organizar::guardar_diario(&self.home, &hechos) {
            self.mensaje = Some((format!("Ordené, pero no pude guardar cómo deshacerlo después de cerrar: {e}"), vec![]));
        } else {
            let extra = if fallos > 0 { format!(" {} no se pudieron mover.", cuantos(fallos, "archivo", "archivos")) } else { String::new() };
            self.mensaje = Some((format!("Ordené {}.{extra}", cuantos(hechos.len(), "archivo", "archivos")), vec![]));
        }
        self.diario = hechos;
        self.replanear();
        self.analizar();
    }

    fn deshacer_orden(&mut self) {
        let antes = self.diario.len();
        self.diario = organizar::deshacer(&self.diario);
        let _ = organizar::guardar_diario(&self.home, &self.diario);
        let quedan = self.diario.iter().map(|m| m.a.display().to_string()).collect::<Vec<_>>();
        self.mensaje = Some((format!("Devolví {} a su lugar.", cuantos(antes - quedan.len(), "archivo", "archivos")), quedan));
        self.replanear();
        self.analizar();
    }

    fn atender(&mut self) {
        while let Ok(x) = self.rx.try_recv() {
            match x {
                Aviso::Arbol(v, _, _) if v != self.vuelta => {}
                Aviso::Arbol(_, Ok(a), s) => {
                    self.escaneo = None;
                    self.sin_acceso = util::sin_fecha_de_acceso(&a.raiz);
                    self.arbol = Some(Arc::new(a));
                    self.sistema = s;
                    self.actual = 0;
                    self.foco = None;
                    self.abiertas.clear();
                    self.recalcular();
                }
                Aviso::Arbol(_, Err(e), _) => {
                    self.escaneo = None;
                    self.arbol = None;
                    self.error = Some(format!("No pude leer {}: {e}", self.carpeta.display()));
                }
                Aviso::Duplicados(v, g) if v == self.vuelta => {
                    self.dup_avance = None;
                    self.dup = Some(g);
                }
                Aviso::Duplicados(..) => {}
                Aviso::Movidos(r) => {
                    self.moviendo = false;
                    self.sel.clear();
                    let mut bytes = 0;
                    let mut n = 0;
                    let mut omitidos = vec![];
                    if let Some(a) = self.arbol.as_mut().and_then(Arc::get_mut) {
                        for (id, nombre, res) in r {
                            match res {
                                Resultado::Movido => {
                                    bytes += a.n(id).disco;
                                    n += 1;
                                    a.quitar(id);
                                }
                                Resultado::Omitido(m) => omitidos.push(format!("{nombre}: {m}")),
                            }
                        }
                        while self.actual != 0 && a.n(self.actual).quitado {
                            self.actual = a.n(self.actual).padre;
                        }
                    }
                    self.mensaje = Some((
                        format!("{} en la papelera ({}). Vacíala para liberar el espacio.", cuantos(n, "elemento", "elementos"), tam(bytes)),
                        omitidos,
                    ));
                    self.recalcular();
                    self.ver_papelera();
                }
                Aviso::Carpeta(Destino::Analizar, p) => {
                    self.carpeta = p;
                    self.analizar();
                }
                Aviso::Carpeta(Destino::Ordenar, p) => {
                    self.orden_carpeta = p;
                    self.replanear();
                }
                Aviso::Papelera(v) => {
                    self.papelera = v;
                    let ids: HashSet<_> = self.papelera.iter().map(|e| e.item.id.clone()).collect();
                    self.pap_sel.retain(|x| ids.contains(x));
                }
                Aviso::PapeleraLista(r, borrar) => {
                    self.pap_ocupada = false;
                    self.pap_sel.clear();
                    self.mensaje = Some(match (r, borrar) {
                        (Ok(()), true) => ("Borrado para siempre. El espacio ya está libre.".into(), vec![]),
                        (Ok(()), false) => ("Restaurado en su lugar original.".into(), vec![]),
                        (Err(e), _) => (format!("No pude terminar: {e}"), vec![]),
                    });
                    if borrar {
                        self.ver_papelera();
                        self.disco = util::disco(&self.carpeta);
                    } else {
                        self.analizar();
                    }
                }
            }
        }
    }

    fn barra(&mut self, ui: &mut Ui) {
        let t = t(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            // Un bloque menos en el mapa: el mismo dibujo del icono.
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            let caja = |x, y, w, h| egui::Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
            ui.painter().rect_filled(caja(1.0, 1.0, 12.0, 22.0), 3, t.acento);
            ui.painter().rect_filled(caja(15.0, 1.0, 8.0, 9.0), 3, t.edad[2]);
            ui.painter().rect_stroke(caja(15.0, 12.0, 8.0, 11.0), 3, egui::Stroke::new(1.5, t.acento), egui::StrokeKind::Inside);
            ui.label(RichText::new("clearIt").font(fuerte(20.0)));
        });
        ui.add_space(14.0);
        let peso = |v: &[Id]| self.arbol.as_ref().map_or(0, |a| v.iter().map(|x| a.n(*x).disco).sum::<u64>());
        let rec = self.grupos.iter().map(|g| peso(&g.items)).sum::<u64>();
        let dup = self.arbol.as_ref().zip(self.dup.as_ref()).map_or(0, |(a, d)| {
            d.iter().map(|g| duplicados::sobra(a, &vivos(a, g))).sum()
        });
        let pap = self.papelera.iter().map(|e| e.bytes).sum::<u64>();
        for (v, ic, n, b) in [
            (Vista::Mapa, i::SQUARES_FOUR, "Mapa", 0),
            (Vista::Recomendado, i::BROOM, "Recomendado", rec),
            (Vista::Olvidados, i::CLOCK_COUNTER_CLOCKWISE, "Olvidados", peso(&self.viejos)),
            (Vista::Duplicados, i::COPY, "Duplicados", dup),
            (Vista::Ordenar, i::FOLDERS, "Ordenar", 0),
            (Vista::Papelera, i::TRASH, "Papelera", pap),
        ] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, n));
            let activa = self.vista == v;
            if activa || resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 7, if activa { t.tarjeta } else { t.sobre });
            }
            let y = r.center().y;
            linea(ui.painter(), pos2(r.left() + 10.0, y), ic, normal(18.0), if activa { t.acento } else { t.suave }, 30.0);
            linea(ui.painter(), pos2(r.left() + 38.0, y), n, if activa { fuerte(14.0) } else { normal(14.0) }, t.tinta, 110.0);
            if b > 0 {
                a_la_derecha(ui.painter(), pos2(r.right() - 10.0, y), &tam(b), normal(12.0), t.suave);
            }
            if resp.clicked() {
                self.vista = v;
                if v == Vista::Papelera {
                    self.ver_papelera();
                }
                if v == Vista::Ordenar {
                    self.replanear();
                }
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let oscuro = ui.visuals().dark_mode;
                let (ic, s, otro) =
                    if oscuro { (i::SUN, "Usar tema claro", egui::Theme::Light) } else { (i::MOON, "Usar tema oscuro", egui::Theme::Dark) };
                if ui.button(ic).on_hover_text(s).clicked() {
                    ui.ctx().set_theme(otro);
                }
                if ui.button(format!("{}  Analizar de nuevo", i::ARROWS_CLOCKWISE)).clicked() && !self.moviendo {
                    self.analizar();
                }
            });
            if let Some((total, _, libre)) = self.disco {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("de {} en este disco", tam(total))).small().color(t.suave));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                ui.painter().rect_filled(r, 3, t.linea);
                let mut lleno = r;
                lleno.set_width(r.width() * (1.0 - libre as f32 / total.max(1) as f32).clamp(0.0, 1.0));
                ui.painter().rect_filled(lleno, 3, t.acento);
                ui.label(RichText::new(format!("{} libres", tam(libre))).font(fuerte(16.0)));
            }
        });
    }

    fn bandeja(&mut self, ui: &mut Ui) {
        let Some(a) = self.arbol.clone() else { return };
        let ids = limpieza::sin_repetir(&a, self.sel.iter().copied());
        let bytes = ids.iter().map(|x| a.n(*x).disco).sum();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}, {}", cuantos(ids.len(), "elemento marcado", "elementos marcados"), tam(bytes))).font(fuerte(15.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ocupado = self.moviendo || self.dup_avance.is_some();
                let s = if self.moviendo { "Moviendo…" } else { "Revisar y mover a la papelera" };
                let r = principal(ui, s, !ocupado);
                if r.clicked() {
                    self.preguntar();
                }
                if self.dup_avance.is_some() {
                    r.on_disabled_hover_text("Espera a que termine la búsqueda de duplicados");
                }
                if ui.add(egui::Button::new("Desmarcar todo").fill(t(ui).tarjeta)).clicked() {
                    self.sel.clear();
                }
            });
        });
    }
}

fn vivos(a: &Arbol, g: &[Id]) -> Vec<Id> {
    g.iter().copied().filter(|x| !en_papelera(a, *x)).collect()
}
fn en_papelera(a: &Arbol, mut id: Id) -> bool {
    while id != 0 {
        if a.n(id).quitado {
            return true;
        }
        id = a.n(id).padre;
    }
    false
}

/// Abre con la aplicación que Ubuntu tenga asociada.
fn abrir_fuera(ruta: PathBuf) {
    std::thread::spawn(move || {
        let _ = std::process::Command::new("xdg-open").arg(ruta).status();
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.atender();
        if self.escaneo.is_some() || self.dup_avance.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        }
        let t = t(ui);
        let marco = |c, x, y| Frame::new().fill(c).inner_margin(Margin::symmetric(x, y));
        Panel::left("barra").exact_size(236.0).resizable(false).show_separator_line(false).frame(marco(t.panel, 12, 12)).show(ui, |ui| self.barra(ui));
        if let Some((m, detalle)) = self.mensaje.clone() {
            Panel::top("mensaje").show_separator_line(false).frame(marco(t.sobre, 20, 9)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&m);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(i::X).on_hover_text("Cerrar").clicked() {
                            self.mensaje = None;
                        }
                    });
                });
                if !detalle.is_empty() {
                    ui.label(RichText::new(format!("{} sin mover:", detalle.len())).color(t.suave));
                    egui::ScrollArea::vertical().max_height(90.0).show(ui, |ui| detalle.iter().for_each(|d| _ = ui.small(d)));
                }
            });
        }
        if !self.sel.is_empty() && self.escaneo.is_none() {
            Panel::bottom("bandeja").show_separator_line(false).frame(marco(t.sobre, 20, 10)).show(ui, |ui| self.bandeja(ui));
        }
        egui::CentralPanel::default().frame(marco(t.fondo, 20, 16)).show(ui, |ui| self.contenido(ui));
        self.dialogos(ui);
    }
}
