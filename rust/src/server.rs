//! Nettsiden som både vinduet og fjernkontrollen bruker.
//!
//! Vinduet når den bare på denne PC-en. Fjernkontrollen har egen port og egen hemmelig kode, og er av til den slås på.

use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Query, Request, State},
    http::{Method, StatusCode, Uri, header},
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::JoinHandle, time::Instant};

use crate::{
    app::App,
    net,
    phone::{Command, Kind},
};

const REMOTE_PORT: u16 = 8765;
// Testbygg åpner aldri noe mot nettverket
const REMOTE_BIND: Ipv4Addr = if cfg!(debug_assertions) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
const MAX_BODY: usize = 1000;
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: https://tile.openstreetmap.org https://server.arcgisonline.com; \
    connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    Nb,
    En,
}

#[derive(Serialize, Deserialize)]
struct Config {
    token: String,
    enabled: bool,
    /// Valgt språk i vinduet. Uten valg brukes engelsk.
    #[serde(default)]
    language: Option<Language>,
}

impl Config {
    fn load() -> Self {
        std::fs::read(net::data_dir().join("fjernkontroll.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Config>(&bytes).ok())
            .filter(|config| config.token.len() == 32 && config.token.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or_else(|| Config { token: net::random_token(), enabled: false, language: None })
    }

    fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(net::data_dir())?;
        std::fs::write(net::data_dir().join("fjernkontroll.json"), serde_json::to_vec(self)?)
    }
}

struct Shared {
    app: App,
    local_token: String,
    config: Mutex<Config>,
    listener: tokio::sync::Mutex<Option<JoinHandle<()>>>,
    last_search: tokio::sync::Mutex<Option<Instant>>,
}

#[derive(Clone)]
struct Site {
    shared: Arc<Shared>,
    local: bool,
}

#[derive(Clone)]
pub struct Server(Arc<Shared>);

impl Server {
    pub fn new(app: App) -> Self {
        Self(Arc::new(Shared {
            app,
            local_token: net::random_token(),
            config: Mutex::new(Config::load()),
            listener: Default::default(),
            last_search: Default::default(),
        }))
    }

    /// Start siden til vinduet, og gi adressen.
    pub async fn start(&self) -> std::io::Result<String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let url = format!("http://{}/{}/", listener.local_addr()?, self.0.local_token);
        tokio::spawn(serve(listener, Site { shared: self.0.clone(), local: true }));
        if self.0.enabled() {
            let _ = self.0.start_remote().await;
        }
        Ok(url)
    }
}

// Fast type, siden siden selv kan starte fjernkontrollen med samme funksjon
fn serve(listener: TcpListener, site: Site) -> Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async move {
        let _ = axum::serve(listener, Router::new().fallback(handle).with_state(site)).await;
    })
}

/// Adressen PC-en bruker på nettverket. Sender ingen data.
fn lan_address() -> Ipv4Addr {
    let find = || {
        let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        probe.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
        match probe.local_addr().ok()? {
            SocketAddr::V4(address) => Some(*address.ip()),
            SocketAddr::V6(_) => None,
        }
    };
    find().unwrap_or(Ipv4Addr::LOCALHOST)
}

impl Shared {
    fn config(&self) -> std::sync::MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn enabled(&self) -> bool {
        self.config().enabled
    }

    fn remote_url(&self) -> String {
        format!("http://{}:{REMOTE_PORT}/{}/", lan_address(), self.config().token)
    }

    async fn start_remote(self: &Arc<Self>) -> std::io::Result<()> {
        let mut running = self.listener.lock().await;
        if running.is_none() {
            let listener = TcpListener::bind((REMOTE_BIND, REMOTE_PORT)).await?;
            *running = Some(tokio::spawn(serve(listener, Site { shared: self.clone(), local: false })));
        }
        Ok(())
    }

    async fn switch_remote(self: &Arc<Self>, on: bool) -> Value {
        if on {
            if self.start_remote().await.is_err() {
                return json!({"error": "Fjernkontrollen kunne ikke starte. Er programmet åpent to ganger?"});
            }
        } else if let Some(task) = self.listener.lock().await.take() {
            task.abort();
        }
        let mut config = self.config();
        config.enabled = on; // åpne forbindelser avvises også når denne er av
        let saved = config.save().is_ok();
        drop(config);
        json!({"enabled": on, "saved": saved, "url": on.then(|| self.remote_url())})
    }

    async fn search(&self, query: String, near: (f64, f64), language: Language) -> Result<Vec<(String, f64, f64)>, String> {
        // OpenStreetMap tillater ett søk i sekundet
        let mut last = self.last_search.lock().await;
        if let Some(last) = *last {
            tokio::time::sleep_until(last + Duration::from_secs(1)).await;
        }
        let result = tokio::task::spawn_blocking(move || net::search(&query, near, language == Language::En)).await;
        *last = Some(Instant::now());
        result.unwrap_or_else(|e| Err(e.to_string()))
    }
}

