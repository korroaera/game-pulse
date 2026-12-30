//! Réglages d'affichage : tailles de fenêtre, fluidité, lissage et échelles automatiques.

/// Une taille de fenêtre : toute l'interface est agrandie ou réduite d'un coup.
#[derive(Clone, Copy, Debug)]
pub struct SizePreset {
    pub key: &'static str,
    pub label: &'static str,
    pub zoom: f32,
}

pub static SIZES: [SizePreset; 5] = [
    SizePreset {
        key: "small",
        label: "Petit",
        zoom: 0.85,
    },
    SizePreset {
        key: "normal",
        label: "Normal",
        zoom: 1.0,
    },
    SizePreset {
        key: "large",
        label: "Grand",
        zoom: 1.2,
    },
    SizePreset {
        key: "xlarge",
        label: "Très grand",
        zoom: 1.4,
    },
    SizePreset {
        key: "huge",
        label: "Géant",
        zoom: 1.65,
    },
];

pub const DEFAULT_SIZE: &str = "normal";

pub fn size_exists(key: &str) -> bool {
    SIZES.iter().any(|s| s.key == key)
}

pub fn size_preset(key: &str) -> &'static SizePreset {
    SIZES.iter().find(|s| s.key == key).unwrap_or(&SIZES[1])
}

/// Taille suivante (`step` = +1) ou précédente (`step` = -1), sans boucler.
pub fn step_size(key: &str, step: i32) -> &'static str {
    let current = SIZES.iter().position(|s| s.key == key).unwrap_or(1) as i32;
    let next = (current + step).clamp(0, SIZES.len() as i32 - 1);
    SIZES[next as usize].key
}

/// Une vitesse d'actualisation de l'affichage (images par seconde).
#[derive(Clone, Copy, Debug)]
pub struct FpsMode {
    pub key: &'static str,
    pub label: &'static str,
    pub fps: u32,
    pub hint: &'static str,
}

pub static FPS_MODES: [FpsMode; 3] = [
    FpsMode {
        key: "eco",
        label: "Éco",
        fps: 20,
        hint: "économise le processeur",
    },
    FpsMode {
        key: "smooth",
        label: "Fluide",
        fps: 30,
        hint: "recommandé",
    },
    FpsMode {
        key: "max",
        label: "Max",
        fps: 60,
        hint: "le plus doux",
    },
];

pub const DEFAULT_FPS: &str = "smooth";

pub fn fps_exists(key: &str) -> bool {
    FPS_MODES.iter().any(|m| m.key == key)
}

pub fn fps_mode(key: &str) -> &'static FpsMode {
    FPS_MODES
        .iter()
        .find(|m| m.key == key)
        .unwrap_or(&FPS_MODES[1])
}

/// Délai entre deux images pour une vitesse donnée.
pub fn frame_interval_ms(fps: u32) -> u64 {
    1000 / fps.clamp(5, 120) as u64
}

/// Zoom réellement appliqué : celui demandé, mais jamais au point que la fenêtre
/// (à sa taille de base) dépasse l'écran.
///
/// `base` : taille de base de la fenêtre. `monitor` : taille de l'écran, dans les mêmes unités.
pub fn effective_zoom(preset_zoom: f32, base: (f32, f32), monitor: Option<(f32, f32)>) -> f32 {
    let mut zoom = preset_zoom;
    if let Some((width, height)) = monitor {
        if base.0 > 0.0 && base.1 > 0.0 && width > 0.0 && height > 0.0 {
            let max_zoom = (width * 0.96 / base.0).min(height * 0.90 / base.1);
            zoom = zoom.min(max_zoom);
        }
    }
    zoom.clamp(0.6, 2.0)
}

/// Vitesse de rattrapage du lissage (plus petit = plus doux). Environ 0,6 s pour une grande variation.
const SMOOTH_RATE: f32 = 5.0;
/// Vitesse minimale (points par seconde) pour que la fin du mouvement ne traine pas.
const SMOOTH_MIN_SPEED: f32 = 14.0;

