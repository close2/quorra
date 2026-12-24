//! How many pages lie under each entry of a `/Kids` array the lookups have passed, so that finding a
//! page steps over its earlier siblings once in a document and not once at every turn.
//!
//! ISO 32000-2 §7.7.3.1 lets a page tree take any form, and its note calls one node over every page
//! the simplest. `/Count` lets a lookup pass a whole subtree without entering it, but a page states no
//! `/Count`: that an entry is a page is known by reading it. Walked without
//! these notes, the last of 4000 pages in a flat tree costs 6.4 million instructions at every turn;
//! with them it costs what its own entry does (`doc/checks/turn-path.toml`,
//! `find_page_kinstructions`, ADR 9985). What that buys is paid for in this file.
//!
//! **What is kept is what passing an entry did, never what the tree claims.** An entry is noted by the
//! walk that passed it, with the pages it took off the countdown and the visits it cost, and only
//! where both are the same whichever page is looked for: a page, a subtree skipped by its `/Count`, an
//! entry that is no node. An entry whose effect depends on the page asked for, which is a subtree
//! that had to be walked without holding the page, is marked and walked again each time. So a damaged tree
//! answers as the walk alone would.
//!
//! **A place in the tree is a way down from the root and not an object number.** A node two parents
//! name is met at two places, and a child that closes a cycle at one of them may close none at the
//! other.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::MAX_NODES_VISITED;

/// The most the notes of one document hold, in entries: eight bytes each, so 8 MiB. Past it the
/// lookups walk, as they would with no notes.
const MOST_KEPT: usize = MAX_NODES_VISITED;

/// What the notes of one node are charged against [`MOST_KEPT`] beside its entries.
const A_NODE: usize = 16;

/// What passing one `/Kids` entry does to a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// It takes `pages` off the countdown and `visits` off the walk's bound, whichever later page is
    /// looked for.
    Settled {
        /// The pages under it.
        pages: usize,
        /// What the walk charges for it.
        visits: usize,
    },
    /// What it does depends on the page looked for, so every lookup walks it.
    Walked,
}

/// A node's place in the tree: where its notes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place(usize);

/// How a lookup reached a node, which is what its [`Place`] is found by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// From nothing: it is the root.
    Root,
    /// As this entry of the node at this place.
    Under(Place, usize),
    /// Beneath a node that has no notes, the notes being full.
    Unnoted,
}

impl Way {
    /// The way to entry `at` of the node whose place is `place`.
    pub(super) fn under(place: Option<Place>, at: usize) -> Self {
        place.map_or(Self::Unnoted, |place| Self::Under(place, at))
    }
}

/// A run of entries passed at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    /// How many entries.
    pub(super) entries: usize,
    /// The pages under them.
    pub(super) pages: usize,
    /// What walking them would have charged.
    pub(super) visits: usize,
}

impl Run {
    /// No entry passed.
    const NONE: Self = Self {
        entries: 0,
        pages: 0,
        visits: 0,
    };
}

/// The notes of one document's page tree. See the module's documentation.
#[derive(Debug, Default)]
pub(super) struct Passed {
    /// Held for one question or one note, never across a read of the document.
    kept: Mutex<Kept>,
}

#[derive(Debug, Default)]
struct Kept {
    /// The notes by [`Place`], the root's first.
    nodes: Vec<Entries>,
    /// What `nodes` holds, against [`MOST_KEPT`].
    spent: usize,
}

/// The entries of one `/Kids` array passed so far, from its first.
#[derive(Debug, Default)]
struct Entries {
    /// For each entry, the pages and visits of the settled entries up to and including it.
    through: Vec<Sum>,
    /// Which entries are [`Step::Walked`], ascending.
    walked: Vec<usize>,
    /// The places of the nodes among them that a lookup has descended into.
    beneath: BTreeMap<usize, Place>,
}

/// Pages and visits, in half the width of a `usize`: neither passes `MAX_NODES_VISITED` in a tree
/// whose counts are true, and a sum that would not fit is an entry walked again.
#[derive(Debug, Clone, Copy, Default)]
struct Sum {
    pages: u32,
    visits: u32,
}

