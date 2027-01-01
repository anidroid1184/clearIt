//! Controles propios que comparten todas las secciones.
use super::tema::{fuerte, normal, t};
use eframe::egui::{
    Button, Color32, FontId, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, Role, pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};
use egui_phosphor::regular as i;

/// Texto de una línea que se recorta con "…". Centrado en vertical; devuelve el ancho usado.
pub fn linea(p: &Painter, pos: Pos2, s: &str, f: FontId, c: Color32, ancho: f32) -> f32 {
    let mut j = LayoutJob::single_section(s.to_owned(), TextFormat::simple(f, c));
    j.wrap.max_width = ancho.max(0.0);
    j.wrap.max_rows = 1;
    j.wrap.break_anywhere = true;
    let g = p.layout_job(j);
    let w = g.size().x;
    p.galley(pos2(pos.x, pos.y - g.size().y / 2.0), g, c);
    w
}

pub fn a_la_derecha(p: &Painter, pos: Pos2, s: &str, f: FontId, c: Color32) -> f32 {
    let g = p.layout_no_wrap(s.to_owned(), f, c);
    let w = g.size().x;
    p.galley(pos2(pos.x - w, pos.y - g.size().y / 2.0), g, c);
    w
}

pub fn casilla(ui: &mut Ui, centro: Pos2, id: impl std::hash::Hash + std::fmt::Debug, marcada: bool, no: Option<&str>, nombre: &str) -> bool {
    let t = t(ui);
    let r = ui.interact(Rect::from_center_size(centro, vec2(28.0, 32.0)), ui.scope_id().with(id), Sense::click());
    let caja = Rect::from_center_size(centro, vec2(18.0, 18.0));
    let p = ui.painter();
    if let Some(motivo) = no {
        p.text(centro, eframe::egui::Align2::CENTER_CENTER, i::LOCK_SIMPLE, normal(14.0), t.suave);
        r.on_hover_text(format!("No se puede marcar: {motivo}"));
        return false;
    }
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, marcada, format!("Marcar {nombre}")));
    if marcada {
        p.rect_filled(caja, 5, t.acento);
        p.text(centro, eframe::egui::Align2::CENTER_CENTER, i::CHECK, fuerte(13.0), t.sobre_acento);
    } else {
        let borde = if r.hovered() || r.has_focus() { t.acento } else { t.suave };
        p.rect_stroke(caja, 5, Stroke::new(1.3, borde), StrokeKind::Inside);
    }
    r.clicked()
}

pub fn principal(ui: &mut Ui, s: &str, activo: bool) -> Response {
    let t = t(ui);
    ui.add_enabled(activo, Button::new(RichText::new(s).font(fuerte(14.0)).color(t.sobre_acento)).fill(t.acento))
}

pub fn peligro(ui: &mut Ui, s: &str) -> Response {
    let t = t(ui);
    let tinta = super::tema::tinta_sobre(t.peligro);
    ui.add(Button::new(RichText::new(s).font(fuerte(14.0)).color(tinta)).fill(t.peligro))
}

pub fn titulo(ui: &mut Ui, s: &str, debajo: &str) {
    ui.heading(s);
    ui.add_space(-4.0);
    ui.label(RichText::new(debajo).color(t(ui).suave));
    ui.add_space(8.0);
}

pub fn vacio(ui: &mut Ui, icono: &str, s: &str, debajo: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.28);
        ui.label(RichText::new(icono).font(normal(40.0)).color(t(ui).acento));
        ui.label(RichText::new(s).font(fuerte(17.0)));
        ui.label(RichText::new(debajo).color(t(ui).suave));
    });
}

pub fn icono_de(ext: &str, carpeta: bool) -> &'static str {
    if carpeta {
        return i::FOLDER_SIMPLE;
    }
    match clearit::organizar::tipo(std::path::Path::new(&format!("x.{ext}"))) {
        "Documentos" => i::FILE_TEXT,
        "Hojas y presentaciones" => i::TABLE,
        "Imágenes" => i::IMAGE,
        "Videos" => i::FILM_STRIP,
        "Audio" => i::MUSIC_NOTES,
        "Comprimidos" => i::FILE_ARCHIVE,
        "Instaladores" => i::PACKAGE,
        "Diseño y 3D" => i::CUBE,
        "Código y datos" => i::FILE_CODE,
        _ => i::FILE,
    }
}
