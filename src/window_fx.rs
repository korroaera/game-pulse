//! Réglages Windows de la fenêtre : suppression de l'ombre et du liseré noir autour d'une
//! fenêtre sans bordure aux coins arrondis.
//!
//! Windows dessine une ombre autour des fenêtres sans bordure, et la bibliothèque de fenêtres
//! décale la zone de dessin d'un pixel pour la conserver. Sur une fenêtre transparente aux coins
//! arrondis, cela donne un liseré sombre en haut, des coins noirs et un halo gris.

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
        pub fn MessageBoxW(window: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
        pub fn IsZoomed(window: isize) -> i32;
        pub fn SetWindowPos(
            window: isize,
            after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "comctl32")]
    unsafe extern "system" {
        pub fn SetWindowSubclass(
            window: isize,
            procedure: Option<
                unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize,
            >,
            id: usize,
            data: usize,
        ) -> i32;
        pub fn DefSubclassProc(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        pub fn DwmSetWindowAttribute(
            window: isize,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }
}

/// La fenêtre de ce programme qui porte ce titre (`None` si elle n'existe pas encore).
pub fn own_window(title: &str) -> Option<isize> {
    #[cfg(windows)]
    {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY : titre terminé par un zéro ; on vérifie que la fenêtre trouvée est bien la nôtre.
        unsafe {
            let window = sys::FindWindowW(std::ptr::null(), wide.as_ptr());
            if window == 0 {
                return None;
            }
            let mut pid = 0u32;
            sys::GetWindowThreadProcessId(window, &mut pid);
            (pid == std::process::id()).then_some(window)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        None
    }
}

/// Affiche un message d'erreur à l'écran (le programme n'a pas de console).
pub fn show_error(title: &str, text: &str) {
    #[cfg(windows)]
    {
        const MB_OK_ICONERROR: u32 = 0x10;
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let (text, title) = (wide(text), wide(title));
        // SAFETY : chaînes terminées par un zéro, valables pendant l'appel.
        unsafe {
            sys::MessageBoxW(0, text.as_ptr(), title.as_ptr(), MB_OK_ICONERROR);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("{title} : {text}");
    }
}

/// Supprime l'ombre dessinée par Windows autour de la fenêtre. Renvoie `true` si c'est fait.
pub fn remove_shadow(window: isize) -> bool {
    #[cfg(windows)]
    {
        // DWMWA_NCRENDERING_POLICY = 2, DWMNCRP_DISABLED = 1.
        let disabled: i32 = 1;
        // SAFETY : on passe un entier de 4 octets, comme l'attend cette option.
        unsafe { sys::DwmSetWindowAttribute(window, 2, (&disabled as *const i32).cast(), 4) == 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}

/// Procédure ajoutée à la fenêtre : garde la zone de dessin sur toute la fenêtre.
///
/// La bibliothèque de fenêtres décale la zone de dessin d'un pixel vers le bas pour conserver
/// l'ombre Windows ; la rangée du haut reste alors vide et apparaît comme une ligne noire.
/// Quand la fenêtre n'est pas agrandie, on répond « zone de dessin = fenêtre entière ».
///
/// Le cadre n'est jamais repeint (messages WM_NCPAINT et WM_NCACTIVATE) : la fenêtre dessine tout elle-même.
#[cfg(windows)]
unsafe extern "system" fn keep_full_client_area(
    window: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    const WM_NCCALCSIZE: u32 = 0x0083;
    const WM_NCPAINT: u32 = 0x0085;
    const WM_NCACTIVATE: u32 = 0x0086;
    // SAFETY : appels Windows simples avec les valeurs reçues de Windows.
    unsafe {
        if message == WM_NCCALCSIZE && wparam != 0 && sys::IsZoomed(window) == 0 {
            return 0;
        }
        // Aucun cadre à repeindre : évite qu'un liseré clair apparaisse quand la fenêtre gagne ou perd le focus.
        if message == WM_NCPAINT {
            return 0;
        }
        if message == WM_NCACTIVATE {
            // lparam = -1 : Windows ne repeint pas le cadre pour montrer l'état actif ou inactif.
            return sys::DefSubclassProc(window, message, wparam, -1);
        }
        sys::DefSubclassProc(window, message, wparam, lparam)
    }
}

/// Fait occuper toute la fenêtre à la zone de dessin (supprime la ligne noire du haut).
pub fn fill_client_area(window: isize) -> bool {
    #[cfg(windows)]
    {
        const SWP_NOSIZE: u32 = 0x0001;
        const SWP_NOMOVE: u32 = 0x0002;
        const SWP_NOZORDER: u32 = 0x0004;
        const SWP_NOACTIVATE: u32 = 0x0010;
        const SWP_FRAMECHANGED: u32 = 0x0020;
        // SAFETY : la procédure reste valable pendant toute la vie du programme.
        unsafe {
            if sys::SetWindowSubclass(window, Some(keep_full_client_area), 1, 0) == 0 {
                return false;
            }
            // Demande à Windows de recalculer la zone de dessin avec la nouvelle règle.
            sys::SetWindowPos(
                window,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            ) != 0
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}

/// Retire l'ombre et la ligne noire de la fenêtre. Renvoie `true` si tout a réussi.
pub fn clean_edges(window: isize) -> bool {
    let shadow = remove_shadow(window);
    let line = fill_client_area(window);
    shadow && line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fenetre_inexistante() {
        assert_eq!(
            own_window("Game Pulse - fenetre qui n'existe pas 9f3a"),
            None
        );
    }

    #[test]
    fn fenetre_invalide_sans_plantage() {
        // Un identifiant de fenêtre qui n'existe pas ne doit jamais planter.
        let _ = remove_shadow(0);
        assert!(!fill_client_area(0));
        assert!(!clean_edges(0));
    }
}
