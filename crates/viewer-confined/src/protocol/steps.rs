//! What *Undo* would take back and *Redo* do again, as `viewer_core::Viewer::undo_and_redo` answers it
//! (ADR 11283).
//!
//! **Bounded on both sides.** `viewer-core` cuts every text to one character past
//! [`MOST_CHARACTERS`], names two pages at most, and takes out no taking out. This side holds the worker to
//! all three: a longer text, a third page or a taking out inside another is a message refused, so that
//! what a window draws in a line of its list is no larger than its own viewer would have made it.

use viewer_core::{
    Deed, DocumentId, MOST_CHARACTERS, ManyDone, Moment, PageName, PagesDone, Step, Thing,
};

use crate::Steps;

use super::edit::{markup_code, markup_of, state_code, state_of};
use super::error::ProtocolError;
use super::wire::{Reader, Writer};

/// The most pages one thing done names: the first and the last of those it is on.
const MOST_PAGES: usize = 2;

/// The discriminants of [`Deed`].
mod deed_kind {
    pub(super) const FILLED: u8 = 0;
    pub(super) const SECRET: u8 = 1;
    pub(super) const TICKED: u8 = 2;
    pub(super) const PICKED: u8 = 3;
    pub(super) const FILE_CHOSEN: u8 = 4;
    pub(super) const GIVEN_UP: u8 = 5;
    pub(super) const MARKED: u8 = 6;
    pub(super) const TEXT_BOX: u8 = 7;
    pub(super) const TEXT_BOX_TEXT: u8 = 8;
    pub(super) const NOTE: u8 = 9;
    pub(super) const NOTE_TEXT: u8 = 10;
    pub(super) const REPLY: u8 = 11;
    pub(super) const STATE: u8 = 12;
    pub(super) const DELETED: u8 = 13;
    pub(super) const MOVED: u8 = 14;
    pub(super) const RESIZED: u8 = 15;
    pub(super) const ATTACHED: u8 = 16;
    pub(super) const DETACHED: u8 = 17;
    pub(super) const IMPORTED: u8 = 18;
    pub(super) const BY_THE_DOCUMENT: u8 = 19;
    pub(super) const TAKEN_OUT: u8 = 20;
    pub(super) const SAVED: u8 = 21;
    pub(super) const INFORMATION: u8 = 22;
    pub(super) const METADATA_TAKEN_OUT: u8 = 23;
    pub(super) const COMMENTS: u8 = 24;
    pub(super) const MARKED_OUT: u8 = 25;
    pub(super) const MARKS_DISCARDED: u8 = 26;
    pub(super) const PAGES: u8 = 27;
}

/// Writes which document is asked about.
pub(crate) fn encode_steps_of(document: DocumentId) -> Vec<u8> {
    let mut writer = Writer::of_a_few_bytes();
    writer.document(document);
    writer.finish()
}

/// [`encode_steps_of`] read back.
pub(crate) fn decode_steps_of(bytes: &[u8]) -> Result<DocumentId, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let document = reader.document("a document")?;
    reader.end("a question of what an undo would do")?;
    Ok(document)
}

/// Writes what an undo takes back and what a redo does again.
pub(crate) fn encode_steps(undo: Option<&Step>, redo: Option<&Step>) -> Vec<u8> {
    let mut writer = Writer::new();
    encode_step(&mut writer, undo);
    encode_step(&mut writer, redo);
    writer.finish()
}

/// [`encode_steps`] read back.
pub(crate) fn decode_steps(bytes: &[u8]) -> Result<Steps, ProtocolError> {
    let mut reader = Reader::new(bytes);
    let undo = decode_step(&mut reader)?;
    let redo = decode_step(&mut reader)?;
    reader.end("what an undo would do")?;
    Ok(Steps { undo, redo })
}

