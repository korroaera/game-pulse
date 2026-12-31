//! Mesures de la carte graphique par les compteurs de performance de Windows.
//!
//! Marche avec toutes les marques (NVIDIA, AMD, Intel...) sous Windows 10 (à partir de la
//! version 1709) et Windows 11, avec un pilote graphique récent (WDDM 2.0 ou plus).
//! Donne la charge et la mémoire vidéo utilisée. La température, la puissance, la fréquence et
//! le ventilateur ne sont pas fournis par Windows : ils restent absents (« N/A »).
//!
//! Les noms de compteurs sont demandés en anglais : la langue de Windows n'a pas d'importance.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::gpu_perf::GpuPerf;
use crate::sensors::GpuInfo;

/// Les compteurs sont recréés régulièrement pour voir les programmes qui apparaissent.
const REBUILD_EVERY: Duration = Duration::from_secs(5);

#[cfg(windows)]
pub(crate) mod sys {
    #[link(name = "pdh")]
    unsafe extern "system" {
        pub fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
        pub fn PdhAddEnglishCounterW(
            query: isize,
            path: *const u16,
            user: usize,
            counter: *mut isize,
        ) -> u32;
        pub fn PdhCollectQueryData(query: isize) -> u32;
        pub fn PdhGetFormattedCounterArrayW(
            counter: isize,
            format: u32,
            buffer_size: *mut u32,
            item_count: *mut u32,
            items: *mut u8,
        ) -> u32;
        pub fn PdhCloseQuery(query: isize) -> u32;
    }
}

/// Une valeur d'un compteur : nom de l'instance et valeur.
pub type Reading = (String, f64);

