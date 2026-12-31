//! Compare la lecture « compteurs Windows + interface D3DKMT » (utilisée pour AMD, Intel...)
//! avec nvidia-smi, sur une carte NVIDIA.
//! Usage : cargo run --release --example gpu_generic_check

use game_pulse::gpu_generic::WindowsGpu;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

fn smi() -> String {
    let out = Command::new("nvidia-smi")
 .args([
     "--query-gpu=utilization.gpu,memory.used,temperature.gpu,clocks.gr,fan.speed,power.draw,power.limit",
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
    println!("generique : charge% ; vram Mo ; temp C ; MHz coeur ; ventilo% ; puissance%TDP");
    println!("nvidia-smi : charge% , vram Mo , temp C , MHz coeur , ventilo% , W , limite W");
    for second in 1..=10 {
        sleep(Duration::from_millis(1000));
        let info = gpu.read().expect("mesure");
        let show = |v: Option<f32>| v.map_or("-".to_string(), |x| format!("{x:.0}"));
        println!(
            "{:>2}  generique : {} ; {} ; {} ; {} ; {} ; {}   |   nvidia-smi : {}",
            second,
            show(info.load_pct),
            show(info.vram_used_mb),
            show(info.temp_c),
            show(info.clock_mhz),
            show(info.fan_pct),
            show(info.power_tdp_pct),
            smi()
        );
    }
    let info = gpu.read().unwrap();
    println!("nom lu : {}", info.name);
}
