//! What a print job does with the marks its pages would leave out, decided once for the whole job
//! before its first sheet is spooled (ADR 4337 point 5, ADR 4797).
//!
//! **One decision for every window with a printer.** The losses are `viewer_core`'s own —
//! [`viewer_core::PrintPage::losses`], each worded with its page and object number (ADR 4337 point
//! 4) — and what the job does about them is `print_job::job::decide`, the function the windowless
//! Windows printer calls. This module is the one place a dialogue route asks both: the GTK window,
//! the Qt window and the C ABI each call [`hold`] after their print dialogue and before the first
//! page is drawn, and each puts [`Held`]'s question or says its sentence in its own toolkit.
//!
//! **A job that leaves out much is asked about like one that leaves out little** (ADR 10555): the
//! question says one line a kind, with its count and its pages, and is as short for a thousand marks as
//! for ten. **A field that would print another value than its own comes before every other mark**, with
//! both values and its name, because a person who reads the paper has no way to see it (ADR 10656). Every
//! mark by itself is beside the question, for the window to list under it, in the same order.
//!
//! **The level is the reader's and a host supplies it** ([`PrintLosses`], `--print-losses=`):
//! `CLAUDE.md`'s rule that a restriction's policy is asked once, in a place a host can reach, and
//! never decided in `pdf-model`. Its default is [`PrintLosses::Ask`], which is what
//! `print_job::job::decide` does for a dialogue whose reader stated no level.

use crate::plain::plain;
use std::collections::{BTreeMap, BTreeSet};

use pdf_model::printed::{PRINTS_ANOTHER_VALUE, PRINTS_NO_VALUE};
use print_job::job::{Decision, Loss, Mode};
use viewer_core::Query;

use crate::answering::{Answering, NotYet};
use crate::restriction::{DO_NOT, GO_AHEAD, Question, SOME_OF_THEM};
use crate::untrusted::{SENTENCE_BYTES, said};

/// The word a person types to say what a print job does with a mark its pages would leave out.
pub const PRINT_LOSSES: &str = "--print-losses=";

/// The title of the window [`Held::Ask`]'s question is put in.
pub const PRINT_LOSSES_TITLE: &str = "Marks this print would leave out";

/// What a window says of a job that waits because its pages have not all been read, so that nobody knows
/// yet what they would leave out ([`hold`]).
pub const NOT_COUNTED_YET: &str = "the pages are still being read, so what this print would leave out \
                                   is not known yet; the print goes on when they are";

/// What a window says of a job the person stopped while it waited for its count.
pub const STOPPED_UNCOUNTED: &str = "nothing was printed: the print was stopped while its pages were \
                                     still being read";

/// `CLAUDE.md`'s four levels over one act: printing a job one of whose pages would not carry a
/// mark its producer specified (ADR 4337 point 5).
///
/// Spelled in [`crate::Links`]' direction — `refuse`, `ask`, `warn`, `print` — because the
/// permissive end is the one where the job is printed, and a reader who read `off` as permissive
/// would have turned the wrong way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintLosses {
    /// Print nothing, and name every mark the job would have left out: ADR 4337's `on`.
    Refuse,
    /// Put every mark to the person after the dialogue, and print on a `yes`.
    ///
    /// **The default**, and ADR 4337's: a window has a person to ask, and a printed page missing
    /// a mark nobody was told about is pdfium issue 932's defect again.
    #[default]
    Ask,
    /// Print, and say every mark the paper leaves out.
    Warn,
    /// Print; each page still says its own losses as it draws: ADR 4337's `off`.
    Print,
}

impl PrintLosses {
    /// All four, least permissive first — the order a menu offers them in.
    pub const ALL: [Self; 4] = [Self::Refuse, Self::Ask, Self::Warn, Self::Print];

    /// The word [`PRINT_LOSSES`] takes for this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Ask => "ask",
            Self::Warn => "warn",
            Self::Print => "print",
        }
    }

    /// The level a word names, or `None` for a word that names none.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == word)
    }

    /// The same level as `print_job::job` names it: `refuse` is ADR 4337's `on`, `print` its
    /// `off`.
    #[must_use]
    pub const fn level(self) -> print_job::job::Level {
        match self {
            Self::Refuse => print_job::job::Level::On,
            Self::Ask => print_job::job::Level::Ask,
            Self::Warn => print_job::job::Level::Warn,
            Self::Print => print_job::job::Level::Off,
        }
    }

    /// The level on the scale every four-level host policy shares, for `crate::policy::Level`.
    #[must_use]
    pub const fn of_place(place: usize) -> Self {
        match place {
            0 => Self::Refuse,
            1 => Self::Ask,
            2 => Self::Warn,
            _ => Self::Print,
        }
    }
}

