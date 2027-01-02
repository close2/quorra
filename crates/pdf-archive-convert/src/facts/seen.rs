//! Which losses may be seen on a page, and so whether a page that looks different was announced
//! (ADR 11054, point 3).

use super::MOST_PAGES;
use crate::Loss;

impl Loss {
    /// Whether the person was told that a page may look different for it: this is what its
    /// [`in_short`](Self::in_short) says, and a test holds the two together.
    #[must_use]
    pub const fn may_be_seen(self) -> bool {
        matches!(
            self,
            Self::ImageSmoothing
                | Self::ForbiddenAnnotation
                | Self::FieldAppearances
                | Self::TransferFunction
                | Self::MachineFace
                | Self::SubstituteStretch
                | Self::GlyphsFromToUnicode
                | Self::NumberClamped
                | Self::PressAssumed
                | Self::CmykByFormula
                | Self::GreyAsThePressBlack
                | Self::CounterControlHint
                | Self::DestinationProfileReplaced
        )
    }
}

/// Whether one of the losses `lost`, each with its pages counted from 1, says that `page` may look
/// different.
///
/// A loss without a page is one of the whole document and says it of every page. One that names
/// [`MOST_PAGES`] may be on more behind the last of them.
#[must_use]
pub fn is_announced<'a>(lost: impl IntoIterator<Item = (Loss, &'a [usize])>, page: usize) -> bool {
    lost.into_iter().any(|(loss, pages)| {
        let cut_short = pages.len() >= MOST_PAGES && pages.last().is_some_and(|last| page > *last);
        loss.may_be_seen() && (pages.is_empty() || cut_short || pages.contains(&page))
    })
}

/// The pages that are announced, from 1 to the last one a loss names, and whether every one behind it is.
///
/// [`is_announced`] for a document whose pages are not counted yet.
#[must_use]
pub fn announced_pages<'a>(
    lost: impl IntoIterator<Item = (Loss, &'a [usize])> + Clone,
) -> (Vec<usize>, bool) {
    let named = lost.clone().into_iter().flat_map(|(_, pages)| pages);
    let furthest = named.copied().max().unwrap_or_default();
    let pages = (1..=furthest)
        .filter(|page| is_announced(lost.clone(), *page))
        .collect();
    (pages, is_announced(lost, furthest.saturating_add(1)))
}

#[cfg(test)]
mod tests {
    use super::{announced_pages, is_announced};
    use crate::Loss;
    use crate::facts::MOST_PAGES;

    /// What is said of a loss that may not be seen is that the page stays as it is, or nothing about its
    /// look at all; what is said of one that may be seen never is.
    #[test]
    fn what_may_be_seen_is_what_the_person_was_told() {
        let same = [
            "looks the same",
            "look the same",
            "looks as it does",
            "stay as they are",
            "stays as it is",
            "No page looks different",
            "Nothing changes",
            "Nothing on a page",
            "No dot",
            "Nothing moves",
        ];
        let other = [
            "a little",
            "looks blockier",
            "clearly different",
            "is gone",
            "is empty",
            "drawn otherwise",
        ];
        for loss in Loss::ALL {
            let means = loss.in_short().means;
            if loss.may_be_seen() {
                assert!(
                    !same.iter().any(|same| means.contains(same)),
                    "{loss:?}: {means}"
                );
                assert!(
                    other.iter().any(|other| means.contains(other)),
                    "{loss:?}: {means}"
                );
            } else {
                // "No page looks different" says it of none.
                let rest = same
                    .iter()
                    .fold(means.to_owned(), |rest, same| rest.replace(same, ""));
                assert!(!rest.contains("different"), "{loss:?}: {means}");
            }
        }
    }

    #[test]
    fn a_page_is_announced_by_a_loss_that_is_on_it_and_may_be_seen() {
        let here = [3_usize, 5];
        assert!(is_announced([(Loss::SubstituteStretch, &here[..])], 5));
        assert!(!is_announced([(Loss::SubstituteStretch, &here[..])], 4));
        assert!(!is_announced([(Loss::SignatureAssertion, &here[..])], 5));
        assert!(is_announced([(Loss::PressAssumed, &[][..])], 900));
        let many: Vec<usize> = (1..=MOST_PAGES).collect();
        assert!(is_announced([(Loss::SubstituteStretch, &many[..])], 900));
    }

    /// Every page of an uncounted document is answered for, as [`is_announced`] answers for one.
    #[test]
    fn the_pages_that_are_announced_are_named_without_their_count() {
        let seen = Loss::SubstituteStretch;
        assert_eq!(announced_pages([(seen, &[2, 5][..])]), (vec![2, 5], false));
        assert_eq!(announced_pages([(seen, &[][..])]), (Vec::new(), true));
        let many: Vec<usize> = (1..=MOST_PAGES).collect();
        assert_eq!(announced_pages([(seen, &many[..])]), (many.clone(), true));
        assert_eq!(announced_pages([]), (Vec::new(), false));
    }
}
