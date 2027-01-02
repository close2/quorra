//! The errands of the window without a document (ADR 11657): a row of the card for each, a card that asks
//! for its file, and the cards of its own dialogue.
//!
//! Which there are, how one is carried out and what comes next is [`viewer_host::errand`]'s.

use std::path::PathBuf;
use std::time::Instant;

use pdf_render::DisplayList;
use viewer_accessibility::Asked;
use viewer_host::errand::Errand;
use viewer_host::errand::desk::{Desk, STOP, Stage};
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use viewer_host::start::{Came, Start};
use viewer_ui::chrome::{ArchiveCard, ArchivePress, Chrome, SmallerCard, SmallerPress};
use winit::event_loop::ControlFlow;
use winit::keyboard::{Key, NamedKey};

use super::{FILE, Row, Starting, TYPE_OR_DROP};

/// What stands over the line the place of a new file is typed in.
const TYPE_THE_PLACE: &str = "Type where the new file goes, and press Enter.";

/// What the button says that goes on with what was typed.
const GO_ON: &str = "Go On";

/// Which card is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Up {
    /// The window's own, with the tiles and the last files.
    #[default]
    Front,
    /// Which file this errand is done with.
    File(Errand),
    /// Where the new file goes.
    Place,
    /// A question of the errand.
    Question,
    /// What is next.
    Next,
    Smaller,
    Archive,
}

impl Up {
    /// Whether a name is typed on it.
    pub(super) const fn takes_a_name(self) -> bool {
        matches!(self, Self::Front | Self::File(_) | Self::Place)
    }
}

/// What an errand has on the window.
#[derive(Debug, Default)]
pub(super) struct Cards {
    pub(super) up: Up,
    smaller: SmallerCard,
    archive: ArchiveCard,
    /// The number of the stage that is shown.
    number: u64,
}

impl Cards {
    /// The card that is no list, in words.
    pub(super) fn aloud(&self) -> Option<Asked> {
        self.smaller.aloud().or_else(|| self.archive.aloud())
    }

    /// The card that is no list.
    pub(super) fn draw(&self, chrome: &Chrome, window: (u32, u32, f32)) -> Option<DisplayList> {
        let smaller = self.smaller.draw(chrome, window);
        smaller.or_else(|| self.archive.draw(chrome, window))
    }
}

/// The rows that stand over the files: what can be done now with the errand that is there, and the tiles.
pub(super) fn rows(start: &Start) -> Vec<(Row, ListRow)> {
    let row = |title: &str, sentence: &str| ListRow {
        title: title.to_owned(),
        sentence: sentence.to_owned(),
        role: Role::Choice,
        further: false,
    };
    let desk = start.desk();
    let acts = desk.map_or_default(Desk::offers);
    let mut rows: Vec<_> = acts
        .iter()
        .enumerate()
        .map(|(index, act)| (Row::Act(index), row(act.label, "")))
        .collect();
    if desk.is_some_and(Desk::can_stop) {
        rows.push((Row::Stop, row(STOP, "")));
    }
    let tiles = Errand::ALL.into_iter();
    rows.extend(tiles.map(|errand| {
        let shown = row(errand.command(), errand.sentence());
        (Row::Errand(errand), shown)
    }));
    rows
}

impl Starting {
    /// What the errand says on the window's own card.
    pub(super) fn what_the_errand_says(&self) -> Vec<String> {
        let desk = self.start.desk();
        let says = desk.map_or_default(|desk| [desk.says(), desk.longer()].map(str::to_owned));
        says.into_iter().filter(|words| !words.is_empty()).collect()
    }

    /// A tile was pressed: the card asks for its file.
    pub(super) fn asks_for_the_file_of(&mut self, errand: Errand) {
        self.path.clear();
        self.cards.up = Up::File(errand);
    }

    /// `path` is the file that the card which is up asks for. Whether the window is done.
    pub(super) fn takes(&mut self, path: PathBuf) -> bool {
        match self.cards.up {
            Up::File(errand) => self.takes_up(errand, path),
            Up::Front => {
                self.start.open(path);
                true
            }
            // A file is not what this card asks for.
            Up::Place | Up::Question | Up::Next | Up::Smaller | Up::Archive => false,
        }
    }

    /// The document in `row` of the last ones, likewise.
    pub(super) fn takes_the_listed(&mut self, row: usize) -> bool {
        match (self.cards.up, self.start.listed().get(row)) {
            (Up::File(errand), Some(listed)) => {
                let path = listed.path.clone();
                self.takes_up(errand, path)
            }
            _ => self.start.choose(row),
        }
    }

