//! One key press while a field has the keyboard.

use viewer_core::{Answer, Command, Edit, Entered, Query};
use winit::keyboard::{Key, NamedKey};

use super::{Aim, Typing, after, before, caret_boundary, spliced, stepped};
use crate::app::App;

impl App {
    /// One key press, while a field has the keyboard. Answers whether it was consumed.
    ///
    /// **Nothing is buffered here**, but for a password field's characters, which the core does not
    /// answer with (`obscured`, ADR 9520). Every press re-asks the core what the field says and sends
    /// back that value with one character added or one removed, so §12.7.5.3's `DoNotScroll`
    /// truncating a value is a thing the host *reads* rather than a thing it has to predict
    /// (ADR 0197). It costs a query per keystroke, which is a walk of one page's annotations.
    pub(crate) fn typed(&mut self, key: &Key<&str>) -> bool {
        match self.typing.map(|typing| (typing, typing.note())) {
            Some((typing, Some(note))) => self.typed_into_note(typing, note, key),
            Some((_, None)) => self.typed_into_value(key),
            None => false,
        }
    }

    /// What `letter` does with Control in the field being typed into: *Cut*, *Copy* or *Paste* chosen
    /// from its menu.
    pub(crate) fn clip_in_the_field(&mut self, letter: &'static str) {
        let held = std::mem::replace(&mut self.control, true);
        self.typed(&Key::Character(letter));
        self.control = held;
    }

    /// [`App::typed`] for a field or a free text annotation, whose caret the core places.
    fn typed_into_value(&mut self, key: &Key<&str>) -> bool {
        let Some(typing) = self.typing else {
            return false;
        };
        let Some((current, aim)) = self.aimed(typing) else {
            // The field or the annotation went away — a page turned under the pointer — so the
            // keyboard goes back.
            self.typing = None;
            self.obscured = None;
            return false;
        };
        // The caret is clamped to the value *this* press starts from, because the last one may
        // have been truncated by §12.7.5.3's `DoNotScroll` — the same reason nothing is buffered.
        let echo = self.echo(typing).map(|(_, echo)| echo);
        let (caret, anchor) = self.ends_in(typing, &current, echo.as_deref());
        let caret = caret_boundary(&current, caret);
        let anchor = caret_boundary(&current, anchor);
        let (low, high) = (caret.min(anchor), caret.max(anchor));
        // **Shift holds the anchor still and moves only the caret**, which is this host's
        // convention and no clause's — the standard states neither a cursor nor a selection inside
        // a value (ADR 0225). Without it a move collapses the selection, which is why every arm
        // below says where *both* ends go.
        let held = |to: usize| if self.shift { (to, anchor) } else { (to, to) };
        let (next, moved, anchored) = match *key {
            // Escape abandons what was typed: XFA 3.3 page 402 names it as the example of a value
            // "not committed", and it is the key every program uses to mean *not that*
            // (`viewer_host::keys`). The field shows what it showed before the typing began, and
            // a file-select control's pathname chooses no file (ADR 2756).
            Key::Named(NamedKey::Escape) => return self.abandon_on_escape(&aim),
            // Table 231 bit 14's password is not to be read, and a clipboard is where it would be.
            Key::Character("c" | "x") if self.control && echo.is_some() => {
                viewer_host::tell!("note: a password field's value is not copied");
                return true;
            }
            // Ctrl + S is the window's: a save takes in what is typed so far (ADR 7935), and the
            // typing goes on.
            Key::Character(text) if self.control && text.eq_ignore_ascii_case("s") => return false,
            // Ctrl + C, X and V, which needed no message at all — see `clipped`.
            Key::Character(text) if self.control => match self.clipped(text, &current, (low, high))
            {
                Some(outcome) => outcome,
                // Every other key with Control held is consumed rather than sent to the page: a
                // field has the keyboard, and a magnification while somebody is typing is the
                // surprise this whole state exists to prevent.
                None => return true,
            },
            // Moving the caret changes nothing about the document, so these send no edit at all
            // and only ask for the frame that redraws the caret. A move that is not extending the
            // selection lands on the *edge* of it rather than one character further, which is what
            // a person means by pressing Left with something selected.
            Key::Named(NamedKey::ArrowLeft) => {
                let (to, anchor) = stepped(&current, (caret, anchor), self.shift, false);
                (None, to, anchor)
            }
            Key::Named(NamedKey::ArrowRight) => {
                let (to, anchor) = stepped(&current, (caret, anchor), self.shift, true);
                (None, to, anchor)
            }
            // A line up or down in what §12.7.5.3's Multiline breaks into lines, at the same place
            // across. There is no line to go to in a value of one, and the key is the field's
            // there too: a page that scrolled under the caret is what nobody asked for.
            Key::Named(arrow @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) => {
                let to = self.a_line_from(typing, caret, arrow == NamedKey::ArrowDown);
                let (to, anchor) = held(to);
                (None, to, anchor)
            }
            Key::Named(NamedKey::Home) => {
                let (to, anchor) = held(0);
                (None, to, anchor)
            }
            Key::Named(NamedKey::End) => {
                let (to, anchor) = held(current.len());
                (None, to, anchor)
            }
            // With something selected, Backspace and Delete take out what is selected and nothing
            // more — the same statement typing a character makes, and the reason both are one
            // splice rather than two behaviours.
            Key::Named(NamedKey::Backspace) => {
                let from = if low < high {
                    low
                } else {
                    before(&current, caret)
                };
                (Some(spliced(&current, from, high, "")), from, from)
            }
            Key::Named(NamedKey::Delete) => {
                let to = if low < high {
                    high
                } else {
                    after(&current, caret)
                };
                (Some(spliced(&current, low, to, "")), low, low)
            }
            // Table 231 bit 13 clear restricts the text "to a single line", so Enter there is no
            // character: it commits what was typed, the way a tab or a press elsewhere does, and
            // the keyboard goes back to the page because the page now shows the field's format,
            // where a caret placed in the value would stand between the wrong characters (ADR 1592).
            Key::Named(NamedKey::Enter)
                if self
                    .typing_at(typing)
                    .is_some_and(|at| self.single_line(at)) =>
            {
                return self.commit_on_enter(aim, &current);
            }
            Key::Named(NamedKey::Enter) => {
                // §12.7.5.3's Multiline decides whether a return is a character or the end of
                // typing, and the core is what knows: a value with a newline in it lays out on two
                // lines only where Table 231 bit 13 is set, and `variable_text::wrap` is where
                // that is read. So the host offers the newline and the field decides what to keep.
                let to = low.saturating_add(1);
                (Some(spliced(&current, low, high, "\n")), to, to)
            }
            Key::Character(text) if !text.is_empty() => {
                let to = low.saturating_add(text.len());
                (Some(spliced(&current, low, high, text)), to, to)
            }
            Key::Named(NamedKey::Space) => {
                let to = low.saturating_add(1);
                (Some(spliced(&current, low, high, " ")), to, to)
            }
            _ => return false,
        };
        if let Some(echo) = echo {
            let edit = (next, moved, anchored);
            return self.typed_into_password(typing, aim, (&current, &echo), low, edit);
        }
        self.typing = Some(Typing {
            caret: moved,
            anchor: anchored,
            ..typing
        });
        // A caret that moved is chrome and not a page: `Query::Caret` answers from state this host
        // holds, so nothing has to be interpreted again and the window only repaints. A keystroke
        // that leaves the value as it was is the same case, and there are two of them — Backspace
        // at the start and Delete at the end — where sending the edit anyway would put an entry in
        // the log, mark the document unsaved and re-interpret the page for a picture that cannot
        // differ.
        let Some(next) = next.filter(|next| *next != current) else {
            self.redraw();
            return true;
        };
        self.send_typed(aim, &next, (moved, anchored));
        true
    }