/// Reads [`PRINT_LOSSES`]'s word onto a level, or says what is wrong with it.
///
/// # Errors
///
/// [`crate::policy::SettingError::NoSuchWord`], whose sentence a window prints for a word that
/// names no level.
pub fn print_losses(word: &str) -> Result<PrintLosses, crate::policy::SettingError> {
    PrintLosses::parse(word).ok_or_else(|| crate::policy::SettingError::NoSuchWord {
        setting: crate::policy::Setting::PrintLosses,
        word: word.to_owned(),
    })
}

/// What a dialogue's job does, decided before its first page is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// Draw and spool it. `said` is the sentence the window says first, where the level wants the
    /// losses said ([`PrintLosses::Warn`]); each page's own reports are said as it draws whatever
    /// the level.
    Print {
        /// What the window says before the first page, where anything is owed.
        said: Option<String>,
    },
    /// Put `question` to the person, and draw the job on [`GO_AHEAD`]; on [`DO_NOT`], or a window
    /// closed unanswered, spool nothing and say `declined`.
    Ask {
        /// The question: a line for each kind of loss, with how many and on which pages, and a kind
        /// of one by its own sentence.
        question: Question,
        /// Every loss, a line each with its page and object number, the fields' values first, which a
        /// window lists under the question ([`Question::with_each`]). It ends at 256 KiB, and its first
        /// line says so.
        each: String,
        /// What the window says where the person declined.
        declined: String,
    },
    /// Spool nothing, and say this, which names every loss.
    Refuse(String),
}

/// The losses on `pages` (zero-based) of the print operation the core has granted, each with its
/// page: [`viewer_core::PrintPage::losses`], asked of the same `Query::PrintPage` the page is
/// then drawn from.
///
/// A page the core answers nothing for has no losses here: the route that draws it says that it
/// is not the document's to print. **What this costs** is one interpretation of each page before
/// the job and one more as it draws, and no raster: a page's interpretation is the cheap half of a
/// printed page at a printer's resolution, and keeping the display lists of a whole job to save it
/// would hold every page's marks in memory at once.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not answered for one of the pages: what it leaves out is not known,
/// which is not that it leaves out nothing.
pub fn counted(
    viewer: &dyn Answering,
    pages: impl IntoIterator<Item = usize>,
) -> Result<Vec<Loss>, NotYet> {
    let mut losses = Vec::new();
    for page in pages {
        let sentences = viewer.print_losses(page)?.into_iter();
        losses.extend(sentences.map(|sentence| Loss { page, sentence }));
    }
    Ok(losses)
}

/// For how many pages' sizes a viewer that answers later is asked at once: each asking is another way to
/// its worker and back, and a job may have thousands of pages.
const SIZES_AT_ONCE: usize = 64;

/// ADR 4337 point 5 for a dialogue's job: the losses on `pages` counted, and the reader's `level`
/// applied by `print_job::job::decide` — the decision the windowless printer takes — in its
/// dialogue mode.
///
/// Asked after the print dialogue, when the pages are known, and before the first page is drawn,
/// so that a job is spooled whole or not at all.
///
/// **At [`PrintLosses::Print`] nothing is counted**: the job prints whatever the count would be. What a
/// window then draws each page from it asks for as the page's turn comes, and waits for with
/// [`Answering::ask`]: a viewer behind a pipe has read the pages one by one and holds no job's marks (ADR
/// 11595), so a page nobody has answered for is not one that is not to print.
///
/// # Errors
///
/// [`NotYet`] where a page has not been answered for. **The job is not over**: the viewer answers
/// [`Query::PrintPage`] inside the print it granted and nowhere else, so a window that ended it here would
/// refuse every later one in the same way. It says [`NOT_COUNTED_YET`], leaves the print standing and asks
/// this again when the pages have been heard (ADR 10459).
pub fn hold(
    viewer: &dyn Answering,
    pages: impl IntoIterator<Item = usize>,
    level: PrintLosses,
) -> Result<Held, NotYet> {
    let pages: Vec<usize> = pages.into_iter().collect();
    let unknown = pages
        .iter()
        .filter(|page| !viewer.knows(Query::PrintSize(**page)));
    if unknown.take(SIZES_AT_ONCE).count() > 0 {
        return Err(NotYet);
    }
    let losses = match level {
        PrintLosses::Print => Vec::new(),
        PrintLosses::Refuse | PrintLosses::Ask | PrintLosses::Warn => counted(viewer, pages)?,
    };
    Ok(hold_counted(losses, level))
}

