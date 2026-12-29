//! The two ends of a message: [`Writer`] appends fixed-width fields, [`Reader`] takes them back and refuses.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_syntax::ObjectId;
use viewer_core::DocumentId;

use super::error::ProtocolError;
use super::frame::as_u64;
use super::{MOST_DRAWN, MOST_LISTED, RESERVE};

/// Appends fields to a message.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    out: Vec<u8>,
}

impl Writer {
    /// An empty message.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// An empty message with room for a question that states a number or two, which is nearly every
    /// one: a buffer that grew by itself was allocated twice for a page's frame (ADR 11197).
    pub(crate) fn of_a_few_bytes() -> Self {
        Self {
            out: Vec::with_capacity(32),
        }
    }

    /// What has been written.
    pub(crate) fn finish(self) -> Vec<u8> {
        self.out
    }

    /// How many bytes have been written so far.
    ///
    /// Exists for [`display_list`](super::display_list)'s budget: an encoder that is going to be compared against a
    /// number can stop at it, and stopping needs the running total. See
    /// [`display_list::Uncodable::TooLarge`](super::display_list::Uncodable::TooLarge).
    pub(super) fn len(&self) -> usize {
        self.out.len()
    }

    /// Puts another message's bytes on the end of this one.
    ///
    /// Exists for [`display_list`](super::display_list), whose *tables* have to precede the command stream that
    /// indexes into them while the interning that fills those tables happens as the commands
    /// are written. So the commands go into a second writer and arrive here, once.
    pub(super) fn append(&mut self, other: &Self) -> &mut Self {
        self.out.extend_from_slice(&other.out);
        self
    }

    pub(super) fn u8(&mut self, value: u8) -> &mut Self {
        self.out.push(value);
        self
    }

