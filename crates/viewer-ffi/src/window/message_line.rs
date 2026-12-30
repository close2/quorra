//! The line above the page in a C caller's window (ADRs 11213 and 11272). What is said, in which order
//! and for how long is `viewer_host::message_line`'s; here is what of it crosses, and how the page's area
//! is told of the row. The words, the buttons and the time are the caller's to draw and to arm.
//!
//! **A caller that says how tall its line is has one, and one that never does is as it was**: what it is
//! told comes as sentences for its status line, and the page's area is never made shorter.

use std::time::{Instant, UNIX_EPOCH};

use viewer_core::{Command, DocumentId};
use viewer_host::message_line::{ActDoes, Kind, Message, kept};
use viewer_host::native_window::NativeWindow as _;

use super::Window;
use crate::Status;
use crate::keyboard::ActKind;

/// What is read of a line: `QUORRA_MESSAGE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MessageTextKind {
    /// What it says.
    Sentence = 0,
    /// What a screen reader says of it: its kind in a word, and the sentence.
    Aloud = 1,
    /// The picture of its kind, as path data in a square of 20.
    Picture = 2,
    /// The words of one of the things to do about it.
    Act = 3,
    /// What the button that opens the lines behind it says, "2 more", or nothing where it is the last.
    More = 4,
}

impl MessageTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Sentence,
            1 => Self::Aloud,
            2 => Self::Picture,
            3 => Self::Act,
            4 => Self::More,
            _ => return None,
        })
    }
}

/// What a line is about, which decides its colour: `QUORRA_MESSAGE_KIND_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MessageKind {
    /// Something the person has to decide.
    Decide = 0,
    /// Something on the page may be wrong or missing.
    MayBeWrong = 1,
    /// Something that can be done with this document.
    CanBeDone = 2,
    /// Something that was done, whose line goes by itself.
    Done = 3,
}

impl MessageKind {
    const fn of(kind: Kind) -> Self {
        match kind {
            Kind::Decide => Self::Decide,
            Kind::MayBeWrong => Self::MayBeWrong,
            Kind::CanBeDone => Self::CanBeDone,
            Kind::Done => Self::Done,
        }
    }
}

/// What a window keeps of its line between two calls.
#[derive(Debug, Default)]
pub(super) struct Line {
    /// How tall the caller's line is or will be, in device pixels; zero for a caller that has none.
    pub(super) height: u32,
    /// How tall the caller's bar of a task is, in device pixels; zero for a caller whose bar takes its
    /// place from the page's area itself (ADR 11323).
    pub(super) bar: u32,
    /// How far the page is scrolled on once its area has its new height, in device pixels.
    pub(super) scrolls: Option<i32>,
    /// When the line is to be looked at again, because one that says what was done goes by itself.
    pub(super) again: Option<Instant>,
    /// What stood when the caller last asked: how often the lines had changed, of which document and in
    /// full screen or not.
    shown: Option<(u64, DocumentId, bool)>,
}

impl Window {
    /// The caller's line is `height` device pixels tall, or will be: said before the first
    /// [`Self::resize`], so that page one is drawn beneath a line that is to come, and again whenever a
    /// line was laid out. Zero, which is how a window begins, for a caller that shows none.
    pub const fn message_measured(&mut self, height: u32) {
        self.line.height = height;
    }

    /// The caller's bar of a task is `height` device pixels tall, or will be, and stands over the room
    /// above the page: said as [`Self::message_measured`] is.
    pub const fn bar_measured(&mut self, height: u32) {
        self.line.bar = height;
    }

    /// Whether other lines stand above the page than when this was last asked.
    pub fn messages_moved(&mut self) -> bool {
        let now = (
            self.state.messages.changes(),
            self.state.documents.focused(),
            self.state.presenting.full_screen(),
        );
        // Nothing was said yet, so there is nothing to make.
        now.0 != 0 && self.line.shown.replace(now) != Some(now)
    }

    /// By how many device pixels the page's area is to begin lower than its room, for the bar of a task
    /// and the line beneath it.
    #[must_use]
    pub const fn message_row(&self) -> u32 {
        self.state.room.row()
    }

    /// The lines that stand above the page now, the one to show first; none over a presentation.
    #[must_use]
    pub fn messages(&self) -> Vec<&Message> {
        if self.state.presenting.full_screen() {
            return Vec::new();
        }
        self.state.messages.all(self.state.documents.focused())
    }

    /// The number the line at `index` is known by, its kind, and how many things there are to do.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the lines.
    pub fn message(&self, index: usize) -> Result<(u64, MessageKind, usize), Status> {
        let messages = self.messages();
        let message = messages.get(index).ok_or(Status::OutOfRange)?;
        Ok((
            message.number,
            MessageKind::of(message.saying.kind),
            message.acts().count(),
        ))
    }

    /// The words `part` of the line at `index`, `act` the thing to do they are of.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the lines or past what there is to do.
    pub fn message_text(
        &self,
        index: usize,
        part: MessageTextKind,
        act: usize,
    ) -> Result<String, Status> {
        let messages = self.messages();
        let message = messages.get(index).ok_or(Status::OutOfRange)?;
        Ok(match part {
            MessageTextKind::Sentence => message.saying.sentence.clone(),
            MessageTextKind::Aloud => message.aloud(),
            MessageTextKind::Picture => crate::menu::drawn(
                message.saying.kind.picture(),
                viewer_host::picture::PictureSize::Row,
            ),
            MessageTextKind::Act => {
                let act = message.acts().nth(act).ok_or(Status::OutOfRange)?;
                act.label.to_owned()
            }
            MessageTextKind::More => viewer_host::message_line::Front {
                message,
                more: messages.len().saturating_sub(index.saturating_add(1)),
            }
            .more_words()
            .unwrap_or_default(),
        })
    }

