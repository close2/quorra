//! What a card says: of one signature, of what only looks like one, and to *Is This Signed?* (ADRs 11106,
//! 11107 and 11428).
//!
//! A card is the box a comment is read in ([`crate::noting`]) with other words: one box in a window, one
//! way to close it.
//!
//! **No card says that anybody forged anything.** A drawn frame is most often the picture of a signature
//! made in another file, so the card says what the frame is and how to get the file.

use viewer_core::{Facts, LooksSigned, SignedBy, Word};

use super::{Of, on_page};
use crate::message_line::{signed, told};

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
    Card {
        of: Some(Of::Signature(by.place)),
        who: head,
        words: format!("{first}\n\n{words}\n\n{place}"),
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
pub(super) fn is_this_signed<'a>(facts: &Facts, drawn: impl Iterator<Item = &'a str>) -> Card {
    let mut words: Vec<String> = Vec::new();
    match (&facts.shown_as_signed, facts.signatures.as_deref()) {
        (None, None) => {
            words.push("That is still being found out. Ask again in a moment.".to_owned());
        }
        (None, Some([])) => {
            words.push("No. This file holds no digital signature.".to_owned());
            words.extend(signed::places(facts.places_to_sign));
        }
        (Some(_), _) => words.extend(signed::line(facts).map(|line| line.sentence)),
        (None, Some(people)) => {
            words.extend(signed::line(facts).map(|line| line.sentence));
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
