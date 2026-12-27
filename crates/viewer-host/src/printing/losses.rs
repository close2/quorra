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
//! **The level is the reader's and a host supplies it** ([`PrintLosses`], `--print-losses=`):
//! `CLAUDE.md`'s rule that a restriction's policy is asked once, in a place a host can reach, and
//! never decided in `pdf-model`. Its default is [`PrintLosses::Ask`], which is what
//! `print_job::job::decide` does for a dialogue whose reader stated no level.

use print_job::job::{Decision, Loss, Mode};
use viewer_core::{Answer, Query};

use crate::answering::{Answering, NotYet};
use crate::restriction::{DO_NOT, GO_AHEAD, Question};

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
        /// The question, every loss in it with its page and object number.
        question: Question,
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
        if let Answer::PrintPage(printed) = viewer.ask(Query::PrintPage(page))? {
            let sentences = printed.losses().into_iter();
            losses.extend(sentences.map(|sentence| Loss { page, sentence }));
        }
    }
    Ok(losses)
}

/// ADR 4337 point 5 for a dialogue's job: the losses on `pages` counted, and the reader's `level`
/// applied by `print_job::job::decide` — the decision the windowless printer takes — in its
/// dialogue mode.
///
/// Asked after the print dialogue, when the pages are known, and before the first page is drawn,
/// so that a job is spooled whole or not at all.
///
/// **At [`PrintLosses::Print`] nothing is counted**: the job prints whatever the count would be, so there
/// is nothing to ask and nothing to wait for.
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
                reasons: format!(
                    "This print job would leave out {} the document specifies: {}. Nothing has \
                     been sent to the printer, and the job is waiting on your answer.",
                    marks(losses.len()),
                    listed(&losses)
                ),
                choice: format!(
                    "You have set this reader to ask before printing a page that is missing a \
                     mark ({PRINT_LOSSES}{}). \"{GO_AHEAD}\" prints the job as it is and leaves the \
                     level where it is; \"{DO_NOT}\" prints nothing. {PRINT_LOSSES}{} prints and \
                     says so without asking, and {PRINT_LOSSES}{} refuses every such job.",
                    PrintLosses::Ask.as_str(),
                    PrintLosses::Warn.as_str(),
                    PrintLosses::Refuse.as_str(),
                ),
            },
            declined: format!(
                "nothing was printed — you answered \"{DO_NOT}\" to a job that would leave out {}: \
                 {}",
                marks(losses.len()),
                listed(&losses)
            ),
        },
        Decision::Refuse(losses) => Held::Refuse(format!(
            "nothing was printed: this job would leave out {}, and this reader is set to \
             {PRINT_LOSSES}{}: {}",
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

/// Every loss's own sentence, which names its page and its object.
fn listed(losses: &[Loss]) -> String {
    losses
        .iter()
        .map(|loss| loss.sentence.as_str())
        .collect::<Vec<_>>()
        .join("; ")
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
        let Held::Ask { question, declined } = at(PrintLosses::Ask) else {
            panic!("ask asks");
        };
        assert!(question.reasons.contains("page 1") && question.reasons.contains("object 6"));
        assert!(declined.contains("object 6"));
        let Held::Refuse(said) = at(PrintLosses::Refuse) else {
            panic!("refuse refuses");
        };
        assert!(said.contains("object 6"), "{said}");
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
        let Ok(Held::Ask { question, declined }) = hold(&viewer, [0], PrintLosses::Ask) else {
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
