//! Réglages de l'utilisateur, sauvegardés dans %APPDATA%\GamePulse\settings.json.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{display, layouts, theme};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub layout: String,
    /// Taille de la fenêtre : small, normal, large, xlarge, huge.
    pub size: String,
    /// Fluidité de l'affichage : eco, smooth, max.
    pub fps: String,
    pub always_on_top: bool,
    pub overlay: bool,
    pub overlay_pos: Option<[i32; 2]>,
    pub window_pos: Option<[i32; 2]>,
    /// Cherche une nouvelle version sur GitHub au demarrage (et toutes les 12 heures).
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: theme::DEFAULT_THEME.to_string(),
            layout: layouts::DEFAULT_LAYOUT.to_string(),
            size: display::DEFAULT_SIZE.to_string(),
            fps: display::DEFAULT_FPS.to_string(),
            always_on_top: false,
            overlay: false,
            overlay_pos: None,
            window_pos: None,
            check_updates: true,
        }
    }
}

pub fn settings_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GamePulse")
        .join("settings.json")
}

/// Charge les réglages. Un fichier absent ou abîmé donne les valeurs par défaut.
pub fn load(path: &Path) -> Settings {
    let Ok(text) = fs::read_to_string(path) else {
        return Settings::default();
    };
    let mut settings: Settings = serde_json::from_str(&text).unwrap_or_default();
    if !theme::exists(&settings.theme) {
        settings.theme = theme::DEFAULT_THEME.to_string();
    }
    if !layouts::exists(&settings.layout) {
        settings.layout = layouts::DEFAULT_LAYOUT.to_string();
    }
    if !display::size_exists(&settings.size) {
        settings.size = display::DEFAULT_SIZE.to_string();
    }
    if !display::fps_exists(&settings.fps) {
        settings.fps = display::DEFAULT_FPS.to_string();
    }
    settings
}

/// Sauvegarde les réglages. Renvoie `false` si l'écriture est impossible.
pub fn save(settings: &Settings, path: &Path) -> bool {
    let Ok(text) = serde_json::to_string_pretty(settings) else {
        return false;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let temp = path.with_extension("json.tmp");
    if fs::write(&temp, text).is_err() {
        return false;
    }
    fs::rename(&temp, path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gamepulse_settings_{}_{}_{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        dir.join("sous").join("settings.json")
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn fichier_absent() {
        assert_eq!(load(&temp_file("absent")), Settings::default());
    }

    #[test]
    fn aller_retour() {
        let path = temp_file("retour");
        let settings = Settings {
            theme: "rage".into(),
            layout: "cockpit".into(),
            size: "large".into(),
            fps: "max".into(),
            always_on_top: true,
            overlay: true,
            overlay_pos: Some([10, 20]),
            window_pos: Some([5, 6]),
            check_updates: false,
        };
        assert!(save(&settings, &path));
        assert_eq!(load(&path), settings);
        cleanup(&path);
    }

    #[test]
    fn fichier_abime() {
        let path = temp_file("abime");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{pas du json").unwrap();
        assert_eq!(load(&path), Settings::default());
        cleanup(&path);
    }

    #[test]
    fn valeurs_inconnues_remplacees() {
        let path = temp_file("inconnu");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
     &path,
     r#"{"theme":"inconnu","layout":"bizarre","size":"enorme","fps":"turbo","always_on_top":true}"#,
 )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.theme, theme::DEFAULT_THEME);
        assert_eq!(loaded.layout, layouts::DEFAULT_LAYOUT);
        assert_eq!(loaded.size, display::DEFAULT_SIZE);
        assert_eq!(loaded.fps, display::DEFAULT_FPS);
        assert!(loaded.always_on_top);
        cleanup(&path);
    }

    #[test]
    fn champs_manquants() {
        let path = temp_file("manquants");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"theme":"gold"}"#).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.theme, "gold");
        assert_eq!(loaded.layout, layouts::DEFAULT_LAYOUT);
        assert_eq!(loaded.size, display::DEFAULT_SIZE);
        assert!(!loaded.overlay);
        assert!(
            loaded.check_updates,
            "la verification est activee par defaut"
        );
        cleanup(&path);
    }

    #[test]
    fn ancien_fichier_de_la_v1_0() {
        // La v0.1.0 ne connaissait ni la taille ni la fluidité : elles prennent leur valeur par défaut.
        let path = temp_file("ancien");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
     &path,
     r#"{"theme":"ocean","layout":"compact","always_on_top":false,"overlay":true,"overlay_pos":[1,2],"window_pos":[3,4]}"#,
        )
 .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.theme, "ocean");
        assert_eq!(loaded.layout, "compact");
        assert_eq!(loaded.size, "normal");
        assert_eq!(loaded.fps, "smooth");
        assert_eq!(loaded.overlay_pos, Some([1, 2]));
        cleanup(&path);
    }

    #[test]
    fn chemin_par_defaut() {
        let path = settings_path();
        assert!(
            path.ends_with("GamePulse/settings.json") || path.ends_with("GamePulse\\settings.json")
        );
    }
}
