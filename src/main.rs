// Pas de fenêtre noire (console) derrière l'application en version finale.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(game_pulse::app::run(args));
}
