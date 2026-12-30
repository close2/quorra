//! What a comment and its answers say, as a person reads it.
//!
//! Every word of it is a stranger's: as long as they liked, in any direction, with any character, and
//! answering one another in any shape, a ring among them.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::popup::Comment;
use pdf_model::view::CommentState;
use pdf_syntax::ObjectId;

use super::{MOST_OF_A_NAME, is_a_state};

/// The most answers a box shows.
const MOST_ANSWERS: usize = 300;

/// The most characters of one comment a box shows.
const MOST_WORDS: usize = 20_000;

/// The deepest an answer is set in: past it the words would have no width left.
const DEEPEST: usize = 4;

/// One answer in the thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// How far it is set in: 0 for an answer to the comment itself.
    pub depth: usize,
    /// Who wrote it; empty where nobody says.
    pub who: String,
    /// When; empty where nothing says.
    pub when: String,
    /// What it says.
    pub words: String,
    /// The states it was given, one a line.
    pub states: Vec<String>,
}

impl Line {
    /// The line above its words: who and when.
    #[must_use]
    pub fn head(&self) -> String {
        match (self.who.is_empty(), self.when.is_empty()) {
            (true, true) => "Answer".to_owned(),
            (true, false) => self.when.clone(),
            (false, true) => self.who.clone(),
            (false, false) => format!("{}, {}", self.who, self.when),
        }
    }

