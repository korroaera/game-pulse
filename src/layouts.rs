//! Dispositions (façades) de la fenêtre. Chacune s'adapte à toutes les tailles :
//! les cartes sont calculées à partir de la zone disponible, jamais en pixels fixes.

use eframe::egui::{Rect, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub struct LayoutInfo {
    pub key: &'static str,
    pub label: &'static str,
    /// Taille de la fenêtre quand on choisit cette vue.
    pub size: (f32, f32),
    /// Taille minimale de la fenêtre.
    pub min_size: (f32, f32),
}

const fn info(
    key: &'static str,
    label: &'static str,
    size: (f32, f32),
    min_size: (f32, f32),
) -> LayoutInfo {
    LayoutInfo {
        key,
        label,
        size,
        min_size,
    }
}

pub static LAYOUTS: [LayoutInfo; 9] = [
    info("classic", "Classique", (1180.0, 780.0), (1000.0, 720.0)),
    info("compact", "Compact", (1160.0, 620.0), (900.0, 580.0)),
    info("cockpit", "Cockpit", (1220.0, 850.0), (1100.0, 800.0)),
    info("strip", "Bandeau", (1160.0, 380.0), (900.0, 350.0)),
    info("column", "Colonne", (560.0, 1040.0), (460.0, 860.0)),
    info("graphs", "Courbes", (1180.0, 780.0), (1000.0, 720.0)),
    info("xl", "Jauges XL", (1180.0, 540.0), (960.0, 480.0)),
    info("network", "Réseau", (1120.0, 720.0), (980.0, 660.0)),
    info("board", "Tableau", (1240.0, 790.0), (1080.0, 730.0)),
];

pub const DEFAULT_LAYOUT: &str = "classic";

pub const GAP: f32 = 12.0;
pub const CHIP_GAP: f32 = 10.0;
pub const CHIP_HEIGHT: f32 = 58.0;

pub const MARGIN_X: f32 = 22.0;
pub const MARGIN_Y: f32 = 16.0;
pub const TITLE_ROW: f32 = 44.0;
pub const TITLE_EXTRA_ROW: f32 = 38.0;
pub const BAR_HEIGHT: f32 = 62.0;

pub fn exists(key: &str) -> bool {
    LAYOUTS.iter().any(|l| l.key == key)
}

pub fn get(key: &str) -> &'static LayoutInfo {
    LAYOUTS.iter().find(|l| l.key == key).unwrap_or(&LAYOUTS[0])
}

pub fn next_layout(key: &str) -> &'static str {
    match LAYOUTS.iter().position(|l| l.key == key) {
        Some(index) => LAYOUTS[(index + 1) % LAYOUTS.len()].key,
        None => DEFAULT_LAYOUT,
    }
}

// ----- barre de titre : les boutons passent à la ligne quand la fenêtre est étroite -----

/// Répartition des boutons de la barre de titre.
#[derive(Clone, Debug, PartialEq)]
pub struct TitlePlan {
    /// `true` : logo, boutons et icônes tiennent sur une seule ligne.
    pub single_row: bool,
    /// Sinon : indices des boutons de chaque ligne supplémentaire.
    pub rows: Vec<Vec<usize>>,
}

impl TitlePlan {
    /// Nombre de lignes de la barre de titre (au moins 1).
    pub fn row_count(&self) -> usize {
        if self.single_row {
            1
        } else {
            1 + self.rows.len()
        }
    }
}

pub fn plan_title(
    button_widths: &[f32],
    logo_width: f32,
    icons_width: f32,
    available: f32,
    gap: f32,
) -> TitlePlan {
    let total: f32 =
        button_widths.iter().sum::<f32>() + gap * button_widths.len().saturating_sub(1) as f32;
    if logo_width + icons_width + total + gap * 2.0 <= available {
        return TitlePlan {
            single_row: true,
            rows: Vec::new(),
        };
    }
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut used = 0.0_f32;
    for (index, width) in button_widths.iter().enumerate() {
        let needed = if current.is_empty() {
            *width
        } else {
            used + gap + *width
        };
        if !current.is_empty() && needed > available {
            rows.push(std::mem::take(&mut current));
            used = 0.0;
        }
        used = if current.is_empty() {
            *width
        } else {
            used + gap + *width
        };
        current.push(index);
    }
    if !current.is_empty() {
        rows.push(current);
    }
    TitlePlan {
        single_row: false,
        rows,
    }
}

