//! What a card says: of one signature, of what only looks like one, and to *Is This Signed?* (ADRs 11106,
//! 11107 and 11428).
//!
//! A card is the box a comment is read in ([`crate::noting`]) with other words: one box in a window, one
//! way to close it.
//!
//! **No card says that anybody forged anything.** A drawn frame is most often the picture of a signature
//! made in another file, so the card says what the frame is and how to get the file.

use pdf_difference::Change;
use viewer_core::{Facts, LooksSigned, SignedBy, Word};

use super::{Of, on_page};
use crate::message_line::{signed, told};
use crate::signed_changes::{Compared, words};

/// What a card holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// What it is of; `None` for the answer to *Is This Signed?*, which is of the whole document.
    pub(crate) of: Option<Of>,
    /// Its head.
    pub(crate) who: String,
    /// What it says.
    pub(crate) words: String,
    /// The signature whose document it offers to show as signed.
    pub(crate) shows: Option<usize>,
    /// Where what it is of stands, in device pixels of the viewport, while that is on the screen.
    pub(crate) quad: Option<[f32; 8]>,
}

/// Why a mark in a signature's box counts for nothing, under every signature that has a box: §12.7.5.5
/// has no program write one there, so whatever stands in it is the file's.
const DRAWN_IN_THE_BOX: &str = "Whatever stands in the box, a tick or a name, was drawn by the document. This \
                                card is the program's.";

/// What a drawn frame is, and what a person can do who needs the signature.
const PART_OF_THE_PAGE: &str = "This is part of the page. It may be the picture of a signature made in another \
                                file, for example before it was printed or put together with others. Whoever \
                                sent this can send you that file.";

/// What a picture in a signature field is while nobody signed there.
const PICTURE_IN_A_FIELD: &str = "Here is a place for a signature, and nobody has signed in this file. What you \
                                  see there is a picture. If you need the signature, ask whoever sent this \
                                  for the signed file.";

/// Said of a file without a signature: a scan is as good as its paper, and this program cannot tell.
const BY_HAND: &str = "If you see a signature written by hand, it is a picture: it may be genuine, and this \
                       program cannot check it.";

/// The question the menu asks, as the menu writes it.
const ASKED: &str = "Is This Signed?";

/// The card of the signature of `by`, whose box is at `quad` on `page`.
pub(super) fn of_a_signature(by: &SignedBy, page: Option<usize>, quad: Option<[f32; 8]>) -> Card {
    let (_, words, _) = signed::entry(by, Word::Signer);
    let place = match page {
        Some(_) => DRAWN_IN_THE_BOX,
        None => "It has no place on any page. Many programs sign so.",
    };
    // The name alone for its head, which is one line and is cut where it is long; whose name it is, and
    // when, is the first sentence beneath.
    let head = by.name.as_ref().map_or_else(
        || "A signature without a name".to_owned(),
        crate::message_line::about::named,
    );
    let first = told::heading(by, Word::Signer);
    // The certificate's name is the one this card has; the other is the file's word against it.
    let typed = by.typed.as_deref().map_or_else(String::new, |typed| {
        format!(
            "{} the signer is “{}”. That name was typed by whoever signed; the certificate has another.\n\n",
            words::THE_DOCUMENT_SAYS,
            crate::untrusted::said(typed, 100)
        )
    });
    Card {
        of: Some(Of::Signature(by.place)),
        who: head,
        words: format!("{first}\n\n{words}\n\n{typed}{place}"),
        shows: Some(by.place),
        quad,
    }
}

/// The card of a drawn frame at `quad`, or of a picture in a field where it `is_a_field`; `address` is where
/// a link on it leads.
pub(super) fn of_a_drawn_one(
    of: Of,
    is_a_field: bool,
    quad: Option<[f32; 8]>,
    address: Option<&str>,
) -> Card {
    let mut words = if is_a_field {
        PICTURE_IN_A_FIELD
    } else {
        PART_OF_THE_PAGE
    }
    .to_owned();
    if let Some(address) = address {
        words.push_str("\n\nThe page has a link here, which was not followed. It leads to ");
        words.push_str(address);
    }
    Card {
        of: Some(of),
        who: "No signature here".to_owned(),
        words,
        shows: None,
        quad,
    }
}

/// Why the changes have no place now, and what brings them back.
pub(super) const HIDDEN: &str = "Pages were put in or taken out since this file was last saved, so the places \
                                 that were changed after signing cannot be shown now. Save, and they are \
                                 there again.";

/// The most changes a card tells one by one.
const TOLD_ONE_BY_ONE: usize = 12;

/// What a card says of one change: what, between whose signatures, and what was there and is there now.
fn told_of(change: &Change, signed: &[SignedBy]) -> Vec<String> {
    let mut said = vec![words::entry(change, signed), words::when(change, signed)];
    if change.is_hidden() {
        said.push(words::NOTHING_TO_SEE.to_owned());
    }
    said.extend(words::before_and_after(change));
    said
}