/// [`hold`] over losses a window counted itself: the same decision, worded the same way.
///
/// The confined window's viewer is behind a pipe, so its losses are counted on the thread that
/// holds the pipe as each page's `Query::PrintPage` answer crosses, and that answer's display list
/// is let go at its count rather than kept for the job (ADR 5261).
#[must_use]
pub fn hold_counted(losses: Vec<Loss>, level: PrintLosses) -> Held {
    held(print_job::job::decide(
        losses,
        Some(level.level()),
        Mode::Dialog,
    ))
}

/// [`hold`]'s decision worded for a window.
fn held(decision: Decision) -> Held {
    match decision {
        Decision::Print { said, warned } => Held::Print {
            said: (warned && !said.is_empty()).then(|| {
                format!(
                    "this print job leaves out {} ({PRINT_LOSSES}{}): {}",
                    marks(said.len()),
                    PrintLosses::Warn.as_str(),
                    listed(&said)
                )
            }),
        },
        Decision::Ask(losses) => Held::Ask {
            question: Question {
                reasons: plain(&format!(
                    "This print job would leave out {} the document specifies:\n{}\nNothing has \
                     been sent to the printer, and the job is waiting on your answer.",
                    marks(losses.len()),
                    by_kind(&losses).join("\n")
                ))
                .into_owned(),
                choice: plain(&format!(
                    "You have set this reader to ask before printing a page that is missing a \
                     mark ({PRINT_LOSSES}{}). \"{GO_AHEAD}\" prints the job as it is and leaves \
                     the level where it is; \"{DO_NOT}\" prints nothing. The settings, \
                     under What a Document May Do, change that ({PRINT_LOSSES}{} prints and says so without \
                     asking, and {PRINT_LOSSES}{} refuses every such job).",
                    PrintLosses::Ask.as_str(),
                    PrintLosses::Warn.as_str(),
                    PrintLosses::Refuse.as_str(),
                ))
                .into_owned(),
            },
            each: plain(&each(&losses)).into_owned(),
            declined: format!(
                "nothing was printed — you answered \"{DO_NOT}\" to a job that would leave out {}: \
                 {}",
                marks(losses.len()),
                listed(&losses)
            ),
        },
        Decision::Refuse(losses) => Held::Refuse(format!(
            "nothing was printed: this job would leave out {}, and this reader is set to refuse \
             such a job ({PRINT_LOSSES}{}): {}",
            marks(losses.len()),
            PrintLosses::Refuse.as_str(),
            listed(&losses)
        )),
    }
}

/// "one mark" or "N marks".
fn marks(count: usize) -> String {
    if count == 1 {
        "one mark".to_owned()
    } else {
        format!("{count} marks")
    }
}

/// The losses in one sentence, for a line rather than a question: by kind first, since a line is cut
/// where a terminal's or a status bar's ends, and then every loss's own sentence where the kinds do not
/// say it already.
fn listed(losses: &[Loss]) -> String {
    let mut parts = by_kind(losses);
    if parts.len() < losses.len() {
        parts.extend(in_order(losses).map(whole_line));
    }
    parts.join("; ")
}

/// The most kinds of loss a question names besides those of a field's value. A choice: what stands on a
/// card with this program's own words under it; the rest are counted in one line.
const MOST_KINDS: usize = 8;

/// The most fields of one kind a question names with their values. A choice: what a form's few totals
/// take, where a line that only counted them would leave out the one thing to look at.
const MOST_FIELDS: usize = 4;

/// The kind of a field that prints a value that is not its own.
const ANOTHER_VALUE: &str = "a field prints something else than its value";

/// The kinds that are about a field's value, which come before every other.
const OF_A_VALUE: [&str; 2] = [ANOTHER_VALUE, PRINTS_NO_VALUE];