pub fn title_height(rows: usize) -> f32 {
    TITLE_ROW + TITLE_EXTRA_ROW * (rows.max(1) - 1) as f32
}

/// Estimation (avec des largeurs moyennes) du nombre de lignes de la barre de titre.
pub fn estimate_title_rows(window_width: f32) -> usize {
    let available = (window_width - 2.0 * MARGIN_X).max(100.0);
    plan_title(
        &[96.0, 72.0, 92.0, 108.0, 104.0, 78.0],
        338.0,
        80.0,
        available,
        8.0,
    )
    .row_count()
}

/// Les trois zones de la fenêtre.
#[derive(Clone, Copy, Debug)]
pub struct Regions {
    pub title: Rect,
    pub body: Rect,
    pub bar: Rect,
}

pub fn regions(window: Rect, title_rows: usize) -> Regions {
    let inner = window.shrink2(vec2(MARGIN_X, MARGIN_Y));
    let title = Rect::from_min_size(
        inner.min,
        vec2(inner.width().max(0.0), title_height(title_rows)),
    );
    let bar_top = (inner.max.y - BAR_HEIGHT).max(title.max.y);
    let bar = Rect::from_min_max(
        pos2(inner.min.x, bar_top),
        pos2(inner.max.x.max(inner.min.x), inner.max.y.max(bar_top)),
    );
    let body_top = title.max.y + GAP;
    let body_bottom = (bar.min.y - GAP).max(body_top);
    let body = Rect::from_min_max(
        pos2(inner.min.x, body_top),
        pos2(inner.max.x.max(inner.min.x), body_bottom),
    );
    Regions { title, body, bar }
}

/// Zone centrale d'une fenêtre de cette taille (avec une estimation de la barre de titre).
pub fn body_for_size(size: (f32, f32)) -> Rect {
    let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
    regions(window, estimate_title_rows(size.0)).body
}

// ----- découpage -----

/// Emplacement de chaque carte dans la zone centrale.
#[derive(Clone, Debug, Default)]
pub struct Arrangement {
    /// CPU, GPU, RAM, VRAM, température.
    pub gauges: Vec<Rect>,
    /// Courbes processeur / carte graphique / mémoire.
    pub perf: Option<Rect>,
    /// Courbe du réseau.
    pub net: Option<Rect>,
    pub procs: Option<Rect>,
    /// Vide si la vue n'affiche pas les indicateurs.
    pub chips: Vec<Rect>,
}

impl Arrangement {
    pub fn all_rects(&self) -> Vec<Rect> {
        let mut all = self.gauges.clone();
        all.extend(self.perf);
        all.extend(self.net);
        all.extend(self.procs);
        all.extend(self.chips.iter().copied());
        all
    }
}

fn clean(rect: Rect) -> Rect {
    Rect::from_min_size(
        rect.min,
        vec2(rect.width().max(0.0), rect.height().max(0.0)),
    )
}

/// Découpe horizontale proportionnelle aux poids.
pub fn split_h(area: Rect, weights: &[f32], gap: f32) -> Vec<Rect> {
    let count = weights.len().max(1) as f32;
    let total: f32 = weights.iter().sum::<f32>().max(0.0001);
    let usable = (area.width() - gap * (count - 1.0)).max(0.0);
    let mut x = area.min.x;
    let mut out = Vec::with_capacity(weights.len());
    for weight in weights {
        let width = usable * weight / total;
        out.push(clean(Rect::from_min_size(
            pos2(x, area.min.y),
            vec2(width, area.height()),
        )));
        x += width + gap;
    }
    out
}

