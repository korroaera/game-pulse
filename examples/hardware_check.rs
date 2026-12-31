//! Affiche le matériel détecté par Game Pulse : nom du processeur, mémoire vive, fréquence.
//!
//! Lancer : cargo run --release --example hardware_check

use std::thread::sleep;
use std::time::Duration;

use game_pulse::hardware::{CpuClock, HardwareInfo, read_cpu_full_name};

fn main() {
    println!("nom complet : {:?}", read_cpu_full_name());
    let info = HardwareInfo::detect();
    println!("processeur  : {:?}", info.cpu_name);
    println!("memoire     : {:?}  ->  {:?}", info.ram, info.ram.label());
    let clock = CpuClock::new();
    println!(
        "compteurs frequence : {}",
        if clock.is_some() { "ok" } else { "absents" }
    );
    if let Some(clock) = clock {
        for _ in 0..5 {
            sleep(Duration::from_secs(1));
            println!("frequence   : {:?} GHz", clock.read_ghz());
        }
    }
}
