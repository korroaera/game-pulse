//! Sonde des ventilateurs de la carte graphique.
//!
//! Par défaut : lecture seule. Avec `--try-set` : essaie de régler le ventilateur à une vitesse
//! SÛRE (jamais plus basse que la vitesse actuelle), puis remet immédiatement l'automatique.
//!
//! Usage : cargo run --release --example fan_probe [-- --try-set]

use nvml_wrapper::Nvml;
use std::thread::sleep;
use std::time::Duration;

fn main() {
    let try_set = std::env::args().any(|a| a == "--try-set");
    let nvml = match Nvml::init() {
        Ok(n) => n,
        Err(e) => {
            println!("NVML indisponible : {e}");
            return;
        }
    };
    let mut device = match nvml.device_by_index(0) {
        Ok(d) => d,
        Err(e) => {
            println!("carte introuvable : {e}");
            return;
        }
    };
    println!("carte : {}", device.name().unwrap_or_default());
    println!(
        "temperature : {:?}",
        device.temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu)
    );
    let fans = device.num_fans();
    println!("nombre de ventilateurs : {fans:?}");
    let count = fans.as_ref().copied().unwrap_or(0);
    for index in 0..count {
        println!("ventilateur {index} :");
        println!("  vitesse (%)  : {:?}", device.fan_speed(index));
        println!("  vitesse (rpm): {:?}", device.fan_speed_rpm(index));
        println!("  politique    : {:?}", device.fan_control_policy(index));
    }
    println!(
        "plage autorisee (min, max) : {:?}",
        device.min_max_fan_speed()
    );

    if !try_set || count == 0 {
        return;
    }
    let current = device.fan_speed(0).unwrap_or(0);
    // Jamais plus bas que maintenant, et au moins 40 % : on ne peut pas faire de mal à la carte.
    let target = current.max(40).min(100);
    println!("--- essai de reglage a {target} % (vitesse actuelle : {current} %) ---");
    let result = device.set_fan_speed(0, target);
    println!("resultat du reglage : {result:?}");
    if result.is_ok() {
        sleep(Duration::from_secs(4));
        println!("vitesse apres reglage : {:?}", device.fan_speed(0));
        println!("politique : {:?}", device.fan_control_policy(0));
    }
    let restore = device.set_default_fan_speed(0);
    println!("retour a l'automatique : {restore:?}");
    sleep(Duration::from_secs(1));
    println!("politique finale : {:?}", device.fan_control_policy(0));
}
