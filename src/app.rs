//! Fenêtre principale : barre de titre, vues (Classique / Compact / Cockpit), overlay.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, Ui,
    ViewportBuilder, ViewportCommand, ViewportId, WindowLevel, pos2, vec2,
};

use crate::history::{self, CsvRecorder, History, Series};
use crate::layouts::{self, Arrangement, GAP, LayoutInfo};
use crate::sampler::{self, Sampler};
use crate::sensors::{ProcInfo, Sample, format_rate, short_gpu_name};
use crate::settings::{self, Settings};
use crate::theme::{self, Theme, load_color, temp_color, with_alpha};
use crate::widgets::{
    Gauge, GraphSeries, Pill, WinIcon, bold, draw_card, draw_chip, draw_gauge, draw_graph,
    draw_process_list, draw_spaced, font, gradient_background, icon_button, pill_button,
    pill_width,
};
use crate::{APP_NAME, VERSION};

const MARGIN_X: f32 = 22.0;
const MARGIN_Y: f32 = 16.0;
const TITLE_HEIGHT: f32 = 44.0;
const BAR_HEIGHT: f32 = 62.0;
const RECORD_EVERY_SECONDS: f64 = 1.0;
const GAUGE_TITLES: [&str; 5] = ["CPU", "GPU", "RAM", "VRAM", "TEMP GPU"];
const GAUGE_UNITS: [&str; 5] = ["%", "%", "%", "%", "°C"];
const CHIP_TITLES: [&str; 7] = [
    "PUISSANCE GPU",
    "FRÉQ. GPU",
    "VENTILATEUR",
    "FRÉQ. CPU",
    "DISQUE",
    "RÉSEAU ↓",
    "RÉSEAU ↑",
];
const OVERLAY_SIZE: [f32; 2] = [210.0, 128.0];

static SELFTEST_OK: AtomicBool = AtomicBool::new(false);

/// Ce qui est affiché, calculé à partir de la dernière mesure.
struct View {
    values: [Option<f32>; 5],
    subtitles: [String; 5],
    chips: [String; 7],
    diag: String,
    diag_color: Color32,
}

