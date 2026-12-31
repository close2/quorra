//! What is said after what a person marked was taken out into a new file, or could not be: the report in
//! their words (ADR 11452). [`pdf_transform::redact::Account`] has the counts.

use pdf_transform::redact::{Account, Obstacle, Taken, Where};

use super::about::{NAME_BYTES, counted, saying};
use super::{Act, Kind, Reply, Saying, Subject};
use crate::untrusted::said;

/// How many words the line itself names, and how many places. The rest stand in *Notices*.
const NAMED: usize = 3;

/// What was looked at in the new file, and what nobody can look at.
const LOOKED_AT: &str = "It was opened again after it was written, and searched for the words that went: \
                         the text of each page, bookmarks, title and details, notes, fields and attached \
                         files. Words that are part of a picture elsewhere were not read, so look at the \
                         pages yourself. How wide a word was can still be seen from the gap.";

/// The new file is on the disk as `name`, and `account` says what went and what still stands in it.
pub(super) fn done(name: &str, account: &Account) -> Saying {
    let name = said(name, NAME_BYTES);
    let places: usize = account.taken.iter().map(|page| page.places).sum();
    let went = format!(
        "{} on {} taken out",
        counted(places, "place", "places"),
        counted(account.taken.len(), "page", "pages"),
    );
    let (they, their, whose) = match places {
        1 => ("It", "its", "Its"),
        _ => ("They", "their", "Their"),
    };
    let (kind, sentence) = match (in_the_line(account), account.sought) {
        (Some(still), _) => (
            Kind::MayBeWrong,
            format!("{went}. The new file still says {still}."),
        ),
        (None, None) => (
            Kind::MayBeWrong,
            format!("{went}. The new file could not be searched for what is left."),
        ),
        (None, Some(0)) => (
            Kind::Done,
            format!("{went}. {they} held no words that could be looked for elsewhere."),
        ),
        (None, _) if account.unread > 0 => (
            Kind::MayBeWrong,
            format!(
                "{went}. {whose} words were found nowhere else, but {} could not be looked into.",
                counted(
                    account.unread,
                    "part of the new file",
                    "parts of the new file"
                )
            ),
        ),
        (None, _) => (
            Kind::Done,
            format!("{went}, and {their} words are nowhere else in the new file."),
        ),
    };
    let mut saying = saying(
        Subject::CleanCopy,
        kind,
        sentence,
        format!("The new file is called {name}. {LOOKED_AT} This document is as it was."),
        [
            Some(Act::reply("Open the New File", Reply::OpenTheNewFile)),
            Some(Act::notices("What Was Taken Out")),
        ],
    );
    saying.details = account
        .taken
        .iter()
        .map(of_a_page)
        .chain(account.still.iter().map(|still| {
            format!(
                "Still there {}: {}.",
                place(still.place),
                quoted(&still.words, usize::MAX)
            )
        }))
        .chain((account.unread > 0).then(|| {
            format!(
                "Not looked into: {}.",
                counted(
                    account.unread,
                    "part of the new file",
                    "parts of the new file"
                )
            )
        }))
        .collect();
    saying
}

/// Nothing was written, because something under a mark could not be taken out for certain.
pub(crate) fn not_done(account: &Account) -> Saying {
    let mut kept = account.kept.clone();
    kept.sort_by_key(|(page, _)| *page);
    let (sentence, first) = match kept.first() {
        Some((page, obstacle)) => (
            format!(
                "Nothing was written. What is marked on page {page} cannot be taken out for certain, \
                 because of {}.",
                in_the_way(*obstacle)
            ),
            Some(Act::reply(
                "Show the Page",
                Reply::GoToPage(page.saturating_sub(1)),
            )),
        ),
        None => ("Nothing was written.".to_owned(), None),
    };
    let mut saying = saying(
        Subject::CleanCopy,
        Kind::MayBeWrong,
        sentence,
        "A file in which one marked place is only covered looks like one that is done, so none is \
         written. Take back the marks on the pages named here, or put smaller ones there that leave out \
         what is in the way, and the rest can be taken out. This document is as it was.",
        [first, Some(Act::notices("Why?"))],
    );
    saying.details = kept
        .iter()
        .map(|(page, obstacle)| format!("Page {page}: {}.", in_the_way(*obstacle)))
        .collect();
    saying
}

/// What went from one page.
fn of_a_page(page: &Taken) -> String {
    let parts: Vec<String> = [
        (page.letters, "letter", "letters"),
        (page.pictures, "part of a picture", "parts of pictures"),
        (page.drawings, "line or area", "lines or areas"),
        (page.notes, "note, link or field", "notes, links or fields"),
    ]
    .into_iter()
    .filter(|(many, ..)| *many > 0)
    .map(|(many, one, more)| counted(many, one, more))
    .collect();
    let went = if parts.is_empty() {
        "nothing stood there".to_owned()
    } else {
        parts.join(", ")
    };
    format!(
        "Page {}, {}: {went}.",
        page.page,
        counted(page.places, "place", "places")
    )
}

