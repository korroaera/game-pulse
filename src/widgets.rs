//! Dessin des composants : cartes, jauges néon, courbes lumineuses, processus, boutons,
//! vignettes des vues et aperçus des thèmes.

use std::collections::VecDeque;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::display::{FpsMode, SizePreset};
use crate::layouts::{self, LayoutInfo};
use crate::sensors::{ProcInfo, format_bitrate, format_ram};
use crate::theme::{Theme, lerp, load_color, luminance, temp_color, with_alpha};

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn text_width(painter: &Painter, text: &str, font: &FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
}

/// Police réduite si besoin pour que le texte tienne dans `max_width`.
pub fn fit_font(painter: &Painter, text: &str, size: f32, max_width: f32, min_size: f32) -> FontId {
    let width = text_width(painter, text, &font(size));
    if width <= max_width || width <= 0.0 {
        font(size)
    } else {
        font((size * max_width / width).max(min_size))
    }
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

/// Largeur (en points) du bord adouci des formes dessinées en maillage : sans lui, les bords et
/// les coins arrondis ont des marches d'escalier visibles (« pixelisés »).
pub const EDGE_FEATHER: f32 = 1.0;

/// Maillage d'un rectangle arrondi avec un léger dégradé vertical et un bord adouci.
///
/// Le sommet 0 est le centre. Ensuite, deux sommets par point du contour : le point lui-même
/// (opaque) et le même point repoussé de `EDGE_FEATHER` vers l'extérieur (transparent).
pub fn gradient_mesh(rect: Rect, radius: f32, top: Color32, bottom: Color32) -> Mesh {
    let outline = rounded_rect_points(rect, radius, 10);
    let count = outline.len();
    let height = rect.height().max(1.0);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), lerp(top, bottom, 0.5));
    for i in 0..count {
        let previous = outline[(i + count - 1) % count];
        let current = outline[i];
        let next = outline[(i + 1) % count];
        let before = (current - previous).normalized();
        let after = (next - current).normalized();
        // Le contour tourne dans le sens des aiguilles d'une montre à l'écran : la normale
        // sortante d'une direction (dx, dy) est (dy, -dx).
        let normal = vec2(before.y + after.y, -(before.x + after.x)).normalized();
        let color = lerp(top, bottom, (current.y - rect.min.y) / height);
        mesh.colored_vertex(current, color);
        mesh.colored_vertex(current + normal * EDGE_FEATHER, Color32::TRANSPARENT);
    }
    for i in 0..count {
        let j = (i + 1) % count;
        let (inner_i, outer_i) = (1 + 2 * i as u32, 2 + 2 * i as u32);
        let (inner_j, outer_j) = (1 + 2 * j as u32, 2 + 2 * j as u32);
        mesh.add_triangle(0, inner_i, inner_j);
        mesh.add_triangle(inner_i, outer_i, outer_j);
        mesh.add_triangle(inner_i, outer_j, inner_j);
    }
    mesh
}

/// Fond arrondi avec un léger dégradé vertical et des bords lisses.
pub fn gradient_background(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    painter.add(Shape::mesh(gradient_mesh(rect, radius, top, bottom)));
}
pub fn draw_card(painter: &Painter, rect: Rect, theme: &Theme, radius: f32) {
    // Léger dégradé vertical : un peu plus clair en haut sur les thèmes sombres,
    // un peu plus marqué en bas sur les thèmes clairs. Le bord est adouci (pas d'escaliers).
    let (top, bottom) = if luminance(theme.card) > 0.5 {
        (theme.card, lerp(theme.card, theme.border, 0.22))
    } else {
        (lerp(theme.card, Color32::WHITE, 0.05), theme.card)
    };
    painter.add(Shape::mesh(gradient_mesh(rect, radius, top, bottom)));
    painter.rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
}

/// Plus grand rectangle de ce rapport largeur / hauteur qui tient dans `container`, centré.
pub fn fit_rect(container: Rect, aspect: f32) -> Rect {
    let aspect = aspect.max(0.01);
    let (w, h) = if container.width() / container.height().max(1.0) > aspect {
        (container.height() * aspect, container.height())
    } else {
        (container.width(), container.width() / aspect)
    };
    Rect::from_center_size(container.center(), vec2(w.max(0.0), h.max(0.0)))
}

// ----- jauges -----

pub struct Gauge<'a> {
    pub title: &'a str,
    pub unit: &'a str,
    /// Vraie valeur affichée en chiffres (`None` = indisponible).
    pub value: Option<f32>,
    /// Valeur animée, utilisée pour l'arc.
    pub shown: f32,
    pub maximum: f32,
    pub subtitle: &'a str,
    /// Nom du composant (« GTX 1070 »...), affiché en haut à droite s'il y a la place.
    pub name: &'a str,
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
    (center, (side / 2.0 - margin).max(4.0), pen, side)
}

pub fn gauge_color(gauge: &Gauge, theme: &Theme) -> Color32 {
    match gauge.value {
        None => theme.dim,
        Some(_) if gauge.is_temperature => temp_color(gauge.shown, theme),
        Some(_) => load_color(gauge.shown / gauge.maximum.max(1.0) * 100.0, theme),
    }
}

