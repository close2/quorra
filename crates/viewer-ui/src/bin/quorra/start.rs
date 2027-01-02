//! The window of `quorra` started without a document (ADR 11405): a card with a line for a file's name,
//! and the last documents under it.
//!
//! An errand that needs no document on the screen is done on the cards its own dialogue has in a document's
//! window ([`errands`], ADR 11657).
//!
//! What it shows and what each press means is [`viewer_host::start`]'s. This window has no toolkit to ask
//! for a file dialogue, so *Open…* is a name typed, as it is in the document's window; a word that is no
//! place searches the last documents instead. What the card says is published to an assistive technology as
//! the document's window publishes its cards.

#[path = "start/errands.rs"]
mod errands;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use pdf_render::{Image, Raster, RasterFormat};
use viewer_accessibility::{Asked, Bridge, Part};
use viewer_host::errand::Errand;
use viewer_host::kept_settings::Keeper;
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use viewer_host::start::{
    DO_NOT_REMEMBER, FORGET_ALL, FORGET_ONE, LAST_FILES, LAST_TIME, NONE_FOUND, Start, TITLE, lines,
};
use viewer_ui::chrome::{Chrome, ListCard, ListPress, Room};

use self::errands::{Cards, Up};
use viewer_ui::software::SoftwareSurface;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

/// The title of the card.
const OPEN_A_FILE: &str = "Open a file";

/// What stands over the line a name is typed in.
const TYPE_OR_DROP: &str = "Type where it lies and press Enter, or drop it here.";

/// What is said after it where there are last documents.
const OR_SEARCH: &str = "A word of its name finds it among the files below.";

/// What stands before the name that is typed.
const FILE: &str = "File: ";

/// What the button says.
const OPEN: &str = "Open";

/// What Enter and the button answer while there is neither a name nor a row.
const NOTHING_TYPED: &str = "Type a file's name first.";

/// How light the window is behind the card, which dims it.
const BEHIND: u8 = 0xF0;

/// Shows the window until a document is chosen in it, and goes on with that in this process's place.
/// Comes back where nothing was, or with the sentence that says why it could not. An errand that is `begun`
/// is done in it, under `settings`.
pub(crate) fn without_a_document(
    keeper: Keeper,
    typed: &[OsString],
    settings: viewer_host::Settings,
    begun: Option<(Errand, PathBuf)>,
) -> Result<(), String> {
    let mut start = Start::new(keeper).under(settings);
    if let Some((errand, path)) = begun {
        // It is none on the pages, so the window is not done with it.
        let _not_done = start.takes_up(errand, path);
    }
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    let waker = event_loop.create_proxy();
    let mut starting = Starting {
        chrome: Chrome::new()?,
        card: ListCard::default(),
        cards: Cards::default(),
        rows: Vec::new(),
        path: String::new(),
        says: start.says().to_owned(),
        start,
        window: None,
        pictures: BTreeMap::new(),
        stands: false,
        spoken: Bridge::new(move || {
            // A loop that has exited has nobody left to speak to.
            let _ = waker.send_event(());
        }),
        attended: false,
        said: None,
        cursor: (0.0, 0.0),
        clipboard: viewer_ui::clipboard::Clipboard::new(),
        held: ModifiersState::empty(),
        refused: None,
    };
    event_loop
        .run_app(&mut starting)
        .map_err(|error| error.to_string())?;
    match starting.refused.or_else(|| starting.start.goes_on(typed)) {
        Some(refused) => Err(refused),
        None => Ok(()),
    }
}

/// What a row of the card does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// This button of the line at the end of an errand.
    Act(usize),
    /// What stops the errand.
    Stop,
    /// The tile of this errand.
    Errand(Errand),
    LastTime,
    /// The document in this row of [`Start::listed`].
    File(usize),
    ForgetAll,
    DoNotRemember,
}

