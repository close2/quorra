//! An edit and the operation a restriction names, as the command that carries them writes them.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_model::restriction::Operation;
use pdf_model::view::{CommentState, Entered, MarkFill, Markup};
use pdf_syntax::ObjectId;
use viewer_core::{AttachHome, CommentDeed, Edit, MOST_PLACES_AT_ONCE, Marking, Place};

mod pages;

use super::error::ProtocolError;
use super::wire::{Reader, Writer};

/// [`Edit::Turn`]'s tag, the one past the annotations' last.
const TURN: u8 = 14;

/// [`Edit::Comments`]'s tag.
const COMMENTS: u8 = 17;

/// [`Edit::Redact`]'s tag.
const REDACT: u8 = 18;

/// [`Edit::DiscardRedactions`]'s tag.
const DISCARD_REDACTIONS: u8 = 19;

/// [`Edit::Pages`]'s tag.
const PAGES: u8 = 20;

/// A field's value: cleared, a string, several chosen indices, or a button's widget.
fn encode_entered(writer: &mut Writer, value: &Entered) {
    match value {
        Entered::Cleared => {
            writer.u8(0);
        }
        Entered::Text(text) => {
            writer.u8(1).str(text);
        }
        Entered::Chosen(indices) => {
            writer.u8(2).usize(indices.len());
            for index in indices {
                writer.usize(*index);
            }
        }
        // §12.7.5.2.4's button, named by its widget. ADR 3311.
        Entered::Selected(widget) => {
            writer.u8(3).object(*widget);
        }
    }
}