/// Un pas de lissage : rapproche `current` de `target` sans jamais le dépasser.
/// Le mouvement est un glissement continu (rapide au début, doux à la fin) :
/// un saut de 42 à 100 prend plusieurs images au lieu d'apparaitre d'un coup.
/// Renvoie exactement `target` quand l'écart devient invisible.
pub fn smooth_towards(current: f32, target: f32, dt: f32) -> f32 {
    let diff = target - current;
    if diff.abs() < 0.15 {
        return target;
    }
    let dt = dt.max(0.0);
    let eased = diff * (1.0 - (-dt * SMOOTH_RATE).exp());
    let floor = (SMOOTH_MIN_SPEED * dt).min(diff.abs()).copysign(diff);
    let step = if eased.abs() > floor.abs() {
        eased
    } else {
        floor
    };
    current + step
}
/// Zoom d'une fenêtre agrandie (plein écran) : toute l'interface grandit pour remplir l'écran.
///
/// `base` : taille de base de la vue. `window` : taille de la fenêtre, dans les mêmes unités.
pub fn maximized_zoom(base: (f32, f32), window: (f32, f32)) -> f32 {
    if base.0 <= 0.0 || base.1 <= 0.0 || window.0 <= 0.0 || window.1 <= 0.0 {
        return 1.0;
    }
    let zoom = (window.0 / base.0).min(window.1 / base.1).clamp(0.6, 3.0);
    // Arrondi au centième : évite de refaire le calcul pour un écart invisible.
    (zoom * 100.0).round() / 100.0
}

/// Plus petite valeur « ronde » (1, 2, 5 × 10^n) supérieure ou égale à `value`.
pub fn nice_ceiling(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 1.0;
    }
    let base = 10f64.powf(value.log10().floor());
    let mantissa = value / base;
    let nice = if mantissa <= 1.0 {
        1.0
    } else if mantissa <= 2.0 {
        2.0
    } else if mantissa <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * base
}

/// Échelle verticale du graphique réseau, en octets par seconde.
/// Au minimum 100 Kbit/s, avec un peu de marge au-dessus du pic.
pub fn net_axis_max(peak_bytes_per_s: f64) -> f64 {
    let bits = (peak_bytes_per_s.max(0.0) * 8.0 * 1.1).max(100_000.0);
    nice_ceiling(bits) / 8.0
}

