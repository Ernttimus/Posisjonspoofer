//! Joystick: telefonen flyttes i den retningen og farten spaken holdes.

use std::time::{Duration, Instant};

use crate::{phone::Position, signal::moved};

/// Meter i sekundet mot nord og øst.
pub type Velocity = (f64, f64);

/// Cirka 1000 km/t.
pub const FASTEST: f64 = 280.0;
/// Går det lenger tid enn dette mellom to steg, har noe hengt. Da skal ikke telefonen hoppe.
const LONGEST_STEP: Duration = Duration::from_secs(2);

pub struct Drive {
    place: Position,
    last: Instant,
}

impl Drive {
    pub fn from(place: Position) -> Self {
        Self { place, last: Instant::now() }
    }

    pub fn position(&self) -> Position {
        self.place
    }

    pub fn advance(&mut self, velocity: Velocity) {
        let now = Instant::now();
        let seconds = (now - self.last).min(LONGEST_STEP).as_secs_f64();
        self.last = now;
        self.place = moved(self.place, (velocity.0 * seconds, velocity.1 * seconds));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::meters;

    fn after(seconds: u64, velocity: Velocity) -> Position {
        let mut drive = Drive::from((59.0, 10.0));
        drive.last = Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap();
        drive.advance(velocity);
        drive.position()
    }

    #[test]
    fn moves_the_way_the_stick_points() {
        let close = |a: f64, b: f64| (a - b).abs() < 0.05;
        let north = after(1, (10.0, 0.0));
        assert!(north.0 > 59.0 && north.1 == 10.0 && close(meters((59.0, 10.0), north), 10.0));
        let west = after(1, (0.0, -10.0));
        assert!(west.1 < 10.0 && close(meters((59.0, 10.0), west), 10.0));
        assert!(close(meters((59.0, 10.0), after(1, (3.0, 4.0))), 5.0));
    }

    #[test]
    fn a_long_break_gives_a_short_move() {
        assert!(meters((59.0, 10.0), after(60, (10.0, 0.0))) < 20.1);
    }
}