/// [`encode_entered`]'s value back.
fn decode_entered(reader: &mut Reader<'_>) -> Result<Entered, ProtocolError> {
    let what = "a field value";
    Ok(match reader.u8(what)? {
        0 => Entered::Cleared,
        1 => Entered::Text(reader.string(what)?),
        2 => Entered::Chosen(
            reader.list("a chosen option", |reader| reader.usize("a chosen option"))?,
        ),
        3 => Entered::Selected(reader.object("a selected button")?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of `viewer_core::Edit`, and the count is that enum's: splitting it would lose the compiler naming the edit nobody encoded, as `encode_answer`'s reason says"
)]
pub(super) fn encode_edit(writer: &mut Writer, edit: &Edit) {
    match edit {
        // §12.7.5.4's three shapes: a value is cleared, a string, or several chosen indices,
        // because Table 233 bit 22's list box chooses several. ADR 0248.
        Edit::SetField { field, value } => {
            writer.u8(0);
            super::panels::encode_qualified(writer, field);
            encode_entered(writer, value);
        }
        // §12.7.5.2.3's button turned without a pointer (ADR 10147).
        Edit::Turn {
            widget,
            field,
            value,
            at,
        } => {
            writer.u8(TURN).object(*widget);
            super::panels::encode_qualified(writer, field);
            encode_entered(writer, value);
            writer.bool(at.is_some());
            if let Some((x, y)) = at {
                writer.f32(*x).f32(*y);
            }
        }
        Edit::Markup { kind, colour } => {
            writer
                .u8(1)
                .u8(markup_code(*kind))
                .f32(colour[0])
                .f32(colour[1])
                .f32(colour[2]);
        }
        // §12.5.6.6's free text annotation. ADR 0238.
        Edit::FreeText { from, to, colour } => {
            writer
                .u8(2)
                .point(*from)
                .point(*to)
                .f32(colour[0])
                .f32(colour[1])
                .f32(colour[2]);
        }
        Edit::SetFreeText { annotation, text } => {
            writer.u8(3).object(*annotation).str(text);
        }
        // §7.11.4's file crosses whole. The bytes ship rather than a descriptor: a confined worker
        // has no filesystem to open one through, and `doc/todo/38` records what a descriptor route
        // would need. ADR 0814.
        Edit::Attach {
            bytes,
            name,
            description,
            mime,
            home,
        } => {
            writer
                .u8(4)
                .bytes(bytes.bytes())
                .str(name)
                .option_str(description.as_deref())
                .option_str(mime.as_deref());
            encode_home(writer, *home);
        }
        Edit::SetInformation { key, value } => {
            writer.u8(15).str(key).option_str(value.as_deref());
        }
        Edit::TakeOutMetadata { name } => {
            writer.u8(16).str(&name.namespace).str(&name.local);
        }
        Edit::Detach { name } => {
            writer.u8(5).str(name);
        }
        // §12.7.5.3's file-select control: the pathname the field draws and the contents
        // §12.7.6.2 submits. The bytes ship whole for `Edit::Attach`'s reason one arm up — a
        // confined worker has no filesystem to open a path through, and the person who chose the
        // file is outside the confinement. ADR 1216.
        Edit::ChooseFile {
            field,
            pathname,
            bytes,
            mime,
        } => {
            writer.u8(6);
            super::panels::encode_qualified(writer, field);
            writer
                .str(pathname)
                .bytes(bytes.bytes())
                .option_str(mime.as_deref());
        }
        // §12.5.6.4's note, retyped in its window (ADR 1726).
        Edit::SetNoteText { annotation, text } => {
            writer.u8(7).object(*annotation).str(text);
        }
        // §12.5.6.4's note, Table 172's reply and §12.5.6.3's state (ADR 8069).
        Edit::Note { at, text } => {
            writer.u8(8).point(*at).str(text);
        }
        Edit::Reply { to, text } => {
            writer.u8(9).object(*to).str(text);
        }
        Edit::State { to, state } => {
            writer.u8(10).object(*to).u8(state_code(*state));
        }
        // An annotation deleted and moved (ADRs 8125, 8126).
        Edit::Delete { annotation } => {
            writer.u8(11).object(*annotation);
        }
        Edit::Move {
            annotation,
            from,
            to,
        } => {
            writer.u8(12).object(*annotation).point(*from).point(*to);
        }
        // One thing done to several comments (ADR 11380).
        Edit::Comments { annotations, deed } => {
            writer.u8(COMMENTS);
            encode_annotations(writer, annotations);
            match deed {
                CommentDeed::Colour([red, green, blue]) => {
                    writer.u8(0).f32(*red).f32(*green).f32(*blue);
                }
                CommentDeed::State(state) => {
                    writer.u8(1).u8(state_code(*state));
                }
                CommentDeed::Delete => {
                    writer.u8(2);
                }
            }
        }
        // Places marked for removal (ADR 11410).
        Edit::Redact { at, fill } => {
            writer.u8(REDACT).u8(match fill {
                MarkFill::Black => 0,
                MarkFill::White => 1,
                MarkFill::Grey => 2,
            });
            encode_marking(writer, at);
        }
        // Something done to pages of the document (ADR 11675).
        Edit::Pages { which, work } => {
            writer.u8(PAGES);
            pages::encode(writer, which, *work);
        }
        Edit::DiscardRedactions => {
            writer.u8(DISCARD_REDACTIONS);
        }
        // An annotation resized (ADR 8166).
        Edit::Resize {
            annotation,
            from,
            to,
        } => {
            writer.u8(13).object(*annotation).point(*from).point(*to);
        }
    }
}

/// Where a page is marked for removal.
fn encode_marking(writer: &mut Writer, at: &Marking) {
    match at {
        Marking::Selected => {
            writer.u8(0);
        }
        Marking::Area { from, to } => {
            writer.u8(1).point(*from).point(*to);
        }
        Marking::Places { words, places } => {
            writer.u8(2).str(words).usize(places.len());
            for Place { page, quads } in places.iter() {
                writer.usize(*page).usize(quads.len());
                for edge in quads.iter().flatten() {
                    writer.f32(*edge);
                }
            }
        }
    }
}

/// [`encode_marking`] read back.
fn decode_marking(reader: &mut Reader<'_>) -> Result<Marking, ProtocolError> {
    let what = "a place marked for removal";
    Ok(match reader.u8(what)? {
        0 => Marking::Selected,
        1 => Marking::Area {
            from: reader.point(what)?,
            to: reader.point(what)?,
        },
        2 => Marking::Places {
            words: reader.string("the words looked for")?,
            places: reader
                .list_of_at_most(what, MOST_PLACES_AT_ONCE, |reader| {
                    Ok(Place {
                        page: reader.usize("a page index")?,
                        quads: reader.list(what, |reader| {
                            let mut quad = [0.0; 8];
                            for edge in &mut quad {
                                *edge = reader.f32(what)?;
                            }
                            Ok(quad)
                        })?,
                    })
                })?
                .into(),
        },
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// One of §7.11.4.1's two homes, by one byte and the page's point where it is one.
fn encode_home(writer: &mut Writer, home: AttachHome) {
    match home {
        AttachHome::Document => {
            writer.u8(0);
        }
        AttachHome::Page { at } => {
            writer.u8(1).point(at);
        }
    }
}

/// The six edits a commenting reader makes to a thread (ADRs 8069, 8125, 8126, 8166), by
/// [`encode_edit`]'s byte.
fn decode_comment(code: u8, reader: &mut Reader<'_>) -> Result<Edit, ProtocolError> {
    Ok(match code {
        8 => Edit::Note {
            at: reader.point("a note's point")?,
            text: reader.string("a note's contents")?,
        },
        9 => Edit::Reply {
            to: reader.object("the annotation a reply answers")?,
            text: reader.string("a reply's contents")?,
        },
        11 => Edit::Delete {
            annotation: reader.object("the annotation deleted")?,
        },
        12 => Edit::Move {
            annotation: reader.object("the annotation moved")?,
            from: reader.point("where a move began")?,
            to: reader.point("where a move ended")?,
        },
        13 => Edit::Resize {
            annotation: reader.object("the annotation resized")?,
            from: reader.point("one corner of a resize")?,
            to: reader.point("the opposite corner of a resize")?,
        },
        _ => Edit::State {
            to: reader.object("the annotation a state is set on")?,
            state: state_of(reader)?,
        },
    })
}

/// One byte for one of §12.5.6.10's four marks over words.
pub(super) fn markup_code(kind: Markup) -> u8 {
    match kind {
        Markup::Highlight => 0,
        Markup::Underline => 1,
        Markup::StrikeOut => 2,
        Markup::Squiggly => 3,
    }
}

/// [`markup_code`] read back, refusing a byte no mark has.
pub(super) fn markup_of(reader: &mut Reader<'_>) -> Result<Markup, ProtocolError> {
    let what = "a markup kind";
    Ok(match reader.u8(what)? {
        0 => Markup::Highlight,
        1 => Markup::Underline,
        2 => Markup::StrikeOut,
        3 => Markup::Squiggly,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// One byte for one of Table 174's seven states.
pub(super) fn state_code(state: CommentState) -> u8 {
    match state {
        CommentState::Marked => 0,
        CommentState::Unmarked => 1,
        CommentState::Accepted => 2,
        CommentState::Rejected => 3,
        CommentState::Cancelled => 4,
        CommentState::Completed => 5,
        CommentState::NothingIndicated => 6,
    }
}

/// [`state_code`] read back, refusing a byte no state has.
pub(super) fn state_of(reader: &mut Reader<'_>) -> Result<CommentState, ProtocolError> {
    let what = "an annotation state";
    Ok(match reader.u8(what)? {
        0 => CommentState::Marked,
        1 => CommentState::Unmarked,
        2 => CommentState::Accepted,
        3 => CommentState::Rejected,
        4 => CommentState::Cancelled,
        5 => CommentState::Completed,
        6 => CommentState::NothingIndicated,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "one arm for each edit the wire carries"
)]
pub(super) fn decode_edit(reader: &mut Reader<'_>) -> Result<Edit, ProtocolError> {
    let what = "an edit";
    Ok(match reader.u8(what)? {
        TURN => Edit::Turn {
            widget: reader.object("a button turned")?,
            field: super::panels::decode_qualified(reader)?,
            value: decode_entered(reader)?,
            at: if reader.bool("whether a mouse turned a button")? {
                Some((
                    reader.f32("where a mouse turned a button")?,
                    reader.f32("where a mouse turned a button")?,
                ))
            } else {
                None
            },
        },
        0 => Edit::SetField {
            field: super::panels::decode_qualified(reader)?,
            value: decode_entered(reader)?,
        },
        1 => Edit::Markup {
            kind: markup_of(reader)?,
            colour: [
                reader.f32("a markup colour")?,
                reader.f32("a markup colour")?,
                reader.f32("a markup colour")?,
            ],
        },
        2 => Edit::FreeText {
            from: reader.point("a free text corner")?,
            to: reader.point("a free text corner")?,
            colour: [
                reader.f32("a free text colour")?,
                reader.f32("a free text colour")?,
                reader.f32("a free text colour")?,
            ],
        },
        3 => Edit::SetFreeText {
            annotation: reader.object("a free text annotation")?,
            text: reader.string("a free text annotation's contents")?,
        },
        4 => Edit::Attach {
            bytes: reader.owned_bytes("a file to attach")?.into(),
            name: reader.string("an attachment's name")?,
            description: reader.option_string("an attachment's description")?,
            mime: reader.option_string("an attachment's media type")?,
            home: match reader.u8("an attachment's home")? {
                0 => AttachHome::Document,
                1 => AttachHome::Page {
                    at: reader.point("an attachment's point")?,
                },
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "an attachment's home",
                        value: u32::from(value),
                    });
                }
            },
        },
        5 => Edit::Detach {
            name: reader.string("an attachment's name")?,
        },
        6 => Edit::ChooseFile {
            field: super::panels::decode_qualified(reader)?,
            pathname: reader.string("a chosen file's pathname")?,
            bytes: reader.owned_bytes("a chosen file")?.into(),
            mime: reader.option_string("a chosen file's media type")?,
        },
        7 => Edit::SetNoteText {
            annotation: reader.object("a text note")?,
            text: reader.string("a text note's contents")?,
        },
        15 => Edit::SetInformation {
            key: reader.string("an entry of the document's information")?,
            value: reader.option_string("what that entry says")?,
        },
        16 => Edit::TakeOutMetadata {
            name: pdf_model::xmp::Name {
                namespace: reader.string("a property's namespace")?,
                local: reader.string("a property's name")?,
            },
        },
        COMMENTS => Edit::Comments {
            annotations: decode_annotations(reader)?,
            deed: match reader.u8("a deed for several comments")? {
                0 => CommentDeed::Colour([
                    reader.f32("the colour of several comments")?,
                    reader.f32("the colour of several comments")?,
                    reader.f32("the colour of several comments")?,
                ]),
                1 => CommentDeed::State(state_of(reader)?),
                2 => CommentDeed::Delete,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a deed for several comments",
                        value: u32::from(value),
                    });
                }
            },
        },
        REDACT => {
            let what = "what is painted over a place marked for removal";
            let fill = match reader.u8(what)? {
                0 => MarkFill::Black,
                1 => MarkFill::White,
                2 => MarkFill::Grey,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what,
                        value: u32::from(value),
                    });
                }
            };
            Edit::Redact {
                at: decode_marking(reader)?,
                fill,
            }
        }
        DISCARD_REDACTIONS => Edit::DiscardRedactions,
        PAGES => pages::decode(reader)?,
        code @ 8..=13 => decode_comment(code, reader)?,
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    })
}