/// Écrit le nom du composant en haut à droite de la carte, à condition qu'il y ait la place
/// à côté du titre (le texte est réduit au besoin, sinon il n'est pas affiché).
fn draw_component_name(painter: &Painter, rect: Rect, theme: &Theme, title: &str, name: &str) {
    if name.is_empty() {
        return;
    }
    let title_width = painter
        .layout_no_wrap(title.to_string(), font(12.0), theme.dim)
        .size()
        .x;
    // Place libre entre le bord de la carte et le titre (centré).
    let room = (rect.width() - title_width) / 2.0 - 20.0;
    // Le nom entier d'abord ; si la carte est trop étroite, seulement son premier mot
    // (« DDR3 1600 MHz » devient « DDR3 »).
    let first_word = name.split_whitespace().next().unwrap_or(name);
    let mut candidates = vec![name];
    if first_word.chars().count() > 2 {
        candidates.push(first_word);
    }
    for candidate in candidates {
        for size in [11.0, 10.0, 9.0, 8.0] {
            let width = painter
                .layout_no_wrap(candidate.to_string(), font(size), theme.dim)
                .size()
                .x;
            if width <= room {
                painter.text(
                    pos2(rect.max.x - 12.0, rect.min.y + 14.0),
                    Align2::RIGHT_CENTER,
                    candidate,
                    font(size),
                    theme.dim,
                );
                return;
            }
        }
    }
}
/// Jauge circulaire à lueur. La couleur suit la charge.
pub fn draw_gauge(painter: &Painter, rect: Rect, theme: &Theme, gauge: &Gauge) {
    draw_component_name(painter, rect, theme, gauge.title, gauge.name);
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

    let track = arc_points(center, radius, START, SWEEP, 64);
    painter.add(Shape::line(track.clone(), Stroke::new(pen, theme.track)));
    painter.circle_filled(track[0], pen / 2.0, theme.track);
    painter.circle_filled(track[track.len() - 1], pen / 2.0, theme.track);

    // Petites graduations (tous les 10 %) à l'intérieur de l'arc, comme un cadran.
    let tick_outer = radius - pen / 2.0 - 4.0;
    let tick_len = (side * 0.035).clamp(3.0, 6.0);
    if tick_outer - tick_len * 1.5 > 22.0 {
        for i in 0..=10 {
            let angle = (START + SWEEP * i as f32 / 10.0).to_radians();
            let direction = vec2(angle.cos(), angle.sin());
            let major = i % 5 == 0;
            let length = if major { tick_len * 1.5 } else { tick_len };
            painter.line_segment(
                [
                    center + direction * tick_outer,
                    center + direction * (tick_outer - length),
                ],
                Stroke::new(
                    if major { 1.6 } else { 1.0 },
                    with_alpha(theme.dim, if major { 170 } else { 90 }),
                ),
            );
        }
    }

    let color = gauge_color(gauge, theme);
    let fraction = if gauge.maximum > 0.0 {
        (gauge.shown / gauge.maximum).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if gauge.value.is_some() && fraction > 0.005 {
        let points = arc_points(center, radius, START, SWEEP * fraction, 64);
        painter.add(Shape::line(points.clone(), Stroke::new(pen, color)));
        painter.circle_filled(points[0], pen / 2.0, color);
        painter.circle_filled(points[points.len() - 1], pen / 2.0, color);
        // Petit point au bout de l'arc : on voit tout de suite où en est la valeur.
        painter.circle_filled(
            points[points.len() - 1],
            pen * 0.2,
            with_alpha(theme.text, 235),
        );
    }

    match gauge.value {
        None => {
            bold(
                painter,
                center,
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
            painter.text(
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

// ----- courbes -----

pub struct GraphSeries<'a> {
    pub label: &'a str,
    /// Valeur actuelle, déjà mise en forme (ex. « 48.0 Kbit/s »).
    pub value_text: String,
    pub color: Color32,
    pub values: &'a VecDeque<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// 0 à 100 %.
    Percent,
    /// Débit réseau : l'échelle est en octets par seconde, affichée en bits.
    Bitrate,
}

pub struct GraphView<'a> {
    /// Heure de chaque mesure (secondes depuis 1970).
    pub times: &'a VecDeque<f64>,
    /// Heure actuelle : les courbes glissent vers la gauche en continu.
    pub now: f64,
    /// Durée affichée, en secondes.
    pub span: f64,
    /// Valeur en haut du graphique.
    pub y_max: f32,
    pub axis: Axis,
    /// Petit texte en haut à droite.
    pub caption: &'a str,
}

/// Zone de tracé d'une courbe dans son rectangle.
pub fn graph_plot_rect(rect: Rect, axis: Axis) -> Rect {
    let left = match axis {
        Axis::Percent => 36.0,
        Axis::Bitrate => 76.0,
    };
    Rect::from_min_max(
        pos2(rect.min.x + left, rect.min.y + 32.0),
        pos2(
            (rect.max.x - 10.0).max(rect.min.x + left + 40.0),
            (rect.max.y - 10.0).max(rect.min.y + 80.0),
        ),
    )
}

/// Points d'une courbe selon l'heure de chaque mesure : la plus récente est à droite
/// et la ligne se prolonge jusqu'à « maintenant », ce qui fait glisser la courbe sans à-coup.
pub fn graph_points(
    times: &VecDeque<f64>,
    values: &VecDeque<f32>,
    plot: Rect,
    now: f64,
    span: f64,
    y_max: f32,
) -> Vec<Pos2> {
    let count = times.len().min(values.len());
    if count == 0 || span <= 0.0 {
        return Vec::new();
    }
    let y_max = y_max.max(1e-6);
    let mut points = Vec::with_capacity(count + 1);
    for i in 0..count {
        let age = (now - times[i]).max(0.0);
        let x = plot.max.x - (age / span) as f32 * plot.width();
        if x < plot.min.x - 24.0 {
            continue;
        }
        let y = plot.max.y - plot.height() * (values[i] / y_max).clamp(0.0, 1.0);
        points.push(pos2(x, y));
    }
    if let Some(last) = points.last().copied() {
        if last.x < plot.max.x {
            points.push(pos2(plot.max.x, last.y));
        }
    }
    points
}

/// Garde au plus `max` points (le dernier est toujours conservé).
pub fn decimate(points: &[Pos2], max: usize) -> Vec<Pos2> {
    let max = max.max(2);
    if points.len() <= max {
        return points.to_vec();
    }
    let stride = points.len().div_ceil(max);
    let mut out: Vec<Pos2> = points.iter().step_by(stride).copied().collect();
    if let (Some(last), Some(kept)) = (points.last(), out.last()) {
        if kept != last {
            out.push(*last);
        }
    }
    out
}

/// Nombre maximal de points tracés par courbe. L'historique n'en contient qu'environ 480 :
/// on les trace tous. Garder « un point sur deux » selon la largeur faisait sauter la courbe,
/// car à chaque nouvelle mesure le choix des points changeait (les pics apparaissaient et disparaissaient).
pub const MAX_DRAWN_POINTS: usize = 1200;

/// Points réellement tracés : tous, sauf si il y en a une quantité démesurée.
pub fn drawn_points(raw: Vec<Pos2>) -> Vec<Pos2> {
    if raw.len() <= MAX_DRAWN_POINTS {
        raw
    } else {
        decimate(&raw, MAX_DRAWN_POINTS)
    }
}

fn axis_label(axis: Axis, fraction: f32, y_max: f32) -> String {
    match axis {
        Axis::Percent => format!("{}", (fraction * 100.0).round() as i32),
        Axis::Bitrate => {
            if fraction <= 0.0 {
                "0".to_string()
            } else {
                format_bitrate((y_max * fraction) as f64)
            }
        }
    }
}

/// Courbes en direct avec lueur et dégradé sous la ligne.
pub fn draw_graph(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    view: &GraphView,
    series: &[GraphSeries],
) {
    let plot = graph_plot_rect(rect, view.axis);
    let label_fractions: &[f32] = match view.axis {
        Axis::Percent => &[0.0, 0.25, 0.5, 0.75, 1.0],
        Axis::Bitrate => &[0.0, 0.5, 1.0],
    };
    for step in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let y = plot.max.y - plot.height() * step;
        let alpha = if step == 0.0 || step == 1.0 { 200 } else { 110 };
        painter.line_segment(
            [pos2(plot.min.x, y), pos2(plot.max.x, y)],
            Stroke::new(1.0, with_alpha(theme.border, alpha)),
        );
    }
    for fraction in label_fractions {
        let y = plot.max.y - plot.height() * fraction;
        painter.text(
            pos2(plot.min.x - 8.0, y),
            Align2::RIGHT_CENTER,
            axis_label(view.axis, *fraction, view.y_max),
            font(10.0),
            theme.dim,
        );
    }

    let clipped = painter.with_clip_rect(plot.expand(3.0));

    for item in series {
        let raw = graph_points(
            view.times,
            item.values,
            plot,
            view.now,
            view.span,
            view.y_max,
        );
        if raw.len() < 2 {
            continue;
        }
        let points = drawn_points(raw);
        let mut mesh = Mesh::default();
        for (i, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, with_alpha(item.color, 32));
            mesh.colored_vertex(pos2(point.x, plot.max.y), with_alpha(item.color, 0));
            if i > 0 {
                let a = (2 * (i - 1)) as u32;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 3, a + 2);
            }
        }
        clipped.add(Shape::mesh(mesh));
        clipped.add(Shape::line(points, Stroke::new(2.0, item.color)));
    }

    let caption_width = text_width(painter, view.caption, &font(11.0));
    let legend_limit = rect.max.x - 12.0 - caption_width - 16.0;
    let mut x = plot.min.x;
    for item in series {
        let label = if item.value_text.is_empty() {
            item.label.to_string()
        } else {
            format!("{} {}", item.label, item.value_text)
        };
        let width = text_width(painter, &label, &font(12.0)) + 36.0;
        if x + width > legend_limit + 36.0 && x > plot.min.x {
            break;
        }
        painter.circle_filled(pos2(x + 5.0, rect.min.y + 14.0), 5.0, item.color);
        painter.text(
            pos2(x + 16.0, rect.min.y + 14.0),
            Align2::LEFT_CENTER,
            &label,
            font(12.0),
            theme.text,
        );
        x += width;
    }
    painter.text(
        pos2(rect.max.x - 12.0, rect.min.y + 14.0),
        Align2::RIGHT_CENTER,
        view.caption,
        font(11.0),
        theme.dim,
    );
}

// ----- processus -----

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
        // Le nom est coupé avec « … » s'il est trop long.
        let max_width = (right.min.x - line.min.x - 26.0).max(20.0);
        let mut job = LayoutJob::simple_singleline(row.label(), font(13.0), theme.text);
        job.wrap = TextWrapping::truncate_at_width(max_width);
        let galley = painter.layout_job(job);
        let pos = pos2(line.min.x + 10.0, line.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, theme.text);
    }
}

