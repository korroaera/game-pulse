//! Informations sur le matériel du PC, lues sans droits administrateur :
//!
//! - le **nom du processeur** (registre de Windows) ;
//! - le **type et la vitesse de la mémoire vive** (DDR3, DDR4...) lus dans la table SMBIOS du PC ;
//! - la **fréquence réelle du processeur** (compteurs de performance de Windows, turbo compris).
//!
//! Rien n'est écrit et rien ne sort de l'ordinateur.

use std::collections::HashMap;

// ----- nom du processeur -----

/// « Intel(R) Core(TM) i7-4790K CPU @ 4.00GHz » devient « i7-4790K ».
pub fn short_cpu_name(full: &str) -> String {
    let cleaned = full
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "")
        .replace("(r)", "");
    let before_at = cleaned.split('@').next().unwrap_or("");
    let mut words: Vec<&str> = Vec::new();
    for word in before_at.split_whitespace() {
        let lower = word.to_lowercase();
        // « with Radeon Graphics » : tout ce qui suit est la partie graphique.
        if lower == "with" {
            break;
        }
        let is_generation = lower.len() >= 3
            && lower.ends_with(['t', 'd', 'h'])
            && lower[..lower.len() - 2].chars().all(|c| c.is_ascii_digit())
            && ["st", "nd", "rd", "th"].iter().any(|s| lower.ends_with(s));
        let is_cores =
            lower.ends_with("-core") && lower.trim_end_matches("-core").parse::<u32>().is_ok();
        if matches!(
            lower.as_str(),
            "intel" | "amd" | "cpu" | "processor" | "gen" | "genuineintel"
        ) || is_generation
            || is_cores
        {
            continue;
        }
        words.push(word);
    }
    // « Core i7-4790K » : le mot « Core » seul n'apporte rien devant « i7 ».
    if words.len() >= 2 && words[0].eq_ignore_ascii_case("core") {
        let next = words[1].to_lowercase();
        let mut chars = next.chars();
        if chars.next() == Some('i') && chars.next().is_some_and(|c| c.is_ascii_digit()) {
            words.remove(0);
        }
    }
    let name = words.join(" ");
    if name.is_empty() {
        full.trim().to_string()
    } else {
        name
    }
}

// ----- mémoire vive (SMBIOS) -----

/// Une barrette de mémoire décrite dans la table SMBIOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryModule {
    pub kind: u8,
    pub speed: u16,
    pub configured: u16,
}

/// Nom de la génération de mémoire (DDR, DDR2, DDR3, DDR4, DDR5...) d'après le code SMBIOS.
pub fn memory_kind_name(code: u8) -> Option<&'static str> {
    match code {
        0x12 => Some("DDR"),
        0x13 | 0x14 => Some("DDR2"),
        0x18 => Some("DDR3"),
        0x1A => Some("DDR4"),
        0x22 => Some("DDR5"),
        0x1B => Some("LPDDR"),
        0x1C => Some("LPDDR2"),
        0x1D => Some("LPDDR3"),
        0x1E => Some("LPDDR4"),
        0x23 => Some("LPDDR5"),
        _ => None,
    }
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

/// Lit les barrettes installées dans les données brutes renvoyées par Windows
/// (`GetSystemFirmwareTable`, signature « RSMB »).
pub fn parse_smbios_modules(raw: &[u8]) -> Vec<MemoryModule> {
    let mut modules = Vec::new();
    // En-tête de 8 octets : 4 octets de versions puis la taille de la table (4 octets).
    let Some(table_len) = raw
        .get(4..8)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return modules;
    };
    let end = raw.len().min(8 + table_len);
    let mut pos = 8;
    while pos + 4 <= end {
        let kind = raw[pos];
        let length = raw[pos + 1] as usize;
        if length < 4 || pos + length > end {
            break;
        }
        if kind == 127 {
            break;
        }
        if kind == 17 && length >= 0x17 {
            let structure = &raw[pos..pos + length];
            let size = read_u16(structure, 0x0C).unwrap_or(0);
            let memory_type = structure.get(0x12).copied().unwrap_or(0);
            let speed = read_u16(structure, 0x15).unwrap_or(0);
            let configured = read_u16(structure, 0x20).unwrap_or(0);
            // Taille 0 = emplacement vide.
            if size != 0 {
                modules.push(MemoryModule {
                    kind: memory_type,
                    speed,
                    configured,
                });
            }
        }
        // Les chaînes de texte suivent la zone fixe, terminées par deux octets nuls.
        let mut at = pos + length;
        while at + 1 < end && !(raw[at] == 0 && raw[at + 1] == 0) {
            at += 1;
        }
        pos = at + 2;
    }
    modules
}

