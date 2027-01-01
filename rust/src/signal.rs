//! Dårlig GPS: hva telefonen får vite, når den egentlig er et annet sted.

use serde::{Deserialize, Serialize};

use crate::phone::Position;

const METERS_PER_DEGREE: f64 = 111_195.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Signal {
    Good,
    /// Posisjonen hopper til tilfeldige steder i et område rundt det riktige stedet.
    Jumpy,
    /// Noen hundre meter feil, i samme retning hele tiden.
    Wrong,
    /// Ingen posisjon i det hele tatt. Bare Android.
    Lost,
}

/// Én posisjon slik telefonen får den.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Fix {
    pub place: Position,
    /// Radien i usikkerhetssirkelen, i meter. iPhone tar ikke imot den.
    pub accuracy: f64,
}

/// Lovlig størrelse på området posisjonen hopper i, som radius i meter.
pub const RADIUS: std::ops::RangeInclusive<f64> = 50.0..=50_000.0;

pub struct Receiver {
    signal: Signal,
    radius: f64,
    /// Meter mot nord og øst fra det riktige stedet.
    offset: (f64, f64),
    /// Oppdateringer igjen til neste hopp.
    wait: u32,
}

pub fn moved((lat, lon): Position, (north, east): (f64, f64)) -> Position {
    let latitude = (lat + north / METERS_PER_DEGREE).clamp(-90.0, 90.0);
    let longitude = lon + east / (METERS_PER_DEGREE * lat.to_radians().cos().max(0.01));
    (latitude, (longitude + 540.0).rem_euclid(360.0) - 180.0)
}

impl Receiver {
    pub fn new() -> Self {
        Self { signal: Signal::Good, radius: 0.0, offset: (0.0, 0.0), wait: 0 }
    }

    /// Hva telefonen skal få nå. `random` gir tall fra 0 til 1. `None` betyr ingen posisjon.
    pub fn receive(&mut self, truth: Position, signal: Signal, radius: f64, mut random: impl FnMut() -> f64) -> Option<Fix> {
        let changed = (signal, radius) != (self.signal, self.radius);
        (self.signal, self.radius) = (signal, radius);
        let toward = |share: f64, meters: f64| {
            let angle = share * std::f64::consts::TAU;
            (meters * angle.cos(), meters * angle.sin())
        };
        match signal {
            Signal::Good => Some(Fix { place: truth, accuracy: 5.0 }),
            Signal::Jumpy => {
                if changed || self.wait == 0 {
                    // Kvadratroten sprer stedene jevnt over hele området, ikke tettest i midten
                    self.offset = toward(random(), radius * random().sqrt());
                    self.wait = 2 + (random() * 3.0) as u32;
                }
                self.wait -= 1;
                Some(Fix { place: moved(truth, self.offset), accuracy: 50.0 })
            }
            Signal::Wrong => {
                if changed {
                    self.offset = toward(random(), 300.0 + 500.0 * random());
                }
                Some(Fix { place: moved(truth, self.offset), accuracy: 500.0 })
            }
            Signal::Lost => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{net, walk::meters};

    const HERE: Position = (59.9139, 10.7522);
    const THERE: Position = (59.92, 10.76);

    #[test]
    fn good_signal_is_exact() {
        assert_eq!(Receiver::new().receive(HERE, Signal::Good, 500.0, net::random_share), Some(Fix { place: HERE, accuracy: 5.0 }));
    }

    #[test]
    fn jumpy_signal_visits_the_whole_area_but_never_leaves_it() {
        for radius in [100.0, 5000.0] {
            let mut receiver = Receiver::new();
            let places: Vec<_> = (0..6000).map(|_| receiver.receive(HERE, Signal::Jumpy, radius, net::random_share).unwrap().place).collect();
            assert!(places.iter().all(|place| meters(HERE, *place) <= radius * 1.01));
            let inner = places.iter().filter(|place| meters(HERE, **place) < radius / 2.0).count() as f64 / 6000.0;
            assert!((0.18..0.32).contains(&inner), "jevnt spredt gir en firedel: {inner}");
            for (north, east) in [(true, true), (true, false), (false, true), (false, false)] {
                assert!(places.iter().filter(|p| (p.0 > HERE.0) == north && (p.1 > HERE.1) == east).count() > 1000);
            }
            let jumps = places.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert!((1500..3100).contains(&jumps), "hvert 2. til 4. sekund: {jumps}");
        }
    }

    #[test]
    fn a_smaller_area_applies_at_once() {
        let mut receiver = Receiver::new();
        for _ in 0..200 {
            receiver.receive(HERE, Signal::Jumpy, 5000.0, net::random_share);
            assert!(meters(HERE, receiver.receive(HERE, Signal::Jumpy, 100.0, net::random_share).unwrap().place) < 101.0);
        }
    }

    #[test]
    fn wrong_place_is_steady_and_follows_the_walk() {
        for _ in 0..200 {
            let mut receiver = Receiver::new();
            let first = receiver.receive(HERE, Signal::Wrong, 500.0, net::random_share).unwrap().place;
            assert!((299.0..801.0).contains(&meters(HERE, first)));
            assert_eq!(receiver.receive(HERE, Signal::Wrong, 500.0, net::random_share).unwrap().place, first);
            let later = receiver.receive(THERE, Signal::Wrong, 500.0, net::random_share).unwrap().place;
            assert!((meters(first, later) - meters(HERE, THERE)).abs() < 2.0);
        }
    }

    #[test]
    fn lost_signal_gives_nothing_until_it_returns() {
        let mut receiver = Receiver::new();
        assert_eq!(receiver.receive(HERE, Signal::Lost, 500.0, net::random_share), None);
        assert_eq!(receiver.receive(THERE, Signal::Good, 500.0, net::random_share).unwrap().place, THERE);
    }

    #[test]
    fn stays_on_the_globe() {
        for truth in [(90.0, 0.0), (-90.0, 180.0), (0.0, 179.9999), (0.0, -180.0)] {
            for signal in [Signal::Jumpy, Signal::Wrong] {
                for _ in 0..200 {
                    let (lat, lon) = Receiver::new().receive(truth, signal, 50_000.0, net::random_share).unwrap().place;
                    assert!((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon));
                }
            }
        }
    }
}
