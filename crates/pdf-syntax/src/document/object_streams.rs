//! §7.5.7: the objects stored inside an object stream, and their entry into a rebuilt table.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{CompressedRecovery, Document, RECOVERY_DECODE_BUDGET, read, write};
use crate::object::Object;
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

impl Document {
    /// The bytes this document's object streams came to when they were decoded for their members,
    /// each counted when it is.
    ///
    /// The members are kept for as long as the document is, so this is what says that reading many
    /// objects of a file held decoded has come to more than a caller means to hold.
    #[must_use]
    pub fn bytes_expanded(&self) -> usize {
        self.bytes_expanded
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Expands an object stream into its contained objects.
    ///
    /// `None` where the stream holds no object any entry can reach; a failure past the table's
    /// location is remembered as its [`ExpansionFailure`], so it is reached once.
    pub(super) fn expand_object_stream(&self, number: u32) -> Option<Arc<BTreeMap<u32, Object>>> {
        if let Some(cached) = read(&self.expanded_streams).get(&number) {
            // not a repair: a failure is the refusal it was the first time, logged then.
            return cached.as_ref().ok().map(Arc::clone);
        }

        let expansion = self.expansion_of(number);
        // not a repair: a failure is remembered as the refusal it was, and nothing stands in for
        // the objects; `expansion_of` logged the repair that names it.
        let objects = expansion.as_ref().ok().map(Arc::clone);
        write(&self.expanded_streams).insert(number, expansion);
        objects
    }

    /// `data`, counted among [`Self::bytes_expanded`].
    fn counted_expanded<T: std::ops::Deref<Target = [u8]>>(&self, data: T) -> T {
        self.bytes_expanded
            .fetch_add(data.len(), std::sync::atomic::Ordering::Relaxed);
        data
    }

    /// [`Self::expand_object_stream`]'s reading of object stream `number`.
    fn expansion_of(&self, number: u32) -> Expansion {
        let (stream_id, object) = self
            .object_stream_object(number)
            .ok_or(ExpansionFailure::NotAStream)?;
        let stream = object.as_stream().ok_or(ExpansionFailure::NotAStream)?;
        // The `StreamRefusal` was logged as its repair where it was met; what is remembered here
        // is only that this stream holds nothing, and nothing reads a cause back from the record.
        let decoded = self
            .decoded_stream_data_reported(stream)
            .map_err(|_| ExpansionFailure::Undecodable)?;
        let data = self.counted_expanded(decoded.data);

        let header_repair = || {
            self.record_repair(&repair::OBJECT_STREAM_HEADER, Site::Object(stream_id));
        };
        let count = self.get_key(&stream.dict, "N").as_integer();
        if count.is_none() {
            header_repair();
        }
        let count = count.unwrap_or(0);
        let Some(first) = self
            .get_key(&stream.dict, "First")
            .as_integer()
            .and_then(|value| usize::try_from(value).ok())
        else {
            header_repair();
            return Err(ExpansionFailure::NoFirst);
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
                            Site::Object(crate::object::ObjectId::new(object_number, 0)),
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
                Site::Object(crate::object::ObjectId::new(member, 0)),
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
    fn object_stream_object(&self, number: u32) -> Option<(crate::object::ObjectId, Object)> {
        let Location::Offset(offset) = self.object_stream_location(number)? else {
            return None;
        };
        let found = match self.parse_at(offset) {
            Some((found, object)) if found.number == number => Some((found, object)),
            _ => self
                .load_by_header(crate::object::ObjectId::new(number, 0))
                .map(|(generation, object)| {
                    (crate::object::ObjectId::new(number, generation), object)
                }),
        };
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
                .as_ref()
                .ok()
                .map(|objects| (objects.keys().copied().collect(), 0));
        }

        let (stream_id, object) = self.object_stream_object(number)?;
        let stream = object.as_stream()?;
        // A refusal is recorded as `STREAM_DATA_UNDECODABLE` by `decoded_stream_data_reported`.
        let decoded = self.decoded_stream_data_reported(stream).ok()?;

        // Table 16's `/N` and `/First` are required: one missing or unusable, and a header short or
        // out of order, is `OBJECT_STREAM_HEADER`, as `expand_object_stream` records it; the log
        // keeps one repair per class and site, so a stream both read is logged once.
        let header_repair = || {
            self.record_repair(&repair::OBJECT_STREAM_HEADER, Site::Object(stream_id));
        };
        let count = self.get_key(&stream.dict, "N").as_integer();
        if count.is_none() {
            header_repair();
        }
        let Some(first) = self
            .get_key(&stream.dict, "First")
            .as_integer()
            .and_then(|value| usize::try_from(value).ok())
        else {
            header_repair();
            return None;
        };
        // An `/N` that is not an integer is read as 0 here, and logged as `OBJECT_STREAM_HEADER`
        // above.
        let (pairs, damaged) = object_stream_pairs(&decoded.data, first, count.unwrap_or(0))?;
        if damaged {
            header_repair();
        }
        let numbers = pairs.into_iter().map(|(number, _)| number).collect();
        Some((numbers, decoded.data.len()))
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