/// Writes whether there is a step, and the step.
pub(super) fn encode_step(writer: &mut Writer, step: Option<&Step>) {
    writer.bool(step.is_some());
    let Some(Step { deed, pages }) = step else {
        return;
    };
    encode_deed(writer, deed);
    writer.usize(pages.len());
    for PageName { index, label } in pages {
        writer.usize(*index).option_str(label.as_deref());
    }
}

/// [`encode_step`] read back.
pub(super) fn decode_step(reader: &mut Reader<'_>) -> Result<Option<Step>, ProtocolError> {
    if !reader.bool("whether there is a thing done")? {
        return Ok(None);
    }
    let deed = decode_deed(reader, true)?;
    let pages = reader.list_of_at_most("the pages of a thing done", MOST_PAGES, |reader| {
        let index = reader.usize("a page index")?;
        let label = if reader.bool("whether a page has a label")? {
            Some(text(reader, "a page's label")?)
        } else {
            None
        };
        Ok(PageName { index, label })
    })?;
    Ok(Some(Step { deed, pages }))
}

/// A text no longer than [`viewer_core::Deed`] carries.
fn text(reader: &mut Reader<'_>, what: &'static str) -> Result<String, ProtocolError> {
    let most = MOST_CHARACTERS.saturating_add(1);
    let text = reader.string(what)?;
    let claimed = text.chars().count();
    if claimed > most {
        return Err(ProtocolError::Impossible {
            what,
            claimed,
            most,
        });
    }
    Ok(text)
}

/// Writes one deed.
fn encode_deed(writer: &mut Writer, deed: &Deed) {
    use deed_kind as k;
    match deed {
        Deed::Filled { field, from, to } => {
            writer.u8(k::FILLED).str(field).str(from).str(to);
        }
        Deed::Secret { field } => {
            writer.u8(k::SECRET).str(field);
        }
        Deed::Ticked { field, on } => {
            writer.u8(k::TICKED).str(field).bool(*on);
        }
        Deed::Picked { field } => {
            writer.u8(k::PICKED).str(field);
        }
        Deed::FileChosen { field, file } => {
            writer.u8(k::FILE_CHOSEN).str(field).str(file);
        }
        Deed::GivenUp { field } => {
            writer.u8(k::GIVEN_UP).str(field);
        }
        Deed::Marked { markup, words } => {
            writer.u8(k::MARKED).u8(markup_code(*markup)).str(words);
        }
        Deed::TextBox { text } => {
            writer.u8(k::TEXT_BOX).str(text);
        }
        Deed::TextBoxText { text } => {
            writer.u8(k::TEXT_BOX_TEXT).str(text);
        }
        Deed::Note { text } => {
            writer.u8(k::NOTE).str(text);
        }
        Deed::NoteText { text } => {
            writer.u8(k::NOTE_TEXT).str(text);
        }
        Deed::Reply { text } => {
            writer.u8(k::REPLY).str(text);
        }
        Deed::State(state) => {
            writer.u8(k::STATE).u8(state_code(*state));
        }
        Deed::Deleted(thing) => encode_thing(writer.u8(k::DELETED), *thing),
        Deed::MarkedOut { words, count } => {
            writer.u8(k::MARKED_OUT).str(words).usize(*count);
        }
        Deed::MarksDiscarded { count } => {
            writer.u8(k::MARKS_DISCARDED).usize(*count);
        }
        Deed::Pages { count, done } => {
            writer.u8(k::PAGES).usize(*count).u8(match done {
                PagesDone::Deleted => 0,
                PagesDone::Turned => 1,
                PagesDone::Duplicated => 2,
                PagesDone::Moved => 3,
            });
        }
        Deed::Comments { count, done } => {
            writer.u8(k::COMMENTS).usize(*count);
            match done {
                ManyDone::Coloured => writer.u8(0),
                ManyDone::State(state) => writer.u8(1).u8(state_code(*state)),
                ManyDone::Deleted => writer.u8(2),
            };
        }
        Deed::Moved(thing) => encode_thing(writer.u8(k::MOVED), *thing),
        Deed::Resized(thing) => encode_thing(writer.u8(k::RESIZED), *thing),
        Deed::Attached { file } => {
            writer.u8(k::ATTACHED).str(file);
        }
        Deed::Information { key, value, stated } => {
            writer
                .u8(k::INFORMATION)
                .str(key)
                .option_str(value.as_deref())
                .bool(*stated);
        }
        Deed::MetadataTakenOut { name } => {
            writer.u8(k::METADATA_TAKEN_OUT).str(name);
        }
        Deed::Detached { file } => {
            writer.u8(k::DETACHED).str(file);
        }
        Deed::Imported => {
            writer.u8(k::IMPORTED);
        }
        Deed::ByTheDocument => {
            writer.u8(k::BY_THE_DOCUMENT);
        }
        Deed::TakenOut { deed, at } => {
            writer.u8(k::TAKEN_OUT).u32(at.edits).u32(at.acts);
            encode_deed(writer, deed);
        }
        Deed::Saved => {
            writer.u8(k::SAVED);
        }
    }
}