    pub(super) fn u32(&mut self, value: u32) -> &mut Self {
        self.out.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// A machine-word count, as a fixed 64 bits.
    ///
    /// Fixed width and not `usize`: the two sides of this pipe are the same build today and a
    /// format whose field widths depend on the pointer size is one that stops being true the day
    /// they are not.
    pub(super) fn usize(&mut self, value: usize) -> &mut Self {
        self.out.extend_from_slice(&as_u64(value).to_be_bytes());
        self
    }

    pub(super) fn i64(&mut self, value: i64) -> &mut Self {
        self.out.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub(super) fn u64(&mut self, value: u64) -> &mut Self {
        self.out.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// A save's number, seven bits to a byte and the lowest first, each byte but the last with its top
    /// bit set (ADR 10618). A count from one, so it is a byte or two where a fixed width is eight.
    pub(super) fn save(&mut self, save: viewer_core::SaveNumber) -> &mut Self {
        let mut left = save.get();
        loop {
            let [low, ..] = (left & 0x7F).to_le_bytes();
            left >>= 7;
            if left == 0 {
                return self.u8(low);
            }
            self.u8(low | 0x80);
        }
    }

    /// An `f64` as its bits, for [`Writer::f32`]'s reason.
    pub(super) fn f64(&mut self, value: f64) -> &mut Self {
        self.out.extend_from_slice(&value.to_bits().to_be_bytes());
        self
    }

    /// An `f32` as its bits.
    ///
    /// Bits rather than a decimal spelling, because a coordinate that made a round trip through
    /// text would be a different number on the other side and this boundary carries geometry a
    /// host draws with.
    pub(super) fn f32(&mut self, value: f32) -> &mut Self {
        self.out.extend_from_slice(&value.to_bits().to_be_bytes());
        self
    }

    pub(super) fn bool(&mut self, value: bool) -> &mut Self {
        self.u8(u8::from(value))
    }

    pub(super) fn bytes(&mut self, value: &[u8]) -> &mut Self {
        self.usize(value.len());
        self.out.extend_from_slice(value);
        self
    }

    pub(super) fn str(&mut self, value: &str) -> &mut Self {
        self.bytes(value.as_bytes())
    }

    pub(super) fn option_str(&mut self, value: Option<&str>) -> &mut Self {
        match value {
            Some(text) => self.u8(1).str(text),
            None => self.u8(0),
        }
    }

    pub(super) fn option_bytes(&mut self, value: Option<&[u8]>) -> &mut Self {
        match value {
            Some(bytes) => self.u8(1).bytes(bytes),
            None => self.u8(0),
        }
    }

    pub(super) fn option_f32(&mut self, value: Option<f32>) -> &mut Self {
        match value {
            Some(number) => self.u8(1).f32(number),
            None => self.u8(0),
        }
    }

    pub(super) fn option_i64(&mut self, value: Option<i64>) -> &mut Self {
        match value {
            Some(number) => self.u8(1).i64(number),
            None => self.u8(0),
        }
    }

    pub(super) fn option_usize(&mut self, value: Option<usize>) -> &mut Self {
        match value {
            Some(number) => self.u8(1).usize(number),
            None => self.u8(0),
        }
    }

    pub(super) fn option_bool(&mut self, value: Option<bool>) -> &mut Self {
        match value {
            Some(flag) => self.u8(1).bool(flag),
            None => self.u8(0),
        }
    }

    pub(super) fn option_object(&mut self, value: Option<ObjectId>) -> &mut Self {
        match value {
            Some(object) => {
                self.u8(1);
                self.object(object)
            }
            None => self.u8(0),
        }
    }

    /// A fixed-length run of coordinates: a colour's three, a rectangle's four.
    pub(super) fn numbers(&mut self, values: &[f32]) -> &mut Self {
        for value in values {
            self.f32(*value);
        }
        self
    }

    pub(super) fn option_numbers(&mut self, values: Option<&[f32]>) -> &mut Self {
        match values {
            Some(values) => {
                self.u8(1);
                self.numbers(values)
            }
            None => self.u8(0),
        }
    }

    pub(super) fn strings(&mut self, values: &[String]) -> &mut Self {
        self.usize(values.len());
        for value in values {
            self.str(value);
        }
        self
    }

    pub(super) fn point(&mut self, (x, y): (f32, f32)) -> &mut Self {
        self.f32(x).f32(y)
    }

    pub(super) fn quad(&mut self, quad: [f32; 8]) -> &mut Self {
        for value in quad {
            self.f32(value);
        }
        self
    }

    pub(super) fn document(&mut self, document: DocumentId) -> &mut Self {
        self.u64(document.0)
    }

    pub(super) fn object(&mut self, object: ObjectId) -> &mut Self {
        self.u32(object.number).u32(u32::from(object.generation))
    }
}

/// Reads fields from a message, refusing rather than defaulting.
#[derive(Debug)]
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
    /// What the lists of the message have taken so far.
    taken: Taken,
}

/// How many bytes of this process's memory the lists of one message take, as far as it is read.
#[derive(Debug, Clone, Copy, Default)]
struct Taken {
    /// Everything but the marks, held to [`MOST_LISTED`].
    listed: usize,
    /// The marks of its display lists, held to [`MOST_DRAWN`].
    drawn: usize,
}

/// One element of a list, as [`Reader::each`] counts it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Element {
    /// The fewest bytes one takes on the wire.
    least: usize,
    /// The bytes one takes here, beside what a list inside it is counted for.
    here: usize,
    /// Whether it is a display list's.
    drawn: bool,
}

impl Element {
    /// A `T` of at least one byte, as every element of every list is.
    pub(super) const fn of<T>() -> Self {
        Self {
            least: 1,
            here: size_of::<T>(),
            drawn: false,
        }
    }

    /// A `T` of a display list, at least `least` bytes on the wire.
    pub(super) const fn drawn<T>(least: usize) -> Self {
        Self {
            drawn: true,
            ..Self::of::<T>().at_least(least)
        }
    }

    /// The same, at least `least` bytes on the wire.
    pub(super) const fn at_least(self, least: usize) -> Self {
        Self { least, ..self }
    }

