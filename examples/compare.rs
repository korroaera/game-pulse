//! Contrôle des mesures, sans fenêtre : affiche chaque seconde ce que Game Pulse lit
//! (mêmes fonctions que l'appli) et, pour le processeur, la valeur de référence donnée
//! par l'API Windows (GetSystemTimes) sur exactement la même seconde.
//!
//! Usage : cargo run --release --example compare -- 15

use game_pulse::sensors::{FastCollector, GpuReader, ProcessCollector};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[cfg(windows)]
unsafe extern "system" {
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
}

/// (inactif, total) cumulés, en unités de 100 ns. Le temps « noyau » contient le temps inactif.
fn system_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (0u64, 0u64, 0u64);
    #[cfg(windows)]
    unsafe {
        GetSystemTimes(&mut idle, &mut kernel, &mut user);
    }
    (idle, kernel + user)
}

fn main() {
    let seconds: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(15);
    let mut fast = FastCollector::new().expect("collecteur rapide");
    let gpu = GpuReader::new();
    let mut procs = ProcessCollector::new().expect("collecteur de processus");

    println!(
        "t;cpu_gamepulse;cpu_reference;ram_pct;ram_used_gb;ram_total_gb;down_bps;up_bps;net_name;gpu_load;gpu_temp;vram_used_mb;vram_total_mb"
    );

    let start = Instant::now();
    let mut last_top = Vec::new();
    let mut last_process_read = Instant::now();
    sleep(Duration::from_millis(250));
    let mut sum_gp = 0.0_f64;
    let mut sum_ref = 0.0_f64;
    for second in 1..=seconds {
        let (idle0, total0) = system_times();
        let mut cpu = 0.0_f32;
        let mut down = 0.0_f64;
        let mut up = 0.0_f64;
        let mut count = 0.0_f32;
        let mut ram_pct = 0.0_f32;
        let mut used = 0.0_f32;
        let mut total = 0.0_f32;
        let mut name = String::new();
        // 4 mesures par seconde, comme l'appli, moyennées sur la seconde.
        for _ in 0..4 {
            let s = fast.sample();
            cpu += s.cpu_pct;
            down += s.net_down_bps;
            up += s.net_up_bps;
            count += 1.0;
            ram_pct = s.ram_pct;
            used = s.ram_used_gb;
            total = s.ram_total_gb;
            name = s.net_name.unwrap_or_default();
            if last_process_read.elapsed() >= Duration::from_millis(1500) {
                last_process_read = Instant::now();
                last_top = procs.snapshot(8).top;
            }
            let target = start.elapsed().as_millis() as u64 / 250 * 250 + 250;
            let now = start.elapsed().as_millis() as u64;
            if target > now {
                sleep(Duration::from_millis(target - now));
            }
        }
        let (idle1, total1) = system_times();
        let delta_total = total1.saturating_sub(total0).max(1) as f64;
        let delta_idle = idle1.saturating_sub(idle0) as f64;
        let reference = 100.0 * (1.0 - delta_idle / delta_total);
        let gp = (cpu / count) as f64;
        sum_gp += gp;
        sum_ref += reference;
        let g = gpu.as_ref().and_then(|g| g.read());
        let text = |v: Option<f32>| v.map_or("-".to_string(), |v| format!("{v:.0}"));
        println!(
            "{};{:.1};{:.1};{:.1};{:.2};{:.2};{:.0};{:.0};{};{};{};{};{}",
            second,
            gp,
            reference,
            ram_pct,
            used,
            total,
            down / count as f64,
            up / count as f64,
            name,
            text(g.as_ref().and_then(|g| g.load_pct)),
            text(g.as_ref().and_then(|g| g.temp_c)),
            text(g.as_ref().and_then(|g| g.vram_used_mb)),
            text(g.as_ref().and_then(|g| g.vram_total_mb)),
        );
    }
    println!(
        "MOYENNE CPU : Game Pulse {:.1} % / reference Windows {:.1} %",
        sum_gp / seconds as f64,
        sum_ref / seconds as f64
    );
    println!("--- processus (nom;cpu_pct;ram_mo;nombre) ---");
    for p in &last_top {
        println!("{};{:.1};{:.0};{}", p.name, p.cpu_pct, p.ram_mb, p.count);
    }
}
