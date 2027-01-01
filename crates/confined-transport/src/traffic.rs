//! What has crossed between a host and its worker, counted where it crosses.
//!
//! A boundary's cost is the waits it adds and the bytes it carries, and neither is a duration: both
//! are the same on any machine at any load, so a gate can hold them at every merge
//! (`doc/checks/confined-path.toml`, ADR 10426).

use crate::frame::HEADER_LEN;

/// The frames a [`crate::Host`] and its worker have exchanged since the greeting.
///
/// **Always counted, because the count is a few integer additions beside a frame's two system
/// calls**: no allocation, no clock and no lock. A count somebody had to switch on would need a
/// second build or a branch in the same place, and would then describe a program nobody runs.
///
/// Every byte of a frame is here, its header with its payload. What crosses without being a frame's
/// byte is not: a descriptor sent beside a header, and an item read in place from the ring
/// ([`crate::ring`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Traffic {
    /// How often this side began to wait for the worker: the frames read directly after one was
    /// written. Several frames written before the first answer is read are one round trip, which is
    /// what sending them together is for (ADR 4301).
    pub round_trips: u64,
    /// The frames written to the worker, this side's answers to it included.
    pub frames_sent: u64,
    /// The frames read from the worker that answer this side.
    pub answers: u64,
    /// The frames the worker sent unasked or asked this side with: its notices
    /// ([`crate::frame::NOTICE`]) and its resource requests ([`crate::frame::RESOURCE_REQUEST`]).
    pub interjections: u64,
    /// The bytes written to the worker.
    pub bytes_sent: u64,
    /// The bytes read from the worker.
    pub bytes_received: u64,
    /// Whether a frame has been written since the last one was read.
    unanswered: bool,
}

impl Traffic {
    /// Counts one frame of `payload` bytes written.
    pub(crate) fn sent(&mut self, payload: usize) {
        self.unanswered = true;
        self.frames_sent = self.frames_sent.saturating_add(1);
        self.bytes_sent = self.bytes_sent.saturating_add(framed(payload));
    }

    /// Counts one frame of `payload` bytes read, an answer or an interjection.
    pub(crate) fn received(&mut self, payload: usize, interjects: bool) {
        if std::mem::take(&mut self.unanswered) {
            self.round_trips = self.round_trips.saturating_add(1);
        }
        let frames = if interjects {
            &mut self.interjections
        } else {
            &mut self.answers
        };
        *frames = frames.saturating_add(1);
        self.bytes_received = self.bytes_received.saturating_add(framed(payload));
    }

    /// What has crossed to one worker and then to the one that took its place, `later` being the
    /// second's.
    #[must_use]
    pub fn and(&self, later: &Self) -> Self {
        Self {
            round_trips: self.round_trips.saturating_add(later.round_trips),
            frames_sent: self.frames_sent.saturating_add(later.frames_sent),
            answers: self.answers.saturating_add(later.answers),
            interjections: self.interjections.saturating_add(later.interjections),
            bytes_sent: self.bytes_sent.saturating_add(later.bytes_sent),
            bytes_received: self.bytes_received.saturating_add(later.bytes_received),
            unanswered: later.unanswered,
        }
    }

    /// What has crossed since `earlier` was read off the same host.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        Self {
            round_trips: self.round_trips.saturating_sub(earlier.round_trips),
            frames_sent: self.frames_sent.saturating_sub(earlier.frames_sent),
            answers: self.answers.saturating_sub(earlier.answers),
            interjections: self.interjections.saturating_sub(earlier.interjections),
            bytes_sent: self.bytes_sent.saturating_sub(earlier.bytes_sent),
            bytes_received: self.bytes_received.saturating_sub(earlier.bytes_received),
            unanswered: self.unanswered,
        }
    }
}

/// A frame's bytes on the wire: its header and its payload.
fn framed(payload: usize) -> u64 {
    u64::try_from(HEADER_LEN.saturating_add(payload)).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::Traffic;

    /// Three frames written and then three read are one wait; written and read in turn they are
    /// three, and a notice inside a wait adds none.
    #[test]
    fn a_round_trip_is_a_wait_and_not_a_frame() {
        let mut together = Traffic::default();
        for _ in 0..3 {
            together.sent(10);
        }
        together.received(4, true);
        for _ in 0..3 {
            together.received(20, false);
        }
        assert_eq!(together.round_trips, 1);
        assert_eq!((together.answers, together.interjections), (3, 1));
        assert_eq!(together.bytes_sent, 3 * 19);
        assert_eq!(together.bytes_received, 13 + 3 * 29);

        let mut in_turn = together;
        for _ in 0..3 {
            in_turn.sent(0);
            in_turn.received(0, false);
        }
        assert_eq!(in_turn.since(&together).round_trips, 3);
        assert_eq!(in_turn.since(&together).bytes_sent, 27);
    }
}