    /// The same, with a `B` made beside each: what an `Arc` shares, or an entry kept for a later list.
    pub(super) const fn beside<B>(self) -> Self {
        Self {
            here: self.here.saturating_add(size_of::<B>()),
            ..self
        }
    }
}

/// What an `Arc` puts in front of what it shares.
pub(super) type Counts = [usize; 2];

impl<'a> Reader<'a> {
    /// A reader over a whole message.
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            rest: bytes,
            taken: Taken::default(),
        }
    }

    /// Reads a message inside this one, with what its lists take counted against the same bound.
    pub(super) fn inside<T>(
        &mut self,
        bytes: &'a [u8],
        read: impl FnOnce(&mut Self) -> Result<T, ProtocolError>,
    ) -> Result<T, ProtocolError> {
        let mut inner = Self {
            rest: bytes,
            taken: self.taken,
        };
        let out = read(&mut inner);
        self.taken = inner.taken;
        out
    }

    /// Counts a list of `count` elements against the message's bound for its kind.
    fn takes(
        &mut self,
        what: &'static str,
        count: usize,
        element: Element,
    ) -> Result<(), ProtocolError> {
        let (taken, most) = if element.drawn {
            (&mut self.taken.drawn, MOST_DRAWN)
        } else {
            (&mut self.taken.listed, MOST_LISTED)
        };
        *taken = taken.saturating_add(count.saturating_mul(element.here));
        if *taken > most {
            return Err(ProtocolError::TooMuch { what, most });
        }
        Ok(())
    }

    /// What the marks read so far were counted as, for a test that holds it to what they are charged
    /// where they are made.
    #[cfg(test)]
    pub(in crate::protocol) const fn drawn(&self) -> usize {
        self.taken.drawn
    }

    /// How many bytes are still unread.
    ///
    /// The denominator of every "is this count a length or a claim?" question, which is why it
    /// is exposed rather than each check reaching for the field.
    pub(super) fn remaining(&self) -> usize {
        self.rest.len()
    }

    /// The bytes still unread, so that a caller can name the bytes one read consumed: what was
    /// unread before it, short of what is unread after (`display_list`'s cross-frame sharing,
    /// ADR 4289).
    pub(super) fn unread(&self) -> &'a [u8] {
        self.rest
    }

    /// Refuses unless everything was consumed.
    pub(super) fn end(&self, what: &'static str) -> Result<(), ProtocolError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(ProtocolError::Trailing {
                what,
                left: self.rest.len(),
            })
        }
    }

    fn take(&mut self, count: usize, what: &'static str) -> Result<&'a [u8], ProtocolError> {
        let (head, tail) = self
            .rest
            .split_at_checked(count)
            .ok_or(ProtocolError::Truncated { what })?;
        self.rest = tail;
        Ok(head)
    }

    pub(super) fn u8(&mut self, what: &'static str) -> Result<u8, ProtocolError> {
        self.take(1, what)?
            .first()
            .copied()
            .ok_or(ProtocolError::Truncated { what })
    }

    // `take` answers exactly the width asked for, so each `try_into` below refuses only for a
    // slice of another length, which it never is.
    pub(super) fn u32(&mut self, what: &'static str) -> Result<u32, ProtocolError> {
        let bytes: [u8; 4] = self
            .take(4, what)?
            .try_into()
            .map_err(|_| ProtocolError::Truncated { what })?;
        Ok(u32::from_be_bytes(bytes))
    }

    pub(super) fn u64(&mut self, what: &'static str) -> Result<u64, ProtocolError> {
        let bytes: [u8; 8] = self
            .take(8, what)?
            .try_into()
            .map_err(|_| ProtocolError::Truncated { what })?;
        Ok(u64::from_be_bytes(bytes))
    }

    /// What [`Writer::save`] writes. A number has one spelling: one of more bytes than it needs, or of
    /// more bits than it has, is refused rather than read as the number it may stand for.
    pub(super) fn save(&mut self) -> Result<viewer_core::SaveNumber, ProtocolError> {
        const WHAT: &str = "a save's number";
        let refused = |why| ProtocolError::Unbuildable { what: WHAT, why };
        let mut number = 0_u64;
        for place in 0..u64::BITS.div_ceil(7) {
            let byte = self.u8(WHAT)?;
            let bits = u64::from(byte & 0x7F);
            let shift = place.saturating_mul(7);
            let placed = bits << shift;
            if placed >> shift != bits {
                return Err(refused("it is past the greatest number there is"));
            }
            number |= placed;
            if byte & 0x80 == 0 {
                if bits == 0 && place > 0 {
                    return Err(refused("it is written longer than it need be"));
                }
                return Ok(viewer_core::SaveNumber::new(number));
            }
        }
        Err(refused("it does not end"))
    }

    pub(super) fn i64(&mut self, what: &'static str) -> Result<i64, ProtocolError> {
        let bytes: [u8; 8] = self
            .take(8, what)?
            .try_into()
            .map_err(|_| ProtocolError::Truncated { what })?;
        Ok(i64::from_be_bytes(bytes))
    }

    /// A count, refused where this machine cannot hold it.
    pub(super) fn usize(&mut self, what: &'static str) -> Result<usize, ProtocolError> {
        let value = self.u64(what)?;
        // Past a `usize`'s width is the one refusal; no message holds that many bytes.
        usize::try_from(value).map_err(|_| ProtocolError::Overlong {
            what,
            claimed: usize::MAX,
            available: self.rest.len(),
        })
    }

    /// How many pages a document has: at most what the reader in the worker reads one as having,
    /// so a count past it is no honest worker's (ADR 9570).
    pub(super) fn pages(&mut self, what: &'static str) -> Result<usize, ProtocolError> {
        let claimed = self.usize(what)?;
        let most = pdf_model::page::MOST_PAGES;
        if claimed > most {
            return Err(ProtocolError::Impossible {
                what,
                claimed,
                most,
            });
        }
        Ok(claimed)
    }

    pub(super) fn f32(&mut self, what: &'static str) -> Result<f32, ProtocolError> {
        Ok(f32::from_bits(self.u32(what)?))
    }

    pub(super) fn f64(&mut self, what: &'static str) -> Result<f64, ProtocolError> {
        Ok(f64::from_bits(self.u64(what)?))
    }

    pub(super) fn bool(&mut self, what: &'static str) -> Result<bool, ProtocolError> {
        match self.u8(what)? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            }),
        }
    }

    /// A length-prefixed byte string, checked against what is left before it is taken.
    pub(super) fn bytes(&mut self, what: &'static str) -> Result<&'a [u8], ProtocolError> {
        let claimed = self.usize(what)?;
        if claimed > self.rest.len() {
            return Err(ProtocolError::Overlong {
                what,
                claimed,
                available: self.rest.len(),
            });
        }
        self.take(claimed, what)
    }

    /// A length-prefixed byte string, copied out, refusing rather than aborting where there is
    /// no room for the copy.
    ///
    /// **The one shape of allocation on this boundary whose size the *other side* chose**, and
    /// therefore the one that is a `try_reserve`. Everything else here is sized by the work — a
    /// display list, a page's pixels — and is bounded where that work is bounded. A document's
    /// bytes, a saved file, an attachment and a raster all arrive through this.
    pub(super) fn owned_bytes(&mut self, what: &'static str) -> Result<Vec<u8>, ProtocolError> {
        let bytes = self.bytes(what)?;
        let mut out = Vec::new();
        // The length is the message's own, so the capacity cannot overflow: the allocator's
        // refusal is the one left, which `NoRoom` names.
        out.try_reserve_exact(bytes.len())
            .map_err(|_| ProtocolError::NoRoom {
                what,
                bytes: bytes.len(),
            })?;
        out.extend_from_slice(bytes);
        Ok(out)
    }

    pub(super) fn string(&mut self, what: &'static str) -> Result<String, ProtocolError> {
        let bytes = self.owned_bytes(what)?;
        String::from_utf8(bytes).map_err(|error| ProtocolError::NotText {
            what,
            cause: error.utf8_error(),
        })
    }

    pub(super) fn option_string(
        &mut self,
        what: &'static str,
    ) -> Result<Option<String>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.string(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_bytes(
        &mut self,
        what: &'static str,
    ) -> Result<Option<Vec<u8>>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.owned_bytes(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_f32(&mut self, what: &'static str) -> Result<Option<f32>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.f32(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_i64(&mut self, what: &'static str) -> Result<Option<i64>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.i64(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_usize(
        &mut self,
        what: &'static str,
    ) -> Result<Option<usize>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.usize(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_bool(
        &mut self,
        what: &'static str,
    ) -> Result<Option<bool>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.bool(what)?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn option_object(
        &mut self,
        what: &'static str,
    ) -> Result<Option<ObjectId>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.object(what)?))
        } else {
            Ok(None)
        }
    }

    /// A colour's three components.
    pub(super) fn colour(&mut self, what: &'static str) -> Result<[f32; 3], ProtocolError> {
        Ok([self.f32(what)?, self.f32(what)?, self.f32(what)?])
    }

    pub(super) fn option_colour(
        &mut self,
        what: &'static str,
    ) -> Result<Option<[f32; 3]>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.colour(what)?))
        } else {
            Ok(None)
        }
    }

    /// A rectangle's four numbers, in the order the file states them.
    pub(super) fn rect(&mut self, what: &'static str) -> Result<[f32; 4], ProtocolError> {
        Ok([
            self.f32(what)?,
            self.f32(what)?,
            self.f32(what)?,
            self.f32(what)?,
        ])
    }

    pub(super) fn option_rect(
        &mut self,
        what: &'static str,
    ) -> Result<Option<[f32; 4]>, ProtocolError> {
        if self.bool(what)? {
            Ok(Some(self.rect(what)?))
        } else {
            Ok(None)
        }
    }

    /// Reads a count and, that many times, one element of a list: **the one loop over a count the
    /// other side chose**, so a list that does not come through here has no bound
    /// (`every_list_goes_through_the_one_reader` reads this module's sources for one, ADR 10444).
    ///
    /// **Two bounds, both held before an element is read.** The bytes left must hold `count` of the
    /// smallest the element can be, or the count is a claim rather than a length. And what the
    /// elements take here is counted over the whole message ([`Element`], [`Taken`]): an element of a few
    /// bytes on the wire is a structure of hundreds here, so a message well under [`MAX_MESSAGE`]
    /// could still be more than the machine has.
    ///
    /// `read` is given the reader, and answers nothing: [`Self::list`] and [`Self::table`] collect,
    /// and a caller that builds something else out of its elements counts what that something takes.
    ///
    /// [`MAX_MESSAGE`]: confined_transport::frame::MAX_MESSAGE
    pub(super) fn each(
        &mut self,
        what: &'static str,
        element: Element,
        read: impl FnMut(&mut Self) -> Result<(), ProtocolError>,
    ) -> Result<usize, ProtocolError> {
        let count = self.usize(what)?;
        self.run(what, count, element, read)?;
        Ok(count)
    }

    /// [`Self::each`] of a `count` already read, for a list that states it in another width.
    pub(super) fn run(
        &mut self,
        what: &'static str,
        count: usize,
        element: Element,
        mut read: impl FnMut(&mut Self) -> Result<(), ProtocolError>,
    ) -> Result<(), ProtocolError> {
        let claimed = count.saturating_mul(element.least);
        if claimed > self.rest.len() {
            return Err(ProtocolError::Overlong {
                what,
                claimed,
                available: self.rest.len(),
            });
        }
        self.takes(what, count, element)?;
        for _ in 0..count {
            read(self)?;
        }
        Ok(())
    }

    /// [`Self::run`] into a list.
    pub(super) fn collected<T>(
        &mut self,
        what: &'static str,
        count: usize,
        element: Element,
        mut read: impl FnMut(&mut Self) -> Result<T, ProtocolError>,
    ) -> Result<Vec<T>, ProtocolError> {
        let mut out = Vec::new();
        self.run(what, count, element, |reader| {
            if out.len() == out.capacity() {
                grow(&mut out, what, count)?;
            }
            out.push(read(reader)?);
            Ok(())
        })?;
        Ok(out)
    }

    /// A length-prefixed list, read one element at a time.
    pub(super) fn list<T>(
        &mut self,
        what: &'static str,
        element: impl FnMut(&mut Self) -> Result<T, ProtocolError>,
    ) -> Result<Vec<T>, ProtocolError> {
        self.table(what, Element::of::<T>(), element)
    }

    /// [`Self::list`] of elements counted as `counted` says.
    pub(super) fn table<T>(
        &mut self,
        what: &'static str,
        counted: Element,
        element: impl FnMut(&mut Self) -> Result<T, ProtocolError>,
    ) -> Result<Vec<T>, ProtocolError> {
        let count = self.usize(what)?;
        self.collected(what, count, counted, element)
    }

    /// [`Self::list`] of a thing there are never more than `most` of.
    pub(super) fn list_of_at_most<T>(
        &mut self,
        what: &'static str,
        most: usize,
        element: impl FnMut(&mut Self) -> Result<T, ProtocolError>,
    ) -> Result<Vec<T>, ProtocolError> {
        let claimed = self.usize(what)?;
        if claimed > most {
            return Err(ProtocolError::Impossible {
                what,
                claimed,
                most,
            });
        }
        self.collected(what, claimed, Element::of::<T>(), element)
    }

    pub(super) fn strings(&mut self, what: &'static str) -> Result<Vec<String>, ProtocolError> {
        self.list(what, |reader| reader.string(what))
    }

    pub(super) fn point(&mut self, what: &'static str) -> Result<(f32, f32), ProtocolError> {
        Ok((self.f32(what)?, self.f32(what)?))
    }

    pub(super) fn quad(&mut self, what: &'static str) -> Result<[f32; 8], ProtocolError> {
        let mut quad = [0.0; 8];
        for value in &mut quad {
            *value = self.f32(what)?;
        }
        Ok(quad)
    }

    pub(super) fn document(&mut self, what: &'static str) -> Result<DocumentId, ProtocolError> {
        Ok(DocumentId(self.u64(what)?))
    }

    pub(super) fn object(&mut self, what: &'static str) -> Result<ObjectId, ProtocolError> {
        let number = self.u32(what)?;
        let stated = self.u32(what)?;
        let generation = u16::try_from(stated).map_err(|_| ProtocolError::Unrecognised {
            what: "a generation number",
            value: stated,
        })?;
        Ok(ObjectId::new(number, generation))
    }
}

/// Makes room in `out`, which is full, for more of the `count` elements it is to hold.
///
/// It doubles from [`RESERVE`], so a count that lies costs what was sent and not what was claimed, and
/// never past `count`, so a list read whole takes what [`Reader::run`] counted for it. While it moves,
/// the smaller one stands beside it.
fn grow<T>(out: &mut Vec<T>, what: &'static str, count: usize) -> Result<(), ProtocolError> {
    let more = out.len().max(RESERVE).min(count.saturating_sub(out.len()));
    out.try_reserve_exact(more)
        .map_err(|_| ProtocolError::NoRoom {
            what,
            bytes: more.saturating_mul(size_of::<T>()),
        })
}

/// Reads a length-prefixed run of quadrilaterals.
pub(super) fn read_quads(
    reader: &mut Reader<'_>,
    what: &'static str,
) -> Result<Vec<[f32; 8]>, ProtocolError> {
    reader.list(what, |reader| reader.quad(what))
}