impl Sum {
    fn and(self, pages: usize, visits: usize) -> Option<Self> {
        // not a repair: this reader's own sums, not a value the file states.
        Some(Self {
            pages: self.pages.checked_add(u32::try_from(pages).ok()?)?,
            visits: self.visits.checked_add(u32::try_from(visits).ok()?)?,
        })
    }
}

impl Passed {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        // A note is whole before the next is begun, so a thread that panicked left none half made.
        // not a repair: this reader's own lock.
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The place of the node reached by `way`, made where it has none yet, or `None` where the notes
    /// are full.
    ///
    /// Asked for a node with children only, so that a page found costs no notes.
    pub(super) fn place(&self, way: Way) -> Option<Place> {
        let mut kept = self.kept();
        if kept.nodes.is_empty() {
            kept.nodes.push(Entries::default());
        }
        let (parent, at) = match way {
            Way::Root => return Some(Place(0)),
            Way::Under(parent, at) => (parent, at),
            Way::Unnoted => return None,
        };
        if let Some(&place) = kept.nodes.get(parent.0)?.beneath.get(&at) {
            return Some(place);
        }
        if kept.spent.saturating_add(A_NODE) > MOST_KEPT {
            return None;
        }
        let place = Place(kept.nodes.len());
        kept.nodes.get_mut(parent.0)?.beneath.insert(at, place);
        kept.nodes.push(Entries::default());
        kept.spent = kept.spent.saturating_add(A_NODE);
        Some(place)
    }

    /// How many entries of the node at `place` have been noted.
    pub(super) fn noted(&self, place: Place) -> usize {
        self.kept()
            .nodes
            .get(place.0)
            .map_or(0, |entries| entries.through.len())
    }

    /// The longest run of noted entries from `from` that a lookup `remaining` pages short of its
    /// page passes, charging no more than `visits`.
    ///
    /// The sums never fall, so the run's end is found by halving.
    pub(super) fn run(&self, place: Place, from: usize, remaining: usize, visits: usize) -> Run {
        let kept = self.kept();
        let Some(entries) = kept.nodes.get(place.0) else {
            return Run::NONE;
        };
        let next_walked = entries.walked.partition_point(|&walked| walked < from);
        let end = entries
            .walked
            .get(next_walked)
            .copied()
            // not a repair: how far this reader's own notes go.
            .unwrap_or(entries.through.len());
        let Some(ahead) = entries.through.get(from..end) else {
            return Run::NONE;
        };
        let before = from
            .checked_sub(1)
            .and_then(|last| entries.through.get(last))
            .copied()
            // not a repair: the sum before the first entry is nought.
            .unwrap_or_default();
        let since = |sum: &Sum| {
            (
                sum.pages.saturating_sub(before.pages) as usize,
                sum.visits.saturating_sub(before.visits) as usize,
            )
        };
        let passed = ahead.partition_point(|sum| {
            let (pages, charged) = since(sum);
            pages <= remaining && charged <= visits
        });
        let Some(last) = passed.checked_sub(1).and_then(|last| ahead.get(last)) else {
            return Run::NONE;
        };
        let (pages, visits) = since(last);
        Run {
            entries: passed,
            pages,
            visits,
        }
    }

    /// Notes what passing the entries of the node at `place` from `first` on did.
    ///
    /// Two lookups may bring the same entries at once. What an entry is noted as does not depend on
    /// which of them passed it, so the later one adds what the earlier did not reach.
    pub(super) fn note(&self, place: Place, first: usize, steps: &[Step]) {
        let mut kept = self.kept();
        let room = MOST_KEPT.saturating_sub(kept.spent);
        let Some(entries) = kept.nodes.get_mut(place.0) else {
            return;
        };
        let Some(fresh) = entries
            .through
            .len()
            .checked_sub(first)
            .and_then(|known| steps.get(known..))
        else {
            return;
        };
        let taken = fresh.len().min(room);
        for &step in fresh.iter().take(taken) {
            // not a repair: the sum before the first entry is nought.
            let so_far = entries.through.last().copied().unwrap_or_default();
            let through = match step {
                Step::Settled { pages, visits } => so_far.and(pages, visits),
                Step::Walked => None,
            };
            if through.is_none() {
                entries.walked.push(entries.through.len());
            }
            // not a repair: an entry walked again adds nothing to this reader's own sum.
            entries.through.push(through.unwrap_or(so_far));
        }
        kept.spent = kept.spent.saturating_add(taken);
    }
}

