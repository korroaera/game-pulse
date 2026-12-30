//! Une seule fenêtre Game Pulse à la fois : un deuxième lancement (double-clic répété)
//! ramène la fenêtre déjà ouverte au premier plan au lieu d'en ouvrir une autre.

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    pub type Handle = isize;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn CreateMutexW(
            attributes: *const c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> Handle;
        pub fn GetLastError() -> u32;
        pub fn CloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
        pub fn IsIconic(window: Handle) -> i32;
        pub fn ShowWindow(window: Handle, command: i32) -> i32;
        pub fn SetForegroundWindow(window: Handle) -> i32;
    }
}

/// Nom du verrou utilisé par l'application (l'installateur s'en sert aussi).
pub const INSTANCE_NAME: &str = "GamePulse-single-instance";

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Prend le verrou de ce nom. Renvoie `false` si une autre copie du programme le détient déjà.
/// Le verrou est gardé jusqu'à la fin du programme.
pub fn acquire(name: &str) -> bool {
    #[cfg(windows)]
    {
        const ERROR_ALREADY_EXISTS: u32 = 183;
        const ERROR_ACCESS_DENIED: u32 = 5;
        let wide_name = wide(name);
        // SAFETY : appels Windows simples, avec un nom terminé par un zéro qui vit assez longtemps.
        unsafe {
            let handle = sys::CreateMutexW(std::ptr::null(), 0, wide_name.as_ptr());
            if handle == 0 {
                // Accès refusé : le verrou appartient à une copie lancée en administrateur.
                // Autre problème : on ne bloque pas l'application pour autant.
                return sys::GetLastError() != ERROR_ACCESS_DENIED;
            }
            if sys::GetLastError() == ERROR_ALREADY_EXISTS {
                // On ne garde pas ce verrou : il pourra être repris quand l'autre copie se fermera.
                sys::CloseHandle(handle);
                return false;
            }
            true
        }
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        true
    }
}

/// Ramène au premier plan la fenêtre déjà ouverte (si elle est réduite, elle est restaurée).
pub fn show_existing_window(title: &str) {
    #[cfg(windows)]
    {
        const SW_RESTORE: i32 = 9;
        let wide_title = wide(title);
        // SAFETY : appels Windows simples, avec un titre terminé par un zéro.
        unsafe {
            let window = sys::FindWindowW(std::ptr::null(), wide_title.as_ptr());
            if window != 0 {
                if sys::IsIconic(window) != 0 {
                    sys::ShowWindow(window, SW_RESTORE);
                }
                sys::SetForegroundWindow(window);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = title;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_seule_instance_par_nom() {
        let name = format!("GamePulse-test-{}", std::process::id());
        assert!(acquire(&name), "le premier lancement prend le verrou");
        #[cfg(windows)]
        assert!(!acquire(&name), "le deuxième lancement est refusé");
        // Un autre nom n'est pas concerné.
        assert!(acquire(&format!("{name}-autre")));
    }

    #[test]
    fn nom_du_verrou_stable() {
        // L'installateur utilise ce nom pour savoir si l'appli est ouverte : il ne doit pas changer.
        assert_eq!(INSTANCE_NAME, "GamePulse-single-instance");
    }
}
