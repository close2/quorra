//! A form's refusal on the wire as the variant it is, not as its sentence (review 2315 finding E14,
//! ADR 6806).
//!
//! The host's `Form` answers a question it cannot with a [`FormError`], and the worker composes its
//! words into the script's error; carried typed, the worker receives the refusal the form gave, and
//! its `Display` — the script's words — is the same as before, byte for byte. A refusal the host
//! makes itself, a bound of this wire's, crosses as [`FormError::Unasked`] with its sentence.
//!
//! **Each variant is a tag byte and its fields**, a text cut to [`MAX_SENTENCE_BYTES`] and read
//! back against it, a number as eight bytes. A tag no encoding uses is refused by the name of what
//! it tags, [`WireError::Invalid`]: this side's reader is the worker, and the host is trusted, but
//! a frame that lies about itself is still refused rather than read as something else.

use pdf_model::xfa::{Class, EventError, FormError};

use crate::wire::{MAX_SENTENCE_BYTES, Reader, WireError, put_str};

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

/// Writes a form's refusal.
pub(super) fn put_form_error(out: &mut Vec<u8>, error: &FormError) {
    match error {
        FormError::QualifiedReference { name } => {
            out.push(0);
            put_text(out, name);
        }
        FormError::Parent => out.push(1),
        FormError::EventObject => out.push(2),
        FormError::EventValue { property, rest } => {
            out.push(3);
            put_text(out, property);
            put_text(out, rest);
        }
        FormError::Event(event) => {
            out.push(4);
            put_event_error(out, event);
        }
        FormError::OutOfText => out.push(5),
        FormError::NoSuchContainer => out.push(6),
        FormError::HoldsNoValue { class } => {
            out.push(7);
            out.push(class_byte(*class));
        }
        FormError::Unasked(sentence) => {
            out.push(8);
            put_text(out, sentence);
        }
        FormError::RelativeIndex => out.push(9),
        FormError::OutOfNames => out.push(10),
    }
}

/// Reads what [`put_form_error`] wrote.
pub(super) fn read_form_error(reader: &mut Reader<'_>) -> Result<FormError, WireError> {
    Ok(match reader.u8()? {
        0 => FormError::QualifiedReference {
            name: read_text(reader)?,
        },
        1 => FormError::Parent,
        2 => FormError::EventObject,
        3 => FormError::EventValue {
            property: read_text(reader)?,
            rest: read_text(reader)?,
        },
        4 => FormError::Event(read_event_error(reader)?),
        5 => FormError::OutOfText,
        6 => FormError::NoSuchContainer,
        7 => FormError::HoldsNoValue {
            class: CLASSES
                .get(usize::from(reader.u8()?))
                .copied()
                .ok_or(WireError::Invalid("container class"))?,
        },
        8 => FormError::Unasked(read_text(reader)?),
        9 => FormError::RelativeIndex,
        10 => FormError::OutOfNames,
        _ => return Err(WireError::Invalid("form refusal")),
    })
}

/// Writes a refusal about a property of `$event`.
fn put_event_error(out: &mut Vec<u8>, error: &EventError) {
    match error {
        EventError::NotAProperty { name } => put_tagged(out, 0, &[name]),
        EventError::NoEvent { name } => put_tagged(out, 1, &[name]),
        EventError::Unset { name, event } => put_tagged(out, 2, &[name, event]),
        EventError::NoReenter { event } => put_tagged(out, 3, &[event]),
        EventError::CommitUntold => out.push(4),
        EventError::HeldUntold { name, event } => put_tagged(out, 5, &[name, event]),
        EventError::TypingUntold { name } => put_tagged(out, 6, &[name]),
        EventError::PreviousUntold { name } => put_tagged(out, 7, &[name]),
        EventError::NothingToCancel => out.push(8),
        EventError::CancelCleared => out.push(9),
        EventError::NotSetHere { name } => put_tagged(out, 10, &[name]),
        EventError::ReadOnly { name } => put_tagged(out, 11, &[name]),
        EventError::NotAPosition { name, length } => {
            put_tagged(out, 12, &[name]);
            put_count(out, *length);
        }
        EventError::NoSpan { name } => put_tagged(out, 13, &[name]),
        EventError::StartPastEnd { at, end } => {
            out.push(14);
            put_count(out, *at);
            put_count(out, *end);
        }
        EventError::EndBeforeStart { at, start } => {
            out.push(15);
            put_count(out, *at);
            put_count(out, *start);
        }
    }
}

