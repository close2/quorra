//! Every sentence about what was changed after signing (ADRs 11102 and 11105), for the line above the
//! page, the strip beside it, its cards and a screen reader's list.
//!
//! **What is never said** decides the wording as much as what is: who changed it, for the file does not
//! know; that nothing changed, unless [`Report::is_unchanged`]; that these places are the only ones; that
//! a document is valid, safe, genuine, fake or forged. What the document says of itself stands behind
//! [`THE_DOCUMENT_SAYS`], cut and made harmless, so that it never speaks with this program's voice.
//!
//! A signer is named as the line above the page names them, from the same [`SignedBy`]. Whether anybody
//! vouches for the name is that line's to say (ADR 10900).

use pdf_difference::{
    CannotSay, Change, Elsewhere, Grade, Kind, NotCompared, On, Property, Report, Value, What,
    WhatHappened,
};
use viewer_core::{Finding, FindingAbout, SignedBy};

use crate::message_line::signed::people;
use crate::untrusted::said;

/// Over what has no place on a page, at the foot of the strip.
pub const NOT_ON_THE_PAGE: &str = "Not on the page";
/// Over the picture of a place as it was signed.
pub const SIGNED_WAS: &str = "Signed was:";
/// Over the picture of a place as it is.
pub const NOW: &str = "Now:";
/// Over what lies beneath something that covers it.
pub const UNDER_IT: &str = "Under it:";
/// Before words of the document's own.
pub const THE_DOCUMENT_SAYS: &str = "The document says:";
/// At a place nobody can see.
pub const NOTHING_TO_SEE: &str = "Nothing is to be seen here.";
/// Why no place is marked in a document whose signed bytes are others.
pub const NOBODY_CAN_TELL_WHERE: &str = "Nobody can tell where.";

/// The most bytes of the document's own words that are quoted.
const QUOTED: usize = 200;

/// The one line above the page about what was changed, and how loud it is; `None` while nothing is known
/// or where nothing may be said.
#[must_use]
pub fn line(report: &Report, signed: &[SignedBy]) -> Option<(Grade, String)> {
    let changes = report.changes();
    let of = |grade| -> Vec<&Change> {
        changes
            .iter()
            .filter(|change| change.grade == grade)
            .collect()
    };
    let (loud, told) = (of(Grade::Loud), of(Grade::Told));
    if !loud.is_empty() {
        return Some((Grade::Loud, warning(&loud, report.at_least(), signed)));
    }
    if let Some(sentence) = cannot_say(report) {
        return Some((Grade::Loud, sentence));
    }
    match told[..] {
        [] => {}
        [one] if !report.at_least() => return Some((Grade::Told, entry(one, signed))),
        _ => {
            let many = count(told.len(), "thing was", "things were", report.at_least());
            let who = signers(told.iter().copied(), signed);
            let sentence = format!(
                "{many} added or changed after {who} signed. What was found covers nothing that was \
                 signed."
            );
            return Some((Grade::Told, sentence));
        }
    }
    let survey = report.survey().filter(|_| report.is_unchanged())?;
    let filled: Vec<&Change> = changes
        .iter()
        .filter(|change| {
            matches!(
                change.what,
                What::Place {
                    kind: Kind::Field(_),
                    ..
                }
            )
        })
        .collect();
    let sentence = if filled.is_empty() {
        let mut versions = survey.versions.iter().map(|version| version.signature);
        match (versions.next(), versions.next()) {
            // The name is the certificate's word, and here nobody vouches for it.
            (Some(only), None) if !is_confirmed(only, signed) => {
                "You see what was signed.".to_owned()
            }
            _ => {
                let versions = survey.versions.iter().map(|version| version.signature);
                format!("You see what {} signed.", names(versions, signed))
            }
        }
    } else {
        // Who signed after they were filled in signed them as they are.
        let who = signers(filled.iter().copied(), signed);
        let fields = count(filled.len(), "field was", "fields were", false);
        format!("{fields} filled in after {who} signed, as is allowed. Nothing else was changed.")
    };
    Some((Grade::Quiet, sentence))
}