fn reply(code: StatusCode, kind: &str, body: impl Into<Body>) -> Response {
    Response::builder()
        .status(code)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // Kartserverne krever avsender, men skal aldri se den hemmelige lenken
        .header(header::REFERRER_POLICY, "strict-origin")
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .body(body.into())
        .expect("gyldige overskrifter")
}

fn data(value: impl Serialize) -> Response {
    reply(StatusCode::OK, "application/json", serde_json::to_vec(&value).unwrap_or_default())
}

fn error(code: StatusCode, text: &str) -> Response {
    reply(code, "application/json", json!({"error": text}).to_string())
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |sum, (x, y)| sum | (x ^ y)) == 0
}

#[derive(Deserialize)]
struct Point {
    lat: f64,
    lon: f64,
}

impl Point {
    fn check(&self) -> Option<(f64, f64)> {
        ((-90.0..=90.0).contains(&self.lat) && (-180.0..=180.0).contains(&self.lon)).then_some((self.lat, self.lon))
    }
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    lat: f64,
    lon: f64,
    language: Option<Language>,
}

async fn handle(State(site): State<Site>, request: Request) -> Response {
    let shared = &site.shared;
    let missing = || error(StatusCode::NOT_FOUND, "Finnes ikke.");
    let path = request.uri().path().to_owned();
    let Some((token, route)) = path.trim_start_matches('/').split_once('/') else { return missing() };
    let allowed = if site.local {
        same(token, &shared.local_token)
    } else {
        let config = shared.config();
        config.enabled && same(token, &config.token)
    };
    if !allowed {
        return missing();
    }
    if request.method() == Method::GET {
        return get(&site, route, request.uri()).await.unwrap_or_else(missing);
    }
    if request.method() != Method::POST {
        return missing();
    }
    let route = route.to_owned();
    let Ok(body) = to_bytes(request.into_body(), MAX_BODY).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "For mye data.");
    };
    let command = match route.as_str() {
        "set" => match serde_json::from_slice::<Point>(&body).ok().and_then(|p| p.check()) {
            Some(target) => Command::Set(shared.app.snapshot().kind, target),
            None => return error(StatusCode::BAD_REQUEST, "Ugyldig posisjon."),
        },
        "reset" => Command::Reset,
        "device" => {
            return match serde_json::from_slice::<Kind>(&body) {
                Ok(kind) if shared.app.choose(kind) => data(json!({"ok": true})),
                Ok(_) => error(StatusCode::CONFLICT, "Trykk «Ekte GPS» før du bytter telefon."),
                Err(_) => error(StatusCode::BAD_REQUEST, "Ukjent telefon."),
            };
        }
        "language" if site.local => {
            let Ok(language) = serde_json::from_slice::<Language>(&body) else {
                return error(StatusCode::BAD_REQUEST, "Ukjent språk.");
            };
            let mut config = shared.config();
            config.language = Some(language);
            return data(json!({"saved": config.save().is_ok()}));
        }
        "remote/on" if site.local => return data(shared.switch_remote(true).await),
        "remote/off" if site.local => return data(shared.switch_remote(false).await),
        _ => return missing(),
    };
    if shared.app.order(command) {
        data(json!({"ok": true}))
    } else {
        error(StatusCode::CONFLICT, "Programmet er opptatt. Prøv igjen om litt.")
    }
}

