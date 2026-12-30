//! What a sentence is where a person reads it, and what it is where somebody looks for the exact words.
//!
//! One sentence often goes to both: a window shows it, and the terminal prints it. A clause of the
//! standard, the name of a key in the file or the number of a decision helps whoever looks for it and
//! tells nobody else anything, and neither does a word for the command line. So a sentence of this program says what is the matter in words anybody
//! knows, and **states its source in brackets of their own** that begin with one of [`OPENS`]:
//! *the file is encrypted (ISO 32000-2 §7.6)*. The terminal has all of it. A window shows [`plain`], which
//! leaves those brackets out (ADR 11304).
//!
//! A few sentences are not this program's to word: the reasons the reader of a file gives, hundreds of
//! them, reach a window inside one of its own. Where one names a clause or a key outside such brackets,
//! [`plain`] puts [`EXACT_WORDS_ELSEWHERE`] in its place, so that none can reach a window.
//!
//! **What a document or a person names is not the program's word.** A file may be called
//! `Vertrag (§5).pdf`: brackets that belong to a file's name stay, and so does what stands in quotation
//! marks or in the isolates a question puts a document's string in.

use std::borrow::Cow;

/// How brackets begin that state a source.
pub const OPENS: [&str; 11] = [
    "(ISO 32000-2",
    "(ISO 19005",
    "(ISO 21757",
    "(\u{a7}",
    "(Table ",
    "(Annex ",
    "(ADR",
    "(RFC ",
    "(ETSI ",
    "(CLAUDE.md",
    "(--",
];

/// The names the format gives an action, said before a colon in front of what became of one
/// (`GoToR: chapter2.pdf was not supplied`): a person clicked a link and knows none of them.
const ACTIONS: [&str; 19] = [
    "GoToR: ",
    "GoToE: ",
    "Launch: ",
    "Thread: ",
    "ImportData: ",
    "import-data: ",
    "SubmitForm: ",
    "submit-form answer: ",
    "submit-form: ",
    "link: ",
    "ResetForm: ",
    "Rendition: ",
    "Movie: ",
    "JavaScript: ",
    "GoTo3DView: ",
    "RichMediaExecute: ",
    "named page: ",
    "transition: ",
    "presentation: ",
];

/// What stands in a window for a part of a sentence that has only the format's own words.
pub const EXACT_WORDS_ELSEWHERE: &str =
    "there is a detail that only the exact words of the format describe";

/// `said` as a window shows it: without its sources, and without anything that names a clause or a key.
///
/// The parts of a sentence, or of several joined by `; `, are looked at one by one, so that one part in
/// the format's words does not take the others with it. `note: ` and `page 3: ` before them stay.
#[must_use]
pub fn plain(said: &str) -> Cow<'_, str> {
    if said.contains('\n') {
        let lines: Vec<Cow<'_, str>> = said.split('\n').map(plain).collect();
        return Cow::Owned(lines.join("\n"));
    }
    let bare = without_the_action(without_sources(said));
    if !names_the_format(&bare) {
        return bare;
    }
    let (before, parts) = prefix(&bare);
    let mut kept: Vec<&str> = Vec::new();
    let mut elsewhere = false;
    for part in parts.split("; ") {
        if !names_the_format(part) {
            kept.push(part);
            continue;
        }
        // What stands before a colon is often the whole of what a reader needs, and only the
        // detail after it is in the format's words.
        if let Some(colon) = part
            .match_indices(": ")
            .map(|(at, _)| at)
            .take_while(|at| !part.get(..*at).is_some_and(names_the_format))
            .last()
        {
            kept.push(part.get(..colon).unwrap_or_default());
        }
        if !std::mem::replace(&mut elsewhere, true) {
            kept.push(EXACT_WORDS_ELSEWHERE);
        }
    }
    Cow::Owned(format!("{before}{}", kept.join("; ")))
}

/// [`plain`] of each of `notes` as a sentence of its own, none twice.
#[must_use]
pub fn sentences(notes: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for note in notes {
        let words = sentence(&plain(note));
        if !words.is_empty() && !kept.contains(&words) {
            kept.push(words);
        }
    }
    kept
}

/// `words` with a capital letter in front and a full stop behind. A name of a file or a site that
/// begins them stays as it is written.
fn sentence(words: &str) -> String {
    let words = words.trim();
    let first = words.split_whitespace().next().unwrap_or_default();
    let is_a_word = first
        .trim_end_matches([',', ':', ';'])
        .chars()
        .all(|character| character.is_lowercase() || character == '\'' || character == '\u{2019}');
    let mut letters = words.chars();
    let mut said = match letters.next() {
        Some(letter) if is_a_word => letter.to_uppercase().chain(letters).collect(),
        _ => words.to_owned(),
    };
    if !said.is_empty() && !said.ends_with(['.', '!', '?', '\u{2026}']) {
        said.push('.');
    }
    said
}