/// The signature whose version shows what was there: the last of those that are of another version, where
/// it fits.
pub(super) fn shows<'a>(
    changes: impl Iterator<Item = &'a Change>,
    signed: &[SignedBy],
) -> Option<usize> {
    let mut places: Vec<usize> = changes
        .flat_map(|change| change.differs_from.clone())
        .collect();
    places.sort_unstable();
    places
        .into_iter()
        .rev()
        .find(|place| signed.iter().any(|by| by.place == *place && by.fits()))
}

/// The card of `change`, whose place is at `quad`.
pub(super) fn of_a_change(
    of: Of,
    change: &Change,
    signed: &[SignedBy],
    quad: Option<[f32; 8]>,
) -> Card {
    Card {
        of: Some(of),
        who: words::grade(change.grade).to_owned(),
        words: told_of(change, signed).join("\n\n"),
        shows: shows(std::iter::once(change), signed),
        quad,
    }
}

/// The card of several changes, whose places are within `quad`.
pub(super) fn of_changes<'a>(
    of: Of,
    changes: impl Iterator<Item = &'a Change>,
    signed: &[SignedBy],
    quad: Option<[f32; 8]>,
) -> Card {
    let all: Vec<&Change> = changes.collect();
    let grade = all.iter().map(|change| change.grade).max();
    let mut said: Vec<String> = all
        .iter()
        .take(TOLD_ONE_BY_ONE)
        .map(|change| {
            [
                Some(words::entry(change, signed)),
                words::before_and_after(change),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
        })
        .collect();
    let left = all.len().saturating_sub(said.len());
    if left > 0 {
        said.push(format!("And {left} more."));
    }
    Card {
        of: Some(of),
        who: grade.map_or("", words::grade).to_owned(),
        words: said.join("\n\n"),
        shows: shows(all.iter().copied(), signed),
        quad,
    }
}

/// The card that says why no change has a place now.
pub(super) fn of_the_hidden() -> Card {
    Card {
        of: Some(Of::Hidden),
        who: "Changes are hidden until you save".to_owned(),
        words: HIDDEN.to_owned(),
        shows: None,
        quad: None,
    }
}

/// Why there is no changed place to go to.
#[must_use]
pub fn no_change(facts: Option<&Facts>, compared: Option<Compared<'_>>) -> &'static str {
    let signatures = facts.and_then(|facts| facts.signatures.as_deref());
    match (
        facts.and_then(|facts| facts.shown_as_signed.as_ref()),
        signatures,
        compared,
    ) {
        (Some(_), ..) => "This is what was signed, so nothing on it was changed afterwards.",
        (None, Some([]), _) => {
            "Nobody signed this document, so there is nothing to compare it with."
        }
        (None, None, _) => {
            "Whether this document is signed is still being found out. Ask again in a moment."
        }
        (None, Some(_), Some(compared)) if compared.report.is_coming() => {
            "What was changed after signing is still being looked for. Ask again in a moment."
        }
        (None, Some(_), Some(_)) => "No place was changed after signing.",
        (None, Some(_), None) => "What was changed after signing cannot be shown in this document.",
    }
}

/// One drawn frame in a sentence, for the strip's list and for *Is This Signed?*.
pub(super) fn what_looks_signed(looks: &LooksSigned, page: Option<usize>) -> String {
    let on = page.map_or_else(String::new, |page| format!(" on {}", on_page(page)));
    match looks {
        LooksSigned::Words(Some(name)) => {
            format!("The frame with “{name}”{on} is part of the page and no signature.")
        }
        LooksSigned::Words(None) => {
            format!("What looks like a signature{on} is part of the page.")
        }
        LooksSigned::PictureInAnEmptyField => {
            format!("The place for a signature{on} shows a picture, and nobody has signed there.")
        }
    }
}

/// The answer to *Is This Signed?*, from the document's facts and what on its pages only looks signed.
/// There is always one.
pub(super) fn is_this_signed<'a>(
    facts: &Facts,
    compared: Option<Compared<'_>>,
    drawn: impl Iterator<Item = &'a str>,
) -> Card {
    let line = || match compared {
        Some(compared) => signed::line_compared(facts, compared.report),
        None => signed::line(facts),
    };
    let mut words: Vec<String> = Vec::new();
    match (&facts.shown_as_signed, facts.signatures.as_deref()) {
        (None, None) => {
            words.push("That is still being found out. Ask again in a moment.".to_owned());
        }
        (None, Some([])) => {
            words.push("No. This file holds no digital signature.".to_owned());
            words.extend(signed::places(facts.places_to_sign));
        }
        (Some(_), _) => words.extend(line().map(|line| line.sentence)),
        (None, Some(people)) => {
            words.extend(line().map(|line| line.sentence));
            if people.len() > 1 {
                words.push(
                    people
                        .iter()
                        .map(|by| {
                            format!(
                                "{} {}.",
                                told::heading(by, Word::Signer),
                                signed::in_short(by)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        }
    }
    let known = facts.signatures.is_some();
    if known {
        words.extend(drawn.map(str::to_owned));
    }
    if known
        && facts.signatures.as_ref().is_some_and(Vec::is_empty)
        && facts.shown_as_signed.is_none()
    {
        words.push(BY_HAND.to_owned());
    }
    Card {
        of: None,
        who: ASKED.to_owned(),
        words: words.join("\n\n"),
        shows: None,
        quad: None,
    }
}
