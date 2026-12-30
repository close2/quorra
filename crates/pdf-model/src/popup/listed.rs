//! Everything said about a page, for a list of the comments of a document (ISO 32000-2 §12.5.6.2).
//!
//! [`super::popups`] answers the windows a page has, which is most of it: who said what, and what was
//! answered. A list also wants what has no window — words put on the page as text, a sound, an answer to
//! a comment that is not there any more — and the words a mark lies over, by which a person knows a
//! highlight that says nothing (ADR 11378).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, ObjectId};

use super::{Comment, Popup, Seen, is_reply, popups, read, retyped_by};
use crate::Page;

/// The most comments of one page that are listed: the rest are counted.
///
/// Some hundred lie on the busiest drawing; past ten thousand a page is a file made to be large.
pub const MOST_ON_A_PAGE: usize = 10_000;

/// One comment as a list has it, with its answers.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedComment {
    /// The annotation itself.
    pub annotation: ObjectId,
    /// Its Table 166 `/Subtype`.
    pub subtype: Vec<u8>,
    /// The note whose words are its own to change, where it is one ([`retyped_by`]).
    pub note: Option<ObjectId>,
    /// §12.5.6.2's `/T`: who.
    pub title: Option<String>,
    /// What it says.
    pub text: Option<String>,
    /// Table 166's `/M`, as the file spells it.
    pub modified: Option<String>,
    /// Table 166's `/C`.
    pub colour: Option<pdf_render::Color>,
    /// Its Table 166 `/Rect`, in the page's default user space.
    pub rect: [f32; 4],
    /// What was answered, and the states it was given.
    pub replies: Vec<Comment>,
    /// The annotations that state which words are marked: itself, and those grouped with it, as the
    /// strike-out of a proposed change of words is with its caret.
    over: Vec<ObjectId>,
}

/// Every comment of `page` that is to be seen under `view`, from the top of the page down, and how many
/// more there are than [`MOST_ON_A_PAGE`].
///
/// What §12.5.3's flags hide is left out: a list is no way round them.
#[must_use]
pub fn listed(
    document: &Document,
    page: &Page,
    view: &crate::view::ViewState,
) -> (Vec<ListedComment>, usize) {
    let there: Vec<(ObjectId, Dictionary)> = view
        .seen_on(document, page)
        .into_iter()
        .filter(|(id, dict)| {
            crate::submission::is_markup(document, dict)
                && !crate::annotation::is_watermark(document, dict)
                && crate::annotation::displayed(document, dict, view.annotation(*id))
        })
        .collect();
    if there.is_empty() {
        return (Vec::new(), 0);
    }
    let by_id: BTreeMap<ObjectId, &Dictionary> =
        there.iter().map(|(id, dict)| (*id, dict)).collect();
    let primary_of = |dict: &Dictionary| {
        dict.get("IRT")
            .and_then(pdf_syntax::Object::as_reference)
            .filter(|_| !is_reply(document, dict))
            .filter(|primary| by_id.contains_key(primary))
    };
    let mut grouped: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
    for (id, dict) in &there {
        if let Some(primary) = primary_of(dict) {
            grouped.entry(primary).or_default().push(*id);
        }
    }
    let mut placed: BTreeSet<ObjectId> = BTreeSet::new();
    let mut out: Vec<ListedComment> = Vec::new();
    let mut list = |id: ObjectId, dict: &Dictionary, window: Popup, note: Option<ObjectId>| {
        let Some(rect) = crate::annotation::rectangle(document, dict, "Rect") else {
            return;
        };
        let mut over = vec![id];
        over.extend(grouped.get(&id).into_iter().flatten());
        out.push(ListedComment {
            annotation: id,
            subtype: document
                .get_key(dict, "Subtype")
                .as_name()
                .map_or_default(|name| name.as_bytes().to_vec()),
            note,
            title: window.title,
            text: window.text,
            modified: window.modified,
            colour: window.colour,
            rect,
            replies: window.replies,
            over,
        });
    };
    for window in popups(document, page, view) {
        // not a repair: a popup with no /Parent is the window of nothing on this list.
        let owner = window.parent.unwrap_or(window.annotation);
        placed.extend(
            window
                .replies
                .iter()
                .map(|reply| reply.parent.unwrap_or(reply.annotation)),
        );
        let Some(dict) = by_id.get(&owner) else {
            continue;
        };
        // The primary of a group says what all of it says, and is the one that is listed.
        let (id, dict) = match primary_of(dict).and_then(|id| Some((id, *by_id.get(&id)?))) {
            Some(primary) => primary,
            None => (owner, *dict),
        };
        if placed.insert(id) {
            let note = retyped_by(document, view, &window);
            list(id, dict, window, note);
        }
    }
    let seen = Seen::of(document, view);
    for (id, dict) in &there {
        if placed.contains(id) || primary_of(dict).is_some() {
            continue;
        }
        let retyped = view.note_text(*id);
        if let Some(mut own) = read(seen, *id, dict, retyped) {
            super::show_own_words(&mut own, retyped);
            list(*id, dict, own, None);
        }
    }
    // As one reads: from the top down, and from the left where two stand at one height.
    out.sort_by(|one, other| {
        let (one, other) = (one.rect, other.rect);
        other[3]
            .total_cmp(&one[3])
            .then_with(|| one[0].total_cmp(&other[0]))
    });
    let more = out.len().saturating_sub(MOST_ON_A_PAGE);
    out.truncate(MOST_ON_A_PAGE);
    (out, more)
}

impl ListedComment {
    /// Whether its entries name words of the page, which only a reading of the page's content can tell
    /// ([`Self::marked`]).
    #[must_use]
    pub fn marks_words(&self, document: &Document, view: &crate::view::ViewState) -> bool {
        self.over.iter().any(|id| {
            view.dictionary_shown(document, *id)
                .is_some_and(|dict| dict.get("QuadPoints").is_some())
        })
    }

    /// The words of the page it lies over (§12.5.6.10's `/QuadPoints`), and `None` where there are none.
    #[must_use]
    pub fn marked(
        &self,
        document: &Document,
        view: &crate::view::ViewState,
        page: &Page,
        interpretation: &crate::Interpretation,
    ) -> Option<String> {
        self.over.iter().find_map(|id| {
            let dict = view.dictionary_shown(document, *id)?;
            crate::retrieval::text_under(document, &dict, page, interpretation)
        })
    }
}