struct Starting {
    start: Start,
    chrome: Chrome,
    card: ListCard,
    /// What the errand has on the window, and which card is up.
    cards: Cards,
    /// What each row of the card does, from the top.
    rows: Vec<Row>,
    /// The name being typed.
    path: String,
    /// What came of the last press.
    says: String,
    window: Option<(Arc<Window>, SoftwareSurface)>,
    /// The small picture of each document that was listed since the window stood, by its place: a search
    /// lists fewer of them and then all again, and reads none twice.
    pictures: BTreeMap<PathBuf, Option<Image>>,
    /// Whether the card was on the screen.
    stands: bool,
    /// Where an assistive technology is told what the card says, whether one is there, and what it was
    /// told last.
    spoken: Bridge,
    attended: bool,
    said: Option<Asked>,
    cursor: (f32, f32),
    /// Where the command that does the same as a dialogue is put.
    clipboard: viewer_ui::clipboard::Clipboard,
    held: ModifiersState,
    /// Why there is no window.
    refused: Option<String>,
}

/// The rows of the card for `start`, and what each does.
fn rows(start: &mut Start) -> Vec<(Row, ListRow)> {
    let mut rows = errands::rows(start);
    let plain = |row, title: &str| {
        let shown = ListRow {
            title: title.to_owned(),
            sentence: String::new(),
            role: Role::Choice,
            further: false,
        };
        (row, shown)
    };
    let files = start.listed().iter().enumerate().map(|(index, listed)| {
        let [title, mut sentence] = lines(listed);
        if listed.gone {
            sentence.push_str(". Enter looks for it");
        }
        let shown = ListRow {
            title,
            sentence,
            role: Role::Choice,
            further: false,
        };
        (Row::File(index), shown)
    });
    // A word that is searched is searched among the files.
    if !start.searched().is_empty() {
        return files.collect();
    }
    rows.extend(files);
    // What acts on the whole list stands beneath the whole list.
    if start.has_a_last_time() {
        rows.push(plain(Row::LastTime, LAST_TIME));
    }
    if start.has_a_list() {
        rows.push(plain(Row::ForgetAll, FORGET_ALL));
    }
    if start.may_stop_remembering() {
        rows.push(plain(Row::DoNotRemember, DO_NOT_REMEMBER));
    }
    rows
}

/// What of `typed` is searched in the list: all of it, unless it is the beginning of a place.
fn searched(typed: &str) -> &str {
    let place = typed.starts_with('~') || typed.contains(std::path::is_separator);
    if place { "" } else { typed.trim() }
}

/// `card` with the name typed on it as the entry it is, so that a letter typed is a change in that and not
/// another card.
fn with_an_entry(mut card: Asked, typed: &str) -> Asked {
    for part in &mut card.parts {
        if matches!(part, Part::Words(words) if words.starts_with(FILE)) {
            *part = Part::Entry {
                name: FILE.trim_end_matches([':', ' ']).to_owned(),
                shows: typed.to_owned(),
                password: false,
            };
        }
    }
    card
}

/// `typed` as a place on this machine, with the shell's `~/` for the person's own directory.
fn place(typed: &str, home: Option<&std::ffi::OsStr>) -> PathBuf {
    match (typed.strip_prefix("~/"), home) {
        (Some(beneath), Some(home)) => PathBuf::from(home).join(beneath),
        _ => PathBuf::from(typed),
    }
}

impl Starting {
    /// Puts the card up anew, from what is remembered and typed now.
    fn show(&mut self) {
        if self.cards.up != Up::Front {
            self.show_the_errand();
            return;
        }
        let (does, shown): (Vec<_>, Vec<_>) = rows(&mut self.start).into_iter().unzip();
        self.rows = does;
        let mut how = TYPE_OR_DROP.to_owned();
        if self.start.shows_a_list() {
            how = format!("{how} {OR_SEARCH}");
        }
        let mut about = vec![how, format!("{FILE}{}|", self.path)];
        about.extend((!self.says.is_empty()).then(|| self.says.clone()));
        if self.start.shows_a_list() && self.start.listed().is_empty() {
            about.push(NONE_FOUND.to_owned());
        }
        about.extend(self.what_the_errand_says());
        let files = self.rows.iter().any(|row| matches!(row, Row::File(_)));
        if files && matches!(self.rows.first(), Some(Row::File(_))) {
            about.push(format!("{LAST_FILES}:"));
        }
        self.card.show(ListAsked {
            pages: None,
            title: OPEN_A_FILE.to_owned(),
            about,
            go: OPEN.to_owned(),
            other: files.then(|| FORGET_ONE.to_owned()),
            people: None,
            rows: shown,
        });
        // The keys stand on what the person most likely came for: what an errand ended with, or the last
        // file, which Enter alone opens. The tiles are a key above it.
        let first = |row: &Row| matches!(row, Row::Act(_) | Row::Stop);
        let begins = self.rows.iter().position(first);
        let file = |row: &Row| matches!(row, Row::File(_));
        let begins = begins.or_else(|| self.rows.iter().position(file));
        self.card.begin_at(begins.unwrap_or(0));
        let commands = self.rows.iter().take_while(|row| !file(row));
        self.card.at_once(commands.count());
        self.picture();
        self.draw();
    }

