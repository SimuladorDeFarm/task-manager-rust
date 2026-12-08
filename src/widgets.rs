//! Widgets dibujados a mano: fondo con degradado, checkbox redondo animado,
//! iconos vectoriales y botones con degradado.

use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{
    self, Color32, FontId, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    Ui, Vec2, emath::easing, epaint::PathShape, epaint::PathStroke, pos2, vec2,
};

use crate::theme::{self, Palette, mix};

// ---------------------------------------------------------------------------
// Primitivas con degradado

/// Rellena un polígono convexo (en abanico desde su centro) con color por vértice.
fn gradient_fill(painter: &Painter, points: &[Pos2], color_at: impl Fn(Pos2) -> Color32) {
    if points.len() < 3 {
        return;
    }
    let center = points.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / points.len() as f32;
    let center = center.to_pos2();
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color_at(center));
    for p in points {
        mesh.colored_vertex(*p, color_at(*p));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// Borde antialiasado de 1px con el mismo degradado (suaviza el borde del mesh).
fn gradient_edge(
    painter: &Painter,
    points: Vec<Pos2>,
    color_at: impl Fn(Pos2) -> Color32 + Send + Sync + 'static,
) {
    painter.add(PathShape::closed_line(
        points,
        PathStroke::new_uv(1.0, move |_, p| color_at(p)),
    ));
}

fn circle_points(center: Pos2, r: f32, n: usize) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

fn pill_points(rect: Rect) -> Vec<Pos2> {
    let r = rect.height() / 2.0;
    let (lc, rc) = (pos2(rect.left() + r, rect.center().y), pos2(rect.right() - r, rect.center().y));
    let mut pts = Vec::new();
    for i in 0..=16 {
        let a = -FRAC_PI_2 + i as f32 / 16.0 * std::f32::consts::PI;
        pts.push(rc + vec2(a.cos(), a.sin()) * r);
    }
    for i in 0..=16 {
        let a = FRAC_PI_2 + i as f32 / 16.0 * std::f32::consts::PI;
        pts.push(lc + vec2(a.cos(), a.sin()) * r);
    }
    pts
}

/// Degradado horizontal de `a` a `b` dentro de `rect`.
fn horizontal(rect: Rect, a: Color32, b: Color32) -> impl Fn(Pos2) -> Color32 + Send + Sync + Copy {
    move |p: Pos2| mix(a, b, (p.x - rect.left()) / rect.width().max(1.0))
}

/// Degradado diagonal (arriba-izquierda → abajo-derecha).
fn diagonal(rect: Rect, a: Color32, b: Color32) -> impl Fn(Pos2) -> Color32 + Send + Sync + Copy {
    move |p: Pos2| {
        let t = ((p.x - rect.left()) + (p.y - rect.top())) / (rect.width() + rect.height()).max(1.0);
        mix(a, b, t)
    }
}

pub fn gradient_circle(painter: &Painter, center: Pos2, r: f32, a: Color32, b: Color32) {
    let pts = circle_points(center, r, 48);
    let f = diagonal(Rect::from_center_size(center, Vec2::splat(r * 2.0)), a, b);
    gradient_fill(painter, &pts, f);
    gradient_edge(painter, pts, f);
}

pub fn gradient_pill(painter: &Painter, rect: Rect, a: Color32, b: Color32) {
    let pts = pill_points(rect);
    let f = horizontal(rect, a, b);
    gradient_fill(painter, &pts, f);
    gradient_edge(painter, pts, f);
}

/// Mancha de luz difusa (degradado radial hacia transparente).
fn radial_glow(painter: &Painter, center: Pos2, r: f32, color: Color32) {
    const N: usize = 64;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    let mid = color.gamma_multiply(0.45);
    for i in 0..N {
        let a = i as f32 / N as f32 * TAU;
        let d = vec2(a.cos(), a.sin());
        mesh.colored_vertex(center + d * r * 0.5, mid);
        mesh.colored_vertex(center + d * r, Color32::TRANSPARENT);
    }
    let n = N as u32;
    for i in 0..n {
        let (m0, o0) = (1 + 2 * i, 2 + 2 * i);
        let (m1, o1) = (1 + 2 * ((i + 1) % n), 2 + 2 * ((i + 1) % n));
        mesh.add_triangle(0, m0, m1);
        mesh.add_triangle(m0, o0, o1);
        mesh.add_triangle(m0, o1, m1);
    }
    painter.add(Shape::mesh(mesh));
}

/// Fondo de la ventana: degradado vertical + dos manchas de luz morada/rosa.
pub fn paint_background(painter: &Painter, rect: Rect, p: &Palette) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), p.bg_top);
    mesh.colored_vertex(rect.right_top(), p.bg_top);
    mesh.colored_vertex(rect.right_bottom(), p.bg_bottom);
    mesh.colored_vertex(rect.left_bottom(), p.bg_bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));

    let s = rect.width().max(rect.height());
    radial_glow(painter, rect.right_top() + vec2(-s * 0.08, s * 0.05), s * 0.55, p.glow_a);
    radial_glow(painter, rect.left_bottom() + vec2(s * 0.05, -s * 0.02), s * 0.5, p.glow_b);
}

