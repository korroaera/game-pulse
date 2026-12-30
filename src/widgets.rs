//! Dessin des composants : cartes, jauges néon, courbes lumineuses, processus, boutons.

use std::collections::VecDeque;

use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::sensors::{ProcInfo, format_ram};
use crate::theme::{Theme, lerp, load_color, temp_color, with_alpha};

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn text_width(painter: &Painter, text: &str, font: &FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// Texte « gras » : dessiné deux fois, décalé d'un demi-pixel.
pub fn bold(
    painter: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> Rect {
    painter.text(pos, anchor, text, font.clone(), color);
    painter.text(pos + vec2(0.7, 0.0), anchor, text, font, color)
}

/// Texte avec espacement entre les lettres. Renvoie la largeur dessinée.
pub fn draw_spaced(
    painter: &Painter,
    left_center: Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
    spacing: f32,
    strong: bool,
) -> f32 {
    let mut x = left_center.x;
    for ch in text.chars() {
        let s = ch.to_string();
        let rect = painter.text(
            pos2(x, left_center.y),
            Align2::LEFT_CENTER,
            &s,
            font.clone(),
            color,
        );
        if strong {
            painter.text(
                pos2(x + 0.8, left_center.y),
                Align2::LEFT_CENTER,
                &s,
                font.clone(),
                color,
            );
        }
        x += rect.width() + spacing;
    }
    x - left_center.x
}

/// Points d'un arc de cercle. Les angles sont en degrés, mesurés dans le sens
/// des aiguilles d'une montre depuis la droite (écran : l'axe y descend).
pub fn arc_points(
    center: Pos2,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
    segments: usize,
) -> Vec<Pos2> {
    let segments = segments.max(1);
    (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let angle = (start_deg + sweep_deg * t).to_radians();
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

/// Contour d'un rectangle aux coins arrondis (dans le sens des aiguilles d'une montre).
pub fn rounded_rect_points(rect: Rect, radius: f32, per_corner: usize) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let mut points = Vec::new();
    points.extend(arc_points(
        pos2(rect.min.x + r, rect.min.y + r),
        r,
        180.0,
        90.0,
        per_corner,
    ));
    points.extend(arc_points(
        pos2(rect.max.x - r, rect.min.y + r),
        r,
        270.0,
        90.0,
        per_corner,
    ));
    points.extend(arc_points(
        pos2(rect.max.x - r, rect.max.y - r),
        r,
        0.0,
        90.0,
        per_corner,
    ));
    points.extend(arc_points(
        pos2(rect.min.x + r, rect.max.y - r),
        r,
        90.0,
        90.0,
        per_corner,
    ));
    points
}

/// Fond arrondi avec un léger dégradé vertical.
pub fn gradient_background(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    let outline = rounded_rect_points(rect, radius, 10);
    let height = rect.height().max(1.0);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), lerp(top, bottom, 0.5));
    for point in &outline {
        mesh.colored_vertex(*point, lerp(top, bottom, (point.y - rect.min.y) / height));
    }
    let count = outline.len() as u32;
    for i in 0..count {
        let a = 1 + i;
        let b = 1 + (i + 1) % count;
        mesh.add_triangle(0, a, b);
    }
    painter.add(Shape::mesh(mesh));
}

pub fn draw_card(painter: &Painter, rect: Rect, theme: &Theme, radius: f32) {
    painter.rect_filled(rect, radius, theme.card);
    painter.rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
}

pub struct Gauge<'a> {
    pub title: &'a str,
    pub unit: &'a str,
    /// Vraie valeur affichée en chiffres (`None` = indisponible).
    pub value: Option<f32>,
    /// Valeur animée, utilisée pour l'arc.
    pub shown: f32,
    pub maximum: f32,
    pub subtitle: &'a str,
    pub is_temperature: bool,
}