/// `said` without one of [`ACTIONS`] where it begins, or where what became of a link does.
fn without_the_action(said: Cow<'_, str>) -> Cow<'_, str> {
    let at = prefix(&said).0.len();
    let begins = said.get(at..).unwrap_or_default();
    let link = begins
        .find(" — ")
        .map(|dash| dash.saturating_add(" — ".len()));
    let found = [Some(0), link].into_iter().flatten().find_map(|skip| {
        let rest = begins.get(skip..)?;
        ACTIONS
            .iter()
            .find(|action| rest.starts_with(**action))
            .map(|action| (at.saturating_add(skip), action.len()))
    });
    let Some((from, length)) = found else {
        return said;
    };
    let mut kept = said.into_owned();
    kept.replace_range(from..from.saturating_add(length), "");
    Cow::Owned(kept)
}

/// The marks before a sentence that say what it is about, and the sentence.
fn prefix(said: &str) -> (&str, &str) {
    let mut at = 0;
    let rest = |at: usize| said.get(at..).unwrap_or_default();
    if rest(at).starts_with("note: ") {
        at = "note: ".len();
    }
    if let Some(page) = rest(at).strip_prefix("page ") {
        let digits = page.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && page
                .get(digits..)
                .is_some_and(|after| after.starts_with(": "))
        {
            at = at.saturating_add("page : ".len()).saturating_add(digits);
        }
    }
    said.split_at_checked(at).unwrap_or(("", said))
}

/// `said` without its bracketed sources, each with the space before it.
fn without_sources(said: &str) -> Cow<'_, str> {
    let mut kept = String::new();
    let mut from = 0;
    let mut looked = 0;
    while let Some(opens) = next_source(said, looked) {
        let closes = closing(said, opens);
        let after = said.get(closes..).unwrap_or_default();
        looked = closes;
        if belongs_to_a_name(after) {
            continue;
        }
        kept.push_str(
            said.get(from..opens)
                .unwrap_or_default()
                .trim_end_matches(' '),
        );
        from = closes;
    }
    if from == 0 {
        return Cow::Borrowed(said);
    }
    let mut after = said.get(from..).unwrap_or_default();
    // A source that quotes a file's own unmatched bracket closed there, and left its own behind.
    if kept.matches('(').count() <= kept.matches(')').count() {
        after = after.strip_prefix(')').unwrap_or(after);
    }
    kept.push_str(after);
    Cow::Owned(kept.trim_start().to_owned())
}

/// Where the next brackets stating a source open, at or after `from`.
fn next_source(said: &str, from: usize) -> Option<usize> {
    own_words(said)
        .filter(|(at, character, _)| *at >= from && *character == '(')
        .map(|(at, _, _)| at)
        .find(|at| {
            said.get(*at..)
                .is_some_and(|here| OPENS.iter().any(|opening| here.starts_with(opening)))
        })
}

/// The characters of `said` that are this program's, each with its place and the one before it: not what
/// stands in quotation marks or in an isolate, which a document or a person wrote.
fn own_words(said: &str) -> impl Iterator<Item = (usize, char, char)> + '_ {
    let mut quoted = false;
    let mut isolated = 0_usize;
    let mut before = ' ';
    said.char_indices().filter_map(move |(at, character)| {
        let last = std::mem::replace(&mut before, character);
        match character {
            '\u{2068}' => isolated = isolated.saturating_add(1),
            '\u{2069}' => isolated = isolated.saturating_sub(1),
            '"' if last != '\\' => quoted = !quoted,
            _ if quoted || isolated > 0 => {}
            _ => return Some((at, character, last)),
        }
        None
    })
}

/// Just past the bracket that closes the one at `opens`, or the end where a bound cut the sentence.
fn closing(said: &str, opens: usize) -> usize {
    let mut depth = 0_usize;
    for (at, byte) in said.bytes().enumerate().skip(opens) {
        match byte {
            b'(' => depth = depth.saturating_add(1),
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at.saturating_add(1);
                }
            }
            _ => {}
        }
    }
    said.len()
}

/// Whether what follows a bracket is the rest of a file's name: `.pdf` after `Vertrag (§5)`.
fn belongs_to_a_name(after: &str) -> bool {
    let mut following = after.chars();
    following.next() == Some('.') && following.next().is_some_and(char::is_alphanumeric)
}

/// Whether `said` names a clause, a table, another standard, a decision of this project or a key of the
/// format, outside quotation marks.
#[must_use]
pub fn names_the_format(said: &str) -> bool {
    own_words(said).any(|(at, character, before)| {
        let rest = said.get(at..).unwrap_or_default();
        match character {
            '\u{a7}' => is_a_clause(rest),
            '/' => !before.is_alphanumeric() && !"./\\:}~-_".contains(before) && is_a_key(rest),
            'I' | 'T' | 'A' | 'C' => !before.is_alphanumeric() && is_a_reference(rest),
            _ => false,
        }
    })
}

