//! Compare la lecture « compteurs Windows » (utilisée pour AMD, Intel...) avec nvidia-smi.
//! Usage : cargo run --release --example gpu_generic_check

use game_pulse::gpu_generic::WindowsGpu;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

fn smi() -> String {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => "nvidia-smi indisponible".to_string(),
    }
}

fn main() {
    let Some(mut gpu) = WindowsGpu::new() else {
        println!("compteurs GPU de Windows indisponibles sur ce PC");
        return;
    };
    println!(
        "seconde;generique_charge;generique_vram_mo;generique_total_mo;nvidia_smi(charge,vram_mo,total_mo)"
    );
    for second in 1..=10 {
        sleep(Duration::from_millis(1000));
        let info = gpu.read().expect("mesure");
        println!(
            "{};{:.0};{:.0};{};{}",
            second,
            info.load_pct.unwrap_or(-1.0),
            info.vram_used_mb.unwrap_or(-1.0),
            info.vram_total_mb
                .map_or("?".to_string(), |v| format!("{v:.0}")),
            smi()
        );
    }
    let info = gpu.read().unwrap();
    println!("nom lu : {}", info.name);
    println!(
        "temperature={:?} puissance={:?} frequence={:?} ventilateur={:?} (attendu : tout absent)",
        info.temp_c, info.power_w, info.clock_mhz, info.fan_pct
    );
}