    /// All of it as text, set in by its depth.
    #[must_use]
    pub fn text(&self) -> String {
        let indent = "    ".repeat(self.depth);
        std::iter::once(self.head())
            .chain(self.words.lines().map(str::to_owned))
            .chain(self.states.iter().cloned())
            .map(|line| format!("{indent}{line}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A name in one line, held apart from the words around it whichever way it is written.
///
/// What draws nothing or turns the direction of what follows is left out: a name is letters.
pub(super) fn name(title: Option<&str>) -> String {
    let mut letters = title
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|&letter| !crate::untrusted::escaped(letter));
    let mut kept: String = letters.by_ref().take(MOST_OF_A_NAME).collect();
    if letters.next().is_some() {
        kept.push('…');
    }
    if kept.chars().any(right_to_left) {
        // First Strong Isolate and Pop Directional Isolate (UAX #9).
        kept = format!("\u{2068}{kept}\u{2069}");
    }
    kept
}

/// Whether `letter` is of a script written from the right.
const fn right_to_left(letter: char) -> bool {
    matches!(letter, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}'
        | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

/// Table 166's `/M` as a person reads it, one line.
pub(super) fn when(written: Option<&String>) -> String {
    let when =
        written.and_then(|written| crate::stamp(pdf_syntax::Date::parse(written), Some(written)));
    name(when.as_deref())
}

/// A comment's words with one kind of line break and no character that draws nothing or moves what
/// stands around it out of its line.
pub(super) fn words(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let mut shown: String = text
        .chars()
        .take(MOST_WORDS)
        .map(|character| match character {
            '\r' | '\u{2028}' | '\u{2029}' => '\n',
            '\n' | '\t' => character,
            control if control.is_control() => '\u{FFFD}',
            other => other,
        })
        .collect();
    if text.chars().nth(MOST_WORDS).is_some() {
        shown.push('…');
    }
    shown.truncate(shown.trim_end().len());
    shown
}

/// What a comment is said to be, in a reader's words, by whom.
///
/// Nothing for Table 174's two defaults, which say that nothing was said. A state this program does not
/// know is shown as it is written: another program meant something by it.
#[must_use]
pub fn state_said(who: &str, state: &str) -> Option<String> {
    let is = |known: CommentState| state == known.state();
    let word = if is(CommentState::Completed) {
        "Done".to_owned()
    } else if is(CommentState::Accepted) {
        "Accepted".to_owned()
    } else if is(CommentState::Rejected) {
        "Rejected".to_owned()
    } else if is(CommentState::Cancelled) {
        "Cancelled".to_owned()
    } else if is(CommentState::Marked) {
        "Ticked".to_owned()
    } else if is(CommentState::Unmarked)
        || is(CommentState::NothingIndicated)
        || state.trim().is_empty()
    {
        return None;
    } else {
        name(Some(state))
    };
    let who = name(Some(who));
    Some(if who.is_empty() {
        word
    } else {
        format!("{word}: {who}")
    })
}

/// The annotation a reply is, rather than the popup that shows it.
fn itself(reply: &Comment) -> ObjectId {
    // not a repair: a reply with no window of its own is named by itself.
    reply.parent.unwrap_or(reply.annotation)
}

/// Table 174's model of a state, which is half of what makes two states the same one changed.
fn model(state: &str) -> &'static str {
    if [CommentState::Marked, CommentState::Unmarked]
        .iter()
        .any(|known| known.state() == state)
    {
        CommentState::Marked.model()
    } else {
        CommentState::Accepted.model()
    }
}

/// Who set which of §12.5.6.3's states, and Table 175's `/State`, for each comment of a thread.
pub(super) type States<'a> = BTreeMap<ObjectId, Vec<(&'a str, &'a str)>>;

/// The states of every comment in a thread as they stand, by ISO 32000-2 §12.5.6.3:
///
/// > Additional state changes shall be made by adding text annotations in reply to the previous reply
/// > for a given user.
///
/// So of one person's states of one model the one furthest along the chain stands, and of two as far
/// along the later on the page. A chain that comes round to itself hangs on nothing and says nothing.
pub(super) fn states(replies: &[Comment]) -> States<'_> {
    let set: BTreeMap<ObjectId, &Comment> = replies
        .iter()
        .filter(|reply| is_a_state(reply))
        .map(|reply| (itself(reply), reply))
        .collect();
    // What each hangs on in the end, and how many states are before it: found once for each, however
    // long the chain, since its length is the file's to choose.
    let mut hung: BTreeMap<ObjectId, Option<(ObjectId, usize)>> = BTreeMap::new();
    for &from in set.keys() {
        let mut chain = Vec::new();
        let mut at = from;
        let mut end = loop {
            if let Some(known) = hung.get(&at) {
                break *known;
            }
            let Some(state) = set.get(&at) else {
                break Some((at, 0));
            };
            // Until it is known, a state met again is a ring.
            hung.insert(at, None);
            chain.push(at);
            match state.answers {
                Some(next) => at = next,
                None => break None,
            }
        };
        for link in chain.into_iter().rev() {
            hung.insert(link, end);
            end = end.map(|(on, before)| (on, before.saturating_add(1)));
        }
    }
    let mut standing: BTreeMap<(ObjectId, &str, &str), (usize, &str)> = BTreeMap::new();
    for reply in replies {
        let Some(state) = reply.state.as_deref() else {
            continue;
        };
        let Some(&Some((on, before))) = hung.get(&itself(reply)) else {
            continue;
        };
        // not a repair: a state nobody signed is shown without a name.
        let who = reply.title.as_deref().unwrap_or_default();
        let stands = standing
            .entry((on, who, model(state)))
            .or_insert((before, state));
        if stands.0 <= before {
            *stands = (before, state);
        }
    }
    let mut states: States<'_> = BTreeMap::new();
    for ((on, who, _), (_, state)) in standing {
        states.entry(on).or_default().push((who, state));
    }
    states
}

/// The sentences for the states of `comment`.
pub(super) fn said_of(states: &States<'_>, comment: ObjectId) -> Vec<String> {
    states
        .get(&comment)
        .into_iter()
        .flatten()
        .filter_map(|(who, state)| state_said(who, state))
        .collect()
}

/// The answers to `comment`, each under what it answers, and how many more there are than are shown.
///
/// An answer whose own question is not among them, or that answers itself around a ring, stands at the
/// end: it is somebody's words, and nothing says where they belong.
#[must_use]
pub fn thread(comment: ObjectId, replies: &[Comment]) -> (Vec<Line>, usize) {
    let said: Vec<&Comment> = replies.iter().filter(|reply| !is_a_state(reply)).collect();
    let mut under: BTreeMap<ObjectId, Vec<usize>> = BTreeMap::new();
    for (at, reply) in said.iter().enumerate() {
        // not a repair: a reply the file gives no question hangs on the comment its window folded into.
        under
            .entry(reply.answers.unwrap_or(comment))
            .or_default()
            .push(at);
    }
    let mut placed: BTreeSet<usize> = BTreeSet::new();
    let mut lines = Vec::new();
    let mut walk = |from: Vec<(usize, usize)>, placed: &mut BTreeSet<usize>| {
        let mut waiting = from;
        while let Some((at, depth)) = waiting.pop() {
            let Some(reply) = said.get(at) else {
                continue;
            };
            if !placed.insert(at) {
                continue;
            }
            if lines.len() < MOST_ANSWERS {
                lines.push((*reply, depth));
            }
            if let Some(next) = under.get(&itself(reply)) {
                let deeper = depth.saturating_add(1).min(DEEPEST);
                waiting.extend(next.iter().rev().map(|&at| (at, deeper)));
            }
        }
    };
    let first = under
        .get(&comment)
        .map(|first| first.iter().rev().map(|&at| (at, 0)).collect());
    // not a repair: nobody answered the comment itself.
    walk(first.unwrap_or_default(), &mut placed);
    for at in 0..said.len() {
        if !placed.contains(&at) {
            walk(vec![(at, 0)], &mut placed);
        }
    }
    let states = states(replies);
    let lines: Vec<Line> = lines
        .into_iter()
        .map(|(reply, depth)| Line {
            depth,
            who: name(reply.title.as_deref()),
            when: when(reply.modified.as_ref()),
            // not a repair: an answer that says nothing is shown by its head.
            words: words(reply.text.as_deref().unwrap_or_default()),
            states: said_of(&states, itself(reply)),
        })
        .collect();
    let more = said.len().saturating_sub(lines.len());
    (lines, more)
}