/// Reads what [`put_event_error`] wrote.
fn read_event_error(reader: &mut Reader<'_>) -> Result<EventError, WireError> {
    Ok(match reader.u8()? {
        0 => EventError::NotAProperty {
            name: read_text(reader)?,
        },
        1 => EventError::NoEvent {
            name: read_text(reader)?,
        },
        2 => EventError::Unset {
            name: read_text(reader)?,
            event: read_text(reader)?,
        },
        3 => EventError::NoReenter {
            event: read_text(reader)?,
        },
        4 => EventError::CommitUntold,
        5 => EventError::HeldUntold {
            name: read_text(reader)?,
            event: read_text(reader)?,
        },
        6 => EventError::TypingUntold {
            name: read_text(reader)?,
        },
        7 => EventError::PreviousUntold {
            name: read_text(reader)?,
        },
        8 => EventError::NothingToCancel,
        9 => EventError::CancelCleared,
        10 => EventError::NotSetHere {
            name: read_text(reader)?,
        },
        11 => EventError::ReadOnly {
            name: read_text(reader)?,
        },
        12 => EventError::NotAPosition {
            name: read_text(reader)?,
            length: read_count(reader)?,
        },
        13 => EventError::NoSpan {
            name: read_text(reader)?,
        },
        14 => EventError::StartPastEnd {
            at: read_count(reader)?,
            end: read_count(reader)?,
        },
        15 => EventError::EndBeforeStart {
            at: read_count(reader)?,
            start: read_count(reader)?,
        },
        _ => return Err(WireError::Invalid("event refusal")),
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

/// A tag and the texts after it.
fn put_tagged(out: &mut Vec<u8>, tag: u8, texts: &[&String]) {
    out.push(tag);
    for text in texts {
        put_text(out, text);
    }
}

/// A text, cut to [`MAX_SENTENCE_BYTES`] at a character boundary.
fn put_text(out: &mut Vec<u8>, text: &str) {
    put_str(out, super::cut(text, MAX_SENTENCE_BYTES));
}

/// Reads what [`put_text`] wrote, refusing one past the bound.
fn read_text(reader: &mut Reader<'_>) -> Result<String, WireError> {
    let text = reader.string()?;
    if text.len() > MAX_SENTENCE_BYTES {
        return Err(WireError::Invalid("refusal text length"));
    }
    Ok(text)
}

/// A count or a position, as eight bytes.
fn put_count(out: &mut Vec<u8>, count: usize) {
    out.extend_from_slice(&u64::try_from(count).unwrap_or(u64::MAX).to_le_bytes());
}

/// Reads what [`put_count`] wrote; one past this machine's `usize` is refused.
fn read_count(reader: &mut Reader<'_>) -> Result<usize, WireError> {
    usize::try_from(reader.u64()?).map_err(|_| WireError::Invalid("refusal count"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every variant of both refusals, once each, with fields long enough to be cut nowhere.
    ///
    /// The match below lists every variant by name, so a variant added to either type does not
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
            FormError::Unasked("the window's runner is gone".to_owned()),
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
            let mut out = Vec::new();
            put_form_error(&mut out, &refusal);
            let mut reader = Reader { rest: &out };
            let back = read_form_error(&mut reader).expect("a refusal this side wrote");
            assert!(reader.rest.is_empty(), "{refusal:?} left bytes behind");
            assert_eq!(back.to_string(), refusal.to_string());
            assert_eq!(back, refusal);
        }
    }

    /// A tag no encoding uses is refused by the name of what it tags.
    #[test]
    fn an_unknown_tag_is_refused_by_name() {
        let read = |bytes: &[u8]| read_form_error(&mut Reader { rest: bytes });
        assert_eq!(read(&[11]), Err(WireError::Invalid("form refusal")));
        assert_eq!(read(&[4, 16]), Err(WireError::Invalid("event refusal")));
        assert_eq!(read(&[7, 7]), Err(WireError::Invalid("container class")));
    }

    /// A text past the bound is cut as it is written and refused as it is read.
    #[test]
    fn a_refusals_text_is_held_to_the_sentence_bound() {
        let long = "x".repeat(MAX_SENTENCE_BYTES.saturating_add(10));
        let mut out = Vec::new();
        put_form_error(&mut out, &FormError::Unasked(long.clone()));
        let back = read_form_error(&mut Reader { rest: &out }).expect("cut, then read");
        assert_eq!(back.to_string().len(), MAX_SENTENCE_BYTES);
        let mut lying = vec![8];
        put_str(&mut lying, &long);
        assert_eq!(
            read_form_error(&mut Reader { rest: &lying }),
            Err(WireError::Invalid("refusal text length"))
        );
    }
}
