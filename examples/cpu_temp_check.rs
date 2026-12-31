//! Affiche la température du processeur lue par Game Pulse (5 lectures espacées d'une seconde).
//!
//! Lancer : cargo run --example cpu_temp_check

use std::thread::sleep;
use std::time::Duration;

use game_pulse::cpu_temp::CpuTempReader;

fn main() {
    let mut reader = CpuTempReader::new();
    for _ in 0..5 {
        match reader.read() {
            Some(temp) => println!(
                "{:.2} °C  source = {:?}  (affichage : {})",
                temp.celsius,
                temp.source,
                temp.text()
            ),
            None => println!("aucune température disponible"),
        }
        sleep(Duration::from_secs(1));
    }
}
