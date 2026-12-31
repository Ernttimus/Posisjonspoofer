//! Oppslag på internett, og små hjelpere for filer og tilfeldige koder.

use std::{path::PathBuf, sync::LazyLock, time::Duration};

use serde::Deserialize;

const USER_AGENT: &str = concat!("posisjonspoofer/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD: u64 = 300 * 1024 * 1024;

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .user_agent(USER_AGENT)
        .https_only(true)
        .build()
        .into()
}

/// Beholder det gamle navnet, så lenken til fjernkontrollen fortsatt virker.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("iPhone-posisjon")
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("Windows ga ingen tilfeldige tall");
    bytes
}

/// 128 tilfeldige biter som heksadesimal tekst.
pub fn random_token() -> String {
    random::<16>().iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn random_uuid() -> String {
    let mut b = random::<16>();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b.iter().map(|byte| format!("{byte:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

pub fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut response = agent(300).get(url).call().map_err(|e| e.to_string())?;
    response.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec().map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct Hit {
    display_name: String,
    lat: String,
    lon: String,
}

/// Søk i OpenStreetMap. Treff nær kartutsnittet prioriteres.
pub fn search(query: &str, near: (f64, f64), english: bool) -> Result<Vec<(String, f64, f64)>, String> {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| agent(10));
    let (lat, lon) = near;
    let hits: Vec<Hit> = AGENT
        .get("https://nominatim.openstreetmap.org/search")
        .query("q", query)
        .query("format", "jsonv2")
        .query("limit", "10")
        .query("accept-language", if english { "en,nb,no" } else { "nb,no,en" })
        .query("viewbox", format!("{:.2},{:.2},{:.2},{:.2}", lon - 0.3, lat + 0.15, lon + 0.3, lat - 0.15))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| e.to_string())?;
    Ok(hits
        .into_iter()
        .filter_map(|hit| Some((hit.display_name, hit.lat.parse().ok()?, hit.lon.parse().ok()?)))
        .collect())
}