    /// Puts the small pictures, or their rooms, before the documents' names.
    fn picture(&mut self) {
        let listed = self.start.listed();
        let rooms = self.rows.iter().map(|row| match row {
            Row::File(row) => Room::of(
                listed
                    .get(*row)
                    .and_then(|row| self.pictures.get(&row.path).cloned())
                    .flatten(),
            ),
            Row::Errand(errand) => Room::Command(errand.command()),
            Row::Act(_) | Row::Stop | Row::LastTime | Row::ForgetAll | Row::DoNotRemember => {
                Room::None
            }
        });
        self.card.picture(rooms.collect());
    }

    /// Reads the small pictures, once the card has been on the screen without them.
    fn read_the_pictures(&mut self) {
        if !self.stands {
            return;
        }
        let before = self.pictures.len();
        for (index, row) in self.start.listed().iter().enumerate() {
            if !self.pictures.contains_key(&row.path) {
                let picture = self.start.picture(index).map(|small| small.image());
                self.pictures.insert(row.path.clone(), picture);
            }
        }
        if self.pictures.len() == before {
            return;
        }
        self.picture();
        self.draw();
        self.speak();
    }

    /// Tells whoever listens what the card says, once for each change of it.
    fn speak(&mut self) {
        let attended = self.spoken.attended();
        if attended && !self.attended {
            self.place();
        }
        self.attended = attended;
        let aloud = self.card.aloud().or_else(|| self.cards.aloud());
        let Some(card) = aloud.filter(|_| attended) else {
            return;
        };
        let card = with_an_entry(card, &self.path);
        if self.said.as_ref() != Some(&card) {
            self.spoken.ask(TITLE, &card);
            self.said = Some(card);
        }
    }

    /// Tells it where the window is.
    fn place(&mut self) {
        let Some((window, _)) = &self.window else {
            return;
        };
        if let (Ok(outer), Ok(inner)) = (window.outer_position(), window.inner_position()) {
            self.spoken.placed(
                crate::access::extents(outer.into(), window.outer_size().into()),
                crate::access::extents(inner.into(), window.inner_size().into()),
            );
        }
    }

    fn size(&self) -> (u32, u32, f32) {
        self.window.as_ref().map_or((1, 1, 1.0), |(window, _)| {
            let size = window.inner_size();
            #[expect(clippy::cast_possible_truncation, reason = "a screen's scale")]
            let scale = window.scale_factor() as f32;
            (size.width, size.height, scale)
        })
    }

    fn draw(&mut self) {
        let size = self.size();
        let card = self.card.draw(&self.chrome, size);
        let card = card.or_else(|| self.cards.draw(&self.chrome, size));
        let (Some((_, surface)), Some(card)) = (&mut self.window, card) else {
            return;
        };
        let pixels = u64::from(size.0).saturating_mul(u64::from(size.1));
        let Ok(bytes) = usize::try_from(pixels.saturating_mul(4)) else {
            return;
        };
        // A window folded away has no pixels, and its next size draws it.
        if bytes == 0 {
            return;
        }
        let behind = Raster {
            width: size.0,
            height: size.1,
            format: RasterFormat::Rgba8,
            data: vec![BEHIND; bytes],
        };
        if let Err(error) = surface.present(&behind, &[&card]) {
            viewer_host::tell!("note: {error}");
        }
        self.stands = true;
    }