async fn get(site: &Site, route: &str, uri: &Uri) -> Option<Response> {
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    const PNG: &str = "image/png";
    let (kind, body): (&str, &'static [u8]) = match route {
        "" if site.local => {
            let language = match site.shared.config().language {
                Some(Language::Nb) => "nb",
                Some(Language::En) => "en",
                None => "",
            };
            let page = include_str!("../web/window.html")
                .replacen("data-language=\"\"", &format!("data-language=\"{language}\""), 1);
            return Some(reply(StatusCode::OK, "text/html; charset=utf-8", page));
        }
        "" => ("text/html; charset=utf-8", include_bytes!("../web/remote.html")),
        "lang.js" => (JS, include_bytes!("../web/lang.js")),
        "app.js" => (JS, include_bytes!("../web/app.js")),
        "app.css" => (CSS, include_bytes!("../web/app.css")),
        "leaflet.js" => (JS, include_bytes!("../web/leaflet.js")),
        "leaflet.css" => (CSS, include_bytes!("../web/leaflet.css")),
        "icon.png" => (PNG, include_bytes!("../web/icon.png")),
        "marker-icon.png" => (PNG, include_bytes!("../web/marker-icon.png")),
        "marker-icon-2x.png" => (PNG, include_bytes!("../web/marker-icon-2x.png")),
        "marker-shadow.png" => (PNG, include_bytes!("../web/marker-shadow.png")),
        "state" => return Some(data(site.shared.app.snapshot())),
        "qr.svg" if site.local => {
            let code = qrcode::QrCode::new(site.shared.remote_url()).ok()?;
            let image = code.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build();
            return Some(reply(StatusCode::OK, "image/svg+xml", image));
        }
        "search" => {
            let query = Query::<SearchQuery>::try_from_uri(uri).ok();
            let valid = query.and_then(|Query(s)| Some((s.q, Point { lat: s.lat, lon: s.lon }.check()?, s.language.unwrap_or(Language::Nb))));
            let Some((text, near, language)) = valid else {
                return Some(error(StatusCode::BAD_REQUEST, "Ugyldig søk."));
            };
            return Some(match site.shared.search(text.chars().take(200).collect(), near, language).await {
                Ok(hits) => data(hits),
                Err(_) => error(StatusCode::BAD_GATEWAY, "Søket feilet. Sjekk at PC-en har internett."),
            });
        }
        _ => return None,
    };
    Some(reply(StatusCode::OK, kind, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn site(local: bool, enabled: bool) -> (Site, tokio::sync::mpsc::Receiver<Command>) {
        let (app, commands) = App::new();
        let shared = Shared {
            app,
            local_token: TOKEN.into(),
            config: Mutex::new(Config { token: TOKEN.into(), enabled, language: None }),
            listener: Default::default(),
            last_search: Default::default(),
        };
        (Site { shared: Arc::new(shared), local }, commands)
    }

    async fn status(site: &Site, method: &str, path: &str, body: &str) -> u16 {
        let request = Request::builder().method(method).uri(path).body(Body::from(body.to_owned())).unwrap();
        handle(State(site.clone()), request).await.status().as_u16()
    }

    #[tokio::test]
    async fn rejects_wrong_or_missing_token() {
        let (site, _commands) = site(false, true);
        for path in ["/", "/state", "/x/state", "/0123456789abcdef0123456789abcdeF/state", "//state"] {
            assert_eq!(status(&site, "GET", path, "").await, 404, "{path}");
        }
        assert_eq!(status(&site, "GET", &format!("/{TOKEN}/state"), "").await, 200);
    }

    #[tokio::test]
    async fn remote_is_dead_when_switched_off() {
        let (site, mut commands) = site(false, false);
        assert_eq!(status(&site, "GET", &format!("/{TOKEN}/state"), "").await, 404);
        assert_eq!(status(&site, "POST", &format!("/{TOKEN}/set"), r#"{"lat":1,"lon":2}"#).await, 404);
        assert!(commands.try_recv().is_err());
    }

    #[tokio::test]
    async fn only_the_window_can_manage_the_remote() {
        let (site, _commands) = site(false, true);
        for (method, route) in [("POST", "remote/on"), ("POST", "remote/off"), ("POST", "language"), ("GET", "qr.svg"), ("PUT", "set")] {
            assert_eq!(status(&site, method, &format!("/{TOKEN}/{route}"), "{}").await, 404, "{route}");
        }
    }

    #[tokio::test]
    async fn window_opens_in_the_chosen_language() {
        let (site, _commands) = site(true, false);
        for (choice, expected) in [(None, ""), (Some(Language::En), "en"), (Some(Language::Nb), "nb")] {
            site.shared.config().language = choice;
            let request = Request::builder().uri(format!("/{TOKEN}/")).body(Body::empty()).unwrap();
            let page = to_bytes(handle(State(site.clone()), request).await.into_body(), 100_000).await.unwrap();
            assert!(String::from_utf8_lossy(&page).contains(&format!("data-language=\"{expected}\"")));
        }
        assert_eq!(status(&site, "POST", &format!("/{TOKEN}/language"), "\"xx\"").await, 400);
    }

    #[test]
    fn reads_settings_saved_before_languages_existed() {
        let config: Config = serde_json::from_str(r#"{"token":"x","enabled":true}"#).unwrap();
        assert!(config.enabled && config.language.is_none());
    }

    #[tokio::test]
    async fn rejects_bad_positions() {
        let (site, mut commands) = site(true, false);
        let set = format!("/{TOKEN}/set");
        for body in ["", "[]", "{}", r#"{"lat":91,"lon":0}"#, r#"{"lat":0,"lon":-181}"#, r#"{"lat":NaN,"lon":0}"#, r#"{"lat":"1","lon":0}"#] {
            assert_eq!(status(&site, "POST", &set, body).await, 400, "{body}");
        }
        assert_eq!(status(&site, "POST", &set, &"x".repeat(1001)).await, 413);
        assert!(commands.try_recv().is_err());
    }

    #[tokio::test]
    async fn sends_one_command_at_a_time() {
        let (site, mut commands) = site(true, false);
        let set = format!("/{TOKEN}/set");
        assert_eq!(status(&site, "POST", &set, r#"{"lat":59.9,"lon":10.7}"#).await, 200);
        assert_eq!(status(&site, "POST", &set, r#"{"lat":1,"lon":2}"#).await, 409);
        assert!(matches!(commands.try_recv(), Ok(Command::Set(Kind::Iphone, (59.9, 10.7)))));
        assert!(commands.try_recv().is_err());
        site.shared.app.active((59.9, 10.7));
        assert_eq!(status(&site, "POST", &format!("/{TOKEN}/reset"), "{}").await, 200);
        assert!(matches!(commands.try_recv(), Ok(Command::Reset)));
    }
}