/// Extrait l'identifiant de la carte (`luid_0x..._0x...`) d'un nom d'instance.
pub fn luid_of(instance: &str) -> Option<String> {
    let start = instance.find("luid_")?;
    let rest = &instance[start..];
    let end = rest.find("_phys").unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// Identifiant du moteur (`eng_N`) d'un nom d'instance du compteur « GPU Engine ».
pub fn engine_of(instance: &str) -> Option<String> {
    let start = instance.find("_eng_")?;
    let rest = &instance[start + 1..];
    let end = rest[4..].find('_').map(|i| i + 4).unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// Charge d'une carte : pour chaque moteur on additionne les programmes, puis on garde le moteur
/// le plus chargé (comme le Gestionnaire des tâches). Résultat entre 0 et 100.
pub fn adapter_load(engines: &[Reading], luid: &str) -> f32 {
    let mut per_engine: HashMap<String, f64> = HashMap::new();
    for (instance, value) in engines {
        if luid_of(instance).as_deref() != Some(luid) {
            continue;
        }
        let Some(engine) = engine_of(instance) else {
            continue;
        };
        if value.is_finite() && *value >= 0.0 {
            *per_engine.entry(engine).or_insert(0.0) += value;
        }
    }
    per_engine
        .values()
        .copied()
        .fold(0.0_f64, f64::max)
        .clamp(0.0, 100.0) as f32
}

/// Mémoire dédiée utilisée par une carte, en octets.
pub fn adapter_memory(dedicated: &[Reading], luid: &str) -> f64 {
    dedicated
        .iter()
        .filter(|(i, _)| luid_of(i).as_deref() == Some(luid))
        .map(|(_, v)| if v.is_finite() { *v } else { 0.0 })
        .fold(0.0, f64::max)
}

/// La carte dont la mémoire dédiée est la plus utilisée : la carte « principale » (une carte
/// intégrée n'utilise presque pas de mémoire dédiée). En cas d'égalité, on garde `previous`.
pub fn pick_adapter(dedicated: &[Reading], previous: Option<&str>) -> Option<String> {
    let mut best: Option<(String, f64)> = None;
    for (instance, value) in dedicated {
        let Some(luid) = luid_of(instance) else {
            continue;
        };
        let value = if value.is_finite() { *value } else { 0.0 };
        match &best {
            Some((_, top)) if value <= *top => {}
            _ => best = Some((luid, value)),
        }
    }
    let (best_luid, top) = best?;
    if let Some(prev) = previous {
        let known = dedicated
            .iter()
            .any(|(i, _)| luid_of(i).as_deref() == Some(prev));
        if known && adapter_memory(dedicated, prev) >= top {
            return Some(prev.to_string());
        }
    }
    Some(best_luid)
}

/// Une carte graphique lue dans le registre de Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct AdapterInfo {
    pub name: String,
    pub memory_bytes: u64,
}

fn push_adapter(name: &mut Option<String>, memory: &mut u64, adapters: &mut Vec<AdapterInfo>) {
    if let Some(n) = name.take() {
        adapters.push(AdapterInfo {
            name: n,
            memory_bytes: *memory,
        });
    }
    *memory = 0;
}

/// Analyse la sortie de `reg query ... /s` pour la classe « cartes graphiques ».
pub fn parse_registry_adapters(text: &str) -> Vec<AdapterInfo> {
    let mut adapters = Vec::new();
    let mut name: Option<String> = None;
    let mut memory: u64 = 0;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("HKEY_") {
            push_adapter(&mut name, &mut memory, &mut adapters);
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == "DriverDesc" && parts[1] == "REG_SZ" {
            name = Some(parts[2..].join(" "));
        } else if parts.len() >= 3
            && (parts[0] == "HardwareInformation.qwMemorySize"
                || parts[0] == "HardwareInformation.MemorySize")
        {
            let value = parts[2];
            let parsed = if parts[1] == "REG_QWORD" || parts[1] == "REG_DWORD" {
                u64::from_str_radix(value.trim_start_matches("0x"), 16).ok()
            } else {
                // REG_BINARY : octets en hexadécimal, poids faible en premier.
                let bytes: Vec<u8> = (0..value.len() / 2)
                    .filter_map(|i| u8::from_str_radix(&value[2 * i..2 * i + 2], 16).ok())
                    .collect();
                if bytes.is_empty() || bytes.len() > 8 {
                    None
                } else {
                    Some(
                        bytes
                            .iter()
                            .enumerate()
                            .fold(0u64, |acc, (i, b)| acc | ((*b as u64) << (8 * i))),
                    )
                }
            };
            if let Some(bytes) = parsed {
                memory = memory.max(bytes);
            }
        }
    }
    push_adapter(&mut name, &mut memory, &mut adapters);
    adapters
}

/// La carte « principale » : celle qui a le plus de mémoire, hors pilote d'affichage de base
/// et cartes virtuelles.
pub fn pick_main_adapter(adapters: &[AdapterInfo]) -> Option<&AdapterInfo> {
    adapters
        .iter()
        .filter(|a| {
            let lower = a.name.to_lowercase();
            !lower.contains("basic render")
                && !lower.contains("basic display")
                && !lower.contains("remote")
                && !lower.contains("virtual")
                && !lower.contains("indirect")
        })
        .max_by_key(|a| a.memory_bytes)
}

#[cfg(windows)]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lit tous les éléments d'un compteur à jokers (nom d'instance, valeur).
#[cfg(windows)]
pub(crate) fn read_counter(counter: isize) -> Vec<Reading> {
    const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    if counter == 0 {
        return Vec::new();
    }
    let mut size: u32 = 0;
    let mut count: u32 = 0;
    // SAFETY : premier appel pour connaître la taille du tampon.
    let status = unsafe {
        sys::PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            std::ptr::null_mut(),
        )
    };
    if status != PDH_MORE_DATA || size == 0 || size > 16 * 1024 * 1024 {
        return Vec::new();
    }
    // Un peu de marge : de nouveaux programmes peuvent apparaître entre les deux appels.
    size += 8192;
    // Tampon aligné sur 8 octets.
    let mut buffer = vec![0u64; (size as usize).div_ceil(8) + 1];
    // SAFETY : le tampon est au moins aussi grand que la taille annoncée.
    let status = unsafe {
        sys::PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            buffer.as_mut_ptr().cast(),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    // Chaque élément : pointeur vers le nom (8 octets), état (4 octets + 4 de remplissage),
    // valeur (8 octets). Les noms sont rangés dans le même tampon, après les éléments.
    let base = buffer.as_ptr() as usize;
    let end = base + buffer.len() * 8;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let item = base + i * 24;
        if item + 24 > end {
            break;
        }
        // SAFETY : l'élément est dans le tampon (vérifié ci-dessus).
        let (name_ptr, state, value) = unsafe {
            let p = item as *const u8;
            (
                std::ptr::read_unaligned(p as *const usize),
                std::ptr::read_unaligned(p.add(8) as *const u32),
                std::ptr::read_unaligned(p.add(16) as *const f64),
            )
        };
        // État 0 = valeur valide, 1 = nouvelle valeur.
        if state > 1 || name_ptr < base || name_ptr >= end {
            continue;
        }
        let mut chars: Vec<u16> = Vec::new();
        let mut at = name_ptr;
        while at + 2 <= end {
            // SAFETY : lecture dans le tampon, bornée par `end`.
            let c = unsafe { std::ptr::read_unaligned(at as *const u16) };
            if c == 0 {
                break;
            }
            chars.push(c);
            at += 2;
        }
        out.push((String::from_utf16_lossy(&chars), value));
    }
    out
}

