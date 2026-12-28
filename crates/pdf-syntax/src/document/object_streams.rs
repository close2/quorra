//! §7.5.7: the objects stored inside an object stream, and their entry into a rebuilt table.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::extents::refers_to_nothing_read;
use super::objects::{chain_cut, defined_at};
use super::{
    CompressedRecovery, Document, MAX_REFERENCE_DEPTH, RECOVERY_DECODE_BUDGET, read, write,
};
use crate::object::{Dictionary, Object, ObjectId};
use crate::parser::Parser;
use crate::repair::{self, Site};
use crate::xref::Location;

/// ISO 32000-2 §7.5.7's header: the `(object number, relative offset)` pairs an object stream
/// begins with.
///
/// > N pairs of integers separated by white-space, where the first integer in each pair shall
/// > represent the object number of a compressed object and the second integer shall represent
/// > the byte offset in the decoded stream of that object, relative to the first object stored in
/// > the object stream, the offset for which is the value of the stream's First entry.
///
/// Bounded by `count`, which is Table 16's `/N`, and **not** by `/First`: that entry is "\[t]he
/// byte offset in the decoded stream of the first compressed object", so a producer that leaves
/// white-space between the last pair and the first object gives a prefix whose tail is the
/// object's own bytes, and reading on takes integers out of them. Stops early where the decoded
/// prefix runs out mid-header, which is what a damaged stream leaves — the pairs it did carry are
/// whole, and how many it did not is `/N` minus what came back.
///
/// `None` for a stream whose `/N` is past [`crate::xref::MAX_XREF_ENTRIES`]: its members are
/// objects of the file, and the file may hold no more than that budget between all its sections,
/// so such a stream is refused whole, as an undecodable one is, rather than read up to a cut that
/// would decide which members exist (ADR 3257).
fn object_stream_pairs(data: &[u8], first: usize, count: i64) -> Option<(Vec<(u32, usize)>, bool)> {
    if usize::try_from(count).is_ok_and(|count| count > crate::xref::MAX_XREF_ENTRIES) {
        return None;
    }
    // A header shorter than `/First` reads as damaged, which `expand_object_stream` records as
    // `OBJECT_STREAM_HEADER`.
    let mut header = crate::lexer::Lexer::new(data.get(..first).unwrap_or_default());
    let mut pairs = Vec::new();
    let mut damaged = false;
    for _ in 0..count.max(0) {
        let (Some(crate::Token::Integer(number)), Some(crate::Token::Integer(at))) =
            (header.next_token(), header.next_token())
        else {
            damaged = true;
            break;
        };
        if let (Ok(number), Ok(at)) = (u32::try_from(number), usize::try_from(at)) {
            pairs.push((number, at));
        } else {
            damaged = true;
        }
    }
    // §7.5.7: "The byte offsets shall be in increasing order."
    damaged |= pairs.windows(2).any(|pair| match pair {
        [(_, before), (_, after)] => after <= before,
        _ => false,
    });
    Some((pairs, damaged))
}

/// What an object holds as an object stream ([`Document::packed_at`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packed {
    /// It is none, or does not parse.
    NotAnObjectStream,
    /// It is one, or may be, and which objects it holds was not read.
    Unread,
    /// The objects of these numbers.
    Holding {
        /// Their numbers.
        numbers: BTreeSet<u32>,
        /// How many bytes were read for them, the stream's data and what it decodes to.
        read: usize,
    },
}

impl Packed {
    /// Whether a stream with the dictionary `dict` may be an object stream: its `/Type` says so, or it
    /// states Table 16's `/N` and `/First`, whatever its `/Type` is written as.
    #[must_use]
    pub fn may_be_in(dict: &Dictionary) -> bool {
        dict.get("N").is_some() && dict.get("First").is_some()
            || dict
                .get("Type")
                .and_then(Object::as_name)
                .is_some_and(|name| name == &"ObjStm")
    }
}

/// Why an object stream the table locates holds no object any entry can reach.
///
/// Recorded beside the expanded streams, once per stream, because each is a fact about the
/// stream's bytes that the next entry naming it would find again at the same cost: the decoded-data
/// cache keeps no stream past [`super::DECODED_BUDGET`], so without the record each of up to
/// [`crate::xref::MAX_XREF_ENTRIES`] type 2 entries into one stream that inflates to
/// [`crate::Limits::max_stream_len`] and then fails decoded it anew (review 2307 S06, ADR 3950).
/// The repairs each failure logs are logged on the first reading, which is the one that sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExpansionFailure {
    /// The object at the table's offset does not parse, or is not a stream.
    NotAStream,
    /// The stream's filter chain refused (`STREAM_DATA_UNDECODABLE` where it is the file's).
    Undecodable,
    /// Table 16's required `/First` is absent or not a non-negative integer.
    NoFirst,
    /// The header is refused whole: an `/N` past the entry budget ([`object_stream_pairs`]).
    HeaderRefused,
}