/// One lookup's way along the `/Kids` of one node: what it passes by the notes, and what it reads
/// itself and leaves noted.
///
/// Other lookups note entries of the same node meanwhile, so a run can end further on than the notes
/// reached when this lookup began. **What it read is therefore filed from the entry the first of it
/// stands at**, which no other lookup can move, and not from where the notes ended (ADR 10042).
#[derive(Debug)]
pub(super) struct Passing<'a> {
    passed: &'a Passed,
    /// The node's place, or `None` where the notes were full.
    place: Option<Place>,
    /// How many entries were noted as this lookup began. Past them it reads, so that what it reads
    /// is one stretch.
    noted: usize,
    /// The entry `fresh` begins at.
    first: usize,
    /// What passing the entries from `first` on did.
    fresh: Vec<Step>,
}

impl<'a> Passing<'a> {
    pub(super) fn begin(passed: &'a Passed, place: Option<Place>) -> Self {
        Self {
            passed,
            place,
            noted: place.map_or(0, |place| passed.noted(place)),
            first: 0,
            fresh: Vec::new(),
        }
    }

    /// [`Passed::run`] from entry `at`, and nothing past what was noted as this lookup began.
    pub(super) fn run(&self, at: usize, remaining: usize, visits: usize) -> Run {
        match self.place {
            Some(place) if at < self.noted => self.passed.run(place, at, remaining, visits),
            _ => Run::NONE,
        }
    }

    /// Takes down what reading entry `at` did, where the notes did not hold it already.
    pub(super) fn read(&mut self, at: usize, step: Step) {
        if at < self.noted {
            return;
        }
        if self.fresh.is_empty() {
            self.first = at;
        }
        self.fresh.push(step);
    }

