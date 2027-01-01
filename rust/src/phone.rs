//! All kontakt med iPhonen: tilkobling, utviklerpakke og simulert posisjon.

use std::{future::Future, path::PathBuf, time::Duration};

use idevice::{
    IdeviceError, IdeviceService, ReadWrite, RsdService,
    amfi::AmfiClient,
    core_device_proxy::CoreDeviceProxy,
    cryptexd::{Cryptex1Assets, CryptexdClient, install_ddi, installed_ddi},
    dvt::{
        message::AuxValue,
        remote_server::{Channel, RemoteServerClient},
    },
    lockdown::LockdownClient,
    mobile_image_mounter::ImageMounter,
    provider::{IdeviceProvider, RsdProvider, UsbmuxdProvider},
    rsd::RsdHandshake,
    usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection, UsbmuxdDevice},
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep, timeout, timeout_at},
};

use serde::{Deserialize, Serialize};

use crate::{
    android,
    app::App,
    drive::Drive,
    net,
    signal::{Fix, Receiver, Signal},
    walk::Walk,
};

const LABEL: &str = "posisjonspoofer";
const KEEPALIVE: Duration = Duration::from_secs(5);
const STEP: Duration = Duration::from_secs(1);
const STICK_STEP: Duration = Duration::from_millis(500);
const DEVICE_CHECK: Duration = Duration::from_secs(2);
const CONNECT_ATTEMPTS: u32 = 3;
const DDI_BUILD: &str = "27C47";
const DDI_FILES: [&str; 5] = [
    "Image.dmg",
    "Image.dmg.trustcache",
    "Image.dmg.cryptex_info",
    "Image.dmg.root_hash",
    "BuildManifest.plist",
];

pub type Position = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Iphone,
    Android,
}

pub enum Command {
    Set(Kind, Position),
    Walk(Kind, Walk),
    /// Ta pause i turen, eller fortsett.
    Pause,
    /// Ny tid fra start til slutt, i minutter.
    Pace(f64),
    /// Joysticken er flyttet.
    Steer,
    /// GPS-signalet er endret.
    Signal,
    Reset,
    /// Koble til uten å endre posisjonen.
    Test(Kind, oneshot::Sender<Result<(), String>>),
    Quit(oneshot::Sender<()>),
}

#[derive(Debug)]
enum Problem {
    /// Noe brukeren kan rette; teksten vises som den er.
    User(String),
    Library(IdeviceError),
    Timeout,
}

impl From<IdeviceError> for Problem {
    fn from(error: IdeviceError) -> Self {
        use IdeviceError as E;
        let text = match &error {
            E::PairingDialogResponsePending | E::UserDeniedPairing | E::InvalidHostID => {
                "Lås opp iPhonen, trykk «Stol på», og prøv igjen."
            }
            E::DeviceLocked | E::PasswordProtected => "Lås opp iPhonen og prøv igjen.",
            E::DeveloperModeNotEnabled => DEVELOPER_MODE,
            E::DeviceNotFound => NO_DEVICE,
            _ => return Problem::Library(error),
        };
        Problem::User(text.into())
    }
}

impl Problem {
    fn text(&self) -> String {
        match self {
            Problem::User(text) => text.clone(),
            Problem::Timeout => {
                "iPhonen svarer ikke. Lås den opp, koble kabelen til på nytt og prøv igjen.".into()
            }
            Problem::Library(error) => format!("Noe gikk galt med iPhonen: {error}"),
        }
    }
}

const NO_DEVICE: &str = "Fant ingen iPhone. Koble den til med USB og lås den opp.";
const NO_PHONE: &str = "Ingen telefon tilkoblet (av, eller kabelen er ute)";
const NO_DRIVER: &str = "Apple-driveren svarer ikke. Åpne iTunes eller installer driveren.";
const DEVELOPER_MODE: &str = "Slå på utviklermodus på iPhonen: Innstillinger → Personvern og sikkerhet → \
    Utviklermodus. Telefonen starter på nytt. Prøv så igjen.";

