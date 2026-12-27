//! §7.5.8.3's records of a cross-reference stream, and the `/W` that says how wide they are.
//!
//! The incremental update ([`crate::write`]), the whole file ([`mod@crate::serialize`]) and the
//! linearised one ([`crate::linearize`]) each write a cross-reference stream, and each asks here for
//! its rows: the width of an offset is decided in one place, so that no writer refuses a file
//! another one writes (ADR 10530).

use crate::object::Object;

/// One row of ISO 32000-2 §7.5.8.3's Table 18.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Record {
    /// Type 0: a free object, with the next free object's number and the generation to use if
    /// this number is used again.
    Free {
        /// The next free object's number.
        next: u32,
        /// The generation of the number's next use.
        generation: u16,
    },
    /// Type 1: an object at a byte offset.
    At {
        /// Where it begins.
        offset: u64,
        /// Its generation.
        generation: u16,
    },
    /// Type 2: a compressed object, in the object stream of this number at this index.
    In {
        /// The object stream's number.
        stream: u32,
        /// The member's index within it.
        index: u32,
    },
}

impl Record {
    /// The row's type and its two fields.
    fn fields(self) -> (u8, u64, u32) {
        match self {
            Self::Free { next, generation } => (0, u64::from(next), u32::from(generation)),
            Self::At { offset, generation } => (1, offset, u32::from(generation)),
            Self::In { stream, index } => (2, u64::from(stream), index),
        }
    }
}

/// A section's rows as the stream's data holds them.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Records {
    /// The bytes of the second field and of the third.
    widths: (u8, u8),
    /// The rows, one after another.
    pub(crate) data: Vec<u8>,
}

impl Records {
    /// The rows of one section, in the order given.
    ///
    /// Table 17's `/W` is "\[a]n array of integers representing the size of the fields in a single
    /// cross-reference entry" (ISO 32000-2 §7.5.8.2), and the clause bounds none of them. So the
    /// second field takes four bytes, and eight in a section one of whose offsets four do not
    /// count; the third takes a generation's two, and as many as the largest index needs where an
    /// object stream holds more members than two bytes count (ADR 3251).
    pub(crate) fn of(rows: impl Iterator<Item = Record> + Clone) -> Self {
        let (mut second, mut third) = (4, 2);
        for (_, field, last) in rows.clone().map(Record::fields) {
            if field > u64::from(u32::MAX) {
                second = 8;
            }
            third = third.max(match last {
                0..=0xFFFF => 2,
                0x1_0000..=0xFF_FFFF => 3,
                _ => 4,
            });
        }
        let mut data = Vec::new();
        for (kind, field, last) in rows.map(Record::fields) {
            data.push(kind);
            // "Fields requiring more than one byte are stored with the high-order byte first."
            low_bytes(&field.to_be_bytes(), second, &mut data);
            low_bytes(&last.to_be_bytes(), third, &mut data);
        }
        Self {
            widths: (second, third),
            data,
        }
    }

    /// Table 17's `/W` for these rows.
    pub(crate) fn widths(&self) -> Object {
        let (second, third) = self.widths;
        Object::Array(
            vec![
                Object::Integer(1),
                Object::Integer(i64::from(second)),
                Object::Integer(i64::from(third)),
            ]
            .into(),
        )
    }
}

/// The last `width` of `bytes`, which are high-order first.
fn low_bytes(bytes: &[u8], width: u8, out: &mut Vec<u8>) {
    let from = bytes.len().saturating_sub(usize::from(width));
    // not a repair: a width past the bytes there are, which no caller asks for, takes them all.
    out.extend_from_slice(bytes.get(from..).unwrap_or(bytes));
}

#[cfg(test)]
mod tests {
    use super::{Record, Records};

    /// §7.5.8.3's records take four bytes for an offset four bytes state, and eight for one past
    /// 4 GiB, in every record alike, because Table 17's `/W` is one width for the whole section.
    #[test]
    fn an_offset_past_four_gibibytes_widens_the_field() {
        let rows = |offset| {
            [
                Record::Free {
                    next: 7,
                    generation: u16::MAX,
                },
                Record::At {
                    offset,
                    generation: 1,
                },
            ]
        };
        let narrow = Records::of(rows(0xFFFF_FFFF).into_iter());
        assert_eq!(narrow.widths, (4, 2));
        assert_eq!(
            narrow.data,
            [0, 0, 0, 0, 7, 255, 255, 1, 255, 255, 255, 255, 0, 1]
        );
        let wide = Records::of(rows(0x01_0203_0405).into_iter());
        assert_eq!(wide.widths, (8, 2));
        assert_eq!(
            wide.data,
            [
                0, 0, 0, 0, 0, 0, 0, 0, 7, 255, 255, 1, 0, 0, 0, 1, 2, 3, 4, 5, 0, 1
            ]
        );
    }

    /// Table 18's type 2 states "\[t]he index of this object within the object stream", which two
    /// bytes hold up to 65 535 and no further (ISO 32000-2 §7.5.8.3).
    #[test]
    fn an_index_past_two_bytes_widens_the_last_field() {
        let of = |index| Records::of(std::iter::once(Record::In { stream: 9, index }));
        assert_eq!(of(0xFFFF).data, [2, 0, 0, 0, 9, 255, 255]);
        assert_eq!(of(0x1_0000).data, [2, 0, 0, 0, 9, 1, 0, 0]);
        assert_eq!(of(0x0100_0000).data, [2, 0, 0, 0, 9, 1, 0, 0, 0]);
    }
}