// ----- indicateurs -----

/// Petite carte : un titre gris et une valeur. Le texte rétrécit si la carte est étroite.
pub fn draw_chip(painter: &Painter, rect: Rect, theme: &Theme, title: &str, value: &str) {
    draw_card(painter, rect, theme, 14.0);
    if rect.width() >= 100.0 {
        // Petite barre de couleur à gauche : rappelle la couleur du thème.
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.min.x + 5.0, rect.center().y - rect.height() * 0.22),
                vec2(3.0, rect.height() * 0.44),
            ),
            1.5,
            with_alpha(theme.accent, 170),
        );
    }
    let pad = if rect.width() < 100.0 { 9.0 } else { 14.0 };
    let inner = (rect.width() - 2.0 * pad).max(10.0);
    let title_font = fit_font(painter, title, 11.0, inner, 8.0);
    let value_font = fit_font(painter, value, 17.0, inner, 11.0);
    painter.text(
        pos2(rect.min.x + pad, rect.min.y + rect.height() * 0.30),
        Align2::LEFT_CENTER,
        title,
        title_font,
        theme.dim,
    );
    bold(
        painter,
        pos2(rect.min.x + pad, rect.min.y + rect.height() * 0.68),
        Align2::LEFT_CENTER,
        value,
        value_font,
        theme.text,
    );
}

