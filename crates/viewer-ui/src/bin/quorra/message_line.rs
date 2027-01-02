//! The line above the page in this window (ADRs 10759, 11213).
//!
//! What is said, in which order and for how long is [`viewer_host::message_line`]'s and the drawing is
//! [`viewer_ui::chrome::MessageLine`]'s. What is here is this window's half: what raises a line, its row
//! above the page, and when it has the keyboard and the pointer.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::time::Instant;

use viewer_accessibility::{Asked, Part};
use viewer_core::{Command, DocumentId};
use viewer_host::menu::ENTRIES;
use viewer_host::message_line::kept::{ago, so_far};
use viewer_host::message_line::{ActDoes, Saying, Subject, about, room, told};
use viewer_ui::chrome::{
    LINE_HEIGHT, LineButton, LineDoes, LinePlace, LineRow, MessageLine, ROOM_FOR_BUTTONS,
};
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

/// What this window keeps of the line between two frames.
#[derive(Debug, Default)]
pub(crate) struct LineState {
    /// Whether the list of the rest is open.
    open: bool,
    /// The button the keyboard is on, while the line has it.
    chosen: Option<usize>,
    /// Whether the pointer is on it.
    pointed: bool,
    /// How often the lines had changed when the window last looked at them, and in which document.
    looked: Option<(u64, DocumentId)>,
    /// What is read aloud of the line that stands.
    pub(crate) said_aloud: Option<String>,
}

impl LineState {
    /// Whether the keyboard is on the line.
    pub(crate) const fn has_the_keyboard(&self) -> bool {
        self.chosen.is_some()
    }
}

/// *Notices* as it stands on the card.
#[derive(Debug)]
pub(crate) struct Said {
    /// The whole list, broken to the card's width.
    words: String,
    /// Each notice: the line of [`Self::words`] it begins at, and all of it unbroken.
    entries: Vec<(usize, String)>,
}

/// `word` in parts of at most `room` letters: a file's name may have no place to break it at.
fn parts_of(word: &str, room: usize) -> impl Iterator<Item = &str> {
    let mut rest = word;
    std::iter::from_fn(move || {
        let end = rest
            .char_indices()
            .nth(room.max(1))
            .map_or(rest.len(), |(at, _)| at);
        let (part, after) = rest.split_at_checked(end)?;
        rest = after;
        (!part.is_empty()).then_some(part)
    })
}

impl App {
    /// Raises `saying` about the document in front.
    pub(crate) fn raise(&mut self, saying: Saying) {
        self.raise_about(self.documents.focused(), saying);
    }

    /// Raises `saying` about `document`, in front or behind.
    pub(crate) fn raise_about(&mut self, document: DocumentId, saying: Saying) {
        let name = self.documents.label_of(document);
        self.messages.raise(Some(document), &name, saying);
        self.redraw();
    }

    /// A file opened as `document`: nothing was said of it yet, and where something will be, its row is
    /// there before page one is drawn.
    pub(crate) fn expect_a_line(&mut self, document: DocumentId, queue: &mut VecDeque<Command>) {
        let expected = self.viewer.may_have_something_to_say(document);
        self.issuers.forget(document);
        self.messages.forget(document);
        self.endings.forget(document);
        self.messages.expect(document, expected);
        self.line = LineState::default();
        if self.give_the_line_its_row().is_some()
            && let Some((width, height, scale)) = self.window()
        {
            queue.push_front(Command::Resize {
                width: self.page_width(width),
                height: height.saturating_sub(self.room.row()).max(1),
                scale,
            });
        }
    }

    /// Page one of the document in front is on the screen: what is known of it is said.
    pub(crate) fn first_page_seen(&mut self) {
        self.messages.page_seen(self.documents.focused());
        self.say_what_stands();
        self.mind_the_marks();
        self.ask_what_was_left();
        self.remember_the_file_in_front();
        if self.errand.take() == Some(viewer_host::errand::Errand::BlackOut) {
            self.black_out_act(viewer_host::blackout::Act::Mark);
            self.redraw();
        }
    }