/// `§7.6` and `§K.2`, and not the `§5` of somebody's law.
fn is_a_clause(rest: &str) -> bool {
    let number = rest.trim_start_matches('\u{a7}');
    let first = number.bytes().take_while(u8::is_ascii_alphanumeric).count();
    first > 0
        && number.starts_with(|first: char| first.is_ascii_digit() || first.is_ascii_uppercase())
        && number
            .get(first..)
            .and_then(|after| after.strip_prefix('.'))
            .is_some_and(|after| after.starts_with(|next: char| next.is_ascii_digit()))
}

/// `/Rect`, and not the start of a path or a part of one.
fn is_a_key(rest: &str) -> bool {
    let name = rest.strip_prefix('/').unwrap_or_default();
    let length = name.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let after = name.get(length..).unwrap_or_default();
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && !after.starts_with('/')
        && !belongs_to_a_name(after)
}

/// `ISO 32000`, `Table 164`, `ADR 11304` and `CLAUDE.md`, where they are no part of a file's name.
fn is_a_reference(rest: &str) -> bool {
    if rest.starts_with("CLAUDE.md") {
        return true;
    }
    let number = ["ISO 32000", "Table ", "ADR "]
        .into_iter()
        .find_map(|name| rest.strip_prefix(name).map(|after| (name, after)));
    let Some((name, after)) = number else {
        return false;
    };
    let phrase = after.split([';', ':']).next().unwrap_or_default();
    (name.ends_with('0') || after.starts_with(|first: char| first.is_ascii_digit()))
        && !phrase.to_ascii_lowercase().contains(".pdf")
}

#[cfg(test)]
mod tests {
    use super::{EXACT_WORDS_ELSEWHERE, names_the_format, plain, sentences};

    /// A source in brackets of its own is left out, brackets within it included, and nothing else is.
    #[test]
    fn a_window_leaves_out_the_source() {
        for (said, shown) in [
            (
                "it needs a password (ISO 32000-2 §7.6.4.1).",
                "it needs a password.",
            ),
            (
                "nothing was sent (Table 227), twice (once at night)",
                "nothing was sent, twice (once at night)",
            ),
            (
                "not checked (ISO 32000-2 §12.8.3.4.5 (a)'s rule (b)); try again",
                "not checked; try again",
            ),
            (
                "cut short by a bound (ISO 32000-2 §12.8.3.4.5 requi",
                "cut short by a bound",
            ),
            (
                "it does not do this (ISO 32000-2 Annex A: the operator ))",
                "it does not do this",
            ),
            ("nothing to leave out", "nothing to leave out"),
            (
                "this link was not followed — GoToR: a.pdf is not there",
                "this link was not followed — a.pdf is not there",
            ),
            ("note: Launch: declined", "note: declined"),
        ] {
            assert_eq!(plain(said), shown);
        }
    }

    /// A part in the format's words is replaced, once, and the others stand.
    #[test]
    fn a_part_with_no_plain_words_is_replaced() {
        assert_eq!(
            plain(
                "note: page 3: a font was not drawn; /DW is no number; see §9.7.4.3; an image was \
                 not drawn"
            ),
            format!(
                "note: page 3: a font was not drawn; {EXACT_WORDS_ELSEWHERE}; an image was not \
                 drawn"
            )
        );
        assert_eq!(
            plain("this is what stopped it: a reason: Table 257 forbids it"),
            format!("this is what stopped it: a reason; {EXACT_WORDS_ELSEWHERE}")
        );
        let notes = ["one (§7.1)".to_owned(), "one".to_owned(), "two".to_owned()];
        assert_eq!(sentences(&notes), ["One.", "Two."]);
    }

    /// Each fact is a sentence of its own, and what a file calls itself is no word to begin with a
    /// capital.
    #[test]
    fn a_fact_is_a_sentence() {
        let notes = [
            "that signature stops early (ISO 32000-2 §12.8.1)",
            "letter.pdf is not here",
            "3 bytes were added",
            "is it whole?",
            "(§7.1)",
        ]
        .map(str::to_owned);
        assert_eq!(
            sentences(&notes),
            [
                "That signature stops early.",
                "letter.pdf is not here.",
                "3 bytes were added.",
                "Is it whole?",
            ]
        );
    }

    /// What a document or a person calls something is never taken for this program's own word.
    #[test]
    fn a_name_is_left_alone() {
        for said in [
            "saved as Vertrag (§5).pdf",
            "saved as /Users/ada/Table 12 of 3.pdf",
            "saved in /Volumes/Backup",
            "the file calls that signer \"ISO 32000 /Name\"",
            "nach §5 des Gesetzes",
            "the script \u{2068}see (§7.1); a = /Rect/\u{2069} would run",
        ] {
            assert_eq!(plain(said), said);
        }
        for said in [
            "its /Rect is empty",
            "see §K.2",
            "Table 164's styles",
            "ISO 32000-2 says so",
            "decided in ADR 9",
        ] {
            assert!(names_the_format(said), "{said}");
        }
    }
}
