//! Température, fréquences, ventilateur et puissance de n'importe quelle carte graphique
//! (NVIDIA, AMD, Intel...), par l'interface de Windows (D3DKMT) : celle que le Gestionnaire des
//! tâches utilise. Pas de bibliothèque du fabricant, pas de droits administrateur.
//!
//! Chaque information n'existe que si le **pilote** de la carte la fournit : ce qu'il ne donne pas
//! reste vide (« N/A » à l'écran). Les valeurs ont été comparées à `nvidia-smi` sur une GTX 1070
//! (température, fréquences du cœur et de la mémoire, puissance) ; je n'ai pas de carte AMD ni
//! Intel pour les essayer, mais c'est la même interface pour tous les pilotes.

use std::mem::size_of;

/// Ce que Windows sait dire d'une carte à un instant donné.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PerfReading {
    pub temp_c: Option<f32>,
    /// Fréquence du moteur graphique (le « cœur »).
    pub core_mhz: Option<f32>,
    pub memory_mhz: Option<f32>,
    /// Vitesse du ventilateur en pourcentage de sa vitesse maximale.
    pub fan_pct: Option<f32>,
    /// Puissance consommée, en pourcentage de la puissance maximale prévue de la carte (TDP).
    pub power_tdp_pct: Option<f32>,
}

/// `D3DKMT_ADAPTER_PERFDATA` (type 62).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AdapterPerfData {
    pub physical_adapter_index: u32,
    pub memory_frequency: u64,
    pub max_memory_frequency: u64,
    pub max_memory_frequency_oc: u64,
    pub memory_bandwidth: u64,
    pub pcie_bandwidth: u64,
    pub fan_rpm: u32,
    /// Dixièmes de pour cent du TDP (212 = 21,2 %).
    pub power: u32,
    /// Dixièmes de degré Celsius (539 = 53,9 °C).
    pub temperature: u32,
    pub power_state_override: u8,
}

/// `D3DKMT_NODE_PERFDATA` (type 61) : fréquence d'un moteur de la carte.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NodePerfData {
    pub node_ordinal: u32,
    pub physical_adapter_index: u32,
    pub frequency: u64,
    pub max_frequency: u64,
    pub max_frequency_oc: u64,
    pub voltage: u32,
    pub voltage_max: u32,
    pub voltage_max_oc: u32,
    pub max_transition_latency: u64,
}

/// `D3DKMT_ADAPTER_PERFDATACAPS` (type 63) : les maximums de la carte.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AdapterPerfCaps {
    pub physical_adapter_index: u32,
    pub max_memory_bandwidth: u64,
    pub max_pcie_bandwidth: u64,
    pub max_fan_rpm: u32,
    pub tdp_power: u32,
    pub reserved: u64,
}

// Windows exige la taille exacte de chaque structure : on la vérifie à la compilation
// (valeurs acceptées par Windows, essayées sur une vraie carte).
const _: () = assert!(size_of::<AdapterPerfData>() == 64);
const _: () = assert!(size_of::<NodePerfData>() == 56);
const _: () = assert!(size_of::<AdapterPerfCaps>() == 40);

fn plausible_temperature(raw: u32) -> Option<f32> {
    let celsius = raw as f32 / 10.0;
    (raw > 0 && celsius <= 150.0).then_some(celsius)
}

fn mhz(hertz: u64) -> Option<f32> {
    let value = hertz as f64 / 1_000_000.0;
    (value >= 1.0 && value <= 20_000.0).then_some(value as f32)
}

/// Assemble ce que Windows a répondu (chaque partie peut manquer).
pub fn reading_from(
    perf: Option<&AdapterPerfData>,
    node: Option<&NodePerfData>,
    caps: Option<&AdapterPerfCaps>,
) -> PerfReading {
    let max_fan = caps.map(|c| c.max_fan_rpm).filter(|rpm| *rpm > 0);
    PerfReading {
        temp_c: perf.and_then(|p| plausible_temperature(p.temperature)),
        core_mhz: node.and_then(|n| mhz(n.frequency)),
        memory_mhz: perf.and_then(|p| mhz(p.memory_frequency)),
        fan_pct: match (perf, max_fan) {
            (Some(p), Some(max)) => Some((100.0 * p.fan_rpm as f32 / max as f32).clamp(0.0, 100.0)),
            _ => None,
        },
        power_tdp_pct: perf
            .map(|p| p.power as f32 / 10.0)
            .filter(|pct| *pct > 0.0 && *pct <= 300.0),
    }
}