    fn takes_up(&mut self, errand: Errand, path: PathBuf) -> bool {
        self.path.clear();
        self.says.clear();
        self.start.search("");
        self.cards.up = Up::Front;
        let done = self.start.takes_up(errand, path);
        self.turn_to_the_stage();
        done
    }

    /// Does `what` with the errand, and turns to the card it has then.
    pub(super) fn desk(&mut self, what: impl FnOnce(&mut Desk)) {
        if let Some(desk) = self.start.desk_mut() {
            what(desk);
        }
        self.turn_to_the_stage();
    }

    /// The card of the errand's stage, where that is another than the one shown.
    fn turn_to_the_stage(&mut self) {
        let Some(desk) = self.start.desk() else {
            return;
        };
        if desk.number() == self.cards.number {
            return;
        }
        self.cards.number = desk.number();
        self.cards.smaller.close();
        let _closed = self.cards.archive.take();
        self.cards.up = match desk.stage() {
            Stage::Nothing => Up::Front,
            Stage::Asks(_) => Up::Question,
            Stage::Smaller(_) => Up::Smaller,
            Stage::Archive(choosing) => {
                self.cards.archive.show(choosing.clone());
                Up::Archive
            }
        };
    }

    /// Puts up the card that is up, which is not the window's own.
    pub(super) fn show_the_errand(&mut self) {
        self.card.close();
        let desk = self.start.desk();
        match self.cards.up {
            Up::Front | Up::Archive => {}
            Up::File(errand) => self.show_what_it_asks_for(errand),
            Up::Place => {
                let title = desk.and_then(Desk::asks_where);
                let title = title.map_or_default(|(title, ..)| title.to_owned());
                let asked = self.a_name_on_a_card(title, TYPE_THE_PLACE, Vec::new());
                self.card.show(asked);
            }
            Up::Question => {
                if let Some(Stage::Asks(asked)) = desk.map(Desk::stage) {
                    self.card.show(asked.clone());
                }
            }
            Up::Next => {
                if let Some(written) = desk.and_then(Desk::written) {
                    self.card.show(written.next_asked());
                }
            }
            Up::Smaller => {
                if let Some(Stage::Smaller(shown)) = desk.map(Desk::stage) {
                    self.cards.smaller.show(*shown);
                }
            }
        }
        self.draw();
        self.speak();
    }

    /// The card that asks which file `errand` is done with: a name typed, or one of the last files.
    fn show_what_it_asks_for(&mut self, errand: Errand) {
        let all = super::rows(&mut self.start).into_iter();
        let files = all.filter(|(row, _)| matches!(row, Row::File(_)));
        let (does, shown): (Vec<_>, Vec<_>) = files.unzip();
        self.rows = does;
        let asked = self.a_name_on_a_card(errand.asks_for().to_owned(), TYPE_OR_DROP, shown);
        self.card.show(asked);
        self.picture();
    }

    fn a_name_on_a_card(&self, title: String, how: &str, rows: Vec<ListRow>) -> ListAsked {
        let mut about = vec![how.to_owned(), format!("{FILE}{}|", self.path)];
        about.extend((!self.says.is_empty()).then(|| self.says.clone()));
        ListAsked {
            title,
            about,
            rows,
            go: GO_ON.to_owned(),
            other: None,
            people: None,
        }
    }

    /// Escape, or the button that closes, on a card that is not the window's own: the one before it.
    pub(super) fn put_the_errand_away(&mut self) {
        self.says.clear();
        self.path.clear();
        match self.cards.up {
            Up::Front => {}
            Up::File(_) | Up::Next => self.cards.up = Up::Front,
            Up::Place => self.cards.up = Up::Smaller,
            Up::Question | Up::Smaller | Up::Archive => self.desk(Desk::put_away),
        }
        self.show();
    }

    /// The button `act` of the line at the end. Whether the window is done.
    pub(super) fn act(&mut self, act: usize) -> bool {
        let desk = self.start.desk();
        let does = desk.and_then(|desk| desk.offers().get(act).map(|act| act.does));
        match does.map(|does| self.start.offered(&does)) {
            Some(Came::Done) => true,
            Some(Came::Asks(_)) => {
                self.cards.up = Up::Next;
                false
            }
            Some(Came::Nothing) | None => false,
        }
    }

