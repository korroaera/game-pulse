//! Game Pulse : moniteur de performances pour joueurs (Windows).

pub mod app;
pub mod cpu_temp;
pub mod display;
pub mod fans;
pub mod gpu_generic;
pub mod gpu_perf;
pub mod hardware;
pub mod history;
pub mod instance;
pub mod layouts;
pub mod sampler;
pub mod sensors;
pub mod settings;
pub mod theme;
pub mod updater;
pub mod widgets;
pub mod window_fx;

pub const APP_NAME: &str = "Game Pulse";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