async fn within<T, E: Into<Problem>>(
    seconds: u64,
    work: impl Future<Output = Result<T, E>>,
) -> Result<T, Problem> {
    match timeout(Duration::from_secs(seconds), work).await {
        Ok(result) => result.map_err(Into::into),
        Err(_) => Err(Problem::Timeout),
    }
}

async fn usb_device() -> Result<(UsbmuxdConnection, Option<UsbmuxdDevice>), Problem> {
    let no_driver = |_| Problem::User(NO_DRIVER.into());
    let mut mux = within(5, UsbmuxdConnection::default()).await.map_err(no_driver)?;
    let devices = within(5, mux.get_devices()).await.map_err(no_driver)?;
    let device = devices.into_iter().find(|d| d.connection_type == Connection::Usb);
    Ok((mux, device))
}

/// En åpen, godkjent økt med telefonen. Parer den først hvis det trengs.
async fn lockdown(mux: &mut UsbmuxdConnection, device: &UsbmuxdDevice, provider: &UsbmuxdProvider) -> Result<LockdownClient, Problem> {
    let mut client = within(10, LockdownClient::connect(provider)).await?;
    if let Ok(pairing) = within(5, provider.get_pairing_file()).await
        && within(10, client.start_session(&pairing)).await.is_ok()
    {
        return Ok(client);
    }
    let mut client = within(10, LockdownClient::connect(provider)).await?;
    let buid = within(5, mux.get_buid()).await?;
    let mut pairing = match within(60, client.pair(net::random_uuid(), buid, None)).await {
        Err(Problem::Timeout) => return Err(IdeviceError::PairingDialogResponsePending.into()),
        other => other?,
    };
    within(10, client.start_session(&pairing)).await?;
    pairing.udid = Some(device.udid.clone());
    within(5, mux.save_pair_record(&device.udid, pairing.serialize()?)).await?;
    Ok(client)
}

async fn text_value(client: &mut LockdownClient, key: &str) -> Result<String, Problem> {
    let value = within(5, client.get_value(Some(key), None)).await?;
    Ok(value.as_string().unwrap_or_default().to_owned())
}