// ----- boutons -----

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
    /// Les trois traits du menu.
    Menu,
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
        WinIcon::Menu => {
            for dy in [-5.0_f32, 0.0, 5.0] {
                painter.line_segment([c + vec2(-7.0, dy), c + vec2(7.0, dy)], stroke);
            }
        }
    }
    response
}

// ----- panneaux de choix : vignettes des vues, aperçus des thèmes -----

/// Fond du panneau de choix, avec une ombre.
pub fn draw_popup_panel(painter: &Painter, rect: Rect, theme: &Theme) {
    for (grow, alpha) in [(10.0_f32, 14u8), (6.0, 22), (3.0, 34)] {
        painter.rect_filled(
            rect.expand(grow),
            22.0 + grow,
            Color32::from_black_alpha(alpha),
        );
    }
    painter.rect_filled(rect, 20.0, theme.card);
    painter.rect_stroke(
        rect.shrink(0.75),
        20.0,
        Stroke::new(1.5, with_alpha(theme.accent, 150)),
        StrokeKind::Inside,
    );
}

/// Contour d'une case de choix : épais si c'est le choix actuel, discret sinon.
pub fn draw_cell_frame(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    selected: bool,
    hovered: bool,
) {
    if hovered {
        painter.rect_filled(rect.expand(3.0), 14.0, with_alpha(theme.accent, 30));
    }
    let (width, color) = if selected {
        (2.5, theme.accent)
    } else if hovered {
        (1.5, theme.accent2)
    } else {
        (1.0, theme.border)
    };
    painter.rect_stroke(rect, 11.0, Stroke::new(width, color), StrokeKind::Outside);
}

fn squiggle(rect: Rect, phase: f32, amplitude: f32, count: usize) -> Vec<Pos2> {
    (0..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            let y = rect.center().y + (t * 9.0 + phase).sin() * rect.height() * amplitude;
            pos2(rect.min.x + rect.width() * t, y)
        })
        .collect()
}