    /// The offset one line up or down from `caret`, or `caret` where no line is there.
    ///
    /// The two questions a press asks, one line over: `Query::Caret` says where the caret stands
    /// and how tall its line is, and `Query::Offset` what stands a line away from its middle, the
    /// nearest line to a point past the last being that line itself.
    fn a_line_from(&self, typing: Typing, caret: usize, down: bool) -> usize {
        let Some(at) = self.typing_at(typing) else {
            return caret;
        };
        let place = Query::Caret { at, offset: caret };
        let Answer::Caret { from, to } = self.viewer.query(place) else {
            return caret;
        };
        let line = (from.0 - to.0, from.1 - to.1);
        let step = if down { 1.0 } else { -1.0 };
        let point = (
            f32::midpoint(from.0, to.0) + line.0 * step,
            f32::midpoint(from.1, to.1) + line.1 * step,
        );
        match self.viewer.query(Query::Offset { at, point }) {
            Answer::Offset(offset) => offset,
            _ => caret,
        }
    }

    /// Sends the value a key press asked for, and stands the caret in what the field took of it.
    fn send_typed(&mut self, aim: Aim, next: &str, (moved, anchored): (usize, usize)) {
        // Through `dispatch`, not through `Viewer::handle` directly: the events an edit raises
        // are what asks for the next frame, and a host that counted them instead of pumping them
        // would type into a page that never redraws. (It did, for one run.)
        self.dispatch(Command::Edit(match aim {
            Aim::Field(field) => Edit::SetField {
                field,
                value: Entered::Text(next.to_owned()),
            },
            Aim::FreeText(annotation) => Edit::SetFreeText {
                annotation,
                text: next.to_owned(),
            },
        }));
        // And the field decides how much of that it took, so where the caret ended up is read
        // back rather than assumed. A full field leaves out the end of what was entered and keeps
        // what stood after it (ADR 10052), so the caret stands before that same text.
        if let Some(typing) = self.typing
            && let Some((taken, _)) = self.aimed(typing)
        {
            let stands = |offset: usize| {
                let after = next.get(offset..).unwrap_or_default();
                let offset = taken.strip_suffix(after).map_or(offset, str::len);
                caret_boundary(&taken, offset)
            };
            self.typing = Some(Typing {
                caret: stands(moved),
                anchor: stands(anchored),
                ..typing
            });
        }
    }
}