fn parse_version(text: &str) -> (u32, u32) {
    let mut parts = text.split('.').map(|part| part.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// Forbindelsen må holdes i live; iOS går tilbake til ekte GPS når den slippes.
struct Session {
    _tunnel: Box<dyn std::any::Any + Send>,
    server: RemoteServerClient<Box<dyn ReadWrite>>,
}

/// Tjenesten som styrer posisjonen. Bibliotekets egen utgave overser feilsvar fra telefonen.
struct Location<'a>(Channel<'a, Box<dyn ReadWrite>>);

impl<'a> Location<'a> {
    async fn open(server: &'a mut RemoteServerClient<Box<dyn ReadWrite>>) -> Result<Self, IdeviceError> {
        Ok(Self(server.make_channel("com.apple.instruments.server.services.LocationSimulation").await?))
    }

    async fn call(&mut self, method: &str, arguments: Option<Vec<AuxValue>>) -> Result<(), IdeviceError> {
        self.0.call_method(Some(plist::Value::String(method.into())), arguments, true).await?;
        // Kvitteringen er tom når ordren er godtatt, ellers inneholder den feilen
        match self.0.read_message().await?.data {
            None => Ok(()),
            Some(error) => Err(IdeviceError::UnexpectedResponse(format!("telefonen avviste ordren: {error:?}"))),
        }
    }

    async fn set(&mut self, latitude: f64, longitude: f64) -> Result<(), IdeviceError> {
        let arguments = vec![AuxValue::archived_value(latitude), AuxValue::archived_value(longitude)];
        self.call("simulateLocationWithLatitude:longitude:", Some(arguments)).await
    }

    async fn clear(&mut self) -> Result<(), IdeviceError> {
        self.call("stopLocationSimulation", None).await
    }
}

async fn open(app: &App) -> Result<Session, Problem> {
    let (mut mux, device) = usb_device().await?;
    let device = device.ok_or_else(|| Problem::User(NO_DEVICE.into()))?;
    app.busy("Kobler til. Lås opp iPhonen …");
    let provider = device.to_provider(UsbmuxdAddr::default(), LABEL);
    let mut client = lockdown(&mut mux, &device, &provider).await?;
    let version = parse_version(&text_value(&mut client, "ProductVersion").await?);
    if version < (17, 4) {
        return Err(Problem::User("Denne versjonen krever iOS 17.4 eller nyere. Oppdater iPhonen.".into()));
    }
    let mode = within(5, client.get_value(Some("DeveloperModeStatus"), Some("com.apple.security.mac.amfi"))).await?;
    if mode.as_boolean() != Some(true) {
        if let Ok(mut amfi) = within(5, AmfiClient::connect(&provider)).await {
            let _ = within(5, amfi.reveal_developer_mode_option_in_ui()).await;
        }
        return Err(Problem::User(DEVELOPER_MODE.into()));
    }
    let chip = within(5, client.get_value(Some("UniqueChipID"), None)).await?;
    let chip = chip.as_unsigned_integer().unwrap_or_default();

    let proxy = within(15, CoreDeviceProxy::connect(&provider)).await?;
    let port = proxy.tunnel_info().server_rsd_port;
    let mut tunnel = proxy.create_software_tunnel()?.to_async_handle();
    let stream = within(15, tunnel.connect_to_service_port(port)).await?;
    let mut services = within(15, RsdHandshake::new(stream)).await?;
    if prepare_developer_image(app, &mut tunnel, &mut services, version, chip).await? {
        // Tjenestene fra utviklerpakken er først synlige i en ny oversikt
        sleep(Duration::from_secs(2)).await;
        let stream = within(15, tunnel.connect_to_service_port(port)).await?;
        services = within(15, RsdHandshake::new(stream)).await?;
    }
    let mut server = within(15, RemoteServerClient::connect_rsd(&mut tunnel, &mut services)).await?;
    within(10, server.read_message(0)).await?;
    Ok(Session { _tunnel: Box::new(tunnel), server })
}

/// Legg Apples utviklerpakke på telefonen hvis den mangler. Den forsvinner når telefonen starter på nytt.
async fn prepare_developer_image(
    app: &App,
    tunnel: &mut impl RsdProvider,
    services: &mut RsdHandshake,
    version: (u32, u32),
    chip: u64,
) -> Result<bool, Problem> {
    let mut mounter = within(15, ImageMounter::connect_rsd(tunnel, services)).await?;
    match within(10, mounter.lookup_image("Personalized")).await {
        Ok(_) => return Ok(false),
        Err(Problem::Library(IdeviceError::NotFound)) => {}
        Err(other) => return Err(other),
    }
    app.busy("Gjør klar iPhonen. Første gang kan ta noen minutter …");
    if version.0 >= 27 {
        let folder = developer_image("Xcode_iOS_DDI_Cryptex", &DDI_FILES).await?;
        let assets = Cryptex1Assets::load(&folder).await?;
        if let Some(old) = within(15, installed_ddi(tunnel, services)).await? {
            // Installert, men ikke i bruk: må fjernes før den kan legges inn igjen
            let client = within(15, CryptexdClient::connect_rsd(tunnel, services)).await?;
            within(30, client.uninstall(&old.identifier, None)).await?;
        }
        within(300, install_ddi(tunnel, services, &assets)).await?;
    } else {
        let files = [DDI_FILES[0], DDI_FILES[1], DDI_FILES[4]];
        let folder = developer_image("Xcode_iOS_DDI_Personalized", &files).await?;
        let read = |name: &str| {
            std::fs::read(folder.join(name)).map_err(|e| Problem::Library(IdeviceError::Socket(e)))
        };
        let (image, trust, manifest) = (read(files[0])?, read(files[1])?, read(files[2])?);
        within(300, mounter.mount_personalized_rsd(tunnel, services, image, trust, &manifest, None, chip)).await?;
    }
    Ok(true)
}

/// Mappen med utviklerpakken, lastet ned ved første gangs bruk. Apple signerer den, og telefonen sjekker det.
async fn developer_image(kind: &'static str, files: &[&'static str]) -> Result<PathBuf, Problem> {
    let folder = net::data_dir().join(format!("{kind}-{DDI_BUILD}"));
    let (target, files) = (folder.clone(), files.to_vec());
    let work = tokio::task::spawn_blocking(move || -> Result<(), String> {
        if target.is_dir() {
            return Ok(());
        }
        let partial = target.with_extension("del");
        let _ = std::fs::remove_dir_all(&partial);
        std::fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
        for file in files {
            let url = format!(
                "https://raw.githubusercontent.com/doronz88/DeveloperDiskImage/ddi-{DDI_BUILD}/PersonalizedImages/{kind}/{file}"
            );
            std::fs::write(partial.join(file), net::download(&url)?).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&partial, &target).map_err(|e| e.to_string())
    });
    match work.await {
        Ok(Ok(())) => Ok(folder),
        _ => Err(Problem::User("Kunne ikke laste ned utviklerpakken. Sjekk internett og prøv igjen.".into())),
    }
}