/// What one object stream number came to: its objects, or why there are none.
pub(super) type Expansion = Result<Arc<BTreeMap<u32, Object>>, ExpansionFailure>;

/// How many object streams reading one takes, itself among them, or that none may be read for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    /// It and the streams it needs, those that they need, and so on: the longest such row.
    Streams(usize),
    /// It needs itself, or a stream that does, and what its dictionary names in an object stream is
    /// read as null.
    Itself,
    /// It needs more streams than are followed, and is read as one that needs itself is.
    TooMany,
}

/// An object stream that has been read, as the document keeps it.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    /// What it came to.
    objects: Expansion,
    /// What it took to read it.
    needs: Needs,
}

/// An object stream one thread is reading now.
#[derive(Debug)]
pub(super) struct StreamUnderWay {
    /// Its object number.
    number: u32,
    /// What it needs, as far as its reading has come.
    needs: Needs,
    /// Whether it is read a second time, with nothing read out of an object stream for it.
    is_read_alone: bool,
}

/// An object stream decoded, with the entries of Table 16 that say where its members stand.
struct Decoded {
    /// Its identifier, which its repairs are recorded under.
    id: ObjectId,
    /// Its data, and whether that stops short.
    data: crate::filter::Decoded,
    /// Table 16's `/N`, zero where it states no integer.
    count: i64,
    /// Table 16's `/First`.
    first: usize,
}

impl Document {
    /// The bytes this document's object streams came to when they were decoded for their members,
    /// each counted when it is.
    ///
    /// The members are kept for as long as the document is, so this is what says that reading many
    /// objects of a file held decoded has come to more than a caller means to hold.
    #[must_use]
    pub fn bytes_expanded(&self) -> usize {
        self.bytes_expanded.load(Ordering::Relaxed)
    }

    /// Expands an object stream into its contained objects.
    ///
    /// `None` where the stream holds no object any entry can reach; a failure past the table's
    /// location is remembered as its [`ExpansionFailure`], so it is reached once.
    ///
    /// # A stream that needs itself
    ///
    /// An object stream's dictionary may name members of other object streams: ISO 32000-2 §7.5.7
    /// forbids it of the `/Length` alone. Where such a member stands in the stream itself, or in one
    /// that needs this one in turn, no reading of either is first, and which value each member
    /// had would be a matter of which was asked for before the other. So **a stream that needs
    /// itself, or needs one that does, is read with null for everything its dictionary names in
    /// an object stream**, which is what §7.3.10 gives a reference that leads to no object, and
    /// every other stream with the values the file states. Whether a stream is one of those is a
    /// fact about the file, so its members read one way (ADR 10090).
    ///
    /// A stream that needs a row of more than [`MAX_REFERENCE_DEPTH`] streams, itself counted, is
    /// read so too, and the bound recorded.
    pub(super) fn expand_object_stream(&self, number: u32) -> Option<Arc<BTreeMap<u32, Object>>> {
        // not a repair: a failure is remembered as the refusal it was, and nothing stands in for
        // the objects; `expansion_of` logged the repair that names it.
        self.expanded(number)?.objects.ok()
    }

    /// Whether this document has read an object stream that needs itself to be read, or more
    /// object streams than are followed ([`Self::get`] reads either one way, and another program
    /// may read it another).
    #[must_use]
    pub fn has_circular_object_streams(&self) -> bool {
        read(&self.expanded_streams)
            .values()
            .any(|kept| !matches!(kept.needs, Needs::Streams(_)))
    }

    /// The object `id` names, where this thread is reading an object stream that asks for it and
    /// it stands in one; `None` where it is [`Self::get`]'s to answer as any other.
    ///
    /// The object cache is passed over: what it holds does not say what the stream under way
    /// comes to need.
    pub(super) fn member_needed_by_a_stream(&self, id: ObjectId) -> Option<Object> {
        let Some(Location::InStream { stream, .. }) = self.xref.location(id.number) else {
            return None;
        };
        read(&self.loading)
            .mine()
            .filter(|reading| !reading.streams.is_empty())?;
        // not a repair: §7.3.10's null for a reference that leads back to where it stands, which
        // is recorded once for the stream (`expanded`).
        let Some(kept) = self.expanded(stream) else {
            return Some(Object::Null);
        };
        let Ok(objects) = kept.objects else {
            self.record_repair(&repair::OBJECT_STREAM_UNREADABLE, Site::Object(id));
            return Some(Object::Null);
        };
        // not a repair: `member_of` has recorded the member the stream does not hold.
        let member = self.member_of(&objects, id).unwrap_or(Object::Null);
        Some(defined_at(0, id, member))
    }

