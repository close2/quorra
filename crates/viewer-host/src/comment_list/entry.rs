//! One comment as the list shows it, made ready beside the thread that draws.
//!
//! Every word is a stranger's, and is cleaned as the box cleans it ([`crate::noting::reading`]).

use pdf_model::view::CommentState;
use pdf_syntax::ObjectId;
use viewer_core::{CommentOnPage, Thing};

use crate::noting::{Line, reading, state_said, thread};

/// The most characters of a comment a row shows: the rest is in its box.
const MOST_IN_A_ROW: usize = 600;

/// The most characters of the marked words a row shows.
const MOST_MARKED: usize = 160;

/// The most answers a row shows.
const MOST_ANSWERS: usize = 20;

/// The most characters of one answer a row shows.
const MOST_OF_AN_ANSWER: usize = 300;

/// The most characters of one comment a search looks through.
const MOST_SOUGHT: usize = 20_000;

/// Said of a mark the file brought.
const ALREADY: &str = "in this file already";

/// A comment and its answers, as a row says them.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The annotation.
    pub annotation: ObjectId,
    /// The page it is on, zero-based.
    pub page: usize,
    /// The note whose words can be changed, where it is one.
    pub note: Option<ObjectId>,
    /// Its colour.
    pub colour: Option<[u8; 3]>,
    /// Who wrote it and when; what it is, where nobody says.
    pub head: String,
    /// What it says; empty where it says nothing.
    pub words: String,
    /// The words of the page it is over, in one line; empty where it marks none.
    pub marked: String,
    /// The states it was given, one a line.
    pub states: Vec<String>,
    /// Every answer's own annotation: a page draws an answer's note where its writer put it.
    pub(super) answering: Vec<ObjectId>,
    /// The first answers.
    pub answers: Vec<Line>,
    /// How many answers there are more.
    pub more: usize,
    /// Whether nobody has done with it: no state that stands is done, rejected or cancelled.
    pub open: bool,
    /// Whether it is no comment but a place to be blacked out (ISO 32000-2 §12.5.6.23), which nobody
    /// answers or settles (ADR 11413).
    pub to_black_out: bool,
    /// Whether it can be given another colour (ADR 11380).
    pub coloured: bool,
    /// The whole of it for a screen reader.
    pub spoken: String,
    /// Who wrote it, cleaned.
    pub(super) who: String,
    /// What it is, in one word or two.
    pub(super) kind: &'static str,
    /// Everybody who marked it as done, as the file spells them.
    done_by: Vec<String>,
    /// What a search looks through, folded.
    pub(super) sought: String,
}

/// `text` as a search compares it.
pub(super) fn folded(text: &str) -> String {
    text.to_lowercase()
}

/// `text` cut after `most` characters.
fn cut(text: &str, most: usize) -> String {
    let mut cut: String = text.chars().take(most).collect();
    if text.chars().nth(most).is_some() {
        cut.truncate(cut.trim_end().len());
        cut.push('…');
    }
    cut
}

/// `word` with a capital in front.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What `reading::name` puts before a name written from the right (UAX #9).
const FIRST_STRONG_ISOLATE: char = '\u{2068}';

