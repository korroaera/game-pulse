//! Mises à jour : vérification auprès de GitHub, téléchargement de l'installateur,
//! contrôle de son empreinte SHA-256, puis lancement en silencieux.
//!
//! Tout passe par WinHTTP (inclus dans Windows) : aucune bibliothèque à installer, aucun programme
//! externe. Rien n'est téléchargé ni installé sans un clic de l'utilisateur.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;

/// Page de la dernière version (ouverte quand l'installation automatique n'est pas possible).
pub const RELEASES_PAGE: &str = "https://github.com/korroaera/game-pulse/releases/latest";
/// Nom du fichier d'installation dans la release.
pub const ASSET_NAME: &str = "GamePulse-Setup.exe";
const API_URL: &str = "https://api.github.com/repos/korroaera/game-pulse/releases/latest";
/// Seules les adresses de ce dépôt sont acceptées pour le téléchargement.
const DOWNLOAD_PREFIX: &str = "https://github.com/korroaera/game-pulse/releases/download/";
const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;
/// Première vérification, un peu après le démarrage (l'affichage passe avant).
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(8);
/// Ensuite, une fois toutes les 12 heures si le programme reste ouvert.
const CHECK_EVERY: Duration = Duration::from_secs(12 * 3600);
/// Après un échec (pas de connexion), nouvel essai dans une demi-heure.
const RETRY_AFTER: Duration = Duration::from_secs(1800);
const NOTICE_LASTS: Duration = Duration::from_secs(12);

static VERSION_OVERRIDE: OnceLock<String> = OnceLock::new();
static DRY_RUN: AtomicBool = AtomicBool::new(false);

/// Pour les contrôles : fait comme si le programme avait un autre numéro de version.
pub fn set_version_override(version: String) {
    let _ = VERSION_OVERRIDE.set(version);
}

/// Pour les contrôles : télécharge et vérifie l'installateur, mais ne le lance pas.
pub fn set_dry_run(on: bool) {
    DRY_RUN.store(on, Ordering::Relaxed);
}

pub fn dry_run() -> bool {
    DRY_RUN.load(Ordering::Relaxed)
}

/// Numéro de version du programme en cours (« 1.3.0 »).
pub fn current_version() -> String {
    VERSION_OVERRIDE
        .get()
        .cloned()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

/// « v1.10.2 » -> (1, 10, 2). Les numéros incomplets (« 1.2 ») sont complétés par des zéros.
pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = match parts.next() {
        Some(p) => p.parse().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(p) => p.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Numéro de version tel qu'on l'affiche : « 1.4.0 » devient « 1.4 », « 2.0.0 » devient « 2.0 ».
/// (Cargo veut trois chiffres, mais les versions de Game Pulse s'écrivent avec deux.)
pub fn short_version(version: &str) -> String {
    match version.strip_suffix(".0") {
        Some(short) if short.contains('.') => short.to_string(),
        _ => version.to_string(),
    }
}

/// Vrai si `latest` est strictement plus récent que `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Ce que dit GitHub de la dernière version.
#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseInfo {
    /// « 1.3.0 » (sans le « v »).
    pub version: String,
    pub page_url: String,
    pub download_url: Option<String>,
    pub size: Option<u64>,
    /// Empreinte SHA-256 attendue de l'installateur (64 caractères hexadécimaux, en minuscules).
    pub sha256: Option<String>,
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// Cherche, dans le texte de la release, l'empreinte écrite sur la ligne de l'installateur.
fn hash_from_notes(notes: &str) -> Option<String> {
    notes
        .lines()
        .filter(|line| line.contains(ASSET_NAME))
        .flat_map(|line| line.split(|c: char| !c.is_ascii_alphanumeric()))
        .find(|token| is_hex64(token))
        .map(|token| token.to_ascii_lowercase())
}

/// Lit la réponse de l'API GitHub (`releases/latest`).
pub fn parse_release(json: &str) -> Result<ReleaseInfo, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("réponse illisible ({e})"))?;
    let tag = value["tag_name"]
        .as_str()
        .ok_or_else(|| "numéro de version absent".to_string())?;
    let version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err(format!("numéro de version incompréhensible : {tag}"));
    }
    let page_url = value["html_url"]
        .as_str()
        .filter(|url| url.starts_with("https://github.com/"))
        .unwrap_or(RELEASES_PAGE)
        .to_string();
    let asset = value["assets"]
        .as_array()
        .and_then(|list| list.iter().find(|a| a["name"].as_str() == Some(ASSET_NAME)));
    let download_url = asset
        .and_then(|a| a["browser_download_url"].as_str())
        .filter(|url| url.starts_with(DOWNLOAD_PREFIX))
        .map(str::to_string);
    let size = asset.and_then(|a| a["size"].as_u64());
    let digest = asset
        .and_then(|a| a["digest"].as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| is_hex64(d))
        .map(|d| d.to_ascii_lowercase());
    let sha256 = digest.or_else(|| value["body"].as_str().and_then(hash_from_notes));
    Ok(ReleaseInfo {
        version,
        page_url,
        download_url,
        size,
        sha256,
    })
}