/// Centre, rayon, épaisseur du trait et côté du carré de la jauge dans sa carte.
pub fn gauge_geometry(rect: Rect) -> (Pos2, f32, f32, f32) {
    let top = 26.0;
    let bottom = 24.0;
    let side = (rect.width() - 12.0)
        .min(rect.height() - top - bottom)
        .max(40.0);
    let pen = side * 0.085;
    let margin = pen / 2.0 + 9.0;
    let center = pos2(rect.center().x, rect.min.y + top + side / 2.0);
    (center, side / 2.0 - margin, pen, side)
}

pub fn gauge_color(gauge: &Gauge, theme: &Theme) -> Color32 {
    match gauge.value {
        None => theme.dim,
        Some(_) if gauge.is_temperature => temp_color(gauge.shown, theme),
        Some(_) => load_color(gauge.shown / gauge.maximum.max(1.0) * 100.0, theme),
    }
}

/// Jauge circulaire à lueur. La couleur suit la charge.
pub fn draw_gauge(painter: &Painter, rect: Rect, theme: &Theme, gauge: &Gauge) {
    let (center, radius, pen, side) = gauge_geometry(rect);
    const START: f32 = 135.0;
    const SWEEP: f32 = 270.0;

    painter.text(
        pos2(rect.center().x, rect.min.y + 14.0),
        Align2::CENTER_CENTER,
        gauge.title,
        font(12.0),
        theme.dim,
    );
    painter.text(
        pos2(rect.center().x + 0.7, rect.min.y + 14.0),
        Align2::CENTER_CENTER,
        gauge.title,
        font(12.0),
        theme.dim,
    );

    let track = arc_points(center, radius, START, SWEEP, 72);
    painter.add(Shape::line(track.clone(), Stroke::new(pen, theme.track)));
    painter.circle_filled(track[0], pen / 2.0, theme.track);
    painter.circle_filled(track[track.len() - 1], pen / 2.0, theme.track);

    let color = gauge_color(gauge, theme);
    let fraction = if gauge.maximum > 0.0 {
        (gauge.shown / gauge.maximum).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if gauge.value.is_some() && fraction > 0.005 {
        let points = arc_points(center, radius, START, SWEEP * fraction, 72);
        for (extra, alpha) in [(pen * 1.9, 28u8), (pen * 1.35, 55u8)] {
            painter.add(Shape::line(
                points.clone(),
                Stroke::new(extra, with_alpha(color, alpha)),
            ));
        }
        painter.add(Shape::line(points.clone(), Stroke::new(pen, color)));
        painter.circle_filled(points[0], pen / 2.0, color);
        painter.circle_filled(points[points.len() - 1], pen / 2.0, color);
    }

    match gauge.value {
        None => {
            bold(
                painter,
                pos2(center.x, center.y),
                Align2::CENTER_CENTER,
                "N/A",
                font(side * 0.17),
                theme.dim,
            );
        }
        Some(value) => {
            bold(
                painter,
                pos2(center.x, center.y - side * 0.05),
                Align2::CENTER_CENTER,
                &format!("{}", value.round() as i32),
                font(side * 0.25),
                theme.text,
            );
            bold(
                painter,
                pos2(center.x, center.y + side * 0.17),
                Align2::CENTER_CENTER,
                gauge.unit,
                font(side * 0.095),
                color,
            );
        }
    }

    painter.text(
        pos2(rect.center().x, rect.max.y - 14.0),
        Align2::CENTER_CENTER,
        gauge.subtitle,
        font(11.0),
        theme.dim,
    );
}

pub struct GraphSeries<'a> {
    pub label: &'a str,
    pub color: Color32,
    pub values: &'a VecDeque<f32>,
}

/// Zone de tracé d'une courbe dans son rectangle.
pub fn graph_plot_rect(rect: Rect) -> Rect {
    Rect::from_min_max(
        pos2(rect.min.x + 36.0, rect.min.y + 30.0),
        pos2(
            (rect.max.x - 10.0).max(rect.min.x + 60.0),
            (rect.max.y - 8.0).max(rect.min.y + 60.0),
        ),
    )
}

