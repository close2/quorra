//! The form's refusal on the wire as the variant it is, not as its sentence (review 2315 finding
//! E14, ADR 6806).
//!
//! The worker's `Form` answers a question it cannot with a [`FormError`]; carried typed, the
//! window's runner is handed the refusal the form gave, whose `Display` — the script's words — is
//! the one it was handed as a sentence before, byte for byte.
//!
//! **Each variant is a tag byte and its fields**: a text as this protocol writes one, a number as
//! eight bytes. The window reads what the worker wrote, and the worker is the untrusted side, so a
//! tag no encoding uses is refused by the name of what it tags, as
//! [`ProtocolError::Unrecognised`], and a text is read against the bytes the frame holds.

use pdf_model::xfa::{Class, EventError, FormError};

use super::super::{ProtocolError, Reader, Writer};

/// The container classes by the byte each crosses as: the index here.
const CLASSES: [Class; 7] = [
    Class::Subform,
    Class::SubformSet,
    Class::Field,
    Class::ExclGroup,
    Class::Area,
    Class::PageSet,
    Class::PageArea,
];

/// Writes the form's refusal.
pub(super) fn write_form_error(writer: &mut Writer, error: &FormError) {
    match error {
        FormError::QualifiedReference { name } => {
            writer.u8(0).str(name);
        }
        FormError::Parent => {
            writer.u8(1);
        }
        FormError::EventObject => {
            writer.u8(2);
        }
        FormError::EventValue { property, rest } => {
            writer.u8(3).str(property).str(rest);
        }
        FormError::Event(event) => {
            writer.u8(4);
            write_event_error(writer, event);
        }
        FormError::OutOfText => {
            writer.u8(5);
        }
        FormError::NoSuchContainer => {
            writer.u8(6);
        }
        FormError::HoldsNoValue { class } => {
            writer.u8(7).u8(class_byte(*class));
        }
        FormError::Unasked(sentence) => {
            writer.u8(8).str(sentence);
        }
        FormError::RelativeIndex => {
            writer.u8(9);
        }
        FormError::OutOfNames => {
            writer.u8(10);
        }
    }
}

/// Reads what [`write_form_error`] wrote.
pub(super) fn read_form_error(reader: &mut Reader<'_>) -> Result<FormError, ProtocolError> {
    Ok(match reader.u8("a form's refusal")? {
        0 => FormError::QualifiedReference {
            name: reader.string("a qualified reference")?,
        },
        1 => FormError::Parent,
        2 => FormError::EventObject,
        3 => FormError::EventValue {
            property: reader.string("a property of $event")?,
            rest: reader.string("the path past a property of $event")?,
        },
        4 => FormError::Event(read_event_error(reader)?),
        5 => FormError::OutOfText,
        6 => FormError::NoSuchContainer,
        7 => {
            let byte = reader.u8("a container's class")?;
            FormError::HoldsNoValue {
                class: CLASSES.get(usize::from(byte)).copied().ok_or(
                    ProtocolError::Unrecognised {
                        what: "a container's class",
                        value: u32::from(byte),
                    },
                )?,
            }
        }
        8 => FormError::Unasked(reader.string("why the form was not asked")?),
        9 => FormError::RelativeIndex,
        10 => FormError::OutOfNames,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a form's refusal",
                value: u32::from(value),
            });
        }
    })
}

/// Writes a refusal about a property of `$event`.
fn write_event_error(writer: &mut Writer, error: &EventError) {
    match error {
        EventError::NotAProperty { name } => {
            writer.u8(0).str(name);
        }
        EventError::NoEvent { name } => {
            writer.u8(1).str(name);
        }
        EventError::Unset { name, event } => {
            writer.u8(2).str(name).str(event);
        }
        EventError::NoReenter { event } => {
            writer.u8(3).str(event);
        }
        EventError::CommitUntold => {
            writer.u8(4);
        }
        EventError::HeldUntold { name, event } => {
            writer.u8(5).str(name).str(event);
        }
        EventError::TypingUntold { name } => {
            writer.u8(6).str(name);
        }
        EventError::PreviousUntold { name } => {
            writer.u8(7).str(name);
        }
        EventError::NothingToCancel => {
            writer.u8(8);
        }
        EventError::CancelCleared => {
            writer.u8(9);
        }
        EventError::NotSetHere { name } => {
            writer.u8(10).str(name);
        }
        EventError::ReadOnly { name } => {
            writer.u8(11).str(name);
        }
        EventError::NotAPosition { name, length } => {
            writer.u8(12).str(name).usize(*length);
        }
        EventError::NoSpan { name } => {
            writer.u8(13).str(name);
        }
        EventError::StartPastEnd { at, end } => {
            writer.u8(14).usize(*at).usize(*end);
        }
        EventError::EndBeforeStart { at, start } => {
            writer.u8(15).usize(*at).usize(*start);
        }
    }
}

