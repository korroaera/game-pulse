//! Fenêtre principale : barre de titre, 9 vues, panneaux de choix, overlay.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind,
    Ui, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel, pos2, vec2,
};

use crate::display::{self, FPS_MODES, SIZES};
use crate::fans::{self, FanController, FanMode, NvmlFans};
use crate::hardware::HardwareInfo;
use crate::history::{self, CsvRecorder, History, Series};
use crate::layouts::{self, Arrangement, LAYOUTS, LayoutInfo, SectionSpec, TitlePlan};
use crate::sampler::{self, HISTORY_SECONDS, Sampler};
use crate::sensors::{
    ProcInfo, Sample, diagnose, format_bitrate, format_rate, now_unix, short_gpu_name,
};
use crate::settings::{self, Settings};
use crate::theme::{self, THEMES, Theme, load_color, temp_color, with_alpha};
use crate::updater::{self, UpdateState, Updates};
use crate::widgets::{
    Axis, Gauge, GraphSeries, GraphView, Pill, WinIcon, bold, draw_card, draw_cell_frame,
    draw_chip, draw_fps_cell, draw_gauge, draw_graph, draw_layout_thumbnail, draw_popup_panel,
    draw_process_list, draw_size_cell, draw_spaced, draw_theme_swatch, fit_font, font,
    gradient_background, icon_button, pill_button, pill_width, text_width,
};
use crate::window_fx;
use crate::{APP_NAME, VERSION};

const RECORD_EVERY_SECONDS: f64 = 1.0;
const GAUGE_TITLES: [&str; 5] = ["CPU", "GPU", "RAM", "VRAM (GPU)", "TEMP GPU"];
const GAUGE_UNITS: [&str; 5] = ["%", "%", "%", "%", "°C"];
const CHIP_TITLES: [&str; 8] = [
    "PUISSANCE GPU",
    "FRÉQ. GPU",
    "VENTILATEUR",
    "FRÉQ. CPU",
    "TEMP CPU",
    "DISQUE",
    "NET REÇU",
    "NET ENVOI",
];
const OVERLAY_SIZE: [f32; 2] = [210.0, 150.0];
const BUTTON_GAP: f32 = 8.0;
/// Place réservée à gauche du logo pour le bouton du menu (trois traits).
const MENU_SPACE: f32 = 38.0;
/// Taille minimale de la fenêtre sur la page Ventilateurs (en points, avant zoom).
const FANS_MIN_SIZE: (f32, f32) = (680.0, 800.0);
const LOGO_TEXT: &str = "GAME PULSE";

static SELFTEST_OK: AtomicBool = AtomicBool::new(false);
/// Démarrer directement sur la page Ventilateurs (après une relance en administrateur).
static START_ON_FANS: AtomicBool = AtomicBool::new(false);

/// Ce qui est affiché, calculé à partir de la dernière mesure.
struct View {
    values: [Option<f32>; 5],
    subtitles: [String; 5],
    names: [String; 5],
    chips: [String; 8],
    chip_titles: [&'static str; 8],
    diag: String,
    diag_color: Color32,
    net_name: String,
    net_down: String,
    net_up: String,
}

/// Une ligne de l'overlay : nom, texte, couleur.
type OverlayRow = (&'static str, String, Color32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PopupKind {
    Theme,
    Layout,
    Size,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Popup(PopupKind),
    Pin,
    Overlay,
    Rec,
    Minimize,
    Close,
    Sessions,
    Menu,
    Update,
}

/// Page affichée dans la fenêtre, choisie dans le menu à gauche (bouton à trois traits).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    /// L'affichage habituel : jauges, courbes, processus.
    Dashboard,
    /// Page du contrôle des ventilateurs (vide pour l'instant).
    Fans,
}

/// Les pages du menu, dans l'ordre d'affichage.
const PAGES: [(Page, &str); 2] = [
    (Page::Dashboard, "TABLEAU DE BORD"),
    (Page::Fans, "VENTILATEURS"),
];

