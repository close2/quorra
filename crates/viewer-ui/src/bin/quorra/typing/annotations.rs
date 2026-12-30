//! The two annotations typed into or drawn here: §12.5.6.6's free text and §12.5.6.4's note.

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Edit, Query};
use viewer_host::in_order::Given;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{Drawing, FREE_TEXT_INK, Target, Typing, after, before, caret_boundary, spliced};
use crate::app::App;

impl App {
    /// A press on an open popup window whose text is a note a person may retype: the keyboard goes
    /// to the note, and the press goes no further, since the window is over the page and a press
    /// on it is not a press on what is underneath (ADR 1726).
    ///
    /// §12.5.6.14's popup "shall be used for editing the parent's text", and
    /// `viewer_core::PopupWindow::note` names the note where the window's text is one this program
    /// retypes, and the window's focus ring says it has the keyboard. **The caret goes where the
    /// press went**: this host lays a note's lines out itself, so the place is
    /// `chrome::popup_offset` over the layout `chrome::popup_windows` draws — the same lines, so
    /// the caret stands where the next character goes (ADR 1739). A window drawn from Table 172's
    /// `/RC` places it the same way, at the glyphs its runs lay out, on the `/Contents` offsets
    /// their characters are (ADR 1770). A window whose text is not retyped takes the press as
    /// before.
    pub(crate) fn press_on_note(&mut self, at: (f32, f32)) -> bool {
        let Answer::Popups(windows) = self.viewer.query(Query::Popups) else {
            return false;
        };
        // The last window drawn is the one on top.
        let Some(window) = windows
            .iter()
            .rev()
            .find(|window| viewer_host::covers(window.quad, at))
        else {
            return false;
        };
        let Some(note) = window.note else {
            return false;
        };
        let end = window.text.as_deref().map_or(0, str::len);
        let caret = self.note_offset(window, at).unwrap_or(end);
        viewer_host::tell!(
            "note: typing into the text note {} {} at {caret} of {end}",
            note.number,
            note.generation
        );
        self.typing = Some(Typing::at_offset(Target::Note(note), super::MIDDLE, caret));
        self.redraw();
        true
    }

    /// One end of the drag that draws §12.5.6.6's rectangle.
    ///
    /// The press records a corner and the release sends `Edit::FreeText` with both, then aims the
    /// keyboard at what it made — which needs no event, because `Query::FreeTextAt` at a point
    /// inside the rectangle answers with the annotation the core just added. Asking rather than
    /// being told is the rule this vocabulary has grown by: a message is added for a question a
    /// host cannot answer for itself, and this is not one.
    ///
    /// **The mode ends with the release, whether or not anything was made.** A drag that never
    /// moved has drawn no box and the core answers it by doing nothing (`add_free_text` refuses a
    /// rectangle with no area); leaving the mode armed after that would be a program that seemed
    /// stuck.
    pub(crate) fn draw_free_text(&mut self, drawing: Drawing, element: ElementState) {
        let at = self.on_page(self.cursor);
        match (drawing, element) {
            (Drawing::Armed, ElementState::Pressed) => {
                self.drawn_on = Some(Given::to_a_click(&self.viewer, at));
                self.drawing = Some(Drawing::From(at));
            }
            (Drawing::From(from), ElementState::Released) => {
                self.drawing = self.tool_state.kept.then_some(Drawing::Armed);
                self.mind_the_tools();
                let given = self
                    .drawn_on
                    .take()
                    .unwrap_or_else(|| Given::to_a_click(&self.viewer, from));
                if !self.keeps_the_rectangle(from, at, &given) {
                    match given.stands(&self.viewer).said() {
                        None => self.make_the_rectangle(from, at),
                        Some(said) => viewer_host::tell!("note: {said}"),
                    }
                }
                self.redraw();
            }
            (Drawing::Armed, ElementState::Released)
            | (Drawing::From(_), ElementState::Pressed) => {}
        }
    }