    /// Object stream `number` as it is kept, read now where it is not; `None` where a stream this
    /// thread is reading asks for it and may not have it ([`Self::expand_object_stream`]).
    fn expanded(&self, number: u32) -> Option<Kept> {
        let row = self.may_be_needed(number)?;
        let kept = read(&self.expanded_streams).get(&number).cloned();
        let kept = match kept {
            Some(kept) => kept,
            None if row >= MAX_REFERENCE_DEPTH => {
                self.give_up_the_row();
                return None;
            }
            None => {
                let (objects, needs) = self.in_one_reading(number, Self::expansion_of)?;
                write(&self.expanded_streams)
                    .entry(number)
                    .or_insert(Kept { objects, needs })
                    .clone()
            }
        };
        if row > 0 {
            match kept.needs {
                needs @ (Needs::Itself | Needs::TooMany) => {
                    self.lead_back(needs);
                    return None;
                }
                Needs::Streams(more) if row.saturating_add(more) > MAX_REFERENCE_DEPTH => {
                    self.give_up_the_row();
                    return None;
                }
                Needs::Streams(more) => self.need(more),
            }
        }
        Some(kept)
    }

    /// How many streams this thread is reading, each for the one before, where the last of them
    /// may need stream `number`. Where `number` is one of them, all of them need themselves or
    /// one that does.
    fn may_be_needed(&self, number: u32) -> Option<usize> {
        let mut loading = write(&self.loading);
        let Some(reading) = loading.mine_mut() else {
            return Some(0);
        };
        let is_alone = reading
            .streams
            .last()
            .is_some_and(|under_way| under_way.is_read_alone);
        if reading.is_given_up || is_alone {
            return None;
        }
        if reading.streams.iter().any(|other| other.number == number) {
            for under_way in &mut reading.streams {
                under_way.needs = Needs::Itself;
            }
            return None;
        }
        Some(reading.streams.len())
    }

    /// Applies `change` to what this thread is reading.
    fn to_the_reading(&self, change: impl FnOnce(&mut super::objects::Reading)) {
        if let Some(reading) = write(&self.loading).mine_mut() {
            change(reading);
        }
    }

    /// Every stream this thread is reading needs one that `needs` itself or too many.
    fn lead_back(&self, needs: Needs) {
        self.to_the_reading(|reading| {
            for under_way in &mut reading.streams {
                under_way.needs = needs;
            }
        });
    }

    /// The last stream this thread is reading needs one that takes `more` of them.
    fn need(&self, more: usize) {
        self.to_the_reading(|reading| {
            if let Some(under_way) = reading.streams.last_mut()
                && let Needs::Streams(so_far) = &mut under_way.needs
            {
                *so_far = (*so_far).max(more.saturating_add(1));
            }
        });
    }

    /// The first stream this thread is reading needs a longer row of them than is followed. It is
    /// the only one of which that is known, so the others are left without an answer.
    fn give_up_the_row(&self) {
        let mut first = None;
        self.to_the_reading(|reading| {
            reading.is_given_up = true;
            if let Some(under_way) = reading.streams.first_mut() {
                under_way.needs = Needs::TooMany;
                first = Some(under_way.number);
            }
        });
        if let Some(first) = first {
            self.record_cut(chain_cut(ObjectId::new(first, 0)));
        }
    }

    /// What `reading` makes of object stream `number`, with what that took.
    ///
    /// `reading` answers `None` where the stream turns out to need itself, and is then asked again
    /// with nothing read out of an object stream. `None` where the row it stands in was given up.
    fn in_one_reading<T>(
        &self,
        number: u32,
        reading: impl Fn(&Self, u32) -> Option<T>,
    ) -> Option<(T, Needs)> {
        self.begin_reading(number, false);
        let answer = reading(self, number);
        let needs = self.end_reading()?;
        if let (Some(answer), Needs::Streams(_)) = (answer, needs) {
            return Some((answer, needs));
        }
        // Too long a row is this reader's bound, and `give_up_the_row` recorded the cut.
        if needs != Needs::TooMany {
            self.record_repair(
                &repair::REFERENCE_CYCLE,
                Site::Object(ObjectId::new(number, 0)),
            );
        }
        self.begin_reading(number, true);
        let answer = reading(self, number);
        self.end_reading();
        answer.map(|answer| (answer, needs))
    }

    /// Puts object stream `number` on the row of those this thread is reading.
    fn begin_reading(&self, number: u32, is_read_alone: bool) {
        self.streams_under_way.fetch_add(1, Ordering::Relaxed);
        write(&self.loading).begun().streams.push(StreamUnderWay {
            number,
            needs: Needs::Streams(1),
            is_read_alone,
        });
    }