/// One byte for one of `Operation`'s arms, the same for every event that names one.
pub(super) fn operation_code(operation: Operation) -> u8 {
    match operation {
        Operation::FillInForm => 0,
        Operation::Annotate => 1,
        Operation::Print => 2,
        Operation::Extract => 3,
        Operation::Modify => 4,
        Operation::Assemble => 5,
        Operation::Process => 6,
        Operation::PrintFaithfully => 7,
        Operation::HandOverMedia => 8,
        Operation::Save => 9,
        Operation::OverridePreference => 10,
        Operation::ChangeReadOnly => 11,
        Operation::SwitchLockedLayer => 12,
        Operation::BreakCertification => 13,
    }
}

/// [`operation_code`] read back, refusing a byte no arm has.
pub(super) fn operation_of(reader: &mut Reader<'_>) -> Result<Operation, ProtocolError> {
    Ok(match reader.u8("an operation")? {
        0 => Operation::FillInForm,
        1 => Operation::Annotate,
        2 => Operation::Print,
        3 => Operation::Extract,
        4 => Operation::Modify,
        5 => Operation::Assemble,
        6 => Operation::Process,
        7 => Operation::PrintFaithfully,
        8 => Operation::HandOverMedia,
        9 => Operation::Save,
        10 => Operation::OverridePreference,
        11 => Operation::ChangeReadOnly,
        12 => Operation::SwitchLockedLayer,
        13 => Operation::BreakCertification,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "an operation",
                value: u32::from(value),
            });
        }
    })
}

/// Several annotations by name.
pub(super) fn encode_annotations(writer: &mut Writer, annotations: &[ObjectId]) {
    writer.usize(annotations.len());
    for annotation in annotations {
        writer.object(*annotation);
    }
}

/// [`encode_annotations`]'s.
pub(super) fn decode_annotations(reader: &mut Reader<'_>) -> Result<Vec<ObjectId>, ProtocolError> {
    reader.list("the comments named", |reader| {
        reader.object("a comment named")
    })
}