    /// Enter while the *Text Box* tool is in the hand: `viewer_host::annotating::box_in_the_middle`'s
    /// box, with the keyboard in it. `false` where the tool is not in the hand or no page is shown.
    pub(crate) fn box_by_key(&mut self) -> bool {
        if !matches!(self.drawing, Some(Drawing::Armed)) {
            return false;
        }
        let Some((width, height, _)) = self.window() else {
            return false;
        };
        let viewport = (
            width.saturating_sub(self.inset()),
            height.saturating_sub(self.room.row()),
        );
        let Some((from, to)) = viewer_host::annotating::box_in_the_middle(&self.viewer, viewport)
        else {
            return false;
        };
        self.drawing = self.tool_state.kept.then_some(Drawing::Armed);
        self.mind_the_tools();
        let given = Given::to_a_click(&self.viewer, from);
        if !self.keeps_the_rectangle(from, to, &given) {
            self.make_the_rectangle(from, to);
        }
        self.redraw();
        true
    }

    /// Makes the free text annotation between `from` and `to` and puts the keyboard in it.
    pub(crate) fn make_the_rectangle(&mut self, from: (f32, f32), to: (f32, f32)) {
        // The colour of the *text*, which Table 177's `/DA` carries — Table 166's `/C` is
        // an icon's background, a popup's title bar and a link's border, none of which
        // this subtype has. A dark red is this host's choice and no clause's, the same
        // footing the highlight's yellow stands on.
        self.dispatch(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: FREE_TEXT_INK,
        }));
        let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
        self.typing = self.aim_at_free_text(middle);
        if self.typing.is_none() {
            viewer_host::tell!("note: {}", viewer_host::annotating::NO_FREE_TEXT);
        }
    }

    /// Where a press at `at` puts the caret in a note's window — `chrome::popup_offset`, under the
    /// scale the window is drawn at — or `None` where the window's text has no such place.
    fn note_offset(&self, window: &viewer_core::PopupWindow, at: (f32, f32)) -> Option<usize> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        viewer_ui::chrome::popup_offset(chrome, window, at, scale)
    }

    /// The offset a line up or down from `caret` stands at in a note's window, at the same place
    /// across, or `None` where there is no line there or no layout to ask.
    fn note_line(
        &self,
        window: &viewer_core::PopupWindow,
        caret: usize,
        down: bool,
    ) -> Option<usize> {
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let ((x, top), (_, bottom)) = viewer_ui::chrome::popup_caret(chrome, window, caret, scale)?;
        // One line's advance from the middle of this one: the caret is `1.25` of the text size
        // tall, and `chrome::popup_windows` sets its lines `1.25` of the text size apart.
        let step = bottom - top;
        let middle = f32::midpoint(top, bottom);
        let to = if down { middle + step } else { middle - step };
        let moved = viewer_ui::chrome::popup_offset(chrome, window, (x, to), scale)?;
        // The nearest line to a point past the first or the last is that line itself.
        (moved != caret).then_some(moved)
    }

    /// One key press while a note's window has the keyboard, the caret where a press or a key put
    /// it ([`App::press_on_note`] says how): a character, a space or a return goes in at the
    /// caret, Backspace and Delete take out the character before or after it, the four arrows,
    /// Home and End move it, and Escape gives the keyboard back to the page. Every other key is
    /// consumed, so that a page does not turn under somebody typing.
    pub(super) fn typed_into_note(
        &mut self,
        typing: Typing,
        note: ObjectId,
        key: &Key<&str>,
    ) -> bool {
        // The window's text as the core shows it — the note's retyping where there is one — while
        // the window is still open on the screen; a window that closed takes the keyboard back.
        let window = match self.viewer.query(Query::Popups) {
            Answer::Popups(windows) => windows.into_iter().find(|window| window.note == Some(note)),
            _ => None,
        };
        let Some(window) = window else {
            self.typing = None;
            return false;
        };
        let current = window.text.clone().unwrap_or_default();
        let current = current.as_str();
        // The note's text is the core's and a script may have retyped it since the last key, so
        // the caret is clamped to the text this press starts from.
        let caret = caret_boundary(current, typing.caret);
        let (next, moved) = match *key {
            Key::Named(NamedKey::Escape) => {
                self.typing = None;
                viewer_host::tell!("note: the keyboard is back on the page");
                self.redraw();
                return true;
            }
            Key::Character(_) if self.control => return true,
            Key::Named(NamedKey::ArrowLeft) => (None, before(current, caret)),
            Key::Named(NamedKey::ArrowRight) => (None, after(current, caret)),
            Key::Named(NamedKey::ArrowUp) => {
                (None, self.note_line(&window, caret, false).unwrap_or(caret))
            }
            Key::Named(NamedKey::ArrowDown) => {
                (None, self.note_line(&window, caret, true).unwrap_or(caret))
            }
            Key::Named(NamedKey::Home) => (None, 0),
            Key::Named(NamedKey::End) => (None, current.len()),
            _ => match note_typed(current, caret, key) {
                Some(typed) => typed,
                None => return true,
            },
        };
        if let Some(next) = next {
            self.dispatch(Command::Edit(Edit::SetNoteText {
                annotation: note,
                text: next,
            }));
        }
        self.typing = Some(Typing {
            caret: moved,
            anchor: moved,
            ..typing
        });
        self.redraw();
        true
    }
}