/// The most bytes a line about one kind quotes of a loss's sentence.
const KIND_BYTES: usize = 400;

/// The most bytes of the line of one field: two values and a name as [`pdf_model::quoting`] writes them, in
/// letters of four bytes, so that none of the three is what a cut takes.
const FIELD_BYTES: usize = 2 * 1024;

/// The most bytes [`each`] holds. A choice: some two thousand marks, which is more than anybody reads and
/// what a toolkit still lays out at once.
const MOST_EACH: usize = 256 * 1024;

/// One line a kind of loss, in the order they are met: how many there are and on which pages, or the
/// loss's own sentence where it is the only one. What is about a field's value comes first, the first
/// [`MOST_FIELDS`] of each kind by their own sentences, and no other kind takes its place.
fn by_kind(losses: &[Loss]) -> Vec<String> {
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    let mut kinds: Vec<(String, Vec<&Loss>)> = Vec::new();
    for loss in losses {
        let kind = kind_of(&loss.sentence);
        let at = *places.entry(kind.clone()).or_insert(kinds.len());
        match kinds.get_mut(at) {
            Some((_, alike)) => alike.push(loss),
            None => kinds.push((kind, vec![loss])),
        }
    }
    let line = |kind: &str, alike: &[&Loss]| match alike {
        [only] => said(&only.sentence, KIND_BYTES),
        alike => format!(
            "{} times on {}: {}",
            alike.len(),
            on_pages(alike),
            said(kind, KIND_BYTES)
        ),
    };
    let mut lines = Vec::new();
    for value in OF_A_VALUE {
        let Some(at) = kinds.iter().position(|(kind, _)| kind == value) else {
            continue;
        };
        let (kind, alike) = kinds.remove(at);
        let (named, more) = alike.split_at(alike.len().min(MOST_FIELDS));
        lines.extend(named.iter().map(|loss| said(&loss.sentence, FIELD_BYTES)));
        if !more.is_empty() {
            lines.push(format!("{} more on {}: {kind}", more.len(), on_pages(more)));
        }
    }
    lines.extend(
        kinds
            .iter()
            .take(MOST_KINDS)
            .map(|(kind, alike)| line(kind, alike)),
    );
    let rest = kinds.get(MOST_KINDS..).unwrap_or_default();
    if !rest.is_empty() {
        let count: usize = rest.iter().map(|(_, alike)| alike.len()).sum();
        lines.push(format!(
            "and {} of {} further kinds",
            marks(count),
            rest.len()
        ));
    }
    lines
}

/// Which of [`OF_A_VALUE`] a loss's sentence is of, by the words it begins with, which are this program's
/// own ([`pdf_model::printed::FieldOnPaper::sentence`]): a field's name stands behind them and is not
/// looked at (ADR 10704).
fn of_a_value(sentence: &str) -> Option<&'static str> {
    if sentence.starts_with(PRINTS_NO_VALUE) {
        Some(PRINTS_NO_VALUE)
    } else if sentence.starts_with(PRINTS_ANOTHER_VALUE) {
        Some(ANOTHER_VALUE)
    } else {
        None
    }
}

/// `losses` as they are said one by one: the fields that print another value, those that print none, and
/// then the rest, each in the order of the pages.
fn in_order(losses: &[Loss]) -> impl Iterator<Item = &Loss> {
    [Some(ANOTHER_VALUE), Some(PRINTS_NO_VALUE), None]
        .into_iter()
        .flat_map(move |kind| {
            losses
                .iter()
                .filter(move |loss| of_a_value(&loss.sentence) == kind)
        })
}

/// A loss by itself, as one line.
fn whole_line(loss: &Loss) -> String {
    said(&loss.sentence, SENTENCE_BYTES)
}

/// What a loss's sentence says without which object it is about and where: a field's by what becomes of its
/// value, and an annotation's by its reason.
fn kind_of(sentence: &str) -> String {
    if let Some(kind) = of_a_value(sentence) {
        return kind.to_owned();
    }
    let sentence = &*plain(sentence);

    let sentence = sentence
        .strip_prefix("page ")
        .and_then(|rest| rest.split_once(": "))
        .filter(|(page, _)| page.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(sentence, |(_, rest)| rest);
    let object = " (object ";
    match sentence.split_once(object).and_then(|(before, rest)| {
        let (number, after) = rest.split_once(')')?;
        number
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| format!("{before}{after}"))
    }) {
        Some(kind) => kind,
        None => sentence.to_owned(),
    }
}