    /// Leaves what was read in the notes.
    pub(super) fn finish(self) {
        if let Some(place) = self.place
            && !self.fresh.is_empty()
        {
            self.passed.note(place, self.first, &self.fresh);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_syntax::Document;

    use super::super::Pages;
    use super::{MOST_KEPT, Passed, Passing, Run, Step, Way};

    const PAGE: Step = Step::Settled {
        pages: 1,
        visits: 1,
    };

    fn run(entries: usize, pages: usize, visits: usize) -> Run {
        Run {
            entries,
            pages,
            visits,
        }
    }

    /// A run ends at the page looked for, at the visits allowed, at an entry to be walked and at the
    /// end of what is noted; and it starts wherever the lookup stands.
    #[test]
    fn a_run_ends_where_a_walk_would_stop_passing() {
        let passed = Passed::default();
        let root = passed
            .place(Way::Root)
            .expect("the root always has a place");
        passed.note(
            root,
            0,
            &[
                PAGE,
                Step::Settled {
                    pages: 10,
                    visits: 0,
                },
                Step::Settled {
                    pages: 0,
                    visits: 1,
                },
                Step::Walked,
                PAGE,
                PAGE,
            ],
        );
        assert_eq!(passed.run(root, 0, 0, 99), run(0, 0, 0));
        assert_eq!(passed.run(root, 0, 10, 99), run(1, 1, 1));
        assert_eq!(passed.run(root, 0, 11, 99), run(3, 11, 2));
        assert_eq!(passed.run(root, 0, 11, 1), run(2, 11, 1));
        assert_eq!(passed.run(root, 2, 0, 99), run(1, 0, 1));
        assert_eq!(passed.run(root, 3, 50, 99), run(0, 0, 0));
        assert_eq!(passed.run(root, 4, 50, 99), run(2, 2, 2));
        assert_eq!(passed.run(root, 6, 50, 99), run(0, 0, 0));
        assert_eq!(passed.run(root, 7, 50, 99), run(0, 0, 0));
    }

    /// Two lookups that pass the same entries leave them noted once, and one that starts past what is
    /// noted leaves nothing.
    #[test]
    fn an_entry_is_noted_once() {
        let passed = Passed::default();
        let root = passed
            .place(Way::Root)
            .expect("the root always has a place");
        passed.note(root, 0, &[PAGE; 3]);
        passed.note(root, 0, &[PAGE; 5]);
        passed.note(root, 9, &[PAGE; 5]);
        assert_eq!(passed.noted(root), 5);
        assert_eq!(passed.run(root, 0, 50, 99), run(5, 5, 5));
        let below = passed.place(Way::Under(root, 5));
        assert!(below.is_some());
        assert_eq!(below, passed.place(Way::Under(root, 5)));
        assert_ne!(below, passed.place(Way::Under(root, 6)));
    }

    /// The notes stop at their bound.
    #[test]
    fn the_notes_are_bounded() {
        let passed = Passed::default();
        let root = passed
            .place(Way::Root)
            .expect("the root always has a place");
        passed.note(root, 0, &vec![PAGE; MOST_KEPT.saturating_add(7)]);
        assert_eq!(passed.noted(root), MOST_KEPT);
        assert_eq!(passed.place(Way::Under(root, 1)), None);
    }

    /// A count no sum can hold is an entry walked again, and the entries after it are still noted.
    #[test]
    fn a_count_past_the_sums_is_walked() {
        let passed = Passed::default();
        let root = passed
            .place(Way::Root)
            .expect("the root always has a place");
        let vast = Step::Settled {
            pages: usize::MAX,
            visits: 0,
        };
        passed.note(root, 0, &[PAGE, vast, PAGE]);
        assert_eq!(passed.run(root, 0, usize::MAX, 99), run(1, 1, 1));
        assert_eq!(passed.run(root, 2, usize::MAX, 99), run(1, 1, 1));
    }

    /// A root over nodes of 1, 2, 3, 4, 5 and 6 pages, whose page at index *n* is *n* + 1 wide.
    fn growing_nodes() -> Document {
        let (mut nodes, mut kids, mut pages) = (String::new(), String::new(), String::new());
        let mut width = 0_u32;
        let node_object = |node: u32| node.saturating_add(1);
        for node in 1..=6 {
            let _ = write!(kids, "{} 0 R ", node_object(node));
            let mut under = String::new();
            for _ in 0..node {
                width = width.saturating_add(1);
                let object = width.saturating_add(10);
                let _ = write!(under, "{object} 0 R ");
                let _ = write!(
                    pages,
                    "{object} 0 obj\n<< /Type /Page /MediaBox [0 0 {width} 10] >>\nendobj\n"
                );
            }
            let _ = write!(
                nodes,
                "{} 0 obj\n<< /Type /Pages /Count {node} /Kids [{under}] >>\nendobj\n",
                node_object(node)
            );
        }
        let file = format!(
            "%PDF-2.0\n1 0 obj\n<< /Type /Pages /Count 21 /Kids [{kids}] >>\nendobj\n{nodes}{pages}\
             40 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
             trailer\n<< /Root 40 0 R /Size 41 >>\n%%EOF\n"
        );
        Document::open(file.into_bytes()).expect("the fixture opens")
    }

    /// Two lookups at once: one asks how far the notes reach, the other notes more, and the first
    /// goes on. Every page is still where §7.7.3.2's counts put it.
    #[test]
    fn a_lookup_that_others_note_beside_files_what_it_read_where_it_read_it() {
        let document = growing_nodes();
        let pages = Pages::new(&document);
        // The first node is noted by a lookup for a page of the second.
        assert!(pages.get(1).is_some());
        let passed = &pages.read.passed;
        let root = passed.place(Way::Root);
        let mut first = Passing::begin(passed, root);
        // The other lookup, for a page of the third node, notes the second.
        assert!(pages.get(3).is_some());
        // And the first, for index 15 in the last node, passes both and reads the next three.
        let run = first.run(0, 15, 99);
        assert_eq!((run.entries, run.pages), (2, 3));
        for (at, count) in [(2, 3), (3, 4), (4, 5)] {
            first.read(
                at,
                Step::Settled {
                    pages: count,
                    visits: 0,
                },
            );
        }
        first.finish();
        for index in 0..21_u16 {
            assert_eq!(
                pages.get(usize::from(index)).map(|page| page.width()),
                Some(f32::from(index) + 1.0),
                "the page at index {index}"
            );
        }
    }
}
