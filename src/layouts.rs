//! Dispositions (façades) de la fenêtre : Classique, Compact, Cockpit.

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

pub static LAYOUTS: [LayoutInfo; 3] = [
    LayoutInfo {
        key: "classic",
        label: "Classique",
        size: (1060.0, 720.0),
        min_size: (960.0, 660.0),
    },
    LayoutInfo {
        key: "compact",
        label: "Compact",
        size: (1060.0, 600.0),
        min_size: (900.0, 570.0),
    },
    LayoutInfo {
        key: "cockpit",
        label: "Cockpit",
        size: (1100.0, 790.0),
        min_size: (1040.0, 770.0),
    },
];

pub const DEFAULT_LAYOUT: &str = "classic";

pub const GAP: f32 = 12.0;
pub const CHIP_GAP: f32 = 10.0;
pub const CHIP_HEIGHT: f32 = 58.0;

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

/// Emplacement de chaque carte dans la zone centrale de la fenêtre.
#[derive(Clone, Debug)]
pub struct Arrangement {
    /// CPU, GPU, RAM, VRAM, température.
    pub gauges: Vec<Rect>,
    pub graph: Rect,
    pub procs: Option<Rect>,
    /// Vide en vue Compact.
    pub chips: Vec<Rect>,
}

fn split_h(area: Rect, weights: &[f32], gap: f32) -> Vec<Rect> {
    let count = weights.len() as f32;
    let total: f32 = weights.iter().sum();
    let usable = (area.width() - gap * (count - 1.0)).max(0.0);
    let mut x = area.min.x;
    let mut out = Vec::with_capacity(weights.len());
    for weight in weights {
        let width = usable * weight / total;
        out.push(Rect::from_min_size(
            pos2(x, area.min.y),
            vec2(width, area.height()),
        ));
        x += width + gap;
    }
    out
}

fn split_v(area: Rect, weights: &[f32], gap: f32) -> Vec<Rect> {
    let count = weights.len() as f32;
    let total: f32 = weights.iter().sum();
    let usable = (area.height() - gap * (count - 1.0)).max(0.0);
    let mut y = area.min.y;
    let mut out = Vec::with_capacity(weights.len());
    for weight in weights {
        let height = usable * weight / total;
        out.push(Rect::from_min_size(
            pos2(area.min.x, y),
            vec2(area.width(), height),
        ));
        y += height + gap;
    }
    out
}