/// The line where something is a warning.
fn warning(loud: &[&Change], at_least: bool, signed: &[SignedBy]) -> String {
    if let ([one], false) = (loud, at_least)
        && !is_another_page_content(one)
    {
        return entry(one, signed);
    }
    let who = signers(loud.iter().copied(), signed);
    let places = loud
        .iter()
        .all(|change| matches!(change.what, What::Place { .. }));
    let what = if places {
        let mut pages: Vec<usize> = loud.iter().filter_map(|change| change.page()).collect();
        pages.sort_unstable();
        pages.dedup();
        let where_ = match pages[..] {
            [page] => format!("on page {}", number(page)),
            _ => format!("on {} pages", pages.len()),
        };
        let is = if loud.len() == 1 { "is" } else { "are" };
        let many = count(loud.len(), "place", "places", at_least);
        format!("{many} {where_} {is} different.")
    } else {
        let is = count(loud.len(), "thing is", "things are", at_least);
        format!("{is} different.")
    };
    // Where every change came before one signature, its signer saw what is there now.
    let covering = loud
        .iter()
        .map(|change| change.before)
        .reduce(|a, b| if a == b { a } else { None })
        .flatten();
    match covering {
        Some(after) => {
            let after = names([after], signed);
            format!(
                "{after} signed what you see. {who} signed another version: {}",
                in_the_middle(&what)
            )
        }
        None => format!("This is not what {who} signed. {what}"),
    }
}

/// Whether it is a visible change of what the page itself holds, which is counted by its places.
fn is_another_page_content(change: &Change) -> bool {
    matches!(
        change.what,
        What::Place {
            kind: Kind::Text | Kind::Picture | Kind::Drawing | Kind::Unknown,
            ..
        }
    ) && !change.is_hidden()
}

/// Of what it cannot be said whether it was changed; `None` where there is nothing of that kind.
#[must_use]
pub fn cannot_say(report: &Report) -> Option<String> {
    match report.cannot_say() {
        CannotSay::Nothing => None,
        CannotSay::Pages(pages) => Some(match pages[..] {
            [page] => format!(
                "Part of page {} could not be drawn here, so we cannot say whether it is as signed.",
                number(page)
            ),
            _ => format!(
                "Parts of {} pages could not be drawn here, so we cannot say whether they are as signed.",
                pages.len()
            ),
        }),
        CannotSay::TheDocument => {
            let is_broken = report.survey().is_some_and(|survey| {
                survey
                    .left_out
                    .iter()
                    .any(|(_, why)| *why == NotCompared::DoesNotFit)
            });
            Some(if is_broken {
                format!(
                    "The file was altered or damaged after it was signed. {NOBODY_CAN_TELL_WHERE}"
                )
            } else {
                "This file could not be compared here with what was signed, so we cannot say whether \
                 it was changed."
                    .to_owned()
            })
        }
    }
}

/// A change as one whole sentence, with its page: what a screen reader reads and what a window writes
/// where there is no room for a picture.
#[must_use]
pub fn entry(change: &Change, signed: &[SignedBy]) -> String {
    let who = signers([change], signed);
    match &change.what {
        What::Place { page, kind, .. } => placed(change, kind, number(*page), &who),
        What::FieldUnlikeItsBox { value, .. } => format!(
            "The field “{}” was changed after {who} signed, and its picture on the page is still the old one.",
            quoted(&value.name)
        ),
        What::PageAdded(page) => {
            format!("Page {} was added after {who} signed.", number(*page))
        }
        What::PageTakenOut(gap) => match gap.after {
            Some(after) => format!(
                "A page that {who} signed is missing: it stood after page {}.",
                number(after)
            ),
            None => format!("A page that {who} signed is missing: it was the first."),
        },
        What::PagesReordered => {
            format!("The pages stood in another order when {who} signed.")
        }
        What::PageReshaped(page) => format!(
            "Page {} was turned, cut or made another size after {who} signed.",
            number(*page)
        ),
        What::PageWrittenAnew(page) => format!(
            "Page {} was written anew after {who} signed. We found no difference in what it shows.",
            number(*page)
        ),
        What::PictureStoredAgain { page, .. } => format!(
            "A picture on page {} was stored again after {who} signed. We found no difference in what \
             it shows.",
            number(*page)
        ),
        What::Elsewhere(elsewhere) => not_on_a_page(elsewhere, &who, signed),
    }
}

