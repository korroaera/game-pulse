//! Thèmes de couleurs (style gamer).

use eframe::egui::Color32;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub key: &'static str,
    pub label: &'static str,
    /// Fond de la fenêtre.
    pub bg: Color32,
    /// Fond de la fenêtre (bas, légèrement différent).
    pub bg2: Color32,
    pub card: Color32,
    pub border: Color32,
    /// Partie vide des jauges.
    pub track: Color32,
    pub text: Color32,
    /// Texte secondaire.
    pub dim: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    /// Couleur d'une jauge peu chargée.
    pub low: Color32,
    pub mid: Color32,
    /// Couleur d'une jauge à fond.
    pub high: Color32,
    pub cpu: Color32,
    pub gpu: Color32,
    pub ram: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

pub static THEMES: [Theme; 6] = [
    Theme {
        key: "cyber",
        label: "Cyber",
        bg: rgb(0x080a12),
        bg2: rgb(0x0e1126),
        card: rgb(0x11142a),
        border: rgb(0x262d5a),
        track: rgb(0x1b2040),
        text: rgb(0xe8ecff),
        dim: rgb(0x8d96c4),
        accent: rgb(0x00e5ff),
        accent2: rgb(0xff2bd6),
        low: rgb(0x00e5ff),
        mid: rgb(0xb46bff),
        high: rgb(0xff2d55),
        cpu: rgb(0x00e5ff),
        gpu: rgb(0xff2bd6),
        ram: rgb(0xb6ff3b),
    },
    Theme {
        key: "toxic",
        label: "Toxic",
        bg: rgb(0x070d09),
        bg2: rgb(0x0b170e),
        card: rgb(0x0e1a12),
        border: rgb(0x245230),
        track: rgb(0x17281c),
        text: rgb(0xe6ffe9),
        dim: rgb(0x84b590),
        accent: rgb(0x39ff14),
        accent2: rgb(0xd4ff00),
        low: rgb(0x39ff14),
        mid: rgb(0xffe600),
        high: rgb(0xff3b30),
        cpu: rgb(0x39ff14),
        gpu: rgb(0xffe600),
        ram: rgb(0x00e0b0),
    },
    Theme {
        key: "rage",
        label: "Rage",
        bg: rgb(0x0e0709),
        bg2: rgb(0x1a0b10),
        card: rgb(0x1b0e12),
        border: rgb(0x5a2630),
        track: rgb(0x2a1418),
        text: rgb(0xfff0ec),
        dim: rgb(0xc99a92),
        accent: rgb(0xff3b3b),
        accent2: rgb(0xff9f1a),
        low: rgb(0xffb020),
        mid: rgb(0xff4d2d),
        high: rgb(0xff0a54),
        cpu: rgb(0xff9f1a),
        gpu: rgb(0xff3b3b),
        ram: rgb(0xffd60a),
    },
    Theme {
        key: "ocean",
        label: "Ocean",
        bg: rgb(0x060d14),
        bg2: rgb(0x0a1a28),
        card: rgb(0x0c1b2a),
        border: rgb(0x1f4a6e),
        track: rgb(0x14283a),
        text: rgb(0xe6f4ff),
        dim: rgb(0x8fb4d1),
        accent: rgb(0x00b4ff),
        accent2: rgb(0x00ffd5),
        low: rgb(0x00b4ff),
        mid: rgb(0x7b61ff),
        high: rgb(0xff4d8d),
        cpu: rgb(0x00b4ff),
        gpu: rgb(0x00ffd5),
        ram: rgb(0x7b61ff),
    },
    Theme {
        key: "sunset",
        label: "Sunset",
        bg: rgb(0x120a14),
        bg2: rgb(0x1f0d1c),
        card: rgb(0x1c0f1e),
        border: rgb(0x5a2a55),
        track: rgb(0x2b1830),
        text: rgb(0xfff1f6),
        dim: rgb(0xd1a3bd),
        accent: rgb(0xff4d8d),
        accent2: rgb(0xffb347),
        low: rgb(0xffb347),
        mid: rgb(0xff4d8d),
        high: rgb(0xff1744),
        cpu: rgb(0xffb347),
        gpu: rgb(0xff4d8d),
        ram: rgb(0xc77dff),
    },
    Theme {
        key: "gold",
        label: "Gold",
        bg: rgb(0x0d0b06),
        bg2: rgb(0x181308),
        card: rgb(0x17130a),
        border: rgb(0x5c4a1a),
        track: rgb(0x261f0f),
        text: rgb(0xfff8e6),
        dim: rgb(0xc9b88a),
        accent: rgb(0xffc400),
        accent2: rgb(0xff8f00),
        low: rgb(0xffc400),
        mid: rgb(0xff8f00),
        high: rgb(0xff3d00),
        cpu: rgb(0xffc400),
        gpu: rgb(0xff8f00),
        ram: rgb(0xfff176),
    },
];

