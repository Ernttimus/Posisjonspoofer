//! Gåsimulator: hvor telefonen skal være til enhver tid langs en tegnet vei.

use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::phone::Position;

pub const MAX_POINTS: usize = 200;
/// Lovlig tid fra start til slutt.
pub const MINUTES: std::ops::RangeInclusive<f64> = 0.01..=1440.0;
/// Går det lenger tid enn dette mellom to steg, har PC-en sovet. Da skal ikke telefonen hoppe.
const LONGEST_STEP: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trip {
    /// Fra start til slutt.
    Once,
    /// Til slutten og tilbake igjen.
    Return,
    /// Frem og tilbake til brukeren stopper.
    Repeat,
}

pub struct Walk {
    points: Vec<Position>,
    /// Meter fra start til hvert punkt.
    distances: Vec<f64>,
    /// Sekunder fra start til slutt, én vei.
    duration: f64,
    trip: Trip,
    /// Det siste punktet er koblet til det første, så turen går i ring.
    closed: bool,
    elapsed: f64,
    /// Når posisjonen sist ble regnet ut. Tom til telefonen er klar.
    last: Option<Instant>,
    paused: bool,
}

/// Korteste vei i lengdegrad, også over datolinjen.
fn longitude_step(from: f64, to: f64) -> f64 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

pub fn meters(a: Position, b: Position) -> f64 {
    let (lat_a, lat_b) = (a.0.to_radians(), b.0.to_radians());
    let half = |angle: f64| (angle / 2.0).sin().powi(2);
    let h = half(lat_b - lat_a) + lat_a.cos() * lat_b.cos() * half(longitude_step(a.1, b.1).to_radians());
    2.0 * 6_371_008.8 * h.sqrt().min(1.0).asin()
}

impl Walk {
    /// Gir `None` hvis veien er for kort, for lang eller tiden er ugyldig.
    pub fn new(mut points: Vec<Position>, minutes: f64, trip: Trip, closed: bool) -> Option<Self> {
        let fewest = if closed { 3 } else { 2 };
        if !(fewest..=MAX_POINTS).contains(&points.len()) || !MINUTES.contains(&minutes) {
            return None;
        }
        if closed {
            points.push(points[0]);
        }
        let mut distances = vec![0.0];
        for pair in points.windows(2) {
            distances.push(distances[distances.len() - 1] + meters(pair[0], pair[1]));
        }
        (distances[distances.len() - 1] >= 1.0).then_some(Self {
            points,
            distances,
            duration: minutes * 60.0,
            trip,
            closed,
            elapsed: 0.0,
            last: None,
            paused: false,
        })
    }