    /// The file typed, where one was. Whether the window is done.
    fn open_what_was_typed(&mut self) -> bool {
        if self.cards.up == Up::Place {
            self.place_typed();
            return false;
        }
        let path = place(self.path.trim(), std::env::var_os("HOME").as_deref());
        match std::fs::metadata(&path) {
            Ok(found) if found.is_file() => self.takes(path),
            Ok(_) => {
                "That is not a file.".clone_into(&mut self.says);
                false
            }
            Err(error) => {
                self.says = format!("That file was not opened: {error}.");
                false
            }
        }
    }

    /// Whether what was typed is a word that found something in the list, and is no file itself.
    fn found_in_the_list(&self) -> bool {
        !self.start.searched().is_empty()
            && !self.start.listed().is_empty()
            && !std::path::Path::new(self.path.trim()).is_file()
    }

    /// The card was answered. Whether the window is done.
    fn answered(&mut self, answer: &ListAnswer) -> bool {
        match (self.rows.get(answer.row).copied(), answer.other) {
            (Some(Row::File(row)), true) => self.says = self.start.forget(row),
            (Some(Row::File(row)), false) => {
                if let Some(sought) = self.start.sought(row) {
                    self.says = format!("{} Type it, and press Enter.", sought.title);
                    self.path = sought.folder.join("").display().to_string();
                    self.start.search("");
                } else {
                    return self.takes_the_listed(row);
                }
            }
            (Some(Row::LastTime), false) => {
                self.start.open_last_time();
                return true;
            }
            (Some(Row::ForgetAll), _) => self.says = self.start.forget_all(),
            (Some(Row::DoNotRemember), false) => self.says = self.start.do_not_remember(),
            (Some(Row::Act(act)), false) => return self.act(act),
            (Some(Row::Stop), false) => self.desk(viewer_host::errand::desk::Desk::stop),
            (Some(Row::Errand(errand)), false) => self.asks_for_the_file_of(errand),
            (
                Some(Row::Act(_) | Row::Stop | Row::Errand(_) | Row::LastTime | Row::DoNotRemember),
                true,
            ) => {}
            (None, _) => NOTHING_TYPED.clone_into(&mut self.says),
        }
        false
    }

    /// What a key or a press came to. Whether the window is done.
    fn pressed(&mut self, press: &ListPress) -> bool {
        match press {
            ListPress::Nothing => false,
            ListPress::Moved => {
                self.draw();
                self.speak();
                false
            }
            ListPress::Closed if self.cards.up == Up::Front => true,
            ListPress::Closed => {
                self.put_the_errand_away();
                false
            }
            ListPress::Chosen(answer) if !self.cards.up.takes_a_name() => {
                self.errand_answered(answer.clone())
            }
            ListPress::Chosen(answer) => {
                let done =
                    if self.path.trim().is_empty() || answer.other || self.found_in_the_list() {
                        self.answered(answer)
                    } else {
                        self.open_what_was_typed()
                    };
                if !done {
                    self.show();
                }
                done
            }
        }
    }

    /// A key. Whether the window is done.
    fn key(&mut self, key: &Key<&str>) -> bool {
        if self.held.control_key() {
            return matches!(key, Key::Character("w" | "W" | "q" | "Q"));
        }
        if !self.cards.up.takes_a_name() {
            return self.errand_key(key);
        }
        match key {
            Key::Character(text) => self.path.push_str(text),
            Key::Named(NamedKey::Space) => self.path.push(' '),
            Key::Named(NamedKey::Backspace) => {
                let _last = self.path.pop();
            }
            // A name that was typed is what Enter is for, whichever row the keys stand on.
            Key::Named(NamedKey::Enter)
                if !self.path.trim().is_empty() && !self.found_in_the_list() =>
            {
                let done = self.open_what_was_typed();
                if !done {
                    self.show();
                }
                return done;
            }
            _ => {
                let press = self.card.key(key);
                return self.pressed(&press);
            }
        }
        self.says.clear();
        self.start.search(searched(&self.path));
        self.show();
        false
    }
}

