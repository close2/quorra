//! §12.7.4.3's text fields typed into from the keyboard, and §12.9's points put down, across the
//! confinement.
//!
//! The smallest form a person can fill without a pointer: Tab walks §12.5.1's order, a text field
//! the walk lands on takes characters, Backspace takes the last one back, Enter in a single-line
//! field commits, and Control and S writes §7.5.6's update beside the file. Every value is the
//! worker's — the host reads it back through `Query::Fields` before each keystroke and sends the
//! whole of it, the way the flagship does (ADR 0197) — so a character Table 199's `/K` refuses is
//! one this window never shows, and a refusal at the commit arrives as the worker's sentence.
//!
//! The scope ADR 0713 drew for this window had no form controls in it; ADR 1592 adds this much,
//! because a commit the confined worker holds the scripts for is a commit this boundary has to be
//! able to carry, and a window that cannot type cannot show it.
//!
//! And §12.9's measuring, which `m` turns on as in the other three windows: a press is a point, and
//! what the worker makes of the path — §12.10's position among it (ADR 1593) — is printed.

use std::time::Instant;

use viewer_confined::{ConfinedError, Reply};
use viewer_core::{Command, Edit, Entered, FocusMove, FormField, Query};
use viewer_host::form::{ControlKind, control_kind};
use viewer_host::trace::Topic;
use winit::keyboard::{Key, NamedKey};

use crate::Host;
use crate::arguments::brief;
use crate::exchange::{Answer, Held, commanded};

/// What a keystroke does to a field's value, applied on the errand's thread to the value read there.
enum Keystroke {
    /// Backspace: the last character taken back.
    Backspace,
    /// A character, or Space's.
    Append(String),
}

impl Keystroke {
    /// The value after this keystroke.
    fn applied_to(&self, current: &str) -> String {
        match self {
            Self::Backspace => {
                let mut shorter = current.to_owned();
                shorter.pop();
                shorter
            }
            Self::Append(text) => format!("{current}{text}"),
        }
    }
}

/// What a key did while this window was asked about a field.
pub(crate) enum Typed {
    /// The key was a field's, and nothing else is to see it.
    Taken,
    /// The key is the page's.
    Passed,
}

impl Host {
    /// One key, offered to the field first. Answers whether the page may still have it.
    ///
    /// Tab is always the walk's, whatever has the keyboard; the rest are a field's only while one
    /// is being typed into, which is what keeps `q` a character there and a quit on the page.
    pub(crate) fn field_key(&mut self, key: &Key<&str>) -> Typed {
        if self.astray && self.stopped.is_none() {
            // A letter is said and does nothing until a press, Escape, or a key that types nothing shows
            // that the person has seen where the keyboard is (ADR 10318). Escape is spent on that: it
            // was meant for the field, and the page's own ends the worker.
            match key {
                Key::Character(_) if !self.modifiers.control_key() => {
                    say_it_went();
                    return Typed::Taken;
                }
                Key::Named(NamedKey::Space | NamedKey::Enter | NamedKey::Backspace) => {
                    say_it_went();
                    return Typed::Taken;
                }
                Key::Named(NamedKey::Escape) => {
                    self.astray = false;
                    viewer_host::say!("note: the keyboard is back on the page");
                    return Typed::Taken;
                }
                Key::Named(NamedKey::Shift | NamedKey::Control | NamedKey::Alt) => {}
                _ => self.astray = false,
            }
        }
        if let Key::Named(NamedKey::Tab) = key {
            let direction = if self.modifiers.shift_key() {
                FocusMove::Previous
            } else {
                FocusMove::Next
            };
            self.settling = true;
            self.dispatch(Command::Focused(direction));
            // A move still out with the worker has moved nothing yet, so the question of where
            // the keyboard is waits behind it (ADR 1827).
            if self.must_hold() {
                self.hold(Held::Focus);
            } else {
                self.ask_the_focus();
            }
            return Typed::Taken;
        }
        // Control and S is the save, from the page or from a field.
        if self.modifiers.control_key() && matches!(key, Key::Character("s" | "S")) {
            self.ask_to_save();
            return Typed::Taken;
        }
        let Some(field) = self.typing.clone() else {
            return Typed::Passed;
        };
        if self.modifiers.control_key() {
            // Every other chord is consumed while a field has the keyboard: a zoom under somebody
            // typing is the surprise this state exists to prevent.
            return Typed::Taken;
        }
        let keystroke = match key {
            // Escape abandons what was typed, XFA 3.3 page 402's example of a value "not
            // committed", and gives the keyboard back to the page; the page's own Escape is the
            // abort, and a person leaving a field has not asked to end the worker (ADR 2756).
            Key::Named(NamedKey::Escape) => {
                self.typing = None;
                self.dispatch(Command::CancelField { field });
                viewer_host::say!(
                    "note: the typing is abandoned and the keyboard is back on the page"
                );
                return Typed::Taken;
            }
            // Table 231 bit 13 clear restricts the text "to a single line", so Enter is no
            // character and commits what was typed (ADR 1592).
            Key::Named(NamedKey::Enter) => {
                self.typing = None;
                self.dispatch(Command::CommitField {
                    field,
                    by: viewer_core::Committing::Enter,
                });
                viewer_host::say!("note: the keyboard is back on the page");
                return Typed::Taken;
            }
            Key::Named(NamedKey::Backspace) => Keystroke::Backspace,
            Key::Named(NamedKey::Space) => Keystroke::Append(" ".to_owned()),
            Key::Character(text) if !text.is_empty() => Keystroke::Append((*text).to_owned()),
            _ => return Typed::Taken,
        };
        self.type_into(field, keystroke);
        Typed::Taken
    }