/// Reads what [`write_event_error`] wrote.
fn read_event_error(reader: &mut Reader<'_>) -> Result<EventError, ProtocolError> {
    const NAME: &str = "a property of $event";
    const EVENT: &str = "the event being handled";
    const POSITION: &str = "a position in prevText";
    Ok(match reader.u8("a refusal about $event")? {
        0 => EventError::NotAProperty {
            name: reader.string(NAME)?,
        },
        1 => EventError::NoEvent {
            name: reader.string(NAME)?,
        },
        2 => EventError::Unset {
            name: reader.string(NAME)?,
            event: reader.string(EVENT)?,
        },
        3 => EventError::NoReenter {
            event: reader.string(EVENT)?,
        },
        4 => EventError::CommitUntold,
        5 => EventError::HeldUntold {
            name: reader.string(NAME)?,
            event: reader.string(EVENT)?,
        },
        6 => EventError::TypingUntold {
            name: reader.string(NAME)?,
        },
        7 => EventError::PreviousUntold {
            name: reader.string(NAME)?,
        },
        8 => EventError::NothingToCancel,
        9 => EventError::CancelCleared,
        10 => EventError::NotSetHere {
            name: reader.string(NAME)?,
        },
        11 => EventError::ReadOnly {
            name: reader.string(NAME)?,
        },
        12 => EventError::NotAPosition {
            name: reader.string(NAME)?,
            length: reader.usize("the length of prevText")?,
        },
        13 => EventError::NoSpan {
            name: reader.string(NAME)?,
        },
        14 => EventError::StartPastEnd {
            at: reader.usize(POSITION)?,
            end: reader.usize(POSITION)?,
        },
        15 => EventError::EndBeforeStart {
            at: reader.usize(POSITION)?,
            start: reader.usize(POSITION)?,
        },
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a refusal about $event",
                value: u32::from(value),
            });
        }
    })
}

/// The byte a class crosses as: its index in [`CLASSES`].
fn class_byte(class: Class) -> u8 {
    match class {
        Class::Subform => 0,
        Class::SubformSet => 1,
        Class::Field => 2,
        Class::ExclGroup => 3,
        Class::Area => 4,
        Class::PageSet => 5,
        Class::PageArea => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant of both refusals, once each.
    ///
    /// The matches below list every variant by name, so a variant added to either type does not
    /// compile here until it is added to this list and to the codec.
    fn every_refusal() -> Vec<FormError> {
        let name = || "rawValue".to_owned();
        let event = || "change".to_owned();
        let events = vec![
            EventError::NotAProperty { name: name() },
            EventError::NoEvent { name: name() },
            EventError::Unset {
                name: name(),
                event: event(),
            },
            EventError::NoReenter { event: event() },
            EventError::CommitUntold,
            EventError::HeldUntold {
                name: name(),
                event: event(),
            },
            EventError::TypingUntold { name: name() },
            EventError::PreviousUntold { name: name() },
            EventError::NothingToCancel,
            EventError::CancelCleared,
            EventError::NotSetHere { name: name() },
            EventError::ReadOnly { name: name() },
            EventError::NotAPosition {
                name: name(),
                length: 7,
            },
            EventError::NoSpan { name: name() },
            EventError::StartPastEnd { at: 9, end: 4 },
            EventError::EndBeforeStart { at: 2, start: 5 },
        ];
        for listed in &events {
            match listed {
                EventError::NotAProperty { .. }
                | EventError::NoEvent { .. }
                | EventError::Unset { .. }
                | EventError::NoReenter { .. }
                | EventError::CommitUntold
                | EventError::HeldUntold { .. }
                | EventError::TypingUntold { .. }
                | EventError::PreviousUntold { .. }
                | EventError::NothingToCancel
                | EventError::CancelCleared
                | EventError::NotSetHere { .. }
                | EventError::ReadOnly { .. }
                | EventError::NotAPosition { .. }
                | EventError::NoSpan { .. }
                | EventError::StartPastEnd { .. }
                | EventError::EndBeforeStart { .. } => {}
            }
        }
        let mut every = vec![
            FormError::QualifiedReference {
                name: "$data".to_owned(),
            },
            FormError::Parent,
            FormError::RelativeIndex,
            FormError::OutOfNames,
            FormError::EventObject,
            FormError::EventValue {
                property: event(),
                rest: "length.x".to_owned(),
            },
            FormError::OutOfText,
            FormError::NoSuchContainer,
            FormError::Unasked("the worker's channel closed".to_owned()),
        ];
        every.extend(CLASSES.map(|class| FormError::HoldsNoValue { class }));
        every.extend(events.into_iter().map(FormError::Event));
        for listed in &every {
            match listed {
                FormError::QualifiedReference { .. }
                | FormError::Parent
                | FormError::RelativeIndex
                | FormError::OutOfNames
                | FormError::EventObject
                | FormError::EventValue { .. }
                | FormError::Event(_)
                | FormError::OutOfText
                | FormError::NoSuchContainer
                | FormError::HoldsNoValue { .. }
                | FormError::Unasked(_) => {}
            }
        }
        every
    }

    /// Each variant comes back as the variant it went, its sentence unchanged.
    #[test]
    fn every_refusal_comes_back_as_it_went() {
        for refusal in every_refusal() {
            let mut writer = Writer::new();
            write_form_error(&mut writer, &refusal);
            let bytes = writer.finish();
            let mut reader = Reader::new(&bytes);
            let back = read_form_error(&mut reader).expect("a refusal this side wrote");
            reader.end("a refusal").expect("nothing left behind");
            assert_eq!(back.to_string(), refusal.to_string());
            assert_eq!(back, refusal);
        }
    }

    /// A tag no encoding uses is refused by the name of what it tags.
    #[test]
    fn an_unknown_tag_is_refused_by_name() {
        let read = |bytes: &[u8]| read_form_error(&mut Reader::new(bytes));
        let unrecognised = |what, value| Err(ProtocolError::Unrecognised { what, value });
        assert_eq!(read(&[11]), unrecognised("a form's refusal", 11));
        assert_eq!(read(&[4, 16]), unrecognised("a refusal about $event", 16));
        assert_eq!(read(&[7, 7]), unrecognised("a container's class", 7));
    }
}