// ---------------------------------------------------------------------------
// Checkbox redondo

/// Checkbox circular: al marcarse se rellena con el degradado, hace un pequeño
/// «pop» y dibuja el check trazo a trazo.
pub fn check_circle(ui: &mut Ui, id: Id, checked: bool, p: &Palette) -> Response {
    let size = Vec2::splat(24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let ctx = ui.ctx();
    let t = ctx.animate_bool_with_time(id.with("chk"), checked, 0.28);
    let h = ctx.animate_bool_with_time(id.with("chk_h"), resp.hovered(), 0.12);
    let painter = ui.painter();
    let c = rect.center();
    let r = 10.0;

    // Anillo (pendiente).
    let ring = mix(p.faint, p.accent, h * 0.8);
    painter.circle_stroke(c, r - 0.5, Stroke::new(1.8, ring.gamma_multiply(1.0 - t)));
    if h > 0.0 && t < 1.0 {
        painter.circle_filled(c, r - 2.0, p.accent.gamma_multiply(0.12 * h * (1.0 - t)));
    }

    // Relleno con rebote.
    if t > 0.0 {
        let scale = easing::back_out(t).max(0.0);
        let a = p.accent.gamma_multiply(t.min(1.0));
        let b = p.accent2.gamma_multiply(t.min(1.0));
        gradient_circle(painter, c, r * scale, a, b);

        // Check: dos trazos que se dibujan en secuencia.
        let pts = [c + vec2(-4.6, 0.2), c + vec2(-1.4, 3.6), c + vec2(4.8, -3.6)];
        let draw = ((t - 0.25) / 0.75).clamp(0.0, 1.0);
        let stroke = Stroke::new(2.2, Color32::WHITE.gamma_multiply(draw.min(1.0)));
        let first = (draw / 0.4).min(1.0);
        painter.line_segment([pts[0], pts[0] + (pts[1] - pts[0]) * first], stroke);
        if draw > 0.4 {
            let second = ((draw - 0.4) / 0.6).min(1.0);
            painter.line_segment([pts[1], pts[1] + (pts[2] - pts[1]) * second], stroke);
        }
    }
    resp
}

// ---------------------------------------------------------------------------
// Iconos

#[derive(Clone, Copy)]
pub enum Icon {
    Plus,
    Close,
    Pencil,
    Sun,
    Moon,
    Chevron { open: f32 },
}

pub fn paint_icon(painter: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let s = size / 2.0;
    let st = Stroke::new((size / 9.0).clamp(1.4, 2.4), color);
    let p = |x: f32, y: f32| center + vec2(x, y) * s;
    match icon {
        Icon::Plus => {
            painter.line_segment([p(-0.7, 0.0), p(0.7, 0.0)], st);
            painter.line_segment([p(0.0, -0.7), p(0.0, 0.7)], st);
        }
        Icon::Close => {
            painter.line_segment([p(-0.55, -0.55), p(0.55, 0.55)], st);
            painter.line_segment([p(0.55, -0.55), p(-0.55, 0.55)], st);
        }
        Icon::Pencil => {
            // Cuerpo como rectángulo girado 45° + punta.
            let body = vec![p(-0.38, 0.62), p(0.52, -0.28), p(0.28, -0.52), p(-0.62, 0.38)];
            painter.add(PathShape::closed_line(body, st));
            painter.line_segment([p(-0.62, 0.38), p(-0.75, 0.75)], st);
            painter.line_segment([p(-0.75, 0.75), p(-0.38, 0.62)], st);
            painter.line_segment([p(0.32, -0.08), p(0.08, -0.32)], st);
        }
        Icon::Sun => {
            let st = Stroke::new(st.width * 0.8, color);
            painter.circle_stroke(center, s * 0.3, st);
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let d = vec2(a.cos(), a.sin());
                painter.line_segment([center + d * s * 0.56, center + d * s * 0.88], st);
            }
        }
        Icon::Moon => {
            // Media luna: arco del círculo exterior fuera del interior + arco interior.
            let (oc, or) = (center, s * 0.72);
            let (ic, ir) = (center + vec2(0.36, -0.3) * s, s * 0.6);
            let mut pts: Vec<Pos2> = circle_points(oc, or, 96)
                .into_iter()
                .filter(|q| q.distance(ic) >= ir)
                .collect();
            // Ordenar el arco exterior empezando tras el hueco.
            if let Some(gap) = (0..pts.len()).find(|&i| {
                pts[i].distance(pts[(i + 1) % pts.len()]) > or * 0.2
            }) {
                pts.rotate_left(gap + 1);
            }
            let mut inner: Vec<Pos2> = circle_points(ic, ir, 96)
                .into_iter()
                .filter(|q| q.distance(oc) <= or)
                .collect();
            if let Some(gap) = (0..inner.len()).find(|&i| {
                inner[i].distance(inner[(i + 1) % inner.len()]) > ir * 0.2
            }) {
                inner.rotate_left(gap + 1);
            }
            inner.reverse();
            pts.extend(inner);
            painter.add(PathShape::closed_line(pts, st));
        }
        Icon::Chevron { open } => {
            // Rota de «>» (cerrado) a «v» (abierto).
            let a = open * FRAC_PI_2;
            let rot = |v: Vec2| vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
            let pts = [vec2(-0.25, -0.5), vec2(0.25, 0.0), vec2(-0.25, 0.5)]
                .map(|v| center + rot(v) * s);
            painter.add(PathShape::line(pts.to_vec(), st));
        }
    }
}

