//! Mesure en arrière-plan, sans jamais bloquer la fenêtre.
//!
//! Trois tâches indépendantes :
//! - mesures rapides (processeur, mémoire, réseau) : 6 fois par seconde ;
//! - carte graphique (NVML) : 6 fois par seconde ;
//! - classement des processus (plus lourd) : toutes les 1,5 seconde.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::cpu_temp::{CpuTemp, CpuTempReader};
use crate::gpu_generic::WindowsGpu;
use crate::hardware::CpuClock;
use crate::sensors::Sample;
use crate::sensors::{FastCollector, GpuInfo, GpuReader, ProcSnapshot, ProcessCollector};

pub const REFRESH: Duration = Duration::from_millis(250);
pub const HISTORY_SECONDS: usize = 120;

/// Nombre de mesures gardées pour les courbes (2 minutes).
pub fn history_len() -> usize {
    HISTORY_SECONDS * 1000 / REFRESH.as_millis() as usize
}

/// Dort `duration` par petits pas, pour réagir vite à l'arrêt.
fn sleep_unless_stopped(stop: &AtomicBool, duration: Duration) {
    let end = Instant::now() + duration;
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= end {
            break;
        }
        thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

pub struct Sampler {
    pub rx: Receiver<Sample>,
    stop: Arc<AtomicBool>,
}

impl Sampler {
    /// Démarre les mesures. `on_sample` est appelé à chaque nouvelle mesure
    /// (l'interface s'en sert pour se redessiner).
    pub fn start(on_sample: impl Fn() + Send + 'static) -> Sampler {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Sample>();
        let gpu_latest: Arc<Mutex<Option<GpuInfo>>> = Arc::new(Mutex::new(None));
        let procs_latest: Arc<Mutex<Option<ProcSnapshot>>> = Arc::new(Mutex::new(None));
        let cpu_temp_latest: Arc<Mutex<Option<CpuTemp>>> = Arc::new(Mutex::new(None));
        let ghz_latest: Arc<Mutex<Option<f32>>> = Arc::new(Mutex::new(None));

        {
            let stop = stop.clone();
            let latest = ghz_latest.clone();
            thread::spawn(move || {
                // Fréquence réelle du processeur (turbo compris), une fois par seconde.
                let clock = CpuClock::new();
                while !stop.load(Ordering::Relaxed) {
                    if let Some(ghz) = clock.as_ref().and_then(|c| c.read_ghz())
                        && let Ok(mut slot) = latest.lock()
                    {
                        *slot = Some(ghz);
                    }
                    sleep_unless_stopped(&stop, Duration::from_millis(1000));
                }
            });
        }

        {
            let stop = stop.clone();
            let latest = cpu_temp_latest.clone();
            thread::spawn(move || {
                let mut reader = CpuTempReader::new();
                while !stop.load(Ordering::Relaxed) {
                    let temp = reader.read();
                    if let Ok(mut slot) = latest.lock() {
                        *slot = temp;
                    }
                    sleep_unless_stopped(&stop, Duration::from_millis(1000));
                }
            });
        }

        {
            let stop = stop.clone();
            let latest = gpu_latest.clone();
            thread::spawn(move || {
                let publish = |info: Option<GpuInfo>| {
                    if let Ok(mut slot) = latest.lock() {
                        *slot = info;
                    }
                };
                if let Some(reader) = GpuReader::new() {
                    // Carte NVIDIA : toutes les mesures (température, puissance, ventilateur...).
                    while !stop.load(Ordering::Relaxed) {
                        publish(reader.read());
                        sleep_unless_stopped(&stop, Duration::from_millis(250));
                    }
                } else if let Some(mut generic) = WindowsGpu::new() {
                    // AMD, Intel ou autre : charge et mémoire vidéo par les compteurs de Windows.
                    while !stop.load(Ordering::Relaxed) {
                        publish(generic.read());
                        sleep_unless_stopped(&stop, Duration::from_millis(250));
                    }
                }
            });
        }

        {
            let stop = stop.clone();
            let latest = procs_latest.clone();
            thread::spawn(move || {
                let Some(mut collector) = ProcessCollector::new() else {
                    return;
                };
                while !stop.load(Ordering::Relaxed) {
                    sleep_unless_stopped(&stop, Duration::from_millis(2000));
                    let snapshot = collector.snapshot(6);
                    if let Ok(mut slot) = latest.lock() {
                        *slot = Some(snapshot);
                    }
                }
            });
        }

        {
            let stop = stop.clone();
            thread::spawn(move || {
                let Some(mut collector) = FastCollector::new() else {
                    return;
                };
                let mut disk = (0.0_f64, 0.0_f64);
                while !stop.load(Ordering::Relaxed) {
                    let started = Instant::now();
                    let mut sample = collector.sample();
                    sample.gpu = gpu_latest.lock().ok().and_then(|slot| slot.clone());
                    sample.cpu_temp = cpu_temp_latest.lock().ok().and_then(|slot| *slot);
                    if let Some(ghz) = ghz_latest.lock().ok().and_then(|slot| *slot) {
                        sample.cpu_ghz = Some(ghz);
                    }
                    let fresh = procs_latest.lock().ok().and_then(|mut slot| slot.take());
                    if let Some(snapshot) = fresh {
                        disk = (snapshot.disk_read_bps, snapshot.disk_write_bps);
                        sample.top = Some(snapshot.top);
                    }
                    sample.disk_read_bps = disk.0;
                    sample.disk_write_bps = disk.1;
                    if tx.send(sample).is_err() {
                        break;
                    }
                    on_sample();
                    sleep_unless_stopped(&stop, REFRESH.saturating_sub(started.elapsed()));
                }
            });
        }

        Sampler { rx, stop }
    }

    /// Récupère toutes les mesures arrivées depuis le dernier appel.
    pub fn drain(&self) -> Vec<Sample> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taille_de_l_historique() {
        assert_eq!(history_len(), 480);
    }

    #[test]
    fn mesures_regulieres() {
        let sampler = Sampler::start(|| {});
        thread::sleep(Duration::from_millis(3300));
        let samples = sampler.drain();
        assert!(samples.len() >= 4, "seulement {} mesures", samples.len());
        let gaps: Vec<f64> = samples
            .windows(2)
            .map(|pair| pair[1].timestamp - pair[0].timestamp)
            .collect();
        let biggest = gaps.iter().cloned().fold(0.0_f64, f64::max);
        assert!(biggest < 1.2, "pause trop longue : {biggest} s");
        assert!(
            samples
                .iter()
                .any(|s| s.top.as_ref().is_some_and(|t| !t.is_empty()))
        );
    }

    #[test]
    fn arret_propre() {
        let sampler = Sampler::start(|| {});
        thread::sleep(Duration::from_millis(600));
        drop(sampler);
    }
}