/// Le nom d'une carte dans les compteurs de performance (`luid_0x00000000_0x000093AA`).
pub fn luid_key(low: u32, high: i32) -> String {
    format!("luid_0x{:08X}_0x{:08X}", high as u32, low)
}

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct AdapterInfo {
        pub handle: u32,
        pub luid_low: u32,
        pub luid_high: i32,
        pub sources: u32,
        pub present_move: i32,
    }

    #[repr(C)]
    pub struct EnumAdapters2 {
        pub count: u32,
        pub adapters: *mut AdapterInfo,
    }

    #[repr(C)]
    pub struct QueryAdapterInfo {
        pub handle: u32,
        pub kind: u32,
        pub data: *mut c_void,
        pub size: u32,
    }

    #[repr(C)]
    pub struct CloseAdapter {
        pub handle: u32,
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn D3DKMTEnumAdapters2(args: *mut EnumAdapters2) -> i32;
        pub fn D3DKMTQueryAdapterInfo(args: *const QueryAdapterInfo) -> i32;
        pub fn D3DKMTCloseAdapter(args: *const CloseAdapter) -> i32;
    }
}

/// Les cartes graphiques du PC, ouvertes une fois pour toutes.
#[cfg(windows)]
pub struct GpuPerf {
    adapters: Vec<(String, u32)>,
}

#[cfg(windows)]
impl GpuPerf {
    /// `None` si Windows ne liste aucune carte.
    pub fn new() -> Option<Self> {
        let mut args = ffi::EnumAdapters2 {
            count: 0,
            adapters: std::ptr::null_mut(),
        };
        // SAFETY : premier appel, sans tableau, pour connaître le nombre de cartes.
        let status = unsafe { ffi::D3DKMTEnumAdapters2(&mut args) };
        if status != 0 || args.count == 0 || args.count > 256 {
            return None;
        }
        let mut list = vec![ffi::AdapterInfo::default(); args.count as usize];
        args.adapters = list.as_mut_ptr();
        // SAFETY : le tableau a la taille annoncée par Windows.
        let status = unsafe { ffi::D3DKMTEnumAdapters2(&mut args) };
        if status != 0 {
            return None;
        }
        let adapters: Vec<(String, u32)> = list
            .iter()
            .take(args.count as usize)
            .map(|a| (luid_key(a.luid_low, a.luid_high), a.handle))
            .collect();
        (!adapters.is_empty()).then_some(Self { adapters })
    }

    /// Demande à Windows une structure de type `kind` pour la carte ; `None` si le pilote ne la fournit pas.
    fn query<T: Copy + Default>(
        &self,
        handle: u32,
        kind: u32,
        fill: impl FnOnce(&mut T),
    ) -> Option<T> {
        let mut value = T::default();
        fill(&mut value);
        let args = ffi::QueryAdapterInfo {
            handle,
            kind,
            data: (&mut value as *mut T).cast(),
            size: size_of::<T>() as u32,
        };
        // SAFETY : `value` est valide et sa taille exacte est annoncée.
        let status = unsafe { ffi::D3DKMTQueryAdapterInfo(&args) };
        (status == 0).then_some(value)
    }

    /// Lit la carte dont le nom est `luid` (comme dans les compteurs de performance).
    pub fn read(&self, luid: &str) -> Option<PerfReading> {
        let (_, handle) = self
            .adapters
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(luid))?;
        // 62 : température, mémoire, ventilateur, puissance ; 61 : fréquence du moteur 0 (le
        // moteur graphique) ; 63 : les maximums (vitesse maximale du ventilateur).
        let perf: Option<AdapterPerfData> = self.query(*handle, 62, |_| {});
        let node: Option<NodePerfData> = self.query(*handle, 61, |n: &mut NodePerfData| {
            n.node_ordinal = 0;
            n.physical_adapter_index = 0;
        });
        let caps: Option<AdapterPerfCaps> = self.query(*handle, 63, |_| {});
        if perf.is_none() && node.is_none() {
            return None;
        }
        Some(reading_from(perf.as_ref(), node.as_ref(), caps.as_ref()))
    }
}

