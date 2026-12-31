//! Température du processeur.
//!
//! Windows ne donne pas la température des coeurs du processeur sans pilote spécial (qui demande
//! les droits administrateur). Game Pulse n'installe aucun pilote. Il utilise donc deux sources :
//!
//! 1. **Un outil de capteurs déjà lancé** : LibreHardwareMonitor ou OpenHardwareMonitor, avec leur
//!    petit serveur web local activé (port 8085). C'est la vraie température du processeur.
//! 2. **Les zones thermiques ACPI de Windows** : sans droits, sans outil. C'est une température de
//!    la carte mère ou du boîtier du processeur : elle est approximative (parfois presque fixe sur
//!    un PC de bureau). Elle est toujours affichée avec le signe « ~ » et le mot « PC ».
//!
//! Rien ne sort de l'ordinateur : la seule connexion est vers 127.0.0.1 (ce même PC).

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

use serde_json::Value;

/// D'où vient la valeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempSource {
    /// Un outil de capteurs (LibreHardwareMonitor, OpenHardwareMonitor) : température du processeur.
    Sensor,
    /// Zone thermique ACPI de Windows : approximative.
    Acpi,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuTemp {
    pub celsius: f32,
    pub source: TempSource,
}

impl CpuTemp {
    /// « 45 °C » pour un vrai capteur, « ~30 °C » pour une zone ACPI.
    pub fn text(&self) -> String {
        match self.source {
            TempSource::Sensor => format!("{:.0} °C", self.celsius),
            TempSource::Acpi => format!("~{:.0} °C", self.celsius),
        }
    }

    /// Texte sous la jauge CPU : « 45 °C » (vrai capteur) ou « PC ~30 °C » (température
    /// générale du PC donnée par Windows, approximative).
    pub fn label_text(&self) -> String {
        match self.source {
            TempSource::Sensor => self.text(),
            TempSource::Acpi => format!("PC {}", self.text()),
        }
    }

    /// Méme chose pour l'overlay, sans espace avant le « °C ».
    pub fn short_text(&self) -> String {
        match self.source {
            TempSource::Sensor => format!("{:.0}°C", self.celsius),
            TempSource::Acpi => format!("~{:.0}°C", self.celsius),
        }
    }

    /// Titre de la case : on dit clairement quand ce n'est pas la température du processeur.
    pub fn chip_title(&self) -> &'static str {
        match self.source {
            TempSource::Sensor => "TEMP CPU",
            TempSource::Acpi => "TEMP PC",
        }
    }

    pub fn is_sensor(&self) -> bool {
        self.source == TempSource::Sensor
    }
}

/// Plage de températures crédibles (°C). Au-delà, c'est une valeur absurde : on l'ignore.
fn plausible(celsius: f32) -> bool {
    celsius.is_finite() && (1.0..=125.0).contains(&celsius)
}

// ----- outil de capteurs (LibreHardwareMonitor / OpenHardwareMonitor) -----

/// Transforme « 45,0 °C », « 45.0 °C » ou « 113.0 °F » en degrés Celsius.
pub fn parse_celsius(text: &str) -> Option<f32> {
    let trimmed = text.trim();
    let number: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-'))
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let value: f32 = number.parse().ok()?;
    if trimmed.ends_with('F') {
        Some((value - 32.0) * 5.0 / 9.0)
    } else {
        Some(value)
    }
}

/// Parcourt l'arbre JSON de l'outil et garde les températures rangées sous un processeur.
fn collect(node: &Value, in_cpu: bool, in_temp: bool, depth: u32, out: &mut Vec<(String, f32)>) {
    if depth > 12 {
        return;
    }
    let text = node.get("Text").and_then(Value::as_str).unwrap_or("");
    let image = node
        .get("ImageURL")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let in_cpu = in_cpu || image.contains("cpu");
    let in_temp =
        in_temp || text.eq_ignore_ascii_case("temperatures") || image.contains("temperature");
    match node.get("Children").and_then(Value::as_array) {
        Some(children) if !children.is_empty() => {
            for child in children {
                collect(child, in_cpu, in_temp, depth + 1, out);
            }
        }
        _ => {
            if in_cpu && in_temp {
                let value = node
                    .get("Value")
                    .and_then(Value::as_str)
                    .and_then(parse_celsius);
                if let Some(value) = value {
                    out.push((text.to_string(), value));
                }
            }
        }
    }
}