/// Petit schéma d'une vue : les mêmes cartes, au même endroit, en miniature.
pub fn draw_layout_thumbnail(painter: &Painter, rect: Rect, theme: &Theme, info: &LayoutInfo) {
    let window = fit_rect(rect, info.size.0 / info.size.1);
    let scale = window.width() / info.size.0;
    painter.rect_filled(window, 5.0, theme.bg);
    painter.rect_stroke(
        window,
        5.0,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );

    let real = Rect::from_min_size(Pos2::ZERO, vec2(info.size.0, info.size.1));
    let zones = layouts::regions(real, layouts::estimate_title_rows(info.size.0));
    let map = |r: Rect| {
        Rect::from_min_max(
            window.min + r.min.to_vec2() * scale,
            window.min + r.max.to_vec2() * scale,
        )
    };
    let title = map(zones.title);
    painter.line_segment(
        [
            pos2(title.min.x, title.min.y + 5.0 * scale + 2.0),
            pos2(title.min.x + 90.0 * scale, title.min.y + 5.0 * scale + 2.0),
        ],
        Stroke::new((3.0 * scale * 2.0).max(1.5), theme.accent),
    );
    let bar = map(zones.bar);
    painter.rect_filled(bar, 3.0, with_alpha(theme.card, 255));
    painter.rect_stroke(bar, 3.0, Stroke::new(0.5, theme.border), StrokeKind::Inside);

    let arrangement = layouts::arrange(info.key, zones.body);
    let card = |r: Rect| {
        let r = map(r);
        painter.rect_filled(r, 3.0, theme.card);
        painter.rect_stroke(r, 3.0, Stroke::new(0.5, theme.border), StrokeKind::Inside);
        r
    };
    for gauge in &arrangement.gauges {
        let r = card(*gauge);
        let radius = r.width().min(r.height()) * 0.28;
        let points = arc_points(r.center(), radius, 135.0, 270.0, 20);
        painter.add(Shape::line(points, Stroke::new(1.5, theme.track)));
        let value = arc_points(r.center(), radius, 135.0, 180.0, 14);
        painter.add(Shape::line(value, Stroke::new(1.5, theme.accent)));
    }
    if let Some(r) = arrangement.perf {
        let r = card(r);
        let inner = r.shrink2(vec2(r.width() * 0.08, r.height() * 0.2));
        painter.add(Shape::line(
            squiggle(inner, 0.0, 0.3, 24),
            Stroke::new(1.2, theme.cpu),
        ));
        painter.add(Shape::line(
            squiggle(inner, 2.0, 0.22, 24),
            Stroke::new(1.2, theme.gpu),
        ));
    }
    if let Some(r) = arrangement.net {
        let r = card(r);
        let inner = r.shrink2(vec2(r.width() * 0.08, r.height() * 0.2));
        painter.add(Shape::line(
            squiggle(inner, 1.0, 0.3, 24),
            Stroke::new(1.2, theme.accent),
        ));
        painter.add(Shape::line(
            squiggle(inner, 4.0, 0.15, 24),
            Stroke::new(1.2, theme.accent2),
        ));
    }
    if let Some(r) = arrangement.procs {
        let r = card(r);
        for i in 0..3 {
            let y = r.min.y + r.height() * (0.22 + 0.25 * i as f32);
            let width = r.width() * (0.8 - 0.2 * i as f32);
            let bar_rect = Rect::from_min_size(
                pos2(r.min.x + r.width() * 0.08, y),
                vec2(width, (r.height() * 0.1).max(1.0)),
            );
            painter.rect_filled(bar_rect, 2.0, with_alpha(theme.accent, 120));
        }
    }
    for chip in &arrangement.chips {
        card(*chip);
    }
}

/// Aperçu d'un thème avec ses propres couleurs : fond, jauge, pastilles et nom.
pub fn draw_theme_swatch(painter: &Painter, rect: Rect, preview: &Theme) {
    gradient_background(painter, rect, 10.0, preview.bg, preview.bg2);
    painter.rect_stroke(
        rect.shrink(0.5),
        10.0,
        Stroke::new(1.0, preview.border),
        StrokeKind::Inside,
    );
    let card = Rect::from_min_max(
        pos2(rect.min.x + 6.0, rect.min.y + 6.0),
        pos2(rect.max.x - 6.0, rect.max.y - 24.0),
    );
    painter.rect_filled(card, 7.0, preview.card);
    let radius = (card.height() * 0.32).max(6.0);
    let center = pos2(card.min.x + radius + 12.0, card.center().y + radius * 0.1);
    painter.add(Shape::line(
        arc_points(center, radius, 135.0, 270.0, 28),
        Stroke::new(4.0, preview.track),
    ));
    painter.add(Shape::line(
        arc_points(center, radius, 135.0, 190.0, 24),
        Stroke::new(4.0, preview.accent),
    ));
    let dots = [
        preview.accent,
        preview.accent2,
        preview.low,
        preview.mid,
        preview.high,
    ];
    let base_x = center.x + radius + 14.0;
    let step = ((card.max.x - base_x - 6.0) / dots.len() as f32).clamp(6.0, 14.0);
    for (i, color) in dots.iter().enumerate() {
        painter.circle_filled(
            pos2(
                base_x + step * (i as f32 + 0.5),
                card.min.y + card.height() * 0.3,
            ),
            step * 0.38,
            *color,
        );
    }
    let sample = [preview.cpu, preview.gpu, preview.ram];
    for (i, color) in sample.iter().enumerate() {
        let y = card.min.y + card.height() * (0.55 + 0.17 * i as f32);
        painter.line_segment(
            [
                pos2(base_x, y),
                pos2(
                    base_x + (card.max.x - base_x - 8.0) * (0.9 - 0.25 * i as f32),
                    y,
                ),
            ],
            Stroke::new(2.5, *color),
        );
    }
    painter.text(
        pos2(rect.center().x, rect.max.y - 11.0),
        Align2::CENTER_CENTER,
        preview.label,
        font(12.0),
        preview.text,
    );
}

