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

#[allow(clippy::too_many_arguments)]
const fn theme(
    key: &'static str,
    label: &'static str,
    surfaces: [u32; 5],
    text: u32,
    dim: u32,
    accents: [u32; 2],
    gauge: [u32; 3],
    series: [u32; 3],
) -> Theme {
    Theme {
        key,
        label,
        bg: rgb(surfaces[0]),
        bg2: rgb(surfaces[1]),
        card: rgb(surfaces[2]),
        border: rgb(surfaces[3]),
        track: rgb(surfaces[4]),
        text: rgb(text),
        dim: rgb(dim),
        accent: rgb(accents[0]),
        accent2: rgb(accents[1]),
        low: rgb(gauge[0]),
        mid: rgb(gauge[1]),
        high: rgb(gauge[2]),
        cpu: rgb(series[0]),
        gpu: rgb(series[1]),
        ram: rgb(series[2]),
    }
}

/// Les 18 thèmes. Pour chacun : fond haut, fond bas, carte, contour, fond de jauge,
/// puis texte, texte secondaire, 2 couleurs d'accent, 3 couleurs de jauge (calme, moyen,
/// à fond) et 3 couleurs de courbes (CPU, GPU, RAM).
pub static THEMES: [Theme; 18] = [
    theme(
        "cyber",
        "Cyber",
        [0x080a12, 0x0e1126, 0x11142a, 0x262d5a, 0x1b2040],
        0xe8ecff,
        0x8d96c4,
        [0x00e5ff, 0xff2bd6],
        [0x00e5ff, 0xb46bff, 0xff2d55],
        [0x00e5ff, 0xff2bd6, 0xb6ff3b],
    ),
    theme(
        "toxic",
        "Toxic",
        [0x070d09, 0x0b170e, 0x0e1a12, 0x245230, 0x17281c],
        0xe6ffe9,
        0x84b590,
        [0x39ff14, 0xd4ff00],
        [0x39ff14, 0xffe600, 0xff3b30],
        [0x39ff14, 0xffe600, 0x00e0b0],
    ),
    theme(
        "rage",
        "Rage",
        [0x0e0709, 0x1a0b10, 0x1b0e12, 0x5a2630, 0x2a1418],
        0xfff0ec,
        0xc99a92,
        [0xff3b3b, 0xff9f1a],
        [0xffb020, 0xff4d2d, 0xff0a54],
        [0xff9f1a, 0xff3b3b, 0x7ad7ff],
    ),
    theme(
        "ocean",
        "Ocean",
        [0x060d14, 0x0a1a28, 0x0c1b2a, 0x1f4a6e, 0x14283a],
        0xe6f4ff,
        0x8fb4d1,
        [0x00b4ff, 0x00ffd5],
        [0x00b4ff, 0x7b61ff, 0xff4d8d],
        [0x00b4ff, 0x35ff9a, 0xa08bff],
    ),
    theme(
        "sunset",
        "Sunset",
        [0x120a14, 0x1f0d1c, 0x1c0f1e, 0x5a2a55, 0x2b1830],
        0xfff1f6,
        0xd1a3bd,
        [0xff4d8d, 0xffb347],
        [0xffb347, 0xff4d8d, 0xff1744],
        [0xffb347, 0xff4d8d, 0xc77dff],
    ),
    theme(
        "gold",
        "Gold",
        [0x0d0b06, 0x181308, 0x17130a, 0x5c4a1a, 0x261f0f],
        0xfff8e6,
        0xc9b88a,
        [0xffc400, 0xff8f00],
        [0xffc400, 0xff8f00, 0xff3d00],
        [0xffc400, 0xff5a1f, 0x6ee7c8],
    ),
    theme(
        "matrix",
        "Matrix",
        [0x000a03, 0x021208, 0x03140a, 0x0a4a1f, 0x0b2414],
        0xd6ffe0,
        0x6fcf8a,
        [0x00ff41, 0xaaff00],
        [0x00ff41, 0xb6ff00, 0xff3b3b],
        [0x00ff41, 0xaaff00, 0x00d0a0],
    ),
    theme(
        "ice",
        "Ice",
        [0x0a1018, 0x101c2a, 0x101a28, 0x2c4a6a, 0x182638],
        0xf0f8ff,
        0x9ab8d6,
        [0x7fd8ff, 0xcfefff],
        [0x7fd8ff, 0xb0a8ff, 0xff6b8b],
        [0x7fd8ff, 0xff8fb0, 0xb6f56a],
    ),
    theme(
        "lava",
        "Lava",
        [0x0c0404, 0x180606, 0x1a0a08, 0x6a2a10, 0x2e1510],
        0xfff3e8,
        0xd8a58a,
        [0xff6a00, 0xffd000],
        [0xffd000, 0xff6a00, 0xff1a1a],
        [0xffd000, 0xff6a00, 0xffe08a],
    ),
    theme(
        "aurora",
        "Aurora",
        [0x070b14, 0x0d1426, 0x0e1626, 0x2b3f6b, 0x172238],
        0xeaf2ff,
        0x93a9d1,
        [0x4dffb8, 0xb36bff],
        [0x4dffb8, 0x4d9bff, 0xff5c8a],
        [0x4dffb8, 0xb36bff, 0x4d9bff],
    ),
    theme(
        "mono",
        "Mono",
        [0x0a0a0a, 0x141414, 0x161616, 0x3a3a3a, 0x262626],
        0xf2f2f2,
        0xa8a8a8,
        [0xffffff, 0xc8c8c8],
        [0xe8e8e8, 0xffb020, 0xff3030],
        [0xffffff, 0xffb020, 0x8a929c],
    ),
    theme(
        "snow",
        "Snow",
        [0xeef1f8, 0xe4e9f4, 0xffffff, 0xc9d1e6, 0xe1e6f2],
        0x1a1d2e,
        0x5a607a,
        [0x0a62e6, 0x7a3cff],
        [0x0a62e6, 0x8a3cff, 0xe5174f],
        [0x0b5fd1, 0x7a3cff, 0x007a52],
    ),
    // ----- 6 thèmes : deux couleurs opposées qui vont bien ensemble -----
    theme(
        "fusion",
        "Fusion",
        [0x0b0d14, 0x141824, 0x12161f, 0x3a4260, 0x1e2332],
        0xf2f4fa,
        0x9aa3bd,
        [0xff8a3d, 0x2dd4ff],
        [0x2dd4ff, 0xff8a3d, 0xff3d55],
        [0xff8a3d, 0x2dd4ff, 0xb69cff],
    ),
    theme(
        "royal",
        "Royal",
        [0x0b0a16, 0x15112b, 0x130f26, 0x3d3470, 0x211b3d],
        0xf5f1ff,
        0xa79fd0,
        [0xb197fc, 0xffd43b],
        [0xb197fc, 0xffd43b, 0xff5d73],
        [0xb197fc, 0xffd43b, 0x5eead4],
    ),
    theme(
        "candy",
        "Candy",
        [0xfdf2f8, 0xf8e4f0, 0xffffff, 0xf0c7e0, 0xf5dcec],
        0x2a1330,
        0x6b4a6e,
        [0xd6247f, 0x0b7a70],
        [0x0b7a70, 0xd97706, 0xd1123f],
        [0xd6247f, 0x0b7a70, 0x6d3df0],
    ),
    theme(
        "tropic",
        "Tropic",
        [0x06100f, 0x0b1c1b, 0x0a1716, 0x1f5a55, 0x12302e],
        0xeafffb,
        0x86bdb6,
        [0xff6b5e, 0x19e3d0],
        [0x19e3d0, 0xffb25e, 0xff3355],
        [0xff6b5e, 0x19e3d0, 0xffd36b],
    ),
    theme(
        "cobalt",
        "Cobalt",
        [0x070b18, 0x0c1530, 0x0b1328, 0x23407a, 0x14223f],
        0xeaf1ff,
        0x8fa6d6,
        [0x4c8dff, 0xffb020],
        [0x4c8dff, 0xffb020, 0xff4040],
        [0x4c8dff, 0xffb020, 0x4dffb8],
    ),
    theme(
        "joker",
        "Joker",
        [0x0b0714, 0x150b24, 0x120a1f, 0x4a2a78, 0x22143a],
        0xf7efff,
        0xb49bd6,
        [0xb6f23a, 0xd946ef],
        [0xb6f23a, 0xffd23a, 0xff3d8b],
        [0xb6f23a, 0xd946ef, 0x4dd0ff],
    ),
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
    fn dix_huit_themes_et_rotation() {
        let keys: Vec<&str> = THEMES.iter().map(|t| t.key).collect();
        assert_eq!(
            keys,
            [
                "cyber", "toxic", "rage", "ocean", "sunset", "gold", "matrix", "ice", "lava",
                "aurora", "mono", "snow", "fusion", "royal", "candy", "tropic", "cobalt", "joker"
            ]
        );
        assert_eq!(next_theme("cyber"), "toxic");
        assert_eq!(next_theme("gold"), "matrix");
        assert_eq!(next_theme("snow"), "fusion");
        assert_eq!(next_theme("joker"), "cyber");
        assert_eq!(next_theme("inconnu"), DEFAULT_THEME);
        assert!(exists("sunset"));
        assert!(!exists("bizarre"));
        assert_eq!(get("inconnu").key, DEFAULT_THEME);
        assert_eq!(get("gold").label, "Gold");
    }

    fn distance(a: Color32, b: Color32) -> f64 {
        let d = |x: u8, y: u8| (x as f64 - y as f64).powi(2);
        (d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b())).sqrt()
    }

    #[test]
    fn couleurs_lisibles_dans_tous_les_themes() {
        for t in THEMES.iter() {
            for (name, color) in [
                ("courbe CPU", t.cpu),
                ("courbe GPU", t.gpu),
                ("courbe RAM", t.ram),
                ("accent", t.accent),
                ("accent 2", t.accent2),
                ("texte secondaire", t.dim),
                ("jauge calme", t.low),
                ("jauge à fond", t.high),
            ] {
                let ratio = contrast(color, t.card);
                assert!(
                    ratio >= 4.5,
                    "{} : {name} trop peu contrasté ({ratio:.1})",
                    t.key
                );
            }
            assert!(contrast(t.text, t.card) >= 7.0, "{} : texte", t.key);
            for (a, b, name) in [
                (t.cpu, t.gpu, "CPU/GPU"),
                (t.cpu, t.ram, "CPU/RAM"),
                (t.gpu, t.ram, "GPU/RAM"),
            ] {
                assert!(distance(a, b) >= 90.0, "{} : {name} trop proches", t.key);
            }
        }
    }

    #[test]
    fn noms_et_cles_uniques() {
        for (i, a) in THEMES.iter().enumerate() {
            assert!(!a.label.is_empty());
            for b in &THEMES[i + 1..] {
                assert_ne!(a.key, b.key);
                assert_ne!(a.label, b.label);
            }
        }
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
            assert!(contrast(t.dim, t.bg) >= 4.5, "{} gris/fond", t.key);
        }
    }

    #[test]
    fn jauges_visibles_sur_la_carte() {
        // Les couleurs de jauge doivent se distinguer du fond de la carte.
        for t in &THEMES {
            for color in [t.low, t.mid, t.high, t.accent] {
                assert!(
                    contrast(color, t.card) >= 1.8,
                    "{} : jauge peu visible",
                    t.key
                );
            }
        }
    }
}