/// Découpe verticale proportionnelle aux poids.
pub fn split_v(area: Rect, weights: &[f32], gap: f32) -> Vec<Rect> {
    let count = weights.len().max(1) as f32;
    let total: f32 = weights.iter().sum::<f32>().max(0.0001);
    let usable = (area.height() - gap * (count - 1.0)).max(0.0);
    let mut y = area.min.y;
    let mut out = Vec::with_capacity(weights.len());
    for weight in weights {
        let height = usable * weight / total;
        out.push(clean(Rect::from_min_size(
            pos2(area.min.x, y),
            vec2(area.width(), height),
        )));
        y += height + gap;
    }
    out
}

/// Grille régulière, remplie ligne par ligne.
pub fn grid(area: Rect, cols: usize, rows: usize, gap: f32) -> Vec<Rect> {
    let rows_rects = split_v(area, &vec![1.0; rows.max(1)], gap);
    let mut out = Vec::new();
    for row in rows_rects {
        out.extend(split_h(row, &vec![1.0; cols.max(1)], gap));
    }
    out
}

/// Les 8 indicateurs dans une grille de `cols` colonnes.
fn chip_cells(area: Rect, cols: usize) -> Vec<Rect> {
    let rows = 8usize.div_ceil(cols.max(1));
    grid(area, cols, rows, CHIP_GAP)
        .into_iter()
        .take(8)
        .collect()
}

/// Un bloc de la pile verticale (vue Colonne).
#[derive(Clone, Copy, Debug)]
pub struct StackItem {
    /// Hauteur minimale.
    pub min: f32,
    /// Part de la place restante.
    pub weight: f32,
    /// Plus le nombre est petit, plus le bloc est important (affiché en premier quand la place manque).
    pub priority: u8,
}

/// Empile des blocs de haut en bas. Quand la place manque, les blocs les moins importants
/// disparaissent (`None`). La place restante est répartie selon les poids.
pub fn stack_fit(area: Rect, items: &[StackItem], gap: f32) -> Vec<Option<Rect>> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].priority);
    let mut included = vec![false; items.len()];
    let mut used = 0.0_f32;
    let mut count = 0usize;
    for &i in &order {
        let extra = if count > 0 { gap } else { 0.0 };
        if count == 0 || used + extra + items[i].min <= area.height() + 0.01 {
            included[i] = true;
            used += extra + items[i].min;
            count += 1;
        }
    }
    let spare = (area.height() - used).max(0.0);
    let total_weight: f32 = items
        .iter()
        .zip(&included)
        .filter(|(_, inc)| **inc)
        .map(|(item, _)| item.weight)
        .sum();
    let mut out = vec![None; items.len()];
    let mut y = area.min.y;
    for (i, item) in items.iter().enumerate() {
        if !included[i] {
            continue;
        }
        let extra = if total_weight > 0.0 {
            spare * item.weight / total_weight
        } else {
            0.0
        };
        let height = (item.min + extra).min((area.max.y - y).max(0.0));
        out[i] = Some(Rect::from_min_size(
            pos2(area.min.x, y),
            vec2(area.width(), height),
        ));
        y += height + gap;
    }
    out
}

fn five(area: Rect) -> Vec<Rect> {
    split_h(area, &[1.0; 5], GAP)
}