/// Vrai si ce programme a été installé par l'installateur (il y a un désinstallateur à côté).
/// La version portable ne se met pas à jour toute seule : elle ouvre la page de téléchargement.
pub fn is_installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("unins000.exe")))
        .is_some_and(|uninstaller| uninstaller.exists())
}

fn update_dir() -> PathBuf {
    std::env::temp_dir().join("GamePulse-update")
}

/// Demande la dernière version à GitHub.
pub fn fetch_latest() -> Result<ReleaseInfo, String> {
    let body = net::get(
        API_URL,
        "application/vnd.github+json",
        MAX_API_BYTES,
        &mut |_, _| {},
    )?;
    let text = String::from_utf8(body).map_err(|_| "réponse illisible".to_string())?;
    parse_release(&text)
}

/// Télécharge l'installateur, vérifie sa taille et son empreinte, et le range dans le dossier temporaire.
pub fn download_installer(
    info: &ReleaseInfo,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let url = info
        .download_url
        .as_deref()
        .ok_or("cette version n'a pas de fichier d'installation")?;
    let expected = info
        .sha256
        .as_deref()
        .ok_or("empreinte de sécurité introuvable : installation automatique refusée")?;
    let bytes = net::get(
        url,
        "application/octet-stream",
        MAX_DOWNLOAD_BYTES,
        progress,
    )?;
    if let Some(size) = info.size {
        if bytes.len() as u64 != size {
            return Err("fichier incomplet".to_string());
        }
    }
    if !bytes.starts_with(b"MZ") {
        return Err("ce n'est pas un programme Windows".to_string());
    }
    let actual = net::sha256_hex(&bytes).ok_or("calcul de l'empreinte impossible")?;
    if actual != expected {
        return Err("empreinte différente : le fichier est abîmé ou modifié".to_string());
    }
    let dir = update_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("dossier temporaire : {e}"))?;
    let target = dir.join(ASSET_NAME);
    let part = dir.join(format!("{ASSET_NAME}.part"));
    std::fs::write(&part, &bytes).map_err(|e| format!("écriture : {e}"))?;
    let _ = std::fs::remove_file(&target);
    std::fs::rename(&part, &target).map_err(|e| format!("écriture : {e}"))?;
    Ok(target)
}

/// Ligne de commande qui attend 2 secondes (le temps que Game Pulse se ferme), puis lance
/// l'installateur en silencieux. `/RELAUNCH=1` lui demande de rouvrir Game Pulse à la fin.
pub fn installer_command_line(path: &Path) -> String {
    format!(
        "\"ping -n 3 127.0.0.1 >nul & \"{}\" /SILENT /NORESTART /SUPPRESSMSGBOXES /CLOSEAPPLICATIONS /RELAUNCH=1\"",
        path.display()
    )
}

/// Lance l'installateur (sans fenêtre de console). Le programme doit se fermer juste après.
#[cfg(windows)]
pub fn launch_installer(path: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let shell = std::env::var("ComSpec").unwrap_or_else(|_| "cmd.exe".to_string());
    std::process::Command::new(shell)
        .args(["/D", "/S", "/C"])
        .raw_arg(installer_command_line(path))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
}

#[cfg(not(windows))]
pub fn launch_installer(_path: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("Windows uniquement"))
}

/// Où en sont les mises à jour.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    /// Rien à signaler (pas vérifié, ou déjà à jour).
    None,
    /// Une version plus récente existe.
    Available(ReleaseInfo),
    /// Téléchargement en cours (pourcentage).
    Downloading(ReleaseInfo, u8),
    /// Installateur téléchargé et vérifié.
    Ready(PathBuf),
    /// Installateur lancé : le programme se ferme.
    Installing,
}