async fn open_with_retries(app: &App) -> Result<Session, Problem> {
    let mut attempt = 1;
    loop {
        match open(app).await {
            // iOS bryter av og til forbindelsen mens tjenestene starter
            Err(Problem::Library(_) | Problem::Timeout) if attempt < CONNECT_ATTEMPTS => {
                attempt += 1;
                app.busy("Telefonen brøt forbindelsen. Prøver igjen …");
                sleep(Duration::from_secs(2)).await;
            }
            result => return result,
        }
    }
}

/// Åpen forbindelse til den valgte telefonen.
enum Link<'a> {
    Iphone(Location<'a>),
    Android(android::Session),
}

impl Link<'_> {
    async fn set(&mut self, fix: Option<Fix>) -> Result<(), Problem> {
        match (self, fix) {
            (Link::Iphone(location), Some(Fix { place, .. })) => within(15, location.set(place.0, place.1)).await,
            (Link::Iphone(_), None) => Ok(()),
            (Link::Android(session), fix) => session.set(fix).await.map_err(Problem::User),
        }
    }

    /// Gi telefonen posisjonen, slik signalet er nå.
    async fn update(&mut self, app: &App, receiver: &mut Receiver, goal: &Goal) -> Result<(), Problem> {
        let state = app.snapshot();
        let fix = receiver.receive(goal.position(), state.signal, state.radius, net::random_share);
        self.set(fix).await?;
        app.seen(fix);
        Ok(())
    }

    async fn close(self) {
        match self {
            // Å lukke forbindelsen har uansett samme virkning
            Link::Iphone(mut location) => drop(within(3, location.clear()).await),
            Link::Android(session) => session.close().await,
        }
    }
}

async fn connect_only(app: &App, kind: Kind) -> Result<(), Problem> {
    match kind {
        Kind::Iphone => {
            let mut session = open_with_retries(app).await?;
            within(10, Location::open(&mut session.server)).await?;
        }
        Kind::Android => android::Session::open().await.map_err(Problem::User)?.close().await,
    }
    Ok(())
}

/// Det telefonen skal gjøre: stå stille, gå en tur eller følge joysticken.
enum Goal {
    Stay(Position),
    Walk(Walk),
    Drive(Drive),
}

impl Goal {
    fn position(&self) -> Position {
        match self {
            Goal::Stay(target) => *target,
            Goal::Walk(walk) => walk.position(),
            Goal::Drive(drive) => drive.position(),
        }
    }

