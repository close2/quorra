//! What a comparison found, as bytes: how a [`Survey`] and what a page shows, a [`Seen`], cross from the
//! locked process that read the documents to the one that shows the answer (ADR 11437).
//!
//! It stands here and not with the two processes because the match over each type has to be whole: a
//! kind of finding that is added and not written here does not compile.
//!
//! **Every read is of bytes a stranger's document may have written**, through a process it took over. A
//! list grows as its elements are read, never to the length it claims, each element is at least one
//! byte, and a rectangle that is none is refused. What is read is no document and names nothing the
//! reader would open; a page or a version that is not there is one nobody finds when they look.

use pdf_render::{Point, Rect};
use pdf_signature::signature::Modification;
use pdf_syntax::ObjectId;

use crate::baselines::{Found, Seen, Since};
use crate::beside::{Beside, Drawn, Expected};
use crate::elsewhere::{Elsewhere, Property, WhatHappened};
use crate::pages::Gap;
use crate::place::{FoundBy, On, Place};
use crate::survey::{InTheFile, NotCompared, OfTheFile, Survey, Version};

/// Bytes that no comparison writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the answer about what changed cannot be read")
    }
}

impl std::error::Error for Malformed {}

/// `survey` as bytes.
#[must_use]
pub fn survey(survey: &Survey) -> Vec<u8> {
    written(survey)
}

/// What a page shows, as bytes.
#[must_use]
pub fn seen(seen: &Seen) -> Vec<u8> {
    written(seen)
}

/// The survey that is `bytes`.
///
/// # Errors
///
/// [`Malformed`] where they are none, or more than one.
pub fn read_survey(bytes: &[u8]) -> Result<Survey, Malformed> {
    whole(bytes)
}

/// What a page shows, from `bytes`.
///
/// # Errors
///
/// [`Malformed`] as [`read_survey`].
pub fn read_seen(bytes: &[u8]) -> Result<Seen, Malformed> {
    whole(bytes)
}

/// How a page of two documents looks different, as bytes; `None` is one that could not be drawn.
#[must_use]
pub fn beside(beside: &Option<Beside>) -> Vec<u8> {
    written(beside)
}

/// How a page of two documents looks different, from `bytes`.
///
/// # Errors
///
/// [`Malformed`] as [`read_survey`].
pub fn read_beside(bytes: &[u8]) -> Result<Option<Beside>, Malformed> {
    whole(bytes)
}

/// How a page may look different, as bytes.
#[must_use]
pub fn expected(expected: &Expected) -> Vec<u8> {
    written(expected)
}

/// How a page may look different, from `bytes`.
///
/// # Errors
///
/// [`Malformed`] as [`read_survey`].
pub fn read_expected(bytes: &[u8]) -> Result<Expected, Malformed> {
    whole(bytes)
}

/// The two drawings of a page as bytes: how wide and how high they are, and then the one and the other.
#[must_use]
pub fn drawn(drawn: &Drawn) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        drawn
            .was
            .len()
            .saturating_add(drawn.is.len())
            .saturating_add(12),
    );
    drawn.width.write(&mut out);
    drawn.height.write(&mut out);
    drawn.dots.to_bits().write(&mut out);
    out.extend_from_slice(&drawn.was);
    out.extend_from_slice(&drawn.is);
    out
}

/// The two drawings that are `bytes`.
///
/// # Errors
///
/// [`Malformed`] where there are not just as many dots as the two have by their size, or a point has none.
pub fn read_drawn(mut bytes: &[u8]) -> Result<Drawn, Malformed> {
    let (width, height) = (u32::read(&mut bytes)?, u32::read(&mut bytes)?);
    let dots = f32::from_bits(u32::read(&mut bytes)?);
    if !dots.is_finite() || dots <= 0.0 {
        return Err(Malformed);
    }
    let one = usize::try_from(u64::from(width).saturating_mul(u64::from(height)))
        .ok()
        .and_then(|dots| dots.checked_mul(4))
        .filter(|&one| one > 0)
        .ok_or(Malformed)?;
    if one.checked_mul(2) != Some(bytes.len()) {
        return Err(Malformed);
    }
    let (was, is) = bytes.split_at_checked(one).ok_or(Malformed)?;
    Ok(Drawn {
        width,
        height,
        dots,
        was: was.to_vec(),
        is: is.to_vec(),
    })
}