    /// The lines the document's own state makes, each once.
    pub(crate) fn say_what_stands(&mut self) {
        let document = self.documents.focused();
        self.use_kept_answers(document);
        let Some(facts) = self.viewer.facts(document) else {
            return;
        };
        for saying in about::document(&facts) {
            self.raise(saying);
        }
        // Whoever has gone on over a certification was told already, in the question.
        if self.dirty
            && !self.viewer.went_on_over_a_certification(document)
            && let Some(saying) = about::changed_after_signing(&facts)
        {
            self.raise(saying);
        }
        if facts.signatures.is_some() {
            self.messages.expect(document, false);
            self.ask_what_was_changed(document);
        }
    }

    /// Hands `document` what is kept of the issuers' answers it wants (ADR 11523). Before anything is said of
    /// its signatures, so that nobody reads that an issuer was not asked who has answered.
    pub(crate) fn use_kept_answers(&mut self, document: DocumentId) {
        let kept = self.issuers.recall(
            &self.viewer,
            document,
            &self.remembered,
            self.look.remember,
            viewer_host::remembered::seconds(),
        );
        if kept.is_empty() {
            return;
        }
        for answer in kept {
            self.dispatch(answer);
        }
        let name = self.documents.label_of(document);
        viewer_host::issuers::signatures_better(
            &mut self.messages,
            &self.signatures.changes,
            &self.viewer,
            document,
            &name,
        );
    }

    /// What `Event::Reported` told of a page or of the document.
    pub(crate) fn say_what_was_reported(&mut self, page: Option<usize>, notes: &[String]) {
        let document = self.documents.focused();
        let name = self.documents.label_of(document);
        let Some(page) = page else {
            told::keep(&self.viewer, document, &name, notes);
            self.messages.told(document, &name, notes);
            self.say_what_stands();
            return;
        };
        if let Some(saying) = told::of_a_page(&name, page, notes) {
            self.raise(saying);
        }
    }

    /// The draw takes long, or does no longer.
    pub(crate) fn say_it_is_slow(&mut self, slow: bool) {
        let document = self.documents.focused();
        self.messages.withdraw(Some(document), Subject::SlowPage);
        if slow {
            self.raise(about::slow(None));
        }
    }

    /// Makes the row of the line what the lines of the document in front want, without telling the core.
    /// What that changed.
    pub(crate) fn give_the_line_its_row(&mut self) -> Option<room::Change> {
        let document = self.documents.focused();
        // A report with nothing to say is told by no event, and after it no line is to come.
        if self.messages.expects(document) && self.viewer.report_is_made(document) {
            self.messages.expect(document, false);
        }
        let wanted = self.row_wanted();
        self.room.settle(wanted)
    }

