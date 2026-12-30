//! Which page of one version is which of the other.

use std::collections::HashMap;

use pdf_syntax::ObjectId;

/// One page both versions have, by its place in each, counted from nought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    /// Its place in the earlier version.
    pub was: usize,
    /// Its place in the later one.
    pub is: usize,
}

/// A page the later version does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    /// Its place in the earlier version, counted from nought.
    pub was: usize,
    /// The page of the later version it would stand after, or `None` where it would be the first.
    pub after: Option<usize>,
}

/// The pages of two versions, matched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matched {
    /// The pages both have, in the later version's order.
    pub both: Vec<Pair>,
    /// The pages the later version has and the earlier has not.
    pub added: Vec<usize>,
    /// The pages the earlier version has and the later has not.
    pub removed: Vec<Gap>,
    /// Whether the pages both have stand in another order.
    pub reordered: bool,
}

impl Matched {
    /// Matches two versions of *one file* by the objects their pages are.
    ///
    /// ISO 32000-2 §7.7.3.2 makes a page an indirect object and §7.5.6 leaves its number standing
    /// through every update, so the number is the page. A tree may name one page twice; the first
    /// of each is matched with the first of the other. A page that is no object of its own is
    /// matched with the one at its own place, where that is none either.
    #[must_use]
    pub fn by_object(was: &[Option<ObjectId>], is: &[Option<ObjectId>]) -> Self {
        let mut stood: HashMap<(Option<ObjectId>, usize), Vec<usize>> = HashMap::new();
        let key = |at: usize, id: Option<ObjectId>| (id, if id.is_some() { 0 } else { at });
        for (at, &id) in was.iter().enumerate().rev() {
            stood.entry(key(at, id)).or_default().push(at);
        }
        let mut matched = Self::default();
        let mut of = vec![None; was.len()];
        for (at, &id) in is.iter().enumerate() {
            match stood.get_mut(&key(at, id)).and_then(Vec::pop) {
                Some(then) => {
                    matched.both.push(Pair { was: then, is: at });
                    if let Some(place) = of.get_mut(then) {
                        *place = Some(at);
                    }
                }
                None => matched.added.push(at),
            }
        }
        matched.reordered = matched.both.windows(2).any(|two| match two {
            [a, b] => a.was > b.was,
            _ => false,
        });
        let mut after = None;
        for (at, place) in of.into_iter().enumerate() {
            match place {
                Some(place) => after = Some(place),
                None => matched.removed.push(Gap { was: at, after }),
            }
        }
        matched
    }
}

#[cfg(test)]
mod tests {
    use pdf_syntax::ObjectId;

    use super::{Gap, Matched, Pair};

    fn pages(numbers: &[u32]) -> Vec<Option<ObjectId>> {
        numbers
            .iter()
            .map(|&number| Some(ObjectId::new(number, 0)))
            .collect()
    }

    #[test]
    fn a_page_taken_out_leaves_its_gap_and_one_put_in_is_added() {
        let matched = Matched::by_object(&pages(&[3, 5, 7]), &pages(&[3, 9, 7]));
        assert_eq!(
            matched.both,
            [Pair { was: 0, is: 0 }, Pair { was: 2, is: 2 }]
        );
        assert_eq!(matched.added, [1]);
        assert_eq!(
            matched.removed,
            [Gap {
                was: 1,
                after: Some(0)
            }]
        );
        assert!(!matched.reordered);
    }

    #[test]
    fn pages_in_another_order_are_the_same_pages() {
        let matched = Matched::by_object(&pages(&[3, 5]), &pages(&[5, 3]));
        assert!(matched.reordered && matched.added.is_empty() && matched.removed.is_empty());
    }
}