/// [`encode_deed`] read back. A taking out is one only at the `outermost`, for what it took out is a
/// change and never another taking out ([`viewer_core::HeldBy::NoChange`]).
fn decode_deed(reader: &mut Reader<'_>, outermost: bool) -> Result<Deed, ProtocolError> {
    use deed_kind as k;
    let what = "a thing done";
    let field = "a field's name";
    let file = "a file's name";
    let words = "the words of a thing done";
    Ok(match reader.u8(what)? {
        k::FILLED => Deed::Filled {
            field: text(reader, field)?,
            from: text(reader, words)?,
            to: text(reader, words)?,
        },
        k::SECRET => Deed::Secret {
            field: text(reader, field)?,
        },
        k::TICKED => Deed::Ticked {
            field: text(reader, field)?,
            on: reader.bool("whether a box is ticked")?,
        },
        k::PICKED => Deed::Picked {
            field: text(reader, field)?,
        },
        k::FILE_CHOSEN => Deed::FileChosen {
            field: text(reader, field)?,
            file: text(reader, file)?,
        },
        k::GIVEN_UP => Deed::GivenUp {
            field: text(reader, field)?,
        },
        k::MARKED => Deed::Marked {
            markup: markup_of(reader)?,
            words: text(reader, words)?,
        },
        k::TEXT_BOX => Deed::TextBox {
            text: text(reader, words)?,
        },
        k::TEXT_BOX_TEXT => Deed::TextBoxText {
            text: text(reader, words)?,
        },
        k::NOTE => Deed::Note {
            text: text(reader, words)?,
        },
        k::NOTE_TEXT => Deed::NoteText {
            text: text(reader, words)?,
        },
        k::REPLY => Deed::Reply {
            text: text(reader, words)?,
        },
        k::STATE => Deed::State(state_of(reader)?),
        k::DELETED => Deed::Deleted(decode_thing(reader)?),
        k::PAGES => Deed::Pages {
            count: reader.usize("how many pages something was done to")?,
            done: decode_pages_done(reader)?,
        },
        k::COMMENTS => Deed::Comments {
            count: reader.usize("how many comments something was done to")?,
            done: decode_many(reader)?,
        },
        k::MARKED_OUT => Deed::MarkedOut {
            words: text(reader, words)?,
            count: reader.usize("how many places were marked")?,
        },
        k::MARKS_DISCARDED => Deed::MarksDiscarded {
            count: reader.usize("how many marks were taken back")?,
        },
        k::MOVED => Deed::Moved(decode_thing(reader)?),
        k::RESIZED => Deed::Resized(decode_thing(reader)?),
        k::ATTACHED => Deed::Attached {
            file: text(reader, file)?,
        },
        k::INFORMATION => Deed::Information {
            key: reader.string("an entry of the document's information")?,
            value: reader.option_string("what that entry says")?,
            stated: reader.bool("whether the file says something there")?,
        },
        k::METADATA_TAKEN_OUT => Deed::MetadataTakenOut {
            name: reader.string("a property's name")?,
        },
        k::DETACHED => Deed::Detached {
            file: text(reader, file)?,
        },
        k::IMPORTED => Deed::Imported,
        k::BY_THE_DOCUMENT => Deed::ByTheDocument,
        k::TAKEN_OUT if outermost => {
            let at = Moment {
                edits: reader.u32("a moment's edits")?,
                acts: reader.u32("a moment's acts")?,
            };
            Deed::TakenOut {
                deed: Box::new(decode_deed(reader, false)?),
                at,
            }
        }
        k::SAVED => Deed::Saved,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// What was done to pages.
fn decode_pages_done(reader: &mut Reader<'_>) -> Result<PagesDone, ProtocolError> {
    let what = "what was done to pages";
    Ok(match reader.u8(what)? {
        0 => PagesDone::Deleted,
        1 => PagesDone::Turned,
        2 => PagesDone::Duplicated,
        3 => PagesDone::Moved,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// What was done to several comments at once.
fn decode_many(reader: &mut Reader<'_>) -> Result<ManyDone, ProtocolError> {
    let what = "what was done to several comments";
    Ok(match reader.u8(what)? {
        0 => ManyDone::Coloured,
        1 => ManyDone::State(state_of(reader)?),
        2 => ManyDone::Deleted,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// Writes what a thing on a page is: one byte, and the mark's where it is one over words.
pub(super) fn encode_thing(writer: &mut Writer, thing: Thing) {
    match thing {
        Thing::Note => writer.u8(0),
        Thing::TextBox => writer.u8(1),
        Thing::Marked(markup) => writer.u8(2).u8(markup_code(markup)),
        Thing::Drawing => writer.u8(3),
        Thing::Stamp => writer.u8(4),
        Thing::File => writer.u8(5),
        Thing::Link => writer.u8(6),
        Thing::Other => writer.u8(7),
        Thing::Redaction => writer.u8(8),
    };
}

/// [`encode_thing`] read back.
pub(super) fn decode_thing(reader: &mut Reader<'_>) -> Result<Thing, ProtocolError> {
    let what = "a thing on a page";
    Ok(match reader.u8(what)? {
        0 => Thing::Note,
        1 => Thing::TextBox,
        2 => Thing::Marked(markup_of(reader)?),
        3 => Thing::Drawing,
        4 => Thing::Stamp,
        5 => Thing::File,
        6 => Thing::Link,
        7 => Thing::Other,
        8 => Thing::Redaction,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

#[cfg(test)]
mod tests {
    use pdf_model::view::{CommentState, Markup};
    use viewer_core::{Deed, MOST_CHARACTERS, Moment, PageName, Step, Thing};

    use super::super::error::ProtocolError;
    use super::{decode_steps, decode_steps_of, deed_kind, encode_steps, encode_steps_of};

    /// `step` through the wire, as what an undo takes back.
    fn crossed(step: Option<&Step>) -> Result<Option<Step>, ProtocolError> {
        decode_steps(&encode_steps(step, None)).map(|steps| {
            assert_eq!(steps.redo, None);
            steps.undo
        })
    }

    fn on_no_page(deed: Deed) -> Step {
        Step {
            deed,
            pages: Vec::new(),
        }
    }

    /// Every kind of [`Deed`], in the order of its discriminants.
    fn every_deed() -> Vec<Deed> {
        let said = |text: &str| text.to_owned();
        vec![
            Deed::Filled {
                field: said("Name"),
                from: said("a"),
                to: said("ä"),
            },
            Deed::Secret { field: said("PIN") },
            Deed::Ticked {
                field: said("Yes"),
                on: true,
            },
            Deed::Picked { field: said("One") },
            Deed::FileChosen {
                field: said("File"),
                file: said("a.pdf"),
            },
            Deed::GivenUp { field: said("Two") },
            Deed::Marked {
                markup: Markup::Squiggly,
                words: said("these words"),
            },
            Deed::TextBox { text: said("box") },
            Deed::TextBoxText { text: said("") },
            Deed::Note { text: said("note") },
            Deed::NoteText { text: said("new") },
            Deed::Reply { text: said("yes") },
            Deed::State(CommentState::Rejected),
            Deed::Deleted(Thing::Marked(Markup::StrikeOut)),
            Deed::MarkedOut {
                words: said("Miller"),
                count: 23,
            },
            Deed::MarksDiscarded { count: 3 },
            Deed::Pages {
                count: 4,
                done: viewer_core::PagesDone::Moved,
            },
            Deed::Comments {
                count: 2,
                done: viewer_core::ManyDone::State(CommentState::Completed),
            },
            Deed::Moved(Thing::Stamp),
            Deed::Resized(Thing::Redaction),
            Deed::Attached { file: said("b") },
            Deed::Detached { file: said("c") },
            Deed::Information {
                key: "Title".to_owned(),
                value: Some("a".to_owned()),
                stated: true,
            },
            Deed::MetadataTakenOut {
                name: "b".to_owned(),
            },
            Deed::Imported,
            Deed::ByTheDocument,
            Deed::TakenOut {
                deed: Box::new(Deed::Deleted(Thing::Note)),
                at: Moment { edits: 3, acts: 1 },
            },
            Deed::Saved,
        ]
    }

    #[test]
    fn every_thing_done_crosses_as_it_was() {
        let every = every_deed();
        assert_eq!(every.len(), usize::from(deed_kind::PAGES) + 1);
        for deed in every {
            let step = Step {
                deed,
                pages: vec![
                    PageName {
                        index: 0,
                        label: None,
                    },
                    PageName {
                        index: 6,
                        label: Some("vii".to_owned()),
                    },
                ],
            };
            assert_eq!(crossed(Some(&step)).unwrap(), Some(step));
        }
        assert_eq!(crossed(None).unwrap(), None);
        let document = viewer_core::DocumentId(7);
        assert_eq!(decode_steps_of(&encode_steps_of(document)), Ok(document));
    }

    #[test]
    fn a_text_or_a_list_of_pages_longer_than_the_viewer_makes_is_refused() {
        let long = |characters: usize| {
            on_no_page(Deed::Note {
                text: "ä".repeat(characters),
            })
        };
        assert!(crossed(Some(&long(MOST_CHARACTERS + 1))).is_ok());
        assert!(matches!(
            crossed(Some(&long(MOST_CHARACTERS + 2))),
            Err(ProtocolError::Impossible { .. })
        ));
        let mut paged = on_no_page(Deed::Saved);
        paged.pages = (0..3)
            .map(|index| PageName { index, label: None })
            .collect();
        assert!(matches!(
            crossed(Some(&paged)),
            Err(ProtocolError::Impossible { .. })
        ));
        paged.pages = vec![PageName {
            index: 0,
            label: Some("x".repeat(MOST_CHARACTERS + 2)),
        }];
        assert!(matches!(
            crossed(Some(&paged)),
            Err(ProtocolError::Impossible { .. })
        ));
    }

    #[test]
    fn a_taking_out_inside_another_is_refused() {
        let out = |deed: Deed| Deed::TakenOut {
            deed: Box::new(deed),
            at: Moment::default(),
        };
        assert!(crossed(Some(&on_no_page(out(Deed::Imported)))).is_ok());
        assert!(matches!(
            crossed(Some(&on_no_page(out(out(Deed::Imported))))),
            Err(ProtocolError::Unrecognised { .. })
        ));
    }
}