/// [`entry`] of a place.
fn placed(change: &Change, kind: &Kind, page: usize, who: &str) -> String {
    let what = match kind {
        Kind::Text => "Text",
        Kind::Picture => "A picture",
        Kind::Drawing => "Lines or colours",
        Kind::Comment => "A comment or mark",
        Kind::Field(_) => "A field",
        Kind::Signature => "The box of a signature",
        Kind::Unknown => "Something",
    };
    if change.is_hidden() {
        return format!("{what} that cannot be seen changed on page {page} after {who} signed.");
    }
    if change.covers() {
        return format!("{what} made or changed after {who} signed covers part of page {page}.");
    }
    match kind {
        Kind::Text | Kind::Picture | Kind::Drawing | Kind::Unknown => {
            format!(
                "Page {page} is not what {who} signed: {} different here.",
                match kind {
                    Kind::Text => "the text is",
                    Kind::Picture => "a picture is",
                    Kind::Drawing => "lines or colours are",
                    _ => "something is",
                }
            )
        }
        Kind::Comment => format!(
            "A comment or mark on page {page} was added, changed or removed after {who} signed. It \
             covers nothing that was signed."
        ),
        Kind::Field(None) => {
            format!("A field on page {page} shows other words than when {who} signed.")
        }
        Kind::Field(Some(value)) => format!(
            "The field “{}” on page {page} was filled in or changed after {who} signed.",
            quoted(&value.name)
        ),
        Kind::Signature if is_another_look(change) => format!(
            "The box of a signature on page {page} shows something else than when {who} signed."
        ),
        Kind::Signature => {
            format!("A signature was added to page {page} after {who} signed.")
        }
    }
}

/// Whether the box of a signature shows something else than it did when that signature was there already.
fn is_another_look(change: &Change) -> bool {
    matches!(
        &change.what,
        What::Place { place, .. }
            if matches!(place.on, On::AnAnnotation { was_signed: true, .. })
    )
}

/// [`entry`] of what no page shows.
fn not_on_a_page(elsewhere: &Elsewhere, who: &str, signed: &[SignedBy]) -> String {
    let happened = |what: WhatHappened| match what {
        WhatHappened::Added => "added to the file",
        WhatHappened::Removed => "removed from the file",
        WhatHappened::Changed => "changed",
    };
    match elsewhere {
        Elsewhere::Script(what) => format!(
            "A script was {} after {who} signed; it did not run.",
            happened(*what)
        ),
        Elsewhere::Action(what) => format!(
            "Something the file does by itself or on a click was {} after {who} signed.",
            happened(*what)
        ),
        Elsewhere::Attachment {
            name,
            happened: what,
        } => format!(
            "The attached file “{}” was {} after {who} signed.",
            quoted(name),
            happened(*what)
        ),
        Elsewhere::Property { which, .. } => {
            let which = match which {
                Property::Title => "title of the document was",
                Property::Author => "author named in the file was",
                Property::Subject => "subject named in the file was",
                Property::Keywords => "keywords of the file were",
                _ => "description of the file was",
            };
            format!("The {which} changed after {who} signed.")
        }
        Elsewhere::FieldValue { name, .. } => format!(
            "The field “{}” was filled in or changed after {who} signed.",
            quoted(name)
        ),
        Elsewhere::SignatureTakenOut { .. } => {
            let mut gone = signed
                .iter()
                .filter(|by| by.findings.contains(&Finding::TakenOut));
            // A field's name says nothing to a person; whose signature it held does, where only one can be meant.
            match (gone.next(), gone.next()) {
                (Some(by), None) if by.name.is_some() => format!(
                    "The signature of {} was taken out of the file afterwards.",
                    names([by.place], signed)
                ),
                _ => format!("A signature was taken out of the file after {who} signed."),
            }
        }
        Elsewhere::Annotation { .. } => format!(
            "A comment or mark that is not to be seen was added, changed or removed after {who} signed."
        ),
        Elsewhere::Layers => {
            format!("Which layers are shown was changed after {who} signed.")
        }
        // Whatever else there is is told as this, never passed over.
        _ => format!(
            "Something in the file was changed after {who} signed, and we do not know what it is."
        ),
    }
}

