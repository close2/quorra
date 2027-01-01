//! One way of writing and reading the plain values the answers of [`super::methods`] are made of: each
//! type says once what it is made of, and the two directions follow from that.

use pdf_syntax::ObjectId;
use viewer_core::{DocumentId, Moment};

use super::error::ProtocolError;
use super::wire::{Reader, Writer};

/// A value that crosses.
pub(super) trait Crosses: Sized {
    /// What a message that holds no such value is refused for.
    const WHAT: &'static str;

    /// Writes it.
    fn put(&self, writer: &mut Writer);

    /// Reads it.
    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError>;
}

/// A type whose fields cross one after another.
macro_rules! record {
    ($type:ty, $what:literal, { $($field:ident),+ $(,)? }) => {
        impl $crate::protocol::crosses::Crosses for $type {
            const WHAT: &'static str = $what;

            fn put(&self, writer: &mut $crate::protocol::wire::Writer) {
                let Self { $($field),+ } = self;
                $($crate::protocol::crosses::Crosses::put($field, writer);)+
            }

            fn take(
                reader: &mut $crate::protocol::wire::Reader<'_>,
            ) -> Result<Self, $crate::protocol::error::ProtocolError> {
                // In the order they are named here, which is the order they were written in.
                Ok(Self { $($field: $crate::protocol::crosses::Crosses::take(reader)?),+ })
            }
        }
    };
}

/// A type that is one of several, each with a number, and with what it holds where it holds something.
macro_rules! one_of {
    ($type:ty, $what:literal, {
        $($number:literal => $name:ident $(($($held:ident),+))? $({ $($field:ident),+ })?),+ $(,)?
    }) => {
        impl $crate::protocol::crosses::Crosses for $type {
            const WHAT: &'static str = $what;

            fn put(&self, writer: &mut $crate::protocol::wire::Writer) {
                match self {
                    $(Self::$name $(($($held),+))? $({ $($field),+ })? => {
                        writer.u8($number);
                        $($($crate::protocol::crosses::Crosses::put($held, writer);)+)?
                        $($($crate::protocol::crosses::Crosses::put($field, writer);)+)?
                    })+
                }
            }

            fn take(
                reader: &mut $crate::protocol::wire::Reader<'_>,
            ) -> Result<Self, $crate::protocol::error::ProtocolError> {
                Ok(match reader.u8($what)? {
                    $($number => {
                        $($(let $held = $crate::protocol::crosses::Crosses::take(reader)?;)+)?
                        $($(let $field = $crate::protocol::crosses::Crosses::take(reader)?;)+)?
                        Self::$name $(($($held),+))? $({ $($field),+ })?
                    })+
                    value => {
                        return Err($crate::protocol::error::ProtocolError::Unrecognised {
                            what: $what,
                            value: value.into(),
                        });
                    }
                })
            }
        }
    };
}

pub(super) use {one_of, record};

/// The types the wire has words of its own for.
macro_rules! of_the_wire {
    ($($type:ty, $what:literal, $read:ident, |$writer:ident, $value:ident| $put:expr;)+) => {
        $(impl Crosses for $type {
            const WHAT: &'static str = $what;

            fn put(&self, $writer: &mut Writer) {
                let $value = self;
                $put;
            }

            fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
                reader.$read($what)
            }
        })+
    };
}

of_the_wire! {
    bool, "whether something is so", bool, |writer, value| writer.bool(*value);
    u8, "a small number", u8, |writer, value| writer.u8(*value);
    u64, "a number", u64, |writer, value| writer.u64(*value);
    usize, "a count", usize, |writer, value| writer.usize(*value);
    i64, "a time", i64, |writer, value| writer.i64(*value);
    f32, "a measure", f32, |writer, value| writer.f32(*value);
    String, "a text", string, |writer, value| writer.str(value);
    ObjectId, "an object", object, |writer, value| writer.object(*value);
    DocumentId, "a document", document, |writer, value| writer.document(*value);
    [f32; 8], "four corners", quad, |writer, value| writer.quad(*value);
    [f32; 4], "a rectangle", rect, |writer, value| writer.numbers(value);
}

impl Crosses for Moment {
    const WHAT: &'static str = "a moment of what was done";

    fn put(&self, writer: &mut Writer) {
        writer.u32(self.edits).u32(self.acts);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        super::moment(reader)
    }
}

impl<T: Crosses> Crosses for Option<T> {
    const WHAT: &'static str = T::WHAT;

    fn put(&self, writer: &mut Writer) {
        writer.bool(self.is_some());
        if let Some(value) = self {
            value.put(writer);
        }
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok(if reader.bool(T::WHAT)? {
            Some(T::take(reader)?)
        } else {
            None
        })
    }
}

impl<T: Crosses> Crosses for Vec<T> {
    const WHAT: &'static str = T::WHAT;

    fn put(&self, writer: &mut Writer) {
        writer.usize(self.len());
        for value in self {
            value.put(writer);
        }
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        reader.list(T::WHAT, T::take)
    }
}

impl<A: Crosses, B: Crosses> Crosses for (A, B) {
    const WHAT: &'static str = A::WHAT;

    fn put(&self, writer: &mut Writer) {
        self.0.put(writer);
        self.1.put(writer);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok((A::take(reader)?, B::take(reader)?))
    }
}