enum Event {
    Checked(Result<ReleaseInfo, String>),
    Progress(u8),
    Downloaded(Result<PathBuf, String>),
}

pub struct Updates {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    state: UpdateState,
    checking: bool,
    manual: bool,
    next_check: Instant,
    notice: Option<(String, Instant)>,
}

impl Default for Updates {
    fn default() -> Self {
        Self::new()
    }
}

impl Updates {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            state: UpdateState::None,
            checking: false,
            manual: false,
            next_check: Instant::now() + FIRST_CHECK_AFTER,
            notice: None,
        }
    }

    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    pub fn checking(&self) -> bool {
        self.checking
    }

    /// Numéro de la version disponible, s'il y en a une.
    pub fn available_version(&self) -> Option<&str> {
        match &self.state {
            UpdateState::Available(info) | UpdateState::Downloading(info, _) => Some(&info.version),
            _ => None,
        }
    }

    /// Page de la version disponible.
    pub fn page_url(&self) -> &str {
        match &self.state {
            UpdateState::Available(info) | UpdateState::Downloading(info, _) => &info.page_url,
            _ => RELEASES_PAGE,
        }
    }

    /// Court message à afficher dans la barre du bas (reste quelques secondes).
    pub fn notice(&self) -> Option<&str> {
        self.notice
            .as_ref()
            .filter(|(_, since)| since.elapsed() < NOTICE_LASTS)
            .map(|(text, _)| text.as_str())
    }

    fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Lance une vérification en arrière-plan. `manual` : l'utilisateur l'a demandée,
    /// on lui répond même quand il n'y a rien de nouveau.
    pub fn start_check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.checking
            || matches!(
                self.state,
                UpdateState::Downloading(..) | UpdateState::Ready(_) | UpdateState::Installing
            )
        {
            return;
        }
        self.checking = true;
        self.manual = manual;
        self.next_check = Instant::now() + CHECK_EVERY;
        if manual {
            self.say("Recherche d'une mise à jour…");
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("updates-check".into())
            .spawn(move || {
                // Restes d'une ancienne mise à jour : on nettoie (sans importance si ça échoue).
                let _ = std::fs::remove_dir_all(update_dir());
                let _ = tx.send(Event::Checked(fetch_latest()));
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.checking = false;
        }
    }

    /// Télécharge la version disponible (appelé après un clic).
    pub fn start_download(&mut self, ctx: &egui::Context) {
        let UpdateState::Available(info) = &self.state else {
            return;
        };
        let info = info.clone();
        self.state = UpdateState::Downloading(info.clone(), 0);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("updates-download".into())
            .spawn(move || {
                let mut last = 0u8;
                let result = download_installer(&info, &mut |done, total| {
                    if let Some(total) = total.filter(|t| *t > 0) {
                        let percent = (done * 100 / total).min(100) as u8;
                        if percent != last {
                            last = percent;
                            let _ = tx.send(Event::Progress(percent));
                            ctx.request_repaint();
                        }
                    }
                });
                let _ = tx.send(Event::Downloaded(result));
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.fail_download("impossible de démarrer le téléchargement".to_string());
        }
    }

    fn fail_download(&mut self, error: String) {
        if let UpdateState::Downloading(info, _) = &self.state {
            self.state = UpdateState::Available(info.clone());
        }
        self.say(format!("Mise à jour impossible : {error}"));
    }

    /// Prend en compte ce que les tâches de fond ont trouvé. À appeler à chaque image.
    pub fn poll(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Checked(result) => {
                    self.checking = false;
                    let manual = std::mem::take(&mut self.manual);
                    match result {
                        Ok(info) if is_newer(&info.version, &current_version()) => {
                            if manual {
                                self.say(format!("La version {} est disponible.", info.version));
                            }
                            // Un téléchargement en cours n'est pas interrompu.
                            if matches!(self.state, UpdateState::None | UpdateState::Available(_)) {
                                self.state = UpdateState::Available(info);
                            }
                        }
                        Ok(_) => {
                            if matches!(self.state, UpdateState::Available(_)) {
                                self.state = UpdateState::None;
                            }
                            if manual {
                                self.say(format!(
                                    "Game Pulse est à jour (version {}).",
                                    current_version()
                                ));
                            }
                        }
                        Err(error) => {
                            self.next_check = Instant::now() + RETRY_AFTER;
                            if manual {
                                self.say(format!("Vérification impossible : {error}"));
                            }
                        }
                    }
                }
                Event::Progress(percent) => {
                    if let UpdateState::Downloading(info, _) = &self.state {
                        self.state = UpdateState::Downloading(info.clone(), percent);
                    }
                }
                Event::Downloaded(Ok(path)) => {
                    if matches!(self.state, UpdateState::Downloading(..)) {
                        self.state = UpdateState::Ready(path);
                    }
                }
                Event::Downloaded(Err(error)) => self.fail_download(error),
            }
        }
    }

    /// Vérification automatique : à appeler à chaque image quand elle est activée.
    pub fn tick(&mut self, ctx: &egui::Context, auto: bool) {
        self.poll();
        if auto && Instant::now() >= self.next_check {
            self.start_check(ctx, false);
        }
    }

    /// Si l'installateur est prêt, le rend (une seule fois) pour qu'on le lance.
    pub fn take_ready(&mut self) -> Option<PathBuf> {
        if let UpdateState::Ready(path) = &self.state {
            let path = path.clone();
            self.state = UpdateState::Installing;
            return Some(path);
        }
        None
    }

    /// Le lancement de l'installateur a échoué : on revient à « disponible » avec un message.
    pub fn launch_failed(&mut self, error: String) {
        self.state = UpdateState::None;
        self.say(format!("Installation impossible : {error}"));
    }

    /// Mode test (`--update-dry-run`) : l'installateur est vérifié mais pas lancé.
    pub fn dry_run_done(&mut self) {
        self.state = UpdateState::None;
        self.say("Test : installateur téléchargé et vérifié, non lancé.");
    }

    pub fn set_notice(&mut self, text: impl Into<String>) {
        self.say(text);
    }
}