fn written(value: &impl Crosses) -> Vec<u8> {
    let mut out = Vec::new();
    value.write(&mut out);
    out
}

fn whole<T: Crosses>(mut bytes: &[u8]) -> Result<T, Malformed> {
    let value = T::read(&mut bytes)?;
    if bytes.is_empty() {
        Ok(value)
    } else {
        Err(Malformed)
    }
}

/// A value that can be written as bytes and read again. What is written is never no byte.
trait Crosses: Sized {
    fn write(&self, out: &mut Vec<u8>);
    /// Reads one from the front of `from` and takes it off.
    fn read(from: &mut &[u8]) -> Result<Self, Malformed>;
}

fn take<const MANY: usize>(from: &mut &[u8]) -> Result<[u8; MANY], Malformed> {
    let (first, rest) = from.split_first_chunk::<MANY>().ok_or(Malformed)?;
    *from = rest;
    Ok(*first)
}

macro_rules! numbers_cross {
    ($($number:ty),*) => {$(
        impl Crosses for $number {
            fn write(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_be_bytes());
            }
            fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
                take(from).map(Self::from_be_bytes)
            }
        }
    )*};
}

numbers_cross!(u8, u16, u32, u64, i64);

impl Crosses for usize {
    fn write(&self, out: &mut Vec<u8>) {
        // No platform this is built for has a wider one; one that had would write a place nobody has.
        u64::try_from(*self).unwrap_or(u64::MAX).write(out);
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        Self::try_from(u64::read(from)?).map_err(|_| Malformed)
    }
}

impl Crosses for bool {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        match u8::read(from)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Malformed),
        }
    }
}

impl Crosses for String {
    fn write(&self, out: &mut Vec<u8>) {
        self.len().write(out);
        out.extend_from_slice(self.as_bytes());
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        let length = usize::read(from)?;
        let (text, rest) = from.split_at_checked(length).ok_or(Malformed)?;
        let text = std::str::from_utf8(text).map_err(|_| Malformed)?.to_owned();
        *from = rest;
        Ok(text)
    }
}

impl<T: Crosses> Crosses for Option<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.is_some().write(out);
        if let Some(value) = self {
            value.write(out);
        }
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        bool::read(from)?.then(|| T::read(from)).transpose()
    }
}

impl<T: Crosses> Crosses for Vec<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.len().write(out);
        for value in self {
            value.write(out);
        }
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        let many = usize::read(from)?;
        if many > from.len() {
            return Err(Malformed);
        }
        let mut read = Self::new();
        for _ in 0..many {
            read.push(T::read(from)?);
        }
        Ok(read)
    }
}

impl<A: Crosses, B: Crosses> Crosses for (A, B) {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
        self.1.write(out);
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        Ok((A::read(from)?, B::read(from)?))
    }
}

/// Writes and reads a struct as its fields one after another, all of them.
macro_rules! fields_cross {
    ($($type:ident { $($field:ident),* })*) => {$(
        impl Crosses for $type {
            fn write(&self, out: &mut Vec<u8>) {
                let Self { $($field),* } = self;
                $($field.write(out);)*
            }
            fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
                Ok(Self { $($field: Crosses::read(from)?),* })
            }
        }
    )*};
}

fields_cross! {
    ObjectId { number, generation }
    Gap { was, after }
    FoundBy { marks, words, dots }
    Place { area, was, is, on, by, picture }
    Found { place, differs_from, since }
    Beside { places, unexpected, reshaped, unread }
    Seen { places, undrawn, stored_again, written_anew, reshaped }
    Version { signature, allows }
    InTheFile { what, differs_from, since }
    Survey { versions, left_out, in_the_file, to_look_at, complete }
}

/// Writes and reads an enumeration as the number of its variant and what the variant holds.
macro_rules! variants_cross {
    ($($type:ident {
        $($number:literal => $variant:ident $(( $($held:ident),* ))? $({ $($field:ident),* })?,)*
    })*) => {$(
        impl Crosses for $type {
            fn write(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$variant $(( $($held),* ))? $({ $($field),* })? => {
                        out.push($number);
                        $($($held.write(out);)*)?
                        $($($field.write(out);)*)?
                    })*
                }
            }
            fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
                match u8::read(from)? {
                    $($number => {
                        $($(let $held = Crosses::read(from)?;)*)?
                        $($(let $field = Crosses::read(from)?;)*)?
                        Ok(Self::$variant $(( $($held),* ))? $({ $($field),* })?)
                    })*
                    _ => Err(Malformed),
                }
            }
        }
    )*};
}

