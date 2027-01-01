use clearit::util::DIA;
use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme, Ui, Visuals, vec2,
};
use std::sync::Arc;

pub struct Tema {
    pub fondo: Color32,
    pub panel: Color32,
    pub tarjeta: Color32,
    pub linea: Color32,
    pub sobre: Color32,
    pub tinta: Color32,
    pub suave: Color32,
    pub acento: Color32,
    pub sobre_acento: Color32,
    pub peligro: Color32,
    /// De usado hace poco a olvidado: un solo tono que se carga con el tiempo.
    pub edad: [Color32; 5],
}

const fn c(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

// Berenjena de Ubuntu sobre grises levemente violetas.
static CLARO: Tema = Tema {
    fondo: c(0xF6F4F7),
    panel: c(0xECE8EE),
    tarjeta: c(0xFFFFFF),
    linea: c(0xDAD3DD),
    sobre: c(0xE2DBE5),
    tinta: c(0x241A27),
    suave: c(0x6A5D6E),
    acento: c(0x77216F),
    sobre_acento: c(0xFFFFFF),
    peligro: c(0xB3261E),
    edad: [c(0xE4DCE6), c(0xCFB9D0), c(0xB389B1), c(0x934E8E), c(0x6B1A64)],
};
static OSCURO: Tema = Tema {
    fondo: c(0x1B171D),
    panel: c(0x141016),
    tarjeta: c(0x252028),
    linea: c(0x3A323E),
    sobre: c(0x332C37),
    tinta: c(0xF0EAF2),
    suave: c(0xAA9DAF),
    acento: c(0xE08BD6),
    sobre_acento: c(0x2A0A27),
    peligro: c(0xFF8A80),
    edad: [c(0x3B333F), c(0x5C4561), c(0x86568A), c(0xB66BB1), c(0xEB9CE1)],
};

pub const TRAMOS: [&str; 5] = ["Este mes", "1 a 6 meses", "6 a 12 meses", "1 a 2 años", "Más de 2 años"];

pub fn t(ui: &Ui) -> &'static Tema {
    if ui.visuals().dark_mode { &OSCURO } else { &CLARO }
}

impl Tema {
    pub fn por_edad(&self, usado: i64, ahora: i64) -> Color32 {
        self.edad[match (ahora - usado) / DIA {
            ..30 => 0,
            30..182 => 1,
            182..365 => 2,
            365..730 => 3,
            _ => 4,
        }]
    }
}

pub fn tinta_sobre(f: Color32) -> Color32 {
    let lineal = |v: u8| (v as f32 / 255.0).powf(2.2);
    let l = 0.2126 * lineal(f.r()) + 0.7152 * lineal(f.g()) + 0.0722 * lineal(f.b());
    if l > 0.18 { c(0x241A27) } else { Color32::WHITE }
}

pub fn normal(t: f32) -> FontId {
    FontId::new(t, FontFamily::Proportional)
}
pub fn fuerte(t: f32) -> FontId {
    FontId::new(t, FontFamily::Name("fuerte".into()))
}

/// Ubuntu guarda la preferencia clara u oscura en gsettings.
fn prefiere_oscuro() -> bool {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("dark"))
}

pub fn instalar(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (n, d) in [
        ("inter", &include_bytes!("../../recursos/fuentes/Inter-Regular.otf")[..]),
        ("inter-fuerte", &include_bytes!("../../recursos/fuentes/Inter-SemiBold.otf")[..]),
    ] {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let base = f.families.entry(FontFamily::Proportional).or_default();
    base.insert(0, "inter".into());
    let mut negrita = base.clone();
    negrita.insert(0, "inter-fuerte".into());
    f.families.insert(FontFamily::Name("fuerte".into()), negrita);
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    f.families.get_mut(&FontFamily::Name("fuerte".into())).unwrap().insert(1, "phosphor".into());
    ctx.set_fonts(f);

    for (modo, t, mut v) in [(Theme::Light, &CLARO, Visuals::light()), (Theme::Dark, &OSCURO, Visuals::dark())] {
        v.panel_fill = t.fondo;
        v.window_fill = t.tarjeta;
        v.extreme_bg_color = t.tarjeta;
        v.faint_bg_color = t.panel;
        v.window_stroke = Stroke::new(1.0, t.linea);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.selection.bg_fill = t.acento.gamma_multiply(0.3);
        v.selection.stroke = Stroke::new(1.0, t.tinta);
        v.hyperlink_color = t.acento;
        let w = &mut v.widgets;
        for (x, fondo, tinta) in [
            (&mut w.noninteractive, t.tarjeta, t.tinta),
            (&mut w.inactive, t.sobre, t.tinta),
            (&mut w.hovered, t.linea, t.tinta),
            (&mut w.active, t.linea, t.tinta),
            (&mut w.open, t.sobre, t.tinta),
        ] {
            x.bg_fill = fondo;
            x.weak_bg_fill = fondo;
            x.bg_stroke = Stroke::NONE;
            x.fg_stroke = Stroke::new(1.0, tinta);
            x.corner_radius = CornerRadius::same(6);
            x.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, t.linea);
        ctx.style_mut_of(modo, |s| {
            s.visuals = v;
            s.spacing.button_padding = vec2(12.0, 7.0);
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.interact_size.y = 30.0;
            s.text_styles = [
                (TextStyle::Small, normal(12.0)),
                (TextStyle::Body, normal(14.0)),
                (TextStyle::Button, normal(14.0)),
                (TextStyle::Heading, fuerte(22.0)),
                (TextStyle::Monospace, FontId::monospace(12.5)),
            ]
            .into();
        });
    }
    ctx.set_theme(if prefiere_oscuro() { Theme::Dark } else { Theme::Light });
}