/// Botón-icono redondo. `alpha` permite ocultarlo (p. ej. hasta pasar el mouse por la tarjeta).
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, alpha: f32, p: &Palette, danger: bool) -> Response {
    let size = Vec2::splat(28.0);
    let sense = if alpha > 0.05 { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if alpha <= 0.01 {
        return resp;
    }
    let resp = resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("ib"), resp.hovered(), 0.12);
    let painter = ui.painter();
    if h > 0.0 {
        painter.circle_filled(rect.center(), 13.0, p.hover_bg.gamma_multiply(h * alpha * 2.0));
    }
    let hover_color = if danger { p.danger } else { p.accent };
    let color = mix(p.dim, hover_color, h).gamma_multiply(alpha);
    paint_icon(painter, icon, rect.center(), 14.0, color);
    resp
}

/// Botón redondo de 40px con fondo de tarjeta (p. ej. el cambio de tema).
pub fn round_button(ui: &mut Ui, icon: Icon, tip: &str, p: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    let resp = resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("rb"), resp.hovered(), 0.15);
    let painter = ui.painter();
    let c = rect.center();
    painter.circle_filled(c + vec2(0.0, 3.0), 18.0, p.shadow.gamma_multiply(0.6));
    painter.circle_filled(c, 18.0, mix(p.card, p.card_hover, h));
    painter.circle_stroke(c, 18.0, Stroke::new(1.2, p.accent.gamma_multiply(0.15 + 0.5 * h)));
    paint_icon(painter, icon, c, 20.0, mix(p.dim, p.accent, h));
    resp
}

/// Botón redondo grande con degradado (el «+» de la cabecera). El icono gira al pasar el mouse.
pub fn fab(ui: &mut Ui, tip: &str, p: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
    let resp = resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    let ctx = ui.ctx();
    let h = ctx.animate_bool_with_time(resp.id.with("fab"), resp.hovered(), 0.18);
    let pressed = ctx.animate_bool_with_time(resp.id.with("fab_p"), resp.is_pointer_button_down_on(), 0.08);
    let painter = ui.painter();
    let c = rect.center();
    let r = 21.0 * (1.0 + 0.05 * h - 0.06 * pressed);
    painter.circle_filled(c + vec2(0.0, 4.0), r, p.accent2.gamma_multiply(0.25 + 0.15 * h));
    gradient_circle(painter, c, r, mix(p.accent, Color32::WHITE, 0.1 * h), p.accent2);
    // «+» que gira 90° con el hover.
    let a = h * FRAC_PI_2;
    let st = Stroke::new(2.6, Color32::WHITE);
    for v in [vec2(9.0, 0.0), vec2(0.0, 9.0)] {
        let v = vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
        painter.line_segment([c - v, c + v], st);
    }
    resp
}

/// Botón tipo píldora con degradado rosa → morado.
pub fn pill_button(ui: &mut Ui, text: &str, p: &Palette) -> Response {
    let font = FontId::new(15.0, theme::semibold());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = vec2(galley.size().x + 44.0, 42.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let ctx = ui.ctx();
    let h = ctx.animate_bool_with_time(resp.id.with("pill"), resp.hovered(), 0.15);
    let pressed = ctx.animate_bool_with_time(resp.id.with("pill_p"), resp.is_pointer_button_down_on(), 0.08);
    let painter = ui.painter();
    let lift = 2.0 * h - 1.5 * pressed;
    let body = rect.translate(vec2(0.0, -lift)).shrink(1.5 * pressed);
    gradient_pill(painter, body.translate(vec2(0.0, 5.0)), p.accent2.gamma_multiply(0.2 + 0.15 * h), p.accent2.gamma_multiply(0.2 + 0.15 * h));
    gradient_pill(painter, body, mix(p.accent, Color32::WHITE, 0.12 * h), mix(p.accent2, Color32::WHITE, 0.08 * h));
    painter.galley(body.center() - galley.size() / 2.0, galley, Color32::WHITE);
    resp
}

/// Barra de progreso redondeada con relleno degradado.
pub fn progress_bar(ui: &mut Ui, fraction: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, p.faint.gamma_multiply(0.35));
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let w = (rect.width() * f).max(rect.height());
        let fill = Rect::from_min_size(rect.min, vec2(w, rect.height()));
        gradient_pill(painter, fill, p.accent, mix(p.accent, p.accent2, f));
    }
}