/// Ce que l'utilisateur a choisi dans un panneau.#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Choice {
    Theme(&'static str),
    Layout(&'static str),
    Size(&'static str),
    Fps(&'static str),
}

/// Ce que l'utilisateur a demandé sur la page Ventilateurs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FanAction {
    Apply,
    Auto,
    Restart,
}

struct SelfTest {
    report: PathBuf,
}

pub struct GamePulse {
    settings: Settings,
    settings_path: PathBuf,
    theme: &'static Theme,
    layout: &'static LayoutInfo,
    history: History,
    recorder: CsvRecorder,
    /// Matériel du PC (nom du processeur, type de mémoire vive), lu une fois au démarrage.
    hardware: HardwareInfo,
    sampler: Sampler,
    last: Option<Sample>,
    top: Vec<ProcInfo>,
    received: u64,
    status: String,
    last_record: f64,
    overlay_open: bool,
    overlay_start: Option<Pos2>,
    selftest: Option<SelfTest>,
    started: Instant,
    /// Valeurs affichées des 5 jauges (elles glissent vers la vraie valeur).
    shown: [f32; 5],
    moving: bool,
    /// Zoom pour lequel la fenêtre de l'overlay a été dimensionnée.
    overlay_zoom: f32,
    /// Images restantes pendant lesquelles on renvoie la taille à l'overlay après un changement de zoom.
    overlay_fix: u8,
    /// Images pendant lesquelles la position de l'overlay n'est pas enregistree (zoom en cours de changement).
    overlay_hold: u8,
    /// Position donnee a la fenetre a sa creation : elle ne doit plus changer ensuite, sinon egui deplace la fenetre avec l'ancien zoom et elle sort de l'ecran.
    overlay_builder_pos: Option<Pos2>,
    /// Images dessinées depuis l'ouverture de l'overlay : la fenêtre reste cachée au début
    /// pour ne pas montrer un rectangle blanc avant sa première image.
    overlay_age: u8,
    last_frame: Instant,
    /// Haut du graphique réseau, en octets par seconde.
    net_scale: f32,
    popup: Option<PopupKind>,
    popup_scroll: f32,
    /// Zoom réellement appliqué à l'interface.
    zoom: f32,
    /// Taille de l'écran (dans les mêmes unités que la taille de la fenêtre).
    monitor: Option<(f32, f32)>,
    fit_done: bool,
    /// Images à attendre avant d'envoyer la taille de la fenêtre (le zoom doit être actif).
    resize_wait: u8,
    /// Essais déjà faits pour sortir du mode agrandi avant de changer la taille.
    unmaximize_tries: u8,
    /// La fenêtre était agrandie à l'image précédente (pour revenir à la taille choisie ensuite).
    was_maximized: bool,
    /// Page affichée.
    page: Page,
    /// Le menu de gauche est ouvert.
    menu_open: bool,
    /// L'ombre Windows de la fenêtre principale a été retirée.
    shadow_done: bool,
    /// Idem pour la fenêtre de l'overlay (recommencé à chaque ouverture).
    overlay_shadow_done: bool,
    /// Redimensionnement en cours (bords et coins de la fenêtre principale).
    resize_drag: Option<window_fx::ResizeDrag>,
    /// Contrôle du ventilateur de la carte graphique (None : pas de carte NVIDIA avec ventilateur).
    fans: Option<FanController<NvmlFans>>,
    /// Vitesse choisie sur le curseur, en pourcentage.
    fan_target: u32,
    /// Processus de garde, lancé pendant un réglage manuel.
    fan_guard: Option<std::process::Child>,
    fan_tick: Instant,
    /// Message d'information de la page Ventilateurs.
    fan_note: String,
    /// Le programme tourne avec les droits administrateur.
    elevated: bool,
    /// Verification des mises a jour, telechargement et installation.
    updates: Updates,
}

impl GamePulse {
    fn new(
        cc: &eframe::CreationContext<'_>,
        settings: Settings,
        settings_path: PathBuf,
        selftest: Option<SelfTest>,
    ) -> Self {
        setup_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let layout = layouts::get(&settings.layout);
        let zoom =
            display::effective_zoom(display::size_preset(&settings.size).zoom, layout.size, None);
        cc.egui_ctx.set_zoom_factor(zoom);
        let ctx = cc.egui_ctx.clone();
        let sampler = Sampler::start(move || ctx.request_repaint());
        Self {
            theme: theme::get(&settings.theme),
            layout,
            overlay_open: settings.overlay,
            overlay_start: None,
            history: History::new(sampler::history_len()),
            recorder: CsvRecorder::new(history::default_record_folder()),
            hardware: HardwareInfo::detect(),
            sampler,
            last: None,
            top: Vec::new(),
            received: 0,
            status: String::new(),
            last_record: 0.0,
            settings,
            settings_path,
            selftest,
            started: Instant::now(),
            shown: [0.0; 5],
            moving: false,
            overlay_zoom: 0.0,
            overlay_fix: 0,
            overlay_hold: 0,
            overlay_builder_pos: None,
            overlay_age: 0,
            last_frame: Instant::now(),
            net_scale: display::net_axis_max(0.0) as f32,
            popup: None,
            popup_scroll: 0.0,
            zoom,
            monitor: None,
            fit_done: false,
            resize_wait: 0,
            unmaximize_tries: 0,
            was_maximized: false,
            page: if START_ON_FANS.load(Ordering::Relaxed) {
                Page::Fans
            } else {
                Page::Dashboard
            },
            menu_open: false,
            shadow_done: false,
            overlay_shadow_done: false,
            resize_drag: None,
            fans: NvmlFans::new().map(FanController::new),
            fan_target: 50,
            fan_guard: None,
            fan_tick: Instant::now(),
            fan_note: String::new(),
            elevated: fans::is_elevated(),
            updates: Updates::new(),
        }
    }

    fn save_settings(&self) {
        let _ = settings::save(&self.settings, &self.settings_path);
    }

    fn apply_sample(&mut self, sample: Sample) {
        self.received += 1;
        self.history.push(&sample);
        if let Some(top) = &sample.top {
            self.top = top.clone();
        }
        if self.recorder.recording() {
            if sample.timestamp - self.last_record >= RECORD_EVERY_SECONDS {
                self.last_record = sample.timestamp;
                self.recorder.write(&sample);
            }
            self.status = format!("REC  {}", history::format_duration(self.recorder.elapsed()));
        }
        self.last = Some(sample);
    }

    // ----- réglages -----

    fn set_theme(&mut self, key: &str) {
        self.theme = theme::get(key);
        self.settings.theme = self.theme.key.to_string();
        self.save_settings();
    }

    fn set_layout(&mut self, key: &str, ctx: &egui::Context) {
        self.layout = layouts::get(key);
        self.settings.layout = self.layout.key.to_string();
        self.apply_window_size(ctx);
        self.save_settings();
    }

    fn set_size(&mut self, key: &str, ctx: &egui::Context) {
        self.settings.size = display::size_preset(key).key.to_string();
        self.apply_window_size(ctx);
        self.save_settings();
    }

    fn set_fps(&mut self, key: &str) {
        self.settings.fps = display::fps_mode(key).key.to_string();
        self.save_settings();
    }

    /// Taille de base et taille minimale de la fenêtre pour la page affichée.
    fn page_sizes(&self) -> ((f32, f32), (f32, f32)) {
        let (w, h) = self.layout.size;
        let (min_w, min_h) = self.layout.min_size;
        match self.page {
            Page::Dashboard => ((w, h), (min_w, min_h)),
            Page::Fans => (
                (w.max(FANS_MIN_SIZE.0), h.max(FANS_MIN_SIZE.1)),
                (min_w.max(FANS_MIN_SIZE.0), min_h.max(FANS_MIN_SIZE.1)),
            ),
        }
    }

    /// Applique le zoom, puis (à l'image suivante) la taille de la fenêtre.
    fn apply_window_size(&mut self, ctx: &egui::Context) {
        let preset = display::size_preset(&self.settings.size);
        self.zoom = display::effective_zoom(preset.zoom, self.page_sizes().0, self.monitor);
        ctx.set_zoom_factor(self.zoom);
        self.resize_wait = 2;
        ctx.request_repaint();
    }

    fn send_window_size(&self, ctx: &egui::Context) {
        let ((w, h), (min_w, min_h)) = self.page_sizes();
        // Les tailles sont en « points egui » : le zoom est déjà pris en compte par la fenêtre.
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(min_w, min_h)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
    }

    fn step_size(&mut self, step: i32, ctx: &egui::Context) {
        let next = display::step_size(&self.settings.size, step);
        if next != self.settings.size {
            self.set_size(next, ctx);
        }
    }

    fn toggle_pin(&mut self, ctx: &egui::Context) {
        self.settings.always_on_top = !self.settings.always_on_top;
        let level = if self.settings.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        self.save_settings();
    }

    fn toggle_overlay(&mut self) {
        self.overlay_open = !self.overlay_open;
        self.overlay_shadow_done = false;
        self.overlay_age = 0;
        if self.overlay_open {
            self.overlay_start = None;
            self.overlay_builder_pos = None;
            self.overlay_hold = 0;
        }
        self.settings.overlay = self.overlay_open;
        self.save_settings();
    }

    fn toggle_popup(&mut self, kind: PopupKind) {
        self.popup = if self.popup == Some(kind) {
            None
        } else {
            Some(kind)
        };
        self.popup_scroll = 0.0;
        self.menu_open = false;
    }

    fn toggle_recording(&mut self) {
        if self.recorder.recording() {
            if let Some(summary) = self.recorder.stop() {
                self.status = history::describe(&summary);
            }
        } else {
            match self.recorder.start() {
                Ok(_) => {
                    self.last_record = 0.0;
                    self.status = "REC démarré".to_string();
                }
                Err(error) => self.status = format!("Enregistrement impossible : {error}"),
            }
        }
    }

    fn open_folder(&mut self) {
        let folder = self.recorder.folder().to_path_buf();
        let opened = std::fs::create_dir_all(&folder)
            .and_then(|_| std::process::Command::new("explorer").arg(&folder).spawn());
        if let Err(error) = opened {
            self.status = format!("Impossible d'ouvrir le dossier : {error}");
        }
    }

    /// Clic sur le bouton de mise a jour (ou touche U) : installe la version proposee,
    /// ou cherche une nouvelle version s'il n'y en a pas.
    fn update_action(&mut self, ctx: &egui::Context) {
        match self.updates.state() {
            UpdateState::Available(_) => {
                if updater::is_installed() {
                    self.updates.start_download(ctx);
                } else {
                    // Version portable : elle ne s'installe pas toute seule, on ouvre la page de la version.
                    let url = self.updates.page_url().to_string();
                    let _ = std::process::Command::new("explorer").arg(url).spawn();
                    self.updates.set_notice(
                        "Page de la nouvelle version ouverte : télécharge GamePulse-Portable.exe.",
                    );
                }
            }
            UpdateState::None => self.updates.start_check(ctx, true),
            _ => {}
        }
    }

    /// Verifications automatiques ; lance l'installateur quand il est telecharge et verifie.
    fn tick_updates(&mut self, ctx: &egui::Context) {
        let auto = self.settings.check_updates && self.selftest.is_none();
        self.updates.tick(ctx, auto);
        if let Some(path) = self.updates.take_ready() {
            if updater::dry_run() {
                self.updates.dry_run_done();
            } else {
                match updater::launch_installer(&path) {
                    Ok(()) => {
                        self.save_settings();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    Err(error) => self.updates.launch_failed(error.to_string()),
                }
            }
        }
    }

    fn apply_choice(&mut self, choice: Choice, ctx: &egui::Context) {
        match choice {
            Choice::Theme(key) => self.set_theme(key),
            Choice::Layout(key) => self.set_layout(key, ctx),
            Choice::Size(key) => self.set_size(key, ctx),
            Choice::Fps(key) => self.set_fps(key),
        }
    }

    // ----- état de la fenêtre -----

    fn update_environment(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            // La taille de l'écran est donnée en points egui : on revient aux unités natives.
            self.monitor = Some((m.x * zoom, m.y * zoom));
        }
        let maximized = ctx.input(|i| {
            i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
        });
        if !maximized {
            // La position d'une fenêtre agrandie n'est pas celle qu'on veut retrouver au prochain lancement.
            if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
                self.settings.window_pos =
                    Some([(rect.min.x * zoom) as i32, (rect.min.y * zoom) as i32]);
            }
        }
        // Ombre et liseré noir de Windows : retirés dès que la fenêtre existe.
        if !self.shadow_done {
            if let Some(window) = window_fx::own_window(APP_NAME) {
                self.shadow_done = window_fx::clean_edges(window);
            }
        }
        if !self.fit_done && self.monitor.is_some() {
            self.fit_done = true;
            self.apply_window_size(ctx);
        }
        if self.resize_wait > 0 {
            self.resize_wait -= 1;
            if self.resize_wait == 0 {
                // Une fenêtre agrandie reprendrait son ancienne taille juste après le réglage :
                // on la remet d'abord en taille normale, puis on envoie la nouvelle taille.
                let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
                if maximized && self.unmaximize_tries < 30 {
                    self.unmaximize_tries += 1;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                    self.resize_wait = 2;
                } else {
                    self.unmaximize_tries = 0;
                    self.send_window_size(ctx);
                }
            }
            ctx.request_repaint();
        }
        // Plein écran : toute l'interface grandit pour remplir l'écran, sans rien demander.
        if maximized {
            if self.resize_wait == 0 {
                // Taille de la fenêtre en unités natives, calculée avec les valeurs de la même image.
                let (width, height) = ctx.input(|i| {
                    let native = i.viewport().native_pixels_per_point.unwrap_or(1.0).max(0.1);
                    let size = i.viewport_rect().size() * i.pixels_per_point() / native;
                    (size.x, size.y)
                });
                let target = display::maximized_zoom(self.page_sizes().0, (width, height));
                if (target - self.zoom).abs() > 0.005 {
                    self.zoom = target;
                    ctx.set_zoom_factor(target);
                    ctx.request_repaint();
                }
            }
            self.was_maximized = true;
        } else if self.was_maximized {
            // De retour en fenêtre normale : on retrouve la taille choisie.
            self.was_maximized = false;
            self.apply_window_size(ctx);
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let typed = |key: Key| ctx.input(|i| i.key_pressed(key) && !i.modifiers.command);
        if typed(Key::Escape) {
            self.popup = None;
            self.menu_open = false;
        }
        if typed(Key::T) {
            self.toggle_popup(PopupKind::Theme);
        }
        if typed(Key::V) {
            self.toggle_popup(PopupKind::Layout);
        }
        if typed(Key::S) {
            self.toggle_popup(PopupKind::Size);
        }
        if typed(Key::P) {
            self.toggle_pin(ctx);
        }
        if typed(Key::O) {
            self.toggle_overlay();
        }
        if typed(Key::R) {
            self.toggle_recording();
        }
        if typed(Key::U) {
            self.update_action(ctx);
        }
        if typed(Key::Plus) || typed(Key::Equals) {
            self.step_size(1, ctx);
        }
        if typed(Key::Minus) {
            self.step_size(-1, ctx);
        }
    }

    /// Fait glisser les jauges vers leur nouvelle valeur et suit l'échelle du réseau.
    fn smooth(&mut self, view: &View, now: f64) {
        let instant = Instant::now();
        let dt = instant
            .duration_since(self.last_frame)
            .as_secs_f32()
            .min(0.1);
        self.last_frame = instant;
        let mut moving = false;
        for i in 0..5 {
            let target = view.values[i].unwrap_or(0.0);
            let next = display::smooth_towards(self.shown[i], target, dt);
            if next != target {
                moving = true;
            }
            self.shown[i] = next;
        }
        self.moving = moving;
        let peak = self
            .history
            .peak(Series::NetDown, now, HISTORY_SECONDS as f64)
            .max(
                self.history
                    .peak(Series::NetUp, now, HISTORY_SECONDS as f64),
            );
        let target = display::net_axis_max(peak as f64) as f32;
        self.net_scale = display::follow_scale(self.net_scale, target, dt);
    }

    // ----- contenu affiché -----

    fn build_view(&self) -> View {
        let theme = self.theme;
        let Some(sample) = &self.last else {
            return View {
                values: [None; 5],
                subtitles: Default::default(),
                names: Default::default(),
                chips: std::array::from_fn(|_| "--".to_string()),
                chip_titles: CHIP_TITLES,
                diag: "En attente des mesures…".to_string(),
                diag_color: theme.dim,
                net_name: "Réseau".to_string(),
                net_down: String::new(),
                net_up: String::new(),
            };
        };
        let gpu = sample.gpu.as_ref();
        let cpu_temp = sample.cpu_temp;
        let opt = |value: Option<f32>, unit: &str| match value {
            Some(v) => format!("{:.0} {}", v, unit),
            None => "--".to_string(),
        };
        let values = [
            Some(sample.cpu_pct),
            gpu.and_then(|g| g.load_pct),
            Some(sample.ram_pct),
            gpu.and_then(|g| g.vram_pct()),
            gpu.and_then(|g| g.temp_c),
        ];
        let subtitles = [
            match (sample.cpu_ghz, cpu_temp) {
                (Some(g), Some(t)) => format!("{:.1} GHz · {}", g, t.label_text()),
                (Some(g), None) => format!("{:.1} GHz", g),
                (None, Some(t)) => t.label_text(),
                (None, None) => String::new(),
            },
            match gpu {
                Some(g) => g.temp_c.map(|t| format!("{:.0} °C", t)).unwrap_or_default(),
                None => "carte graphique non détectée".to_string(),
            },
            format!("{:.1} / {:.0} Go", sample.ram_used_gb, sample.ram_total_gb),
            match gpu.and_then(|g| g.vram_used_mb.zip(g.vram_total_mb)) {
                Some((used, total)) => format!("{:.0} / {:.0} Mo", used, total),
                None => String::new(),
            },
            String::new(),
        ];
        let names = [
            self.hardware.cpu_name.clone().unwrap_or_default(),
            gpu.map(|g| short_gpu_name(&g.name)).unwrap_or_default(),
            self.hardware.ram.label().unwrap_or_default(),
            String::new(),
            String::new(),
        ];
        let net_down = format_bitrate(sample.net_down_bps);
        let net_up = format_bitrate(sample.net_up_bps);
        let chips = [
            match gpu.and_then(|g| {
                g.power_w
                    .map(|w| format!("{:.0} W", w))
                    .or_else(|| g.power_tdp_pct.map(|p| format!("{:.0} % TDP", p)))
            }) {
                Some(text) => text,
                None => "--".to_string(),
            },
            opt(gpu.and_then(|g| g.clock_mhz), "MHz"),
            opt(gpu.and_then(|g| g.fan_pct), "%"),
            sample
                .cpu_ghz
                .map(|g| format!("{:.2} GHz", g))
                .unwrap_or_else(|| "--".to_string()),
            cpu_temp
                .map(|t| t.text())
                .unwrap_or_else(|| "--".to_string()),
            format_rate(sample.disk_read_bps + sample.disk_write_bps),
            net_down.clone(),
            net_up.clone(),
        ];
        let mut chip_titles = CHIP_TITLES;
        if let Some(t) = cpu_temp {
            chip_titles[4] = t.chip_title();
        }
        let notes = diagnose(sample);
        let (diag, diag_color) = if !notes.is_empty() {
            (
                notes
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("   •   "),
                theme.high,
            )
        } else if sample.gpu.is_none() {
            (
         "Carte graphique non détectée : seules les mesures du processeur, de la mémoire et du réseau sont disponibles."
      .to_string(),
  theme.dim,
     )
        } else {
            (
                "Tout va bien : aucun point faible détecté.".to_string(),
                theme.accent,
            )
        };
        View {
            values,
            subtitles,
            names,
            chips,
            chip_titles,
            diag,
            diag_color,
            net_name: sample
                .net_name
                .clone()
                .unwrap_or_else(|| "Réseau".to_string()),
            net_down,
            net_up,
        }
    }

    fn overlay_rows(&self) -> Vec<OverlayRow> {
        let theme = self.theme;
        let Some(sample) = &self.last else {
            return ["CPU", "GPU", "RAM", "VRAM (GPU)", "NET"]
                .iter()
                .map(|name| (*name, "--".to_string(), theme.dim))
                .collect();
        };
        let gpu = sample.gpu.as_ref();
        let gpu_load = gpu.and_then(|g| g.load_pct);
        let gpu_temp = gpu.and_then(|g| g.temp_c);
        let gpu_text = match (gpu_load, gpu_temp) {
            (Some(load), Some(temp)) => format!("{:.0}%  {:.0}°C", load, temp),
            (Some(load), None) => format!("{:.0}%", load),
            _ => "N/A".to_string(),
        };
        let gpu_color = match (gpu_load, gpu_temp) {
            (Some(load), Some(temp)) if load < 90.0 => temp_color(temp, theme),
            (Some(load), _) => load_color(load, theme),
            _ => theme.dim,
        };
        let vram = gpu.and_then(|g| g.vram_pct());
        let (cpu_text, cpu_color) = match sample.cpu_temp {
            Some(t) => (
                format!("{:.0}%  {}", sample.cpu_pct, t.short_text()),
                if t.is_sensor() && sample.cpu_pct < 90.0 {
                    temp_color(t.celsius, theme)
                } else {
                    load_color(sample.cpu_pct, theme)
                },
            ),
            None => (
                format!("{:.0}%", sample.cpu_pct),
                load_color(sample.cpu_pct, theme),
            ),
        };
        vec![
            ("CPU", cpu_text, cpu_color),
            ("GPU", gpu_text, gpu_color),
            (
                "RAM",
                format!("{:.0}%", sample.ram_pct),
                load_color(sample.ram_pct, theme),
            ),
            (
                "VRAM (GPU)",
                vram.map(|v| format!("{:.0}%", v))
                    .unwrap_or_else(|| "N/A".to_string()),
                vram.map(|v| load_color(v, theme)).unwrap_or(theme.dim),
            ),
            ("NET", format_bitrate(sample.net_down_bps), theme.accent),
        ]
    }

    // ----- barre de titre -----

    fn title_pills(&self) -> [(Pill<'static>, Action); 6] {
        let open = self.popup;
        [
            (
                Pill {
                    id: "theme",
                    label: "THÈME",
                    tooltip: "Choisir les couleurs (raccourci : T)",
                    checked: open == Some(PopupKind::Theme),
                    danger: false,
                    dot: false,
                },
                Action::Popup(PopupKind::Theme),
            ),
            (
                Pill {
                    id: "layout",
                    label: "VUE",
                    tooltip: "Choisir la disposition (raccourci : V)",
                    checked: open == Some(PopupKind::Layout),
                    danger: false,
                    dot: false,
                },
                Action::Popup(PopupKind::Layout),
            ),
            (
                Pill {
                    id: "size",
                    label: "TAILLE",
                    tooltip: "Taille de la fenêtre et fluidité (raccourcis : S, + et -)",
                    checked: open == Some(PopupKind::Size),
                    danger: false,
                    dot: false,
                },
                Action::Popup(PopupKind::Size),
            ),
            (
                Pill {
                    id: "pin",
                    label: "ÉPINGLER",
                    tooltip: "Garde cette fenêtre au premier plan (raccourci : P)",
                    checked: self.settings.always_on_top,
                    danger: false,
                    dot: false,
                },
                Action::Pin,
            ),
            (
                Pill {
                    id: "overlay",
                    label: "OVERLAY",
                    tooltip: "Petit affichage transparent au-dessus du jeu, double-clic pour le fermer (raccourci : O)",
                    checked: self.overlay_open,
                    danger: false,
                    dot: false,
                },
                Action::Overlay,
            ),
            (
                Pill {
                    id: "rec",
                    label: "REC",
                    tooltip: "Enregistre les mesures dans un fichier CSV (raccourci : R)",
                    checked: self.recorder.recording(),
                    danger: true,
                    dot: true,
                },
                Action::Rec,
            ),
        ]
    }

    fn draw_title_bar(
        &self,
        ui: &Ui,
        ctx: &egui::Context,
        title: Rect,
        plan: &TitlePlan,
        widths: &[f32],
        actions: &mut Vec<Action>,
    ) {
        let theme = self.theme;
        let painter = ui.painter();
        let drag = ui.interact(
            title,
            ui.scope_id().with("titlebar"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let cy = title.min.y + layouts::TITLE_ROW / 2.0;
        let origin = pos2(title.min.x + 4.0 + MENU_SPACE, cy);
        let logo_font = font(24.0);
        let glow = with_alpha(theme.accent, 34);
        for (dx, dy) in [(-1.5_f32, -1.5_f32), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
            draw_spaced(
                painter,
                origin + vec2(dx, dy),
                LOGO_TEXT,
                &logo_font,
                glow,
                3.0,
                false,
            );
        }
        let width = draw_spaced(
            painter,
            origin,
            LOGO_TEXT,
            &logo_font,
            theme.accent,
            3.0,
            true,
        );
        painter.text(
            pos2(origin.x + width + 10.0, cy + 7.0),
            Align2::LEFT_CENTER,
            format!("v{}", crate::updater::short_version(VERSION)),
            font(11.0),
            theme.dim,
        );

        let close = Rect::from_center_size(pos2(title.max.x - 15.0, cy), vec2(30.0, 30.0));
        let minimize = Rect::from_center_size(pos2(title.max.x - 53.0, cy), vec2(30.0, 30.0));
        if icon_button(ui, close, theme, "close", WinIcon::Close).clicked() {
            actions.push(Action::Close);
        }
        if icon_button(ui, minimize, theme, "min", WinIcon::Minimize).clicked() {
            actions.push(Action::Minimize);
        }
        let menu = Rect::from_center_size(pos2(title.min.x + 17.0, cy), vec2(30.0, 30.0));
        if icon_button(ui, menu, theme, "menu", WinIcon::Menu).clicked() {
            actions.push(Action::Menu);
        }

        let pills = self.title_pills();
        if plan.single_row {
            let mut x = minimize.min.x - 14.0;
            for (index, (pill, action)) in pills.iter().enumerate().rev() {
                let w = widths[index];
                let rect = Rect::from_min_size(pos2(x - w, cy - 15.0), vec2(w, 30.0));
                x -= w + BUTTON_GAP;
                if pill_button(ui, rect, theme, pill).clicked() {
                    actions.push(*action);
                }
            }
        } else {
            for (row_index, row) in plan.rows.iter().enumerate() {
                let y = title.min.y
                    + layouts::TITLE_ROW
                    + layouts::TITLE_EXTRA_ROW * row_index as f32
                    + layouts::TITLE_EXTRA_ROW / 2.0;
                let mut x = title.min.x;
                for index in row {
                    let w = widths[*index];
                    let rect = Rect::from_min_size(pos2(x, y - 15.0), vec2(w, 30.0));
                    x += w + BUTTON_GAP;
                    let (pill, action) = &pills[*index];
                    if pill_button(ui, rect, theme, pill).clicked() {
                        actions.push(*action);
                    }
                }
            }
        }
    }

    // ----- corps de la fenêtre -----

    fn draw_body(&self, ui: &Ui, arrangement: &Arrangement, view: &View, now: f64) {
        let theme = self.theme;
        let painter = ui.painter();

        for (i, rect) in arrangement.gauges.iter().enumerate().take(5) {
            draw_card(painter, *rect, theme, 22.0);
            let gauge = Gauge {
                title: GAUGE_TITLES[i],
                unit: GAUGE_UNITS[i],
                value: view.values[i],
                shown: self.shown[i],
                maximum: 100.0,
                subtitle: &view.subtitles[i],
                name: &view.names[i],
                is_temperature: i == 4,
            };
            draw_gauge(painter, *rect, theme, &gauge);
        }

        let span = HISTORY_SECONDS as f64;
        if let Some(rect) = arrangement.perf {
            draw_card(painter, rect, theme, 22.0);
            let last = |s: Series| self.history.series(s).back().copied().unwrap_or(0.0);
            let series = [
                GraphSeries {
                    label: "CPU",
                    value_text: format!("{:.0}%", last(Series::Cpu)),
                    color: theme.cpu,
                    values: self.history.series(Series::Cpu),
                },
                GraphSeries {
                    label: "GPU",
                    value_text: format!("{:.0}%", last(Series::Gpu)),
                    color: theme.gpu,
                    values: self.history.series(Series::Gpu),
                },
                GraphSeries {
                    label: "RAM",
                    value_text: format!("{:.0}%", last(Series::Ram)),
                    color: theme.ram,
                    values: self.history.series(Series::Ram),
                },
            ];
            let graph = GraphView {
                times: self.history.times(),
                now,
                span,
                y_max: 100.0,
                axis: Axis::Percent,
                caption: "2 dernières minutes",
            };
            draw_graph(
                painter,
                rect.shrink2(vec2(12.0, 6.0)),
                theme,
                &graph,
                &series,
            );
        }

        if let Some(rect) = arrangement.net {
            draw_card(painter, rect, theme, 22.0);
            let series = [
                GraphSeries {
                    label: "Reçu",
                    value_text: view.net_down.clone(),
                    color: theme.accent,
                    values: self.history.series(Series::NetDown),
                },
                GraphSeries {
                    label: "Envoyé",
                    value_text: view.net_up.clone(),
                    color: theme.accent2,
                    values: self.history.series(Series::NetUp),
                },
            ];
            let graph = GraphView {
                times: self.history.times(),
                now,
                span,
                y_max: self.net_scale,
                axis: Axis::Bitrate,
                caption: &view.net_name,
            };
            draw_graph(
                painter,
                rect.shrink2(vec2(12.0, 6.0)),
                theme,
                &graph,
                &series,
            );
        }

        if let Some(rect) = arrangement.procs {
            draw_card(painter, rect, theme, 22.0);
            bold(
                painter,
                pos2(rect.min.x + 16.0, rect.min.y + 20.0),
                Align2::LEFT_CENTER,
                "TOP PROCESSUS (CPU)",
                font(12.0),
                theme.dim,
            );
            let list = Rect::from_min_max(
                pos2(rect.min.x + 14.0, rect.min.y + 40.0),
                pos2(rect.max.x - 14.0, rect.max.y - 10.0),
            );
            draw_process_list(painter, list, theme, &self.top);
        }

        for (i, rect) in arrangement.chips.iter().enumerate().take(8) {
            draw_chip(painter, *rect, theme, view.chip_titles[i], &view.chips[i]);
        }
    }

    fn draw_bottom_bar(&self, ui: &Ui, bar: Rect, view: &View, actions: &mut Vec<Action>) {
        let theme = self.theme;
        let painter = ui.painter();
        draw_card(painter, bar, theme, 16.0);
        let cy = bar.center().y;

        let sessions = Pill {
            id: "sessions",
            label: "SESSIONS",
            tooltip: "Ouvre le dossier des enregistrements",
            checked: false,
            danger: false,
            dot: false,
        };
        let w = pill_width(painter, &sessions);
        let button = Rect::from_min_size(pos2(bar.max.x - 12.0 - w, cy - 15.0), vec2(w, 30.0));
        if pill_button(ui, button, theme, &sessions).clicked() {
            actions.push(Action::Sessions);
        }

        let mut right_edge = button.min.x - 14.0;
        let update_label = match self.updates.state() {
            UpdateState::Available(info) => Some((format!("MISE À JOUR {}", info.version), true)),
            UpdateState::Downloading(_, percent) => {
                Some((format!("TÉLÉCHARGEMENT {percent} %"), false))
            }
            UpdateState::Ready(_) | UpdateState::Installing => {
                Some(("INSTALLATION…".to_string(), false))
            }
            UpdateState::None => None,
        };
        if let Some((label, clickable)) = update_label {
            let pill = Pill {
                id: "update",
                label: &label,
                tooltip: if updater::is_installed() {
                    "Télécharge et installe la nouvelle version (tes réglages sont conservés)"
                } else {
                    "Ouvre la page de la nouvelle version"
                },
                checked: true,
                danger: false,
                dot: false,
            };
            let w = pill_width(painter, &pill);
            let rect = Rect::from_min_size(pos2(right_edge - w, cy - 15.0), vec2(w, 30.0));
            if pill_button(ui, rect, theme, &pill).clicked() && clickable {
                actions.push(Action::Update);
            }
            right_edge = rect.min.x - 14.0;
        }
        if let Some(text) = self.updates.notice() {
            let galley = painter.layout(
                text.to_string(),
                font(12.0),
                theme.accent,
                bar.width() * 0.3,
            );
            let size = galley.size();
            let pos = pos2(right_edge - size.x, cy - size.y / 2.0);
            painter.galley(pos, galley, theme.accent);
            right_edge = pos.x - 14.0;
        }
        if !self.status.is_empty() {
            let galley = painter.layout(
                self.status.clone(),
                font(12.0),
                theme.dim,
                bar.width() * 0.3,
            );
            let size = galley.size();
            let pos = pos2(right_edge - size.x, cy - size.y / 2.0);
            painter.galley(pos, galley, theme.dim);
            right_edge = pos.x - 14.0;
        }

        painter.circle_filled(pos2(bar.min.x + 20.0, cy), 5.0, view.diag_color);
        let wrap = (right_edge - bar.min.x - 44.0).max(60.0);
        let galley = painter.layout(view.diag.clone(), font(14.0), view.diag_color, wrap);
        let size = galley.size();
        painter.galley(
            pos2(bar.min.x + 34.0, cy - size.y / 2.0),
            galley,
            view.diag_color,
        );
    }

    // ----- menu de gauche (bouton à trois traits) -----

    /// Panneau de gauche : la liste des pages. Un clic sur une page l'affiche et ferme le menu.
    fn draw_menu(&mut self, ui: &Ui, ctx: &egui::Context, full: Rect, title: Rect) {
        if !self.menu_open {
            return;
        }
        let theme = self.theme;
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let pad = 14.0;
        let item_height = 46.0;
        let item_gap = 8.0;
        let header = 26.0;
        let width = 250.0_f32.min((full.width() - 2.0 * layouts::MARGIN_X).max(120.0));
        let height =
            pad * 2.0 + header + (PAGES.len() + 2) as f32 * (item_height + item_gap) - item_gap;
        let panel = Rect::from_min_size(
            pos2(full.min.x + layouts::MARGIN_X, title.max.y + 6.0),
            vec2(width, height),
        );

        let painter = ui.painter();
        draw_popup_panel(painter, panel, theme);
        // Bloque les clics sur ce qui est derrière le panneau.
        ui.interact(
            panel,
            ui.scope_id().with("menu_panel"),
            Sense::click_and_drag(),
        );
        painter.text(
            pos2(panel.min.x + pad + 2.0, panel.min.y + pad + header / 2.0),
            Align2::LEFT_CENTER,
            "MENU",
            font(12.0),
            theme.dim,
        );
        for (index, (page, label)) in PAGES.iter().enumerate() {
            let top = panel.min.y + pad + header + index as f32 * (item_height + item_gap);
            let rect = Rect::from_min_size(
                pos2(panel.min.x + pad, top),
                vec2(width - 2.0 * pad, item_height),
            );
            let response = ui.interact(
                rect,
                ui.scope_id().with(("menu_item", index)),
                Sense::click(),
            );
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let selected = *page == self.page;
            draw_card(painter, rect, theme, 11.0);
            bold(
                painter,
                pos2(rect.min.x + 16.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                font(14.0),
                if selected { theme.accent } else { theme.text },
            );
            draw_cell_frame(painter, rect, theme, selected, hovered);
            if response.clicked() {
                let changed = self.page != *page;
                self.page = *page;
                self.menu_open = false;
                if changed {
                    self.apply_window_size(ctx);
                }
            }
        }

        // Deux lignes de plus : chercher une mise à jour, et choisir si la vérification est automatique.
        let auto_label = format!(
            "VÉRIF. AUTO : {}",
            if self.settings.check_updates {
                "OUI"
            } else {
                "NON"
            }
        );
        let extras = ["VÉRIFIER LES MISES À JOUR".to_string(), auto_label];
        for (offset, label) in extras.iter().enumerate() {
            let index = PAGES.len() + offset;
            let top = panel.min.y + pad + header + index as f32 * (item_height + item_gap);
            let rect = Rect::from_min_size(
                pos2(panel.min.x + pad, top),
                vec2(width - 2.0 * pad, item_height),
            );
            let response = ui.interact(
                rect,
                ui.scope_id().with(("menu_item", index)),
                Sense::click(),
            );
            let hovered = response.hovered();
            if hovered {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            draw_card(painter, rect, theme, 11.0);
            let label_font = fit_font(painter, label, 14.0, rect.width() - 32.0, 10.0);
            bold(
                painter,
                pos2(rect.min.x + 16.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                label_font,
                theme.text,
            );
            draw_cell_frame(painter, rect, theme, false, hovered);
            if response.clicked() {
                if offset == 0 {
                    self.menu_open = false;
                    self.updates.start_check(ctx, true);
                } else {
                    self.settings.check_updates = !self.settings.check_updates;
                    self.save_settings();
                }
            }
        }

        // Un clic en dehors du panneau (et en dehors de la barre de titre) le ferme.
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = pointer {
                if !panel.contains(p) && !title.contains(p) {
                    self.menu_open = false;
                }
            }
        }
    }

    // ----- page Ventilateurs (ventilateur de la carte graphique) -----

    /// Texte qui passe à la ligne, dessiné à `(x, y)`. Renvoie la hauteur prise.
    fn wrapped_text(
        painter: &egui::Painter,
        x: f32,
        y: f32,
        width: f32,
        text: &str,
        size: f32,
        color: Color32,
    ) -> f32 {
        let galley = painter.layout(text.to_string(), font(size), color, width);
        let height = galley.size().y;
        painter.galley(pos2(x, y), galley, color);
        height
    }

    fn draw_fans_page(&mut self, ui: &Ui, ctx: &egui::Context, body: Rect, now: f64) {
        let theme = self.theme;
        let painter = ui.painter().with_clip_rect(body);
        draw_card(&painter, body, theme, 22.0);
        let width = (body.width() - 48.0).clamp(200.0, 560.0);
        let x0 = body.center().x - width / 2.0;
        let mut y = body.min.y + 18.0;

        bold(
            &painter,
            pos2(x0, y + 8.0),
            Align2::LEFT_CENTER,
            "VENTILATEUR DE LA CARTE GRAPHIQUE",
            font(16.0),
            theme.accent,
        );
        y += 28.0;
        let gpu = self.last.as_ref().and_then(|s| s.gpu.as_ref());
        let gpu_name = gpu.map(|g| short_gpu_name(&g.name)).unwrap_or_default();
        let temp = gpu.and_then(|g| g.temp_c);
        let speed = gpu.and_then(|g| g.fan_pct);
        painter.text(
            pos2(x0, y + 6.0),
            Align2::LEFT_CENTER,
            gpu_name,
            font(12.0),
            theme.dim,
        );
        y += 26.0;

        let Some((mode, error)) = self
            .fans
            .as_ref()
            .map(|f| (f.mode(), f.error().map(|e| e.message())))
        else {
            let live = match (temp, speed) {
                (Some(t), Some(s)) => {
                    format!("Température actuelle : {t:.0} °C. Ventilateur : {s:.0} %. ")
                }
                (Some(t), None) => format!("Température actuelle : {t:.0} °C. "),
                (None, Some(s)) => format!("Ventilateur : {s:.0} %. "),
                (None, None) => String::new(),
            };
            let message = format!(
                "{live}Le réglage du ventilateur n'est possible que sur les cartes NVIDIA. Pour une carte AMD ou Intel, utilise le logiciel du fabricant (AMD Software Adrenalin, Intel Arc Control) : Game Pulse ne touche pas aux ventilateurs qu'il ne peut pas contrôler en toute sécurité."
            );
            Self::wrapped_text(&painter, x0, y, width, &message, 14.0, theme.dim);
            return;
        };

        // Trois valeurs : température, vitesse, mode.
        let mode_text = match mode {
            FanMode::Auto => "AUTOMATIQUE".to_string(),
            FanMode::Manual(percent) => format!("MANUEL {percent} %"),
        };
        let columns = [
            (
                "TEMPÉRATURE",
                temp.map(|t| format!("{t:.0} °C"))
                    .unwrap_or_else(|| "--".to_string()),
                temp.map(|t| temp_color(t, theme)).unwrap_or(theme.dim),
            ),
            (
                "VITESSE",
                speed
                    .map(|s| format!("{s:.0} %"))
                    .unwrap_or_else(|| "--".to_string()),
                theme.text,
            ),
            (
                "MODE",
                mode_text,
                if mode == FanMode::Auto {
                    theme.accent
                } else {
                    theme.accent2
                },
            ),
        ];
        let column_width = width / 3.0;
        for (i, (label, value, color)) in columns.iter().enumerate() {
            let x = x0 + column_width * i as f32;
            painter.text(
                pos2(x, y + 6.0),
                Align2::LEFT_CENTER,
                *label,
                font(11.0),
                theme.dim,
            );
            bold(
                &painter,
                pos2(x, y + 28.0),
                Align2::LEFT_CENTER,
                value,
                font(20.0),
                *color,
            );
        }
        y += 58.0;

        let mut action: Option<FanAction> = None;
        if !self.elevated {
            y += Self::wrapped_text(
                &painter,
                x0,
                y,
                width,
                "Pour régler le ventilateur, Windows demande les droits administrateur. Game Pulse va se relancer (Windows te demandera de confirmer).",
                13.0,
                theme.text,
            ) + 12.0;
            let restart = Pill {
                id: "fan_restart",
                label: "RELANCER EN ADMINISTRATEUR",
                tooltip: "Ferme Game Pulse et le rouvre avec les droits administrateur",
                checked: false,
                danger: false,
                dot: false,
            };
            let w = pill_width(&painter, &restart);
            let rect = Rect::from_min_size(pos2(x0, y), vec2(w, 30.0));
            if pill_button(ui, rect, theme, &restart).clicked() {
                action = Some(FanAction::Restart);
            }
            y += 42.0;
        } else {
            // Curseur de vitesse, avec la zone interdite à la température du moment en rouge.
            let minimum = temp.map(fans::min_allowed_speed).unwrap_or(100);
            painter.text(
                pos2(x0, y + 8.0),
                Align2::LEFT_CENTER,
                format!("Vitesse souhaitée : {} %", self.fan_target),
                font(14.0),
                theme.text,
            );
            y += 28.0;
            let track = Rect::from_min_size(pos2(x0, y), vec2(width, 12.0));
            let at = |percent: u32| track.min.x + width * percent as f32 / 100.0;
            painter.rect_filled(track, 6.0, theme.track);
            if self.fan_target > 0 {
                painter.rect_filled(
                    Rect::from_min_max(track.min, pos2(at(self.fan_target), track.max.y)),
                    6.0,
                    with_alpha(theme.accent, 210),
                );
            }
            if minimum > 0 {
                painter.rect_filled(
                    Rect::from_min_max(track.min, pos2(at(minimum), track.max.y)),
                    6.0,
                    with_alpha(theme.high, 120),
                );
            }
            let knob = pos2(at(self.fan_target), track.center().y);
            painter.circle_filled(knob, 11.0, theme.text);
            painter.circle_stroke(knob, 11.0, Stroke::new(2.0, theme.accent));
            let hit = track.expand2(vec2(14.0, 14.0));
            let response = ui.interact(
                hit,
                ui.scope_id().with("fan_slider"),
                Sense::click_and_drag(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if response.dragged() || response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    self.fan_target = fans::snap_percent((pos.x - track.min.x) / track.width());
                }
            }
            y += 24.0;
            let minimum_text = match temp {
                Some(t) => format!("Zone rouge : trop bas à {t:.0} °C (minimum {minimum} %)"),
                None => "Température illisible : réglage impossible".to_string(),
            };
            painter.text(
                pos2(x0, y + 6.0),
                Align2::LEFT_CENTER,
                minimum_text,
                font(12.0),
                theme.dim,
            );
            y += 26.0;

            let apply = Pill {
                id: "fan_apply",
                label: "APPLIQUER",
                tooltip: "Règle le ventilateur à cette vitesse (refusé si c'est trop bas)",
                checked: matches!(mode, FanMode::Manual(_)),
                danger: false,
                dot: false,
            };
            let auto = Pill {
                id: "fan_auto",
                label: "AUTOMATIQUE",
                tooltip: "Rend le contrôle du ventilateur à la carte graphique",
                checked: mode == FanMode::Auto,
                danger: false,
                dot: false,
            };
            let w_apply = pill_width(&painter, &apply);
            let w_auto = pill_width(&painter, &auto);
            let apply_rect = Rect::from_min_size(pos2(x0, y), vec2(w_apply, 30.0));
            let auto_rect =
                Rect::from_min_size(pos2(x0 + w_apply + BUTTON_GAP, y), vec2(w_auto, 30.0));
            if pill_button(ui, apply_rect, theme, &apply).clicked() {
                action = Some(FanAction::Apply);
            }
            if pill_button(ui, auto_rect, theme, &auto).clicked() {
                action = Some(FanAction::Auto);
            }
            y += 44.0;
        }

        if let Some(message) = &error {
            y += Self::wrapped_text(&painter, x0, y, width, message, 14.0, theme.high) + 10.0;
        } else if !self.fan_note.is_empty() {
            y += Self::wrapped_text(&painter, x0, y, width, &self.fan_note, 13.0, theme.dim) + 10.0;
        }
        y += Self::wrapped_text(
            &painter,
            x0,
            y,
            width,
            "Sécurité : une vitesse trop basse pour la température est refusée et remet tout de suite le ventilateur en automatique. À partir de 85 °C, le réglage manuel est bloqué. Si Game Pulse se ferme ou plante, le ventilateur repasse en automatique.",
            12.0,
            theme.dim,
        );

        y += 14.0;

        // Graphique de la carte graphique, dans la place restante.
        let graph_area = Rect::from_min_max(
            pos2(body.min.x + 14.0, y),
            pos2(body.max.x - 14.0, body.max.y - 14.0),
        );
        if graph_area.height() >= 140.0 && graph_area.width() >= 260.0 {
            draw_card(&painter, graph_area, theme, 18.0);
            let last = |s: Series| self.history.series(s).back().copied().unwrap_or(0.0);
            let series = [
                GraphSeries {
                    label: "Charge",
                    value_text: format!("{:.0}%", last(Series::Gpu)),
                    color: theme.gpu,
                    values: self.history.series(Series::Gpu),
                },
                GraphSeries {
                    label: "VRAM (GPU)",
                    value_text: format!("{:.0}%", last(Series::Vram)),
                    color: theme.ram,
                    values: self.history.series(Series::Vram),
                },
                GraphSeries {
                    label: "Température",
                    value_text: format!("{:.0} °C", last(Series::Temp)),
                    color: theme.high,
                    values: self.history.series(Series::Temp),
                },
            ];
            let graph = GraphView {
                times: self.history.times(),
                now,
                span: HISTORY_SECONDS as f64,
                y_max: 100.0,
                axis: Axis::Percent,
                caption: "carte graphique, 2 dernières minutes",
            };
            draw_graph(
                &painter,
                graph_area.shrink2(vec2(12.0, 6.0)),
                theme,
                &graph,
                &series,
            );
        }

        match action {
            Some(FanAction::Apply) => self.fan_apply(),
            Some(FanAction::Auto) => self.fan_release(),
            Some(FanAction::Restart) => self.restart_as_admin(ctx),
            None => {}
        }
    }

    /// Règle le ventilateur sur la vitesse du curseur (les protections sont dans `fans`).
    fn fan_apply(&mut self) {
        let target = self.fan_target;
        self.fan_note.clear();
        let Some(controller) = self.fans.as_mut() else {
            return;
        };
        let result = controller.request(target);
        let manual = matches!(controller.mode(), FanMode::Manual(_));
        if result.is_ok() && manual {
            // Un petit programme de garde remet l'automatique si Game Pulse est tué.
            if self.fan_guard.is_none() {
                self.fan_guard = fans::spawn_guard();
            }
        } else {
            self.stop_fan_guard();
        }
    }

    fn fan_release(&mut self) {
        self.fan_note.clear();
        if let Some(controller) = self.fans.as_mut() {
            let _ = controller.release();
        }
        self.stop_fan_guard();
    }

    fn stop_fan_guard(&mut self) {
        if let Some(guard) = self.fan_guard.take() {
            fans::stop_guard(guard);
        }
    }

    /// Surveillance du réglage manuel : plusieurs fois par seconde, sur toutes les pages.
    fn fan_watch(&mut self) {
        if self.fan_tick.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.fan_tick = Instant::now();
        let Some(controller) = self.fans.as_mut() else {
            return;
        };
        if controller.mode() == FanMode::Auto {
            return;
        }
        controller.tick();
        if controller.mode() == FanMode::Auto {
            self.stop_fan_guard();
        }
    }

    /// Referme le programme et le relance avec les droits administrateur, sur la page Ventilateurs.
    fn restart_as_admin(&mut self, ctx: &egui::Context) {
        let arguments = format!("--wait-pid {} --page fans", std::process::id());
        if fans::relaunch_elevated(&arguments) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.fan_note =
                "Demande annulée : Game Pulse reste sans les droits administrateur.".to_string();
        }
    }

    // ----- panneaux de choix -----

    fn popup_sections(kind: PopupKind) -> Vec<SectionSpec> {
        match kind {
            PopupKind::Theme => vec![SectionSpec {
                count: THEMES.len(),
                cell_w: 132.0,
                cell_h: 96.0,
            }],
            PopupKind::Layout => vec![SectionSpec {
                count: LAYOUTS.len(),
                cell_w: 172.0,
                cell_h: 116.0,
            }],
            PopupKind::Size => vec![
                SectionSpec {
                    count: SIZES.len(),
                    cell_w: 104.0,
                    cell_h: 92.0,
                },
                SectionSpec {
                    count: FPS_MODES.len(),
                    cell_w: 168.0,
                    cell_h: 62.0,
                },
            ],
        }
    }

    fn popup_titles(kind: PopupKind) -> &'static [&'static str] {
        match kind {
            PopupKind::Theme => &["Choisis un thème (raccourci : T)"],
            PopupKind::Layout => &["Choisis une vue : la fenêtre s'adapte (raccourci : V)"],
            PopupKind::Size => &[
                "Taille de la fenêtre (raccourcis : + et -)",
                "Fluidité de l'affichage",
            ],
        }
    }

    /// Dessine le panneau ouvert et renvoie le choix éventuel.
    fn draw_popup(
        &mut self,
        ui: &Ui,
        ctx: &egui::Context,
        full: Rect,
        title: Rect,
    ) -> Option<Choice> {
        let kind = self.popup?;
        let theme = self.theme;
        let sections = Self::popup_sections(kind);
        let geometry = layouts::popup_geometry(full, title.max.y + 6.0, &sections);
        let pointer = ctx.input(|i| i.pointer.interact_pos());

        let max_scroll = (geometry.content_height - geometry.panel.height()).max(0.0);
        if pointer.is_some_and(|p| geometry.panel.contains(p)) {
            let wheel = ctx.input(|i| i.smooth_scroll_delta().y);
            self.popup_scroll -= wheel;
        }
        self.popup_scroll = self.popup_scroll.clamp(0.0, max_scroll);

        let painter = ui.painter();
        draw_popup_panel(painter, geometry.panel, theme);
        let inner = geometry.panel.shrink(2.0);
        let clip = painter.with_clip_rect(inner);
        // Bloque les clics sur ce qui est derrière le panneau.
        ui.interact(
            geometry.panel,
            ui.scope_id().with("popup_panel"),
            Sense::click_and_drag(),
        );

        let offset = geometry.panel.min.to_vec2() - vec2(0.0, self.popup_scroll);
        let titles = Self::popup_titles(kind);
        let mut choice = None;
        for (section, cells) in geometry.cells.iter().enumerate() {
            if let Some(text) = titles.get(section) {
                clip.text(
                    pos2(
                        geometry.panel.min.x + layouts::POPUP_PAD,
                        geometry.headers[section] + 10.0 - self.popup_scroll + geometry.panel.min.y,
                    ),
                    Align2::LEFT_CENTER,
                    *text,
                    font(12.0),
                    theme.dim,
                );
            }
            for (index, cell) in cells.iter().enumerate() {
                let rect = cell.translate(offset);
                let visible = rect.intersect(inner);
                let mut hovered = false;
                if visible.width() > 2.0 && visible.height() > 2.0 {
                    let id = ui.scope_id().with(("popup_cell", section, index));
                    let response = ui.interact(visible, id, Sense::click());
                    hovered = response.hovered();
                    if hovered {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        choice = match (kind, section) {
                            (PopupKind::Theme, _) => Some(Choice::Theme(THEMES[index].key)),
                            (PopupKind::Layout, _) => Some(Choice::Layout(LAYOUTS[index].key)),
                            (PopupKind::Size, 0) => Some(Choice::Size(SIZES[index].key)),
                            (PopupKind::Size, _) => Some(Choice::Fps(FPS_MODES[index].key)),
                        };
                    }
                }
                match (kind, section) {
                    (PopupKind::Theme, _) => {
                        draw_theme_swatch(&clip, rect, &THEMES[index]);
                        draw_cell_frame(
                            &clip,
                            rect,
                            theme,
                            THEMES[index].key == self.theme.key,
                            hovered,
                        );
                    }
                    (PopupKind::Layout, _) => {
                        let info = &LAYOUTS[index];
                        draw_card(&clip, rect, theme, 11.0);
                        let thumb = Rect::from_min_max(
                            rect.min + vec2(8.0, 8.0),
                            rect.max - vec2(8.0, 26.0),
                        );
                        draw_layout_thumbnail(&clip, thumb, theme, info);
                        bold(
                            &clip,
                            pos2(rect.center().x, rect.max.y - 12.0),
                            Align2::CENTER_CENTER,
                            info.label,
                            font(12.0),
                            theme.text,
                        );
                        draw_cell_frame(&clip, rect, theme, info.key == self.layout.key, hovered);
                    }
                    (PopupKind::Size, 0) => {
                        let max_zoom = SIZES[SIZES.len() - 1].zoom;
                        draw_size_cell(&clip, rect, theme, &SIZES[index], max_zoom);
                        draw_cell_frame(
                            &clip,
                            rect,
                            theme,
                            SIZES[index].key == self.settings.size,
                            hovered,
                        );
                    }
                    (PopupKind::Size, _) => {
                        draw_fps_cell(&clip, rect, theme, &FPS_MODES[index]);
                        draw_cell_frame(
                            &clip,
                            rect,
                            theme,
                            FPS_MODES[index].key == self.settings.fps,
                            hovered,
                        );
                    }
                }
            }
        }

        // Un clic en dehors du panneau (et en dehors de la barre de titre) le ferme.
        let pressed = ctx.input(|i| i.pointer.any_pressed());
        if pressed {
            if let Some(p) = pointer {
                if !geometry.panel.contains(p) && !title.contains(p) {
                    self.popup = None;
                }
            }
        }
        choice
    }

    /// Zones sur les bords de la fenêtre pour la redimensionner (elle n'a pas de bordure Windows).
    fn resize_handles(&mut self, ui: &Ui, ctx: &egui::Context, full: Rect) {
        let edge = 6.0;
        let corner = 14.0;
        let zones = [
            (
                ResizeDirection::NorthWest,
                Rect::from_min_size(full.min, vec2(corner, corner)),
                CursorIcon::ResizeNwSe,
            ),
            (
                ResizeDirection::NorthEast,
                Rect::from_min_size(pos2(full.max.x - corner, full.min.y), vec2(corner, corner)),
                CursorIcon::ResizeNeSw,
            ),
            (
                ResizeDirection::SouthWest,
                Rect::from_min_size(pos2(full.min.x, full.max.y - corner), vec2(corner, corner)),
                CursorIcon::ResizeNeSw,
            ),
            (
                ResizeDirection::SouthEast,
                Rect::from_min_size(
                    pos2(full.max.x - corner, full.max.y - corner),
                    vec2(corner, corner),
                ),
                CursorIcon::ResizeNwSe,
            ),
            (
                ResizeDirection::North,
                Rect::from_min_max(
                    pos2(full.min.x + corner, full.min.y),
                    pos2(full.max.x - corner, full.min.y + edge),
                ),
                CursorIcon::ResizeVertical,
            ),
            (
                ResizeDirection::South,
                Rect::from_min_max(
                    pos2(full.min.x + corner, full.max.y - edge),
                    pos2(full.max.x - corner, full.max.y),
                ),
                CursorIcon::ResizeVertical,
            ),
            (
                ResizeDirection::West,
                Rect::from_min_max(
                    pos2(full.min.x, full.min.y + corner),
                    pos2(full.min.x + edge, full.max.y - corner),
                ),
                CursorIcon::ResizeHorizontal,
            ),
            (
                ResizeDirection::East,
                Rect::from_min_max(
                    pos2(full.max.x - edge, full.min.y + corner),
                    pos2(full.max.x, full.max.y - corner),
                ),
                CursorIcon::ResizeHorizontal,
            ),
        ];
        for (index, (direction, rect, cursor)) in zones.into_iter().enumerate() {
            let response = ui.interact(rect, ui.scope_id().with(("resize", index)), Sense::drag());
            if response.hovered() {
                ctx.set_cursor_icon(cursor);
            }
            if response.drag_started() {
                // La fenêtre n'a plus de cadre Windows : on la redimensionne nous-mêmes, à la souris.
                let (_, (min_w, min_h)) = self.page_sizes();
                let scale = ctx.pixels_per_point();
                let press = ctx.input(|i| i.pointer.press_origin()).map(|origin| {
                    [
                        (origin.x * scale).round() as i32,
                        (origin.y * scale).round() as i32,
                    ]
                });
                let min = [(min_w * scale).ceil() as i32, (min_h * scale).ceil() as i32];
                self.resize_drag = window_fx::own_window(APP_NAME).and_then(|window| {
                    window_fx::begin_resize(window, Self::resize_edges(direction), min, press)
                });
                if self.resize_drag.is_none() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
                }
            }
            if response.dragged() || response.drag_stopped() {
                if let Some(drag) = self.resize_drag {
                    drag.update();
                    ctx.request_repaint();
                }
            }
            if response.drag_stopped() {
                self.resize_drag = None;
            }
        }
    }

    /// Bords qui bougent pour chaque poignée : `[gauche, haut, droite, bas]`.
    fn resize_edges(direction: ResizeDirection) -> [bool; 4] {
        match direction {
            ResizeDirection::West => [true, false, false, false],
            ResizeDirection::North => [false, true, false, false],
            ResizeDirection::East => [false, false, true, false],
            ResizeDirection::South => [false, false, false, true],
            ResizeDirection::NorthWest => [true, true, false, false],
            ResizeDirection::NorthEast => [false, true, true, false],
            ResizeDirection::SouthWest => [true, false, false, true],
            ResizeDirection::SouthEast => [false, false, true, true],
        }
    }

    // ----- overlay -----

    /// Vrai si une position est bien dans l'ecran (quand sa taille est connue).
    fn on_screen(&self, pos: [i32; 2]) -> bool {
        match self.monitor {
            Some((w, h)) => (pos[0] as f32) < w - 60.0 && (pos[1] as f32) < h - 60.0,
            None => true,
        }
    }

    fn show_overlay(&mut self, ctx: &egui::Context) {
        let theme = self.theme;
        let zoom = self.zoom;
        let rows = self.overlay_rows();
        // Quand la taille de l'interface change, la fenêtre de l'overlay doit suivre.
        // La taille est donnée en points egui (zoom inclus) : on la renvoie quelques images de suite,
        // le temps que le nouveau zoom soit pris en compte.
        if (self.overlay_zoom - zoom).abs() > 0.001 {
            self.overlay_zoom = zoom;
            self.overlay_fix = 4;
            self.overlay_hold = 12;
        }
        if self.overlay_fix > 0 {
            self.overlay_fix -= 1;
            ctx.send_viewport_cmd_to(
                ViewportId::from_hash_of("game_pulse_overlay"),
                ViewportCommand::InnerSize(egui::vec2(OVERLAY_SIZE[0], OVERLAY_SIZE[1])),
            );
            ctx.request_repaint();
        }
        if self.overlay_start.is_none() {
            self.overlay_start = match self.settings.overlay_pos {
                Some(p) if valid_position(p) && self.on_screen(p) => {
                    Some(pos2(p[0] as f32, p[1] as f32))
                }
                Some(_) => self
                    .monitor
                    .map(|(w, _)| pos2(w - OVERLAY_SIZE[0] * zoom - 30.0, 30.0)),
                None => self
                    .monitor
                    .map(|(w, _)| pos2(w - OVERLAY_SIZE[0] * zoom - 30.0, 30.0)),
            };
        }
        if self.overlay_builder_pos.is_none() {
            self.overlay_builder_pos = self.overlay_start.map(|p| p / zoom.max(0.1));
        }
        let mut builder = ViewportBuilder::default()
            .with_title("Game Pulse - overlay")
            .with_inner_size([OVERLAY_SIZE[0], OVERLAY_SIZE[1]])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_visible(self.overlay_age >= 3);
        if let Some(p) = self.overlay_builder_pos {
            // egui multiplie lui-même la position et la taille par le zoom.
            builder = builder.with_position(p);
        }

        // Caché pendant les 3 premières images, puis affiché une fois dessiné.
        if self.overlay_age < 3 {
            self.overlay_age += 1;
            ctx.request_repaint();
        }
        let mut close = false;
        let mut outer: Option<Rect> = None;
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("game_pulse_overlay"),
            builder,
            |ui, _class| {
                let rect = ui.max_rect();
                let painter = ui.painter().clone();
                painter.rect_filled(rect, 16.0, with_alpha(theme.bg, 215));
                painter.rect_stroke(
                    rect,
                    16.0,
                    Stroke::new(1.5, with_alpha(theme.accent, 120)),
                    StrokeKind::Inside,
                );
                let row_height = (rect.height() - 20.0) / rows.len().max(1) as f32;
                for (i, (label, text, color)) in rows.iter().enumerate() {
                    let y = rect.min.y + 10.0 + row_height * (i as f32 + 0.5);
                    bold(
                        &painter,
                        pos2(rect.min.x + 18.0, y),
                        Align2::LEFT_CENTER,
                        label,
                        font(13.0),
                        theme.dim,
                    );
                    bold(
                        &painter,
                        pos2(rect.max.x - 16.0, y),
                        Align2::RIGHT_CENTER,
                        text,
                        font(16.0),
                        *color,
                    );
                }
                let response = ui.interact(
                    rect,
                    ui.scope_id().with("overlay_area"),
                    Sense::click_and_drag(),
                );
                if response.drag_started() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if response.double_clicked() {
                    close = true;
                }
                outer = ui.input(|i| i.viewport().outer_rect);
            },
        );
        if !self.overlay_shadow_done {
            if let Some(window) = window_fx::own_window("Game Pulse - overlay") {
                self.overlay_shadow_done = window_fx::clean_edges(window);
            }
        }
        if self.overlay_hold > 0 {
            self.overlay_hold -= 1;
        } else if let Some(rect) = outer {
            let pos = [(rect.min.x * zoom) as i32, (rect.min.y * zoom) as i32];
            if valid_position(pos) && self.on_screen(pos) {
                self.settings.overlay_pos = Some(pos);
            }
        }
        if close {
            self.overlay_age = 0;
            self.overlay_shadow_done = false;
            self.overlay_open = false;
            self.settings.overlay = false;
            self.save_settings();
        }
    }

    fn check_selftest(&mut self, ctx: &egui::Context) {
        let Some(test) = &self.selftest else { return };
        if self.started.elapsed() < Duration::from_millis(3500) {
            return;
        }
        let ok = self.received >= 1;
        let has_gpu = self.last.as_ref().is_some_and(|s| s.gpu.is_some());
        let text = format!(
            "{} mesures={} gpu={} processus={} reseau={}\n",
            if ok { "OK" } else { "ECHEC" },
            self.received,
            if has_gpu { "oui" } else { "non" },
            self.top.len(),
            self.last
                .as_ref()
                .and_then(|s| s.net_name.clone())
                .unwrap_or_else(|| "aucun".to_string())
        );
        let _ = std::fs::write(&test.report, text);
        SELFTEST_OK.store(ok, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

/// Largeur d'un texte dessiné lettre par lettre avec un espacement.
fn spaced_width(painter: &egui::Painter, text: &str, size: f32, spacing: f32) -> f32 {
    let f = font(size);
    text.chars()
        .map(|c| text_width(painter, &c.to_string(), &f) + spacing)
        .sum()
}

impl eframe::App for GamePulse {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for sample in self.sampler.drain() {
            self.apply_sample(sample);
        }
        self.check_selftest(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.update_environment(&ctx);
        self.fan_watch();
        self.tick_updates(&ctx);
        self.handle_keys(&ctx);
        let theme = self.theme;
        let now = now_unix();
        let view = self.build_view();
        self.smooth(&view, now);
        let full = ui.max_rect();
        let painter = ui.painter().clone();

        gradient_background(&painter, full, 24.0, theme.bg, theme.bg2);
        painter.rect_stroke(
            full,
            24.0,
            Stroke::new(1.5, with_alpha(theme.accent, 90)),
            StrokeKind::Inside,
        );

        // Barre de titre : les boutons passent à la ligne si la fenêtre est étroite.
        let pills = self.title_pills();
        let widths: Vec<f32> = pills
            .iter()
            .map(|(pill, _)| pill_width(&painter, pill))
            .collect();
        let logo_width = spaced_width(&painter, LOGO_TEXT, 24.0, 3.0) + 60.0 + MENU_SPACE;
        let available = (full.width() - 2.0 * layouts::MARGIN_X).max(100.0);
        let plan = layouts::plan_title(&widths, logo_width, 84.0, available, BUTTON_GAP);
        let zones = layouts::regions(full, plan.row_count());
        let arrangement = layouts::arrange(self.layout.key, zones.body);

        let mut actions: Vec<Action> = Vec::new();
        match self.page {
            Page::Dashboard => self.draw_body(ui, &arrangement, &view, now),
            Page::Fans => self.draw_fans_page(ui, &ctx, zones.body, now),
        }
        self.draw_title_bar(ui, &ctx, zones.title, &plan, &widths, &mut actions);
        self.draw_bottom_bar(ui, zones.bar, &view, &mut actions);
        self.resize_handles(ui, &ctx, full);
        let choice = self.draw_popup(ui, &ctx, full, zones.title);
        self.draw_menu(ui, &ctx, full, zones.title);

        for action in actions {
            match action {
                Action::Popup(kind) => self.toggle_popup(kind),
                Action::Pin => self.toggle_pin(&ctx),
                Action::Overlay => self.toggle_overlay(),
                Action::Rec => self.toggle_recording(),
                Action::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                Action::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                Action::Sessions => self.open_folder(),
                Action::Update => self.update_action(&ctx),
                Action::Menu => {
                    self.menu_open = !self.menu_open;
                    if self.menu_open {
                        self.popup = None;
                    }
                }
            }
        }
        if let Some(choice) = choice {
            self.apply_choice(choice, &ctx);
            self.popup = None;
        }
        if self.overlay_open {
            self.show_overlay(&ctx);
        }

        // Prochaine image : vitesse choisie tant que quelque chose bouge, plus calme sinon.
        let fps = display::fps_mode(&self.settings.fps).fps;
        let active = self.moving || self.popup.is_some() || self.menu_open;
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        let wanted = if minimized && !self.overlay_open {
            2
        } else if minimized {
            // Fenêtre réduite, overlay ouvert (en jeu) : l'overlay change 4 fois par seconde.
            5
        } else if active {
            fps
        } else {
            fps.min(15)
        };
        ctx.request_repaint_after(Duration::from_millis(display::frame_interval_ms(wanted)));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Le ventilateur repasse en automatique (la fermeture du contrôleur s'en charge).
        self.fans = None;
        self.stop_fan_guard();
        if self.recorder.recording() {
            let _ = self.recorder.stop();
        }
        self.save_settings();
    }
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\bahnschrift.ttf") {
        fonts.font_data.insert(
            "bahnschrift".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "bahnschrift".to_owned());
    }
    ctx.set_fonts(fonts);
}

fn in_rounded_square(px: f32, py: f32, min: f32, max: f32, radius: f32) -> bool {
    if px < min || px > max || py < min || py > max {
        return false;
    }
    let cx = px.clamp(min + radius, max - radius);
    let cy = py.clamp(min + radius, max - radius);
    (px - cx).powi(2) + (py - cy).powi(2) <= radius * radius
}

/// Icône de la fenêtre : carré arrondi sombre, arc néon et battement de cœur.
pub fn make_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let center = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if !in_rounded_square(px, py, 3.0, 61.0, 14.0) {
                continue;
            }
            let mut color = [10u8, 12, 24, 255];
            let (dx, dy) = (px - center, py - center);
            let dist = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx).to_degrees();
            if (dist - 19.0).abs() < 3.0 && !(angle > 45.0 && angle < 135.0) {
                color = [0, 229, 255, 255];
            }
            let spike = if dx.abs() < 14.0 {
                (dx * 0.9).abs().min(9.0)
            } else {
                0.0
            };
            if dx.abs() < 14.0 && (dy + if dx > -2.0 && dx < 6.0 { spike } else { 0.0 }).abs() < 1.6
            {
                color = [255, 43, 214, 255];
            }
            let at = (y * size + x) * 4;
            rgba[at..at + 4].copy_from_slice(&color);
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn valid_position(pos: [i32; 2]) -> bool {
    pos[0] > -300 && pos[1] > -100 && pos[0] < 8000 && pos[1] < 5000
}

/// Lance l'application. Renvoie le code de sortie du programme.
pub fn run(args: Vec<String>) -> i32 {
    // Processus de garde du ventilateur : remet l'automatique si le programme principal disparaît.
    if let Some(i) = args.iter().position(|a| a == "--fan-guard") {
        let pid = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
        return fans::run_guard(pid);
    }
    // Relance en administrateur : on attend que l'ancienne fenêtre soit fermée.
    if let Some(i) = args.iter().position(|a| a == "--wait-pid") {
        if let Some(pid) = args.get(i + 1).and_then(|s| s.parse::<u32>().ok()) {
            for _ in 0..100 {
                if !fans::process_alive(pid) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    if args.windows(2).any(|w| w[0] == "--page" && w[1] == "fans") {
        START_ON_FANS.store(true, Ordering::Relaxed);
    }
    // En cas de plantage, le ventilateur repasse en automatique avant la fin du programme.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        fans::emergency_restore();
        default_hook(info);
    }));
    let selftest = args
        .iter()
        .position(|a| a == "--selftest")
        .map(|i| SelfTest {
            report: PathBuf::from(
                args.get(i + 1)
                    .cloned()
                    .unwrap_or_else(|| "selftest.txt".to_string()),
            ),
        });
    let selftest_mode = selftest.is_some();
    // Un double-clic de plus ne doit pas ouvrir une deuxième fenêtre : on ramène la première.
    // --multi : autorise une deuxieme fenetre (pour les controles, quand une autre est deja ouverte).
    let multi = args.iter().any(|a| a == "--multi");
    if !selftest_mode && !multi && !crate::instance::acquire(crate::instance::INSTANCE_NAME) {
        crate::instance::show_existing_window(APP_NAME);
        return 0;
    }

    let settings_path = settings::settings_path();
    let mut settings = if selftest_mode {
        Settings::default()
    } else {
        settings::load(&settings_path)
    };
    // --overlay : ouvre l'overlay des le lancement (utile pour les controles).
    if args.iter().any(|a| a == "--overlay") {
        settings.overlay = true;
    }
    // --fake-version <numero> : fait comme si le programme avait ce numero (pour tester les mises a jour).
    if let Some(version) = args
        .iter()
        .position(|a| a == "--fake-version")
        .and_then(|i| args.get(i + 1))
    {
        updater::set_version_override(version.clone());
    }
    // --update-dry-run : telecharge et verifie l'installateur, sans le lancer.
    if args.iter().any(|a| a == "--update-dry-run") {
        updater::set_dry_run(true);
    }
    // --theme <nom> : force un thème dès le lancement (utile pour les contrôles).
    if let Some(key) = args
        .iter()
        .position(|a| a == "--theme")
        .and_then(|i| args.get(i + 1))
        .filter(|key| theme::exists(key))
    {
        settings.theme = key.clone();
    }
    let layout = layouts::get(&settings.layout);
    let zoom =
        display::effective_zoom(display::size_preset(&settings.size).zoom, layout.size, None);

    // Ici les tailles sont en unités natives de la fenêtre : on applique le zoom.
    let mut viewport = ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([layout.size.0 * zoom, layout.size.1 * zoom])
        .with_min_inner_size([layout.min_size.0 * zoom, layout.min_size.1 * zoom])
        .with_decorations(false)
        .with_transparent(true)
        .with_icon(Arc::new(make_icon()));
    if settings.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    if let Some(pos) = settings.window_pos.filter(|p| valid_position(*p)) {
        viewport = viewport.with_position(Pos2::new(pos[0] as f32, pos[1] as f32));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let path = if selftest_mode {
                PathBuf::from("selftest_settings.json")
            } else {
                settings_path
            };
            Ok(Box::new(GamePulse::new(cc, settings, path, selftest)))
        }),
    );
    match result {
        Ok(()) if selftest_mode => {
            if SELFTEST_OK.load(Ordering::Relaxed) {
                0
            } else {
                1
            }
        }
        Ok(()) => 0,
        Err(error) => {
            let message = format!(
                "Game Pulse n'a pas pu démarrer.\n\n{error}\n\nVérifie que le pilote de ta carte graphique est à jour (NVIDIA, AMD ou Intel) : Game Pulse a besoin d'OpenGL 2 ou plus récent. Il ne tourne pas dans une machine virtuelle sans accélération graphique."
            );
            eprintln!("{message}");
            window_fx::show_error("Game Pulse", &message);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icone_valide() {
        let icon = make_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        assert_eq!(icon.rgba[3], 0, "le coin est transparent");
        let center = (32 * 64 + 32) * 4;
        assert_eq!(icon.rgba[center + 3], 255, "le centre est opaque");
        let opaque = icon.rgba.chunks(4).filter(|p| p[3] == 255).count();
        assert!(opaque > 2000);
    }

    #[test]
    fn positions_acceptees() {
        assert!(valid_position([100, 50]));
        assert!(valid_position([-8, 0]));
        assert!(!valid_position([-5000, 0]));
        assert!(!valid_position([20000, 0]));
    }

    #[test]
    fn carre_arrondi() {
        assert!(in_rounded_square(32.0, 32.0, 3.0, 61.0, 14.0));
        assert!(
            !in_rounded_square(3.5, 3.5, 3.0, 61.0, 14.0),
            "le coin est coupé"
        );
        assert!(!in_rounded_square(1.0, 32.0, 3.0, 61.0, 14.0));
    }

    #[test]
    fn pages_du_menu() {
        // La page de base est la première, puis les ventilateurs, chacune avec un nom différent.
        assert_eq!(PAGES.len(), 2);
        assert_eq!(PAGES[0].0, Page::Dashboard);
        assert_eq!(PAGES[1].0, Page::Fans);
        assert_ne!(PAGES[0].1, PAGES[1].1);
        assert!(PAGES.iter().all(|(_, name)| !name.is_empty()));
    }

    #[test]
    fn choix_possibles() {
        // Chaque case des panneaux correspond à un choix valide.
        for t in &THEMES {
            assert!(theme::exists(t.key));
        }
        for l in &LAYOUTS {
            assert!(layouts::exists(l.key));
        }
        for s in &SIZES {
            assert!(display::size_exists(s.key));
        }
        for m in &FPS_MODES {
            assert!(display::fps_exists(m.key));
        }
    }

    #[test]
    fn sections_des_panneaux() {
        assert_eq!(
            GamePulse::popup_sections(PopupKind::Theme)[0].count,
            THEMES.len()
        );
        assert_eq!(
            GamePulse::popup_sections(PopupKind::Layout)[0].count,
            LAYOUTS.len()
        );
        let size = GamePulse::popup_sections(PopupKind::Size);
        assert_eq!(size.len(), 2);
        assert_eq!(size[0].count, SIZES.len());
        assert_eq!(size[1].count, FPS_MODES.len());
        for kind in [PopupKind::Theme, PopupKind::Layout, PopupKind::Size] {
            let sections = GamePulse::popup_sections(kind);
            assert_eq!(GamePulse::popup_titles(kind).len(), sections.len());
        }
    }

    #[test]
    fn panneaux_visibles_a_toutes_les_tailles_de_fenetre() {
        for layout in &LAYOUTS {
            for kind in [PopupKind::Theme, PopupKind::Layout, PopupKind::Size] {
                for size in [layout.min_size, layout.size] {
                    let window = Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1));
                    let geometry =
                        layouts::popup_geometry(window, 60.0, &GamePulse::popup_sections(kind));
                    assert!(
                        window.contains_rect(geometry.panel),
                        "{} / {:?} : panneau hors fenêtre",
                        layout.key,
                        kind
                    );
                    assert!(geometry.panel.width() >= 100.0);
                }
            }
        }
    }
}