/// Case d'une taille de fenêtre : une fenêtre en miniature, proportionnelle au zoom.
pub fn draw_size_cell(
    painter: &Painter,
    rect: Rect,
    theme: &Theme,
    preset: &SizePreset,
    max_zoom: f32,
) {
    draw_card(painter, rect, theme, 11.0);
    let area = Rect::from_min_max(
        pos2(rect.min.x + 10.0, rect.min.y + 8.0),
        pos2(rect.max.x - 10.0, rect.max.y - 30.0),
    );
    let ratio = (preset.zoom / max_zoom).clamp(0.2, 1.0);
    let window = Rect::from_center_size(
        area.center(),
        vec2(area.width() * ratio, area.height() * ratio),
    );
    painter.rect_filled(window, 4.0, with_alpha(theme.accent, 60));
    painter.rect_stroke(
        window,
        4.0,
        Stroke::new(1.5, theme.accent),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.center().x, rect.max.y - 18.0),
        Align2::CENTER_CENTER,
        preset.label,
        font(12.0),
        theme.text,
    );
    painter.text(
        pos2(rect.center().x, rect.max.y - 6.0),
        Align2::CENTER_CENTER,
        format!("{} %", (preset.zoom * 100.0).round() as i32),
        font(10.0),
        theme.dim,
    );
}

