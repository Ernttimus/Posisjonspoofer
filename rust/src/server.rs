//! Nettsiden som både vinduet og fjernkontrollen bruker.
//!
//! Vinduet når den bare på denne PC-en. Fjernkontrollen har egen port og egen hemmelig kode, og er av til den slås på.

use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    path::PathBuf,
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
use crate::{
    drive::FASTEST,
    signal::{RADIUS, Signal},
    walk::{MINUTES, Trip, Walk},
};

const REMOTE_PORT: u16 = 8765;
// Testbygg åpner aldri noe mot nettverket
const REMOTE_BIND: Ipv4Addr = if cfg!(debug_assertions) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
const MAX_BODY: usize = 1000;
/// Plass til 200 punkter.
const MAX_WALK_BODY: usize = 20_000;
const MAX_FAVORITES: usize = 100;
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

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Favorite {
    name: String,
    lat: f64,
    lon: f64,
}

impl Favorite {
    fn check(mut self) -> Option<Self> {
        self.name = self.name.trim().to_owned();
        Point { lat: self.lat, lon: self.lon }.check()?;
        (1..=60).contains(&self.name.chars().count()).then_some(self)
    }
}

fn favorites_file() -> PathBuf {
    net::data_dir().join("favoritter.json")
}

fn load_favorites(file: &PathBuf) -> Vec<Favorite> {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

struct Shared {
    app: App,
    local_token: String,
    config: Mutex<Config>,
    favorites: Mutex<Vec<Favorite>>,
    favorites_file: PathBuf,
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
            favorites: Mutex::new(load_favorites(&favorites_file())),
            favorites_file: favorites_file(),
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

    fn favorites(&self) -> std::sync::MutexGuard<'_, Vec<Favorite>> {
        self.favorites.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Endre favorittene, og behold de gamle hvis filen ikke kan lagres.
    fn change_favorites(&self, change: impl FnOnce(&mut Vec<Favorite>)) -> Response {
        let mut favorites = self.favorites();
        let mut changed = favorites.clone();
        change(&mut changed);
        if changed.len() > MAX_FAVORITES {
            return error(StatusCode::CONFLICT, "Du har 100 favoritter. Slett en først.");
        }
        let save = || {
            let new = self.favorites_file.with_extension("ny");
            std::fs::create_dir_all(self.favorites_file.parent()?).ok()?;
            std::fs::write(&new, serde_json::to_vec(&changed).ok()?).ok()?;
            std::fs::rename(new, &self.favorites_file).ok()
        };
        if save().is_none() {
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Kunne ikke lagre favoritten.");
        }
        *favorites = changed;
        data(&*favorites)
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

    /// Spør OpenStreetMap, som tillater ett oppslag i sekundet.
    async fn ask_maps<T: Send + 'static>(&self, question: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
        let mut last = self.last_search.lock().await;
        if let Some(last) = *last {
            tokio::time::sleep_until(last + Duration::from_secs(1)).await;
        }
        let result = tokio::task::spawn_blocking(question).await;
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
struct WalkOrder {
    points: Vec<Point>,
    /// Tiden fra start til slutt, én vei.
    minutes: f64,
    trip: Trip,
    #[serde(default)]
    closed: bool,
}

#[derive(Deserialize)]
struct Pace {
    minutes: f64,
}

/// Meter i sekundet.
#[derive(Deserialize)]
struct Steer {
    north: f64,
    east: f64,
}

#[derive(Deserialize)]
struct SignalOrder {
    signal: Signal,
    radius: f64,
}

impl WalkOrder {
    fn check(self) -> Option<Walk> {
        let points = self.points.iter().map(Point::check).collect::<Option<Vec<_>>>()?;
        Walk::new(points, self.minutes, self.trip, self.closed)
    }
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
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
    let limit = if route == "walk" { MAX_WALK_BODY } else { MAX_BODY };
    let Ok(body) = to_bytes(request.into_body(), limit).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "For mye data.");
    };
    let command = match route.as_str() {
        "set" => match serde_json::from_slice::<Point>(&body).ok().and_then(|p| p.check()) {
            Some(target) => Command::Set(shared.app.snapshot().kind, target),
            None => return error(StatusCode::BAD_REQUEST, "Ugyldig posisjon."),
        },
        "walk" => match serde_json::from_slice::<WalkOrder>(&body).ok().and_then(WalkOrder::check) {
            Some(walk) => Command::Walk(shared.app.snapshot().kind, walk),
            None => return error(StatusCode::BAD_REQUEST, "Ugyldig rute. Legg til minst to stopp, og sjekk tiden eller farten."),
        },
        "pause" if shared.app.snapshot().walk.is_some() => Command::Pause,
        "pause" => return error(StatusCode::CONFLICT, "Ingen rute er i gang."),
        "pace" => match serde_json::from_slice::<Pace>(&body) {
            Ok(Pace { minutes }) if !MINUTES.contains(&minutes) => return error(StatusCode::BAD_REQUEST, "Ugyldig fart."),
            Ok(_) if shared.app.snapshot().walk.is_none() => return error(StatusCode::CONFLICT, "Ingen rute er i gang."),
            Ok(Pace { minutes }) => Command::Pace(minutes),
            Err(_) => return error(StatusCode::BAD_REQUEST, "Ugyldig fart."),
        },
        "steer" => {
            return match serde_json::from_slice::<Steer>(&body) {
                Ok(Steer { north, east }) if north.hypot(east) > FASTEST => error(StatusCode::BAD_REQUEST, "Ugyldig fart."),
                Ok(Steer { north, east }) if shared.app.steer((north, east)) => data(json!({"ok": true})),
                Ok(_) => error(StatusCode::CONFLICT, "Sett en posisjon før du bruker joysticken."),
                Err(_) => error(StatusCode::BAD_REQUEST, "Ugyldig fart."),
            };
        }
        "favorites/add" | "favorites/remove" => {
            let Some(favorite) = serde_json::from_slice::<Favorite>(&body).ok().and_then(Favorite::check) else {
                return error(StatusCode::BAD_REQUEST, "Skriv et navn på 1 til 60 tegn.");
            };
            return shared.change_favorites(|list| {
                list.retain(|other| *other != favorite);
                if route == "favorites/add" {
                    list.push(favorite);
                    list.sort_by_key(|favorite| favorite.name.to_lowercase());
                }
            });
        }
        "reset" => Command::Reset,
        "device" => {
            return match serde_json::from_slice::<Kind>(&body) {
                Ok(kind) if shared.app.choose(kind) => data(json!({"ok": true})),
                Ok(_) => error(StatusCode::CONFLICT, "Trykk «Ekte GPS» før du bytter telefon."),
                Err(_) => error(StatusCode::BAD_REQUEST, "Ukjent telefon."),
            };
        }
        "signal" => {
            return match serde_json::from_slice::<SignalOrder>(&body) {
                Ok(order) if !RADIUS.contains(&order.radius) => error(StatusCode::BAD_REQUEST, "Ukjent signal."),
                Ok(order) if shared.app.choose_signal(order.signal, order.radius) => data(json!({"ok": true})),
                Ok(_) => error(StatusCode::CONFLICT, "iPhone kan ikke miste signalet."),
                Err(_) => error(StatusCode::BAD_REQUEST, "Ukjent signal."),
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
        "favorites" => return Some(data(&*site.shared.favorites())),
        "qr.svg" if site.local => {
            let code = qrcode::QrCode::new(site.shared.remote_url()).ok()?;
            let image = code.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build();
            return Some(reply(StatusCode::OK, "image/svg+xml", image));
        }
        "street" => {
            let place = Query::<SearchQuery>::try_from_uri(uri).ok().and_then(|Query(s)| Some((Point { lat: s.lat, lon: s.lon }.check()?, s.language)));
            let Some((place, language)) = place else {
                return Some(error(StatusCode::BAD_REQUEST, "Ugyldig posisjon."));
            };
            return Some(match site.shared.ask_maps(move || net::street(place, language == Some(Language::En))).await {
                Ok(name) => data(name),
                Err(_) => error(StatusCode::BAD_GATEWAY, "Søket feilet. Sjekk at PC-en har internett."),
            });
        }
        "search" => {
            let query = Query::<SearchQuery>::try_from_uri(uri).ok();
            let valid = query.and_then(|Query(s)| Some((s.q, Point { lat: s.lat, lon: s.lon }.check()?, s.language.unwrap_or(Language::Nb))));
            let Some((text, near, language)) = valid.filter(|(text, ..)| !text.is_empty()) else {
                return Some(error(StatusCode::BAD_REQUEST, "Ugyldig søk."));
            };
            let text: String = text.chars().take(200).collect();
            return Some(match site.shared.ask_maps(move || net::search(&text, near, language == Language::En)).await {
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
            favorites: Default::default(),
            favorites_file: std::env::temp_dir().join(format!("posisjonspoofer-test-{}", net::random_token())).join("favoritter.json"),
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
    async fn starts_and_pauses_walks() {
        let (site, mut commands) = site(true, false);
        let (walk, pause) = (format!("/{TOKEN}/walk"), format!("/{TOKEN}/pause"));
        let way = r#"[{"lat":59,"lon":10},{"lat":59.01,"lon":10}]"#;
        let order = |points: &str, minutes: &str, trip: &str| format!(r#"{{"points":{points},"minutes":{minutes},"trip":"{trip}"}}"#);
        for body in [order("[]", "5", "once"), order(way, "0", "once"), order(way, "5", "fly"), order(r#"[{"lat":59,"lon":10},{"lat":91,"lon":10}]"#, "5", "once")] {
            assert_eq!(status(&site, "POST", &walk, &body).await, 400, "{body}");
        }
        assert_eq!(status(&site, "POST", &pause, "{}").await, 409, "ingen tur");
        assert!(commands.try_recv().is_err());
        assert_eq!(status(&site, "POST", &walk, &order(way, "5", "return")).await, 200);
        let Ok(Command::Walk(Kind::Iphone, tour)) = commands.try_recv() else { panic!("ingen tur") };
        site.shared.app.walking(&tour);
        assert_eq!(status(&site, "POST", &pause, "{}").await, 200);
        assert!(matches!(commands.try_recv(), Ok(Command::Pause)));
        let longest = format!("[{}]", vec![r#"{"lat":-59.123456789012345,"lon":-170.12345678901234}"#; 200].join(","));
        assert_eq!(status(&site, "POST", &walk, &order(&longest, "5", "once")).await, 400, "får plass, men er null meter lang");
    }

    #[tokio::test]
    async fn steers_only_while_a_position_is_used() {
        let (site, mut commands) = site(false, true);
        let steer = format!("/{TOKEN}/steer");
        assert_eq!(status(&site, "POST", &steer, r#"{"north":1,"east":0}"#).await, 409);
        site.shared.app.active((59.0, 10.0));
        for body in [r#"{"north":300,"east":0}"#, r#"{"north":1}"#, r#"{"north":1e999,"east":0}"#] {
            assert_eq!(status(&site, "POST", &steer, body).await, 400, "{body}");
        }
        assert_eq!(site.shared.app.velocity(), None);
        assert_eq!(status(&site, "POST", &steer, r#"{"north":1.5,"east":-2}"#).await, 200);
        assert!(matches!(commands.try_recv(), Ok(Command::Steer)));
        assert_eq!(site.shared.app.velocity(), Some((1.5, -2.0)));
        assert_eq!(status(&site, "POST", &steer, r#"{"north":0,"east":0}"#).await, 200);
        assert_eq!(site.shared.app.velocity(), None, "sluppet");
    }

    #[tokio::test]
    async fn changes_pace_only_during_a_walk() {
        let (site, mut commands) = site(true, false);
        let pace = format!("/{TOKEN}/pace");
        assert_eq!(status(&site, "POST", &pace, r#"{"minutes":5}"#).await, 409);
        let walk = Walk::new(vec![(59.0, 10.0), (59.01, 10.0)], 5.0, Trip::Once, false).unwrap();
        site.shared.app.walking(&walk);
        assert_eq!(status(&site, "POST", &pace, r#"{"minutes":0}"#).await, 400);
        assert_eq!(status(&site, "POST", &pace, r#"{"minutes":2.5}"#).await, 200);
        assert!(matches!(commands.try_recv(), Ok(Command::Pace(minutes)) if minutes == 2.5));
    }

    #[tokio::test]
    async fn saves_and_removes_favorites() {
        let (site, _commands) = site(true, false);
        let (add, remove) = (format!("/{TOKEN}/favorites/add"), format!("/{TOKEN}/favorites/remove"));
        for name in ["Å hjem", " Jobb "] {
            assert_eq!(status(&site, "POST", &add, &json!({"name": name, "lat": 59.5, "lon": 10.5}).to_string()).await, 200);
        }
        for body in [json!({"name": " ", "lat": 1, "lon": 1}), json!({"name": "x".repeat(61), "lat": 1, "lon": 1}), json!({"name": "x", "lat": 91, "lon": 1})] {
            assert_eq!(status(&site, "POST", &add, &body.to_string()).await, 400);
        }
        let names = |list: Vec<Favorite>| list.into_iter().map(|favorite| favorite.name).collect::<Vec<_>>();
        let file = &site.shared.favorites_file;
        assert_eq!(names(load_favorites(file)), ["Jobb", "Å hjem"], "lagret på disk");
        assert_eq!(status(&site, "POST", &remove, r#"{"name":"Jobb","lat":59.5,"lon":10.5}"#).await, 200);
        assert_eq!(names(load_favorites(file)), ["Å hjem"]);
        for number in 1..MAX_FAVORITES {
            assert_eq!(status(&site, "POST", &add, &json!({"name": number.to_string(), "lat": 1, "lon": 1}).to_string()).await, 200);
        }
        assert_eq!(status(&site, "POST", &add, r#"{"name":"for mange","lat":1,"lon":1}"#).await, 409);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[tokio::test]
    async fn rejects_invalid_lookups() {
        let (site, _commands) = site(true, false);
        for path in ["street", "street?lat=91&lon=0", "street?lat=x&lon=0", "search?lat=59&lon=10", "search?q=&lat=59&lon=10"] {
            assert_eq!(status(&site, "GET", &format!("/{TOKEN}/{path}"), "").await, 400, "{path}");
        }
    }

    #[tokio::test]
    async fn changes_the_signal_without_blocking_buttons() {
        let (site, mut commands) = site(false, true);
        let signal = format!("/{TOKEN}/signal");
        assert_eq!(status(&site, "POST", &signal, r#"{"signal":"lost","radius":500}"#).await, 409, "iPhone");
        for body in [r#"{"signal":"frozen","radius":500}"#, r#"{"signal":"jumpy","radius":1}"#, r#"{"signal":"jumpy"}"#] {
            assert_eq!(status(&site, "POST", &signal, body).await, 400, "{body}");
        }
        assert!(commands.try_recv().is_err());
        assert_eq!(status(&site, "POST", &signal, r#"{"signal":"jumpy","radius":2000}"#).await, 200);
        assert!(matches!(commands.try_recv(), Ok(Command::Signal)));
        let state = site.shared.app.snapshot();
        assert_eq!((state.signal, state.radius, state.status.0), (Signal::Jumpy, 2000.0, "idle"));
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