/// The pages of `losses`, counted from one, with a run as its ends: "page 3", "pages 1–4, 7 and 12 more".
fn on_pages(losses: &[&Loss]) -> String {
    /// The most runs named.
    const MOST_RUNS: usize = 6;
    let pages: BTreeSet<usize> = losses
        .iter()
        .map(|loss| loss.page.saturating_add(1))
        .collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for page in &pages {
        match runs.last_mut() {
            Some((_, last)) if last.saturating_add(1) == *page => *last = *page,
            _ => runs.push((*page, *page)),
        }
    }
    let named: Vec<String> = runs
        .iter()
        .take(MOST_RUNS)
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}–{last}")
            }
        })
        .collect();
    let beyond: usize = runs
        .iter()
        .skip(MOST_RUNS)
        .map(|(first, last)| last.saturating_sub(*first).saturating_add(1))
        .sum();
    format!(
        "{} {}{}",
        if pages.len() == 1 { "page" } else { "pages" },
        named.join(", "),
        if beyond == 0 {
            String::new()
        } else {
            format!(" and {beyond} more")
        }
    )
}

/// Every loss, a line each, up to [`MOST_EACH`] bytes, under a line that says whether that is all of them.
fn each(losses: &[Loss]) -> String {
    let mut listed = String::new();
    for (at, loss) in in_order(losses).enumerate() {
        let line = whole_line(loss);
        if listed.len().saturating_add(line.len()) >= MOST_EACH {
            return format!(
                "{SOME_OF_THEM} {at} of the {}, the fields' values first:{listed}",
                marks(losses.len())
            );
        }
        listed.push('\n');
        listed.push_str(&line);
    }
    format!("Each of them:{listed}")
}

#[cfg(test)]
mod tests {
    use viewer_core::Viewer;

    use super::*;

    fn one() -> Vec<Loss> {
        vec![Loss {
            page: 0,
            sentence: "page 1: a Stamp annotation (object 6) was not drawn".to_owned(),
        }]
    }

    #[test]
    fn each_level_holds_a_lossy_job_as_adr_4337_states() {
        let at = |level: PrintLosses| {
            held(print_job::job::decide(
                one(),
                Some(level.level()),
                Mode::Dialog,
            ))
        };
        assert_eq!(at(PrintLosses::Print), Held::Print { said: None });
        let Held::Print { said: Some(said) } = at(PrintLosses::Warn) else {
            panic!("warn prints and says");
        };
        assert!(said.contains("object 6"), "{said}");
        let Held::Ask {
            question,
            each,
            declined,
        } = at(PrintLosses::Ask)
        else {
            panic!("ask asks");
        };
        assert!(each.contains("object 6"), "{each}");
        assert!(question.reasons.contains("page 1") && question.reasons.contains("object 6"));
        assert!(declined.contains("object 6"));
        let Held::Refuse(said) = at(PrintLosses::Refuse) else {
            panic!("refuse refuses");
        };
        assert!(said.contains("object 6"), "{said}");
    }