variants_cross! {
    Expected {
        0 => Nothing,
        1 => Anything,
        2 => FewerDots { everything, grey },
        3 => BlackedOut,
    }
    Modification {
        0 => None,
        1 => FormFilling,
        2 => FormFillingAndAnnotation,
        3 => Unknown(level),
    }
    NotCompared {
        0 => DoesNotFit,
        1 => NoVersion,
    }
    Since {
        0 => TheLast,
        1 => Before(version),
    }
    WhatHappened {
        0 => Added,
        1 => Removed,
        2 => Changed,
    }
    On {
        0 => ThePage,
        1 => AnAnnotation { object, signature, was_signed, field, covers_words, covers_drawing },
    }
    Property {
        0 => Title,
        1 => Author,
        2 => Subject,
        3 => Keywords,
        4 => Metadata,
        5 => Other(key),
    }
    OfTheFile {
        0 => PageAdded(page),
        1 => PageTakenOut(gap),
        2 => PagesReordered,
        3 => Elsewhere(what),
    }
    Elsewhere {
        0 => Script(happened),
        1 => Action(happened),
        2 => Attachment { name, happened },
        3 => Property { which, was, is },
        4 => FieldValue { name, was, is, boxes },
        5 => SignatureTakenOut { name },
        6 => Annotation { object, subtype, page, happened },
        7 => Layers,
        8 => Unnamed { objects, entries },
    }
}

impl Crosses for Rect {
    fn write(&self, out: &mut Vec<u8>) {
        for edge in [self.min.x, self.min.y, self.max.x, self.max.y] {
            edge.to_bits().write(out);
        }
    }