    /// Takes the last stream off that row and says what it needs, `None` where the row was given up
    /// and this is not the stream it was given up for.
    fn end_reading(&self) -> Option<Needs> {
        self.streams_under_way.fetch_sub(1, Ordering::Relaxed);
        let mut loading = write(&self.loading);
        let reading = loading.mine_mut()?;
        let ended = reading.streams.pop()?;
        let is_left_open = reading.is_given_up && !reading.streams.is_empty();
        if reading.streams.is_empty() {
            reading.is_given_up = false;
        }
        loading.forget_mine_if_over();
        (!is_left_open).then_some(ended.needs)
    }

    /// Object stream `number` decoded, or why it is not; `None` where it turned out to need itself.
    fn decoded_object_stream(&self, number: u32) -> Option<Result<Decoded, ExpansionFailure>> {
        let Some((id, object)) = self.object_stream_object(number) else {
            return Some(Err(ExpansionFailure::NotAStream));
        };
        let Some(stream) = object.as_stream() else {
            return Some(Err(ExpansionFailure::NotAStream));
        };
        // What the dictionary names is asked for before anything is decoded with it, so that a
        // stream that needs itself is decoded once.
        if !refers_to_nothing_read(&stream.dict) {
            for key in ["Length", "F", "N", "First"] {
                let _ = self.get_key(&stream.dict, key);
            }
            // not a repair: a chain Table 5 does not admit is refused, and recorded, by the decode
            // below.
            let _ = self.stated_chain(&stream.dict);
            if self.needs_itself() {
                return None;
            }
        }
        // The `StreamRefusal` was logged as its repair where it was met; what is remembered here
        // is only that this stream holds nothing, and nothing reads a cause back from the record.
        let Ok(decoded) = self.decoded_stream_data_reported(stream) else {
            return Some(Err(ExpansionFailure::Undecodable));
        };
        let count = self.get_key(&stream.dict, "N").as_integer();
        let first = self
            .get_key(&stream.dict, "First")
            .as_integer()
            .and_then(|value| usize::try_from(value).ok());
        // Table 16's `/N` and `/First` are required. An `/N` that is not an integer is read as 0.
        if count.is_none() || first.is_none() {
            self.record_repair(&repair::OBJECT_STREAM_HEADER, Site::Object(id));
        }
        Some(
            first
                .map(|first| Decoded {
                    id,
                    data: decoded,
                    count: count.unwrap_or(0),
                    first,
                })
                .ok_or(ExpansionFailure::NoFirst),
        )
    }

    /// Whether the stream this thread is reading turned out to need itself or too many, or its row
    /// was given up. Asked of a second reading, which needs nothing, the answer is no.
    fn needs_itself(&self) -> bool {
        read(&self.loading).mine().is_some_and(|reading| {
            reading.is_given_up
                || reading
                    .streams
                    .last()
                    .is_some_and(|under_way| !matches!(under_way.needs, Needs::Streams(_)))
        })
    }

    /// `data`, counted among [`Self::bytes_expanded`].
    fn counted_expanded<T: std::ops::Deref<Target = [u8]>>(&self, data: T) -> T {
        self.bytes_expanded.fetch_add(data.len(), Ordering::Relaxed);
        data
    }

    /// [`Self::expand_object_stream`]'s reading of object stream `number`; `None` where it turned
    /// out to need itself.
    fn expansion_of(&self, number: u32) -> Option<Expansion> {
        Some(
            self.decoded_object_stream(number)?
                .and_then(|stream| self.members_of(number, stream)),
        )
    }

