//! Réglages Windows de la fenêtre : suppression de l'ombre et du liseré noir autour d'une
//! fenêtre sans bordure aux coins arrondis.
//!
//! Windows dessine une ombre autour des fenêtres sans bordure, et la bibliothèque de fenêtres
//! décale la zone de dessin d'un pixel pour la conserver. Sur une fenêtre transparente aux coins
//! arrondis, cela donne un liseré sombre en haut, des coins noirs et un halo gris.

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    pub const GWL_STYLE: i32 = -16;

    /// Structure `MONITORINFO` de Windows : écran entier puis zone de travail (sans la barre des tâches).
    #[repr(C)]
    pub struct MonitorInfo {
        pub size: u32,
        pub monitor: [i32; 4],
        pub work: [i32; 4],
        pub flags: u32,
    }
    /// Barre de titre (`WS_CAPTION`) et cadre de redimensionnement (`WS_THICKFRAME`) de Windows.
    pub const FRAME_STYLES: u32 = 0x00C0_0000 | 0x0004_0000;

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn GetWindowThreadProcessId(window: isize, pid: *mut u32) -> u32;
        pub fn MessageBoxW(window: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
        pub fn IsZoomed(window: isize) -> i32;
        pub fn GetWindowLongPtrW(window: isize, index: i32) -> isize;
        pub fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
        pub fn GetWindowRect(window: isize, rect: *mut i32) -> i32;
        pub fn GetCursorPos(point: *mut i32) -> i32;
        pub fn MonitorFromWindow(window: isize, flags: u32) -> isize;
        pub fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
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
    const WM_STYLECHANGING: u32 = 0x007C;
    const WM_GETMINMAXINFO: u32 = 0x0024;
    // SAFETY : appels Windows simples avec les valeurs reçues de Windows.
    unsafe {
        if message == WM_NCCALCSIZE && wparam != 0 && sys::IsZoomed(window) == 0 {
            return 0;
        }
        // Aucun cadre à repeindre : évite qu'un liseré clair apparaisse quand la fenêtre gagne ou perd le focus.
        // Windows ou la bibliothèque de fenêtres remettent parfois la barre de titre et le cadre : on les refuse toujours.
        // Sans ces styles, Windows n'a plus rien à repeindre par-dessus la fenêtre.
        // Sans cadre Windows, une fenêtre agrandie couvrirait la barre des tâches : on la limite à la zone de travail de l'écran.
        if message == WM_GETMINMAXINFO {
            let result = sys::DefSubclassProc(window, message, wparam, lparam);
            let info = lparam as *mut [i32; 10];
            let monitor = sys::MonitorFromWindow(window, 2);
            let mut data = sys::MonitorInfo {
                size: std::mem::size_of::<sys::MonitorInfo>() as u32,
                monitor: [0; 4],
                work: [0; 4],
                flags: 0,
            };
            if !info.is_null() && monitor != 0 && sys::GetMonitorInfoW(monitor, &mut data) != 0 {
                // Ordre de MINMAXINFO : réservé, taille agrandie, position agrandie, minimum, maximum.
                (*info)[2] = data.work[2] - data.work[0];
                (*info)[3] = data.work[3] - data.work[1];
                (*info)[4] = data.work[0] - data.monitor[0];
                (*info)[5] = data.work[1] - data.monitor[1];
            }
            return result;
        }
        if message == WM_STYLECHANGING && wparam as i32 == sys::GWL_STYLE {
            let change = lparam as *mut [u32; 2];
            if !change.is_null() {
                (*change)[1] &= !sys::FRAME_STYLES;
            }
        }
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
            // Retire la barre de titre et le cadre Windows : il ne reste rien à repeindre (plus de blanc, de croix ni de tiret).
            let style = sys::GetWindowLongPtrW(window, sys::GWL_STYLE);
            sys::SetWindowLongPtrW(
                window,
                sys::GWL_STYLE,
                style & !(sys::FRAME_STYLES as isize),
            );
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

/// Rectangle `[gauche, haut, droite, bas]` obtenu en déplaçant un bord ou un coin de `dx`, `dy` pixels.
/// `edges` = `[gauche, haut, droite, bas]` : les bords qui bougent. La fenêtre ne devient jamais plus petite que `min`.
pub fn resized_rect(rect: [i32; 4], dx: i32, dy: i32, edges: [bool; 4], min: [i32; 2]) -> [i32; 4] {
    let [mut left, mut top, mut right, mut bottom] = rect;
    let [move_left, move_top, move_right, move_bottom] = edges;
    if move_left {
        left = (left + dx).min(right - min[0]);
    }
    if move_right {
        right = (right + dx).max(left + min[0]);
    }
    if move_top {
        top = (top + dy).min(bottom - min[1]);
    }
    if move_bottom {
        bottom = (bottom + dy).max(top + min[1]);
    }
    [left, top, right, bottom]
}

/// Redimensionnement à la souris d'une fenêtre sans cadre Windows (on ne passe plus par le cadre de Windows).
#[derive(Clone, Copy, Debug)]
pub struct ResizeDrag {
    #[cfg_attr(not(windows), allow(dead_code))]
    window: isize,
    rect: [i32; 4],
    #[cfg_attr(not(windows), allow(dead_code))]
    cursor: [i32; 2],
    edges: [bool; 4],
    min: [i32; 2],
}

/// Commence un redimensionnement : mémorise la fenêtre et la position de la souris à l'écran.
pub fn begin_resize(
    window: isize,
    edges: [bool; 4],
    min: [i32; 2],
    press: Option<[i32; 2]>,
) -> Option<ResizeDrag> {
    #[cfg(windows)]
    {
        let mut rect = [0i32; 4];
        let mut cursor = [0i32; 2];
        // SAFETY : tableaux de 4 et 2 entiers, de la taille d'un RECT et d'un POINT.
        let ok = unsafe {
            sys::GetWindowRect(window, rect.as_mut_ptr()) != 0
                && sys::GetCursorPos(cursor.as_mut_ptr()) != 0
        };
        // Point de départ = là où le bouton a été enfoncé (en pixels, depuis le coin de la fenêtre) : même si
        // l'appli est lente et reçoit tout le mouvement d'un coup, le déplacement est calculé depuis le bon endroit.
        if let Some(offset) = press {
            cursor = [rect[0] + offset[0], rect[1] + offset[1]];
        }
        ok.then_some(ResizeDrag {
            window,
            rect,
            cursor,
            edges,
            min,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = (window, edges, min, press);
        None
    }
}

impl ResizeDrag {
    /// Met la fenêtre à la taille voulue d'après la position actuelle de la souris.
    pub fn update(&self) -> bool {
        #[cfg(windows)]
        {
            const SWP_NOZORDER: u32 = 0x0004;
            const SWP_NOACTIVATE: u32 = 0x0010;
            let mut cursor = [0i32; 2];
            // SAFETY : tableau de 2 entiers, de la taille d'un POINT ; SetWindowPos avec des valeurs simples.
            unsafe {
                if sys::GetCursorPos(cursor.as_mut_ptr()) == 0 {
                    return false;
                }
                let [left, top, right, bottom] = resized_rect(
                    self.rect,
                    cursor[0] - self.cursor[0],
                    cursor[1] - self.cursor[1],
                    self.edges,
                    self.min,
                );
                sys::SetWindowPos(
                    self.window,
                    0,
                    left,
                    top,
                    right - left,
                    bottom - top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                ) != 0
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (self.rect, self.edges, self.min);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bord_droit_agrandit_et_ne_passe_pas_sous_le_minimum() {
        let rect = [100, 100, 500, 400];
        let edges = [false, false, true, false];
        assert_eq!(
            resized_rect(rect, 50, 0, edges, [200, 150]),
            [100, 100, 550, 400]
        );
        assert_eq!(
            resized_rect(rect, -900, 0, edges, [200, 150]),
            [100, 100, 300, 400]
        );
    }

    #[test]
    fn bord_gauche_garde_le_bord_droit_fixe() {
        let rect = [100, 100, 500, 400];
        let edges = [true, false, false, false];
        assert_eq!(
            resized_rect(rect, -40, 0, edges, [200, 150]),
            [60, 100, 500, 400]
        );
        assert_eq!(
            resized_rect(rect, 900, 0, edges, [200, 150]),
            [300, 100, 500, 400]
        );
    }

    #[test]
    fn coin_haut_gauche_bouge_deux_bords() {
        let rect = [100, 100, 500, 400];
        let edges = [true, true, false, false];
        assert_eq!(
            resized_rect(rect, 20, -30, edges, [200, 150]),
            [120, 70, 500, 400]
        );
        assert_eq!(
            resized_rect(rect, 900, 900, edges, [200, 150]),
            [300, 250, 500, 400]
        );
    }

    #[test]
    fn sans_bord_a_deplacer_rien_ne_change() {
        let rect = [100, 100, 500, 400];
        assert_eq!(resized_rect(rect, 77, 55, [false; 4], [200, 150]), rect);
    }

    #[test]
    fn les_styles_du_cadre_sont_bien_ceux_de_windows() {
        // WS_CAPTION = WS_BORDER | WS_DLGFRAME ; WS_THICKFRAME = WS_SIZEBOX.
        assert_eq!(sys_frame_styles(), 0x00C4_0000);
    }

    #[cfg(windows)]
    fn sys_frame_styles() -> u32 {
        sys::FRAME_STYLES
    }
    #[cfg(not(windows))]
    fn sys_frame_styles() -> u32 {
        0x00C4_0000
    }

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
