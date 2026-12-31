//! The window of `quorra` started without a document (ADR 11405): a card with a line for a file's name,
//! and the last documents under it.
//!
//! What it shows and what each press means is [`viewer_host::start`]'s. This window has no toolkit to ask
//! for a file dialogue, so *Open…* is a name typed, as it is in the document's window.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use pdf_render::{Image, Raster, RasterFormat};
use viewer_host::kept_settings::Keeper;
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use viewer_host::start::{FORGET_ALL, FORGET_ONE, LAST_FILES, LAST_TIME, Start, TITLE, lines};
use viewer_ui::chrome::{Chrome, ListCard, ListPress, Room};
use viewer_ui::software::SoftwareSurface;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

/// The title of the card.
const OPEN_A_FILE: &str = "Open a file";

/// What stands over the line a name is typed in.
const TYPE_OR_DROP: &str = "Type where it lies and press Enter, or drop it here.";

/// What the button says.
const OPEN: &str = "Open";

/// What Enter and the button answer while there is neither a name nor a row.
const NOTHING_TYPED: &str = "Type a file's name first.";

/// How light the window is behind the card, which dims it.
const BEHIND: u8 = 0xF0;

/// Shows the window until a document is chosen in it, and goes on with that in this process's place.
/// Comes back where nothing was, or with the sentence that says why it could not.
pub(crate) fn without_a_document(keeper: Keeper, typed: &[OsString]) -> Result<(), String> {
    let start = Start::new(keeper);
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    let mut starting = Starting {
        chrome: Chrome::new()?,
        card: ListCard::default(),
        rows: Vec::new(),
        path: String::new(),
        says: start.says().to_owned(),
        start,
        window: None,
        pictures: Vec::new(),
        stands: false,
        cursor: (0.0, 0.0),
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
    LastTime,
    /// The document in this row of [`Start::listed`].
    File(usize),
    ForgetAll,
}

struct Starting {
    start: Start,
    chrome: Chrome,
    card: ListCard,
    /// What each row of the card does, from the top.
    rows: Vec<Row>,
    /// The name being typed.
    path: String,
    /// What came of the last press.
    says: String,
    window: Option<(Arc<Window>, SoftwareSurface)>,
    /// The small picture of each document of [`Start::listed`], once the window stood without them; nothing
    /// before they were read.
    pictures: Vec<Option<Image>>,
    /// Whether the card was on the screen.
    stands: bool,
    cursor: (f32, f32),
    held: ModifiersState,
    /// Why there is no window.
    refused: Option<String>,
}

/// The rows of the card for `start`, and what each does.
fn rows(start: &Start) -> Vec<(Row, ListRow)> {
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
        let [title, sentence] = lines(listed);
        let shown = ListRow {
            title,
            sentence,
            role: if listed.gone {
                Role::Gone
            } else {
                Role::Choice
            },
            further: false,
        };
        (Row::File(index), shown)
    });
    let mut rows: Vec<_> = files.collect();
    if start.has_a_last_time() {
        rows.push(plain(Row::LastTime, LAST_TIME));
    }
    if !start.listed().is_empty() {
        rows.push(plain(Row::ForgetAll, FORGET_ALL));
    }
    rows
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
        let (does, shown): (Vec<_>, Vec<_>) = rows(&self.start).into_iter().unzip();
        self.rows = does;
        let mut about = vec![TYPE_OR_DROP.to_owned(), format!("File: {}|", self.path)];
        about.extend((!self.says.is_empty()).then(|| self.says.clone()));
        about.extend((!shown.is_empty()).then(|| format!("{LAST_FILES}:")));
        self.card.show(ListAsked {
            title: OPEN_A_FILE.to_owned(),
            about,
            go: OPEN.to_owned(),
            other: (!shown.is_empty()).then(|| FORGET_ONE.to_owned()),
            rows: shown,
        });
        self.picture();
        self.draw();
    }

    /// Puts the small pictures, or their rooms, before the documents' names.
    fn picture(&mut self) {
        let rooms = self.rows.iter().map(|row| match row {
            Row::File(row) => Room::of(self.pictures.get(*row).cloned().flatten()),
            Row::LastTime | Row::ForgetAll => Room::None,
        });
        self.card.picture(rooms.collect());
    }

    /// Reads the small pictures, once the card has been on the screen without them.
    fn read_the_pictures(&mut self) {
        let files = self.start.listed().len();
        if !self.stands || self.pictures.len() == files {
            return;
        }
        self.pictures = (0..files)
            .map(|row| self.start.picture(row).map(|small| small.image()))
            .collect();
        self.picture();
        self.draw();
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
        let path = place(self.path.trim(), std::env::var_os("HOME").as_deref());
        match std::fs::metadata(&path) {
            Ok(found) if found.is_file() => {
                self.start.open(path);
                true
            }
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

    /// The card was answered. Whether the window is done.
    fn answered(&mut self, answer: &ListAnswer) -> bool {
        match (self.rows.get(answer.row).copied(), answer.other) {
            (Some(Row::File(row)), true) => {
                self.says = self.start.forget(row);
                self.pictures.clear();
            }
            (Some(Row::File(row)), false) => return self.start.choose(row),
            (Some(Row::LastTime), false) => {
                self.start.open_last_time();
                return true;
            }
            (Some(Row::ForgetAll), _) => self.says = self.start.forget_all(),
            (Some(Row::LastTime), true) => {}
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
                false
            }
            ListPress::Closed => true,
            ListPress::Chosen(answer) => {
                let done = if self.path.trim().is_empty() || answer.other {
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
        match key {
            Key::Character(text) => self.path.push_str(text),
            Key::Named(NamedKey::Space) => self.path.push(' '),
            Key::Named(NamedKey::Backspace) => {
                let _last = self.path.pop();
            }
            // A name that was typed is what Enter is for, whichever row the keys stand on.
            Key::Named(NamedKey::Enter) if !self.path.trim().is_empty() => {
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

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.read_the_pictures();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let done = match event {
            WindowEvent::CloseRequested => true,
            WindowEvent::RedrawRequested
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                self.draw();
                false
            }
            WindowEvent::ModifiersChanged(held) => {
                self.held = held.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key.as_ref())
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
            } => {
                let press = self.card.press(&self.chrome, self.cursor, self.size());
                self.pressed(&press)
            }
            WindowEvent::DroppedFile(path) => match viewer_host::dropped_path(&path) {
                Ok(path) => {
                    self.start.open(path);
                    true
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

    /// With nothing remembered the card has no row, and says nothing of any.
    #[test]
    fn nothing_remembered_is_no_row() {
        assert_eq!(rows(&Start::new(Keeper::default())), []);
    }
}