    /// The members of object stream `number`, each parsed.
    fn members_of(&self, number: u32, stream: Decoded) -> Expansion {
        let Decoded {
            id: stream_id,
            data: decoded,
            count,
            first,
        } = stream;
        let data = self.counted_expanded(decoded.data);
        let header_repair = || {
            self.record_repair(&repair::OBJECT_STREAM_HEADER, Site::Object(stream_id));
        };
        let (pairs, header_damaged) =
            object_stream_pairs(&data, first, count).ok_or(ExpansionFailure::HeaderRefused)?;
        if header_damaged {
            header_repair();
        }

        // §7.5.7 states where each compressed object ends as well as where it begins — "[t]he
        // byte offsets shall be in increasing order", and NOTE 7 (2020): "processing of each
        // object in an object stream starts at the specified byte offset in the decompressed
        // stream and ends prior to the byte offset of the next object or when the end of stream
        // is encountered". So the *last* object's extent is stated by the end of the stream,
        // which a damaged decode has not reached, and every other object's by the next offset.
        let mut ends: Vec<usize> = pairs.iter().map(|&(_, relative)| relative).collect();
        ends.sort_unstable();

        let pair_count = pairs.len();
        let mut objects = BTreeMap::new();
        let mut lost = BTreeSet::new();
        let mut members_at: BTreeSet<usize> = BTreeSet::new();
        for (object_number, relative) in pairs {
            // §7.5.7's offsets "shall be in increasing order", so a second pair at an offset
            // already read names the same bytes under another number: one member, stated twice,
            // which the header's damage flag has already said. The first pair keeps the member
            // and the others are lost to damage rather than parsed again — a header of 2²³ pairs
            // at one offset would otherwise parse one member 2²³ times and hold every copy
            // (review 2490-N03, ADR 5561).
            if !members_at.insert(relative) {
                lost.insert(object_number);
                continue;
            }
            let start = first.saturating_add(relative);
            // The end this file states for this object: the next offset in increasing order, or
            // — for the last one — the end of the stream, which is only known where the decode
            // reached it. ADR 0366. Found by binary search in the sorted offsets, so a header of
            // N pairs costs N log N comparisons rather than N² (ADR 5561).
            let stated_end = ends
                .get(ends.partition_point(|&other| other <= relative))
                .map(|&next| first.saturating_add(next))
                // §7.4.2's error is met on the way to the end-of-data rather than in front of
                // it, so the end is known there and the parser judges the bytes (ADR 2438); a
                // deflate stream without its framing reached its own end too (ADR 3290).
                .or(
                    if decoded
                        .damage
                        .is_some_and(|damage| {
                            damage.stops_short() || damage == crate::Damage::CheckValue
                        })
                    {
                        None
                    } else {
                        Some(data.len())
                    },
                );
            // A prefix of an object stream is a smaller *collection* of whole objects, and an
            // object the prefix does not wholly carry is not one of them: a truncated token
            // parses — `/Length 12345` cut short is `/Length 123` — so reading it would put a
            // value the producer never wrote under a number the producer did. ADR 0366.
            let Some(extent) = stated_end
                .filter(|&end| start < end)
                .and_then(|end| data.get(..end))
            else {
                lost.insert(object_number);
                continue;
            };
            // The object ends where the next one begins, and the parser is given only the bytes
            // up to there: the 2020 edition requires no white-space between members, so `57` is
            // two objects when the second offset is 1, and a parser handed the rest of the
            // stream would read the first as `57` (ADR 3250).
            let mut parser = Parser::at(extent, start, self.limits);
            let parsed = parser.parse_object();
            self.record_repairs(parser.repairs().iter().copied(), 0, Some(stream_id));
            match parsed {
                Ok(parsed) => {
                    // §7.5.7: "An object in an object stream shall not consist solely of an
                    // object reference." Following it is §7.3.10's chain, which that clause's
                    // NOTE allows only outside an object stream; the member is kept and the
                    // departure recorded (ADR 9468).
                    if matches!(parsed, Object::Reference(_)) {
                        self.record_repair(
                            &repair::OBJECT_STREAM_MEMBER_A_REFERENCE,
                            Site::Object(ObjectId::new(object_number, 0)),
                        );
                    }
                    objects.insert(object_number, parsed);
                }
                // A member that does not parse is lost to damage as one the prefix does not
                // carry is: the stream names it, and this reader could not read it.
                Err(_) => {
                    lost.insert(object_number);
                }
            }
        }
        // The pairs a truncated header never carried are lost too, and `/N` is what says how
        // many there should have been (Table 16, "the number of indirect objects stored in the
        // stream"). Their object numbers are unknowable, so only the count is.
        let short_by = usize::try_from(count.max(0))
            .unwrap_or(0)
            .saturating_sub(pair_count);
        for &member in &lost {
            self.record_repair(
                &repair::OBJECT_STREAM_MEMBER_LOST,
                Site::Object(ObjectId::new(member, 0)),
            );
        }
        if short_by > 0 {
            header_repair();
        }
        if !lost.is_empty() || short_by > 0 {
            let mut record = write(&self.lost_to_damage);
            record.objects.extend(lost);
            record.unnamed = record.unnamed.saturating_add(short_by);
            record.streams.insert(number);
        }

        Ok(Arc::new(objects))
    }

    /// Where object stream `number` begins: the table's entry, or, for a number the table's
    /// unreadable sections declared and no section described, the object's own header (§7.3.10).
    ///
    /// The second is [`crate::XrefTable::declared_and_unread`]'s answer for an ordinary object,
    /// and an object stream is one: §7.5.7 forbids it inside another object stream, so it stands
    /// at the outermost level with a header of its own.
    fn object_stream_location(&self, number: u32) -> Option<Location> {
        self.xref.location(number).or_else(|| {
            if self.xref.declared_and_unread(number) {
                self.object_headers().location(number)
            } else {
                None
            }
        })
    }