    /// Punktene slik brukeren satte dem.
    pub fn points(&self) -> &[Position] {
        &self.points[..self.points.len() - usize::from(self.closed)]
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    fn total(&self) -> Option<f64> {
        match self.trip {
            Trip::Once => Some(self.duration),
            Trip::Return => Some(self.duration * 2.0),
            Trip::Repeat => None,
        }
    }

    pub fn finished(&self) -> bool {
        self.total().is_some_and(|total| self.elapsed >= total)
    }

    pub fn position(&self) -> Position {
        let elapsed = self.total().map_or(self.elapsed, |total| self.elapsed.min(total));
        // 0 → 1 på vei bort, 1 → 0 på vei tilbake. En ring som gjentas, begynner på nytt i stedet for å snu
        let round = self.closed && self.trip == Trip::Repeat;
        let phase = (elapsed / self.duration) % if round { 1.0 } else { 2.0 };
        let share = if phase > 1.0 { 2.0 - phase } else { phase };
        let meters = share * self.distances[self.distances.len() - 1];
        let next = self.distances.partition_point(|d| *d < meters).clamp(1, self.points.len() - 1);
        let (from, to) = (self.points[next - 1], self.points[next]);
        let length = self.distances[next] - self.distances[next - 1];
        let part = if length > 0.0 { (meters - self.distances[next - 1]) / length } else { 0.0 };
        let longitude = from.1 + longitude_step(from.1, to.1) * part;
        (from.0 + (to.0 - from.0) * part, (longitude + 540.0).rem_euclid(360.0) - 180.0)
    }

    /// Klokken går fra nå. Kalles når telefonen har fått posisjonen.
    pub fn start_clock(&mut self) {
        self.last = Some(Instant::now());
    }

    pub fn advance(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last.replace(now)
            && !self.paused
        {
            self.elapsed += (now - last).min(LONGEST_STEP).as_secs_f64();
        }
    }

    /// Endre farten uten å flytte telefonen.
    pub fn set_minutes(&mut self, minutes: f64) {
        self.advance();
        let duration = minutes * 60.0;
        self.elapsed *= duration / self.duration;
        self.duration = duration;
    }

    pub fn toggle_pause(&mut self) {
        self.advance();
        self.paused = !self.paused;
    }

    pub fn describe(&self) -> String {
        if self.paused {
            return "Pause. Telefonen står stille. La PC-programmet stå åpent.".into();
        }
        let speed = self.distances[self.distances.len() - 1] / self.duration * 3.6;
        match self.total() {
            Some(total) => {
                let left = (total - self.elapsed).max(0.0).ceil() as u64;
                format!("Går med {speed:.1} km/t, {}:{:02} igjen. La PC-programmet stå åpent.", left / 60, left % 60)
            }
            None if self.closed => format!("Går i ring med {speed:.1} km/t. La PC-programmet stå åpent."),
            None => format!("Går frem og tilbake med {speed:.1} km/t. La PC-programmet stå åpent."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cirka 1112 meter rett nord, med et punkt på veien som ikke ligger midt på.
    fn walk(trip: Trip) -> Walk {
        Walk::new(vec![(59.0, 10.0), (59.002, 10.0), (59.01, 10.0)], 5.0, trip, false).unwrap()
    }

    fn latitude_at(walk: &mut Walk, seconds: f64) -> f64 {
        walk.elapsed = seconds;
        walk.position().0
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn walks_one_way_in_the_chosen_time() {
        let mut walk = walk(Trip::Once);
        for (seconds, expected) in [(0.0, 59.0), (30.0, 59.001), (150.0, 59.005), (300.0, 59.01), (400.0, 59.01)] {
            assert!(close(latitude_at(&mut walk, seconds), expected), "{seconds}");
        }
        walk.elapsed = 299.0;
        assert!(!walk.finished());
        walk.elapsed = 300.0;
        assert!(walk.finished());
    }

    #[test]
    fn returns_to_the_start() {
        let mut walk = walk(Trip::Return);
        for (seconds, expected) in [(150.0, 59.005), (300.0, 59.01), (450.0, 59.005), (600.0, 59.0), (900.0, 59.0)] {
            assert!(close(latitude_at(&mut walk, seconds), expected), "{seconds}");
        }
        assert!(walk.finished());
    }

    #[test]
    fn repeats_until_stopped() {
        let mut walk = walk(Trip::Repeat);
        for (seconds, expected) in [(300.0, 59.01), (600.0, 59.0), (750.0, 59.005), (900.0, 59.01), (60_000.0, 59.0)] {
            assert!(close(latitude_at(&mut walk, seconds), expected), "{seconds}");
        }
        assert!(!walk.finished());
    }

    #[test]
    fn pause_and_sleep_do_not_move_the_phone_far() {
        let mut walk = walk(Trip::Once);
        walk.advance();
        assert_eq!(walk.elapsed, 0.0, "klokken starter først når telefonen er klar");
        walk.last = Instant::now().checked_sub(Duration::from_secs(60));
        walk.toggle_pause();
        assert_eq!(walk.elapsed, 5.0);
        walk.last = Instant::now().checked_sub(Duration::from_secs(3));
        walk.toggle_pause();
        assert_eq!(walk.elapsed, 5.0, "står stille i pausen");
        assert!(!walk.paused());
    }

    #[test]
    fn crosses_the_date_line_the_short_way() {
        let mut walk = Walk::new(vec![(0.0, 179.9), (0.0, -179.9)], 1.0, Trip::Once, false).unwrap();
        walk.elapsed = 45.0;
        assert!(close(walk.position().1, -179.95), "{:?}", walk.position());
        assert!((walk.distances[1] - 22_239.0).abs() < 5.0);
    }

    #[test]
    fn rejects_impossible_walks() {
        let way = vec![(59.0, 10.0), (59.01, 10.0)];
        assert!(Walk::new(way[..1].to_vec(), 5.0, Trip::Once, false).is_none());
        assert!(Walk::new(vec![(59.0, 10.0); 2], 5.0, Trip::Once, false).is_none(), "ingen avstand");
        assert!(Walk::new(vec![(59.0, 10.0); MAX_POINTS + 1], 5.0, Trip::Once, false).is_none());
        for minutes in [0.0, -1.0, 1441.0, f64::NAN, f64::INFINITY] {
            assert!(Walk::new(way.clone(), minutes, Trip::Once, false).is_none(), "{minutes}");
        }
    }

    #[test]
    fn repeated_points_are_harmless() {
        let mut walk = Walk::new(vec![(59.0, 10.0), (59.0, 10.0), (59.01, 10.0), (59.01, 10.0)], 5.0, Trip::Once, false).unwrap();
        for seconds in [0.0, 150.0, 300.0] {
            assert!(close(latitude_at(&mut walk, seconds), 59.0 + seconds / 30_000.0));
        }
    }

    #[test]
    fn tells_speed_and_time_left() {
        let mut once = walk(Trip::Once);
        once.elapsed = 148.5;
        assert_eq!(once.describe(), "Går med 13.3 km/t, 2:32 igjen. La PC-programmet stå åpent.");
        assert!(walk(Trip::Repeat).describe().starts_with("Går frem og tilbake med 13.3 km/t."));
    }

    #[test]
    fn changes_speed_without_jumping() {
        let mut walk = walk(Trip::Return);
        walk.elapsed = 450.0; // halvveis tilbake
        let before = walk.position();
        walk.set_minutes(1.0);
        assert!(meters(before, walk.position()) < 0.01);
        assert!(walk.describe().starts_with("Går med 66.7 km/t, 0:30 igjen."), "{}", walk.describe());
    }

    #[test]
    fn connected_points_make_a_ring() {
        let square = || vec![(59.0, 10.0), (59.01, 10.0), (59.01, 10.02), (59.0, 10.02)];
        let mut ring = Walk::new(square(), 5.0, Trip::Repeat, true).unwrap();
        assert_eq!(ring.points(), square());
        let near = |walk: &mut Walk, seconds: f64, place| {
            walk.elapsed = seconds;
            meters(walk.position(), place) < 1.0
        };
        assert!(near(&mut ring, 300.0, square()[0]), "tilbake i start etter én runde");
        ring.elapsed = 20.0;
        let early = ring.position();
        assert!(near(&mut ring, 320.0, early), "samme vei neste runde");
        ring.elapsed = 280.0;
        let (lat, lon) = ring.position();
        assert!((lat - 59.0).abs() < 1e-9 && lon > 10.0 && lon < 10.02, "går langs den siste siden");
        assert!(ring.describe().contains("i ring"));
        let mut once = Walk::new(square(), 5.0, Trip::Once, true).unwrap();
        assert!(near(&mut once, 400.0, square()[0]) && once.finished());
        assert!(Walk::new(square()[..2].to_vec(), 5.0, Trip::Once, true).is_none(), "to punkter er ingen form");
    }
}