/// The word that tells how loud a change is, at the head of its flag. No meaning is told by a colour or
/// a shape alone.
#[must_use]
pub const fn grade(grade: Grade) -> &'static str {
    match grade {
        Grade::Loud => "Not as signed",
        Grade::Told => "For information",
        Grade::Quiet => "Nothing unusual",
    }
}

/// The few words under [`grade`] on a change's flag: what was signed there where that is words, or else
/// what happened.
#[must_use]
pub fn in_short(change: &Change) -> String {
    let field = |value: &Value| format!("Field “{}”", quoted(&value.name));
    match &change.what {
        What::Place { .. } if change.is_hidden() => "Something that cannot be seen".to_owned(),
        What::Place { .. } if change.covers() => match its_own_words(change) {
            (Some(beneath), _) => format!("{UNDER_IT} “{beneath}”"),
            (None, _) => "Covers part of the page".to_owned(),
        },
        What::Place { kind, .. } => match kind {
            Kind::Text => match its_own_words(change) {
                (Some(was), _) => format!("{SIGNED_WAS} “{was}”"),
                (None, _) => "Text was added".to_owned(),
            },
            Kind::Picture => "A picture is different".to_owned(),
            Kind::Drawing => "Lines or colours are different".to_owned(),
            Kind::Comment => "A comment or mark".to_owned(),
            Kind::Field(Some(value)) => field(value),
            Kind::Field(None) => "A field".to_owned(),
            Kind::Signature if is_another_look(change) => {
                "A signature's box is different".to_owned()
            }
            Kind::Signature => "A signature".to_owned(),
            Kind::Unknown => "Something is different".to_owned(),
        },
        What::FieldUnlikeItsBox { value, .. } => format!("{} says something else", field(value)),
        What::PageAdded(_) => "This page was added".to_owned(),
        What::PageTakenOut(_) => "A page is missing".to_owned(),
        What::PagesReordered => "The pages stood in another order".to_owned(),
        What::PageReshaped(_) => "Turned, cut or made another size".to_owned(),
        What::PageWrittenAnew(_) => "Written anew, looks the same".to_owned(),
        What::PictureStoredAgain { .. } => "A picture was stored again".to_owned(),
        What::Elsewhere(elsewhere) => match elsewhere {
            Elsewhere::Script(_) => "A script".to_owned(),
            Elsewhere::Action(_) => "What the file does by itself".to_owned(),
            Elsewhere::Attachment { .. } => "An attached file".to_owned(),
            Elsewhere::Property { .. } => "The description of the file".to_owned(),
            Elsewhere::FieldValue { name, .. } => format!("Field “{}”", quoted(name)),
            Elsewhere::SignatureTakenOut { .. } => "A signature was taken out".to_owned(),
            Elsewhere::Annotation { .. } => "A comment that is not to be seen".to_owned(),
            Elsewhere::Layers => "Which layers are shown".to_owned(),
            _ => "Something we do not know".to_owned(),
        },
    }
}

/// What stands at a change before and after, in the document's own words and marked as those: a part of a
/// card. `None` where the document says nothing in words there.
#[must_use]
pub fn before_and_after(change: &Change) -> Option<String> {
    let (was, is) = its_own_words(change);
    if was.is_none() && is.is_none() {
        return None;
    }
    let or_nothing = |words: Option<String>| {
        words.map_or_else(|| "nothing".to_owned(), |words| format!("“{words}”"))
    };
    Some(if change.covers() {
        // A picture or a line beneath it has no words, and is not nothing.
        let beneath = was.map_or_else(String::new, |was| format!("\n{UNDER_IT} “{was}”"));
        let now = is.map_or_else(String::new, |is| format!("\n{NOW} “{is}”"));
        format!("{THE_DOCUMENT_SAYS}{beneath}{now}")
    } else {
        format!(
            "{THE_DOCUMENT_SAYS}\n{SIGNED_WAS} {}\n{NOW} {}",
            or_nothing(was),
            or_nothing(is)
        )
    })
}