/// Ce qu'on affiche pour la mémoire vive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RamInfo {
    /// « DDR3 », « DDR4 »...
    pub kind: Option<String>,
    /// Vitesse en MHz (la vitesse réellement utilisée si elle est connue).
    pub mhz: Option<u32>,
}

impl RamInfo {
    /// « DDR3 1600 MHz », « DDR4 » ou « 3200 MHz » ; `None` si rien n'est connu.
    pub fn label(&self) -> Option<String> {
        match (&self.kind, self.mhz) {
            (Some(kind), Some(mhz)) => Some(format!("{kind} {mhz} MHz")),
            (Some(kind), None) => Some(kind.clone()),
            (None, Some(mhz)) => Some(format!("{mhz} MHz")),
            (None, None) => None,
        }
    }
}

/// La valeur la plus fréquente d'une liste (la plus petite en cas d'égalité).
fn most_common<T: Copy + Ord + std::hash::Hash>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut counts: HashMap<T, usize> = HashMap::new();
    for value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(value, _)| value)
}

/// Résume les barrettes : génération et vitesse utilisée.
pub fn ram_info_from_modules(modules: &[MemoryModule]) -> RamInfo {
    let kind = most_common(
        modules
            .iter()
            .filter(|m| memory_kind_name(m.kind).is_some())
            .map(|m| m.kind),
    )
    .and_then(memory_kind_name)
    .map(str::to_string);
    let mhz = most_common(modules.iter().filter_map(|m| {
        let speed = if m.configured != 0 && m.configured != 0xFFFF {
            m.configured
        } else {
            m.speed
        };
        (speed != 0 && speed != 0xFFFF).then_some(speed as u32)
    }));
    RamInfo { kind, mhz }
}

// ----- appels Windows -----

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetSystemFirmwareTable(
            signature: u32,
            table_id: u32,
            buffer: *mut c_void,
            size: u32,
        ) -> u32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegGetValueW(
            key: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }
}