    fn read(from: &mut &[u8]) -> Result<Self, Malformed> {
        let mut edge = || u32::read(from).map(f32::from_bits);
        let (min, max) = (Point::new(edge()?, edge()?), Point::new(edge()?, edge()?));
        let is_one = [min.x, min.y, max.x, max.y]
            .iter()
            .all(|edge| edge.is_finite())
            && min.x <= max.x
            && min.y <= max.y;
        if is_one {
            Ok(Self { min, max })
        } else {
            Err(Malformed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect {
            min: Point::new(1.5, 2.0),
            max: Point::new(30.0, 40.25),
        }
    }

    const OBJECT: ObjectId = ObjectId {
        number: 12,
        generation: 3,
    };

    #[test]
    fn a_page_of_two_documents_is_read_as_it_was_written() {
        let found = Some(Beside {
            places: vec![area(), area()],
            unexpected: vec![area()],
            reshaped: true,
            unread: false,
        });
        assert_eq!(read_beside(&beside(&found)), Ok(found));
        assert_eq!(read_beside(&beside(&None)), Ok(None));
        let fewer = Expected::FewerDots {
            everything: false,
            grey: true,
        };
        for one in [
            Expected::Nothing,
            Expected::Anything,
            Expected::BlackedOut,
            fewer,
        ] {
            assert_eq!(read_expected(&expected(&one)), Ok(one));
        }
        let two = Drawn {
            width: 2,
            height: 1,
            dots: 2.0,
            was: (0..8).collect(),
            is: (8..16).collect(),
        };
        let bytes = drawn(&two);
        assert_eq!(read_drawn(&bytes), Ok(two));
        // A dot less, a dot more, no dot, and a size that no memory holds.
        assert_eq!(read_drawn(&bytes[..bytes.len() - 4]), Err(Malformed));
        assert_eq!(read_drawn(&[&bytes[..], &[0; 4]].concat()), Err(Malformed));
        assert_eq!(read_drawn(&[0; 8]), Err(Malformed));
        assert_eq!(read_drawn(&[u8::MAX; 16]), Err(Malformed));
        let no_dot_to_a_point = [&bytes[..8], &[0; 4], &bytes[12..]].concat();
        assert_eq!(read_drawn(&no_dot_to_a_point), Err(Malformed));
    }

    /// One of everything no page shows.
    fn elsewhere() -> [Elsewhere; 9] {
        let object = OBJECT;
        let text = || Some("900 \u{20ac}".to_owned());
        [
            Elsewhere::Script(WhatHappened::Added),
            Elsewhere::Action(WhatHappened::Removed),
            Elsewhere::Attachment {
                name: "terms.txt".to_owned(),
                happened: WhatHappened::Changed,
            },
            Elsewhere::Property {
                which: Property::Other("Trapped".to_owned()),
                was: None,
                is: text(),
            },
            Elsewhere::FieldValue {
                name: "IBAN".to_owned(),
                was: text(),
                is: None,
                boxes: vec![(object, Some(3)), (object, None)],
            },
            Elsewhere::SignatureTakenOut {
                name: "Anna".to_owned(),
            },
            Elsewhere::Annotation {
                object,
                subtype: "FreeText".to_owned(),
                page: Some(0),
                happened: WhatHappened::Added,
            },
            Elsewhere::Layers,
            Elsewhere::Unnamed {
                objects: 4,
                entries: vec!["Catalog/PageMode".to_owned()],
            },
        ]
    }

    /// One of everything that can be found.
    fn found() -> (Survey, Seen) {
        let of_the_file = [
            OfTheFile::PageAdded(1),
            OfTheFile::PageTakenOut(Gap {
                was: 2,
                after: Some(1),
            }),
            OfTheFile::PagesReordered,
        ];
        let survey = Survey {
            versions: vec![
                Version {
                    signature: 1,
                    allows: Some(Modification::Unknown(-7)),
                },
                Version {
                    signature: 0,
                    allows: None,
                },
            ],
            left_out: vec![(2, NotCompared::DoesNotFit), (3, NotCompared::NoVersion)],
            in_the_file: of_the_file
                .into_iter()
                .chain(elsewhere().map(OfTheFile::Elsewhere))
                .map(|what| InTheFile {
                    what,
                    differs_from: vec![0],
                    since: Since::Before(1),
                })
                .collect(),
            to_look_at: vec![0, 7],
            complete: true,
        };
        let place = |on| Found {
            place: Place {
                area: area(),
                was: vec!["100".to_owned()],
                is: Vec::new(),
                on,
                by: FoundBy {
                    marks: true,
                    words: false,
                    dots: true,
                },
                picture: false,
            },
            differs_from: vec![0, 1],
            since: Since::TheLast,
        };
        let seen = Seen {
            places: vec![
                place(On::ThePage),
                place(On::AnAnnotation {
                    object: Some(OBJECT),
                    signature: false,
                    was_signed: false,
                    field: true,
                    covers_words: vec!["100".to_owned()],
                    covers_drawing: true,
                }),
            ],
            undrawn: true,
            stored_again: vec![(area(), vec![1])],
            written_anew: vec![0],
            reshaped: vec![1],
        };
        (survey, seen)
    }

    #[test]
    fn what_is_found_is_read_as_it_was_written() {
        let (the_survey, page) = found();
        assert_eq!(read_survey(&survey(&the_survey)), Ok(the_survey));
        assert_eq!(read_seen(&seen(&page)), Ok(page));
    }

    #[test]
    fn bytes_cut_short_or_with_more_behind_them_are_no_answer() {
        let (the_survey, page) = found();
        let (mut the_survey, mut page) = (survey(&the_survey), seen(&page));
        for end in 0..the_survey.len() {
            assert_eq!(read_survey(&the_survey[..end]), Err(Malformed), "{end}");
        }
        for end in 0..page.len() {
            assert_eq!(read_seen(&page[..end]), Err(Malformed), "{end}");
        }
        the_survey.push(0);
        page.push(0);
        assert_eq!(read_survey(&the_survey), Err(Malformed));
        assert_eq!(read_seen(&page), Err(Malformed));
    }

    #[test]
    fn a_rectangle_that_is_none_and_a_list_longer_than_its_bytes_are_refused() {
        let mut bytes = written(&area());
        bytes[..4].copy_from_slice(&f32::NAN.to_bits().to_be_bytes());
        assert_eq!(whole::<Rect>(&bytes), Err(Malformed));
        let inverted = Rect {
            min: area().max,
            max: area().min,
        };
        assert_eq!(whole::<Rect>(&written(&inverted)), Err(Malformed));
        assert_eq!(whole::<Vec<usize>>(&written(&usize::MAX)), Err(Malformed));
    }
}
