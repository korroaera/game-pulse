//! Historique court pour les courbes et enregistrement des sessions en CSV.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::{Local, TimeZone};

use crate::sensors::Sample;

/// Les courbes gardées en mémoire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Series {
    Cpu,
    Gpu,
    Ram,
    Vram,
    Temp,
    NetDown,
    NetUp,
}

/// Garde les dernières mesures (par défaut 2 minutes) avec leur heure,
/// pour que les courbes puissent glisser en continu.
#[derive(Clone, Debug)]
pub struct History {
    size: usize,
    times: VecDeque<f64>,
    cpu: VecDeque<f32>,
    gpu: VecDeque<f32>,
    ram: VecDeque<f32>,
    vram: VecDeque<f32>,
    temp: VecDeque<f32>,
    net_down: VecDeque<f32>,
    net_up: VecDeque<f32>,
}

fn push_limited<T>(queue: &mut VecDeque<T>, value: T, size: usize) {
    while queue.len() >= size {
        queue.pop_front();
    }
    queue.push_back(value);
}

impl History {
    pub fn new(size: usize) -> Self {
        let size = size.max(2);
        Self {
            size,
            times: VecDeque::with_capacity(size),
            cpu: VecDeque::with_capacity(size),
            gpu: VecDeque::with_capacity(size),
            ram: VecDeque::with_capacity(size),
            vram: VecDeque::with_capacity(size),
            temp: VecDeque::with_capacity(size),
            net_down: VecDeque::with_capacity(size),
            net_up: VecDeque::with_capacity(size),
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn len(&self) -> usize {
        self.cpu.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cpu.is_empty()
    }

    pub fn push(&mut self, sample: &Sample) {
        let gpu = sample.gpu.as_ref();
        let size = self.size;
        push_limited(&mut self.times, sample.timestamp, size);
        push_limited(&mut self.cpu, sample.cpu_pct, size);
        push_limited(&mut self.ram, sample.ram_pct, size);
        push_limited(
            &mut self.gpu,
            gpu.and_then(|g| g.load_pct).unwrap_or(0.0),
            size,
        );
        push_limited(
            &mut self.vram,
            gpu.and_then(|g| g.vram_pct()).unwrap_or(0.0),
            size,
        );
        push_limited(
            &mut self.temp,
            gpu.and_then(|g| g.temp_c).unwrap_or(0.0),
            size,
        );
        push_limited(&mut self.net_down, sample.net_down_bps as f32, size);
        push_limited(&mut self.net_up, sample.net_up_bps as f32, size);
    }

    /// Heure de chaque mesure (secondes depuis 1970), dans le même ordre que les courbes.
    pub fn times(&self) -> &VecDeque<f64> {
        &self.times
    }

    pub fn series(&self, which: Series) -> &VecDeque<f32> {
        match which {
            Series::Cpu => &self.cpu,
            Series::Gpu => &self.gpu,
            Series::Ram => &self.ram,
            Series::Vram => &self.vram,
            Series::Temp => &self.temp,
            Series::NetDown => &self.net_down,
            Series::NetUp => &self.net_up,
        }
    }

    /// Plus grande valeur d'une courbe sur les `seconds` dernières secondes avant `now`.
    pub fn peak(&self, which: Series, now: f64, seconds: f64) -> f32 {
        let values = self.series(which);
        self.times
            .iter()
            .zip(values.iter())
            .filter(|(t, _)| now - **t <= seconds)
            .map(|(_, v)| *v)
            .fold(0.0_f32, f32::max)
    }
}

/// Colonnes du fichier CSV (la première est l'heure).
pub const COLUMNS: [&str; 14] = [
    "heure",
    "cpu_pct",
    "ram_pct",
    "gpu_pct",
    "gpu_temp_c",
    "vram_mo",
    "gpu_watts",
    "gpu_mhz",
    "ventilo_pct",
    "disque_lecture_mo_s",
    "disque_ecriture_mo_s",
    "reseau_recu_ko_s",
    "reseau_envoye_ko_s",
    "cpu_temp_c",
];

/// Nombre de décimales de chaque colonne de mesure (sans l'heure).
const DIGITS: [usize; 13] = [1, 1, 1, 1, 0, 1, 0, 0, 2, 2, 1, 1, 0];

/// Les 12 valeurs d'une mesure, dans l'ordre des colonnes (sans l'heure).
pub fn sample_values(sample: &Sample) -> [Option<f64>; 13] {
    let gpu = sample.gpu.as_ref();
    let g = |value: Option<f32>| value.map(f64::from);
    [
        Some(sample.cpu_pct as f64),
        Some(sample.ram_pct as f64),
        g(gpu.and_then(|x| x.load_pct)),
        g(gpu.and_then(|x| x.temp_c)),
        g(gpu.and_then(|x| x.vram_used_mb)),
        g(gpu.and_then(|x| x.power_w)),
        g(gpu.and_then(|x| x.clock_mhz)),
        g(gpu.and_then(|x| x.fan_pct)),
        Some(sample.disk_read_bps / 1_048_576.0),
        Some(sample.disk_write_bps / 1_048_576.0),
        Some(sample.net_down_bps / 1024.0),
        Some(sample.net_up_bps / 1024.0),
        sample
            .cpu_temp
            .filter(|t| t.is_sensor())
            .map(|t| f64::from(t.celsius)),
    ]
}

fn format_time(timestamp: f64) -> String {
    let secs = timestamp.floor() as i64;
    match Local.timestamp_opt(secs, 0).single() {
        Some(time) => time.format("%Y-%m-%d %H:%M:%S").to_string(),
        None => String::new(),
    }
}

/// Une ligne CSV complète (heure + 12 valeurs, vides si la mesure n'existe pas).
pub fn csv_line(sample: &Sample) -> String {
    let mut fields = vec![format_time(sample.timestamp)];
    for (value, digits) in sample_values(sample).iter().zip(DIGITS) {
        fields.push(match value {
            Some(v) => format!("{:.*}", digits, v),
            None => String::new(),
        });
    }
    fields.join(",")
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunningStat {
    pub count: u32,
    pub total: f64,
    pub minimum: f64,
    pub maximum: f64,
}

impl RunningStat {
    pub fn add(&mut self, value: f64) {
        if self.count == 0 {
            self.minimum = value;
            self.maximum = value;
        } else {
            self.minimum = self.minimum.min(value);
            self.maximum = self.maximum.max(value);
        }
        self.count += 1;
        self.total += value;
    }

    pub fn average(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.total / self.count as f64
        }
    }
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub path: PathBuf,
    pub duration_s: f64,
    pub rows: usize,
    stats: Vec<RunningStat>,
}

impl Summary {
    /// Statistiques d'une colonne par son nom (ex. "cpu_pct").
    pub fn stat(&self, column: &str) -> Option<&RunningStat> {
        let index = COLUMNS.iter().position(|c| *c == column)?;
        if index == 0 {
            return None;
        }
        self.stats.get(index - 1)
    }
}

pub fn default_record_folder() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GamePulse")
}

pub fn format_duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let secs = total % 60;
    let minutes_total = total / 60;
    let minutes = minutes_total % 60;
    let hours = minutes_total / 60;
    if hours > 0 {
        format!("{} h {:02} min", hours, minutes)
    } else if minutes_total > 0 {
        format!("{} min {:02} s", minutes_total, secs)
    } else {
        format!("{} s", secs)
    }
}