/// Lit la table SMBIOS brute du PC.
#[cfg(windows)]
fn read_smbios() -> Option<Vec<u8>> {
    // « RSMB » : signature de la table SMBIOS brute.
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    // SAFETY : premier appel sans tampon pour connaître la taille.
    let size = unsafe { win::GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY : le tampon a exactement la taille annoncée.
    let written = unsafe { win::GetSystemFirmwareTable(RSMB, 0, buffer.as_mut_ptr().cast(), size) };
    if written == 0 || written > size {
        return None;
    }
    buffer.truncate(written as usize);
    Some(buffer)
}

#[cfg(not(windows))]
fn read_smbios() -> Option<Vec<u8>> {
    None
}

/// Type et vitesse de la mémoire vive du PC.
pub fn read_ram_info() -> RamInfo {
    match read_smbios() {
        Some(raw) => ram_info_from_modules(&parse_smbios_modules(&raw)),
        None => RamInfo::default(),
    }
}

/// Nom complet du processeur, tel que Windows le connaît.
#[cfg(windows)]
pub fn read_cpu_full_name() -> Option<String> {
    use crate::gpu_generic::wide;
    // HKEY_LOCAL_MACHINE
    let hklm = 0x8000_0002u32 as i32 as isize;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    let sub_key = wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let value = wide("ProcessorNameString");
    let mut buffer = vec![0u16; 256];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY : le tampon est assez grand pour `size` octets.
    let status = unsafe {
        win::RegGetValueW(
            hklm,
            sub_key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let chars = (size as usize / 2).min(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..chars]);
    let text = text.trim_end_matches('\0').trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(not(windows))]
pub fn read_cpu_full_name() -> Option<String> {
    None
}

/// Ce qui ne change pas pendant que le programme tourne.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HardwareInfo {
    /// Nom court du processeur (« i7-4790K »).
    pub cpu_name: Option<String>,
    pub ram: RamInfo,
}

impl HardwareInfo {
    pub fn detect() -> Self {
        Self {
            cpu_name: read_cpu_full_name().map(|name| short_cpu_name(&name)),
            ram: read_ram_info(),
        }
    }
}

// ----- fréquence réelle du processeur -----

/// Fréquence en GHz à partir de la fréquence de base (MHz) et du « % de performance »
/// (plus de 100 % en turbo), comme le Gestionnaire des tâches.
pub fn ghz_from_counters(base_mhz: f64, performance_pct: f64) -> Option<f32> {
    if !(base_mhz.is_finite() && performance_pct.is_finite()) || base_mhz <= 0.0 {
        return None;
    }
    let ghz = (base_mhz * performance_pct / 100.0 / 1000.0) as f32;
    (0.2..=9.0).contains(&ghz).then_some(ghz)
}

/// Dans une liste (instance, valeur) : la valeur de l'instance « _Total ».
fn total_value(readings: &[(String, f64)]) -> Option<f64> {
    readings
        .iter()
        .find(|(name, _)| name == "_Total")
        .or_else(|| readings.iter().find(|(name, _)| name.ends_with("_Total")))
        .map(|(_, value)| *value)
}

#[cfg(windows)]
pub struct CpuClock {
    query: isize,
    frequency: isize,
    performance: isize,
}

#[cfg(windows)]
impl CpuClock {
    /// `None` si Windows ne fournit pas ces compteurs.
    pub fn new() -> Option<Self> {
        use crate::gpu_generic::{sys, wide};
        // SAFETY : appels Windows avec des chaînes terminées par un zéro.
        unsafe {
            let mut query: isize = 0;
            if sys::PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut frequency: isize = 0;
            let mut performance: isize = 0;
            let ok_frequency = sys::PdhAddEnglishCounterW(
                query,
                wide(r"\Processor Information(*)\Processor Frequency").as_ptr(),
                0,
                &mut frequency,
            ) == 0;
            let ok_performance = sys::PdhAddEnglishCounterW(
                query,
                wide(r"\Processor Information(*)\% Processor Performance").as_ptr(),
                0,
                &mut performance,
            ) == 0;
            if !ok_frequency || !ok_performance {
                sys::PdhCloseQuery(query);
                return None;
            }
            sys::PdhCollectQueryData(query);
            Some(Self {
                query,
                frequency,
                performance,
            })
        }
    }

    /// Fréquence actuelle en GHz. `None` tant que Windows n'a pas deux mesures.
    pub fn read_ghz(&self) -> Option<f32> {
        use crate::gpu_generic::{read_counter, sys};
        // SAFETY : la requête est valide tant que `self` existe.
        unsafe {
            sys::PdhCollectQueryData(self.query);
        }
        let base = total_value(&read_counter(self.frequency))?;
        let performance = total_value(&read_counter(self.performance))?;
        ghz_from_counters(base, performance)
    }
}

#[cfg(windows)]
impl Drop for CpuClock {
    fn drop(&mut self) {
        use crate::gpu_generic::sys;
        // SAFETY : la requête a été ouverte par `new` et n'est fermée qu'ici.
        unsafe {
            sys::PdhCloseQuery(self.query);
        }
    }
}

#[cfg(not(windows))]
pub struct CpuClock;

#[cfg(not(windows))]
impl CpuClock {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn read_ghz(&self) -> Option<f32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_processeurs() {
        assert_eq!(
            short_cpu_name("Intel(R) Core(TM) i7-4790K CPU @ 4.00GHz"),
            "i7-4790K"
        );
        assert_eq!(
            short_cpu_name("12th Gen Intel(R) Core(TM) i5-12600K"),
            "i5-12600K"
        );
        assert_eq!(
            short_cpu_name("AMD Ryzen 7 5800X 8-Core Processor"),
            "Ryzen 7 5800X"
        );
        assert_eq!(
            short_cpu_name("AMD Ryzen 5 5600G with Radeon Graphics"),
            "Ryzen 5 5600G"
        );
        assert_eq!(
            short_cpu_name("Intel(R) Core(TM) Ultra 7 155H"),
            "Core Ultra 7 155H"
        );
        assert_eq!(
            short_cpu_name("Intel(R) Xeon(R) CPU E5-2670 v3 @ 2.30GHz"),
            "Xeon E5-2670 v3"
        );
        assert_eq!(short_cpu_name("  "), "");
        assert_eq!(short_cpu_name("Processor"), "Processor");
    }

    #[test]
    fn generations_de_memoire() {
        assert_eq!(memory_kind_name(0x12), Some("DDR"));
        assert_eq!(memory_kind_name(0x13), Some("DDR2"));
        assert_eq!(memory_kind_name(0x18), Some("DDR3"));
        assert_eq!(memory_kind_name(0x1A), Some("DDR4"));
        assert_eq!(memory_kind_name(0x22), Some("DDR5"));
        assert_eq!(memory_kind_name(0x01), None);
        assert_eq!(memory_kind_name(0x02), None);
    }

    /// Fabrique une structure SMBIOS « type 17 » (barrette) comme le fait Windows.
    fn module_bytes(size: u16, kind: u8, speed: u16, configured: u16) -> Vec<u8> {
        let mut s = vec![0u8; 0x22];
        s[0] = 17;
        s[1] = 0x22;
        s[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
        s[0x12] = kind;
        s[0x15..0x17].copy_from_slice(&speed.to_le_bytes());
        s[0x20..0x22].copy_from_slice(&configured.to_le_bytes());
        // Une chaîne de texte puis la fin de la zone.
        s.extend_from_slice(b"BANK 0\0\0");
        s
    }

    fn table(structures: &[Vec<u8>]) -> Vec<u8> {
        let mut body: Vec<u8> = Vec::new();
        for s in structures {
            body.extend_from_slice(s);
        }
        // Structure de fin (type 127).
        body.extend_from_slice(&[127, 4, 0, 0, 0, 0]);
        let mut raw = vec![0u8, 3, 0, 0];
        raw.extend_from_slice(&(body.len() as u32).to_le_bytes());
        raw.extend_from_slice(&body);
        raw
    }

    #[test]
    fn lecture_de_la_table_smbios() {
        let other = {
            // Une structure d'un autre type (type 4, 8 octets + zone de texte vide).
            let mut s = vec![4u8, 8, 0, 0, 0, 0, 0, 0];
            s.extend_from_slice(&[0, 0]);
            s
        };
        let raw = table(&[
            other,
            module_bytes(8192, 0x18, 1600, 1600),
            module_bytes(0, 0x02, 0, 0),
            module_bytes(8192, 0x18, 1867, 1600),
        ]);
        let modules = parse_smbios_modules(&raw);
        assert_eq!(modules.len(), 2, "l'emplacement vide est ignoré");
        assert_eq!(modules[0].kind, 0x18);
        assert_eq!(modules[1].speed, 1867);
        let info = ram_info_from_modules(&modules);
        assert_eq!(info.kind.as_deref(), Some("DDR3"));
        assert_eq!(
            info.mhz,
            Some(1600),
            "la vitesse utilisée, pas la vitesse maximale"
        );
        assert_eq!(info.label().as_deref(), Some("DDR3 1600 MHz"));
    }

    #[test]
    fn ddr4_ddr5_et_cas_inconnus() {
        let ddr4 = ram_info_from_modules(&[MemoryModule {
            kind: 0x1A,
            speed: 3200,
            configured: 0,
        }]);
        assert_eq!(ddr4.label().as_deref(), Some("DDR4 3200 MHz"));
        let ddr5 = ram_info_from_modules(&[MemoryModule {
            kind: 0x22,
            speed: 5600,
            configured: 5600,
        }]);
        assert_eq!(ddr5.label().as_deref(), Some("DDR5 5600 MHz"));
        let unknown = ram_info_from_modules(&[MemoryModule {
            kind: 0x02,
            speed: 0,
            configured: 0,
        }]);
        assert_eq!(unknown.label(), None);
        assert_eq!(ram_info_from_modules(&[]).label(), None);
        let only_speed = RamInfo {
            kind: None,
            mhz: Some(2400),
        };
        assert_eq!(only_speed.label().as_deref(), Some("2400 MHz"));
    }

    #[test]
    fn table_abimee_sans_plantage() {
        assert!(parse_smbios_modules(&[]).is_empty());
        assert!(parse_smbios_modules(&[1, 2, 3]).is_empty());
        let mut raw = table(&[module_bytes(8192, 0x18, 1600, 1600)]);
        raw.truncate(raw.len() - 20);
        let _ = parse_smbios_modules(&raw);
        let garbage: Vec<u8> = (0..200u32).map(|i| (i * 37 % 251) as u8).collect();
        let _ = parse_smbios_modules(&garbage);
    }

    #[test]
    fn frequence_avec_turbo() {
        // Le PC de test : 4001 MHz de base, 111 % de performance = 4,44 GHz.
        let ghz = ghz_from_counters(4001.0, 111.0).unwrap();
        assert!((ghz - 4.44).abs() < 0.01);
        assert_eq!(ghz_from_counters(0.0, 100.0), None);
        assert_eq!(ghz_from_counters(f64::NAN, 100.0), None);
        assert_eq!(ghz_from_counters(4000.0, 0.0), None);
        assert_eq!(ghz_from_counters(4000.0, 100000.0), None);
    }

    #[test]
    fn instance_total() {
        let readings = vec![
            ("0,0".to_string(), 1.0),
            ("0,_Total".to_string(), 2.0),
            ("_Total".to_string(), 3.0),
        ];
        assert_eq!(total_value(&readings), Some(3.0));
        assert_eq!(total_value(&readings[..2]), Some(2.0));
        assert_eq!(total_value(&readings[..1]), None);
    }

    #[test]
    fn lecture_reelle_du_pc() {
        let info = HardwareInfo::detect();
        if let Some(name) = &info.cpu_name {
            assert!(!name.is_empty());
            assert!(!name.contains("(R)") && !name.contains("@"));
        }
        if let Some(mhz) = info.ram.mhz {
            assert!((200..=20000).contains(&mhz));
        }
    }
}