    /// The object stream `number` names, read where the table locates it and only where its own
    /// header says it is that object.
    ///
    /// ISO 32000-2 §7.5.8.3's type 2 entry gives "\[t]he object number of the object stream in
    /// which this object is stored", and §7.3.10 makes the header an object's identity — so the
    /// object at the located offset is used only where its header names `number`, and otherwise
    /// the file's own headers are asked, as [`Self::load`] asks them for an ordinary object and
    /// logs it as `XREF_OFFSET_SEARCHED`. Taking whatever parsed there read another stream's
    /// members under this one's entries (review 2326 F04, ADR 4016).
    ///
    /// `None` where the stream's own entry is a type 2 entry: §7.5.7 forbids a stream in an
    /// object stream, and following one would be a route to unbounded recursion. The loss is
    /// logged where a member is asked for (`OBJECT_STREAM_UNREADABLE`).
    fn object_stream_object(&self, number: u32) -> Option<(ObjectId, Object)> {
        let Location::Offset(offset) = self.object_stream_location(number)? else {
            return None;
        };
        // The entry that leads here says what the stream is, so whether a file specification names
        // it too is not asked: that is a pass over every object, this stream's members among them.
        self.reached_as(
            &Object::Reference(ObjectId::new(number, 0)),
            super::StreamRole::Objects,
        );
        let found = match self.parse_at(offset) {
            Some(found) if found.id.number == number => Some(found),
            _ => self.load_by_header(ObjectId::new(number, 0), Self::parse_at),
        }
        .map(|found| (found.id, found.object));
        // Table 16's `/Type` "shall be ObjStm for an object stream": one that names another type
        // is that type's stream, and its data is no header of pairs. An absent `/Type` is read as
        // the entry says, because the entry is the file's statement that this is the stream.
        found.filter(|(_, object)| {
            object
                .as_stream()
                .and_then(|stream| stream.dict.get("Type"))
                .and_then(Object::as_name)
                .is_none_or(|name| name == &"ObjStm")
        })
    }

    /// The object numbers one object stream's header names, without parsing any of them.
    ///
    /// What a cross-reference entry needs is the *number*; the object itself is what
    /// [`Self::expand_object_stream`] reads when something asks for it. Reading them here would
    /// be the eager work `CLAUDE.md`'s startup rule forbids, and the difference is measured
    /// rather than assumed — see [`Self::recover_compressed_objects`].
    ///
    /// Returns the numbers in the order the header names them and how many decoded bytes were
    /// read to find that out.
    fn object_stream_members(&self, number: u32) -> Option<(Vec<u32>, usize)> {
        if let Some(cached) = read(&self.expanded_streams).get(&number) {
            // not a repair: a stream that failed to expand names no member here either.
            return cached
                .objects
                .as_ref()
                .ok()
                .map(|objects| (objects.keys().copied().collect(), 0));
        }
        let (members, _) = self.in_one_reading(number, |document, number| {
            Some(
                document
                    .decoded_object_stream(number)?
                    // not a repair: `decoded_object_stream` has recorded why there is none.
                    .ok()
                    .and_then(|stream| {
                        let (pairs, damaged) =
                            object_stream_pairs(&stream.data.data, stream.first, stream.count)?;
                        if damaged {
                            document.record_repair(
                                &repair::OBJECT_STREAM_HEADER,
                                Site::Object(stream.id),
                            );
                        }
                        let numbers = pairs.into_iter().map(|(number, _)| number).collect();
                        Some((numbers, stream.data.data.len()))
                    }),
            )
        })?;
        members
    }

    /// Which objects the object at `offset` holds as an object stream, whether or not the table reads
    /// any from it, decoding no more than `most` bytes to say so.
    ///
    /// For a caller that asks where in the file an object may be written. ISO 32000-2 §7.5.7 has an
    /// object stream hold objects as the file itself does, so one that no table names is still a place
    /// where they stand, and a program that rebuilds the table reads them there.
    ///
    /// Every stream that may be one is asked ([`Packed::may_be_in`]). What its dictionary leaves to another object, but for the `/Length` the clause lets it, is
    /// not followed: such a stream is [`Packed::Unread`], and so is one that is damaged in any part of
    /// what says which objects are in it.
    #[must_use]
    pub fn packed_at(&self, offset: usize, most: usize) -> Packed {
        let Some(Object::Stream(stream)) = self.parse_at(offset).map(|found| found.object) else {
            return Packed::NotAnObjectStream;
        };
        let dict = &stream.dict;
        if !Packed::may_be_in(dict) {
            return Packed::NotAnObjectStream;
        }
        // Nothing is shown of data that was not decrypted.
        let is_closed = stream.decryption_failed
            || self.states_a_key_twice(offset)
            || dict.iter().any(|(key, value)| {
                !matches!(key.as_bytes(), b"Extends" | b"Length") && super::extents::refers(value)
            });
        let first = dict.get("First").and_then(Object::as_integer);
        let (false, Some(count), Some(first)) = (
            is_closed,
            dict.get("N").and_then(Object::as_integer),
            // not a repair: a negative place is none, and the stream is said to be unread.
            first.and_then(|first| usize::try_from(first).ok()),
        ) else {
            return Packed::Unread;
        };
        // not a repair: a stream that does not decode is said to be unread.
        let Ok(decoded) = self.decoded_within(&stream, most) else {
            return Packed::Unread;
        };
        match object_stream_pairs(&decoded.data, first, count) {
            // Data no filter is on is handed out whole, whatever was asked.
            Some((pairs, false)) if decoded.damage.is_none() && decoded.data.len() <= most => {
                Packed::Holding {
                    numbers: pairs.into_iter().map(|(number, _)| number).collect(),
                    read: stream.data.len().saturating_add(decoded.data.len()),
                }
            }
            _ => Packed::Unread,
        }
    }

