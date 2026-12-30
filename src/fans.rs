//! Contrôle du ventilateur de la carte graphique NVIDIA, avec des protections.
//!
//! Règles de sécurité :
//! - il existe une vitesse minimale selon la température (`min_allowed_speed`) ;
//! - si la vitesse demandée est trop basse, ou si elle le devient parce que la carte chauffe,
//!   le ventilateur repasse tout de suite en automatique et une erreur « surchauffe » s'affiche :
//!   l'utilisateur ne peut pas forcer ;
//! - à partir de 85 °C, le réglage manuel est bloqué jusqu'à ce que la carte soit redescendue ;
//! - si l'application se ferme ou plante, le ventilateur repasse en automatique (arrêt normal,
//!   panique, et un petit processus de garde séparé si le programme est tué).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::enums::device::FanControlPolicy;
use nvml_wrapper::error::NvmlError;

/// Au-delà, le réglage manuel est interdit et le ventilateur repasse en automatique.
pub const EMERGENCY_TEMP_C: f32 = 85.0;
/// Après une surchauffe, le réglage manuel reste bloqué tant que la carte n'est pas sous cette température.
pub const UNLOCK_TEMP_C: f32 = 80.0;

/// Vrai tant qu'un réglage manuel est en cours (lu par la protection en cas de plantage).
static MANUAL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Vitesse minimale autorisée, en pourcentage, selon la température de la carte.
pub fn min_allowed_speed(temp_c: f32) -> u32 {
    if !temp_c.is_finite() {
        return 100;
    }
    if temp_c < 50.0 {
        0
    } else if temp_c < 60.0 {
        25
    } else if temp_c < 70.0 {
        40
    } else if temp_c < 75.0 {
        55
    } else if temp_c < 80.0 {
        70
    } else if temp_c < EMERGENCY_TEMP_C {
        85
    } else {
        100
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FanError {
    /// Vitesse demandée trop basse pour la température actuelle.
    TooLow {
        requested: u32,
        minimum: u32,
        temp_c: f32,
    },
    /// La carte est trop chaude : réglage manuel bloqué.
    Overheat { temp_c: f32 },
    /// Température illisible : on ne règle rien sans pouvoir surveiller.
    NoTemperature,
    /// Windows demande les droits administrateur.
    NeedAdmin,
    /// La carte ou le pilote n'autorise pas ce réglage.
    Unsupported,
    /// Autre erreur du pilote.
    Backend(String),
}

impl FanError {
    pub fn message(&self) -> String {
        match self {
     FanError::TooLow {
  requested,
  minimum,
  temp_c,
     } => format!(
         "SURCHAUFFE : à {:.0} °C, le ventilateur doit tourner à au moins {} % (demandé : {} %). Retour en mode automatique.",
  temp_c, minimum, requested
     ),
     FanError::Overheat { temp_c } => format!(
         "SURCHAUFFE : {:.0} °C. Retour en mode automatique. Le réglage manuel est bloqué tant que la carte n'est pas redescendue sous {:.0} °C.",
         temp_c, UNLOCK_TEMP_C
            ),
     FanError::NoTemperature => {
         "Température de la carte illisible : impossible de régler le ventilateur en sécurité. Il reste en automatique."
      .to_string()
     }
            FanError::NeedAdmin => {
         "Windows refuse ce réglage : Game Pulse doit être lancé en administrateur."
      .to_string()
     }
            FanError::Unsupported => {
  "Cette carte ou ce pilote ne permet pas de régler le ventilateur depuis un programme."
      .to_string()
     }
     FanError::Backend(text) => format!("Erreur du pilote : {text}"),
        }
    }
}

/// Ce dont le contrôleur a besoin : lire la température, régler, revenir en automatique.
pub trait FanBackend {
    fn temperature(&self) -> Option<f32>;
    fn speed(&self) -> Option<u32>;
    fn set_manual(&mut self, percent: u32) -> Result<(), FanError>;
    fn set_auto(&mut self) -> Result<(), FanError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FanMode {
    Auto,
    Manual(u32),
}

/// Remet l'automatique. Si la carte refuse, le ventilateur est mis à 100 % : mieux vaut du bruit
/// qu'un ventilateur bloqué trop lentement.
fn restore_or_max<B: FanBackend>(backend: &mut B) -> Result<(), FanError> {
    match backend.set_auto() {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = backend.set_manual(100);
            Err(error)
        }
    }
}

/// Applique les règles de sécurité autour d'un `FanBackend`.
pub struct FanController<B: FanBackend> {
    backend: B,
    mode: FanMode,
    error: Option<FanError>,
    locked: bool,
}

impl<B: FanBackend> FanController<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            mode: FanMode::Auto,
            error: None,
            locked: false,
        }
    }

    pub fn mode(&self) -> FanMode {
        self.mode
    }

    pub fn error(&self) -> Option<&FanError> {
        self.error.as_ref()
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Retour immédiat en automatique à cause d'une erreur de sécurité.
    fn fail_to_auto(&mut self, error: FanError) {
        let _ = restore_or_max(&mut self.backend);
        self.mode = FanMode::Auto;
        self.error = Some(error);
    }

    /// Demande une vitesse manuelle. Refusée (et retour en automatique) si elle est trop basse.
    pub fn request(&mut self, percent: u32) -> Result<(), FanError> {
        let percent = percent.min(100);
        let Some(temp) = self.backend.temperature() else {
            self.fail_to_auto(FanError::NoTemperature);
            return Err(FanError::NoTemperature);
        };
        if self.locked {
            if temp < UNLOCK_TEMP_C {
                self.locked = false;
            } else {
                let error = FanError::Overheat { temp_c: temp };
                self.fail_to_auto(error.clone());
                return Err(error);
            }
        }
        if temp >= EMERGENCY_TEMP_C {
            self.locked = true;
            let error = FanError::Overheat { temp_c: temp };
            self.fail_to_auto(error.clone());
            return Err(error);
        }
        let minimum = min_allowed_speed(temp);
        if percent < minimum {
            let error = FanError::TooLow {
                requested: percent,
                minimum,
                temp_c: temp,
            };
            self.fail_to_auto(error.clone());
            return Err(error);
        }
        match self.backend.set_manual(percent) {
            Ok(()) => {
                self.mode = FanMode::Manual(percent);
                self.error = None;
                Ok(())
            }
            Err(error) => {
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Repasse le ventilateur en automatique.
    pub fn release(&mut self) -> Result<(), FanError> {
        match restore_or_max(&mut self.backend) {
            Ok(()) => {
                self.mode = FanMode::Auto;
                self.error = None;
                Ok(())
            }
            Err(error) => {
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Surveillance : à appeler souvent. En réglage manuel, repasse en automatique si la
    /// vitesse choisie n'est plus assez élevée pour la température du moment.
    pub fn tick(&mut self) {
        let FanMode::Manual(percent) = self.mode else {
            return;
        };
        let Some(temp) = self.backend.temperature() else {
            self.fail_to_auto(FanError::NoTemperature);
            return;
        };
        if temp >= EMERGENCY_TEMP_C {
            self.locked = true;
            self.fail_to_auto(FanError::Overheat { temp_c: temp });
            return;
        }
        let minimum = min_allowed_speed(temp);
        if percent < minimum {
            self.fail_to_auto(FanError::TooLow {
                requested: percent,
                minimum,
                temp_c: temp,
            });
        }
    }
}

impl<B: FanBackend> Drop for FanController<B> {
    fn drop(&mut self) {
        if matches!(self.mode, FanMode::Manual(_)) {
            let _ = restore_or_max(&mut self.backend);
        }
    }
}

/// Pas du curseur de vitesse, en pourcentage.
pub const SPEED_STEP: u32 = 5;

/// Convertit une position sur le curseur (0.0 à 1.0) en vitesse arrondie au pas du curseur.
pub fn snap_percent(fraction: f32) -> u32 {
    if !fraction.is_finite() {
        return 0;
    }
    let percent = (fraction.clamp(0.0, 1.0) * 100.0).round() as u32;
    ((percent + SPEED_STEP / 2) / SPEED_STEP * SPEED_STEP).min(100)
}

/// Lance le processus de garde (`--fan-guard`) : il remet l'automatique si ce programme est tué.
pub fn spawn_guard() -> Option<std::process::Child> {
    let exe = std::env::current_exe().ok()?;
    let mut command = std::process::Command::new(exe);
    command
        .arg("--fan-guard")
        .arg(std::process::id().to_string());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn().ok()
}

/// Arrête le processus de garde (quand le ventilateur est revenu en automatique).
pub fn stop_guard(mut guard: std::process::Child) {
    let _ = guard.kill();
    let _ = guard.wait();
}

// ----- carte NVIDIA réelle (NVML) -----

fn map_error(error: NvmlError) -> FanError {
    match error {
        NvmlError::NoPermission => FanError::NeedAdmin,
        NvmlError::NotSupported => FanError::Unsupported,
        other => FanError::Backend(other.to_string()),
    }
}

pub struct NvmlFans {
    nvml: Nvml,
}

impl NvmlFans {
    /// `None` s'il n'y a pas de carte NVIDIA avec un ventilateur.
    pub fn new() -> Option<Self> {
        let nvml = Nvml::init().ok()?;
        let device = nvml.device_by_index(0).ok()?;
        if device.num_fans().ok()? == 0 {
            return None;
        }
        drop(device);
        Some(Self { nvml })
    }
}

impl NvmlFans {
    /// Le ventilateur est-il en réglage manuel ?
    pub fn is_manual(&self) -> bool {
        self.nvml
            .device_by_index(0)
            .ok()
            .and_then(|d| d.fan_control_policy(0).ok())
            .is_some_and(|policy| policy == FanControlPolicy::Manual)
    }
}

impl FanBackend for NvmlFans {
    fn temperature(&self) -> Option<f32> {
        let device = self.nvml.device_by_index(0).ok()?;
        device
            .temperature(TemperatureSensor::Gpu)
            .ok()
            .map(|t| t as f32)
    }

    fn speed(&self) -> Option<u32> {
        self.nvml.device_by_index(0).ok()?.fan_speed(0).ok()
    }

    fn set_manual(&mut self, percent: u32) -> Result<(), FanError> {
        let mut device = self.nvml.device_by_index(0).map_err(map_error)?;
        device.set_fan_speed(0, percent).map_err(map_error)?;
        MANUAL_ACTIVE.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn set_auto(&mut self) -> Result<(), FanError> {
        let mut device = self.nvml.device_by_index(0).map_err(map_error)?;
        device.set_default_fan_speed(0).map_err(map_error)?;
        MANUAL_ACTIVE.store(false, Ordering::SeqCst);
        Ok(())
    }
}

/// Dernier recours (appelé quand le programme plante) : remet l'automatique si un réglage manuel est en cours.
pub fn emergency_restore() {
    if MANUAL_ACTIVE.load(Ordering::SeqCst) {
        if let Some(mut fans) = NvmlFans::new() {
            let _ = restore_or_max(&mut fans);
        }
    }
}

// ----- processus de garde : remet l'automatique si le programme est tué -----

/// Lancé avec `--fan-guard <pid>` : surveille le programme et la température.
/// Si le programme n'existe plus, ou si la carte est trop chaude, remet l'automatique.
pub fn run_guard(parent_pid: u32) -> i32 {
    let Some(mut fans) = NvmlFans::new() else {
        return 1;
    };
    let mut slow_checks = 0u32;
    loop {
        let parent_alive = process_alive(parent_pid);
        let temp = fans.temperature();
        let too_hot = temp.is_some_and(|temp| temp >= EMERGENCY_TEMP_C);
        // Réglage manuel devenu trop faible pour la température du moment (programme bloqué, par exemple).
        let too_slow = match (temp, fans.speed()) {
            (Some(temp), Some(speed)) => fans.is_manual() && speed < min_allowed_speed(temp),
            _ => false,
        };
        // La vitesse lue peut avoir un peu de retard sur la vitesse demandée : on attend 3 secondes.
        slow_checks = if too_slow { slow_checks + 1 } else { 0 };
        if !parent_alive || too_hot || slow_checks >= 6 {
            slow_checks = 0;
            let _ = restore_or_max(&mut fans);
            if !parent_alive {
                return 0;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

// ----- Windows : droits administrateur, relance, processus -----

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentProcess() -> isize;
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        pub fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
        pub fn CloseHandle(handle: isize) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        pub fn GetTokenInformation(
            token: isize,
            class: i32,
            info: *mut c_void,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        pub fn ShellExecuteW(
            window: isize,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Le programme tourne-t-il avec les droits administrateur ?
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        const TOKEN_QUERY: u32 = 0x0008;
        const TOKEN_ELEVATION: i32 = 20;
        // SAFETY : appels Windows simples, tampons de la bonne taille.
        unsafe {
            let mut token: isize = 0;
            if sys::OpenProcessToken(sys::GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation: u32 = 0;
            let mut returned: u32 = 0;
            let ok = sys::GetTokenInformation(
                token,
                TOKEN_ELEVATION,
                (&mut elevation as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
                &mut returned,
            );
            sys::CloseHandle(token);
            ok != 0 && elevation != 0
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Relance le programme en administrateur (Windows demande confirmation).
/// Renvoie `false` si la demande est refusée ou annulée.
pub fn relaunch_elevated(arguments: &str) -> bool {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let operation = wide("runas");
        let file = wide(&exe.to_string_lossy());
        let parameters = wide(arguments);
        // SAFETY : chaînes terminées par un zéro, qui vivent jusqu'à la fin de l'appel.
        let result = unsafe {
            sys::ShellExecuteW(
                0,
                operation.as_ptr(),
                file.as_ptr(),
                parameters.as_ptr(),
                std::ptr::null(),
                1,
            )
        };
        result > 32
    }
    #[cfg(not(windows))]
    {
        let _ = arguments;
        false
    }
}

/// Le processus existe-t-il encore ?
pub fn process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const WAIT_TIMEOUT: u32 = 0x102;
        // SAFETY : appels Windows simples.
        unsafe {
            let handle = sys::OpenProcess(SYNCHRONIZE, 0, pid);
            if handle == 0 {
                return false;
            }
            let alive = sys::WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
            sys::CloseHandle(handle);
            alive
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct State {
        temp: Option<f32>,
        manual: Option<u32>,
        auto_calls: u32,
        refuse: Option<FanError>,
        refuse_auto: bool,
    }

    /// Fausse carte pour les tests : on choisit la température et on regarde ce qui est demandé.
    struct Fake(Rc<RefCell<State>>);

    impl FanBackend for Fake {
        fn temperature(&self) -> Option<f32> {
            self.0.borrow().temp
        }
        fn speed(&self) -> Option<u32> {
            self.0.borrow().manual
        }
        fn set_manual(&mut self, percent: u32) -> Result<(), FanError> {
            let mut state = self.0.borrow_mut();
            if let Some(error) = state.refuse.clone() {
                return Err(error);
            }
            state.manual = Some(percent);
            Ok(())
        }
        fn set_auto(&mut self) -> Result<(), FanError> {
            let mut state = self.0.borrow_mut();
            state.auto_calls += 1;
            if state.refuse_auto {
                return Err(FanError::Backend("refus".to_string()));
            }
            state.manual = None;
            Ok(())
        }
    }

    fn setup(temp: f32) -> (FanController<Fake>, Rc<RefCell<State>>) {
        let state = Rc::new(RefCell::new(State {
            temp: Some(temp),
            ..State::default()
        }));
        (FanController::new(Fake(state.clone())), state)
    }

    #[test]
    fn vitesse_minimale_selon_la_temperature() {
        assert_eq!(min_allowed_speed(30.0), 0);
        assert_eq!(min_allowed_speed(49.9), 0);
        assert_eq!(min_allowed_speed(50.0), 25);
        assert_eq!(min_allowed_speed(59.9), 25);
        assert_eq!(min_allowed_speed(60.0), 40);
        assert_eq!(min_allowed_speed(70.0), 55);
        assert_eq!(min_allowed_speed(75.0), 70);
        assert_eq!(min_allowed_speed(80.0), 85);
        assert_eq!(min_allowed_speed(84.9), 85);
        assert_eq!(min_allowed_speed(85.0), 100);
        assert_eq!(min_allowed_speed(120.0), 100);
        assert_eq!(min_allowed_speed(f32::NAN), 100);
        // Plus la carte est chaude, plus le minimum monte : jamais l'inverse.
        let mut previous = 0;
        for tenth in 0..1300 {
            let minimum = min_allowed_speed(tenth as f32 / 10.0);
            assert!(minimum >= previous, "à {} °C", tenth as f32 / 10.0);
            previous = minimum;
        }
    }

    #[test]
    fn reglage_accepte_au_dessus_du_minimum() {
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(60), Ok(()));
        assert_eq!(fans.mode(), FanMode::Manual(60));
        assert_eq!(state.borrow().manual, Some(60));
        assert!(fans.error().is_none());
        // Le minimum exact est accepté.
        assert_eq!(fans.request(40), Ok(()));
        // Plus de 100 % est ramené à 100 %.
        assert_eq!(fans.request(250), Ok(()));
        assert_eq!(fans.mode(), FanMode::Manual(100));
    }

    #[test]
    fn vitesse_trop_basse_refusee_et_retour_automatique() {
        let (mut fans, state) = setup(72.0);
        assert_eq!(fans.request(80), Ok(()));
        // Maintenant l'utilisateur essaie de forcer une vitesse trop basse.
        let result = fans.request(20);
        assert_eq!(
            result,
            Err(FanError::TooLow {
                requested: 20,
                minimum: 55,
                temp_c: 72.0
            })
        );
        assert_eq!(fans.mode(), FanMode::Auto, "retour direct en automatique");
        assert_eq!(state.borrow().manual, None);
        assert!(fans.error().unwrap().message().contains("SURCHAUFFE"));
        // Il ne peut pas non plus forcer en insistant.
        assert!(fans.request(20).is_err());
        assert_eq!(fans.mode(), FanMode::Auto);
    }

    #[test]
    fn la_carte_chauffe_pendant_un_reglage_manuel() {
        let (mut fans, state) = setup(55.0);
        assert_eq!(fans.request(30), Ok(()));
        fans.tick();
        assert_eq!(
            fans.mode(),
            FanMode::Manual(30),
            "rien ne change tant que c'est sûr"
        );
        state.borrow_mut().temp = Some(68.0);
        fans.tick();
        assert_eq!(fans.mode(), FanMode::Auto, "30 % ne suffit plus à 68 °C");
        assert_eq!(state.borrow().manual, None);
        assert!(matches!(
            fans.error(),
            Some(FanError::TooLow { minimum: 40, .. })
        ));
    }

    #[test]
    fn surchauffe_bloque_le_manuel_jusqu_au_refroidissement() {
        let (mut fans, state) = setup(60.0);
        assert_eq!(fans.request(100), Ok(()));
        state.borrow_mut().temp = Some(86.0);
        fans.tick();
        assert_eq!(fans.mode(), FanMode::Auto);
        assert!(fans.is_locked());
        assert!(matches!(fans.error(), Some(FanError::Overheat { .. })));
        // Même 100 % est refusé tant que la carte est chaude.
        state.borrow_mut().temp = Some(82.0);
        assert!(matches!(fans.request(100), Err(FanError::Overheat { .. })));
        assert_eq!(fans.mode(), FanMode::Auto);
        // Une fois refroidie, le réglage redevient possible.
        state.borrow_mut().temp = Some(70.0);
        assert_eq!(fans.request(80), Ok(()));
        assert!(!fans.is_locked());
        assert_eq!(fans.mode(), FanMode::Manual(80));
    }

    #[test]
    fn demande_a_une_temperature_de_surchauffe() {
        let (mut fans, state) = setup(90.0);
        assert!(matches!(fans.request(100), Err(FanError::Overheat { .. })));
        assert_eq!(state.borrow().manual, None);
        assert!(fans.is_locked());
    }

    #[test]
    fn sans_temperature_on_ne_regle_rien() {
        let (mut fans, state) = setup(50.0);
        state.borrow_mut().temp = None;
        assert_eq!(fans.request(100), Err(FanError::NoTemperature));
        assert_eq!(state.borrow().manual, None);
        // Température perdue pendant un réglage : retour en automatique.
        state.borrow_mut().temp = Some(50.0);
        assert_eq!(fans.request(50), Ok(()));
        state.borrow_mut().temp = None;
        fans.tick();
        assert_eq!(fans.mode(), FanMode::Auto);
    }

    #[test]
    fn si_l_automatique_est_refuse_le_ventilateur_passe_a_100() {
        // Le retour en automatique échoue : on ne laisse jamais le ventilateur bloqué lentement.
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(70), Ok(()));
        state.borrow_mut().refuse_auto = true;
        assert!(fans.request(10).is_err());
        assert_eq!(state.borrow().manual, Some(100), "mis à 100 %");
        // Même chose en demandant explicitement l'automatique.
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(70), Ok(()));
        state.borrow_mut().refuse_auto = true;
        assert!(fans.release().is_err());
        assert_eq!(state.borrow().manual, Some(100));
        // Et à la fermeture du contrôleur.
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(70), Ok(()));
        state.borrow_mut().refuse_auto = true;
        drop(fans);
        assert_eq!(state.borrow().manual, Some(100));
    }

    #[test]
    fn retour_manuel_en_automatique() {
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(70), Ok(()));
        assert_eq!(fans.release(), Ok(()));
        assert_eq!(fans.mode(), FanMode::Auto);
        assert_eq!(state.borrow().manual, None);
    }

    #[test]
    fn refus_du_pilote_ne_change_pas_le_mode() {
        let (mut fans, state) = setup(65.0);
        state.borrow_mut().refuse = Some(FanError::NeedAdmin);
        assert_eq!(fans.request(70), Err(FanError::NeedAdmin));
        assert_eq!(fans.mode(), FanMode::Auto);
        assert_eq!(fans.error(), Some(&FanError::NeedAdmin));
        assert!(fans.error().unwrap().message().contains("administrateur"));
    }

    #[test]
    fn fermeture_du_controleur_remet_l_automatique() {
        let (mut fans, state) = setup(65.0);
        assert_eq!(fans.request(70), Ok(()));
        let before = state.borrow().auto_calls;
        drop(fans);
        assert_eq!(state.borrow().manual, None);
        assert_eq!(state.borrow().auto_calls, before + 1);
        // En automatique, la fermeture ne touche à rien.
        let (fans, state) = setup(65.0);
        drop(fans);
        assert_eq!(state.borrow().auto_calls, 0);
    }

    #[test]
    fn curseur_arrondi_au_pas() {
        assert_eq!(snap_percent(0.0), 0);
        assert_eq!(snap_percent(1.0), 100);
        assert_eq!(snap_percent(0.5), 50);
        assert_eq!(snap_percent(0.52), 50);
        assert_eq!(snap_percent(0.53), 55);
        assert_eq!(snap_percent(-3.0), 0);
        assert_eq!(snap_percent(9.0), 100);
        assert_eq!(snap_percent(f32::NAN), 0);
        for tenth in 0..=1000 {
            let value = snap_percent(tenth as f32 / 1000.0);
            assert_eq!(value % SPEED_STEP, 0);
            assert!(value <= 100);
        }
    }

    #[test]
    fn processus_vivant_ou_non() {
        assert!(process_alive(std::process::id()));
        #[cfg(windows)]
        {
            let mut child = std::process::Command::new("cmd")
                .args(["/c", "exit"])
                .spawn()
                .unwrap();
            let pid = child.id();
            child.wait().unwrap();
            assert!(!process_alive(pid));
        }
    }

    #[test]
    fn droits_administrateur_lisibles() {
        // Ne doit jamais planter, quel que soit le compte.
        let _ = is_elevated();
    }

    #[test]
    fn messages_d_erreur_en_francais() {
        for error in [
            FanError::TooLow {
                requested: 10,
                minimum: 40,
                temp_c: 65.0,
            },
            FanError::Overheat { temp_c: 88.0 },
            FanError::NoTemperature,
            FanError::NeedAdmin,
            FanError::Unsupported,
            FanError::Backend("x".to_string()),
        ] {
            assert!(!error.message().is_empty());
        }
        assert!(FanError::Overheat { temp_c: 88.0 }.message().contains("88"));
    }
}
