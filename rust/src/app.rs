//! Tilstanden som telefonarbeideren, vinduet og fjernkontrollen deler.

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use serde::Serialize;
use tokio::sync::mpsc;

use crate::{
    drive::Velocity,
    phone::{Command, Kind, Position},
    signal::{Fix, Signal},
    walk::Walk,
};

/// Så lenge gjelder siste beskjed fra joysticken. Forsvinner fjernkontrollen, stopper telefonen.
const STICK_MEMORY: Duration = Duration::from_secs(2);

/// Turen som er i gang.
#[derive(Clone, Serialize)]
pub struct Tour {
    pub points: Vec<Position>,
    pub closed: bool,
    pub paused: bool,
}

#[derive(Clone, Serialize)]
pub struct State {
    pub device: (&'static str, String),
    pub status: (&'static str, String),
    pub simulating: bool,
    pub target: Option<Position>,
    pub walk: Option<Tour>,
    pub signal: Signal,
    /// Området posisjonen hopper i, som radius i meter.
    pub radius: f64,
    /// Det telefonen sist fikk vite. Tomt når signalet er borte.
    pub seen: Option<Fix>,
    #[serde(skip)]
    stick: Option<(Velocity, Instant)>,
    /// Tilkoblede telefoner, og den som styres.
    pub phones: Vec<(Kind, String)>,
    pub kind: Kind,
    /// Hvorfor en Android-telefon ikke blir funnet.
    pub hint: Option<&'static str>,
}

impl State {
    fn show_device(&mut self, missing: &str) {
        if self.kind == Kind::Iphone && self.signal == Signal::Lost {
            self.signal = Signal::Good; // iPhone kan ikke miste signalet
        }
        self.device = match self.phones.iter().find(|(kind, _)| *kind == self.kind) {
            Some((_, text)) => ("active", format!("Tilkoblet: {text}")),
            None => ("error", missing.into()),
        };
    }
}

#[derive(Clone)]
pub struct App {
    state: Arc<Mutex<State>>,
    commands: mpsc::Sender<Command>,
}

impl App {
    pub fn new() -> (Self, mpsc::Receiver<Command>) {
        let (commands, receiver) = mpsc::channel(8);
        let state = State {
            device: ("busy", "Ser etter telefon …".into()),
            status: ("idle", "Søk eller trykk i kartet for å velge sted.".into()),
            simulating: false,
            target: None,
            walk: None,
            signal: Signal::Good,
            radius: 500.0,
            seen: None,
            stick: None,
            phones: Vec::new(),
            kind: Kind::Iphone,
            hint: None,
        };
        (Self { state: Arc::new(Mutex::new(state)), commands }, receiver)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn snapshot(&self) -> State {
        self.lock().clone()
    }

    /// Send en ordre fra en knapp. Gir `false` hvis programmet allerede er opptatt.
    pub fn order(&self, command: Command) -> bool {
        let mut state = self.lock();
        if state.status.0 == "busy" || self.commands.try_send(command).is_err() {
            return false;
        }
        state.status = ("busy", "Et øyeblikk …".into());
        true
    }

    pub async fn send(&self, command: Command) {
        let _ = self.commands.send(command).await;
    }

    /// Oppdater hvilke telefoner som er koblet til. Bytter aldri telefon midt i en simulering.
    pub fn phones(&self, phones: Vec<(Kind, String)>, missing: &str, hint: Option<&'static str>) {
        let mut state = self.lock();
        let locked = state.simulating || state.status.0 == "busy";
        if !locked
            && !phones.iter().any(|(kind, _)| *kind == state.kind)
            && let Some((kind, _)) = phones.first()
        {
            state.kind = *kind;
        }
        state.phones = phones;
        state.hint = hint;
        state.show_device(missing);
    }

    /// Velg telefon. Gir `false` hvis den ikke er tilkoblet, eller en posisjon er i bruk.
    pub fn choose(&self, kind: Kind) -> bool {
        let mut state = self.lock();
        if state.simulating || state.status.0 == "busy" || !state.phones.iter().any(|(k, _)| *k == kind) {
            return false;
        }
        state.kind = kind;
        state.show_device("");
        true
    }

    /// Velg GPS-signal. Virker med en gang, også midt i en tur. Gir `false` hvis telefonen ikke støtter det.
    pub fn choose_signal(&self, signal: Signal, radius: f64) -> bool {
        let mut state = self.lock();
        if state.kind == Kind::Iphone && signal == Signal::Lost {
            return false;
        }
        (state.signal, state.radius) = (signal, radius);
        // Er køen full, får telefonen signalet ved neste oppdatering uansett
        let _ = self.commands.try_send(Command::Signal);
        true
    }

    /// Joysticken er flyttet. Gir `false` hvis ingen posisjon er i bruk.
    pub fn steer(&self, velocity: Velocity) -> bool {
        let mut state = self.lock();
        if !state.simulating {
            return false;
        }
        state.stick = (velocity != (0.0, 0.0)).then(|| (velocity, Instant::now()));
        let _ = self.commands.try_send(Command::Steer);
        true
    }

    /// Farten fra joysticken. Tom når den er sluppet.
    pub fn velocity(&self) -> Option<Velocity> {
        self.lock().stick.filter(|(_, when)| when.elapsed() < STICK_MEMORY).map(|(velocity, _)| velocity)
    }

    pub fn driving(&self, place: Position, (north, east): Velocity) {
        let mut state = self.lock();
        state.target = Some(place);
        state.walk = None;
        if state.status.0 != "busy" {
            state.status = ("active", format!("Joystick: {:.1} km/t. La PC-programmet stå åpent.", north.hypot(east) * 3.6));
        }
    }

    pub fn seen(&self, fix: Option<Fix>) {
        self.lock().seen = fix;
    }

    pub fn busy(&self, text: &str) {
        self.lock().status = ("busy", text.into());
    }

    pub fn active(&self, target: Position) {
        let mut state = self.lock();
        state.status = ("active", format!("Simulerer {:.5}, {:.5}. La PC-programmet stå åpent.", target.0, target.1));
        state.simulating = true;
        state.target = Some(target);
        state.walk = None;
    }

    /// En tur er startet, satt på pause eller fortsatt.
    pub fn walking(&self, walk: &Walk) {
        let mut state = self.lock();
        state.status = ("active", walk.describe());
        state.simulating = true;
        state.target = Some(walk.position());
        state.walk = Some(Tour { points: walk.points().to_vec(), closed: walk.closed(), paused: walk.paused() });
    }

    /// Ett steg videre. Lar en ny ordre som venter, beholde teksten sin.
    pub fn walked(&self, walk: &Walk) {
        let mut state = self.lock();
        state.target = Some(walk.position());
        if state.status.0 != "busy" {
            state.status = ("active", walk.describe());
        }
    }

    pub fn idle(&self, text: &str) {
        let mut state = self.lock();
        state.status = ("idle", text.into());
        state.simulating = false;
        state.stick = None;
        state.signal = Signal::Good;
        state.walk = None;
    }

    pub fn failed(&self, text: String) {
        let mut state = self.lock();
        state.status = ("error", text);
        state.simulating = false;
        state.stick = None;
        state.walk = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_and_keeps_the_right_phone() {
        let (app, _commands) = App::new();
        let both = || vec![(Kind::Iphone, "A".to_owned()), (Kind::Android, "B".to_owned())];
        assert!(!app.choose(Kind::Android), "ikke tilkoblet");
        app.phones(vec![(Kind::Android, "B".into())], "", None);
        assert_eq!(app.snapshot().kind, Kind::Android);
        app.phones(both(), "", None);
        assert_eq!(app.snapshot().kind, Kind::Android, "beholder valget når en ny kobles til");
        assert!(app.choose(Kind::Iphone));
        app.active((1.0, 2.0));
        assert!(!app.choose(Kind::Android), "ikke midt i en simulering");
        app.phones(vec![(Kind::Android, "B".into())], "borte", None);
        let state = app.snapshot();
        assert_eq!((state.kind, state.device.0), (Kind::Iphone, "error"));
        app.idle("");
        app.phones(both(), "", None);
        assert!(!app.choose_signal(Signal::Lost, 500.0), "iPhone");
        assert!(app.choose(Kind::Android));
        assert!(app.choose_signal(Signal::Lost, 500.0));
        assert!(app.choose(Kind::Iphone));
        assert_eq!(app.snapshot().signal, Signal::Good, "følger ikke med til iPhone");
    }
}