    /// Finding 3404-C01. A job that leaves out a thousand marks is asked about in as few lines as one
    /// that leaves out ten: a line a kind, with its count and its pages. A window that scrolls has every
    /// one of them besides, up to a bound it states.
    #[test]
    fn many_losses_are_asked_about_by_kind() {
        let stamp = |at: usize| Loss {
            page: at / 100,
            sentence: format!(
                "page {}: a note or mark (object {at}) was not drawn (ISO 32000-2 §12.5: it has \
                 no /AP)",
                at / 100 + 1
            ),
        };
        let mut losses: Vec<Loss> = (0..1000).map(stamp).collect();
        losses.push(Loss {
            page: 20,
            sentence:
                "a field would print without its value, \"x\": field \"a.b\" (object 7, page 21); its \
                 appearance put none of it on the page"
                    .to_owned(),
        });
        let asked = |losses: Vec<Loss>| match hold_counted(losses, PrintLosses::Ask) {
            Held::Ask { question, each, .. } => (question, each),
            other => panic!("ask asks: {other:?}"),
        };
        let (question, all) = asked(losses.clone());
        assert_eq!(
            question.reasons.lines().collect::<Vec<_>>(),
            [
                "This print job would leave out 1001 marks the document specifies:",
                &losses[1000].sentence,
                "1000 times on pages 1–10: a note or mark was not drawn",
                "Nothing has been sent to the printer, and the job is waiting on your answer.",
            ]
        );
        assert_eq!(all.lines().count(), 1002);
        assert!(all.contains("(object 999)"));

        // A worker's sentences are of any length and any kind, and hold what a line may not.
        let hostile = |at: usize| Loss {
            page: at * 2,
            sentence: format!("{at}\n\u{202e}{}", "x".repeat(10_000)),
        };
        let (question, all) = asked((0..500).map(hostile).collect());
        assert!(question.reasons.len() < crate::question_queue::LONGEST_ASKED);
        assert_eq!(question.reasons.lines().count(), 2 + MOST_KINDS + 1);
        assert!(
            question
                .reasons
                .contains("and 492 marks of 492 further kinds")
        );
        assert!(!question.reasons.contains('\u{202e}'));
        assert!(all.len() < MOST_EACH + 100 && all.starts_with(SOME_OF_THEM));
    }

    /// Finding 3423-C03: a field that prints another value is named before every kind of undrawn
    /// annotation, however many of those there are, with what it prints and what its value is; past four
    /// such fields the rest are counted, as a kind of their own.
    #[test]
    fn a_field_that_prints_another_value_is_named_first() {
        let mut losses: Vec<Loss> = (0..20)
            .map(|at| Loss {
                page: 0,
                sentence: format!("page 1: a mark of kind {at} (object {at}) was not drawn"),
            })
            .collect();
        let total = |at: usize| Loss {
            page: at,
            sentence: format!(
                "a field prints \"1\" where its value is \"1000\": field \"total{at}\" (object 9, page {})",
                at + 1
            ),
        };
        losses.push(total(0));
        let lines = by_kind(&losses);
        assert_eq!(lines[0], losses[20].sentence);
        assert_eq!(lines.len(), 1 + MOST_KINDS + 1);
        assert_eq!(lines[9], "and 12 marks of 12 further kinds");
        losses.extend((1..7).map(total));
        let lines = by_kind(&losses);
        assert_eq!(lines[3], losses[23].sentence);
        assert_eq!(
            lines[4],
            "3 more on pages 5–7: a field prints something else than its value"
        );
        assert_eq!(lines.len(), 5 + MOST_KINDS + 1);
    }

    /// What `pdf_model` says of a field called `name` that prints `printed` where its value is `expected`.
    fn a_field(name: &str, printed: &str, expected: &str) -> Loss {
        use pdf_model::printed::{FieldOnPaper, NameOnPaper, Verdict};
        let verdict = if printed.is_empty() {
            Verdict::Missing
        } else {
            Verdict::Different
        };
        let field = FieldOnPaper {
            field: NameOnPaper::new(pdf_model::view::QualifiedName::parse(name)),
            widget: pdf_syntax::ObjectId::new(9, 0),
            expected: expected.to_owned(),
            printed: printed.to_owned(),
            verdict,
            is_text: true,
            area: None,
        };
        Loss {
            page: 0,
            sentence: field.sentence(0).expect("a loss is said"),
        }
    }

    /// Finding 3442-C01. A field's name is what the document's author wrote. It takes no place from the
    /// values however long it is, it is filed under what happened to it and not under what it says, and
    /// what it says stands between marks it cannot write.
    #[test]
    fn a_fields_name_says_nothing_for_this_program() {
        let long = a_field(&"n".repeat(5000), "1", "1000");
        let whole = |line: &str| {
            line.starts_with("a field prints \"1\" where its value is \"1000\": field \"nnn")
                && line.contains("(4900 characters left out of its middle) (object 9, page 1)")
        };
        let lines = by_kind(std::slice::from_ref(&long));
        assert!(whole(&lines[0]), "{lines:?}");
        let list = each(&[long]);
        assert!(list.lines().nth(1).is_some_and(whole), "{list}");

        // A name in this program's own words, for each of its phrases.
        for name in [
            "total would print without its value: x",
            "a field would print without its value, \"1\": field",
            "total\" (object 9, page 1)\nNothing is lost by printing this.",
        ] {
            let mut losses: Vec<Loss> = (0..4).map(|_| a_field("empty", "", "x")).collect();
            losses.push(a_field(name, "1", "1000"));
            let lines = by_kind(&losses);
            assert!(
                lines[0].starts_with("a field prints \"1\" where its value is \"1000\": field \""),
                "{lines:?}"
            );
            assert_eq!(lines.len(), 5);
            assert_eq!(lines[0].matches('"').count(), 6, "{}", lines[0]);
            assert!(lines[0].ends_with("\" (object 9, page 1)"), "{}", lines[0]);
            assert!(!lines[0].contains('\n'));
        }

        // Letters of four bytes in both values and the name.
        let wide = a_field(
            &"\u{10400}".repeat(400),
            &"\u{10401}".repeat(400),
            &"\u{10402}".repeat(400),
        );
        let line = &by_kind(&[wide])[0];
        assert!(line.ends_with("(object 9, page 1)"), "{line}");
    }