/// Choisit la bonne valeur parmi les températures du processeur : le « Package » d'abord,
/// puis « Tctl/Tdie » (AMD), sinon la plus chaude. Les « distances à TjMax » ne sont pas des
/// températures : elles sont écartées.
pub fn pick_cpu_temperature(readings: &[(String, f32)]) -> Option<f32> {
    let good: Vec<(String, f32)> = readings
        .iter()
        .map(|(name, value)| (name.to_lowercase(), *value))
        .filter(|(name, value)| {
            plausible(*value) && !name.contains("distance") && !name.contains("tjmax")
        })
        .collect();
    let find = |words: &[&str]| {
        good.iter()
            .find(|(name, _)| words.iter().any(|w| name.contains(w)))
            .map(|(_, v)| *v)
    };
    find(&["package"])
        .or_else(|| find(&["tctl", "tdie"]))
        .or_else(|| find(&["core max"]))
        .or_else(|| good.iter().map(|(_, v)| *v).reduce(f32::max))
}

/// Lit la température du processeur dans le texte JSON (`data.json`) de l'outil.
pub fn cpu_temperature_from_json(text: &str) -> Option<f32> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    let root: Value = serde_json::from_str(&text[start..=end]).ok()?;
    let mut readings = Vec::new();
    collect(&root, false, false, 0, &mut readings);
    pick_cpu_temperature(&readings)
}

/// Télécharge `data.json` depuis un serveur local. `None` si rien n'écoute (cas normal).
fn fetch_json(addr: SocketAddr) -> Option<String> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(1500)))
        .ok()?;
    stream
        .set_write_timeout(Some(Duration::from_millis(500)))
        .ok()?;
    stream
        .write_all(b"GET /data.json HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut data = Vec::new();
    // Une erreur de délai n'est pas grave : on garde ce qui est déjà arrivé.
    let _ = (&mut stream).take(4 * 1024 * 1024).read_to_end(&mut data);
    let text = String::from_utf8_lossy(&data).to_string();
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !head.starts_with("HTTP/1.") || !head.contains(" 200") {
        return None;
    }
    Some(body.to_string())
}

/// Température lue auprès d'un outil de capteurs qui tourne sur ce PC.
pub fn read_from_tool(port: u16) -> Option<f32> {
    let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    cpu_temperature_from_json(&fetch_json(addr)?)
}

// ----- zones thermiques ACPI de Windows -----

/// Zone la plus chaude parmi des lectures en kelvins.
pub fn hottest_zone_celsius(kelvins: &[f64]) -> Option<f32> {
    kelvins
        .iter()
        .map(|k| (*k - 273.15) as f32)
        .filter(|c| plausible(*c))
        .reduce(f32::max)
}

#[cfg(windows)]
struct Acpi {
    query: isize,
    counter: isize,
}

#[cfg(windows)]
impl Acpi {
    fn new() -> Option<Self> {
        use crate::gpu_generic::{sys, wide};
        // SAFETY : appels Windows avec des chaînes terminées par un zéro.
        unsafe {
            let mut query: isize = 0;
            if sys::PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter: isize = 0;
            let path = wide(r"\Thermal Zone Information(*)\Temperature");
            if sys::PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                sys::PdhCloseQuery(query);
                return None;
            }
            sys::PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    fn read(&self) -> Option<f32> {
        use crate::gpu_generic::{read_counter, sys};
        // SAFETY : la requête est valide tant que `self` existe.
        unsafe {
            sys::PdhCollectQueryData(self.query);
        }
        let kelvins: Vec<f64> = read_counter(self.counter)
            .into_iter()
            .map(|(_, value)| value)
            .collect();
        hottest_zone_celsius(&kelvins)
    }
}

#[cfg(windows)]
impl Drop for Acpi {
    fn drop(&mut self) {
        use crate::gpu_generic::sys;
        // SAFETY : la requête a été ouverte par `new` et n'est fermée qu'ici.
        unsafe {
            sys::PdhCloseQuery(self.query);
        }
    }
}

#[cfg(not(windows))]
struct Acpi;

#[cfg(not(windows))]
impl Acpi {
    fn new() -> Option<Self> {
        None
    }