impl ApplicationHandler for Starting {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(winit::dpi::LogicalSize::new(720.0, 640.0));
        let made = event_loop
            .create_window(attributes)
            .map_err(|error| error.to_string())
            .and_then(|window| {
                let window = Arc::new(window);
                let surface = SoftwareSurface::new(Arc::clone(&window));
                surface
                    .map(|surface| (window, surface))
                    .map_err(|error| error.to_string())
            });
        match made {
            Ok(made) => {
                self.window = Some(made);
                self.show();
            }
            Err(refused) => {
                self.refused = Some(refused);
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.read_the_pictures();
        event_loop.set_control_flow(self.look_at_the_errand());
    }

    /// An assistive technology has come, or gone, or asks for something. What it may ask of a card is where
    /// the keys are, and a card says that itself.
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        let _asked = self.spoken.requested();
        self.speak();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if viewer_ui::winit_input::pressed_elsewhere(&event) {
            return;
        }
        let done = match event {
            WindowEvent::CloseRequested => true,
            WindowEvent::RedrawRequested
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                self.draw();
                false
            }
            WindowEvent::Focused(active) => {
                if !active {
                    self.lets_go();
                }
                self.spoken.focused(active);
                false
            }
            WindowEvent::Moved(_) => {
                self.place();
                false
            }
            WindowEvent::ModifiersChanged(held) => {
                self.held = held.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key.as_ref())
            }
            WindowEvent::KeyboardInput { .. }
            | WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.lets_go();
                false
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => f64::from(lines),
                    MouseScrollDelta::PixelDelta(by) => by.y,
                };
                if up != 0.0 {
                    self.wheel(up < 0.0);
                }
                false
            }
            WindowEvent::CursorMoved { position, .. } => {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a place in a window, which is thousands of pixels"
                )]
                let at = (position.x as f32, position.y as f32);
                self.cursor = at;
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => self.pressed_at(self.cursor),
            WindowEvent::DroppedFile(path) => match viewer_host::dropped_path(&path) {
                // winit does not say where it was dropped, so it is the file of the card that is up.
                Ok(path) => {
                    let done = self.takes(path);
                    if !done {
                        self.show();
                    }
                    done
                }
                Err(refused) => {
                    self.says = refused;
                    self.show();
                    false
                }
            },
            _ => false,
        };
        if done {
            event_loop.exit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name begins at the person's own directory where it says so, and is as it was typed otherwise.
    #[test]
    fn a_name_is_typed_as_in_a_shell() {
        let home = Some(std::ffi::OsStr::new("/home/a"));
        assert_eq!(place("~/b c.pdf", home), PathBuf::from("/home/a/b c.pdf"));
        assert_eq!(place("~/b.pdf", None), PathBuf::from("~/b.pdf"));
        assert_eq!(place("/d/~/b.pdf", home), PathBuf::from("/d/~/b.pdf"));
    }

    /// With nothing remembered the card has the tiles, and says nothing of any file.
    #[test]
    fn nothing_remembered_leaves_the_tiles() {
        let rows = rows(&mut Start::new(Keeper::default()));
        let tiles = Errand::ALL.map(Row::Errand);
        assert_eq!(rows.iter().map(|(row, _)| *row).collect::<Vec<_>>(), tiles);
    }

    /// A word is searched in the list, and the beginning of a place is not.
    #[test]
    fn a_word_is_searched_and_a_place_is_not() {
        assert_eq!(searched(" rent may"), "rent may");
        for place in ["/home/a", "~/rent", "papers/rent.pdf"] {
            assert_eq!(searched(place), "");
        }
    }

    /// What is typed is told as the entry it is typed in, where the keys are.
    #[test]
    fn the_name_is_told_as_an_entry() {
        let card = Asked {
            title: OPEN_A_FILE.to_owned(),
            parts: vec![
                Part::Words(TYPE_OR_DROP.to_owned()),
                Part::Words(format!("{FILE}rent|")),
            ],
        };
        let told = with_an_entry(card, "rent");
        assert_eq!(
            told.parts.get(1),
            Some(&Part::Entry {
                name: "File".to_owned(),
                shows: "rent".to_owned(),
                password: false,
            })
        );
    }
}