    /// Reads the field's value from the worker and sends it whole with the keystroke applied, on
    /// the errand's thread (`exchange`): the read and the send are one errand, so no other command
    /// comes between the value read and the value written.
    fn type_into(&mut self, field: pdf_model::view::QualifiedName, keystroke: Keystroke) {
        if self.confined.is_none() {
            return;
        }
        let (trace, sent, goes_on) = (self.trace, Instant::now(), self.typing_goes_on);
        self.sent = Some(sent);
        self.changing = true;
        self.start(move |confined| {
            let shown = match confined.query(Query::Fields) {
                Ok(Reply::Fields(fields)) => fields
                    .into_iter()
                    .find(|shown| shown.name.qualified == field),
                Ok(_) => None,
                // A field that could not be read is not an empty one: the keystroke would be sent
                // as its whole value, and be made again in the next worker as that.
                Err(problem) => return Answer::Unread(problem),
            };
            // Nor is one that no page on the screen shows, whose value is not among the answers; and one
            // the focus has left was committed as it left, so nothing would commit what is typed on.
            let Some(shown) = shown else {
                return Answer::Gone;
            };
            if !goes_on {
                match confined.query(Query::Focus) {
                    Ok(Reply::Focus { object, .. })
                        if shown.widgets.iter().any(|one| one.annotation == object) => {}
                    Ok(_) => return Answer::Gone,
                    Err(problem) => return Answer::Unread(problem),
                }
            }
            let current = shown.value.map_or_else(String::new, |value| value.text);
            let next = keystroke.applied_to(&current);
            if next == current {
                return Answer::Unchanged;
            }
            let edit = Edit::SetField {
                field,
                value: Entered::Text(next),
            };
            let command = Command::Edit(edit);
            trace.say(Topic::Events, format_args!("-> {}", brief(&command)));
            Answer::Sent {
                commanded: commanded(confined, &command, sent),
                command,
                said: None,
            }
        });
    }

    /// The field that had the keyboard is off the screen, or the focus has left it: a page turned by the
    /// wheel, a script, an action that hid it. The key that met this typed nothing, and the letters
    /// behind it are kept from the page (ADR 10318).
    pub(crate) fn typing_has_gone(&mut self) {
        self.typing = None;
        self.astray = true;
        say_it_went();
    }