/// Résumé d'une session en une phrase, pour la barre d'état.
pub fn describe(summary: &Summary) -> String {
    let mut text = format!(
        "Session de {} enregistrée",
        format_duration(summary.duration_s)
    );
    let mut details: Vec<String> = Vec::new();
    if let Some(cpu) = summary.stat("cpu_pct").filter(|s| s.count > 0) {
        details.push(format!(
            "CPU moy. {:.0} % (max {:.0} %)",
            cpu.average(),
            cpu.maximum
        ));
    }
    if let Some(gpu) = summary.stat("gpu_pct").filter(|s| s.count > 0) {
        details.push(format!(
            "GPU moy. {:.0} % (max {:.0} %)",
            gpu.average(),
            gpu.maximum
        ));
    }
    if let Some(temp) = summary.stat("gpu_temp_c").filter(|s| s.count > 0) {
        details.push(format!("température GPU max {:.0} °C", temp.maximum));
    }
    if let Some(temp) = summary.stat("cpu_temp_c").filter(|s| s.count > 0) {
        details.push(format!("température CPU max {:.0} °C", temp.maximum));
    }
    if !details.is_empty() {
        text.push_str(" : ");
        text.push_str(&details.join(", "));
    }
    text.push('.');
    text
}

/// Écrit une ligne par seconde dans un fichier CSV pendant une session de jeu.
pub struct CsvRecorder {
    folder: PathBuf,
    path: Option<PathBuf>,
    writer: Option<BufWriter<File>>,
    started: Option<Instant>,
    rows: usize,
    stats: Vec<RunningStat>,
}