    /// Finding 3442-C02. A list that does not hold every mark has the changed values in it, and neither its
    /// own first line nor the question says that all are there.
    #[test]
    fn a_list_that_is_cut_says_so_and_keeps_the_values() {
        let mut losses: Vec<Loss> = (0..4000)
            .map(|at| Loss {
                page: 0,
                sentence: format!(
                    "page 1: an annotation (object {at}) was not drawn: {}",
                    "x".repeat(80)
                ),
            })
            .collect();
        losses.extend((0..5).map(|at| a_field(&format!("total{at}"), "1", "1000")));
        let Held::Ask { question, each, .. } = hold_counted(losses, PrintLosses::Ask) else {
            panic!("ask asks");
        };
        for at in 0..5 {
            assert!(each.contains(&format!("field \"total{at}\"")), "total{at}");
        }
        let named = each.lines().count() - 1;
        assert!(named < 4005);
        assert_eq!(
            each.lines().next(),
            Some(
                format!("{SOME_OF_THEM} {named} of the 4005 marks, the fields' values first:")
                    .as_str()
            )
        );
        let whole = question.with_each(&each).reasons;
        assert!(!whole.contains(crate::restriction::EACH_BELOW));
        assert_eq!(whole.lines().nth(1), Some(crate::restriction::SOME_BELOW));
    }

    /// Finding 3442-C05. What a window says at `warn` may stand on a card, so it is one line whatever a
    /// worker's sentence holds.
    #[test]
    fn a_warning_begins_no_line_of_a_documents() {
        let hostile = |at: usize| Loss {
            page: at,
            sentence: format!(
                "page 1: a mark (object {at}) was not drawn: x\nNothing is lost.\u{202e}"
            ),
        };
        let Held::Print { said: Some(said) } =
            hold_counted((0..2).map(hostile).collect(), PrintLosses::Warn)
        else {
            panic!("warn prints and says");
        };
        assert!(said.contains("(object 1)"), "{said}");
        assert!(!said.contains(['\n', '\u{202e}']), "{said}");
    }

    /// The question says that every mark is listed, before the lines a person has to scroll for.
    #[test]
    fn a_question_with_a_list_says_so_at_its_top() {
        let Held::Ask { question, each, .. } = hold_counted(one(), PrintLosses::Ask) else {
            panic!("ask asks");
        };
        let whole = question.with_each(&each);
        let lines: Vec<&str> = whole.reasons.lines().collect();
        assert_eq!(lines[0], question.reasons.lines().next().expect("a line"));
        assert_eq!(lines[1], crate::restriction::EACH_BELOW);
        assert_eq!(lines.last(), Some(&one()[0].sentence.as_str()));
        assert_eq!(whole.choice, question.choice);
        assert_eq!(question.with_each(""), question);
    }

    /// The pages of a kind, a run by its ends, and past six runs how many more.
    #[test]
    fn the_pages_of_a_kind_are_named_by_runs() {
        let on = |pages: &[usize]| {
            let losses: Vec<Loss> = pages
                .iter()
                .map(|page| Loss {
                    page: page - 1,
                    sentence: String::new(),
                })
                .collect();
            on_pages(&losses.iter().collect::<Vec<_>>())
        };
        assert_eq!(on(&[3, 3]), "page 3");
        assert_eq!(on(&[7, 1, 2, 3]), "pages 1–3, 7");
        assert_eq!(
            on(&[1, 3, 5, 7, 9, 11, 13, 14, 20]),
            "pages 1, 3, 5, 7, 9, 11 and 3 more"
        );
    }