/// Lecteur de carte graphique par les compteurs Windows.
pub struct WindowsGpu {
    query: isize,
    engine: isize,
    memory: isize,
    built: Instant,
    chosen: Option<String>,
    adapter: Option<AdapterInfo>,
    last: Option<GpuInfo>,
    /// Température, fréquences, ventilateur, puissance (si le pilote les donne).
    perf: Option<GpuPerf>,
}

impl WindowsGpu {
    /// `None` si Windows ne fournit pas ces compteurs (Windows trop ancien, pilote sans WDDM 2).
    pub fn new() -> Option<Self> {
        let mut gpu = Self {
            query: 0,
            engine: 0,
            memory: 0,
            built: Instant::now(),
            chosen: None,
            adapter: Self::find_adapter(),
            last: None,
            perf: GpuPerf::new(),
        };
        if !gpu.rebuild() {
            return None;
        }
        // Les pourcentages demandent deux mesures espacées.
        std::thread::sleep(Duration::from_millis(250));
        let first = gpu.read();
        first.is_some().then_some(gpu)
    }

    fn find_adapter() -> Option<AdapterInfo> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let output = std::process::Command::new("reg")
         .args([
      "query",
      r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}",
      "/s",
         ])
         .creation_flags(CREATE_NO_WINDOW)
         .output()
         .ok()?;
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            pick_main_adapter(&parse_registry_adapters(&text)).cloned()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Recrée les compteurs. Renvoie `false` s'ils n'existent pas sur ce Windows
    /// (les anciens compteurs restent alors en place).
    #[cfg(windows)]
    fn rebuild(&mut self) -> bool {
        self.built = Instant::now();
        // SAFETY : appels Windows avec des chaînes terminées par un zéro.
        unsafe {
            let mut query: isize = 0;
            if sys::PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return false;
            }
            let mut engine: isize = 0;
            let mut memory: isize = 0;
            let engine_ok = sys::PdhAddEnglishCounterW(
                query,
                wide(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
                0,
                &mut engine,
            ) == 0;
            let memory_ok = sys::PdhAddEnglishCounterW(
                query,
                wide(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(),
                0,
                &mut memory,
            ) == 0;
            if !engine_ok || !memory_ok {
                sys::PdhCloseQuery(query);
                return false;
            }
            sys::PdhCollectQueryData(query);
            if self.query != 0 {
                sys::PdhCloseQuery(self.query);
            }
            self.query = query;
            self.engine = engine;
            self.memory = memory;
        }
        true
    }

    #[cfg(not(windows))]
    fn rebuild(&mut self) -> bool {
        false
    }

    /// Une mesure. Renvoie la précédente si Windows ne répond pas pour cette fois.
    pub fn read(&mut self) -> Option<GpuInfo> {
        #[cfg(windows)]
        {
            if self.built.elapsed() >= REBUILD_EVERY && self.rebuild() {
                // Les compteurs neufs ont besoin d'une mesure de départ.
                std::thread::sleep(Duration::from_millis(150));
            }
            // SAFETY : la requête a été créée par `rebuild`.
            unsafe {
                sys::PdhCollectQueryData(self.query);
            }
            let dedicated = read_counter(self.memory);
            let engines = read_counter(self.engine);
            if !dedicated.is_empty() {
                self.chosen = pick_adapter(&dedicated, self.chosen.as_deref());
            }
            let info = self.chosen.as_deref().map(|luid| {
                let perf = self.perf.as_ref().and_then(|p| p.read(luid));
                let used_mb = adapter_memory(&dedicated, luid) / 1_048_576.0;
                let total_mb = self
                    .adapter
                    .as_ref()
                    .map(|a| a.memory_bytes as f64 / 1_048_576.0)
                    .filter(|mb| *mb >= 1.0);
                // Pas de mesure cette fois-ci : on garde la dernière charge connue.
                let load = if engines.is_empty() {
                    self.last.as_ref().and_then(|g| g.load_pct).unwrap_or(0.0)
                } else {
                    adapter_load(&engines, luid)
                };
                GpuInfo {
                    name: self
                        .adapter
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Carte graphique".to_string()),
                    temp_c: perf.and_then(|p| p.temp_c),
                    load_pct: Some(load),
                    vram_used_mb: Some(used_mb as f32),
                    vram_total_mb: total_mb.map(|mb| mb as f32),
                    power_w: None,
                    power_tdp_pct: perf.and_then(|p| p.power_tdp_pct),
                    clock_mhz: perf.and_then(|p| p.core_mhz),
                    fan_pct: perf.and_then(|p| p.fan_pct),
                }
            });
            if info.is_some() {
                self.last = info;
            }
            self.last.clone()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

#[cfg(windows)]
impl Drop for WindowsGpu {
    fn drop(&mut self) {
        if self.query != 0 {
            // SAFETY : la requête nous appartient.
            unsafe {
                sys::PdhCloseQuery(self.query);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(pid: u32, luid: &str, eng: u32, kind: &str, value: f64) -> Reading {
        (
            format!("pid_{pid}_luid_{luid}_phys_0_eng_{eng}_engtype_{kind}"),
            value,
        )
    }

    const A: &str = "0x00000000_0x0000933D";
    const B: &str = "0x00000000_0x0000AA40";

    #[test]
    fn identifiants_extraits_des_noms() {
        let name = format!("pid_10280_luid_{A}_phys_0_eng_10_engtype_Cuda");
        assert_eq!(
            luid_of(&name).as_deref(),
            Some("luid_0x00000000_0x0000933D")
        );
        assert_eq!(engine_of(&name).as_deref(), Some("eng_10"));
        assert_eq!(
            luid_of(&format!("luid_{B}_phys_0")).as_deref(),
            Some("luid_0x00000000_0x0000AA40")
        );
        assert_eq!(luid_of("n'importe quoi"), None);
        assert_eq!(engine_of("pid_1_luid_x_phys_0"), None);
    }

    #[test]
    fn charge_d_une_carte() {
        let luid = format!("luid_{A}");
        let engines = vec![
            // Deux programmes sur le moteur 3D : on additionne.
            engine(1, A, 0, "3D", 30.0),
            engine(2, A, 0, "3D", 25.5),
            // Un moteur de copie moins chargé : le plus chargé gagne.
            engine(1, A, 3, "Copy", 10.0),
            // Une autre carte : ignorée.
            engine(1, B, 0, "3D", 90.0),
        ];
        assert!((adapter_load(&engines, &luid) - 55.5).abs() < 0.01);
        assert_eq!(adapter_load(&engines, "luid_inconnue"), 0.0);
        assert_eq!(adapter_load(&[], &luid), 0.0);
        // Valeurs absurdes : jamais plus de 100 %, jamais négatif ou invalide.
        let crazy = vec![
            engine(1, A, 0, "3D", 80.0),
            engine(2, A, 0, "3D", 80.0),
            engine(3, A, 1, "3D", f64::NAN),
            engine(4, A, 2, "3D", -5.0),
        ];
        assert_eq!(adapter_load(&crazy, &luid), 100.0);
    }

    #[test]
    fn choix_de_la_carte_principale() {
        let dedicated = vec![
            (format!("luid_{A}_phys_0"), 1_800_000_000.0),
            (format!("luid_{B}_phys_0"), 120_000_000.0),
        ];
        assert_eq!(
            pick_adapter(&dedicated, None).as_deref(),
            Some("luid_0x00000000_0x0000933D")
        );
        // Aucune mémoire utilisée nulle part : on garde le choix précédent.
        let idle = vec![
            (format!("luid_{A}_phys_0"), 0.0),
            (format!("luid_{B}_phys_0"), 0.0),
        ];
        assert_eq!(
            pick_adapter(&idle, Some("luid_0x00000000_0x0000AA40")).as_deref(),
            Some("luid_0x00000000_0x0000AA40")
        );
        // Le choix précédent a disparu : on en prend un autre.
        assert_eq!(
            pick_adapter(&dedicated, Some("luid_disparue")).as_deref(),
            Some("luid_0x00000000_0x0000933D")
        );
        assert_eq!(pick_adapter(&[], None), None);
        assert!((adapter_memory(&dedicated, "luid_0x00000000_0x0000933D") - 1.8e9).abs() < 1.0);
    }

    #[test]
    fn lecture_du_registre() {
        let text = r#"
HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000
    DriverDesc    REG_SZ    NVIDIA GeForce GTX 1070
    HardwareInformation.qwMemorySize    REG_QWORD    0x200000000

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0001
    DriverDesc    REG_SZ    AMD Radeon RX 6700 XT
    HardwareInformation.qwMemorySize    REG_BINARY    0000000003000000

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0002
    DriverDesc    REG_SZ    Intel(R) UHD Graphics 630

HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0003
    DriverDesc    REG_SZ    Microsoft Basic Render Driver
    HardwareInformation.MemorySize    REG_BINARY    0000001000000000
"#;
        let adapters = parse_registry_adapters(text);
        assert_eq!(adapters.len(), 4);
        assert_eq!(adapters[0].name, "NVIDIA GeForce GTX 1070");
        assert_eq!(adapters[0].memory_bytes, 8 * 1024 * 1024 * 1024);
        assert_eq!(adapters[1].name, "AMD Radeon RX 6700 XT");
        assert_eq!(adapters[1].memory_bytes, 3u64 << 32);
        assert_eq!(adapters[2].memory_bytes, 0);
        assert_eq!(adapters[3].memory_bytes, 0x10 << 24);
        // La carte principale est celle qui a le plus de mémoire, pas le pilote de base.
        let main = pick_main_adapter(&adapters).unwrap();
        assert_eq!(main.name, "AMD Radeon RX 6700 XT");
        // Seulement une carte intégrée : on la prend.
        let only_intel = &adapters[2..3];
        assert_eq!(
            pick_main_adapter(only_intel).unwrap().name,
            "Intel(R) UHD Graphics 630"
        );
        // Rien d'utilisable.
        assert!(pick_main_adapter(&adapters[3..]).is_none());
        assert!(parse_registry_adapters("").is_empty());
    }

    #[test]
    fn compteurs_windows_sans_plantage() {
        // Selon le PC (et selon que Windows fournit ces compteurs), il y a une carte ou pas :
        // dans tous les cas, ça ne doit jamais planter, et les valeurs doivent être raisonnables.
        if let Some(mut gpu) = WindowsGpu::new() {
            let info = gpu.read().expect("une mesure");
            let load = info.load_pct.unwrap();
            assert!((0.0..=100.0).contains(&load), "charge {load}");
            assert!(info.vram_used_mb.unwrap() >= 0.0);
            // La température, la fréquence et le ventilateur existent si le pilote les donne.
            if let Some(t) = info.temp_c {
                assert!((1.0..=150.0).contains(&t), "température {t}");
            }
            if let Some(f) = info.clock_mhz {
                assert!((1.0..=20000.0).contains(&f), "fréquence {f}");
            }
            if let Some(p) = info.fan_pct {
                assert!((0.0..=100.0).contains(&p), "ventilateur {p}");
            }
        }
    }
}