pub fn arrange(key: &str, body: Rect) -> Arrangement {
    match key {
        "compact" => {
            let rows = split_v(body, &[0.42, 0.58], GAP);
            Arrangement {
                gauges: split_h(rows[0], &[1.0; 5], GAP),
                graph: rows[1],
                procs: None,
                chips: Vec::new(),
            }
        }
        "cockpit" => {
            let columns = split_h(body, &[3.0, 2.0], GAP);
            let chips_height = CHIP_HEIGHT * 2.0 + CHIP_GAP;
            let left_area = columns[0];
            let upper = Rect::from_min_size(
                left_area.min,
                vec2(
                    left_area.width(),
                    (left_area.height() - chips_height - GAP).max(0.0),
                ),
            );
            let chips_area = Rect::from_min_size(
                pos2(left_area.min.x, upper.max.y + GAP),
                vec2(left_area.width(), chips_height),
            );
            let upper_parts = split_v(upper, &[3.0, 2.0], GAP);
            let chip_rows = split_v(chips_area, &[1.0, 1.0], CHIP_GAP);
            let mut chips = Vec::new();
            for (row, row_rect) in chip_rows.iter().enumerate() {
                let cells = split_h(*row_rect, &[1.0; 4], CHIP_GAP);
                for (col, cell) in cells.iter().enumerate() {
                    if row * 4 + col < 7 {
                        chips.push(*cell);
                    }
                }
            }
            let gauge_rows = split_v(columns[1], &[1.0; 3], GAP);
            let mut gauges = Vec::new();
            for row in &gauge_rows[..2] {
                gauges.extend(split_h(*row, &[1.0, 1.0], GAP));
            }
            gauges.push(gauge_rows[2]);
            Arrangement {
                gauges,
                graph: upper_parts[0],
                procs: Some(upper_parts[1]),
                chips,
            }
        }
        _ => {
            let chips_row_height = CHIP_HEIGHT;
            let upper_height = (body.height() - chips_row_height - 2.0 * GAP).max(0.0);
            let upper = Rect::from_min_size(body.min, vec2(body.width(), upper_height));
            let chips_area = Rect::from_min_size(
                pos2(body.min.x, upper.max.y + GAP),
                vec2(body.width(), chips_row_height),
            );
            let rows = split_v(upper, &[5.0, 4.0], GAP);
            let middle = split_h(rows[1], &[3.0, 2.0], GAP);
            Arrangement {
                gauges: split_h(rows[0], &[1.0; 5], GAP),
                graph: middle[0],
                procs: Some(middle[1]),
                chips: split_h(chips_area, &[1.0; 7], CHIP_GAP),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body_for(key: &str) -> Rect {
        // Zone centrale quand la fenêtre a sa taille minimale (barre de titre,
        // barre du bas et marges retirées : voir app.rs).
        let (w, h) = get(key).min_size;
        Rect::from_min_size(
            pos2(22.0, 72.0),
            vec2(w - 44.0, h - 16.0 * 2.0 - 44.0 - 62.0 - 2.0 * GAP),
        )
    }

    fn overlap(a: &Rect, b: &Rect) -> bool {
        a.min.x < b.max.x - 0.01
            && b.min.x < a.max.x - 0.01
            && a.min.y < b.max.y - 0.01
            && b.min.y < a.max.y - 0.01
    }

    #[test]
    fn trois_vues_et_rotation() {
        let keys: Vec<&str> = LAYOUTS.iter().map(|l| l.key).collect();
        assert_eq!(keys, ["classic", "compact", "cockpit"]);
        assert_eq!(next_layout("classic"), "compact");
        assert_eq!(next_layout("cockpit"), "classic");
        assert_eq!(next_layout("inconnue"), DEFAULT_LAYOUT);
        assert!(exists("compact"));
        assert!(!exists("bizarre"));
        assert_eq!(get("inconnue").key, "classic");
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
    fn cartes_dans_la_zone_sans_chevauchement() {
        for l in &LAYOUTS {
            let body = body_for(l.key);
            let a = arrange(l.key, body);
            let mut all: Vec<Rect> = a.gauges.clone();
            all.push(a.graph);
            if let Some(p) = a.procs {
                all.push(p);
            }
            all.extend(a.chips.iter().copied());
            for r in &all {
                assert!(
                    r.width() > 20.0 && r.height() > 20.0,
                    "{} trop petit : {:?}",
                    l.key,
                    r
                );
                assert!(
                    r.min.x >= body.min.x - 0.01 && r.max.x <= body.max.x + 0.01,
                    "{} dehors (x)",
                    l.key
                );
                assert!(
                    r.min.y >= body.min.y - 0.01 && r.max.y <= body.max.y + 0.01,
                    "{} dehors (y)",
                    l.key
                );
            }
            for i in 0..all.len() {
                for j in (i + 1)..all.len() {
                    assert!(
                        !overlap(&all[i], &all[j]),
                        "{} : chevauchement {} / {}",
                        l.key,
                        i,
                        j
                    );
                }
            }
        }
    }

    #[test]
    fn nombre_de_cartes() {
        let classic = arrange("classic", body_for("classic"));
        assert_eq!(classic.gauges.len(), 5);
        assert_eq!(classic.chips.len(), 7);
        assert!(classic.procs.is_some());
        let compact = arrange("compact", body_for("compact"));
        assert_eq!(compact.gauges.len(), 5);
        assert!(compact.chips.is_empty());
        assert!(compact.procs.is_none());
        let cockpit = arrange("cockpit", body_for("cockpit"));
        assert_eq!(cockpit.gauges.len(), 5);
        assert_eq!(cockpit.chips.len(), 7);
        assert!(cockpit.procs.is_some());
    }
}
