//! Tilstanden som telefonarbeideren, vinduet og fjernkontrollen deler.

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tokio::sync::mpsc;

use crate::phone::{Command, Kind, Position};

#[derive(Clone, Serialize)]
pub struct State {
    pub device: (&'static str, String),
    pub status: (&'static str, String),
    pub simulating: bool,
    pub target: Option<Position>,
    /// Tilkoblede telefoner, og den som styres.
    pub phones: Vec<(Kind, String)>,
    pub kind: Kind,
    /// Hvorfor en Android-telefon ikke blir funnet.
    pub hint: Option<&'static str>,
}

impl State {
    fn show_device(&mut self, missing: &str) {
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

    pub fn busy(&self, text: &str) {
        self.lock().status = ("busy", text.into());
    }

    pub fn active(&self, target: Position) {
        let mut state = self.lock();
        state.status = ("active", format!("Simulerer {:.5}, {:.5}. La PC-programmet stå åpent.", target.0, target.1));
        state.simulating = true;
        state.target = Some(target);
    }

    pub fn idle(&self, text: &str) {
        let mut state = self.lock();
        state.status = ("idle", text.into());
        state.simulating = false;
    }

    pub fn failed(&self, text: String) {
        let mut state = self.lock();
        state.status = ("error", text);
        state.simulating = false;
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
        assert!(app.choose(Kind::Android));
    }
}