    /// Asks which field the keyboard is in after a Tab, on the errand's thread (`exchange`);
    /// [`Self::focused`] takes the answer in.
    pub(crate) fn ask_the_focus(&mut self) {
        if self.confined.is_none() {
            return;
        }
        self.asking_focus = true;
        self.start(|confined| {
            let focus = confined.query(Query::Focus);
            let fields = match &focus {
                Ok(Reply::Focus { .. }) => match confined.query(Query::Fields) {
                    Ok(Reply::Fields(fields)) => Some(fields),
                    _ => None,
                },
                _ => None,
            };
            Answer::Focus { focus, fields }
        });
    }

    /// Takes in which field the keyboard is in, and says so where it is one to type into.
    pub(crate) fn focused(
        &mut self,
        focus: Result<Reply, ConfinedError>,
        fields: Option<Vec<FormField>>,
    ) {
        self.typing = self.focused_text_field(focus, fields);
        self.settling = false;
        self.typing_goes_on = false;
        if let Some(field) = &self.typing {
            viewer_host::say!(
                "note: typing into the field {}",
                pdf_model::quoting::quoted(field)
            );
        }
    }

    /// The qualified name of the single-line text field, or editable combo box, §12.5.1's focus is
    /// on, where it is one a person may type into.
    ///
    /// A multiline field, a password field — whose value answers as bullets, so a keystroke read
    /// back would append to the bullets (ADR 0247) — a file-select control and a read-only field
    /// are not typed into here, and a note says which.
    fn focused_text_field(
        &mut self,
        focus: Result<Reply, ConfinedError>,
        fields: Option<Vec<FormField>>,
    ) -> Option<pdf_model::view::QualifiedName> {
        let object = match focus {
            Ok(Reply::Focus { object, .. }) => object,
            // `Reply::None`: nothing is focused. `Confined::query` refuses any other answer to
            // this question, by name (review 2385's W09).
            Ok(_) => return None,
            Err(problem) => {
                self.died(&problem);
                return None;
            }
        };
        let field = fields?.into_iter().find(|field| {
            field
                .widgets
                .iter()
                .any(|widget| widget.annotation == object)
        })?;
        // An editable combo box's text box takes characters until the commit exactly as an entry
        // does — Table 233 bit 19's "editable text box" (ADR 1617 section 5) — so it is typed
        // into here too; a combo box without the bit is a choice of rows, which this window does
        // not offer.
        let single_line = matches!(
            control_kind(&field.control),
            ControlKind::Entry {
                multiline: false,
                password: false,
                file_select: false,
                ..
            } | ControlKind::Combo { editable: true, .. }
        );
        if !single_line || field.read_only {
            viewer_host::say!(
                "note: {} is not a single-line text field this window types into",
                field.name.shown()
            );
            return None;
        }
        Some(field.name.qualified)
    }

    /// A press on the page while measuring is on: one more point, and the path measured on the
    /// errand's thread (`exchange`).
    pub(crate) fn measure_at(&mut self) {
        if !self.measuring.point(self.cursor) {
            return;
        }
        let points = self.measuring.points().to_vec();
        self.start(move |confined| Answer::Measured {
            points: points.len(),
            reply: confined.query(Query::Measure(&points)),
        });
    }

    /// The sentence the other windows say about a measured path, printed.
    pub(crate) fn measured(points: usize, reply: Result<Reply, ConfinedError>) {
        let (traced, located) = match reply {
            Ok(Reply::Measured { traced, located }) => (Some(*traced), located),
            _ => (None, None),
        };
        viewer_host::say!(
            "note: {}",
            viewer_host::measuring::said(points, traced.as_ref(), located.as_ref())
        );
    }

    /// Where saves go, answered: kept, and the save that asked is made (ADR 11288).
    pub(crate) fn where_to_save_answered(&mut self, into: bool) {
        self.save_goes(viewer_host::keeping::answered(into));
        self.ask_to_save();
    }