/// Points d'une courbe : la mesure la plus récente est à droite.
pub fn graph_points(values: &VecDeque<f32>, plot: Rect, capacity: usize) -> Vec<Pos2> {
    let step = plot.width() / (capacity.max(2) - 1) as f32;
    let count = values.len();
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = plot.max.x - (count - 1 - i) as f32 * step;
            let y = plot.max.y - plot.height() * v.clamp(0.0, 100.0) / 100.0;
            pos2(x, y)
        })
        .collect()
}

/// Courbes en direct avec lueur et dégradé sous la ligne.
pub fn draw_graph(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    series: &[GraphSeries],
    capacity: usize,
) {
    let plot = graph_plot_rect(rect);
    for step in [0, 25, 50, 75, 100] {
        let y = plot.max.y - plot.height() * step as f32 / 100.0;
        let alpha = if step == 0 || step == 100 { 200 } else { 110 };
        painter.line_segment(
            [pos2(plot.min.x, y), pos2(plot.max.x, y)],
            Stroke::new(1.0, with_alpha(theme.border, alpha)),
        );
        painter.text(
            pos2(plot.min.x - 8.0, y),
            Align2::RIGHT_CENTER,
            step.to_string(),
            font(10.0),
            theme.dim,
        );
    }

    for item in series {
        if item.values.len() < 2 {
            continue;
        }
        let points = graph_points(item.values, plot, capacity);
        let mut mesh = Mesh::default();
        for (i, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, with_alpha(item.color, 60));
            mesh.colored_vertex(pos2(point.x, plot.max.y), with_alpha(item.color, 0));
            if i > 0 {
                let a = (2 * (i - 1)) as u32;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 3, a + 2);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(
            points.clone(),
            Stroke::new(7.0, with_alpha(item.color, 40)),
        ));
        painter.add(Shape::line(points, Stroke::new(2.2, item.color)));
    }

    let mut x = plot.min.x;
    for item in series {
        let last = item.values.back().copied().unwrap_or(0.0);
        painter.circle_filled(pos2(x + 5.0, rect.min.y + 14.0), 5.0, item.color);
        let label = format!("{} {}%", item.label, last.round() as i32);
        let rect_text = bold(
            painter,
            pos2(x + 16.0, rect.min.y + 14.0),
            Align2::LEFT_CENTER,
            &label,
            font(12.0),
            theme.text,
        );
        x = rect_text.max.x + 28.0;
    }
}

pub const PROCESS_ROW: f32 = 30.0;

/// Combien de lignes de processus tiennent dans cette hauteur.
pub fn process_rows_that_fit(height: f32) -> usize {
    (height / PROCESS_ROW).floor().max(0.0) as usize
}

/// Les processus les plus gourmands, avec une barre derrière chaque ligne.
pub fn draw_process_list(painter: &Painter, rect: Rect, theme: &Theme, rows: &[ProcInfo]) {
    let fit = process_rows_that_fit(rect.height());
    let shown = &rows[..rows.len().min(fit)];
    let top_cpu = shown.iter().map(|r| r.cpu_pct).fold(0.0_f32, f32::max);
    for (index, row) in shown.iter().enumerate() {
        let y = rect.min.y + index as f32 * PROCESS_ROW;
        let line = Rect::from_min_size(pos2(rect.min.x, y), vec2(rect.width(), PROCESS_ROW));
        if top_cpu > 0.5 {
            let width = (rect.width() * (row.cpu_pct / top_cpu).clamp(0.0, 1.0)).max(6.0);
            painter.rect_filled(
                Rect::from_min_size(pos2(rect.min.x, y + 2.0), vec2(width, PROCESS_ROW - 4.0)),
                9.0,
                with_alpha(theme.accent, 38),
            );
        }
        let right_text = format!("{:.1} %   {}", row.cpu_pct, format_ram(row.ram_mb));
        let right = painter.text(
            pos2(line.max.x - 10.0, line.center().y),
            Align2::RIGHT_CENTER,
            &right_text,
            font(12.0),
            theme.dim,
        );
        let mut name = row.label();
        let name_font = font(13.0);
        let max_width = (right.min.x - line.min.x - 26.0).max(20.0);
        while name.chars().count() > 3 && text_width(painter, &name, &name_font) > max_width {
            name.pop();
            if text_width(painter, &format!("{}…", name), &name_font) <= max_width {
                name.push('…');
                break;
            }
        }
        bold(
            painter,
            pos2(line.min.x + 10.0, line.center().y),
            Align2::LEFT_CENTER,
            &name,
            name_font,
            theme.text,
        );
    }
}

