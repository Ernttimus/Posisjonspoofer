//! Oppslag på internett, og små hjelpere for filer og tilfeldige koder.

use std::{collections::HashMap, path::PathBuf, sync::LazyLock, time::Duration};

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
/// Et tilfeldig tall fra 0 til 1.
pub fn random_share() -> f64 {
    f64::from(u32::from_le_bytes(random())) / f64::from(u32::MAX)
}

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

static MAPS: LazyLock<ureq::Agent> = LazyLock::new(|| agent(10));

fn languages(english: bool) -> &'static str {
    if english { "en,nb,no" } else { "nb,no,en" }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Found {
    name: String,
    address: HashMap<String, String>,
}

impl Found {
    /// «Storgata 28B», eller navnet på stedet der det ikke er noen gate.
    fn street(&self) -> Option<String> {
        let part = |key: &str| self.address.get(key).map(String::as_str).filter(|text| !text.is_empty());
        let road = ["road", "pedestrian", "footway", "path", "cycleway"].into_iter().find_map(part);
        let number_first = matches!(part("country_code"), Some("us" | "ca" | "gb" | "ie" | "au" | "nz" | "fr"));
        let name = match (road, part("house_number")) {
            (Some(road), Some(number)) if number_first => format!("{number} {road}"),
            (Some(road), Some(number)) => format!("{road} {number}"),
            (Some(road), None) => road.to_owned(),
            _ if !self.name.is_empty() => self.name.clone(),
            _ => ["neighbourhood", "suburb", "village", "town", "city", "municipality"].into_iter().find_map(part)?.to_owned(),
        };
        Some(name.chars().take(60).collect())
    }
}

/// Gatenavnet på et sted. Tomt der OpenStreetMap ikke kjenner noe, som ute på havet.
pub fn street((lat, lon): (f64, f64), english: bool) -> Result<String, String> {
    let found: Found = MAPS
        .get("https://nominatim.openstreetmap.org/reverse")
        .query("lat", format!("{lat:.5}"))
        .query("lon", format!("{lon:.5}"))
        .query("format", "jsonv2")
        .query("zoom", "18")
        .query("accept-language", languages(english))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| e.to_string())?;
    Ok(found.street().unwrap_or_default())
}

/// Søk i OpenStreetMap. Treff nær kartutsnittet prioriteres.
pub fn search(query: &str, near: (f64, f64), english: bool) -> Result<Vec<(String, f64, f64)>, String> {
    let (lat, lon) = near;
    let hits: Vec<Hit> = MAPS
        .get("https://nominatim.openstreetmap.org/search")
        .query("q", query)
        .query("format", "jsonv2")
        .query("limit", "10")
        .query("accept-language", languages(english))
        .query("viewbox", format!("{:.2},{:.2},{:.2},{:.2}", lon - 0.3, lat + 0.15, lon + 0.3, lat - 0.15))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| e.to_string())?;
    Ok(hits
        .into_iter()
        .filter_map(|hit| Some((hit.display_name, hit.lat.parse().ok()?, hit.lon.parse().ok()?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn street(json: &str) -> Option<String> {
        serde_json::from_str::<Found>(json).unwrap().street()
    }

    #[test]
    fn names_the_street() {
        assert_eq!(street(r#"{"name":"Kiwi","address":{"road":"Storgata","house_number":"28B","country_code":"no"}}"#).unwrap(), "Storgata 28B");
        assert_eq!(street(r#"{"name":"","address":{"road":"Broadway","house_number":"1560","country_code":"us"}}"#).unwrap(), "1560 Broadway");
        assert_eq!(street(r#"{"address":{"road":"Storgata"}}"#).unwrap(), "Storgata");
        assert_eq!(street(r#"{"name":"Sognsvann","address":{"city":"Oslo"}}"#).unwrap(), "Sognsvann");
        assert_eq!(street(r#"{"name":"","address":{"city":"Oslo"}}"#).unwrap(), "Oslo");
        assert_eq!(street(r#"{"error":"Unable to geocode"}"#), None);
    }
}