    /// The place typed for the new file.
    pub(super) fn place_typed(&mut self) {
        let place = super::place(self.path.trim(), std::env::var_os("HOME").as_deref());
        self.path.clear();
        // One that was not written leaves the dialogue, and its line says why.
        self.cards.up = Up::Smaller;
        self.desk(|desk| desk.save(&place));
        if self.cards.up == Up::Smaller {
            self.says = self.what_the_errand_says().join(" ");
            self.begin_the_place();
        }
        self.show();
    }

    /// The line for the place, with the one that is offered in it.
    fn begin_the_place(&mut self) {
        let Some((_, folder, name)) = self.start.desk().and_then(Desk::asks_where) else {
            return;
        };
        let begins = folder.unwrap_or_default().join(name);
        self.path = begins.to_string_lossy().into_owned();
        self.cards.smaller.close();
        self.cards.up = Up::Place;
    }

    /// A card without a name to type was answered. Whether the window is done.
    pub(super) fn errand_answered(&mut self, answer: ListAnswer) -> bool {
        let done = if self.cards.up == Up::Next {
            self.cards.up = Up::Front;
            let done = self.start.next_chosen(&answer);
            self.turn_to_the_stage();
            done
        } else {
            self.desk(|desk| desk.answered(answer));
            false
        };
        if !done {
            self.show();
        }
        done
    }

    /// A key on a card without a name to type. Whether the window is done.
    pub(super) fn errand_key(&mut self, key: &Key<&str>) -> bool {
        match self.cards.up {
            Up::Smaller => {
                let press = self.cards.smaller.key(key);
                self.smaller_pressed(press);
            }
            Up::Archive => {
                let archive = &mut self.cards.archive;
                let moved = match key {
                    Key::Named(NamedKey::ArrowLeft) => archive.move_target(-1),
                    Key::Named(NamedKey::ArrowRight) => archive.move_target(1),
                    Key::Named(NamedKey::ArrowUp) => archive.move_profile(-1),
                    Key::Named(NamedKey::ArrowDown) => archive.move_profile(1),
                    Key::Named(NamedKey::Escape) => {
                        self.put_the_errand_away();
                        false
                    }
                    Key::Named(NamedKey::Enter) => {
                        if let Some(choosing) = archive.take() {
                            self.desk(|desk| desk.archive_chosen(choosing.chosen()));
                            self.show();
                        }
                        false
                    }
                    _ => false,
                };
                if moved {
                    self.draw();
                    self.speak();
                }
            }
            _ => {
                let press = self.card.key(key);
                return self.pressed(&press);
            }
        }
        false
    }

    /// The pointer pressed at `at`. Whether the window is done.
    pub(super) fn pressed_at(&mut self, at: (f32, f32)) -> bool {
        let size = self.size();
        match self.cards.up {
            Up::Smaller => {
                let press = self.cards.smaller.press(&self.chrome, at, size);
                self.smaller_pressed(press);
                false
            }
            Up::Archive => {
                let press = self.cards.archive.press(&self.chrome, at, size);
                if press == ArchivePress::Chose {
                    self.draw();
                    self.speak();
                }
                false
            }
            _ => {
                let press = self.card.press(&self.chrome, at, size);
                self.pressed(&press)
            }
        }
    }

    fn smaller_pressed(&mut self, press: SmallerPress) {
        match press {
            SmallerPress::Nothing => {}
            SmallerPress::Moved => {
                self.draw();
                self.speak();
            }
            SmallerPress::Did(did) => {
                self.desk(|desk| desk.smaller_did(did, || None));
                self.show();
            }
            SmallerPress::Closed => self.put_the_errand_away(),
            SmallerPress::Goes => {
                self.begin_the_place();
                self.show();
            }
        }
    }

    /// Looks for what has come to the errand, and says how long the loop may sleep.
    pub(super) fn look_at_the_errand(&mut self) -> ControlFlow {
        let moved = self.start.desk_mut().is_some_and(|desk| desk.look(|| None));
        let before = self.cards.number;
        self.turn_to_the_stage();
        // A person who types is not interrupted by sizes that arrive.
        if before != self.cards.number || (moved && !self.cards.up.takes_a_name()) {
            self.show();
        }
        let wait = self.start.desk().and_then(Desk::interval);
        wait.and_then(|wait| Instant::now().checked_add(wait))
            .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }
}
