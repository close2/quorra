//! What a worker may have ended over, of the things it was asked.
//!
//! A document can end its worker with one small picture, or with a page that is only ever printed. Asked
//! again of every worker that follows, that question would end them all and the document with them. So what
//! was being asked as a worker ended is asked once more, by itself, and is given up where a second one
//! ends over it (ADR 11572). What was answered in between was not to blame.

/// How many are given up for one document. Past it nothing more is, and a worker that ends over it counts
/// as any other.
const MOST_GIVEN_UP: usize = 64;

/// The things of one kind that a worker is asked.
#[derive(Debug)]
pub(super) struct Suspects<T> {
    /// Being asked, until it is answered.
    asking: Vec<T>,
    /// A worker ended over it once, and none has answered it since.
    once: Vec<T>,
    /// Two did, and it is not asked again.
    given_up: Vec<T>,
}

impl<T> Default for Suspects<T> {
    fn default() -> Self {
        Self {
            asking: Vec::new(),
            once: Vec::new(),
            given_up: Vec::new(),
        }
    }
}

impl<T: Clone + PartialEq> Suspects<T> {
    /// `things` are to be asked: those that are, and those that are given up.
    pub(super) fn asks(&mut self, things: Vec<T>) -> (Vec<T>, Vec<T>) {
        let (given_up, asked) = things
            .into_iter()
            .partition(|thing| self.given_up.contains(thing));
        self.asking.clone_from(&asked);
        (asked, given_up)
    }

    /// Everything that was asked is answered.
    pub(super) fn answered(&mut self) {
        let asked = std::mem::take(&mut self.asking);
        self.once.retain(|thing| !asked.contains(thing));
    }

    /// The worker ended. What is to be asked once more, each by itself, but for what `spares` says goes
    /// down with every exchange.
    pub(super) fn died(&mut self, spares: impl Fn(&T) -> bool) -> Vec<T> {
        let asked = std::mem::take(&mut self.asking);
        let suspected: Vec<T> = asked.into_iter().filter(|thing| !spares(thing)).collect();
        for thing in &suspected {
            if !self.once.contains(thing) {
                self.once.push(thing.clone());
            } else if self.given_up.len() < MOST_GIVEN_UP {
                self.given_up.push(thing.clone());
            }
        }
        suspected
    }
}

#[cfg(test)]
mod tests {
    use super::Suspects;

    /// Given up after the second end over it, and one that was answered between two ends is not.
    #[test]
    fn what_ends_two_workers_is_given_up_and_what_was_answered_is_not() {
        let mut suspects = Suspects::default();
        let spares = |thing: &u8| *thing == 0;
        assert_eq!(suspects.asks(vec![0, 1, 2]), (vec![0, 1, 2], vec![]));
        assert_eq!(
            suspects.died(spares),
            [1, 2],
            "the first goes with everything"
        );
        suspects.asks(vec![1]);
        suspects.answered();
        suspects.asks(vec![2]);
        assert_eq!(suspects.died(spares), [2]);
        assert_eq!(suspects.asks(vec![1, 2]), (vec![1], vec![2]));
        assert_eq!(suspects.died(spares), [1], "once again, for the first time");
        assert_eq!(suspects.asks(vec![1, 2]), (vec![1], vec![2]));
    }
}