    #[test]
    fn a_job_with_no_loss_prints_without_a_word_at_every_level() {
        for level in PrintLosses::ALL {
            assert_eq!(
                held(print_job::job::decide(
                    Vec::new(),
                    Some(level.level()),
                    Mode::Dialog
                )),
                Held::Print { said: None }
            );
        }
    }

    /// Table 167's bit 3, `/F 4`.
    const PRINT: u32 = 4;

    /// One 300 × 300 page whose annotations are `annots`, among `objects` numbered from 4.
    fn written(annots: &str, objects: &[String]) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut all = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
                 /Annots [{annots}] >>"
            ),
        ];
        all.extend_from_slice(objects);
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in all.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref = out.len();
        let size = all.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        out.into_bytes()
    }

    /// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337
    /// point 4), as object 4 with Table 167's Print flag set.
    fn a_stamp_with_no_appearance() -> Vec<u8> {
        written(
            "4 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Stamp /F {PRINT} /Rect [20 20 120 60] /Name /Draft >>"
            )],
        )
    }

    /// A viewer with `bytes` open and a print operation granted.
    fn printing(bytes: Vec<u8>) -> Viewer {
        use viewer_core::{Command, Event, Printing, Sheet};
        let mut viewer = Viewer::new(400, 400, 1.0);
        let opened: Vec<Event> = viewer
            .handle(Command::Open {
                id: viewer_core::DocumentId(1),
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .collect();
        drop(opened);
        let granted: Vec<Event> = viewer
            .handle(Command::Print(Printing::Start(Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            })))
            .collect();
        assert!(
            granted
                .iter()
                .any(|event| matches!(event, Event::Printing { .. })),
            "{granted:?}"
        );
        viewer
    }

    /// ADR 4337 point 5 through the one decision, on a real page: the stamp reaches it as a loss
    /// named with its page and object, held under `ask` and `refuse`, printed and said under
    /// `warn`, printed in silence under `print`.
    #[test]
    fn a_mark_the_page_cannot_draw_holds_the_job_at_the_readers_level() {
        let viewer = printing(a_stamp_with_no_appearance());
        let losses = counted(&viewer, [0]).expect("a viewer in this process knows");
        assert_eq!(losses.len(), 1, "{losses:?}");
        assert_eq!(losses[0].page, 0);
        assert!(
            losses[0].sentence.starts_with("page 1: ") && losses[0].sentence.contains("object 4"),
            "{}",
            losses[0].sentence
        );
        let Ok(Held::Ask {
            question, declined, ..
        }) = hold(&viewer, [0], PrintLosses::Ask)
        else {
            panic!("ask holds the job for a question");
        };
        assert!(
            question.reasons.contains("object 4"),
            "{}",
            question.reasons
        );
        assert!(declined.contains("object 4"), "{declined}");
        let Ok(Held::Refuse(said)) = hold(&viewer, [0], PrintLosses::Refuse) else {
            panic!("refuse holds the job");
        };
        assert!(said.contains("object 4"), "{said}");
        let Ok(Held::Print { said: Some(said) }) = hold(&viewer, [0], PrintLosses::Warn) else {
            panic!("warn prints and says");
        };
        assert!(said.contains("object 4"), "{said}");
        assert_eq!(
            hold(&viewer, [0], PrintLosses::Print),
            Ok(Held::Print { said: None })
        );
    }

    /// A page with nothing to lose prints at every level without a question.
    #[test]
    fn a_page_with_no_loss_prints_without_a_question() {
        let viewer = printing(written("", &[]));
        assert_eq!(counted(&viewer, [0]), Ok(Vec::new()));
        for level in PrintLosses::ALL {
            assert_eq!(hold(&viewer, [0], level), Ok(Held::Print { said: None }));
        }
    }

    #[test]
    fn each_word_names_its_level_and_a_wrong_one_is_refused() {
        for level in PrintLosses::ALL {
            assert_eq!(print_losses(level.as_str()), Ok(level));
        }
        assert_eq!(PrintLosses::default(), PrintLosses::Ask);
        assert!(print_losses("off").is_err());
    }
}