    /// Hvor lenge det er til telefonen må få posisjonen på nytt.
    fn wait(&self, kind: Kind, signal: Signal) -> Duration {
        match self {
            Goal::Drive(_) => STICK_STEP,
            // Android kan fjerne testposisjonen når som helst. Da skal den raskt på plass igjen
            _ if kind == Kind::Android => STEP,
            _ if signal == Signal::Jumpy => STEP,
            Goal::Walk(walk) if !walk.paused() => STEP,
            _ => KEEPALIVE,
        }
    }

    fn show(&mut self, app: &App) {
        match self {
            Goal::Stay(target) => app.active(*target),
            Goal::Walk(walk) => {
                walk.start_clock();
                app.walking(walk);
            }
            Goal::Drive(drive) => app.driving(drive.position(), app.velocity().unwrap_or_default()),
        }
    }
}

/// Hold posisjonen, eller gå turen, til vi får en annen beskjed. Gir tilbake kommandoen som avsluttet økten, om noen.
async fn simulate(app: &App, kind: Kind, mut goal: Goal, commands: &mut mpsc::Receiver<Command>) -> Result<Option<Command>, Problem> {
    let mut session;
    let mut link = match kind {
        Kind::Iphone => {
            session = open_with_retries(app).await?;
            Link::Iphone(within(10, Location::open(&mut session.server)).await?)
        }
        Kind::Android => {
            app.busy("Kobler til. Lås opp telefonen …");
            Link::Android(android::Session::open().await.map_err(Problem::User)?)
        }
    };
    let mut receiver = Receiver::new();
    link.update(app, &mut receiver, &goal).await?;
    goal.show(app);
    let next = |goal: &Goal| Instant::now() + goal.wait(kind, app.snapshot().signal);
    let mut due = next(&goal);
    let ending = loop {
        let event = timeout_at(due, commands.recv()).await;
        if let Ok(Some(Command::Steer)) = event {
            // Kommer mange ganger i sekundet, så selve flyttingen følger klokken
            if app.velocity().is_some() && !matches!(goal, Goal::Drive(_)) {
                goal = Goal::Drive(Drive::from(goal.position()));
                due = next(&goal);
            }
            continue;
        }
        match event {
            Ok(Some(Command::Set(new_kind, target))) if new_kind == kind => goal = Goal::Stay(target),
            Ok(Some(Command::Walk(new_kind, walk))) if new_kind == kind => goal = Goal::Walk(walk),
            Ok(Some(Command::Pause)) => {
                if let Goal::Walk(walk) = &mut goal {
                    walk.toggle_pause();
                }
            }
            Ok(Some(Command::Pace(minutes))) => {
                if let Goal::Walk(walk) = &mut goal {
                    walk.set_minutes(minutes);
                }
            }
            Ok(Some(Command::Signal)) | Err(_) => {
                let velocity = app.velocity();
                match &mut goal {
                    Goal::Walk(walk) => walk.advance(),
                    Goal::Drive(drive) => drive.advance(velocity.unwrap_or_default()),
                    Goal::Stay(_) => {}
                }
                link.update(app, &mut receiver, &goal).await.map_err(lost)?;
                let arrived = match &goal {
                    Goal::Walk(walk) => {
                        app.walked(walk);
                        walk.finished()
                    }
                    Goal::Drive(drive) => {
                        app.driving(drive.position(), velocity.unwrap_or_default());
                        velocity.is_none()
                    }
                    Goal::Stay(_) => false,
                };
                if arrived {
                    goal = Goal::Stay(goal.position());
                    goal.show(app);
                }
                due = next(&goal);
                continue;
            }
            Ok(other) => break other,
        }
        link.update(app, &mut receiver, &goal).await.map_err(lost)?;
        goal.show(app);
        due = next(&goal);
    };
    link.close().await;
    Ok(ending)
}

fn lost(problem: Problem) -> Problem {
    match problem {
        Problem::User(_) => problem,
        _ => Problem::User("Mistet kontakten med iPhonen.".into()),
    }
}