    /// *Hide It*, for the line of this number.
    pub fn message_hide(&mut self, number: u64) {
        self.state.messages.hide(number);
        self.settle();
    }

    /// The pointer or the keyboard is on the line, or has left it: a line that goes by itself stays
    /// meanwhile, and has its whole time again afterwards.
    pub fn message_hold(&mut self, held: bool) {
        self.state.messages.hold(held);
        self.settle();
    }

    /// The thing to do at `act` of the line of `number`, done or handed back as [`Self::choose`] does;
    /// one that has gone since does nothing. [`ActKind::Said`] is for the list of notices, which begins
    /// at the words of this line.
    pub fn message_act(&mut self, number: u64, act: usize) -> (ActKind, f32) {
        let asked = self
            .messages()
            .into_iter()
            .find(|message| message.number == number)
            .and_then(|message| message.acts().nth(act));
        if let Some(why) = asked.and_then(|act| act.dimmed()) {
            self.say_why_not(why);
            self.settle();
            return (ActKind::Nothing, 0.0);
        }
        let answer = match asked.map(|act| act.does) {
            Some(ActDoes::Command(entry)) => viewer_host::menu::ENTRIES
                .get(entry)
                .map(|entry| self.choose_entry(entry)),
            Some(ActDoes::Notices) => Some((ActKind::Said, 0.0)),
            Some(ActDoes::Reply(reply)) => {
                self.replied(reply);
                None
            }
            None => None,
        };
        self.settle();
        answer.unwrap_or((ActKind::Nothing, 0.0))
    }

    /// The page's area has a size: what a row given or taken back owed the page being scrolled.
    pub(super) fn scroll_on_with_the_line(&mut self) {
        if let Some(by) = self.line.scrolls.take() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the height of a line of words in pixels"
            )]
            let dy = by as f32;
            self.dispatch(Command::Scroll { dx: 0.0, dy });
        }
    }

    /// Takes away what has had its time, and keeps when to look again.
    pub(super) fn look_at_the_line(&mut self, now: Instant) {
        let document = self.state.documents.focused();
        let again = self.state.messages.look(document, now).again;
        self.line.again = again.and_then(|again| now.checked_add(again));
    }

    /// What a page of the document in front on the screen owes it: a tab whose page was drawn while it was
    /// behind has its first frame without the viewer's answer for a page ever reaching this window
    /// (ADR 2544).
    pub(super) fn ask_what_the_front_owes(&mut self) {
        if self.line.height > 0
            && self.state.showing.report_due.is_owed()
            && matches!(
                self.state.viewer.query(viewer_core::Query::Frame),
                viewer_core::Answer::Frame(frames) if !frames.is_empty()
            )
            && self.state.showing.report_due.after_a_frame()
        {
            self.drain(viewer_host::report::owed().into());
            self.first_page_seen();
        }
    }
}

/// `quorra_notices`: everything the program said, the newest first, as it stood when it was asked for
/// (ADR 11213).
#[derive(Debug)]
pub struct Notices {
    notices: Vec<Said>,
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// When, in seconds since 1970, or -1 where that is not known.
    pub at: i64,
    /// How many times in a row.
    pub times: u32,
    /// The name of the document it is about, or nothing.
    pub document: String,
    /// The line it stood as above the page, or nothing for what never stood there.
    pub sentence: String,
    /// The longer words.
    pub words: String,
}

/// What is read of a notice: `QUORRA_NOTICE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum NoticeTextKind {
    /// [`Said::document`].
    Document = 0,
    /// [`Said::sentence`].
    Sentence = 1,
    /// [`Said::words`].
    Words = 2,
}

impl NoticeTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Document,
            1 => Self::Sentence,
            2 => Self::Words,
            _ => return None,
        })
    }
}

impl Notices {
    /// Keeps words of the caller's own for the list: what went wrong inside its window, where a person is
    /// shown a plain sentence.
    pub fn keep(words: &str) {
        super::keep_for_the_notices(words);
    }

    /// The process's list as it stands, ending with how much of it the bound took where it took any.
    #[must_use]
    pub fn so_far() -> Self {
        let kept = kept::so_far();
        let missing = kept.missing().map(|words| Said {
            at: -1,
            times: 1,
            document: String::new(),
            sentence: String::new(),
            words,
        });
        let notices = kept
            .newest_first()
            .map(|notice| {
                let line = notice.line.as_ref();
                let (sentence, words) = notice.under_its_line();
                Said {
                    at: notice
                        .at
                        .duration_since(UNIX_EPOCH)
                        .ok()
                        .and_then(|since| i64::try_from(since.as_secs()).ok())
                        .unwrap_or(-1),
                    times: notice.times,
                    document: line.map_or_else(String::new, |line| line.document.clone()),
                    sentence,
                    words,
                }
            })
            .chain(missing)
            .collect();
        Self { notices }
    }

    /// How many there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.notices.len()
    }

    /// Whether nothing was said yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.notices.is_empty()
    }

    /// The one at `index`, the newest first.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Said> {
        self.notices.get(index)
    }
}

impl Said {
    /// The words `part` of it.
    #[must_use]
    pub fn text(&self, part: NoticeTextKind) -> &str {
        match part {
            NoticeTextKind::Document => &self.document,
            NoticeTextKind::Sentence => &self.sentence,
            NoticeTextKind::Words => &self.words,
        }
    }
}