/// Petite carte : un titre gris et une valeur.
pub fn draw_chip(painter: &Painter, rect: Rect, theme: &Theme, title: &str, value: &str) {
    draw_card(painter, rect, theme, 14.0);
    painter.text(
        pos2(rect.min.x + 14.0, rect.min.y + 16.0),
        Align2::LEFT_CENTER,
        title,
        font(11.0),
        theme.dim,
    );
    bold(
        painter,
        pos2(rect.min.x + 14.0, rect.max.y - 18.0),
        Align2::LEFT_CENTER,
        value,
        font(17.0),
        theme.text,
    );
}

pub struct Pill<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub tooltip: &'a str,
    pub checked: bool,
    /// Rouge quand il est activé (bouton REC).
    pub danger: bool,
    /// Petit disque avant le texte (bouton REC).
    pub dot: bool,
}

pub fn pill_width(painter: &Painter, pill: &Pill) -> f32 {
    let dot = if pill.dot { 16.0 } else { 0.0 };
    text_width(painter, pill.label, &font(13.0)) + dot + 30.0
}

/// Bouton arrondi. Renvoie la réponse pour savoir s'il a été cliqué.
pub fn pill_button(ui: &Ui, rect: Rect, theme: &Theme, pill: &Pill) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(pill.id), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let outline = if pill.checked {
        if pill.danger {
            theme.high
        } else {
            theme.accent2
        }
    } else if hovered {
        theme.accent
    } else {
        theme.border
    };
    let fill = if pill.checked {
        with_alpha(outline, 40)
    } else if hovered {
        with_alpha(theme.accent, 36)
    } else {
        Color32::TRANSPARENT
    };
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, outline),
        StrokeKind::Inside,
    );
    let text_color = if pill.checked { outline } else { theme.text };
    let mut x = rect.center().x;
    if pill.dot {
        let text_w = text_width(painter, pill.label, &font(13.0));
        let total = text_w + 16.0;
        let left = rect.center().x - total / 2.0;
        let dot_color = if pill.checked { theme.high } else { theme.dim };
        painter.circle_filled(pos2(left + 5.0, rect.center().y), 5.0, dot_color);
        x = left + 16.0 + text_w / 2.0;
    }
    bold(
        painter,
        pos2(x, rect.center().y),
        Align2::CENTER_CENTER,
        pill.label,
        font(13.0),
        text_color,
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if pill.tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(pill.tooltip)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WinIcon {
    Minimize,
    Close,
}

/// Bouton rond de la barre de titre (réduire / fermer).
pub fn icon_button(ui: &Ui, rect: Rect, theme: &Theme, id: &str, icon: WinIcon) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    if hovered {
        let fill = if icon == WinIcon::Close {
            theme.high
        } else {
            with_alpha(theme.accent, 36)
        };
        painter.circle_filled(rect.center(), rect.width() / 2.0, fill);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let color = if hovered && icon == WinIcon::Close {
        Color32::WHITE
    } else {
        theme.text
    };
    let stroke = Stroke::new(1.8, color);
    let c = rect.center();
    match icon {
        WinIcon::Minimize => {
            painter.line_segment([c + vec2(-5.0, 3.0), c + vec2(5.0, 3.0)], stroke);
        }
        WinIcon::Close => {
            painter.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], stroke);
            painter.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], stroke);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_du_bas_gauche_vers_le_bas_droite() {
        let center = pos2(100.0, 100.0);
        let points = arc_points(center, 50.0, 135.0, 270.0, 72);
        assert_eq!(points.len(), 73);
        let first = points[0];
        let last = points[72];
        assert!(
            first.x < center.x && first.y > center.y,
            "début en bas à gauche"
        );
        assert!(
            last.x > center.x && last.y > center.y,
            "fin en bas à droite"
        );
        let top = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 50.0).abs() < 0.5, "l'arc passe par le haut");
        for p in &points {
            let d = ((p.x - center.x).powi(2) + (p.y - center.y).powi(2)).sqrt();
            assert!((d - 50.0).abs() < 0.01);
        }
    }

    #[test]
    fn arc_partiel() {
        let points = arc_points(pos2(0.0, 0.0), 10.0, 135.0, 135.0, 10);
        let last = points[10];
        assert!(last.y < -9.9, "à mi-course, la jauge est tout en haut");
    }

    #[test]
    fn geometrie_de_la_jauge_dans_sa_carte() {
        for (w, h) in [
            (180.0, 200.0),
            (140.0, 150.0),
            (300.0, 190.0),
            (150.0, 400.0),
        ] {
            let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(w, h));
            let (center, radius, pen, side) = gauge_geometry(rect);
            assert!(radius > 0.0 && pen > 0.0 && side >= 40.0);
            let outer = radius + pen * 0.95;
            assert!(
                center.x - outer >= rect.min.x - 0.5,
                "{w}x{h} dépasse à gauche"
            );
            assert!(
                center.x + outer <= rect.max.x + 0.5,
                "{w}x{h} dépasse à droite"
            );
            assert!(
                center.y + outer <= rect.max.y + 8.0,
                "{w}x{h} dépasse en bas"
            );
        }
    }

    #[test]
    fn couleur_de_la_jauge() {
        let theme = crate::theme::get("cyber");
        let mut gauge = Gauge {
            title: "CPU",
            unit: "%",
            value: Some(100.0),
            shown: 100.0,
            maximum: 100.0,
            subtitle: "",
            is_temperature: false,
        };
        assert_eq!(gauge_color(&gauge, theme), theme.high);
        gauge.shown = 10.0;
        assert_eq!(gauge_color(&gauge, theme), theme.low);
        gauge.value = None;
        assert_eq!(gauge_color(&gauge, theme), theme.dim);
        gauge.value = Some(95.0);
        gauge.shown = 95.0;
        gauge.is_temperature = true;
        assert_eq!(gauge_color(&gauge, theme), theme.high);
    }

    #[test]
    fn points_de_la_courbe() {
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let values: VecDeque<f32> = [0.0, 50.0, 100.0].into_iter().collect();
        let points = graph_points(&values, plot, 11);
        assert_eq!(points.len(), 3);
        assert_eq!(points[2].x, 100.0, "la mesure récente est à droite");
        assert_eq!(points[2].y, 0.0);
        assert_eq!(points[0].y, 50.0);
        assert!((points[1].y - 25.0).abs() < 0.001);
        assert!(points[0].x < points[1].x && points[1].x < points[2].x);
        let big: VecDeque<f32> = [250.0, -10.0].into_iter().collect();
        let clamped = graph_points(&big, plot, 11);
        assert_eq!(clamped[0].y, 0.0);
        assert_eq!(clamped[1].y, 50.0);
    }

    #[test]
    fn zone_de_la_courbe() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0));
        let plot = graph_plot_rect(rect);
        assert!(rect.contains_rect(plot));
        let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0));
        assert!(graph_plot_rect(tiny).width() > 0.0);
    }

    #[test]
    fn lignes_de_processus_visibles() {
        assert_eq!(process_rows_that_fit(0.0), 0);
        assert_eq!(process_rows_that_fit(29.0), 0);
        assert_eq!(process_rows_that_fit(30.0), 1);
        assert_eq!(process_rows_that_fit(185.0), 6);
        assert_eq!(process_rows_that_fit(-5.0), 0);
    }

    #[test]
    fn contour_arrondi_ferme_et_dans_le_rectangle() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        let outline = rounded_rect_points(rect, 24.0, 10);
        assert_eq!(outline.len(), 4 * 11);
        for p in &outline {
            assert!(rect.expand(0.01).contains(*p));
        }
        let huge = rounded_rect_points(rect, 500.0, 4);
        for p in &huge {
            assert!(rect.expand(0.01).contains(*p));
        }
    }
}