#[cfg(windows)]
mod net {
    use std::ffi::c_void;

    type Handle = *mut c_void;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access_type: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> Handle;
        fn WinHttpSetTimeouts(
            handle: Handle,
            resolve: i32,
            connect: i32,
            send: i32,
            receive: i32,
        ) -> i32;
        fn WinHttpConnect(session: Handle, server: *const u16, port: u16, reserved: u32) -> Handle;
        fn WinHttpOpenRequest(
            connect: Handle,
            verb: *const u16,
            object: *const u16,
            version: *const u16,
            referrer: *const u16,
            accept: *const *const u16,
            flags: u32,
        ) -> Handle;
        fn WinHttpSendRequest(
            request: Handle,
            headers: *const u16,
            headers_len: u32,
            optional: *const c_void,
            optional_len: u32,
            total_len: u32,
            context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(request: Handle, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            request: Handle,
            info_level: u32,
            name: *const u16,
            buffer: *mut c_void,
            buffer_len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            request: Handle,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptHash(
            algorithm: *mut c_void,
            secret: *const u8,
            secret_len: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
        ) -> i32;
    }

    const ACCESS_AUTOMATIC_PROXY: u32 = 4;
    const FLAG_SECURE: u32 = 0x0080_0000;
    const QUERY_STATUS_CODE: u32 = 19;
    const QUERY_CONTENT_LENGTH: u32 = 5;
    const QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    /// Pseudo-identifiant de l'algorithme SHA-256 (Windows 10 et plus).
    const BCRYPT_SHA256_ALG_HANDLE: usize = 0x0000_0041;

    /// Ferme le handle WinHTTP quand il sort du champ.
    struct Guard(Handle);

    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY : le handle a été obtenu de WinHTTP et n'est fermé qu'ici.
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn failure(step: &str) -> String {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        match code {
            12002 | 12007 | 12029 | 12030 | 12163 => {
                format!("pas de connexion à internet (erreur {code})")
            }
            _ => format!("{step} (erreur {code})"),
        }
    }

    /// Télécharge une adresse https. `progress(octets reçus, taille totale si connue)`.
    pub fn get(
        url: &str,
        accept: &str,
        limit: usize,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<Vec<u8>, String> {
        let rest = url
            .strip_prefix("https://")
            .ok_or("adresse non sécurisée refusée")?;
        let (host, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if host.is_empty() || host.contains([':', '@', ' ']) {
            return Err("adresse invalide".to_string());
        }
        let agent = wide(&format!("GamePulse/{}", super::current_version()));
        let host_w = wide(host);
        let path_w = wide(path);
        let verb = wide("GET");
        let headers = wide(&format!("Accept: {accept}\r\n"));

        // SAFETY : tous les pointeurs viennent de tampons qui vivent jusqu'à la fin de la fonction,
        // et chaque handle est fermé par `Guard`.
        unsafe {
            let session = Guard(WinHttpOpen(
                agent.as_ptr(),
                ACCESS_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            ));
            if session.0.is_null() {
                return Err(failure("ouverture impossible"));
            }
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 30_000);
            let connection = Guard(WinHttpConnect(session.0, host_w.as_ptr(), 443, 0));
            if connection.0.is_null() {
                return Err(failure("connexion impossible"));
            }
            let request = Guard(WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                FLAG_SECURE,
            ));
            if request.0.is_null() {
                return Err(failure("requête impossible"));
            }
            if WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                u32::MAX,
                std::ptr::null(),
                0,
                0,
                0,
            ) == 0
            {
                return Err(failure("envoi impossible"));
            }
            if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
                return Err(failure("pas de réponse"));
            }
            let status = query_number(request.0, QUERY_STATUS_CODE).unwrap_or(0);
            if status != 200 {
                return Err(match status {
                    403 | 429 => "GitHub limite les demandes pour le moment".to_string(),
                    404 => "version introuvable".to_string(),
                    other => format!("réponse inattendue du serveur ({other})"),
                });
            }
            let total = query_number(request.0, QUERY_CONTENT_LENGTH).map(u64::from);
            let mut data: Vec<u8> =
                Vec::with_capacity(total.unwrap_or(0).min(limit as u64) as usize);
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                ) == 0
                {
                    return Err(failure("lecture interrompue"));
                }
                if read == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..read as usize]);
                if data.len() > limit {
                    return Err("fichier trop gros".to_string());
                }
                progress(data.len() as u64, total);
            }
            Ok(data)
        }
    }

    /// Lit un en-tête de réponse numérique.
    ///
    /// # Safety
    /// `request` doit être un handle de requête WinHTTP valide dont la réponse est reçue.
    unsafe fn query_number(request: Handle, what: u32) -> Option<u32> {
        let mut value: u32 = 0;
        let mut size: u32 = 4;
        // SAFETY : `value` et `size` sont des variables locales valides pour l'appel.
        let ok = unsafe {
            WinHttpQueryHeaders(
                request,
                what | QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&mut value as *mut u32).cast(),
                &mut size,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(value)
    }

    /// Empreinte SHA-256 en hexadécimal minuscule, par le composant de chiffrement de Windows.
    pub fn sha256_hex(data: &[u8]) -> Option<String> {
        let len = u32::try_from(data.len()).ok()?;
        let mut out = [0u8; 32];
        // SAFETY : les tampons d'entrée et de sortie sont valides pour les longueurs données ;
        // le premier argument est le pseudo-identifiant SHA-256 de Windows.
        let status = unsafe {
            BCryptHash(
                BCRYPT_SHA256_ALG_HANDLE as *mut c_void,
                std::ptr::null(),
                0,
                data.as_ptr(),
                len,
                out.as_mut_ptr(),
                out.len() as u32,
            )
        };
        (status == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
    }
}

#[cfg(not(windows))]
mod net {
    pub fn get(
        _url: &str,
        _accept: &str,
        _limit: usize,
        _progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<Vec<u8>, String> {
        Err("disponible seulement sous Windows".to_string())
    }

    pub fn sha256_hex(_data: &[u8]) -> Option<String> {
        None
    }
}

/// Empreinte SHA-256 (utile aux exemples de contrôle).
pub fn sha256_hex(data: &[u8]) -> Option<String> {
    net::sha256_hex(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "91136a393f203ca3a5ecd7052f731641882d7d6d398481c74524e583bb738f9c";

    fn sample_release(digest: Option<&str>, body: &str, url: &str) -> String {
        let digest = match digest {
            Some(d) => format!(r#","digest":"{d}""#),
            None => String::new(),
        };
        serde_json::json!({
            "tag_name": "v1.3.0",
     "html_url": "https://github.com/korroaera/game-pulse/releases/tag/v1.3.0",
     "body": body,
     "assets": [
  {"name": "GamePulse-Portable.exe", "size": 1, "browser_download_url": format!("{DOWNLOAD_PREFIX}v1.3.0/GamePulse-Portable.exe")},
         {"name": "GamePulse-Setup.exe", "size": 4223281, "browser_download_url": url}
     ]
        })
 .to_string()
 .replace(
     r#""name":"GamePulse-Setup.exe""#,
     &format!(r#""name":"GamePulse-Setup.exe"{digest}"#),
        )
    }

    fn info(version: &str) -> ReleaseInfo {
        ReleaseInfo {
            version: version.to_string(),
            page_url: RELEASES_PAGE.to_string(),
            download_url: Some(format!("{DOWNLOAD_PREFIX}v{version}/{ASSET_NAME}")),
            size: Some(10),
            sha256: Some(HASH.to_string()),
        }
    }

    #[test]
    fn versions_lues_et_comparees() {
        assert_eq!(parse_version("v1.2.0"), Some((1, 2, 0)));
        assert_eq!(parse_version("1.10.2"), Some((1, 10, 2)));
        assert_eq!(parse_version(" V2 "), Some((2, 0, 0)));
        assert_eq!(parse_version("1.3"), Some((1, 3, 0)));
        assert_eq!(parse_version("1.3.0-beta"), Some((1, 3, 0)));
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version("abc"), None);
        assert_eq!(parse_version(""), None);
        assert!(is_newer("1.3.0", "1.2.0"));
        assert!(is_newer("v1.10.0", "1.9.9"));
        assert!(is_newer("2.0.0", "1.99.99"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(!is_newer("1.1.9", "1.2.0"));
        assert!(!is_newer("bizarre", "1.2.0"));
        assert!(!is_newer("1.3.0", "bizarre"));
    }

    #[test]
    fn numero_affiche_sur_deux_chiffres() {
        assert_eq!(short_version("1.4.0"), "1.4");
        assert_eq!(short_version("2.0.0"), "2.0");
        assert_eq!(short_version("1.9.0"), "1.9");
        assert_eq!(short_version("1.4"), "1.4");
        assert_eq!(short_version("1.4.1"), "1.4.1");
        assert_eq!(short_version("1.0"), "1.0");
        // « 1.4 » et « 1.4.0 » sont le même numéro pour la mise à jour ; 1.4 est plus récent que 1.3.1.
        assert!(!is_newer("1.4", "1.4.0"));
        assert!(is_newer("1.4", "1.3.1"));
        assert!(is_newer("1.9", "1.4"));
        assert!(is_newer("2.0", "1.9"));
    }

    #[test]
    fn version_du_programme_lisible() {
        assert!(parse_version(&current_version()).is_some());
    }

    #[test]
    fn release_avec_empreinte_de_l_api() {
        let url = format!("{DOWNLOAD_PREFIX}v1.3.0/GamePulse-Setup.exe");
        let json = sample_release(Some(&format!("sha256:{}", HASH.to_uppercase())), "", &url);
        let parsed = parse_release(&json).unwrap();
        assert_eq!(parsed.version, "1.3.0");
        assert_eq!(parsed.download_url.as_deref(), Some(url.as_str()));
        assert_eq!(parsed.size, Some(4223281));
        assert_eq!(parsed.sha256.as_deref(), Some(HASH));
        assert!(parsed.page_url.ends_with("/v1.3.0"));
    }

    #[test]
    fn release_avec_empreinte_dans_les_notes() {
        let url = format!("{DOWNLOAD_PREFIX}v1.3.0/GamePulse-Setup.exe");
        let body = format!(
            "- `GamePulse-Portable.exe` : SHA-256 `{}`\n- `GamePulse-Setup.exe` (installateur) : SHA-256 `{HASH}`\n",
            "0".repeat(64)
        );
        let parsed = parse_release(&sample_release(None, &body, &url)).unwrap();
        assert_eq!(parsed.sha256.as_deref(), Some(HASH));
        // Sans empreinte nulle part : pas d'installation automatique possible.
        let parsed = parse_release(&sample_release(None, "rien", &url)).unwrap();
        assert_eq!(parsed.sha256, None);
    }

    #[test]
    fn release_adresse_etrangere_refusee() {
        let json = sample_release(None, "", "https://exemple.org/GamePulse-Setup.exe");
        let parsed = parse_release(&json).unwrap();
        assert_eq!(parsed.download_url, None);
    }

    #[test]
    fn release_illisible() {
        assert!(parse_release("pas du json").is_err());
        assert!(parse_release("{}").is_err());
        assert!(parse_release(r#"{"tag_name":"nimporte quoi"}"#).is_err());
    }

    #[test]
    fn empreinte_sha256_de_windows() {
        assert_eq!(
            sha256_hex(b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            sha256_hex(b"").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }

    #[test]
    fn ligne_de_commande_de_l_installateur() {
        let line = installer_command_line(Path::new(r"C:\Users\Moi Même\Temp\GamePulse-Setup.exe"));
        assert!(line.starts_with("\"ping -n 3 "));
        assert!(line.ends_with("/RELAUNCH=1\""));
        assert!(line.contains(r#""C:\Users\Moi Même\Temp\GamePulse-Setup.exe" /SILENT"#));
        assert!(line.contains("/NORESTART"));
    }

    #[test]
    fn une_version_plus_recente_est_proposee() {
        let mut updates = Updates::new();
        updates.checking = true;
        updates.manual = true;
        updates.tx.send(Event::Checked(Ok(info("99.0.0")))).unwrap();
        updates.poll();
        assert!(!updates.checking());
        assert_eq!(updates.available_version(), Some("99.0.0"));
        assert!(updates.notice().unwrap().contains("99.0.0"));
    }

    #[test]
    fn meme_version_rien_a_signaler() {
        let mut updates = Updates::new();
        updates.manual = true;
        updates
            .tx
            .send(Event::Checked(Ok(info(&current_version()))))
            .unwrap();
        updates.poll();
        assert_eq!(updates.available_version(), None);
        assert!(updates.notice().unwrap().contains("à jour"));
        // Vérification automatique : aucun message.
        let mut updates = Updates::new();
        updates
            .tx
            .send(Event::Checked(Ok(info(&current_version()))))
            .unwrap();
        updates.poll();
        assert!(updates.notice().is_none());
    }

    #[test]
    fn echec_de_verification_silencieux_si_automatique() {
        let mut updates = Updates::new();
        updates
            .tx
            .send(Event::Checked(Err("hors ligne".into())))
            .unwrap();
        updates.poll();
        assert!(updates.notice().is_none());
        assert_eq!(*updates.state(), UpdateState::None);
        let mut updates = Updates::new();
        updates.manual = true;
        updates
            .tx
            .send(Event::Checked(Err("hors ligne".into())))
            .unwrap();
        updates.poll();
        assert!(updates.notice().unwrap().contains("hors ligne"));
    }

    #[test]
    fn telechargement_reussi_puis_installateur_pret() {
        let mut updates = Updates::new();
        updates.state = UpdateState::Downloading(info("99.0.0"), 0);
        updates.tx.send(Event::Progress(40)).unwrap();
        updates.poll();
        assert!(matches!(updates.state(), UpdateState::Downloading(_, 40)));
        updates
            .tx
            .send(Event::Downloaded(Ok(PathBuf::from("x.exe"))))
            .unwrap();
        updates.poll();
        assert_eq!(updates.take_ready(), Some(PathBuf::from("x.exe")));
        assert_eq!(*updates.state(), UpdateState::Installing);
        assert_eq!(updates.take_ready(), None);
    }

    #[test]
    fn telechargement_rate_revient_a_disponible() {
        let mut updates = Updates::new();
        updates.state = UpdateState::Downloading(info("99.0.0"), 12);
        updates
            .tx
            .send(Event::Downloaded(Err("empreinte différente".into())))
            .unwrap();
        updates.poll();
        assert_eq!(updates.available_version(), Some("99.0.0"));
        assert!(updates.notice().unwrap().contains("empreinte"));
    }

    #[test]
    fn telechargement_sans_empreinte_refuse() {
        let mut no_hash = info("99.0.0");
        no_hash.sha256 = None;
        let error = download_installer(&no_hash, &mut |_, _| {}).unwrap_err();
        assert!(error.contains("empreinte"));
        let mut no_url = info("99.0.0");
        no_url.download_url = None;
        assert!(download_installer(&no_url, &mut |_, _| {}).is_err());
    }
}
