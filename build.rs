// Intègre l'icône et les informations du fichier dans GamePulse.exe (Windows seulement).
// Si le compilateur de ressources est absent, l'exécutable est quand même fabriqué, sans icône.
fn main() {
    println!("cargo:rerun-if-changed=game-pulse.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let windows = std::env::var("CARGO_CFG_TARGET_OS")
        .map(|os| os == "windows")
        .unwrap_or(false);
    if windows {
        let _ = embed_resource::compile("game-pulse.rc", embed_resource::NONE).manifest_optional();
    }
}