#[cfg(windows)]
impl Drop for GpuPerf {
    fn drop(&mut self) {
        for (_, handle) in &self.adapters {
            let args = ffi::CloseAdapter { handle: *handle };
            // SAFETY : la carte a été ouverte par `new` et n'est fermée qu'ici.
            unsafe {
                ffi::D3DKMTCloseAdapter(&args);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct GpuPerf;

#[cfg(not(windows))]
impl GpuPerf {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn read(&self, _luid: &str) -> Option<PerfReading> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_de_la_gtx_1070_mesuree() {
        // Mesuré sur la GTX 1070 en même temps que nvidia-smi (53 °C, 987 MHz, mémoire 4006 MHz,
        // 35 W sur 166 W de limite, ventilateur à l'arrêt).
        let perf = AdapterPerfData {
            memory_frequency: 4_006_000_000,
            max_memory_frequency: 4_004_000_000,
            fan_rpm: 0,
            power: 212,
            temperature: 539,
            ..AdapterPerfData::default()
        };
        let node = NodePerfData {
            frequency: 987_000_000,
            max_frequency: 2_037_000_000,
            ..NodePerfData::default()
        };
        let caps = AdapterPerfCaps {
            max_fan_rpm: 3650,
            ..AdapterPerfCaps::default()
        };
        let reading = reading_from(Some(&perf), Some(&node), Some(&caps));
        assert!((reading.temp_c.unwrap() - 53.9).abs() < 0.01);
        assert_eq!(reading.core_mhz, Some(987.0));
        assert_eq!(reading.memory_mhz, Some(4006.0));
        assert_eq!(reading.fan_pct, Some(0.0));
        assert!((reading.power_tdp_pct.unwrap() - 21.2).abs() < 0.01);
    }

    #[test]
    fn ventilateur_en_pourcentage() {
        let caps = AdapterPerfCaps {
            max_fan_rpm: 4000,
            ..AdapterPerfCaps::default()
        };
        let at = |rpm: u32| {
            let perf = AdapterPerfData {
                fan_rpm: rpm,
                ..AdapterPerfData::default()
            };
            reading_from(Some(&perf), None, Some(&caps)).fan_pct
        };
        assert_eq!(at(1000), Some(25.0));
        assert_eq!(at(4000), Some(100.0));
        assert_eq!(at(9000), Some(100.0), "jamais plus de 100 %");
        // Maximum inconnu : on ne devine pas.
        let perf = AdapterPerfData {
            fan_rpm: 1000,
            ..AdapterPerfData::default()
        };
        assert_eq!(reading_from(Some(&perf), None, None).fan_pct, None);
        assert_eq!(
            reading_from(Some(&perf), None, Some(&AdapterPerfCaps::default())).fan_pct,
            None
        );
    }

    #[test]
    fn ce_que_le_pilote_ne_donne_pas_reste_vide() {
        // Pilote qui ne fournit rien d'utile : tout est vide, rien ne plante.
        let empty = reading_from(None, None, None);
        assert_eq!(empty, PerfReading::default());
        let zeros = reading_from(
            Some(&AdapterPerfData::default()),
            Some(&NodePerfData::default()),
            Some(&AdapterPerfCaps::default()),
        );
        assert_eq!(zeros, PerfReading::default());
        // Valeurs absurdes ignorées.
        let crazy = AdapterPerfData {
            temperature: 99_999,
            power: 50_000,
            memory_frequency: u64::MAX,
            ..AdapterPerfData::default()
        };
        assert_eq!(
            reading_from(Some(&crazy), None, None),
            PerfReading::default()
        );
    }

    #[test]
    fn nom_de_carte_comme_les_compteurs() {
        assert_eq!(luid_key(0x93aa, 0), "luid_0x00000000_0x000093AA");
        assert_eq!(luid_key(1, -1), "luid_0xFFFFFFFF_0x00000001");
    }

    #[cfg(windows)]
    #[test]
    fn lecture_reelle_sans_planter() {
        // Sur n'importe quel PC : ne plante pas, et les valeurs lues sont crédibles.
        let Some(perf) = GpuPerf::new() else { return };
        for (key, _) in &perf.adapters {
            if let Some(reading) = perf.read(key) {
                if let Some(t) = reading.temp_c {
                    assert!((1.0..=150.0).contains(&t));
                }
                if let Some(f) = reading.core_mhz {
                    assert!((1.0..=20000.0).contains(&f));
                }
                if let Some(p) = reading.fan_pct {
                    assert!((0.0..=100.0).contains(&p));
                }
            }
        }
        assert!(perf.read("luid_0xDEADBEEF_0xDEADBEEF").is_none());
    }
}