impl CsvRecorder {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            path: None,
            writer: None,
            started: None,
            rows: 0,
            stats: vec![RunningStat::default(); 13],
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn recording(&self) -> bool {
        self.writer.is_some()
    }

    pub fn elapsed(&self) -> f64 {
        self.started
            .map(|s| s.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn start(&mut self) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.folder)?;
        let name = Local::now().format("session_%Y%m%d_%H%M%S.csv").to_string();
        let path = self.folder.join(name);
        let mut writer = BufWriter::new(File::create(&path)?);
        writeln!(writer, "{}", COLUMNS.join(","))?;
        writer.flush()?;
        self.writer = Some(writer);
        self.path = Some(path.clone());
        self.started = Some(Instant::now());
        self.rows = 0;
        self.stats = vec![RunningStat::default(); 13];
        Ok(path)
    }

    /// Ajoute une ligne. Sans effet si aucune session n'est en cours.
    pub fn write(&mut self, sample: &Sample) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };
        let ok = writeln!(writer, "{}", csv_line(sample)).is_ok() && writer.flush().is_ok();
        if !ok {
            return;
        }
        self.rows += 1;
        for (stat, value) in self.stats.iter_mut().zip(sample_values(sample)) {
            if let Some(v) = value {
                stat.add(v);
            }
        }
    }

    pub fn stop(&mut self) -> Option<Summary> {
        let mut writer = self.writer.take()?;
        let _ = writer.flush();
        let duration = self.elapsed();
        self.started = None;
        Some(Summary {
            path: self.path.clone().unwrap_or_default(),
            duration_s: duration,
            rows: self.rows,
            stats: self.stats.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::GpuInfo;

    fn sample(cpu: f32) -> Sample {
        Sample {
            timestamp: 1_700_000_000.0,
            cpu_pct: cpu,
            ram_pct: 55.0,
            net_down_bps: 2048.0,
            gpu: Some(GpuInfo {
                name: "GPU".into(),
                temp_c: Some(61.0),
                load_pct: Some(73.0),
                vram_used_mb: Some(3000.0),
                vram_total_mb: Some(8192.0),
                power_w: Some(120.0),
                power_tdp_pct: None,
                clock_mhz: Some(1800.0),
                fan_pct: Some(45.0),
            }),
            ..Sample::default()
        }
    }

    fn temp_folder(name: &str) -> PathBuf {
        let unique = format!(
            "gamepulse_test_{}_{}_{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        std::env::temp_dir().join(unique)
    }

    #[test]
    fn csv_temperature_cpu_seulement_avec_capteur() {
        use crate::cpu_temp::{CpuTemp, TempSource};
        let mut s = sample(10.0);
        assert_eq!(COLUMNS.len(), sample_values(&s).len() + 1);
        assert_eq!(csv_line(&s).split(',').count(), COLUMNS.len());
        assert_eq!(COLUMNS.last(), Some(&"cpu_temp_c"));
        assert_eq!(csv_line(&s).split(',').next_back(), Some(""));
        s.cpu_temp = Some(CpuTemp {
            celsius: 44.6,
            source: TempSource::Acpi,
        });
        assert_eq!(csv_line(&s).split(',').next_back(), Some(""));
        s.cpu_temp = Some(CpuTemp {
            celsius: 44.6,
            source: TempSource::Sensor,
        });
        assert_eq!(csv_line(&s).split(',').next_back(), Some("45"));
    }

    #[test]
    fn taille_maximale() {
        let mut history = History::new(3);
        for value in 0..5 {
            history.push(&sample(value as f32));
        }
        let cpu: Vec<f32> = history.series(Series::Cpu).iter().copied().collect();
        assert_eq!(cpu, vec![2.0, 3.0, 4.0]);
        assert_eq!(history.len(), 3);
        assert_eq!(history.size(), 3);
        assert_eq!(history.times().len(), 3);
        assert_eq!(history.series(Series::NetDown).len(), 3);
    }

    #[test]
    fn sans_carte_graphique() {
        let mut history = History::new(10);
        let mut s = sample(10.0);
        s.gpu = None;
        history.push(&s);
        assert_eq!(history.series(Series::Gpu).back(), Some(&0.0));
        assert_eq!(history.series(Series::Temp).back(), Some(&0.0));
        assert!(!history.is_empty());
    }

    #[test]
    fn reseau_dans_l_historique() {
        let mut history = History::new(10);
        history.push(&sample(10.0));
        assert_eq!(history.series(Series::NetDown).back(), Some(&2048.0));
        assert_eq!(history.series(Series::NetUp).back(), Some(&0.0));
    }

    #[test]
    fn pic_recent() {
        let mut history = History::new(10);
        for (i, down) in [100.0_f64, 9000.0, 300.0].iter().enumerate() {
            let mut s = sample(10.0);
            s.timestamp = 1000.0 + i as f64;
            s.net_down_bps = *down;
            history.push(&s);
        }
        assert_eq!(history.peak(Series::NetDown, 1002.0, 10.0), 9000.0);
        // Sur la dernière seconde seulement, le pic de 9000 est exclu.
        assert_eq!(history.peak(Series::NetDown, 1002.0, 0.5), 300.0);
        assert_eq!(History::new(5).peak(Series::Cpu, 0.0, 10.0), 0.0);
    }

    #[test]
    fn ligne_csv() {
        let line = csv_line(&sample(42.0));
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(fields.len(), COLUMNS.len());
        assert_eq!(fields[1], "42.0");
        assert_eq!(fields[3], "73.0");
        assert_eq!(fields[5], "3000");
        assert_eq!(fields[11], "2.0");
        let mut s = sample(42.0);
        s.gpu = None;
        let line = csv_line(&s);
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(fields.len(), COLUMNS.len());
        assert_eq!(fields[3], "");
        assert_eq!(fields[4], "");
    }

    #[test]
    fn statistiques() {
        let mut stat = RunningStat::default();
        for value in [10.0, 30.0, 20.0] {
            stat.add(value);
        }
        assert_eq!(stat.minimum, 10.0);
        assert_eq!(stat.maximum, 30.0);
        assert_eq!(stat.average(), 20.0);
        assert_eq!(stat.count, 3);
        assert_eq!(RunningStat::default().average(), 0.0);
    }

    #[test]
    fn session_complete() {
        let folder = temp_folder("session");
        let mut recorder = CsvRecorder::new(folder.clone());
        assert!(!recorder.recording());
        let path = recorder.start().unwrap();
        assert!(recorder.recording());
        for value in [10.0, 20.0, 30.0] {
            recorder.write(&sample(value));
        }
        let summary = recorder.stop().unwrap();
        assert!(!recorder.recording());
        assert_eq!(summary.rows, 3);
        assert_eq!(summary.stat("cpu_pct").unwrap().average(), 20.0);
        assert_eq!(summary.stat("cpu_pct").unwrap().maximum, 30.0);
        assert!(summary.stat("heure").is_none());
        assert!(summary.stat("inconnue").is_none());
        let content = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], COLUMNS.join(","));
        let text = describe(&summary);
        assert!(text.contains("Session de"));
        assert!(text.contains("CPU moy."));
        assert!(text.ends_with('.'));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn ecriture_sans_session_ignoree() {
        let folder = temp_folder("vide");
        let mut recorder = CsvRecorder::new(folder.clone());
        recorder.write(&sample(10.0));
        assert!(recorder.stop().is_none());
        assert!(!folder.exists());
    }

    #[test]
    fn durees() {
        assert_eq!(format_duration(45.0), "45 s");
        assert_eq!(format_duration(125.0), "2 min 05 s");
        assert_eq!(format_duration(3720.0), "1 h 02 min");
        assert_eq!(format_duration(-3.0), "0 s");
    }
}