/// A key that types into a note: the text the core is given, `None` where the key changed
/// nothing, and the caret after it; `None` for a key that does not type.
///
/// A character, a space or a return goes in at `caret`, and Backspace and Delete take out the
/// character before or after it. The text sent is as it will be written
/// (`pdf_model::popup::as_written`), each paragraph break §12.5.6.2's carriage return — Enter's
/// own, and a line feed the note came with — and the caret is placed in that text: a line feed is
/// one byte as its carriage return is, and a carriage return with its line feed is one byte fewer
/// (ADR 5533).
fn note_typed(current: &str, caret: usize, key: &Key<&str>) -> Option<(Option<String>, usize)> {
    let inserted = |text: &str| {
        (
            spliced(current, caret, caret, text),
            caret.saturating_add(text.len()),
        )
    };
    let (next, moved) = match *key {
        Key::Named(NamedKey::Backspace) => {
            let from = before(current, caret);
            (spliced(current, from, caret, ""), from)
        }
        Key::Named(NamedKey::Delete) => (spliced(current, caret, after(current, caret), ""), caret),
        // §12.5.6.2: "a CARRIAGE RETURN (0Dh) shall be used" between paragraphs.
        Key::Named(NamedKey::Enter) => inserted("\r"),
        Key::Named(NamedKey::Space) => inserted(" "),
        Key::Character(text) if !text.is_empty() => inserted(text),
        _ => return None,
    };
    // A key that changed nothing sends nothing, even where the writing would respell a break, and
    // leaves the caret in the text the core still holds.
    if next == current {
        return Some((None, moved));
    }
    Some((
        Some(pdf_model::popup::as_written(&next)),
        pdf_model::popup::as_written_offset(&next, moved),
    ))
}

#[cfg(test)]
mod tests {
    use winit::keyboard::{Key, NamedKey};

    use super::note_typed;

    /// §12.5.6.2 as Issue #90 corrects it: "When providing the Contents key, if separating text
    /// into paragraphs, a CARRIAGE RETURN (0Dh) shall be used and not, for example, a LINE FEED
    /// character (0Ah)." Enter in a note's window is a carriage return in what the core is given.
    #[test]
    fn a_return_typed_into_a_note_is_a_carriage_return() {
        let enter = Key::Named(NamedKey::Enter);
        assert_eq!(
            note_typed("onetwo", 3, &enter),
            Some((Some("one\rtwo".to_owned()), 4))
        );
    }

    /// A note that came with a carriage return and line feed between its paragraphs is sent with
    /// one carriage return there once anything is typed, and the caret stays between the same two
    /// characters (ADR 1798 section 3's arithmetic); a key that changes nothing sends nothing.
    #[test]
    fn a_caret_after_a_break_stays_between_the_same_characters_once_the_note_is_written() {
        let typed = note_typed("ab\r\ncd", 5, &Key::Character("X"));
        assert_eq!(typed, Some((Some("ab\rcXd".to_owned()), 5)));
        let undone_break = note_typed("ab\r\ncd", 4, &Key::Named(NamedKey::Backspace));
        assert_eq!(undone_break, Some((Some("abcd".to_owned()), 2)));
        let fed = note_typed("ab\ncd", 3, &Key::Named(NamedKey::Delete));
        assert_eq!(fed, Some((Some("ab\rd".to_owned()), 3)));
        assert_eq!(
            note_typed("ab\r\ncd", 0, &Key::Named(NamedKey::Backspace)),
            Some((None, 0))
        );
        assert_eq!(note_typed("ab", 0, &Key::Named(NamedKey::ArrowLeft)), None);
    }
}