    /// Whether a dictionary of the object at `offset` states a key twice. ISO 32000-2 §7.3.7 has none
    /// do so and no rule for one that does, so a program may take either of the two values.
    fn states_a_key_twice(&self, offset: usize) -> bool {
        self.bytes
            .parse_from(offset, crate::file::FIRST_WINDOW, |input, _, _| {
                let mut parser = Parser::at(input, 0, self.limits);
                // not a repair: the caller has parsed the object, and asks what that had to repair.
                let _ = parser.parse_indirect_object();
                let repairs = parser.repairs();
                let is_twice = repairs.len() >= repair::SITES_KEPT_PER_CLASS
                    || repairs
                        .iter()
                        .any(|repair| repair.class.name == repair::DUPLICATE_KEY.name);
                (is_twice, parser.examined())
            })
    }

    /// Object stream `number` decoded and not kept, for a reader of its bytes alone; `None` where it
    /// does not decode.
    pub(super) fn object_stream_data(&self, number: u32) -> Option<Arc<[u8]>> {
        // not a repair: `decoded_object_stream` has recorded why there is none.
        self.in_one_reading(number, |document, number| {
            Some(document.decoded_object_stream(number)?.ok())
        })?
        .0
        .map(|stream| stream.data.data)
    }

    /// Enters §7.5.7's compressed objects into a table that was rebuilt by scanning.
    ///
    /// # Why a rebuilt table needs this and a read one does not
    ///
    /// [`crate::xref::rebuild`] finds objects by their `N G obj` headers, which §C.4 licenses:
    ///
    /// > When a PDF processor reads a PDF file with a damaged or missing cross-reference table,
    /// > it may attempt to rebuild the table by scanning all the objects in the file.
    ///
    /// **and an object inside an object stream has no header to scan for.** §7.5.7's first
    /// sentence is why:
    ///
    /// > An object stream is a stream object in which a sequence of indirect objects may be
    /// > stored, as an alternative to their being stored at the outermost PDF file level.
    ///
    /// so a scan that stops at that level has found some of the objects in the file rather than
    /// all of them, and every object a modern producer packed is missing from the recovery. The
    /// step that finds them is stated by the same clause rather than guessed at:
    ///
    /// > N pairs of integers separated by white-space, where the first integer in each pair shall
    /// > represent the object number of a compressed object and the second integer shall
    /// > represent the byte offset in the decoded stream of that object
    ///
    /// The scan can always reach the streams themselves, because §7.5.7 forbids storing a stream
    /// object inside one — so each is written at the outermost level with a header of its own.
    ///
    /// # Why it is here rather than in `xref`
    ///
    /// Reading those pairs means decoding the stream, which means §7.4's filter chain and §7.6's
    /// decryption, and `xref` deliberately has neither: it builds the table that resolving an
    /// indirect `/Filter` would need. So the rebuild grows a second phase that runs *after* the
    /// table exists and after [`Self::authenticate`] — an object stream in an encrypted file is
    /// ciphertext until there is a key.
    ///
    /// # What it will not do
    ///
    /// **It does not read the objects.** Only each stream's header is read, which is what a
    /// cross-reference entry is made of; every object stays unparsed until something asks for it,
    /// exactly as it does under a table the file supplied. That is `CLAUDE.md`'s startup rule,
    /// and the difference is measured rather than assumed: on the widest rebuilt document on this
    /// disk — 10 MB, 316 object streams, 142 641 compressed objects — `Document::open` is
    /// **13.0–17.5 ms** without this recovery and **52.3–75.6 ms** with it, five samples apiece
    /// in one sitting through `pdf-model/examples/open_cost`. Expanding every stream's objects
    /// instead of its header measured **196.5 ms** on the same file, one sample, which is what
    /// this shape costs a broken document and what the lazy one gives back. What the objects
    /// themselves cost is paid by the page that wants them.
    ///
    /// **Of an ordinary copy and a compressed one, the copy further into the file wins**, the
    /// rule the scan applies to two headers (§7.5.6, review 2326 F08, ADR 4018), and
    /// [`CompressedRecovery::already_at_top_level`] counts the members an ordinary copy after
    /// their stream declined.
    ///
    /// **A number whose object turns out to be unreadable is still entered**, because the header
    /// naming it is the file's own statement about where it is, and what a damaged stream then
    /// fails to yield is [`Self::objects_lost_to_damage`]'s account — ADR 0366's rule, reached
    /// through this one rather than restated inside it. The two compose in the same order they
    /// would for a whole table: the entry says where the object lives, the expansion says whether
    /// the bytes are there.
    pub(super) fn recover_compressed_objects(&mut self) {
        // A table the file's sections produced is whole, and a scanned one carries its object
        // streams. A table whose `/Prev` chain was cut ([`crate::XrefTable::chain_cut`]) is
        // neither: the sections it read describe what they describe, and the older sections'
        // compressed objects are named only by the object streams' own headers, which one scan of
        // the file finds. The scan is the one `load_by_header` makes for the older sections'
        // ordinary objects, so the file is scanned once for both.
        let scanned = if self.xref.recovered_by_scan() {
            None
        } else if self.xref.chain_cut() {
            Some(self.object_headers())
        } else {
            return;
        };
        let streams = scanned.as_ref().map_or_else(
            || self.xref.object_streams().to_vec(),
            |headers| headers.object_streams().to_vec(),
        );
        let mut report = CompressedRecovery {
            streams: streams.len(),
            ..CompressedRecovery::default()
        };
        // Earliest stream first, so that a later one's copy of an object number replaces it here
        // before anything is entered — the rule `scan_for_objects` applies to two headers bearing
        // one number, and §7.5.6's "most recent copy" behind it. Each member keeps where its
        // stream's header stands, which is what it is weighed by against an ordinary copy below.
        let mut members: BTreeMap<u32, (usize, Location)> = BTreeMap::new();
        let mut written_at_top_level: BTreeSet<u32> = BTreeSet::new();
        let mut spent = 0_usize;
        for stream in streams {
            if spent >= RECOVERY_DECODE_BUDGET {
                report.beyond_the_budget = report.beyond_the_budget.saturating_add(1);
                continue;
            }
            let Some((named, decoded)) = self.object_stream_members(stream) else {
                report.unreadable = report.unreadable.saturating_add(1);
                continue;
            };
            spent = spent.saturating_add(decoded);
            if named.is_empty() {
                report.unreadable = report.unreadable.saturating_add(1);
                continue;
            }
            report.read = report.read.saturating_add(1);
            // not a repair: a stream whose members were just read has a location at an offset,
            // and zero only ever orders it before every ordinary copy.
            let stream_at = match self.object_stream_location(stream) {
                Some(Location::Offset(offset)) => offset,
                _ => 0,
            };
            for (index, number) in named.iter().enumerate() {
                // A cut chain leaves the numbers below `/Size` that no section read to their own
                // headers (ADR 2526 section 3); a number outside that range, or one a section that
                // was read describes, is not the older sections' to give.
                if scanned.is_some() && !self.xref.declared_and_unread(*number) {
                    continue;
                }
                members.insert(
                    *number,
                    (
                        stream_at,
                        Location::InStream {
                            stream,
                            // not a repair: `object_stream_pairs` refuses an `/N` past
                            // `MAX_XREF_ENTRIES`, so an index never reaches `u32::MAX`.
                            index: u32::try_from(index).unwrap_or(u32::MAX),
                        },
                    ),
                );
            }
        }
        // **The copy further into the file is the newer**, ordinary or compressed (§7.5.6, ADR
        // 4018). An ordinary copy is the scan's own entry in a rebuilt table and the header lookup
        // a cut chain's numbers go to; where it stands after the stream that names the number,
        // it is the live one — §7.5.7's reuse of a freed number is that order — and the member
        // is declined and counted.
        let ordinary_at = |number: u32| match scanned.as_ref().map_or_else(
            || self.xref.location(number),
            |headers| headers.location(number),
        ) {
            Some(Location::Offset(offset)) => Some(offset),
            _ => None,
        };
        let members: BTreeMap<u32, Location> = members
            .into_iter()
            .filter_map(|(number, (stream_at, location))| {
                if ordinary_at(number).is_some_and(|ordinary| ordinary > stream_at) {
                    written_at_top_level.insert(number);
                    None
                } else {
                    Some((number, location))
                }
            })
            .collect();

        let offered = members.len();
        report.objects = self.xref.enter_compressed(members);
        // An object a stream's dictionary named while the table did not place it was null, and what
        // was read with that null in its place is not what the file holds either.
        if report.objects > 0 {
            self.forget_what_was_read();
        }
        // Each entered object is one the file's cross-reference information did not give, and
        // each stream skipped or unreadable is a part of the file the recovery could not read.
        if report.objects > 0 || report.beyond_the_budget > 0 || report.unreadable > 0 {
            self.record_repair(&repair::OBJECT_STREAM_MEMBERS_ENUMERATED, Site::WholeFile);
        }
        report.already_at_top_level = offered
            .saturating_sub(report.objects)
            .saturating_add(written_at_top_level.len());
        self.recovered_compressed = report;
    }
}
