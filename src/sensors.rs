//! Mesures : processeur, mémoire, disque, réseau et carte graphique NVIDIA.
//!
//! Rien n'est écrit sur le disque et rien n'est envoyé sur internet.

use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::cpu_temp::CpuTemp;

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuInfo {
    pub name: String,
    pub temp_c: Option<f32>,
    pub load_pct: Option<f32>,
    pub vram_used_mb: Option<f32>,
    pub vram_total_mb: Option<f32>,
    pub power_w: Option<f32>,
    /// Puissance en pourcentage de la puissance maximale prévue (TDP), pour les cartes non NVIDIA.
    pub power_tdp_pct: Option<f32>,
    pub clock_mhz: Option<f32>,
    pub fan_pct: Option<f32>,
}

impl GpuInfo {
    pub fn vram_pct(&self) -> Option<f32> {
        match (self.vram_used_mb, self.vram_total_mb) {
            (Some(used), Some(total)) if total > 0.0 => Some(100.0 * used / total),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcInfo {
    pub name: String,
    pub cpu_pct: f32,
    pub ram_mb: f32,
    pub count: u32,
}

impl ProcInfo {
    pub fn label(&self) -> String {
        if self.count > 1 {
            format!("{} ({})", self.name, self.count)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sample {
    /// Secondes depuis le 1er janvier 1970.
    pub timestamp: f64,
    pub cpu_pct: f32,
    pub cpu_ghz: Option<f32>,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    /// Débit de la carte réseau principale, en octets par seconde.
    pub net_down_bps: f64,
    pub net_up_bps: f64,
    /// Nom de la carte réseau principale (ex. « Ethernet »).
    pub net_name: Option<String>,
    pub gpu: Option<GpuInfo>,
    /// Température du processeur (outil de capteurs ou zone ACPI).
    pub cpu_temp: Option<CpuTemp>,
    /// `None` = le classement n'a pas été recalculé à ce tour.
    pub top: Option<Vec<ProcInfo>>,
}

pub fn now_unix() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Débit par seconde à partir d'un nombre d'octets échangés pendant `seconds`.
pub fn per_second(bytes: u64, seconds: f64) -> f64 {
    if seconds <= 0.0 {
        0.0
    } else {
        bytes as f64 / seconds
    }
}

pub fn clean_name(name: &str) -> String {
    let mut name = name.trim().to_string();
    if name.to_lowercase().ends_with(".exe") {
        name.truncate(name.len() - 4);
    }
    if name.is_empty() {
        "?".to_string()
    } else {
        name
    }
}

/// Une carte réseau virtuelle (VPN, machine virtuelle, boucle locale...) n'est pas la carte principale.
pub fn is_virtual_adapter(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "loopback",
        "pseudo",
        "vethernet",
        "vmware",
        "virtualbox",
        "vbox",
        "hyper-v",
        "bluetooth",
        "isatap",
        "teredo",
        "wsl",
        "docker",
        "tap-",
        "tailscale",
        "npcap",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

/// Choisit la carte réseau principale : la plus utilisée depuis le démarrage,
/// en ignorant les cartes virtuelles (sauf s'il n'y en a pas d'autre).
///
/// `candidates` : (nom, total d'octets reçus + envoyés). Renvoie l'index choisi.
pub fn pick_primary(candidates: &[(String, u64)]) -> Option<usize> {
    let best = |only_real: bool| {
        candidates
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| !only_real || !is_virtual_adapter(name))
            .max_by(|a, b| a.1.1.cmp(&b.1.1).then(b.1.0.cmp(&a.1.0)))
            .map(|(index, _)| index)
    };
    best(true).or_else(|| best(false))
}

/// Regroupe les processus du même nom (ex. 12 fois chrome) et garde les plus gourmands.
///
/// `rows` : liste de (nom, cpu en %, mémoire en Mo).
pub fn aggregate_processes(rows: &[(String, f32, f32)], count: usize) -> Vec<ProcInfo> {
    let mut groups: HashMap<String, ProcInfo> = HashMap::new();
    for (name, cpu, ram) in rows {
        let key = clean_name(name);
        let entry = groups.entry(key.clone()).or_insert(ProcInfo {
            name: key,
            cpu_pct: 0.0,
            ram_mb: 0.0,
            count: 0,
        });
        entry.cpu_pct += cpu;
        entry.ram_mb += ram;
        entry.count += 1;
    }
    let mut ranked: Vec<ProcInfo> = groups.into_values().collect();
    ranked.sort_by(|a, b| {
        b.cpu_pct
            .total_cmp(&a.cpu_pct)
            .then(b.ram_mb.total_cmp(&a.ram_mb))
            .then(a.name.cmp(&b.name))
    });
    ranked.truncate(count);
    ranked
}

/// Explique en français ce qui limite probablement les performances.
pub fn diagnose(sample: &Sample) -> Vec<String> {
    let mut notes = Vec::new();
    let gpu = sample.gpu.as_ref();
    let gpu_load = gpu.and_then(|g| g.load_pct);
    if gpu_load.is_some_and(|load| load >= 95.0) {
        notes.push("Carte graphique à fond : c'est elle qui limite les FPS.".to_string());
    }
    if sample.cpu_pct >= 90.0 && gpu_load.is_none_or(|load| load < 80.0) {
        notes.push(
            "Processeur saturé : il freine la carte graphique (goulot d'étranglement).".to_string(),
        );
    }
    if sample.ram_pct >= 90.0 {
        notes.push("Mémoire presque pleine : ferme des programmes.".to_string());
    }
    if gpu
        .and_then(|g| g.vram_pct())
        .is_some_and(|pct| pct >= 92.0)
    {
        notes.push("Mémoire vidéo presque pleine : baisse la qualité des textures.".to_string());
    }
    if let Some(cpu) = sample
        .cpu_temp
        .filter(|t| t.is_sensor() && t.celsius >= 90.0)
    {
        notes.push(format!(
            "Processeur très chaud ({} °C) : vérifie le refroidissement.",
            cpu.celsius as i32
        ));
    }
    if let Some(temp) = gpu.and_then(|g| g.temp_c) {
        if temp >= 83.0 {
            notes.push(format!(
                "Carte graphique très chaude ({} °C) : vérifie la ventilation.",
                temp as i32
            ));
        }
    }
    notes
}

/// Débit de disque : octets par seconde.
pub fn format_rate(bytes_per_s: f64) -> String {
    const UNITS: [&str; 4] = ["o/s", "Ko/s", "Mo/s", "Go/s"];
    let mut value = bytes_per_s.max(0.0);
    for (index, unit) in UNITS.iter().enumerate() {
        if value < 1024.0 || index == UNITS.len() - 1 {
            return if index == 0 {
                format!("{:.0} {}", value, unit)
            } else {
                format!("{:.1} {}", value, unit)
            };
        }
        value /= 1024.0;
    }
    "0 o/s".to_string()
}

/// Débit réseau en bits par seconde, comme le Gestionnaire des tâches (Kbit/s, Mbit/s...).
pub fn format_bitrate(bytes_per_s: f64) -> String {
    const UNITS: [&str; 4] = ["bit/s", "Kbit/s", "Mbit/s", "Gbit/s"];
    let mut value = (bytes_per_s * 8.0).max(0.0);
    for (index, unit) in UNITS.iter().enumerate() {
        if value < 1000.0 || index == UNITS.len() - 1 {
            return if index == 0 {
                format!("{:.0} {}", value, unit)
            } else {
                format!("{:.1} {}", value, unit)
            };
        }
        value /= 1000.0;
    }
    "0 bit/s".to_string()
}

/// 850 -> "850 Mo", 1536 -> "1.5 Go".
pub fn format_ram(megabytes: f32) -> String {
    if megabytes >= 1024.0 {
        format!("{:.1} Go", megabytes / 1024.0)
    } else {
        format!("{} Mo", megabytes.round() as i64)
    }
}

/// Nom de la carte raccourci pour tenir dans une jauge, en gardant le modele :
/// "NVIDIA GeForce GTX 1070" -> "GTX 1070", "AMD Radeon RX 6700 XT" -> "RX 6700 XT",
/// "Intel(R) Arc(TM) A770 Graphics" -> "Arc A770".
pub fn short_gpu_name(name: &str) -> String {
    let cleaned = name
        .replace("(R)", "")
        .replace("(r)", "")
        .replace("(TM)", "")
        .replace("(tm)", "")
        .replace(['\u{00AE}', '\u{2122}'], "");
    let mut name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    for prefix in ["NVIDIA ", "GeForce ", "AMD ", "ATI ", "Intel "] {
        let stripped = name.strip_prefix(prefix).map(str::to_string);
        if let Some(rest) = stripped {
            name = rest;
        }
    }
    // "Radeon RX 6700 XT" -> "RX 6700 XT" ; "Radeon Graphics" reste tel quel.
    let stripped = name
        .strip_prefix("Radeon ")
        .filter(|rest| {
            ["RX ", "R9 ", "R7 ", "R5 ", "R3 ", "HD "]
                .iter()
                .any(|model| rest.starts_with(model))
        })
        .map(str::to_string);
    if let Some(rest) = stripped {
        name = rest;
    }
    let stripped = name.strip_suffix(" Series").map(str::to_string);
    if let Some(rest) = stripped {
        name = rest;
    }
    if name.starts_with("Arc ") {
        let stripped = name.strip_suffix(" Graphics").map(str::to_string);
        if let Some(rest) = stripped {
            name = rest;
        }
    }
    name
}

/// Lecture de la carte graphique NVIDIA avec NVML (la bibliothèque des pilotes).
/// Beaucoup plus léger que de lancer `nvidia-smi` à chaque mesure.
pub struct GpuReader {
    nvml: Nvml,
}

impl GpuReader {
    pub fn new() -> Option<Self> {
        let nvml = Nvml::init().ok()?;
        if nvml.device_count().ok()? == 0 {
            return None;
        }
        Some(Self { nvml })
    }

    pub fn read(&self) -> Option<GpuInfo> {
        let device = self.nvml.device_by_index(0).ok()?;
        let util = device.utilization_rates().ok();
        let memory = device.memory_info().ok();
        Some(GpuInfo {
            name: device.name().unwrap_or_default(),
            temp_c: device
                .temperature(TemperatureSensor::Gpu)
                .ok()
                .map(|v| v as f32),
            load_pct: util.map(|u| u.gpu as f32),
            vram_used_mb: memory.as_ref().map(|m| m.used as f32 / 1_048_576.0),
            vram_total_mb: memory.as_ref().map(|m| m.total as f32 / 1_048_576.0),
            power_w: device.power_usage().ok().map(|mw| mw as f32 / 1000.0),
            power_tdp_pct: None,
            clock_mhz: device.clock_info(Clock::Graphics).ok().map(|v| v as f32),
            fan_pct: device.fan_speed(0).ok().map(|v| v as f32),
        })
    }
}

/// Mesures rapides : processeur, mémoire, réseau.
pub struct FastCollector {
    sys: System,
    networks: Networks,
    last: Instant,
    /// Nombre de mesures faites (la fréquence de secours est lue de temps en temps).
    ticks: u32,
}

impl FastCollector {
    pub fn new() -> Option<Self> {
        let mut sys = System::new().ok()?;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let networks = Networks::new_with_refreshed_list().ok()?;
        Some(Self {
            sys,
            networks,
            last: Instant::now(),
            ticks: 0,
        })
    }

    pub fn sample(&mut self) -> Sample {
        let now = Instant::now();
        let seconds = now.duration_since(self.last).as_secs_f64().max(0.001);
        self.last = now;

        self.sys.refresh_cpu_usage();
        if self.ticks % 8 == 0 {
            self.sys.refresh_cpu_frequency();
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.sys.refresh_memory();
        self.networks.refresh(true);

        let total = self.sys.total_memory();
        let available = self.sys.available_memory().min(total);
        let used = total - available;
        let ram_pct = if total > 0 {
            100.0 * used as f32 / total as f32
        } else {
            0.0
        };
        let ghz = self
            .sys
            .cpus()
            .first()
            .map(|cpu| cpu.frequency() as f32 / 1000.0)
            .filter(|ghz| *ghz > 0.0);

        // Carte réseau principale : ses débits et son nom.
        let mut adapters: Vec<(String, u64, u64, u64)> = Vec::new();
        for (name, data) in self.networks.iter() {
            adapters.push((
                name.to_string_lossy().to_string(),
                data.received(),
                data.transmitted(),
                data.total_received()
                    .saturating_add(data.total_transmitted()),
            ));
        }
        let candidates: Vec<(String, u64)> = adapters
            .iter()
            .map(|(n, _, _, t)| (n.clone(), *t))
            .collect();
        let (net_name, down, up) = match pick_primary(&candidates) {
            Some(index) => (
                Some(adapters[index].0.clone()),
                adapters[index].1,
                adapters[index].2,
            ),
            None => (None, 0, 0),
        };

        Sample {
            timestamp: now_unix(),
            cpu_pct: self.sys.global_cpu_usage().clamp(0.0, 100.0),
            cpu_ghz: ghz,
            ram_pct,
            ram_used_gb: used as f32 / 1_073_741_824.0,
            ram_total_gb: total as f32 / 1_073_741_824.0,
            net_down_bps: per_second(down, seconds),
            net_up_bps: per_second(up, seconds),
            net_name,
            ..Sample::default()
        }
    }
}

/// Résultat d'une lecture des processus.
#[derive(Clone, Debug, Default)]
pub struct ProcSnapshot {
    pub top: Vec<ProcInfo>,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
}

/// Classement des processus (plus lourd : lu à part, moins souvent).
pub struct ProcessCollector {
    sys: System,
    cpu_count: f32,
    last: Instant,
}

impl ProcessCollector {
    pub fn new() -> Option<Self> {
        let sys = System::new().ok()?;
        let cpu_count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1) as f32;
        let mut collector = Self {
            sys,
            cpu_count,
            last: Instant::now(),
        };
        collector.refresh();
        Some(collector)
    }

    fn refresh(&mut self) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage(),
        );
    }

    pub fn snapshot(&mut self, count: usize) -> ProcSnapshot {
        let now = Instant::now();
        let seconds = now.duration_since(self.last).as_secs_f64().max(0.001);
        self.last = now;
        self.refresh();

        let mut rows: Vec<(String, f32, f32)> = Vec::new();
        let mut read = 0u64;
        let mut written = 0u64;
        for process in self.sys.processes().values() {
            let usage = process.disk_usage();
            read += usage.read_bytes;
            written += usage.written_bytes;
            if process.pid().as_u32() == 0 {
                continue;
            }
            let name = sysinfo::Process::name(process)
                .to_string_lossy()
                .to_string();
            rows.push((
                name,
                process.cpu_usage() / self.cpu_count,
                process.memory() as f32 / 1_048_576.0,
            ));
        }
        ProcSnapshot {
            top: aggregate_processes(&rows, count),
            disk_read_bps: per_second(read, seconds),
            disk_write_bps: per_second(written, seconds),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu() -> GpuInfo {
        GpuInfo {
            name: "NVIDIA GeForce GTX 1070".into(),
            temp_c: Some(61.0),
            load_pct: Some(73.0),
            vram_used_mb: Some(3000.0),
            vram_total_mb: Some(8192.0),
            power_w: Some(120.0),
            power_tdp_pct: None,
            clock_mhz: Some(1800.0),
            fan_pct: Some(45.0),
        }
    }

    pub(crate) fn sample() -> Sample {
        Sample {
            timestamp: 1000.0,
            cpu_pct: 42.0,
            cpu_ghz: Some(4.0),
            ram_pct: 55.0,
            ram_used_gb: 17.5,
            ram_total_gb: 31.9,
            gpu: Some(gpu()),
            ..Sample::default()
        }
    }

    #[test]
    fn debit_par_seconde() {
        assert_eq!(per_second(300, 2.0), 150.0);
        assert_eq!(per_second(300, 0.0), 0.0);
    }

    #[test]
    fn nettoyage_des_noms() {
        assert_eq!(clean_name("chrome.exe"), "chrome");
        assert_eq!(clean_name("Game.EXE"), "Game");
        assert_eq!(clean_name("  "), "?");
        assert_eq!(clean_name(""), "?");
    }

    #[test]
    fn regroupement_par_nom() {
        let rows = vec![
            ("chrome.exe".to_string(), 5.0, 100.0),
            ("Chrome.exe".to_string(), 3.0, 50.0),
            ("chrome.exe".to_string(), 2.0, 10.0),
            ("game.exe".to_string(), 20.0, 2000.0),
        ];
        let result = aggregate_processes(&rows, 6);
        assert_eq!(result[0].name, "game");
        let chrome = result.iter().find(|p| p.name == "chrome").unwrap();
        assert_eq!(chrome.count, 2);
        assert_eq!(chrome.cpu_pct, 7.0);
        assert_eq!(chrome.label(), "chrome (2)");
        assert_eq!(result[0].label(), "game");
    }

    #[test]
    fn limite_du_classement() {
        let rows: Vec<(String, f32, f32)> = (0..10)
            .map(|i| (format!("p{i}.exe"), i as f32, 1.0))
            .collect();
        assert_eq!(aggregate_processes(&rows, 4).len(), 4);
        assert_eq!(aggregate_processes(&rows, 4)[0].name, "p9");
    }

    #[test]
    fn cartes_virtuelles() {
        assert!(is_virtual_adapter("Loopback Pseudo-Interface 1"));
        assert!(is_virtual_adapter("vEthernet (WSL)"));
        assert!(is_virtual_adapter("VMware Network Adapter VMnet8"));
        assert!(!is_virtual_adapter("Ethernet"));
        assert!(!is_virtual_adapter("Wi-Fi"));
    }

    #[test]
    fn carte_reseau_principale() {
        let list = vec![
            ("Loopback Pseudo-Interface 1".to_string(), 9_000_000u64),
            ("vEthernet (Default Switch)".to_string(), 8_000_000),
            ("Ethernet".to_string(), 5_000),
            ("Wi-Fi".to_string(), 1_000),
        ];
        assert_eq!(pick_primary(&list), Some(2));
        let only_virtual = vec![
            ("Loopback Pseudo-Interface 1".to_string(), 10u64),
            ("vEthernet (WSL)".to_string(), 20),
        ];
        assert_eq!(pick_primary(&only_virtual), Some(1));
        assert_eq!(pick_primary(&[]), None);
        // À égalité, le choix est stable (ordre alphabétique).
        let tie = vec![("B".to_string(), 0u64), ("A".to_string(), 0)];
        assert_eq!(pick_primary(&tie), Some(1));
    }

    #[test]
    fn vram_en_pourcentage() {
        assert_eq!(gpu().vram_pct().map(|v| v.round()), Some(37.0));
        assert_eq!(GpuInfo::default().vram_pct(), None);
    }

    #[test]
    fn diagnostic_tout_va_bien() {
        assert!(diagnose(&sample()).is_empty());
    }

    #[test]
    fn diagnostic_gpu_a_fond() {
        let mut s = sample();
        s.gpu.as_mut().unwrap().load_pct = Some(99.0);
        assert!(diagnose(&s).iter().any(|n| n.contains("graphique")));
    }

    #[test]
    fn diagnostic_goulot_processeur() {
        let mut s = sample();
        s.cpu_pct = 96.0;
        s.gpu.as_mut().unwrap().load_pct = Some(50.0);
        assert!(diagnose(&s).iter().any(|n| n.contains("Processeur")));
        s.gpu.as_mut().unwrap().load_pct = Some(90.0);
        assert!(!diagnose(&s).iter().any(|n| n.contains("Processeur")));
    }

    #[test]
    fn diagnostic_memoires_et_temperature() {
        let mut s = sample();
        s.ram_pct = 95.0;
        assert!(
            diagnose(&s)
                .iter()
                .any(|n| n.contains("Mémoire presque pleine"))
        );
        let mut s = sample();
        s.gpu.as_mut().unwrap().vram_used_mb = Some(8000.0);
        assert!(diagnose(&s).iter().any(|n| n.contains("vidéo")));
        let mut s = sample();
        s.gpu.as_mut().unwrap().temp_c = Some(88.0);
        assert!(diagnose(&s).iter().any(|n| n.contains("chaude")));
    }

    #[test]
    fn diagnostic_processeur_tres_chaud() {
        use crate::cpu_temp::{CpuTemp, TempSource};
        let mut s = Sample::default();
        s.cpu_temp = Some(CpuTemp {
            celsius: 95.0,
            source: TempSource::Sensor,
        });
        assert!(
            diagnose(&s)
                .iter()
                .any(|n| n.contains("Processeur très chaud"))
        );
        // Une zone ACPI n'est pas la température du processeur : pas d'alerte.
        s.cpu_temp = Some(CpuTemp {
            celsius: 95.0,
            source: TempSource::Acpi,
        });
        assert!(diagnose(&s).is_empty());
        s.cpu_temp = Some(CpuTemp {
            celsius: 70.0,
            source: TempSource::Sensor,
        });
        assert!(diagnose(&s).is_empty());
    }

    #[test]
    fn diagnostic_sans_carte_nvidia() {
        let mut s = sample();
        s.gpu = None;
        assert!(diagnose(&s).is_empty());
        s.cpu_pct = 97.0;
        assert_eq!(diagnose(&s).len(), 1);
    }

    #[test]
    fn formats() {
        assert_eq!(format_rate(0.0), "0 o/s");
        assert_eq!(format_rate(2048.0), "2.0 Ko/s");
        assert_eq!(format_rate(5.0 * 1_048_576.0), "5.0 Mo/s");
        assert_eq!(format_ram(850.0), "850 Mo");
        assert_eq!(format_ram(1536.0), "1.5 Go");
        assert_eq!(short_gpu_name("NVIDIA GeForce GTX 1070"), "GTX 1070");
        assert_eq!(short_gpu_name("Radeon X"), "Radeon X");
        assert_eq!(short_gpu_name(""), "");
        assert_eq!(short_gpu_name("NVIDIA GeForce RTX 4090"), "RTX 4090");
        assert_eq!(short_gpu_name("AMD Radeon RX 6700 XT"), "RX 6700 XT");
        assert_eq!(short_gpu_name("AMD Radeon(TM) RX 7800 XT"), "RX 7800 XT");
        assert_eq!(short_gpu_name("AMD Radeon(TM) Graphics"), "Radeon Graphics");
        assert_eq!(short_gpu_name("AMD Radeon R9 380 Series"), "R9 380");
        assert_eq!(short_gpu_name("ATI Radeon HD 5770"), "HD 5770");
        assert_eq!(short_gpu_name("AMD Radeon Pro W6800"), "Radeon Pro W6800");
        assert_eq!(
            short_gpu_name("Intel(R) UHD Graphics 630"),
            "UHD Graphics 630"
        );
        assert_eq!(short_gpu_name("Intel(R) Arc(TM) A770 Graphics"), "Arc A770");
        assert_eq!(short_gpu_name("  AMD   Radeon RX 580  "), "RX 580");
    }

    #[test]
    fn debit_en_bits() {
        assert_eq!(format_bitrate(0.0), "0 bit/s");
        assert_eq!(format_bitrate(2000.0), "16.0 Kbit/s");
        assert_eq!(format_bitrate(6000.0), "48.0 Kbit/s");
        assert_eq!(format_bitrate(125_000.0), "1.0 Mbit/s");
        assert_eq!(format_bitrate(125_000_000.0), "1.0 Gbit/s");
        assert_eq!(format_bitrate(-5.0), "0 bit/s");
    }

    #[test]
    fn mesure_reelle_du_pc() {
        let mut collector = FastCollector::new().expect("sysinfo doit s'initialiser");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let s = collector.sample();
        assert!((0.0..=100.0).contains(&s.cpu_pct));
        assert!(s.ram_total_gb > 0.0);
        assert!(s.ram_pct > 0.0 && s.ram_pct <= 100.0);
        assert!(s.timestamp > 1.0e9);
    }

    #[test]
    fn processus_reels() {
        let mut collector = ProcessCollector::new().expect("sysinfo doit s'initialiser");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let snapshot = collector.snapshot(3);
        assert!(!snapshot.top.is_empty());
        assert!(snapshot.top.len() <= 3);
    }
}