/// The words that still stand, and where, as the line has room for them.
fn in_the_line(account: &Account) -> Option<String> {
    let mut words: Vec<String> = Vec::new();
    for word in account.still.iter().flat_map(|still| &still.words) {
        if !words.contains(word) {
            words.push(word.clone());
        }
    }
    let first = account.still.first()?;
    let more = match account.still.len().saturating_sub(1) {
        0 => String::new(),
        more => format!(" and in {}", counted(more, "other place", "other places")),
    };
    Some(format!(
        "{} {}{more}",
        quoted(&words, NAMED),
        place(first.place)
    ))
}

/// `words` in quotation marks, the first `most` of them.
fn quoted(words: &[String], most: usize) -> String {
    if words.is_empty() {
        return "a part of a word".to_owned();
    }
    let mut out: Vec<String> = words
        .iter()
        .take(most)
        .map(|word| format!("\"{}\"", said(word, NAME_BYTES)))
        .collect();
    match words.len().saturating_sub(most) {
        0 => {}
        1 => out.push("1 more word".to_owned()),
        more => out.push(format!("{more} more words")),
    }
    out.join(", ")
}

fn place(place: Where) -> String {
    match place {
        Where::Page(page) => return format!("on page {page}"),
        Where::Details => "in its title or other details",
        Where::Bookmarks => "in a bookmark",
        Where::Files => "in an attached file",
        Where::Fields => "in a form field",
        Where::Notes => "in a note or a link",
        Where::ScreenReader => "in what a screen reader is told",
        Where::Scripts => "in a script",
        Where::Names => "in the name of a layer or a place",
        Where::Elsewhere => "in a part that no page shows",
    }
    .to_owned()
}

const fn in_the_way(obstacle: Obstacle) -> &'static str {
    match obstacle {
        Obstacle::Letters => "how letters are stored there",
        Obstacle::Picture => "how a picture is stored there",
        Obstacle::Drawing => "how a drawing or a colour is stored there",
        Obstacle::Part => "a part stored by itself",
        Obstacle::Page => "how the page or a mark on it is stored",
    }
}

#[cfg(test)]
mod tests {
    use pdf_transform::redact::{Account, Obstacle, Still, Taken, Where};

    use super::super::Kind;
    use super::{done, not_done};

    fn two_pages() -> Account {
        let page = |page, places| Taken {
            page,
            places,
            letters: 12,
            pictures: 1,
            drawings: 0,
            notes: 0,
        };
        Account {
            taken: vec![page(1, 2), page(4, 1)],
            sought: Some(1),
            ..Account::default()
        }
    }

    #[test]
    fn what_went_is_counted_and_gone_is_said_where_nothing_was_found() {
        let saying = done("letter.blacked-out.pdf", &two_pages());
        assert!(!saying.goes_by_itself(), "it is what the person waited for");
        assert_eq!(saying.kind, Kind::Done);
        assert_eq!(
            saying.sentence,
            "3 places on 2 pages taken out, and their words are nowhere else in the new file."
        );
        assert!(saying.longer.contains("letter.blacked-out.pdf"));
        assert_eq!(
            saying.details,
            [
                "Page 1, 2 places: 12 letters, 1 part of a picture.",
                "Page 4, 1 place: 12 letters, 1 part of a picture."
            ]
        );
    }

    /// A word that still stands is in the line itself: nobody has to open anything to learn it.
    #[test]
    fn what_is_still_there_is_in_the_line() {
        let still = |place| Still {
            place,
            words: vec!["Miller".to_owned()],
        };
        let account = Account {
            still: vec![still(Where::Page(2)), still(Where::Bookmarks)],
            ..two_pages()
        };
        let saying = done("a.pdf", &account);
        assert_eq!(saying.kind, Kind::MayBeWrong);
        assert_eq!(
            saying.sentence,
            "3 places on 2 pages taken out. The new file still says \"Miller\" on page 2 and in 1 \
             other place."
        );
        assert_eq!(
            saying.details.last().map(String::as_str),
            Some("Still there in a bookmark: \"Miller\".")
        );
        let unsearched = Account {
            sought: None,
            ..two_pages()
        };
        assert_eq!(done("a.pdf", &unsearched).kind, Kind::MayBeWrong);
        let unread = Account {
            unread: 2,
            ..two_pages()
        };
        assert_eq!(done("a.pdf", &unread).kind, Kind::MayBeWrong);
    }

    #[test]
    fn a_refusal_names_the_page_and_what_is_in_the_way() {
        let account = Account {
            kept: vec![(7, Obstacle::Picture), (3, Obstacle::Letters)],
            ..Account::default()
        };
        let saying = not_done(&account);
        assert_eq!(saying.kind, Kind::MayBeWrong);
        assert!(saying.sentence.contains("on page 3"), "{}", saying.sentence);
        assert_eq!(saying.details.len(), 2);
    }
}
