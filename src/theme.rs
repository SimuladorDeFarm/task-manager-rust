//! Temas oscuro y claro (morado + rosa) y fuentes.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Theme,
};

/// Colores de la interfaz. Se interpolan entre temas para animar el cambio.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub glow_a: Color32,
    pub glow_b: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub sub_card: Color32,
    pub input_bg: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    /// Degradado de acento: rosa → morado.
    pub accent: Color32,
    pub accent2: Color32,
    /// Fondo suave para hovers de iconos.
    pub hover_bg: Color32,
    pub shadow: Color32,
    pub danger: Color32,
}

pub const DARK: Palette = Palette {
    bg_top: Color32::from_rgb(44, 37, 56),
    bg_bottom: Color32::from_rgb(25, 21, 34),
    glow_a: Color32::from_rgba_premultiplied(52, 25, 67, 89),
    glow_b: Color32::from_rgba_premultiplied(59, 30, 43, 64),
    card: Color32::from_rgb(64, 57, 79),
    card_hover: Color32::from_rgb(74, 66, 92),
    sub_card: Color32::from_rgb(52, 46, 65),
    input_bg: Color32::from_rgb(56, 49, 70),
    text: Color32::from_rgb(246, 241, 251),
    dim: Color32::from_rgb(170, 160, 190),
    faint: Color32::from_rgb(112, 101, 132),
    accent: Color32::from_rgb(240, 143, 180),
    accent2: Color32::from_rgb(160, 84, 196),
    hover_bg: Color32::from_rgba_premultiplied(20, 20, 20, 20),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 110),
    danger: Color32::from_rgb(245, 120, 130),
};

pub const LIGHT: Palette = Palette {
    bg_top: Color32::from_rgb(248, 244, 252),
    bg_bottom: Color32::from_rgb(233, 223, 243),
    glow_a: Color32::from_rgba_premultiplied(86, 63, 106, 115),
    glow_b: Color32::from_rgba_premultiplied(113, 77, 92, 115),
    card: Color32::from_rgb(255, 255, 255),
    card_hover: Color32::from_rgb(253, 249, 255),
    sub_card: Color32::from_rgb(246, 241, 251),
    input_bg: Color32::from_rgb(255, 255, 255),
    text: Color32::from_rgb(44, 36, 58),
    dim: Color32::from_rgb(128, 116, 148),
    faint: Color32::from_rgb(196, 185, 212),
    accent: Color32::from_rgb(228, 104, 158),
    accent2: Color32::from_rgb(140, 70, 186),
    hover_bg: Color32::from_rgba_premultiplied(7, 3, 10, 20),
    shadow: Color32::from_rgba_premultiplied(13, 5, 18, 46),
    danger: Color32::from_rgb(214, 70, 90),
};

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let (a, b) = (a.to_array(), b.to_array());
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(0), m(1), m(2), m(3))
}

/// Mezcla `a` hacia `b` (colores ya opacos o premultiplicados).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    lerp(a, b, t.clamp(0.0, 1.0))
}

impl Palette {
    /// Interpola entre oscuro (t = 0) y claro (t = 1).
    pub fn between(t: f32) -> Palette {
        let (d, l) = (DARK, LIGHT);
        let t = t.clamp(0.0, 1.0);
        Palette {
            bg_top: lerp(d.bg_top, l.bg_top, t),
            bg_bottom: lerp(d.bg_bottom, l.bg_bottom, t),
            glow_a: lerp(d.glow_a, l.glow_a, t),
            glow_b: lerp(d.glow_b, l.glow_b, t),
            card: lerp(d.card, l.card, t),
            card_hover: lerp(d.card_hover, l.card_hover, t),
            sub_card: lerp(d.sub_card, l.sub_card, t),
            input_bg: lerp(d.input_bg, l.input_bg, t),
            text: lerp(d.text, l.text, t),
            dim: lerp(d.dim, l.dim, t),
            faint: lerp(d.faint, l.faint, t),
            accent: lerp(d.accent, l.accent, t),
            accent2: lerp(d.accent2, l.accent2, t),
            hover_bg: lerp(d.hover_bg, l.hover_bg, t),
            shadow: lerp(d.shadow, l.shadow, t),
            danger: lerp(d.danger, l.danger, t),
        }
    }

    pub fn card_shadow(&self, lift: f32) -> Shadow {
        Shadow {
            offset: [0, (3.0 + 4.0 * lift) as i8],
            blur: (14.0 + 10.0 * lift) as u8,
            spread: 0,
            color: self.shadow,
        }
    }
}

/// Ajusta los widgets estándar de egui (campos de texto, scroll, selección) a la paleta.
pub fn apply_visuals(ctx: &egui::Context, p: &Palette, light: bool) {
    let theme = if light { Theme::Light } else { Theme::Dark };
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    let r = CornerRadius::same(10);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = p.card;
    v.extreme_bg_color = p.input_bg;
    v.text_edit_bg_color = Some(p.input_bg);
    v.faint_bg_color = p.sub_card;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.5, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    v.override_text_color = Some(p.text);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.faint.gamma_multiply(0.5));
    v.widgets.inactive.weak_bg_fill = p.sub_card;
    v.widgets.inactive.bg_fill = p.sub_card;
    v.widgets.hovered.weak_bg_fill = p.card_hover;
    v.widgets.hovered.bg_fill = p.card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
    v.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
    v.widgets.inactive.fg_stroke.color = p.dim;
    v.widgets.hovered.fg_stroke.color = p.text;
    v.widgets.active.fg_stroke.color = p.text;
    ctx.set_visuals_of(theme, v);
    ctx.set_theme(theme);
}

/// Familias de fuente propias. Siempre existen (con respaldo a la fuente por defecto).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Usa Inter (si está instalada en el sistema) como fuente principal.
pub fn setup_fonts(ctx: &egui::Context) {
    const DIR: &str = "/usr/share/fonts/opentype/inter";
    let mut fonts = FontDefinitions::default();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let mut load = |name: &str, file: &str| -> Option<String> {
        let bytes = std::fs::read(format!("{DIR}/{file}")).ok()?;
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
        Some(name.to_string())
    };
    let regular = load("inter", "Inter-Regular.otf");
    let semi = load("inter-semibold", "Inter-SemiBold.otf");
    let bold_f = load("inter-bold", "Inter-Bold.otf");

    let family = |first: Option<String>| -> Vec<String> {
        first.into_iter().chain(defaults.iter().cloned()).collect()
    };
    if let Some(r) = &regular {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, r.clone());
    }
    fonts.families.insert(semibold(), family(semi.or(regular.clone())));
    fonts.families.insert(bold(), family(bold_f.or(regular)));
    ctx.set_fonts(fonts);
}