pub const DEFAULT_THEME: &str = "cyber";

pub fn exists(key: &str) -> bool {
    THEMES.iter().any(|t| t.key == key)
}

/// Le thème demandé, ou le thème par défaut si la clé est inconnue.
pub fn get(key: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.key == key).unwrap_or(&THEMES[0])
}

pub fn next_theme(key: &str) -> &'static str {
    match THEMES.iter().position(|t| t.key == key) {
        Some(index) => THEMES[(index + 1) % THEMES.len()].key,
        None => DEFAULT_THEME,
    }
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Couleur d'une jauge selon sa charge (0 à 100).
pub fn load_color(pct: f32, theme: &Theme) -> Color32 {
    let pct = pct.clamp(0.0, 100.0);
    if pct <= 40.0 {
        theme.low
    } else if pct <= 75.0 {
        lerp(theme.low, theme.mid, (pct - 40.0) / 35.0)
    } else {
        lerp(theme.mid, theme.high, (pct - 75.0) / 25.0)
    }
}

/// Couleur d'une température : 40 degrés = calme, 90 degrés = danger.
pub fn temp_color(temp_c: f32, theme: &Theme) -> Color32 {
    load_color((temp_c - 40.0) / 50.0 * 100.0, theme)
}

pub fn luminance(color: Color32) -> f32 {
    let channel = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// Rapport de contraste (WCAG) entre deux couleurs : 4.5 ou plus = lisible.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_themes_et_rotation() {
        let keys: Vec<&str> = THEMES.iter().map(|t| t.key).collect();
        assert_eq!(keys, ["cyber", "toxic", "rage", "ocean", "sunset", "gold"]);
        assert_eq!(next_theme("cyber"), "toxic");
        assert_eq!(next_theme("rage"), "ocean");
        assert_eq!(next_theme("gold"), "cyber");
        assert_eq!(next_theme("inconnu"), DEFAULT_THEME);
        assert!(exists("sunset"));
        assert!(!exists("bizarre"));
        assert_eq!(get("inconnu").key, DEFAULT_THEME);
        assert_eq!(get("gold").label, "Gold");
    }

    #[test]
    fn melange_de_couleurs() {
        let black = Color32::from_rgb(0, 0, 0);
        let white = Color32::from_rgb(255, 255, 255);
        assert_eq!(lerp(black, white, 0.0), black);
        assert_eq!(lerp(black, white, 1.0), white);
        assert_eq!(lerp(black, white, 0.5), Color32::from_rgb(128, 128, 128));
        assert_eq!(lerp(black, white, 9.0), white);
        assert_eq!(with_alpha(white, 0).a(), 0);
    }

    #[test]
    fn couleur_de_charge() {
        for t in &THEMES {
            assert_eq!(load_color(0.0, t), t.low);
            assert_eq!(load_color(40.0, t), t.low);
            assert_eq!(load_color(100.0, t), t.high);
            assert_eq!(load_color(-5.0, t), t.low);
            assert_eq!(load_color(500.0, t), t.high);
            assert_eq!(load_color(75.0, t), t.mid);
        }
        let t = get("cyber");
        assert_eq!(temp_color(30.0, t), t.low);
        assert_eq!(temp_color(95.0, t), t.high);
    }

    #[test]
    fn contraste() {
        let black = Color32::from_rgb(0, 0, 0);
        let white = Color32::from_rgb(255, 255, 255);
        assert!((contrast(black, white) - 21.0).abs() < 0.1);
        assert!((contrast(white, white) - 1.0).abs() < 0.01);
    }

    #[test]
    fn textes_lisibles_dans_tous_les_themes() {
        for t in &THEMES {
            assert!(contrast(t.text, t.card) >= 4.5, "{} texte/carte", t.key);
            assert!(contrast(t.dim, t.card) >= 4.5, "{} gris/carte", t.key);
            assert!(contrast(t.text, t.bg) >= 4.5, "{} texte/fond", t.key);
        }
    }
}