    /// The page moves anyway, so the row of the line is what the lines of the document in front want.
    pub(crate) fn settle_the_room(&mut self, scrolled: bool) {
        let Some(change) = self.give_the_line_its_row() else {
            return;
        };
        self.resize_page();
        if scrolled {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the height of a line of words in pixels"
            )]
            let dy = change.by as f32;
            self.dispatch(Command::Scroll { dx: 0.0, dy });
        }
    }

    /// How tall the row above the page is to be, in device pixels: the tools', and the bar's and the
    /// line's where there are such.
    fn row_wanted(&self) -> u32 {
        if self.messages.wants_room(self.documents.focused()) {
            return self.line_to_come();
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let bar = self.bar_height();
        let row = if bar > 0.0 {
            self.above_the_line(scale) + bar
        } else {
            self.tools_height()
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "two rows of buttons and a strip in this window, which are hundreds of pixels"
        )]
        let row = row.ceil() as u32;
        row
    }

    /// How tall the row is that a document with something to say has above its page, in device pixels.
    pub(crate) fn line_to_come(&self) -> u32 {
        if self.presenting.full_screen() {
            return 0;
        }
        let Some(place) = self.line_place() else {
            return 0;
        };
        let height = self
            .the_line()
            .zip(self.chrome.as_ref())
            .map_or(LINE_HEIGHT * place.scale, |(line, chrome)| {
                line.height(chrome, place)
            });
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a line's height and a strip's in this window, which are hundreds of pixels"
        )]
        let row = (self.above_the_line(place.scale) + self.bar_height() + height).ceil() as u32;
        row
    }

    /// How much of the window's top is the tools' and the strip of open documents'.
    fn above_the_line(&self, scale: f32) -> f32 {
        let strip = if self.strip_shown() {
            self.strip.height(scale)
        } else {
            0.0
        };
        self.tools_height() + strip
    }

    /// Where the bar of the task begins: beneath the strip of documents and what lies over it.
    pub(crate) fn above_the_bar(&self, scale: f32) -> f32 {
        let above = self.above_the_line(scale);
        if self.find.shown {
            above.max(self.tools_height() + self.find_covers(scale))
        } else if self.typed_line_is_up() {
            above.max(self.tools_height() + viewer_ui::chrome::find_height(scale))
        } else {
            above
        }
    }

    /// Where the line stands: beside the panel, beneath the strip of documents and the find bar.
    fn line_place(&self) -> Option<LinePlace> {
        let (width, _, scale) = self.window()?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width and a panel's in pixels, which are thousands"
        )]
        let (left, wide) = (
            self.inset() as f32,
            width.saturating_sub(self.inset()) as f32,
        );
        Some(LinePlace {
            left,
            top: self.above_the_bar(scale) + self.bar_height(),
            width: wide,
            scale,
        })
    }

    /// The line as it stands, with the rows of its list where that is open; none over a presentation.
    pub(crate) fn the_line(&self) -> Option<MessageLine> {
        if self.presenting.full_screen() {
            return None;
        }
        let document = self.documents.focused();
        let all = self.messages.all(document);
        let front = self.messages.front(document)?;
        let wide = self
            .line_place()
            .is_none_or(|place| place.width >= ROOM_FOR_BUTTONS * place.scale);
        let mut rows = Vec::new();
        let listed = if self.line.open {
            all.get(usize::from(wide)..).unwrap_or_default()
        } else {
            &[]
        };
        for (in_the_list, message) in std::iter::once((false, front.message))
            .chain(listed.iter().map(|message| (true, *message)))
        {
            let mut buttons = Vec::new();
            if wide || in_the_list {
                buttons.extend(message.acts().map(|act| LineButton {
                    label: act.label.to_owned(),
                    does: LineDoes::Act(message.number, act.does),
                }));
            }
            if !in_the_list && (front.more > 0 || (!wide && front.message.acts().next().is_some()))
            {
                buttons.push(LineButton {
                    label: front
                        .more_words()
                        .unwrap_or_else(|| "What to Do".to_owned()),
                    does: LineDoes::Rest,
                });
            }
            buttons.push(LineButton {
                label: "Hide It".to_owned(),
                does: LineDoes::Hide(message.number),
            });
            rows.push(LineRow {
                kind: message.saying.kind,
                sentence: message.saying.sentence.clone(),
                buttons,
            });
        }
        Some(MessageLine {
            rows,
            chosen: self.line.chosen,
        })
    }

    /// The line over the window's top, where one stands.
    pub(crate) fn line_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let line = self.the_line()?;
        Some(line.draw(chrome, self.line_place()?, (width, height)))
    }

    /// One end of a press of the first button at `at`. Whether it was on the line, or put its list away.
    pub(crate) fn pressed_the_line(&mut self, at: (f32, f32), element: ElementState) -> bool {
        let (Some(line), Some(place), Some(chrome)) =
            (self.the_line(), self.line_place(), self.chrome.as_ref())
        else {
            return false;
        };
        let landed = line.pressed(at, chrome, place);
        if element != ElementState::Pressed {
            return landed.is_some();
        }
        match landed {
            Some(Some(does)) => {
                self.do_on_the_line(does);
                true
            }
            Some(None) => true,
            // Beside an open list a press closes it, as it closes a menu.
            None if self.line.open => {
                self.line.open = false;
                self.redraw();
                true
            }
            None => false,
        }
    }

    /// The pointer moved. Whether it is on the line, which then stays.
    pub(crate) fn pointed_at_the_line(&mut self) -> bool {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position in this window, which is thousands of pixels"
        )]
        let at = (self.cursor.0 as f32, self.cursor.1 as f32);
        let on = match (self.the_line(), self.line_place(), self.chrome.as_ref()) {
            (Some(line), Some(place), Some(chrome)) => line.pressed(at, chrome, place).is_some(),
            _ => false,
        };
        if on != self.line.pointed {
            self.line.pointed = on;
            self.hold_the_line();
        }
        on
    }

    /// A line the pointer or the keyboard is on stays.
    fn hold_the_line(&mut self) {
        let held = self.line.pointed || self.line.chosen.is_some() || self.line.open;
        self.messages.hold(held);
    }

    /// A key as the line has it while the keyboard is on it, or F6, which brings the keyboard to it and
    /// on to the strip beside the page, or back to the page. Whether it was one of them.
    pub(crate) fn line_key(&mut self, key: &Key<&str>) -> bool {
        let Some(line) = self.the_line() else {
            self.line.chosen = None;
            return false;
        };
        let Some(chosen) = self.line.chosen else {
            if *key != Key::Named(NamedKey::F6) {
                return false;
            }
            self.line.chosen = Some(0);
            self.hold_the_line();
            self.redraw();
            return true;
        };
        let last = line.buttons().count().saturating_sub(1);
        let before = chosen.checked_sub(1).unwrap_or(last);
        let after = if chosen >= last {
            0
        } else {
            chosen.saturating_add(1)
        };
        match key {
            Key::Named(NamedKey::Escape) if self.line.open => {
                self.line.open = false;
                self.line.chosen = Some(0);
            }
            Key::Named(NamedKey::F6) => {
                self.line.chosen = None;
                self.enter_the_signatures();
            }
            Key::Named(NamedKey::Escape) => self.line.chosen = None,
            Key::Named(NamedKey::Tab) if self.shift => self.line.chosen = Some(before),
            Key::Named(NamedKey::Tab | NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                self.line.chosen = Some(after);
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                self.line.chosen = Some(before);
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                let does = line.buttons().nth(chosen).map(|button| button.does);
                if let Some(does) = does {
                    self.do_on_the_line(does);
                }
            }
            // Any other key is the page's, and the keyboard goes there with it.
            _ => {
                self.line.chosen = None;
                self.line.open = false;
                self.hold_the_line();
                self.redraw();
                return false;
            }
        }
        self.hold_the_line();
        self.redraw();
        true
    }

    /// What a button does.
    fn do_on_the_line(&mut self, does: LineDoes) {
        match does {
            LineDoes::Rest => self.line.open = !self.line.open,
            LineDoes::Hide(number) => {
                self.messages.hide(number);
                if self.messages.front(self.documents.focused()).is_none() {
                    self.line.open = false;
                    self.line.chosen = None;
                } else if self.line.chosen.is_some() {
                    self.line.chosen = Some(0);
                }
            }
            LineDoes::Act(number, act) => {
                self.line.open = false;
                self.line.chosen = None;
                match act {
                    ActDoes::Command(entry) => {
                        if let Some(entry) = ENTRIES.get(entry) {
                            match self.command_dimmed(entry) {
                                Some(why) => self.raise(about::why_not(why)),
                                None => self.do_the_command(entry),
                            }
                        }
                    }
                    ActDoes::Reply(reply) => self.replied(reply),
                    ActDoes::Notices => {
                        let all = self.messages.all(self.documents.focused());
                        let sentence = all
                            .iter()
                            .find(|message| message.number == number)
                            .map(|message| message.saying.sentence.clone());
                        self.show_what_was_said(sentence.as_deref());
                    }
                }
            }
        }
        self.hold_the_line();
        self.redraw();
    }

    /// Takes away a line that has had its time, and answers when the window is to look again.
    pub(crate) fn look_at_the_line(&mut self) -> Option<Instant> {
        let document = self.documents.focused();
        let now = Instant::now();
        let look = self.messages.look(document, now);
        let stands = (self.messages.changes(), document);
        if self.line.looked != Some(stands) && stands.0 > 0 {
            let another = self
                .line
                .looked
                .is_some_and(|(_, before)| before != document);
            self.line.looked = Some(stands);
            if another {
                self.line.open = false;
                self.line.chosen = None;
                // Another document is another page.
                self.settle_the_room(false);
            }
            let aloud = self
                .messages
                .front(document)
                .map(|front| front.message.aloud());
            if aloud != self.line.said_aloud {
                self.line.said_aloud = aloud;
                self.spoken = None;
            }
            self.redraw();
        }
        look.again.and_then(|again| now.checked_add(again))
    }

    /// The line as it is read out while the keyboard is on it.
    pub(crate) fn line_aloud(&self) -> Option<Asked> {
        self.line.chosen?;
        let line = self.the_line()?;
        let mut nth = 0_usize;
        let mut parts = Vec::new();
        for row in &line.rows {
            parts.push(Part::Words(row.sentence.clone()));
            for button in &row.buttons {
                parts.push(Part::Row {
                    words: button.label.clone(),
                    chosen: line.chosen == Some(nth),
                });
                nth = nth.saturating_add(1);
            }
        }
        Some(Asked {
            title: "Message".to_owned(),
            parts,
        })
    }

    /// *Notices*: everything that was said, the newest first, on the card the licences stand on, beginning
    /// with the words of `about` where a line's button asked for them.
    pub(crate) fn show_what_was_said(&mut self, about: Option<&str>) {
        let kept = so_far();
        let now = std::time::SystemTime::now();
        let mut words = String::from("Notices\n\n");
        let mut entries = Vec::new();
        let mut asked = None;
        for notice in kept.newest_first() {
            let begins = words.lines().count();
            if asked.is_none() && about.is_some_and(|about| notice.is_about(about)) {
                asked = Some(begins);
            }
            entries.push((begins, notice.whole()));
            let mut head = ago(notice.at, now);
            if let Some(line) = notice
                .line
                .as_ref()
                .filter(|line| !line.document.is_empty())
            {
                head.push_str(" · ");
                head.push_str(&line.document);
            }
            if notice.times > 1 {
                // Writing into a `String` cannot fail.
                let _ = write!(head, " · {} times", notice.times);
            }
            self.broken(&head, &mut words);
            if let Some(line) = &notice.line {
                self.broken(&line.sentence, &mut words);
            }
            if !notice.words.is_empty() {
                self.broken(&notice.words, &mut words);
            }
            // Nothing folds on this card, so the facts stand beneath the short part.
            if !notice.details.is_empty() {
                words.push_str("Details:\n");
            }
            for fact in &notice.details {
                self.broken(fact, &mut words);
            }
            words.push('\n');
        }
        if kept.newest_first().next().is_none() {
            words.push_str("Nothing was said yet.\n");
        } else {
            words.insert_str(
                "Notices\n".len(),
                "C copies the notice that stands first.\n",
            );
            for (begins, _) in &mut entries {
                *begins = begins.saturating_add(1);
            }
            asked = asked.map(|at: usize| at.saturating_add(1));
        }
        if let Some(missing) = kept.missing() {
            self.broken(&missing, &mut words);
        }
        self.about.show_at(asked.unwrap_or(0));
        self.notices = Some(Said { words, entries });
        self.redraw();
    }

    /// The notice that stands first on the card, or the one it is scrolled into, goes to the clipboard,
    /// all of it.
    pub(crate) fn copy_the_first_notice(&mut self) {
        let first = self.about.first_line();
        let Some(said) = &self.notices else {
            return;
        };
        let whole = said
            .entries
            .iter()
            .take_while(|(begins, _)| *begins <= first)
            .last()
            .or(said.entries.first())
            .map(|(_, whole)| whole.clone());
        if let Some(whole) = whole {
            self.put_on_the_clipboard(whole);
        }
    }

    /// `sentence` in lines the card has the room for, added to `words`.
    fn broken(&self, sentence: &str, words: &mut String) {
        let (width, _, scale) = self.window().unwrap_or((800, 600, 1.0));
        let room = viewer_ui::chrome::notice_columns(width, scale);
        let mut long = 0_usize;
        for word in sentence
            .split_whitespace()
            .flat_map(|word| parts_of(word, room))
        {
            let count = word.chars().count();
            if long > 0 && long.saturating_add(count) >= room {
                words.push('\n');
                long = 0;
            } else if long > 0 {
                words.push(' ');
                long = long.saturating_add(1);
            }
            words.push_str(word);
            long = long.saturating_add(count);
        }
        words.push('\n');
    }

    /// What stands on the card of [`App::about`]: *Notices*, or the licences.
    pub(crate) fn on_the_card(&self) -> &str {
        self.notices
            .as_ref()
            .map_or(crate::NOTICE, |said| said.words.as_str())
    }
}
