//! Contrôle des mises à jour sur le vrai GitHub, sans rien installer :
//! lit la dernière version, télécharge l'installateur et compare son empreinte.
//! Usage :
//!   cargo run --release --example update_check
//!   cargo run --release --example update_check -- --install C:\chemin\GamePulse-Setup.exe
//! (avec --install, lance l'installateur exactement comme le fait le programme)

use game_pulse::updater;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--install") {
        let path = std::path::PathBuf::from(args.get(i + 1).expect("chemin de l'installateur"));
        println!("commande : {}", updater::installer_command_line(&path));
        match updater::launch_installer(&path) {
            Ok(()) => println!("installateur lancé (il démarre dans 2 secondes)"),
            Err(error) => println!("échec du lancement : {error}"),
        }
        return;
    }
    println!("version du programme : {}", updater::current_version());
    let info = match updater::fetch_latest() {
        Ok(info) => info,
        Err(error) => {
            println!("lecture de la dernière version impossible : {error}");
            return;
        }
    };
    println!("dernière version     : {}", info.version);
    println!("page   : {}", info.page_url);
    println!("fichier: {:?}", info.download_url);
    println!("taille attendue      : {:?}", info.size);
    println!("empreinte attendue   : {:?}", info.sha256);
    println!(
        "plus récente que la mienne : {}",
        updater::is_newer(&info.version, &updater::current_version())
    );
    println!(
        "installée (désinstallateur à côté) : {}",
        updater::is_installed()
    );
    let mut last = 0;
    let result = updater::download_installer(&info, &mut |done, total| {
        if let Some(total) = total {
            let percent = done * 100 / total.max(1);
            if percent / 20 != last / 20 {
                println!("  téléchargement : {percent} %");
            }
            last = percent;
        }
    });
    match result {
        Ok(path) => {
            let bytes = std::fs::read(&path).unwrap();
            println!(
                "téléchargé et vérifié : {} ({} octets, SHA-256 {})",
                path.display(),
                bytes.len(),
                updater::sha256_hex(&bytes).unwrap_or_default()
            );
        }
        Err(error) => println!("téléchargement refusé : {error}"),
    }
}
