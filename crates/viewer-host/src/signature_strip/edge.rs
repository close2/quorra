//! The edge of a plate and of a flag, once for every window that draws it line by line (ADR 11471).

use super::Plate;
use super::shapes::Line;

/// The room between a plate and the strip's sides, in logical pixels.
const BESIDE: f32 = 4.0;
/// How far from a flag's left side the other side of its pole stands, which no plate has.
const POLE: f32 = 3.0;
/// How round its corners are.
const ROUND: f32 = 5.0;
/// Into how many pieces a corner goes: at this size nobody sees them.
const PIECES: u8 = 4;

impl Plate {
    /// Its outline in a strip this wide: logical pixels from the strip's left side and the plate's top.
    /// It is dashed where [`Self::dashed`] says so.
    #[must_use]
    pub fn edge(&self, strip: f32) -> Line {
        let (left, right) = (BESIDE, (strip - BESIDE).max(BESIDE));
        if self.of.is_a_flag() {
            let (pole, bottom) = (left + POLE, self.height);
            // One line for all of it: round the flag, and back up and down its pole.
            return Line {
                points: vec![
                    (left, 0.0),
                    (right, 0.0),
                    (right, bottom),
                    (left, bottom),
                    (left, 0.0),
                    (pole, 0.0),
                    (pole, bottom),
                    (left, bottom),
                ],
                closed: true,
            };
        }
        let round = ROUND.min((right - left) / 2.0).min(self.height / 2.0);
        // The middles of the four corners, from the lower right one and on with the angle.
        let corners = [
            (right - round, self.height - round),
            (left + round, self.height - round),
            (left + round, round),
            (right - round, round),
        ];
        let mut points = Vec::with_capacity(20);
        for (turn, (x, y)) in (0_u8..).zip(corners) {
            for piece in 0..=PIECES {
                let angle = (f32::from(turn) + f32::from(piece) / f32::from(PIECES))
                    * std::f32::consts::FRAC_PI_2;
                points.push((round.mul_add(angle.cos(), x), round.mul_add(angle.sin(), y)));
            }
        }
        Line {
            points,
            closed: true,
        }
    }
}
