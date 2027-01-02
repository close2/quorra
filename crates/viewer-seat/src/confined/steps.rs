//! How far a search through a worker's document has still to go.
//!
//! A window asks for the next step for as long as pages are left, and how many are left is the worker's
//! word. An honest plan reads a page at every step, so what is left falls; one that does not fall is a
//! search that would keep the window asking for as long as the worker liked, and it ends there (ADR 10556).

use viewer_core::{Command, Find};

/// The search that runs in one document's worker.
#[derive(Debug, Default)]
pub(super) struct Steps {
    /// How many pages were left at its last answer.
    left: usize,
    /// Whether the exchange that is out asks for the next step of it and begins no other.
    goes_on: bool,
}

impl Steps {
    /// `commands` go down in one exchange.
    pub(super) fn sent(&mut self, commands: &[Command]) {
        let mut finds = commands.iter().filter_map(|command| match command.bare() {
            Command::Find(find) => Some(find),
            _ => None,
        });
        self.goes_on =
            finds.clone().next().is_some() && finds.all(|find| matches!(find, Find::Continue));
    }

    /// A step answered with `remaining` pages to read: how many the window is told are left.
    pub(super) fn heard(&mut self, remaining: usize) -> usize {
        self.left = if self.goes_on && remaining >= self.left {
            0
        } else {
            remaining
        };
        self.left
    }

    /// The worker went, and its plan with it: whether the window waits for a step.
    pub(super) fn ends(&mut self) -> bool {
        std::mem::take(&mut self.left) > 0
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, Find, FindDirection};

    use super::Steps;

    const NEXT: Command = Command::Find(Find::Continue);

    fn begin() -> Command {
        Command::Find(Find::Start {
            needle: "word".to_owned(),
            direction: FindDirection::Forward,
        })
    }

    /// A step is followed by the next only while what is left falls.
    #[test]
    fn a_search_whose_pages_do_not_grow_fewer_ends() {
        let mut steps = Steps::default();
        steps.sent(&[begin()]);
        assert_eq!(steps.heard(3), 3);
        steps.sent(&[NEXT]);
        assert_eq!(steps.heard(2), 2);
        steps.sent(&[NEXT]);
        assert_eq!(steps.heard(2), 0, "no page was read");
        assert!(!steps.ends());
    }

    /// A search that is begun has as many pages to read as it has, whatever the one before had left, and
    /// two that are begun together are both heard.
    #[test]
    fn a_search_begun_anew_is_not_held_to_the_one_before() {
        let mut steps = Steps::default();
        steps.sent(&[begin()]);
        assert_eq!(steps.heard(1), 1);
        steps.sent(&[NEXT, begin(), begin()]);
        for left in [0, 9, 9] {
            assert_eq!(steps.heard(left), left);
        }
        assert!(steps.ends() && !steps.ends());
    }
}