/// L'échelle monte tout de suite quand le trafic augmente, et redescend doucement.
pub fn follow_scale(current: f32, target: f32, dt: f32) -> f32 {
    if target >= current {
        return target;
    }
    let next = current + (target - current) * (1.0 - (-dt.max(0.0) * 0.8).exp());
    next.max(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tailles() {
        let keys: Vec<&str> = SIZES.iter().map(|s| s.key).collect();
        assert_eq!(keys, ["small", "normal", "large", "xlarge", "huge"]);
        assert_eq!(size_preset("normal").zoom, 1.0);
        assert_eq!(size_preset("inconnue").key, "normal");
        assert!(size_exists("huge"));
        assert!(!size_exists("bizarre"));
        for pair in SIZES.windows(2) {
            assert!(
                pair[0].zoom < pair[1].zoom,
                "les tailles sont rangées par ordre"
            );
        }
    }

    #[test]
    fn changer_de_taille_sans_boucler() {
        assert_eq!(step_size("normal", 1), "large");
        assert_eq!(step_size("normal", -1), "small");
        assert_eq!(step_size("huge", 1), "huge");
        assert_eq!(step_size("small", -1), "small");
        assert_eq!(step_size("inconnue", 1), "large");
    }

    #[test]
    fn vitesses_d_affichage() {
        let keys: Vec<&str> = FPS_MODES.iter().map(|m| m.key).collect();
        assert_eq!(keys, ["eco", "smooth", "max"]);
        assert_eq!(fps_mode("max").fps, 60);
        assert_eq!(fps_mode("inconnu").key, "smooth");
        assert!(fps_exists("eco"));
        assert_eq!(frame_interval_ms(30), 33);
        assert_eq!(frame_interval_ms(60), 16);
        assert_eq!(frame_interval_ms(0), 200);
        assert_eq!(frame_interval_ms(100000), 8);
    }

    #[test]
    fn zoom_limite_par_l_ecran() {
        // Écran 2560x1400 : une fenêtre de 1200x830 peut être agrandie.
        assert_eq!(
            effective_zoom(1.4, (1200.0, 830.0), Some((2560.0, 1400.0))),
            1.4
        );
        // Écran 1366x768 : la fenêtre doit tenir.
        let z = effective_zoom(1.65, (1200.0, 830.0), Some((1366.0, 768.0)));
        assert!(1200.0 * z <= 1366.0 * 0.96 + 0.01);
        assert!(830.0 * z <= 768.0 * 0.90 + 0.01 || z == 0.6);
        // Sans information sur l'écran, le zoom demandé est gardé.
        assert_eq!(effective_zoom(1.2, (1000.0, 700.0), None), 1.2);
        // Toujours entre 0.6 et 2.0.
        assert_eq!(effective_zoom(5.0, (100.0, 100.0), None), 2.0);
        assert_eq!(effective_zoom(0.1, (100.0, 100.0), None), 0.6);
        assert_eq!(effective_zoom(1.0, (0.0, 0.0), Some((0.0, 0.0))), 1.0);
    }

    #[test]
    fn lissage_des_jauges() {
        let mut value = 0.0_f32;
        for _ in 0..300 {
            value = smooth_towards(value, 80.0, 0.03);
            assert!(value <= 80.0);
        }
        assert_eq!(value, 80.0, "arrive exactement sur la cible");
        let mut value = 100.0_f32;
        for _ in 0..300 {
            value = smooth_towards(value, 20.0, 0.03);
            assert!(value >= 20.0);
        }
        assert_eq!(value, 20.0);
        assert_eq!(smooth_towards(50.0, 50.1, 0.03), 50.1);
        let step = smooth_towards(0.0, 100.0, 0.03);
        assert!(step > 10.0 && step < 90.0);
        assert!(smooth_towards(0.0, 100.0, -1.0) >= 0.0);
    }

    #[test]
    fn saut_de_42_a_100_est_fluide() {
        // À 30 images par seconde, la première image ne doit pas sauter d'un coup.
        let first = smooth_towards(42.0, 100.0, 1.0 / 30.0);
        assert!(first > 42.0 && first < 54.0, "premier pas doux : {first}");
        let mut value = 42.0_f32;
        let mut frames = 0;
        let mut previous_step = f32::MAX;
        while value != 100.0 && frames < 300 {
            let next = smooth_towards(value, 100.0, 1.0 / 30.0);
            let step = next - value;
            assert!(
                step > 0.0 && step <= previous_step + 0.001,
                "ralentit sans reculer"
            );
            previous_step = step;
            value = next;
            frames += 1;
        }
        assert_eq!(value, 100.0);
        assert!(
            (10..=40).contains(&frames),
            "dure entre 0,3 s et 1,3 s : {frames} images"
        );
    }

    #[test]
    fn zoom_en_plein_ecran() {
        // Écran 2560x1440 : la hauteur limite le zoom.
        let z = maximized_zoom((1200.0, 830.0), (2560.0, 1440.0));
        assert!((z - 1.73).abs() < 0.001, "{z}");
        // Plus l'écran est grand, plus tout grandit, jusqu'à une limite.
        assert!(maximized_zoom((1200.0, 830.0), (1920.0, 1080.0)) < z);
        assert_eq!(maximized_zoom((1200.0, 830.0), (7680.0, 4320.0)), 3.0);
        // Écran plus petit que la vue de base : tout rétrécit pour tenir.
        assert!(maximized_zoom((1200.0, 830.0), (800.0, 600.0)) < 1.0);
        assert_eq!(maximized_zoom((1200.0, 830.0), (10.0, 10.0)), 0.6);
        // Valeurs absurdes : zoom neutre.
        assert_eq!(maximized_zoom((0.0, 830.0), (2560.0, 1440.0)), 1.0);
        assert_eq!(maximized_zoom((1200.0, 830.0), (0.0, 0.0)), 1.0);
    }

    #[test]
    fn valeurs_rondes() {
        assert_eq!(nice_ceiling(0.7), 1.0);
        assert_eq!(nice_ceiling(1.0), 1.0);
        assert_eq!(nice_ceiling(130.0), 200.0);
        assert_eq!(nice_ceiling(250.0), 500.0);
        assert_eq!(nice_ceiling(700.0), 1000.0);
        assert_eq!(nice_ceiling(0.0), 1.0);
        assert_eq!(nice_ceiling(f64::NAN), 1.0);
        assert_eq!(nice_ceiling(-4.0), 1.0);
    }

    #[test]
    fn echelle_du_reseau() {
        // Trafic quasi nul : 100 Kbit/s au minimum.
        assert_eq!(net_axis_max(0.0), 12_500.0);
        assert_eq!(net_axis_max(100.0), 12_500.0);
        // 6 Ko/s = 48 Kbit/s : toujours 100 Kbit/s.
        assert_eq!(net_axis_max(6000.0), 12_500.0);
        // 1 Mo/s = 8 Mbit/s (+10 %) : 10 Mbit/s.
        assert_eq!(net_axis_max(1_000_000.0), 1_250_000.0);
        // L'échelle est toujours au-dessus du pic.
        for peak in [1.0, 5000.0, 123_456.0, 9_999_999.0, 1.0e9] {
            assert!(net_axis_max(peak) >= peak, "{peak}");
        }
    }

    #[test]
    fn echelle_qui_redescend_doucement() {
        assert_eq!(follow_scale(10.0, 50.0, 0.03), 50.0);
        let down = follow_scale(100.0, 10.0, 0.03);
        assert!(down < 100.0 && down > 10.0);
        let mut value = 100.0_f32;
        for _ in 0..2000 {
            value = follow_scale(value, 10.0, 0.03);
            assert!(value >= 10.0);
        }
        assert!(value < 10.5);
    }
}