    /// Reads the settings page one did not need, where nothing has yet: page one is up, or a save or
    /// their own card came before it.
    pub(crate) fn read_the_rest_of_the_settings(&mut self) {
        let (news, said) = self.keeper.the_rest();
        for value in &news {
            self.setting_holds(value);
        }
        for said in said {
            viewer_host::say!("note: {said}");
        }
    }

    /// Sends the reader's save to the worker.
    pub(crate) fn ask_to_save(&mut self) {
        if self.stopped.is_some() {
            return;
        }
        self.read_the_rest_of_the_settings();
        let to = self.reader.look.save;
        if viewer_host::keeping::asks_where(to, self.edits.unsaved(), self.file.handed()) {
            self.put_the_question(
                crate::asking::Asked::WhereToSave,
                &viewer_host::keeping::question(),
            );
            return;
        }
        self.dispatch(Command::Save);
    }

    /// Writes §7.5.6's update beside the file with the flagship's writer (ADR 4031), and answers
    /// the sentence to say — **on the worker's word for nothing** (review 2385's W01, ADR 4039):
    /// a save the reader did not ask for never arrives (ADR 10442), and one they did is written only
    /// where the bytes begin with the document's own, which `viewer_host::saving::saved_update` checks.
    ///
    /// Where the bytes are on disk the worker is told so, which is what takes its unsaved mark off
    /// (`Command::Written`, ADR 8415); a write refused leaves the mark on.
    pub(crate) fn write_saved(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        bytes: &[u8],
    ) -> String {
        self.write_the_save(save, |file, handed| {
            viewer_host::saving::saved_update(file.path(), handed, bytes).map(|said| (said, None))
        })
    }

    /// [`Self::write_saved`], for a document this window opened on disk: the worker sent what the
    /// update appends and nothing of the document, and the file the worker was handed is copied
    /// here under it, by `viewer_host::saving::save_update`, into the file itself or beside it (ADRs
    /// 10158, 11289).
    pub(crate) fn write_appended(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        update: &viewer_core::Appended,
    ) -> String {
        let to = self.reader.look.save;
        self.write_the_save(save, |file, handed| {
            viewer_host::saving::save_update(file.path(), handed, update, to, file.stands())
                .map(|landed| (landed.sentence(), landed.stands))
        })
    }

    /// The whole copy the person accepted, written beside the document by
    /// [`viewer_host::saving::fresh_copy`] and never over it (ADR 10331).
    pub(crate) fn write_fresh_copy(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        bytes: &[u8],
    ) -> String {
        let said = viewer_host::saving::fresh_copy(self.file.path(), bytes);
        self.put_down(save, said)
    }

    /// The save the reader asked for, written by `write` from the document's file and the bytes the
    /// worker was handed.
    fn write_the_save(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        write: impl FnOnce(
            &viewer_host::open_file::OpenFile,
            &pdf_syntax::FileBytes,
        ) -> Result<(String, Option<viewer_host::saving::AsSaved>), String>,
    ) -> String {
        let Some(handed) = self.file.handed() else {
            return "note: the confined viewer sent a saved document before it was handed one, and \
                    nothing was written"
                .to_owned();
        };
        let said = write(&self.file, handed).map(|(said, stands)| {
            if stands.is_some() {
                self.file.saved_into(stands);
            }
            said
        });
        self.put_down(save, said)
    }

    /// What a write said, and the worker told where the bytes are on disk.
    fn put_down(
        &mut self,
        (document, save): (viewer_core::DocumentId, viewer_core::SaveNumber),
        said: Result<String, String>,
    ) -> String {
        match said {
            Ok(said) => {
                self.kept.saved(save);
                self.dispatch(Command::Written { document, save });
                said
            }
            Err(refusal) => format!("note: {refusal}"),
        }
    }
}

/// What is said of a key typed for a field that has gone.
fn say_it_went() {
    viewer_host::say!(
        "note: {} (Escape or a click gives the page its keys back)",
        viewer_host::in_order::NOT_THERE_ANY_MORE
    );
}