impl Entry {
    /// `comment` of page `page`.
    pub(super) fn of(page: usize, comment: &CommentOnPage) -> Self {
        let kind = crate::past::thing(comment.kind);
        let who = reading::name(comment.title.as_deref());
        let when = reading::when(comment.modified.as_ref());
        // not a repair: a comment that says nothing is shown by its head and what it marks.
        let words = reading::words(comment.text.as_deref().unwrap_or_default());
        let marked = reading::words(comment.marked.as_deref().unwrap_or_default());
        let marked = marked.split_whitespace().collect::<Vec<_>>().join(" ");
        let standing = reading::states(&comment.replies);
        let own = standing.get(&comment.annotation);
        let has = |states: &[CommentState]| {
            own.into_iter()
                .flatten()
                .any(|(_, set)| states.iter().any(|state| state.state() == *set))
        };
        let (mut answers, mut more) = thread(comment.annotation, &comment.replies);
        let sought = std::iter::once(who.as_str())
            .chain([kind, words.as_str(), marked.as_str()])
            .chain(
                answers
                    .iter()
                    .flat_map(|answer| [answer.who.as_str(), answer.words.as_str()]),
            )
            .collect::<Vec<_>>()
            .join("\n");
        more = more.saturating_add(answers.len().saturating_sub(MOST_ANSWERS));
        answers.truncate(MOST_ANSWERS);
        for answer in &mut answers {
            answer.words = cut(&answer.words, MOST_OF_AN_ANSWER);
        }
        let to_black_out = comment.kind == Thing::Redaction;
        // The kind stands in the head only where nobody signed: a highlight shows what it is by its
        // colour and its marked words. A place to be blacked out always says that it is one, and whether
        // the file brought it.
        let named = match (to_black_out, comment.marked_in_file) {
            (true, true) => format!("{}, {ALREADY}", capitalised(kind)),
            (true, false) => capitalised(kind),
            (false, _) if who.is_empty() => kind.to_owned(),
            (false, _) => who.clone(),
        };
        let head = [named.as_str(), when.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let mut entry = Self {
            annotation: comment.annotation,
            page,
            note: comment.note,
            colour: comment
                .colour
                .filter(|_| !to_black_out)
                .map(|colour| colour.map(crate::panel::eight_bits)),
            head,
            words: cut(&words, MOST_IN_A_ROW),
            marked: cut(&marked, MOST_MARKED),
            states: own
                .into_iter()
                .flatten()
                .filter_map(|(who, state)| state_said(who, state))
                .collect(),
            answering: comment
                .replies
                .iter()
                .map(|reply| reply.annotation)
                .collect(),
            answers,
            more,
            open: !has(&[
                CommentState::Completed,
                CommentState::Rejected,
                CommentState::Cancelled,
            ]),
            to_black_out,
            coloured: matches!(comment.kind, Thing::Note | Thing::Marked(_)),
            spoken: String::new(),
            who,
            kind,
            done_by: own
                .into_iter()
                .flatten()
                .filter(|(_, state)| *state == CommentState::Completed.state())
                .map(|(who, _)| (*who).to_owned())
                .collect(),
            sought: folded(&sought.chars().take(MOST_SOUGHT).collect::<String>()),
        };
        entry.spoken = entry.said();
        if !to_black_out && entry.marked.is_empty() && (entry.words.is_empty() || !entry.coloured) {
            // A shape has no words under it, and its colour does not say what it is.
            entry.marked = capitalised(kind);
        }
        if entry.head.contains(FIRST_STRONG_ISOLATE) {
            // A toolkit takes the line's direction from the first letter it finds, the isolated name's
            // among them; the line itself runs from the left (UAX #9's Left-to-Right Mark).
            entry.head.insert(0, '\u{200e}');
        }
        entry
    }

    /// The row in one breath: what it is, whose, when, what it says, over which words, what was said
    /// of it and how many answers there are.
    fn said(&self) -> String {
        let mut said = vec![if self.who.is_empty() || self.to_black_out {
            self.head.clone()
        } else {
            format!("{} by {}", self.kind, self.head)
        }];
        if !self.words.is_empty() {
            said.push(self.words.clone());
        }
        if !self.marked.is_empty() {
            said.push(format!("On the words: {}", self.marked));
        }
        said.extend(self.states.iter().cloned());
        match self.answers.len().saturating_add(self.more) {
            0 => {}
            1 => said.push("One answer".to_owned()),
            many => said.push(format!("{many} answers")),
        }
        said.join(". ")
    }

    /// Whether `reader` marked it as done.
    #[must_use]
    pub fn is_done_by(&self, reader: &str) -> bool {
        self.done_by.iter().any(|who| who == reader)
    }

    /// The answers as text, each set in by its depth; empty where nobody answered.
    #[must_use]
    pub fn answers_text(&self) -> String {
        let mut text = self
            .answers
            .iter()
            .map(Line::text)
            .collect::<Vec<_>>()
            .join("\n");
        if self.more > 0 {
            text.push_str("\nand ");
            text.push_str(&self.more.to_string());
            text.push_str(" more, in its box");
        }
        text
    }

    /// What was said of it: its states and its answers, as text; empty where nothing was.
    #[must_use]
    pub fn said_of_it(&self) -> String {
        [self.states.join("\n"), self.answers_text()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// How many bytes of words it holds, which the list's bound counts.
    pub(super) fn weight(&self) -> usize {
        [
            &self.head,
            &self.words,
            &self.marked,
            &self.spoken,
            &self.sought,
        ]
        .into_iter()
        .chain(&self.states)
        .chain(self.answers.iter().map(|answer| &answer.words))
        .map(String::len)
        .fold(
            self.answering.len().saturating_mul(size_of::<ObjectId>()),
            usize::saturating_add,
        )
    }
}