    fn read(&self) -> Option<f32> {
        None
    }
}

// ----- lecteur complet -----

/// Les deux outils de capteurs courants écoutent sur ce port par défaut.
const TOOL_PORT: u16 = 8085;
/// Vérification d'un outil déjà trouvé / pas encore trouvé.
const TOOL_CHECK_FOUND: Duration = Duration::from_secs(2);
const TOOL_CHECK_MISSING: Duration = Duration::from_secs(10);

/// Lit la meilleure température disponible : l'outil de capteurs s'il tourne, sinon l'ACPI.
pub struct CpuTempReader {
    acpi: Option<Acpi>,
    tool_port: u16,
    tool_last: Option<f32>,
    next_tool_check: Instant,
}

impl CpuTempReader {
    pub fn new() -> Self {
        Self::with_port(TOOL_PORT)
    }

    pub fn with_port(tool_port: u16) -> Self {
        Self {
            acpi: Acpi::new(),
            tool_port,
            tool_last: None,
            next_tool_check: Instant::now(),
        }
    }

    pub fn read(&mut self) -> Option<CpuTemp> {
        if Instant::now() >= self.next_tool_check {
            self.tool_last = read_from_tool(self.tool_port);
            self.next_tool_check = Instant::now()
                + if self.tool_last.is_some() {
                    TOOL_CHECK_FOUND
                } else {
                    TOOL_CHECK_MISSING
                };
        }
        if let Some(celsius) = self.tool_last {
            return Some(CpuTemp {
                celsius,
                source: TempSource::Sensor,
            });
        }
        self.acpi.as_ref()?.read().map(|celsius| CpuTemp {
            celsius,
            source: TempSource::Acpi,
        })
    }
}

impl Default for CpuTempReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    /// Extrait de ce que renvoie LibreHardwareMonitor (/data.json), avec un décimal à virgule.
    const SAMPLE_JSON: &str = r#"{
      "id": 0, "Text": "Sensor", "Children": [
 { "id": 1, "Text": "PC-AXEL", "ImageURL": "images_icon/computer.png", "Children": [
   { "id": 2, "Text": "Intel Core i7-4790K", "ImageURL": "images_icon/cpu.png", "Children": [
            { "id": 3, "Text": "Load", "ImageURL": "images_icon/load.png", "Children": [
       { "id": 4, "Text": "CPU Total", "Value": "12,0 %" } ] },
     { "id": 5, "Text": "Temperatures", "ImageURL": "images_icon/temperature.png", "Children": [
       { "id": 6, "Text": "Core #1", "Value": "41,0 °C" },
       { "id": 7, "Text": "Core #2", "Value": "43,0 °C" },
       { "id": 8, "Text": "CPU Package", "Value": "44,5 °C" },
       { "id": 9, "Text": "Core #1 Distance to TjMax", "Value": "59,0 °C" } ] }
   ] },
   { "id": 10, "Text": "NVIDIA GeForce GTX 1070", "ImageURL": "images_icon/nvidia.png", "Children": [
     { "id": 11, "Text": "Temperatures", "ImageURL": "images_icon/temperature.png", "Children": [
       { "id": 12, "Text": "GPU Core", "Value": "70,0 °C" } ] }
   ] }
        ] }
      ] }"#;

    #[test]
    fn lecture_des_degres() {
        assert_eq!(parse_celsius("45,0 °C"), Some(45.0));
        assert_eq!(parse_celsius("45.5 °C"), Some(45.5));
        assert_eq!(parse_celsius(" 7 °C "), Some(7.0));
        let fahrenheit = parse_celsius("113,0 °F").unwrap();
        assert!((fahrenheit - 45.0).abs() < 0.01);
        assert_eq!(parse_celsius("abc"), None);
        assert_eq!(parse_celsius(""), None);
    }

    #[test]
    fn package_prefere_et_gpu_ignore() {
        assert_eq!(cpu_temperature_from_json(SAMPLE_JSON), Some(44.5));
    }

    #[test]
    fn amd_tctl_tdie() {
        let readings = vec![
            ("Core #1".to_string(), 50.0),
            ("Core (Tctl/Tdie)".to_string(), 61.0),
            ("CCD1 (Tdie)".to_string(), 58.0),
        ];
        assert_eq!(pick_cpu_temperature(&readings), Some(61.0));
    }

    #[test]
    fn sinon_la_plus_chaude_sans_les_distances() {
        let readings = vec![
            ("Core #1".to_string(), 50.0),
            ("Core #2".to_string(), 57.0),
            ("Core #1 Distance to TjMax".to_string(), 90.0),
        ];
        assert_eq!(pick_cpu_temperature(&readings), Some(57.0));
    }

    #[test]
    fn valeurs_absurdes_ignorees() {
        let readings = vec![
            ("CPU Package".to_string(), 0.0),
            ("Core #1".to_string(), 255.0),
        ];
        assert_eq!(pick_cpu_temperature(&readings), None);
        assert_eq!(pick_cpu_temperature(&[]), None);
    }

    #[test]
    fn json_invalide_ou_sans_processeur() {
        assert_eq!(cpu_temperature_from_json(""), None);
        assert_eq!(cpu_temperature_from_json("pas du json"), None);
        assert_eq!(cpu_temperature_from_json("{}"), None);
        let only_gpu = r#"{"Text":"x","Children":[{"Text":"GPU","ImageURL":"images_icon/nvidia.png","Children":[
     {"Text":"Temperatures","Children":[{"Text":"GPU Core","Value":"70,0 °C"}]}]}]}"#;
        assert_eq!(cpu_temperature_from_json(only_gpu), None);
    }

    #[test]
    fn zones_acpi() {
        // 301 K = 27,85 °C ; 303 K = 29,85 °C : la plus chaude est gardée.
        let celsius = hottest_zone_celsius(&[301.0, 303.0]).unwrap();
        assert!((celsius - 29.85).abs() < 0.01);
        assert_eq!(hottest_zone_celsius(&[]), None);
        assert_eq!(hottest_zone_celsius(&[0.0, 5000.0]), None);
    }

    #[test]
    fn textes_affiches() {
        let sensor = CpuTemp {
            celsius: 44.6,
            source: TempSource::Sensor,
        };
        let acpi = CpuTemp {
            celsius: 29.85,
            source: TempSource::Acpi,
        };
        assert_eq!(sensor.text(), "45 °C");
        assert_eq!(acpi.text(), "~30 °C");
        assert_eq!(sensor.label_text(), "45 °C");
        assert_eq!(acpi.label_text(), "PC ~30 °C");
        assert_eq!(sensor.short_text(), "45°C");
        assert_eq!(acpi.short_text(), "~30°C");
        assert_eq!(sensor.chip_title(), "TEMP CPU");
        assert_eq!(acpi.chip_title(), "TEMP PC");
    }

    /// Faux serveur local qui répond comme l'outil de capteurs.
    fn fake_server(reply: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming().take(3) {
                let Ok(mut stream) = stream else { continue };
                let mut request = [0u8; 512];
                let _ = stream.read(&mut request);
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        port
    }

    #[test]
    fn lecture_par_le_reseau_local() {
        let body: &'static str = Box::leak(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                SAMPLE_JSON.len(),
                SAMPLE_JSON
            )
            .into_boxed_str(),
        );
        let port = fake_server(body);
        assert_eq!(read_from_tool(port), Some(44.5));
        let mut reader = CpuTempReader::with_port(port);
        let temp = reader.read().unwrap();
        assert_eq!(temp.source, TempSource::Sensor);
        assert_eq!(temp.celsius, 44.5);
    }

    #[test]
    fn erreur_http_et_port_ferme() {
        let port = fake_server("HTTP/1.1 404 Not Found\r\n\r\nnon");
        assert_eq!(read_from_tool(port), None);
        // Port où personne n'écoute : réponse immédiate, pas de blocage.
        let closed = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let started = Instant::now();
        assert_eq!(read_from_tool(closed), None);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn sans_outil_la_valeur_est_acpi_ou_absente() {
        let closed = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        let mut reader = CpuTempReader::with_port(closed);
        if let Some(temp) = reader.read() {
            assert_eq!(temp.source, TempSource::Acpi);
            assert!(plausible(temp.celsius));
        }
    }
}
