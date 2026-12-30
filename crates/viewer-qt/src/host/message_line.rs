//! The line above the page, as this window's widgets ask for it (ADR 11213). What is said, in which
//! order and for how long is `viewer_host::message_line`'s; the widgets are `cpp/message_line.cpp`'s.

use std::time::{Instant, UNIX_EPOCH};
use viewer_host::native_window::NativeWindow as _;

use viewer_core::{Command, DocumentId};
use viewer_host::message_line::{ActDoes, Kind, kept};

use super::Host;
use crate::bridge::ffi::{QtMessage, QtNotice};

/// How tall the line is taken to be before one was laid out, in logical pixels: a row of Breeze's
/// buttons with the frame of its message widget.
const FORESEEN: f32 = 44.0;

/// What this window keeps of the line between two updates.
#[derive(Debug, Default)]
pub(super) struct Line {
    /// How tall the last one was laid out, in device pixels.
    measured: u32,
    /// How tall the bar of a task is above it, in logical pixels.
    bar: u32,
    /// How far the page is scrolled on once its area has its new height, in device pixels.
    pub(super) scrolls: Option<i32>,
    /// The sentence whose words *Notices* is asked for.
    about: String,
    /// What stood when the widgets were last made: how often the lines had changed, of which document
    /// and in full screen or not.
    shown: Option<(u64, DocumentId, bool)>,
}

impl Line {
    /// How tall the line is, or will be taken to be, in device pixels.
    pub(super) fn height(&self, scale: f32) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a line's height at a display's scale, which `Host::resized` refuses unless it is \
                      finite and positive"
        )]
        let foreseen = (FORESEEN * scale).round() as u32;
        self.measured.max(foreseen)
    }

    /// How tall the bar of a task is, in device pixels.
    pub(super) fn bar(&self, scale: f32) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a row of buttons' height at a display's scale, as in `Self::height`"
        )]
        let bar = (self.bar as f32 * scale).round() as u32;
        bar
    }
}

impl Host {
    /// Whether other lines stand above the page than when this was last asked.
    pub(crate) fn messages_moved(&mut self) -> bool {
        let now = (
            self.state.messages.changes(),
            self.state.documents.focused(),
            self.state.presenting.full_screen(),
        );
        // Nothing was said yet, so there is nothing to make.
        if now.0 == 0 {
            return false;
        }
        self.line.shown.replace(now) != Some(now)
    }

    /// The lines that stand above the page now; none over a presentation.
    pub(crate) fn messages(&self) -> Vec<QtMessage> {
        if self.state.presenting.full_screen() {
            return Vec::new();
        }
        self.state
            .messages
            .all(self.state.documents.focused())
            .into_iter()
            .map(|message| QtMessage {
                number: message.number,
                kind: match message.saying.kind {
                    Kind::Decide => 0,
                    Kind::MayBeWrong => 1,
                    Kind::CanBeDone => 2,
                    Kind::Done => 3,
                },
                picture: message.saying.kind.picture().to_owned(),
                sentence: message.saying.sentence.clone(),
                aloud: message.aloud(),
                acts: message.acts().map(|act| act.label.to_owned()).collect(),
                dimmed: message
                    .acts()
                    .map(|act| act.dimmed().unwrap_or_default().to_owned())
                    .collect(),
            })
            .collect()
    }

    /// How many milliseconds from now the line is to be looked at again, or -1 for never.
    pub(crate) fn message_again(&mut self) -> i32 {
        let document = self.state.documents.focused();
        let look = self.state.messages.look(document, Instant::now());
        look.again.map_or(-1, |again| {
            // A little past the moment, so that the look finds it gone.
            i32::try_from(again.as_millis()).map_or(i32::MAX, |again| again.saturating_add(20))
        })
    }

    /// The pointer or the keyboard is on the line, or has left it.
    pub(crate) fn message_hold(&mut self, held: bool) {
        self.state.messages.hold(held);
    }

    /// *Hide It*.
    pub(crate) fn message_hide(&mut self, number: u64) {
        self.state.messages.hide(number);
    }

    /// The button `act` of the line `number`; one that has gone since does nothing.
    pub(crate) fn message_act(&mut self, number: u64, act: usize) {
        let asked = self
            .state
            .messages
            .all(self.state.documents.focused())
            .into_iter()
            .find(|message| message.number == number)
            .and_then(|message| {
                let act = message.acts().nth(act)?;
                Some((act, message.saying.sentence.clone()))
            });
        if let Some(why) = asked.as_ref().and_then(|(act, _)| act.dimmed()) {
            self.say_why_not(why);
            self.update.chrome = true;
            return;
        }
        match asked.map(|(act, sentence)| (act.does, sentence)) {
            Some((ActDoes::Command(entry), _)) => self.choose_command(entry),
            Some((ActDoes::Reply(reply), _)) => self.replied(reply),
            Some((ActDoes::Notices, sentence)) => {
                self.line.about = sentence;
                self.update.said = true;
            }
            None => {}
        }
    }

    /// The line was laid out `height` device pixels tall.
    pub(crate) fn message_measured(&mut self, height: u32) {
        self.line.measured = height;
    }

    /// The bar of a task is `height` logical pixels tall, whichever task it is of.
    pub(crate) fn bar_measured(&mut self, height: u32) {
        self.line.bar = height;
    }

    /// How tall the row is that the bar and the line have of their own, in device pixels.
    pub(crate) fn message_row(&self) -> u32 {
        self.state.room.row()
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

    /// Everything the program said, the newest first, with the one a line's button asked for marked, once.
    pub(crate) fn said_so_far(&mut self) -> Vec<QtNotice> {
        let about = std::mem::take(&mut self.line.about);
        let so_far = kept::so_far();
        let asked = (!about.is_empty())
            .then(|| {
                so_far
                    .newest_first()
                    .position(|notice| notice.is_about(&about))
            })
            .flatten();
        let missing = so_far.missing().map(|words| QtNotice {
            at: -1,
            times: 1,
            document: String::new(),
            sentence: String::new(),
            whole: words.clone(),
            words,
            details: String::new(),
            asked: false,
        });
        so_far
            .newest_first()
            .enumerate()
            .map(|(at, notice)| QtNotice {
                at: notice
                    .at
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .and_then(|since| i64::try_from(since.as_secs()).ok())
                    .unwrap_or(-1),
                times: usize::try_from(notice.times).unwrap_or(usize::MAX),
                document: notice
                    .line
                    .as_ref()
                    .map_or_else(String::new, |line| line.document.clone()),
                sentence: notice
                    .line
                    .as_ref()
                    .map_or_else(String::new, |line| line.sentence.clone()),
                words: notice.words.clone(),
                details: notice.details.join("\n"),
                whole: notice.whole(),
                asked: asked == Some(at),
            })
            .chain(missing)
            .collect()
    }
}