/// When it was changed, for its card: between which signatures, and whose covers what is there now.
#[must_use]
pub fn when(change: &Change, signed: &[SignedBy]) -> String {
    let who = signers([change], signed);
    match change.before {
        None => format!("Changed after {who} signed."),
        Some(before) => {
            let before = names([before], signed);
            format!(
                "Changed after {who} signed and before {before} signed. The signature of {before} covers \
                 what is there now."
            )
        }
    }
}

/// What the document says at a change, before and after, for its card: before is what lies beneath where
/// something covers the page. Each is to stand behind
/// [`THE_DOCUMENT_SAYS`]; both are `None` where it says nothing in words.
#[must_use]
pub fn its_own_words(change: &Change) -> (Option<String>, Option<String>) {
    let of_value = |value: &Value| (value.was.clone(), value.is.clone());
    let (was, is) = match &change.what {
        What::Place {
            kind: Kind::Field(Some(value)),
            ..
        }
        | What::FieldUnlikeItsBox { value, .. } => of_value(value),
        What::Place { place, .. } => {
            let was = match &place.on {
                On::AnAnnotation { covers_words, .. } if change.covers() => covers_words,
                _ => &place.was,
            };
            (Some(was.join(" ")), Some(place.is.join(" ")))
        }
        What::Elsewhere(
            Elsewhere::Property { was, is, .. } | Elsewhere::FieldValue { was, is, .. },
        ) => (was.clone(), is.clone()),
        _ => (None, None),
    };
    let words = |words: Option<String>| words.filter(|words| !words.is_empty()).map(|w| quoted(&w));
    (words(was), words(is))
}

/// The document's own words, cut and made harmless.
fn quoted(words: &str) -> String {
    said(words, QUOTED)
}

/// A page as a person counts them.
fn number(page: usize) -> usize {
    page.saturating_add(1)
}

/// `many` of something, after *at least* where more may be found.
fn count(many: usize, one: &str, several: &str, at_least: bool) -> String {
    let at_least = if at_least { "At least " } else { "" };
    let of = if many == 1 { one } else { several };
    format!("{at_least}{many} {of}")
}

/// A sentence as it stands behind a colon, without its capital.
fn in_the_middle(sentence: &str) -> String {
    let mut letters = sentence.chars();
    let first = letters.next();
    first
        .into_iter()
        .flat_map(char::to_lowercase)
        .chain(letters)
        .collect()
}

/// Those whose signed version is another than what is there, in any of `changes`.
fn signers<'a>(changes: impl IntoIterator<Item = &'a Change>, signed: &[SignedBy]) -> String {
    let mut places: Vec<usize> = changes
        .into_iter()
        .flat_map(|change| &change.differs_from)
        .copied()
        .collect();
    let mut known = std::collections::BTreeSet::new();
    places.retain(|place| known.insert(*place));
    names(places, signed)
}

/// Whether nothing stands against who signed as the signature at `place` says.
fn is_confirmed(place: usize, signed: &[SignedBy]) -> bool {
    signed
        .iter()
        .filter(|by| by.place == place)
        .flat_map(|by| &by.findings)
        .all(|finding| finding.about() != FindingAbout::WhoSigned)
}

/// The signers at these places among the document's signatures, in this order.
fn names(places: impl IntoIterator<Item = usize>, signed: &[SignedBy]) -> String {
    let who: Vec<&SignedBy> = places
        .into_iter()
        .filter_map(|place| signed.iter().find(|by| by.place == place))
        .collect();
    people(&who).unwrap_or_else(|| {
        if who.len() > 1 {
            "the signers".to_owned()
        } else {
            "the signer".to_owned()
        }
    })
}