/// Calcule l'emplacement de chaque carte. Marche pour toute taille de zone.
pub fn arrange(key: &str, body: Rect) -> Arrangement {
    match key {
        "compact" => {
            let rows = split_v(body, &[0.42, 0.58], GAP);
            let low = split_h(rows[1], &[3.0, 2.0], GAP);
            Arrangement {
                gauges: five(rows[0]),
                perf: Some(low[0]),
                net: Some(low[1]),
                ..Arrangement::default()
            }
        }
        "cockpit" => {
            let columns = split_h(body, &[3.0, 2.0], GAP);
            let left = columns[0];
            let chips_height = (CHIP_HEIGHT * 2.0 + CHIP_GAP).min(left.height());
            let upper = Rect::from_min_size(
                left.min,
                vec2(left.width(), (left.height() - chips_height - GAP).max(0.0)),
            );
            let chips_area = Rect::from_min_size(
                pos2(left.min.x, upper.max.y + GAP),
                vec2(left.width(), chips_height),
            );
            let upper_rows = split_v(upper, &[3.0, 2.0], GAP);
            let bottom = split_h(upper_rows[1], &[1.0, 1.0], GAP);
            let gauge_rows = split_v(columns[1], &[1.0; 3], GAP);
            let mut gauges = Vec::new();
            for row in &gauge_rows[..2] {
                gauges.extend(split_h(*row, &[1.0, 1.0], GAP));
            }
            gauges.push(gauge_rows[2]);
            Arrangement {
                gauges,
                perf: Some(upper_rows[0]),
                net: Some(bottom[0]),
                procs: Some(bottom[1]),
                chips: chip_cells(chips_area, 4),
            }
        }
        "strip" => Arrangement {
            gauges: five(body),
            ..Arrangement::default()
        },
        "column" => {
            let items = [
                StackItem {
                    min: 292.0,
                    weight: 2.0,
                    priority: 0,
                },
                StackItem {
                    min: 140.0,
                    weight: 1.3,
                    priority: 1,
                },
                StackItem {
                    min: 130.0,
                    weight: 1.2,
                    priority: 2,
                },
                StackItem {
                    min: 130.0,
                    weight: 1.5,
                    priority: 3,
                },
                StackItem {
                    min: 262.0,
                    weight: 1.0,
                    priority: 4,
                },
            ];
            let blocks = stack_fit(body, &items, GAP);
            let mut result = Arrangement::default();
            if let Some(block) = blocks[0] {
                let rows = split_v(block, &[1.0, 1.0], GAP);
                result.gauges.extend(split_h(rows[0], &[1.0; 3], GAP));
                result.gauges.extend(split_h(rows[1], &[1.0; 2], GAP));
            }
            result.perf = blocks[1];
            result.net = blocks[2];
            result.procs = blocks[3];
            if let Some(block) = blocks[4] {
                result.chips = chip_cells(block, 2);
            }
            result
        }
        "graphs" => {
            let chips_height = CHIP_HEIGHT.min(body.height());
            let upper = Rect::from_min_size(
                body.min,
                vec2(body.width(), (body.height() - chips_height - GAP).max(0.0)),
            );
            let chips_area = Rect::from_min_size(
                pos2(body.min.x, upper.max.y + GAP),
                vec2(body.width(), chips_height),
            );
            let rows = split_v(upper, &[0.34, 0.66], GAP);
            let low = split_h(rows[1], &[1.0, 1.0], GAP);
            Arrangement {
                gauges: five(rows[0]),
                perf: Some(low[0]),
                net: Some(low[1]),
                procs: None,
                chips: split_h(chips_area, &[1.0; 8], CHIP_GAP),
            }
        }
        "xl" => {
            let chips_height = CHIP_HEIGHT.min(body.height());
            let upper = Rect::from_min_size(
                body.min,
                vec2(body.width(), (body.height() - chips_height - GAP).max(0.0)),
            );
            let chips_area = Rect::from_min_size(
                pos2(body.min.x, upper.max.y + GAP),
                vec2(body.width(), chips_height),
            );
            Arrangement {
                gauges: five(upper),
                chips: split_h(chips_area, &[1.0; 8], CHIP_GAP),
                ..Arrangement::default()
            }
        }
        "network" => {
            let rows = split_v(body, &[0.58, 0.42], GAP);
            let top = split_h(rows[0], &[7.0, 3.0], GAP);
            Arrangement {
                gauges: five(rows[1]),
                net: Some(top[0]),
                chips: chip_cells(top[1], 2),
                ..Arrangement::default()
            }
        }
        "board" => {
            let rows = split_v(body, &[0.28, 0.36, 0.36], GAP);
            let bottom = split_h(rows[2], &[3.0, 3.0, 3.4], GAP);
            Arrangement {
                gauges: five(rows[1]),
                perf: Some(rows[0]),
                net: Some(bottom[1]),
                procs: Some(bottom[0]),
                chips: chip_cells(bottom[2], 4),
            }
        }
        _ => {
            let chips_height = CHIP_HEIGHT.min(body.height());
            let upper = Rect::from_min_size(
                body.min,
                vec2(body.width(), (body.height() - chips_height - GAP).max(0.0)),
            );
            let chips_area = Rect::from_min_size(
                pos2(body.min.x, upper.max.y + GAP),
                vec2(body.width(), chips_height),
            );
            let rows = split_v(upper, &[4.0, 5.0], GAP);
            let middle = split_h(rows[1], &[3.0, 2.4, 2.6], GAP);
            Arrangement {
                gauges: five(rows[0]),
                perf: Some(middle[0]),
                net: Some(middle[1]),
                procs: Some(middle[2]),
                chips: split_h(chips_area, &[1.0; 8], CHIP_GAP),
            }
        }
    }
}