pub async fn worker(app: App, mut commands: mpsc::Receiver<Command>) {
    let mut next = None;
    loop {
        let command = match next.take() {
            Some(command) => command,
            None => match commands.recv().await {
                Some(command) => command,
                None => return,
            },
        };
        match command {
            Command::Set(kind, target) => match simulate(&app, kind, Goal::Stay(target), &mut commands).await {
                Ok(ending) => next = ending,
                Err(problem) => app.failed(problem.text()),
            },
            Command::Walk(kind, walk) => match simulate(&app, kind, Goal::Walk(walk), &mut commands).await {
                Ok(ending) => next = ending,
                Err(problem) => app.failed(problem.text()),
            },
            Command::Signal | Command::Steer => {}
            Command::Reset | Command::Pause | Command::Pace(_) => app.idle("Ekte GPS er tilbake."),
            Command::Test(kind, reply) => {
                let _ = reply.send(connect_only(&app, kind).await.map_err(|p| format!("{} ({p:?})", p.text())));
            }
            Command::Quit(done) => {
                let _ = done.send(());
                return;
            }
        }
    }
}

/// Navn og iOS-versjon. Bare lesing; ber aldri om paring.
async fn describe(device: &UsbmuxdDevice) -> Result<String, Problem> {
    let provider = device.to_provider(UsbmuxdAddr::default(), LABEL);
    let mut client = within(5, LockdownClient::connect(&provider)).await?;
    let pairing = within(5, provider.get_pairing_file()).await?;
    within(5, client.start_session(&pairing)).await?;
    let name = text_value(&mut client, "DeviceName").await?;
    Ok(format!("{name} (iOS {})", text_value(&mut client, "ProductVersion").await?))
}

type Known = Option<(String, String)>;

/// Tekst for tilkoblet iPhone, eller hvorfor vi ikke ser noen.
async fn iphone_status(known: &mut Known) -> Result<String, &'static str> {
    let device = usb_device().await.map_err(|_| NO_DRIVER)?.1.ok_or(NO_PHONE)?;
    if known.as_ref().is_none_or(|(udid, _)| *udid != device.udid) {
        *known = describe(&device).await.ok().map(|label| (device.udid.clone(), label));
    }
    Ok(match known {
        Some((_, label)) => label.clone(),
        None => "iPhone (lås opp og trykk «Stol på»)".into(),
    })
}

async fn android_status(known: &mut Known) -> Option<String> {
    let device = android::device().await?;
    if !device.ready {
        *known = None;
        return Some("Android (lås opp og velg «Tillat alltid»)".into());
    }
    if known.as_ref().is_none_or(|(serial, _)| *serial != device.serial) {
        *known = android::describe(&device.serial).await.map(|label| (device.serial.clone(), label));
    }
    Some(known.as_ref().map_or_else(|| "Android-telefon".into(), |(_, label)| label.clone()))
}

/// Følg med på hvilke telefoner som er på og koblet til med USB.
pub async fn watch(app: App) {
    let (mut iphone, mut android) = (None, None);
    loop {
        let (apple, google) = tokio::join!(iphone_status(&mut iphone), android_status(&mut android));
        if apple.is_err() {
            iphone = None;
        }
        if google.is_none() {
            android = None;
        }
        let on_usb = android::phone_on_usb();
        let hint = if google.is_none() { android::hint(on_usb, apple.is_ok()) } else { None };
        // Med en Android-telefon i kabelen er en manglende Apple-driver uviktig
        let missing = apple.as_ref().err().copied().filter(|_| !on_usb).unwrap_or(NO_PHONE);
        let phones = [apple.ok().map(|text| (Kind::Iphone, text)), google.map(|text| (Kind::Android, text))];
        app.phones(phones.into_iter().flatten().collect(), missing, hint);
        sleep(DEVICE_CHECK).await;
    }
}