/// Une ligne de l'overlay : nom, texte, couleur.
type OverlayRow = (&'static str, String, Color32);

enum Action {
    Theme,
    Layout,
    Pin,
    Overlay,
    Rec,
    Minimize,
    Close,
    Sessions,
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
    sampler: Sampler,
    last: Option<Sample>,
    top: Vec<ProcInfo>,
    received: u64,
    status: String,
    last_record: f64,
    overlay_open: bool,
    selftest: Option<SelfTest>,
    started: Instant,
    /// Valeurs affichées des 5 jauges (elles glissent vers la vraie valeur).
    shown: [f32; 5],
    last_frame: Instant,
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
        let ctx = cc.egui_ctx.clone();
        let sampler = Sampler::start(move || ctx.request_repaint());
        Self {
            theme: theme::get(&settings.theme),
            layout: layouts::get(&settings.layout),
            overlay_open: settings.overlay,
            history: History::new(sampler::history_len()),
            recorder: CsvRecorder::new(history::default_record_folder()),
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
            last_frame: Instant::now(),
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

    fn cycle_theme(&mut self) {
        self.theme = theme::get(theme::next_theme(self.theme.key));
        self.settings.theme = self.theme.key.to_string();
        self.save_settings();
    }

    fn cycle_layout(&mut self, ctx: &egui::Context) {
        self.layout = layouts::get(layouts::next_layout(self.layout.key));
        self.settings.layout = self.layout.key.to_string();
        let (min_w, min_h) = self.layout.min_size;
        let (w, h) = self.layout.size;
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(min_w, min_h)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        self.save_settings();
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
        self.settings.overlay = self.overlay_open;
        self.save_settings();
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

    fn track_window_position(&mut self, ctx: &egui::Context) {
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            self.settings.window_pos = Some([rect.min.x as i32, rect.min.y as i32]);
        }
    }

    fn build_view(&self) -> View {
        let theme = self.theme;
        let Some(sample) = &self.last else {
            return View {
                values: [None; 5],
                subtitles: Default::default(),
                chips: std::array::from_fn(|_| "--".to_string()),
                diag: "En attente des mesures…".to_string(),
                diag_color: theme.dim,
            };
        };
        let gpu = sample.gpu.as_ref();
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
            sample
                .cpu_ghz
                .map(|g| format!("{:.1} GHz", g))
                .unwrap_or_default(),
            match gpu {
                Some(g) => short_gpu_name(&g.name),
                None => "pas de carte NVIDIA".to_string(),
            },
            format!("{:.1} / {:.0} Go", sample.ram_used_gb, sample.ram_total_gb),
            match gpu.and_then(|g| g.vram_used_mb.zip(g.vram_total_mb)) {
                Some((used, total)) => format!("{:.0} / {:.0} Mo", used, total),
                None => String::new(),
            },
            String::new(),
        ];
        let chips = [
            opt(gpu.and_then(|g| g.power_w), "W"),
            opt(gpu.and_then(|g| g.clock_mhz), "MHz"),
            opt(gpu.and_then(|g| g.fan_pct), "%"),
            sample
                .cpu_ghz
                .map(|g| format!("{:.2} GHz", g))
                .unwrap_or_else(|| "--".to_string()),
            format_rate(sample.disk_read_bps + sample.disk_write_bps),
            format_rate(sample.net_down_bps),
            format_rate(sample.net_up_bps),
        ];
        let notes = crate::sensors::diagnose(sample);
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
  "Carte NVIDIA non détectée : seules les mesures du processeur et de la mémoire sont disponibles."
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
            chips,
            diag,
            diag_color,
        }
    }

    fn overlay_rows(&self) -> Vec<OverlayRow> {
        let theme = self.theme;
        let Some(sample) = &self.last else {
            return vec![
                ("CPU", "--".to_string(), theme.dim),
                ("GPU", "--".to_string(), theme.dim),
                ("RAM", "--".to_string(), theme.dim),
                ("VRAM", "--".to_string(), theme.dim),
            ];
        };
        let gpu = sample.gpu.as_ref();
        let gpu_load = gpu.and_then(|g| g.load_pct);
        let gpu_text = match (gpu_load, gpu.and_then(|g| g.temp_c)) {
            (Some(load), Some(temp)) => format!("{:.0}%  {:.0}°C", load, temp),
            (Some(load), None) => format!("{:.0}%", load),
            _ => "N/A".to_string(),
        };
        let gpu_color = match (gpu_load, gpu.and_then(|g| g.temp_c)) {
            (Some(load), Some(temp)) if load < 90.0 => temp_color(temp, theme),
            (Some(load), _) => load_color(load, theme),
            _ => theme.dim,
        };
        let vram = gpu.and_then(|g| g.vram_pct());
        vec![
            (
                "CPU",
                format!("{:.0}%", sample.cpu_pct),
                load_color(sample.cpu_pct, theme),
            ),
            ("GPU", gpu_text, gpu_color),
            (
                "RAM",
                format!("{:.0}%", sample.ram_pct),
                load_color(sample.ram_pct, theme),
            ),
            (
                "VRAM",
                vram.map(|v| format!("{:.0}%", v))
                    .unwrap_or_else(|| "N/A".to_string()),
                vram.map(|v| load_color(v, theme)).unwrap_or(theme.dim),
            ),
        ]
    }

    fn draw_title_bar(
        &mut self,
        ui: &Ui,
        ctx: &egui::Context,
        title: Rect,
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

        let cy = title.center().y;
        let origin = pos2(title.min.x + 4.0, cy);
        let logo_font = font(24.0);
        let glow = with_alpha(theme.accent, 34);
        for (dx, dy) in [(-1.5_f32, -1.5_f32), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
            let at = origin + vec2(dx, dy);
            draw_spaced(painter, at, "GAME PULSE", &logo_font, glow, 3.0, false);
        }
        let width = draw_spaced(
            painter,
            origin,
            "GAME PULSE",
            &logo_font,
            theme.accent,
            3.0,
            true,
        );
        painter.text(
            pos2(origin.x + width + 10.0, cy + 7.0),
            Align2::LEFT_CENTER,
            format!("v{}", VERSION),
            font(11.0),
            theme.dim,
        );

        let mut x = title.max.x;
        let close = Rect::from_center_size(pos2(x - 15.0, cy), vec2(30.0, 30.0));
        x -= 38.0;
        let minimize = Rect::from_center_size(pos2(x - 15.0, cy), vec2(30.0, 30.0));
        x -= 46.0;
        if icon_button(ui, close, theme, "close", WinIcon::Close).clicked() {
            actions.push(Action::Close);
        }
        if icon_button(ui, minimize, theme, "min", WinIcon::Minimize).clicked() {
            actions.push(Action::Minimize);
        }

        let theme_label = format!("THÈME · {}", theme.label.to_uppercase());
        let layout_label = format!("VUE · {}", self.layout.label.to_uppercase());
        let rec_on = self.recorder.recording();
        let buttons: [(Pill, Action); 5] = [
            (
                Pill {
                    id: "rec",
                    label: "REC",
                    tooltip: "Enregistre les mesures dans un fichier CSV",
                    checked: rec_on,
                    danger: true,
                    dot: true,
                },
                Action::Rec,
            ),
            (
                Pill {
                    id: "overlay",
                    label: "OVERLAY",
                    tooltip: "Petit affichage transparent qui reste au-dessus du jeu (double-clic pour le fermer)",
                    checked: self.overlay_open,
                    danger: false,
                    dot: false,
                },
                Action::Overlay,
            ),
            (
                Pill {
                    id: "pin",
                    label: "ÉPINGLER",
                    tooltip: "Garde cette fenêtre au premier plan",
                    checked: self.settings.always_on_top,
                    danger: false,
                    dot: false,
                },
                Action::Pin,
            ),
            (
                Pill {
                    id: "layout",
                    label: &layout_label,
                    tooltip: "Change la façade : Classique, Compact ou Cockpit",
                    checked: false,
                    danger: false,
                    dot: false,
                },
                Action::Layout,
            ),
            (
                Pill {
                    id: "theme",
                    label: &theme_label,
                    tooltip: "Change les couleurs",
                    checked: false,
                    danger: false,
                    dot: false,
                },
                Action::Theme,
            ),
        ];
        for (pill, action) in buttons {
            let w = pill_width(painter, &pill);
            let rect = Rect::from_min_size(pos2(x - w, cy - 15.0), vec2(w, 30.0));
            x -= w + 8.0;
            if pill_button(ui, rect, theme, &pill).clicked() {
                actions.push(action);
            }
        }
    }

    /// Fait glisser les jauges vers leur nouvelle valeur, à 25 images par seconde au plus
    /// (pour ne pas redessiner la fenêtre sans arrêt).
    fn smooth_gauges(&mut self, ctx: &egui::Context, view: &View) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        let mut moving = false;
        for i in 0..5 {
            let target = view.values[i].unwrap_or(0.0);
            let next = smooth_towards(self.shown[i], target, dt);
            if next != target {
                moving = true;
            }
            self.shown[i] = next;
        }
        if moving {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }

    fn draw_body(&self, ui: &Ui, arrangement: &Arrangement, view: &View) {
        let theme = self.theme;
        let painter = ui.painter();

        for (i, rect) in arrangement.gauges.iter().enumerate() {
            draw_card(painter, *rect, theme, 22.0);
            let shown = self.shown[i];
            let gauge = Gauge {
                title: GAUGE_TITLES[i],
                unit: GAUGE_UNITS[i],
                value: view.values[i],
                shown,
                maximum: 100.0,
                subtitle: &view.subtitles[i],
                is_temperature: i == 4,
            };
            draw_gauge(painter, *rect, theme, &gauge);
        }

        let graph = arrangement.graph;
        draw_card(painter, graph, theme, 22.0);
        let inner = graph.shrink2(vec2(14.0, 8.0));
        let series = [
            GraphSeries {
                label: "CPU",
                color: theme.cpu,
                values: self.history.series(Series::Cpu),
            },
            GraphSeries {
                label: "GPU",
                color: theme.gpu,
                values: self.history.series(Series::Gpu),
            },
            GraphSeries {
                label: "RAM",
                color: theme.ram,
                values: self.history.series(Series::Ram),
            },
        ];
        draw_graph(painter, inner, theme, &series, self.history.size());
        painter.text(
            pos2(inner.max.x - 2.0, inner.min.y + 14.0),
            Align2::RIGHT_CENTER,
            "2 dernières minutes",
            font(11.0),
            theme.dim,
        );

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

        for (i, rect) in arrangement.chips.iter().enumerate() {
            draw_chip(painter, *rect, theme, CHIP_TITLES[i], &view.chips[i]);
        }
    }

    fn draw_bottom_bar(&mut self, ui: &Ui, bar: Rect, view: &View, actions: &mut Vec<Action>) {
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

    /// Zones sur les bords de la fenêtre pour la redimensionner (elle n'a pas de bordure Windows).
    fn resize_handles(&self, ui: &Ui, ctx: &egui::Context, full: Rect) {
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
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        }
    }

    fn show_overlay(&mut self, ctx: &egui::Context) {
        let theme = self.theme;
        let rows = self.overlay_rows();
        let mut builder = ViewportBuilder::default()
            .with_title("Game Pulse - overlay")
            .with_inner_size(OVERLAY_SIZE)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false);
        let start = match self.settings.overlay_pos {
            Some(p) => Some(pos2(p[0] as f32, p[1] as f32)),
            None => ctx
                .input(|i| i.viewport().monitor_size)
                .map(|m| pos2(m.x - OVERLAY_SIZE[0] - 30.0, 30.0)),
        };
        if let Some(p) = start {
            builder = builder.with_position(p);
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
                    rect.shrink(1.0),
                    16.0,
                    Stroke::new(1.5, with_alpha(theme.accent, 120)),
                    StrokeKind::Inside,
                );
                let row_height = (rect.height() - 20.0) / rows.len() as f32;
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
        if let Some(rect) = outer {
            self.settings.overlay_pos = Some([rect.min.x as i32, rect.min.y as i32]);
        }
        if close {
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
            "{} mesures={} gpu={} processus={}\n",
            if ok { "OK" } else { "ECHEC" },
            self.received,
            if has_gpu { "oui" } else { "non" },
            self.top.len()
        );
        let _ = std::fs::write(&test.report, text);
        SELFTEST_OK.store(ok, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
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
        self.track_window_position(&ctx);
        let theme = self.theme;
        let view = self.build_view();
        self.smooth_gauges(&ctx, &view);
        let full = ui.max_rect();
        let painter = ui.painter().clone();

        gradient_background(&painter, full, 24.0, theme.bg, theme.bg2);
        painter.rect_stroke(
            full.shrink(1.0),
            24.0,
            Stroke::new(1.5, with_alpha(theme.accent, 90)),
            StrokeKind::Inside,
        );

        let inner = full.shrink2(vec2(MARGIN_X, MARGIN_Y));
        let title = Rect::from_min_size(inner.min, vec2(inner.width(), TITLE_HEIGHT));
        let bar = Rect::from_min_max(pos2(inner.min.x, inner.max.y - BAR_HEIGHT), inner.max);
        let body = Rect::from_min_max(
            pos2(inner.min.x, title.max.y + GAP),
            pos2(inner.max.x, bar.min.y - GAP),
        );
        let arrangement = layouts::arrange(self.layout.key, body);

        let mut actions: Vec<Action> = Vec::new();
        self.draw_body(ui, &arrangement, &view);
        self.draw_title_bar(ui, &ctx, title, &mut actions);
        self.draw_bottom_bar(ui, bar, &view, &mut actions);
        self.resize_handles(ui, &ctx, full);

        for action in actions {
            match action {
                Action::Theme => self.cycle_theme(),
                Action::Layout => self.cycle_layout(&ctx),
                Action::Pin => self.toggle_pin(&ctx),
                Action::Overlay => self.toggle_overlay(),
                Action::Rec => self.toggle_recording(),
                Action::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                Action::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                Action::Sessions => self.open_folder(),
            }
        }
        if self.overlay_open {
            self.show_overlay(&ctx);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.recorder.recording() {
            let _ = self.recorder.stop();
        }
        self.save_settings();
    }
}

/// Un pas de lissage : rapproche `current` de `target` sans jamais le dépasser.
/// Renvoie exactement `target` quand l'écart devient invisible.
pub fn smooth_towards(current: f32, target: f32, dt: f32) -> f32 {
    let diff = target - current;
    if diff.abs() < 0.2 {
        return target;
    }
    current + diff * (1.0 - (-dt.max(0.0) * 18.0).exp())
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

    let settings_path = settings::settings_path();
    let settings = if selftest_mode {
        Settings::default()
    } else {
        settings::load(&settings_path)
    };
    let layout = layouts::get(&settings.layout);

    let mut viewport = ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([layout.size.0, layout.size.1])
        .with_min_inner_size([layout.min_size.0, layout.min_size.1])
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
            eprintln!("Game Pulse n'a pas pu démarrer : {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lissage_des_jauges() {
        // Ne dépasse jamais la cible, dans les deux sens.
        let mut value = 0.0_f32;
        for _ in 0..200 {
            value = smooth_towards(value, 80.0, 0.04);
            assert!(value <= 80.0);
        }
        assert_eq!(value, 80.0, "arrive exactement sur la cible");
        let mut value = 100.0_f32;
        for _ in 0..200 {
            value = smooth_towards(value, 20.0, 0.04);
            assert!(value >= 20.0);
        }
        assert_eq!(value, 20.0);
        // Un petit écart est absorbé tout de suite.
        assert_eq!(smooth_towards(50.0, 50.1, 0.04), 50.1);
        // Ça avance, mais pas d'un coup.
        let step = smooth_towards(0.0, 100.0, 0.04);
        assert!(step > 10.0 && step < 90.0);
        // Un temps nul ou négatif ne fait pas reculer.
        assert!(smooth_towards(0.0, 100.0, -1.0) >= 0.0);
    }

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
    fn widgets_exportes() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        assert!(crate::widgets::gauge_geometry(rect).1 > 0.0);
    }
}