/// Case d'une vitesse d'actualisation : le nombre d'images par seconde en grand.
pub fn draw_fps_cell(painter: &Painter, rect: Rect, theme: &Theme, mode: &FpsMode) {
    draw_card(painter, rect, theme, 11.0);
    bold(
        painter,
        pos2(rect.min.x + 14.0, rect.center().y - 7.0),
        Align2::LEFT_CENTER,
        &mode.fps.to_string(),
        font(22.0),
        theme.accent,
    );
    painter.text(
        pos2(rect.min.x + 14.0 + 40.0, rect.center().y - 7.0),
        Align2::LEFT_CENTER,
        "images/s",
        font(11.0),
        theme.dim,
    );
    painter.text(
        pos2(rect.min.x + 14.0, rect.max.y - 14.0),
        Align2::LEFT_CENTER,
        format!("{} · {}", mode.label, mode.hint),
        font(11.0),
        theme.text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fond_arrondi_aux_bords_adoucis() {
        let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(310.0, 220.0));
        let top = Color32::from_rgb(10, 20, 30);
        let bottom = Color32::from_rgb(40, 50, 60);
        let mesh = gradient_mesh(rect, 24.0, top, bottom);
        // Un centre, puis deux sommets par point du contour.
        assert_eq!((mesh.vertices.len() - 1) % 2, 0);
        assert!(mesh.vertices.len() > 40);
        // Tous les triangles pointent vers des sommets qui existent.
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(
            mesh.indices
                .iter()
                .all(|i| (*i as usize) < mesh.vertices.len())
        );
        for pair in mesh.vertices[1..].chunks(2) {
            let (inner, outer) = (&pair[0], &pair[1]);
            // Le point du contour est opaque et reste dans le rectangle.
            assert_eq!(inner.color.a(), 255);
            assert!(rect.expand(0.01).contains(inner.pos), "{:?}", inner.pos);
            // Le bord adouci est transparent et à `EDGE_FEATHER` vers l'extérieur.
            assert_eq!(outer.color, Color32::TRANSPARENT);
            let shift = (outer.pos - inner.pos).length();
            assert!((shift - EDGE_FEATHER).abs() < 0.01, "décalage {shift}");
            // Le bord adouci est toujours du côté extérieur : plus loin du centre que le contour.
            let center = rect.center();
            assert!(
                (outer.pos - center).length() > (inner.pos - center).length(),
                "bord adouci vers l'intérieur en {:?}",
                inner.pos
            );
        }
        // Le dégradé va bien du haut vers le bas.
        let first = mesh.vertices[1].color;
        let last_inner = mesh
            .vertices
            .iter()
            .skip(1)
            .step_by(2)
            .max_by(|a, b| a.pos.y.total_cmp(&b.pos.y))
            .unwrap()
            .color;
        assert!(last_inner.b() > first.b());
        // Pas de valeur absurde, même pour un rectangle minuscule.
        let tiny = gradient_mesh(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)),
            24.0,
            top,
            bottom,
        );
        assert!(
            tiny.vertices
                .iter()
                .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite())
        );
    }

    #[test]
    fn la_courbe_ne_perd_aucun_point() {
        // L'historique complet (480 mesures, ou un peu plus) est tracé en entier, quelle que soit la largeur.
        for count in [100usize, 480, 481, 900, MAX_DRAWN_POINTS] {
            let raw: Vec<Pos2> = (0..count).map(|i| pos2(i as f32, (i % 7) as f32)).collect();
            assert_eq!(drawn_points(raw.clone()), raw, "{count} points");
        }
        // Quand une mesure arrive et que la plus ancienne sort, les points restent les memes (rien ne saute).
        let before: Vec<Pos2> = (0..481).map(|i| pos2(i as f32, (i % 5) as f32)).collect();
        let after: Vec<Pos2> = (1..482).map(|i| pos2(i as f32, (i % 5) as f32)).collect();
        assert_eq!(
            drawn_points(before.clone())[1..],
            drawn_points(after.clone())[..480]
        );
        // Au-delà de la limite, on réduit quand même.
        let huge: Vec<Pos2> = (0..5000).map(|i| pos2(i as f32, 0.0)).collect();
        assert!(drawn_points(huge).len() <= MAX_DRAWN_POINTS + 1);
    }

    fn deque_f32(values: &[f32]) -> VecDeque<f32> {
        values.iter().copied().collect()
    }

    fn deque_f64(values: &[f64]) -> VecDeque<f64> {
        values.iter().copied().collect()
    }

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
    fn geometrie_de_la_jauge_dans_sa_carte() {
        for (w, h) in [
            (180.0, 200.0),
            (140.0, 150.0),
            (118.0, 135.0),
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

    /// Les textes dessinés par `draw` (pour vérifier ce qui apparaît vraiment dans une carte).
    fn drawn_texts(draw: impl Fn(&Painter)) -> Vec<String> {
        fn collect(shape: &Shape, out: &mut Vec<String>) {
            match shape {
                Shape::Text(text) => out.push(text.galley.text().to_string()),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let ctx = eframe::egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| draw(ui.painter()));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        texts
    }

    fn gauge_with_name(name: &str) -> Gauge<'_> {
        Gauge {
            title: "CPU",
            unit: "%",
            value: Some(50.0),
            shown: 50.0,
            maximum: 100.0,
            subtitle: "",
            name,
            is_temperature: false,
        }
    }

    #[test]
    fn nom_du_composant_selon_la_place() {
        let theme = crate::theme::get("cyber");
        let wide = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 260.0));
        let narrow = Rect::from_min_size(Pos2::ZERO, vec2(118.0, 135.0));
        let shown = |rect: Rect, name: &str| {
            drawn_texts(|p| draw_gauge(p, rect, theme, &gauge_with_name(name)))
        };
        let texts = shown(wide, "i7-4790K");
        assert!(texts.iter().any(|t| t == "i7-4790K"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "CPU"), "le titre reste affiché");
        // Carte étroite : pas de place pour le nom entier, ni pour son premier mot « NVIDIA » :
        // rien n'est dessiné (et rien ne déborde sur le titre).
        let texts = shown(narrow, "NVIDIA GeForce GTX 1070 Ti");
        assert!(!texts.iter().any(|t| t.contains("1070")), "{texts:?}");
        assert!(texts.iter().any(|t| t == "CPU"));
        // Pas de nom : rien d'ajouté.
        let count_with = shown(wide, "i7-4790K").len();
        let count_without = shown(wide, "").len();
        assert_eq!(count_with, count_without + 1);
    }

    #[test]
    fn noms_visibles_dans_chaque_vue() {
        let theme = crate::theme::get("cyber");
        for info in layouts::LAYOUTS.iter() {
            let real = Rect::from_min_size(Pos2::ZERO, vec2(info.size.0, info.size.1));
            let zones = layouts::regions(real, layouts::estimate_title_rows(info.size.0));
            let arrangement = layouts::arrange(info.key, zones.body);
            let mut report = Vec::new();
            for (index, name) in ["i7-4790K", "GTX 1070", "DDR3 1600 MHz"].iter().enumerate() {
                let Some(rect) = arrangement.gauges.get(index) else {
                    continue;
                };
                let texts = drawn_texts(|p| draw_gauge(p, *rect, theme, &gauge_with_name(name)));
                report.push(format!(
                    "{} (carte {:.0} pt) : {}",
                    name,
                    rect.width(),
                    if texts.iter().any(|t| t == name) {
                        "oui"
                    } else {
                        "non"
                    }
                ));
            }
            eprintln!("vue {:<10} {}", info.key, report.join(" | "));
        }
    }

    #[test]
    fn tous_les_themes_se_dessinent() {
        use crate::theme::THEMES;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(260.0, 240.0));
        let chip = Rect::from_min_size(Pos2::ZERO, vec2(140.0, 58.0));
        for theme in THEMES.iter() {
            let texts = drawn_texts(|p| {
                draw_card(p, rect, theme, 22.0);
                draw_gauge(p, rect, theme, &gauge_with_name("i7-4790K"));
                draw_chip(p, chip, theme, "FRÉQ. CPU", "4.48 GHz");
                draw_theme_swatch(p, rect, theme);
            });
            for expected in ["CPU", "i7-4790K", "FRÉQ. CPU", "4.48 GHz", theme.label] {
                assert!(
                    texts.iter().any(|t| t == expected),
                    "thème {} : « {expected} » absent",
                    theme.key
                );
            }
        }
    }

    #[test]
    fn noms_toujours_affiches_dans_chaque_vue() {
        let theme = crate::theme::get("cyber");
        let cases = [
            (0, "i7-4790K", "i7-4790K"),
            (1, "GTX 1070", "GTX 1070"),
            (2, "DDR3 1600 MHz", "DDR3"),
            (1, "RX 6700 XT", "RX 6700 XT"),
            (1, "Arc A770", "Arc A770"),
            (1, "UHD Graphics 630", "UHD"),
        ];
        for info in layouts::LAYOUTS.iter() {
            let real = Rect::from_min_size(Pos2::ZERO, vec2(info.size.0, info.size.1));
            let zones = layouts::regions(real, layouts::estimate_title_rows(info.size.0));
            let arrangement = layouts::arrange(info.key, zones.body);
            for (index, name, short) in cases {
                let rect = arrangement.gauges[index];
                let texts = drawn_texts(|p| draw_gauge(p, rect, theme, &gauge_with_name(name)));
                assert!(
                    texts.iter().any(|t| t == name || t == short),
                    "vue {} : « {name} » absent d'une carte de {:.0} pt",
                    info.key,
                    rect.width()
                );
            }
        }
    }

    #[test]
    fn premier_mot_trop_court_non_affiche() {
        let theme = crate::theme::get("cyber");
        let narrow = Rect::from_min_size(Pos2::ZERO, vec2(118.0, 135.0));
        let texts = drawn_texts(|p| draw_gauge(p, narrow, theme, &gauge_with_name("RX 6700 XT")));
        assert!(!texts.iter().any(|t| t == "RX"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "CPU"));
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
            name: "",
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
    fn points_de_la_courbe_selon_l_heure() {
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let times = deque_f64(&[0.0, 1.0, 2.0]);
        let values = deque_f32(&[0.0, 50.0, 100.0]);
        let points = graph_points(&times, &values, plot, 2.0, 10.0, 100.0);
        assert_eq!(points.len(), 3);
        assert_eq!(points[2].x, 100.0, "la mesure récente est à droite");
        assert_eq!(points[1].x, 90.0);
        assert_eq!(points[0].x, 80.0);
        assert_eq!(points[2].y, 0.0);
        assert_eq!(points[0].y, 50.0);
        assert!((points[1].y - 25.0).abs() < 0.001);
    }

    #[test]
    fn la_courbe_glisse_avec_le_temps() {
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let times = deque_f64(&[0.0, 1.0, 2.0]);
        let values = deque_f32(&[10.0, 20.0, 30.0]);
        let later = graph_points(&times, &values, plot, 3.0, 10.0, 100.0);
        // Une seconde plus tard : tout a glissé de 10 pixels vers la gauche,
        // et la ligne se prolonge jusqu'au bord droit.
        assert_eq!(later.len(), 4);
        assert_eq!(later[2].x, 90.0);
        assert_eq!(later[3].x, 100.0);
        assert_eq!(later[3].y, later[2].y);
    }

    #[test]
    fn mesures_trop_anciennes_ignorees() {
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let times = deque_f64(&[0.0, 99.0, 100.0]);
        let values = deque_f32(&[10.0, 20.0, 30.0]);
        let points = graph_points(&times, &values, plot, 100.0, 10.0, 100.0);
        assert_eq!(points.len(), 2);
        assert!(points.iter().all(|p| p.x >= plot.min.x - 24.0));
    }

    #[test]
    fn courbe_vide_ou_echelle_invalide() {
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let empty: VecDeque<f64> = VecDeque::new();
        let none: VecDeque<f32> = VecDeque::new();
        assert!(graph_points(&empty, &none, plot, 1.0, 10.0, 100.0).is_empty());
        let times = deque_f64(&[1.0]);
        let values = deque_f32(&[5.0]);
        assert!(graph_points(&times, &values, plot, 1.0, 0.0, 100.0).is_empty());
        let zero_scale = graph_points(&times, &values, plot, 1.0, 10.0, 0.0);
        assert_eq!(
            zero_scale[0].y, 0.0,
            "échelle nulle : valeur plafonnée en haut"
        );
        let big = deque_f32(&[250.0]);
        assert_eq!(graph_points(&times, &big, plot, 1.0, 10.0, 100.0)[0].y, 0.0);
    }

    #[test]
    fn reduction_du_nombre_de_points() {
        let points: Vec<Pos2> = (0..1000).map(|i| pos2(i as f32, 0.0)).collect();
        let few = decimate(&points, 100);
        assert!(few.len() <= 101);
        assert_eq!(few.first(), points.first());
        assert_eq!(few.last(), points.last());
        assert_eq!(decimate(&points[..50], 100).len(), 50);
        assert_eq!(decimate(&[], 10).len(), 0);
    }

    #[test]
    fn zone_de_la_courbe() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0));
        for axis in [Axis::Percent, Axis::Bitrate] {
            let plot = graph_plot_rect(rect, axis);
            assert!(rect.contains_rect(plot));
            assert!(plot.width() > 0.0 && plot.height() > 0.0);
        }
        assert!(
            graph_plot_rect(rect, Axis::Bitrate).min.x > graph_plot_rect(rect, Axis::Percent).min.x
        );
        let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0));
        assert!(graph_plot_rect(tiny, Axis::Percent).width() > 0.0);
    }

    #[test]
    fn etiquettes_des_axes() {
        assert_eq!(axis_label(Axis::Percent, 0.5, 100.0), "50");
        assert_eq!(axis_label(Axis::Percent, 1.0, 100.0), "100");
        assert_eq!(axis_label(Axis::Bitrate, 0.0, 12_500.0), "0");
        assert_eq!(axis_label(Axis::Bitrate, 1.0, 12_500.0), "100.0 Kbit/s");
        assert_eq!(axis_label(Axis::Bitrate, 0.5, 12_500.0), "50.0 Kbit/s");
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

    #[test]
    fn rectangle_a_la_bonne_forme() {
        let container = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        let wide = fit_rect(container, 4.0);
        assert!((wide.width() / wide.height() - 4.0).abs() < 0.01);
        assert!(container.contains_rect(wide));
        let tall = fit_rect(container, 0.5);
        assert!((tall.width() / tall.height() - 0.5).abs() < 0.01);
        assert!(container.contains_rect(tall));
        assert_eq!(tall.center(), container.center());
        let degenerate = fit_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0)), 1.0);
        assert!(degenerate.width() >= 0.0 && degenerate.height() >= 0.0);
    }
}
