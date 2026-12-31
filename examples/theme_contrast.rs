//! Mesure la lisibilité des couleurs de chaque thème (rapport de contraste WCAG).
//! Usage : cargo run --release --example theme_contrast

use eframe::egui::Color32;
use game_pulse::theme::THEMES;

fn channel(value: u8) -> f64 {
    let v = value as f64 / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn distance(a: Color32, b: Color32) -> f64 {
    let d = |x: u8, y: u8| (x as f64 - y as f64).powi(2);
    (d(a.r(), b.r()) + d(a.g(), b.g()) + d(a.b(), b.b())).sqrt()
}

fn main() {
    println!(
        "theme;courbe_cpu;courbe_gpu;courbe_ram;accent;accent2;haut;texte_secondaire;ecart_mini_entre_courbes"
    );
    for t in THEMES.iter() {
        let c = |col: Color32| contrast(col, t.card);
        let gap = distance(t.cpu, t.gpu)
            .min(distance(t.cpu, t.ram))
            .min(distance(t.gpu, t.ram));
        println!(
            "{};{:.1};{:.1};{:.1};{:.1};{:.1};{:.1};{:.1};{:.0}",
            t.key,
            c(t.cpu),
            c(t.gpu),
            c(t.ram),
            c(t.accent),
            c(t.accent2),
            c(t.high),
            c(t.dim),
            gap
        );
    }
}