// ----- listes de choix (thèmes, vues, tailles) -----

/// Une section d'un panneau de choix : un titre et une grille de cases.
#[derive(Clone, Copy, Debug)]
pub struct SectionSpec {
    pub count: usize,
    pub cell_w: f32,
    pub cell_h: f32,
}

/// Géométrie d'un panneau de choix.
#[derive(Clone, Debug)]
pub struct PopupGeometry {
    /// Le panneau.
    pub panel: Rect,
    /// Hauteur totale du contenu (peut dépasser le panneau : on fait défiler).
    pub content_height: f32,
    /// Cases de chaque section, sans décalage de défilement.
    pub cells: Vec<Vec<Rect>>,
    /// Position du titre de chaque section.
    pub headers: Vec<f32>,
}

pub const POPUP_PAD: f32 = 14.0;
pub const POPUP_HEADER: f32 = 26.0;
pub const POPUP_GAP: f32 = 10.0;
pub const POPUP_TOP: f32 = 34.0;

/// Place un panneau de choix centré dans `window`, sous la barre de titre.
pub fn popup_geometry(window: Rect, top: f32, sections: &[SectionSpec]) -> PopupGeometry {
    let max_width = (window.width() - 24.0).max(120.0);
    let widest_cell = sections.iter().map(|s| s.cell_w).fold(0.0_f32, f32::max);
    // Colonnes : autant que possible, selon la largeur de la fenêtre.
    let mut cols_per_section: Vec<usize> = Vec::new();
    for section in sections {
        let fit =
            ((max_width - 2.0 * POPUP_PAD + POPUP_GAP) / (section.cell_w + POPUP_GAP)).floor();
        let cols = (fit.max(1.0) as usize).min(section.count.max(1));
        cols_per_section.push(cols);
    }
    let content_width = sections
        .iter()
        .zip(&cols_per_section)
        .map(|(s, cols)| *cols as f32 * s.cell_w + (*cols as f32 - 1.0).max(0.0) * POPUP_GAP)
        .fold(widest_cell, f32::max);
    let panel_width = (content_width + 2.0 * POPUP_PAD).min(max_width);
    let left = window.center().x - panel_width / 2.0;

    let mut cells: Vec<Vec<Rect>> = Vec::new();
    let mut headers: Vec<f32> = Vec::new();
    let mut y = POPUP_PAD;
    for (section, cols) in sections.iter().zip(&cols_per_section) {
        headers.push(y);
        y += POPUP_HEADER;
        let mut section_cells = Vec::new();
        let rows = section.count.div_ceil((*cols).max(1));
        let row_width = *cols as f32 * section.cell_w + (*cols as f32 - 1.0).max(0.0) * POPUP_GAP;
        let x0 = POPUP_PAD + (content_width - row_width) / 2.0;
        for index in 0..section.count {
            let (row, col) = (index / (*cols).max(1), index % (*cols).max(1));
            section_cells.push(Rect::from_min_size(
                pos2(
                    x0 + col as f32 * (section.cell_w + POPUP_GAP),
                    y + row as f32 * (section.cell_h + POPUP_GAP),
                ),
                vec2(section.cell_w, section.cell_h),
            ));
        }
        y += rows as f32 * section.cell_h
            + rows.saturating_sub(1) as f32 * POPUP_GAP
            + POPUP_GAP
            + 4.0;
        cells.push(section_cells);
    }
    let content_height = y + POPUP_PAD - POPUP_GAP - 4.0;
    let available = (window.max.y - top - 12.0).max(80.0);
    let panel_height = content_height.min(available);
    PopupGeometry {
        panel: Rect::from_min_size(pos2(left, top), vec2(panel_width, panel_height)),
        content_height,
        cells,
        headers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cartes minimales lisibles (largeur, hauteur).
    const GAUGE_MIN: (f32, f32) = (118.0, 135.0);
    const GRAPH_MIN: (f32, f32) = (170.0, 100.0);
    const PROCS_MIN: (f32, f32) = (140.0, 90.0);
    const CHIP_MIN: (f32, f32) = (70.0, 48.0);

    fn overlap(a: &Rect, b: &Rect) -> bool {
        a.min.x < b.max.x - 0.01
            && b.min.x < a.max.x - 0.01
            && a.min.y < b.max.y - 0.01
            && b.min.y < a.max.y - 0.01
    }

    fn sizes_to_try(l: &LayoutInfo) -> Vec<(f32, f32)> {
        vec![
            l.min_size,
            l.size,
            (l.size.0 * 1.5, l.size.1 * 1.5),
            (l.min_size.0, l.size.1),
            (l.size.0, l.min_size.1),
            (l.size.0 * 1.2, l.min_size.1 * 1.05),
            (l.min_size.0 * 1.1, l.min_size.1 * 1.1),
        ]
    }

    fn check(layout: &LayoutInfo, size: (f32, f32)) {
        let body = body_for_size(size);
        let a = arrange(layout.key, body);
        let name = format!("{} à {:.0}x{:.0}", layout.key, size.0, size.1);
        assert_eq!(a.gauges.len(), 5, "{name} : 5 jauges");
        for r in &a.gauges {
            assert!(
                r.width() >= GAUGE_MIN.0 && r.height() >= GAUGE_MIN.1,
                "{name} : jauge trop petite {:?}",
                r.size()
            );
        }
        for (rect, what) in [(a.perf, "courbes"), (a.net, "réseau")] {
            if let Some(r) = rect {
                assert!(
                    r.width() >= GRAPH_MIN.0 && r.height() >= GRAPH_MIN.1,
                    "{name} : {what} trop petit {:?}",
                    r.size()
                );
            }
        }
        if let Some(r) = a.procs {
            assert!(
                r.width() >= PROCS_MIN.0 && r.height() >= PROCS_MIN.1,
                "{name} : processus trop petit {:?}",
                r.size()
            );
        }
        assert!(
            a.chips.is_empty() || a.chips.len() == 8,
            "{name} : 0 ou 8 indicateurs"
        );
        for r in &a.chips {
            assert!(
                r.width() >= CHIP_MIN.0 && r.height() >= CHIP_MIN.1,
                "{name} : indicateur trop petit {:?}",
                r.size()
            );
        }
        let all = a.all_rects();
        for r in &all {
            assert!(
                r.min.x >= body.min.x - 0.01 && r.max.x <= body.max.x + 0.01,
                "{name} : dehors en x"
            );
            assert!(
                r.min.y >= body.min.y - 0.01 && r.max.y <= body.max.y + 0.01,
                "{name} : dehors en y"
            );
        }
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert!(!overlap(&all[i], &all[j]), "{name} : chevauchement {i}/{j}");
            }
        }
    }

    #[test]
    fn neuf_vues_et_rotation() {
        let keys: Vec<&str> = LAYOUTS.iter().map(|l| l.key).collect();
        assert_eq!(
            keys,
            [
                "classic", "compact", "cockpit", "strip", "column", "graphs", "xl", "network",
                "board"
            ]
        );
        assert_eq!(next_layout("classic"), "compact");
        assert_eq!(next_layout("board"), "classic");
        assert_eq!(next_layout("inconnue"), DEFAULT_LAYOUT);
        assert!(exists("column"));
        assert!(!exists("bizarre"));
        assert_eq!(get("inconnue").key, "classic");
    }

    #[test]
    fn noms_et_cles_uniques() {
        for (i, a) in LAYOUTS.iter().enumerate() {
            assert!(!a.label.is_empty());
            for b in &LAYOUTS[i + 1..] {
                assert_ne!(a.key, b.key);
                assert_ne!(a.label, b.label);
            }
        }
    }

    #[test]
    fn tailles_coherentes() {
        for l in &LAYOUTS {
            assert!(
                l.size.0 >= l.min_size.0 && l.size.1 >= l.min_size.1,
                "{}",
                l.key
            );
        }
    }

    #[test]
    fn chaque_vue_marche_a_toutes_les_tailles() {
        for layout in &LAYOUTS {
            for size in sizes_to_try(layout) {
                check(layout, size);
            }
        }
    }

    #[test]
    fn chaque_vue_tient_meme_tres_petite_sans_planter() {
        // En dessous du minimum, le résultat peut être serré mais ne doit jamais planter
        // ni sortir de la zone.
        for layout in &LAYOUTS {
            for size in [
                (300.0, 200.0),
                (100.0, 100.0),
                (1.0, 1.0),
                (0.0, 0.0),
                (2000.0, 100.0),
                (100.0, 2000.0),
            ] {
                let body = body_for_size(size);
                let a = arrange(layout.key, body);
                for r in a.all_rects() {
                    assert!(
                        r.width() >= 0.0 && r.height() >= 0.0,
                        "{} : taille négative",
                        layout.key
                    );
                    assert!(r.width().is_finite() && r.height().is_finite());
                }
            }
        }
    }

    #[test]
    fn les_vues_montrent_ce_qu_elles_annoncent() {
        let size = LAYOUTS[0].size;
        let classic = arrange("classic", body_for_size(size));
        assert!(classic.perf.is_some() && classic.net.is_some() && classic.procs.is_some());
        assert_eq!(classic.chips.len(), 8);
        let compact = arrange("compact", body_for_size(get("compact").size));
        assert!(compact.procs.is_none() && compact.chips.is_empty() && compact.net.is_some());
        let strip = arrange("strip", body_for_size(get("strip").size));
        assert_eq!(strip.all_rects().len(), 5);
        let xl = arrange("xl", body_for_size(get("xl").size));
        assert!(xl.perf.is_none() && xl.net.is_none() && xl.chips.len() == 8);
        let network = arrange("network", body_for_size(get("network").size));
        assert!(network.net.is_some() && network.perf.is_none());
        let board = arrange("board", body_for_size(get("board").size));
        assert!(board.perf.is_some() && board.procs.is_some() && board.net.is_some());
        let cockpit = arrange("cockpit", body_for_size(get("cockpit").size));
        assert!(cockpit.perf.is_some() && cockpit.net.is_some() && cockpit.procs.is_some());
    }

    #[test]
    fn la_colonne_montre_plus_quand_elle_est_plus_haute() {
        let normal = arrange("column", body_for_size(get("column").size));
        assert!(normal.perf.is_some() && normal.net.is_some() && normal.procs.is_some());
        assert!(
            normal.chips.is_empty(),
            "les indicateurs ne tiennent pas dans la taille normale"
        );
        let tall = arrange("column", body_for_size((560.0, 1500.0)));
        assert_eq!(tall.chips.len(), 8);
        let short = arrange("column", body_for_size(get("column").min_size));
        assert_eq!(short.gauges.len(), 5);
        assert!(short.perf.is_some());
    }

    #[test]
    fn pile_de_blocs() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 400.0));
        let items = [
            StackItem {
                min: 100.0,
                weight: 1.0,
                priority: 0,
            },
            StackItem {
                min: 100.0,
                weight: 1.0,
                priority: 2,
            },
            StackItem {
                min: 100.0,
                weight: 1.0,
                priority: 1,
            },
            StackItem {
                min: 100.0,
                weight: 1.0,
                priority: 3,
            },
        ];
        let out = stack_fit(area, &items, 10.0);
        assert!(out[0].is_some() && out[2].is_some() && out[1].is_some());
        assert!(
            out[3].is_none(),
            "le moins important disparaît quand la place manque"
        );
        let heights: f32 = out.iter().flatten().map(|r| r.height()).sum();
        assert!(
            (heights + 20.0 - 400.0).abs() < 0.1,
            "toute la place est utilisée"
        );
        let tiny = stack_fit(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 50.0)),
            &items,
            10.0,
        );
        assert!(tiny[0].is_some(), "le plus important est toujours là");
        assert!(tiny[0].unwrap().height() <= 50.0);
        assert_eq!(tiny.iter().flatten().count(), 1);
    }

    #[test]
    fn decoupage_proportionnel() {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(220.0, 100.0));
        let parts = split_h(area, &[1.0, 1.0], 20.0);
        assert_eq!(parts[0].width(), 100.0);
        assert_eq!(parts[1].min.x, 130.0);
        assert_eq!(parts[1].max.x, 230.0);
        let rows = split_v(area, &[3.0, 1.0], 0.0);
        assert_eq!(rows[0].height(), 75.0);
        assert_eq!(rows[1].min.y, 95.0);
        let cells = grid(area, 2, 2, 10.0);
        assert_eq!(cells.len(), 4);
    }

    #[test]
    fn barre_de_titre_large_sur_une_ligne() {
        let plan = plan_title(
            &[96.0, 72.0, 92.0, 108.0, 104.0, 78.0],
            300.0,
            80.0,
            1100.0,
            8.0,
        );
        assert!(plan.single_row);
        assert_eq!(plan.row_count(), 1);
        assert_eq!(title_height(1), TITLE_ROW);
    }

    #[test]
    fn barre_de_titre_etroite_a_la_ligne() {
        let widths = [96.0, 72.0, 92.0, 108.0, 104.0, 78.0];
        let plan = plan_title(&widths, 300.0, 80.0, 416.0, 8.0);
        assert!(!plan.single_row);
        assert!(plan.row_count() >= 2);
        let mut seen: Vec<usize> = plan.rows.iter().flatten().copied().collect();
        seen.sort();
        assert_eq!(
            seen,
            vec![0, 1, 2, 3, 4, 5],
            "chaque bouton est placé une seule fois"
        );
        for row in &plan.rows {
            let used: f32 =
                row.iter().map(|i| widths[*i]).sum::<f32>() + 8.0 * (row.len() as f32 - 1.0);
            assert!(used <= 416.0 + 0.01 || row.len() == 1);
        }
        assert!(title_height(3) > title_height(2));
    }

    #[test]
    fn zones_de_la_fenetre() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let r = regions(window, 1);
        assert!(
            window.contains_rect(r.title)
                && window.contains_rect(r.body)
                && window.contains_rect(r.bar)
        );
        assert!(r.title.max.y < r.body.min.y && r.body.max.y < r.bar.min.y);
        let tiny = regions(Rect::from_min_size(pos2(0.0, 0.0), vec2(50.0, 50.0)), 3);
        assert!(tiny.body.height() >= 0.0 && tiny.body.width() >= 0.0);
    }

    #[test]
    fn panneau_de_choix() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 700.0));
        let sections = [SectionSpec {
            count: 12,
            cell_w: 132.0,
            cell_h: 96.0,
        }];
        let g = popup_geometry(window, 60.0, &sections);
        assert_eq!(g.cells.len(), 1);
        assert_eq!(g.cells[0].len(), 12);
        assert!(window.contains_rect(g.panel));
        for cell in &g.cells[0] {
            assert!(cell.min.x >= 0.0 && cell.max.x <= g.panel.width() + 0.01);
        }
        // Fenêtre étroite : moins de colonnes, plus de lignes, panneau qui défile si besoin.
        let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(460.0, 400.0));
        let g2 = popup_geometry(narrow, 60.0, &sections);
        assert!(g2.panel.width() <= 460.0);
        assert!(g2.panel.height() <= 400.0 - 60.0);
        assert!(g2.content_height > g2.panel.height(), "il faut défiler");
        let two = popup_geometry(
            window,
            60.0,
            &[
                SectionSpec {
                    count: 5,
                    cell_w: 120.0,
                    cell_h: 80.0,
                },
                SectionSpec {
                    count: 3,
                    cell_w: 150.0,
                    cell_h: 60.0,
                },
            ],
        );
        assert_eq!(two.cells.len(), 2);
        assert_eq!(two.headers.len(), 2);
        assert!(two.headers[1] > two.headers[0]);
    }
}
