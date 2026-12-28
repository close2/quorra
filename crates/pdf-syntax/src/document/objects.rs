//! Object resolution: the trailer, the catalogue, one object by number, and one entry of a
//! dictionary, each followed through §7.3.10's references and remembered once parsed.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::thread::ThreadId;

use super::object_streams::StreamUnderWay;
use super::{Document, MAX_REFERENCE_DEPTH, read, write};
use crate::error::{SyntaxError, SyntaxResult};
use crate::object::{Dictionary, Name, Object, ObjectId};
use crate::repair::{self, Site};
use crate::xref::{Location, XrefTable};

/// What [`Document::get_key_of`] found in the object cache before it let the lock go.
///
/// Three answers rather than two, because "the object has no such entry" and "the object is
/// not the kind of thing that has entries" are different statements and its caller needs both.
enum Held {
    /// The entry as the dictionary states it, still unresolved. [`Object::Null`] where the
    /// dictionary has no such key, which is what §7.3.9 makes an omitted entry.
    Entry(Object),
    /// The object is in hand and is not a dictionary, so it has no entries at all.
    NotADictionary,
    /// Nothing is in hand: the object has not been parsed yet, or it is itself a reference
    /// and following §7.3.10's chain is [`Document::resolve`]'s job rather than this lock's.
    Unread,
}

/// How the object at an offset is read: whole ([`Document::parse_at`]), or for its value
/// ([`Document::parse_value_at`]).
pub(super) type ParseAt = fn(&Document, usize) -> Option<Placed>;

/// The indirect object that stands at an offset, as its own header names it.
#[derive(Debug, Clone)]
pub(super) struct Placed {
    /// The two numbers of its header.
    pub(super) id: ObjectId,
    /// Whether the header defines an object at all ([`crate::parser::Parser::defines_no_object`]).
    pub(super) is_defined: bool,
    /// What stands under the header.
    pub(super) object: Object,
}

impl Placed {
    /// The generation a reference reaches the number at, and what it reaches there: §7.3.10's null
    /// for one whose header defines no object (ADR 10533).
    fn into_referred_to(self) -> (u16, Object) {
        let object = if self.is_defined {
            self.object
        } else {
            Object::Null
        };
        (self.id.generation, object)
    }
}

/// The cut of a chain of references, or of object streams that need each other, given up at `at`.
pub(super) fn chain_cut(at: ObjectId) -> repair::Cut {
    // not a repair: this reader's own bound, widened to be reported.
    let limit = u64::try_from(MAX_REFERENCE_DEPTH).unwrap_or(u64::MAX);
    repair::Cut {
        bound: &repair::REFERENCE_CHAIN_DEPTH,
        at: Site::Object(at),
        spent: limit.saturating_add(1),
        limit,
    }
}

/// The object that holds the value `named` leads to, and that value: where a writer that changes
/// the value puts it back.
///
/// ISO 32000-2 §7.3.10, NOTE:
///
/// > Any object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
/// > object reference. PDF syntax thus permits chains of such objects.
///
/// [`Document::resolve`] follows such a chain, so a writer that looks at the first object alone
/// takes what every reader sees for an entry that names nothing, and states a new value over it.
/// Every writer that changes a value in place asks this for the object (ADR 10362).
///
/// `get` is how the caller reads one object: from the file, or from an update over it. The bound and
/// the answer to a cycle are [`Document::resolve`]'s: null. Where the chain leads to null, `named`
/// itself is answered, since no object holds a value and the ones after it are not the writer's to
/// define (ADR 10335).
#[must_use]
pub fn place_of(named: ObjectId, get: impl Fn(ObjectId) -> Object) -> (ObjectId, Object) {
    let mut at = named;
    for _ in 1..MAX_REFERENCE_DEPTH {
        match get(at) {
            Object::Reference(next) => at = next,
            Object::Null => break,
            value => return (at, value),
        }
    }
    (named, Object::Null)
}

impl Document {
    /// Returns the trailer dictionary.
    #[must_use]
    pub fn trailer(&self) -> &Dictionary {
        self.xref.trailer()
    }

    /// Returns the cross-reference table.
    #[must_use]
    pub fn xref(&self) -> &XrefTable {
        &self.xref
    }

    /// Returns the document catalogue.
    ///
    /// # Errors
    ///
    /// [`SyntaxError::TrailerMissing`] when the trailer has no `/Root`, or it does not
    /// resolve to a dictionary. Without a catalogue there is no page tree, so this is fatal
    /// rather than recoverable.
    pub fn catalog(&self) -> SyntaxResult<Dictionary> {
        let root = self
            .trailer()
            .get("Root")
            .cloned()
            .ok_or(SyntaxError::TrailerMissing { key: "/Root" })?;

        self.resolve(&root)
            .as_dict()
            .cloned()
            .ok_or(SyntaxError::TrailerMissing {
                key: "/Root (not a dictionary)",
            })
    }

    /// Fetches an indirect object, returning [`Object::Null`] if it cannot be read.
    ///
    /// Null rather than an error because the specification says a reference to a
    /// non-existent object *is* null. A missing object is therefore ordinary, not
    /// exceptional, and forcing every caller to handle a `Result` for it would bury the
    /// cases that matter.
    ///
    /// # One value, whichever object was asked for first
    ///
    /// Reading an object can need others: an indirect `/Length`, an indirect `/Filter`, or the
    /// object stream a compressed object lives in. A file may point any of those at the object
    /// being read, so an answer given while another object is read must not depend on which one
    /// that is (ADR 10090):
    ///
    /// - an object at an offset is read for its value and leads to no other
    ///   (`parse_value_at`), since the one kind that would, a stream, is no length, name
    ///   or parameter whatever it holds;
    /// - a compressed object is `expand_object_stream`'s to answer, or to withhold.
    #[must_use]
    pub fn get(&self, id: ObjectId) -> Object {
        if self.streams_under_way.load(Ordering::Relaxed) > 0
            && let Some(answer) = self.member_needed_by_a_stream(id)
        {
            return answer;
        }
        if let Some((generation, cached)) = read(&self.cache).get(&id.number)
            && (!matches!(cached, Object::Null) || !self.is_reading())
        {
            return defined_at(*generation, id, cached.clone());
        }

        let loading = self.begin_loading(id.number);
        let is_whole = loading == Loading::Begun;
        let parse_at: ParseAt = if is_whole {
            Self::parse_at
        } else {
            Self::parse_value_at
        };
        if loading == Loading::Cycle {
            self.record_repair(&repair::REFERENCE_CYCLE, Site::Object(id));
        }
        if !is_whole
            && let Some((generation, named)) = read(&self.named_for_a_value).get(&id.number)
        {
            return defined_at(*generation, id, named.clone());
        }
        let (generation, object) = self.load(id, parse_at).unwrap_or_else(|| {
            // An object the table places at an offset and this reader could not load there or by
            // its header is an object that exists and is damaged; a number the table does not
            // name is §7.3.10's undefined object, whose null is not a repair. A compressed
            // object's loss is recorded where its object stream is read.
            if matches!(self.xref.location(id.number), Some(Location::Offset(_))) {
                self.record_repair(&repair::OBJECT_UNPARSABLE, Site::Object(id));
            }
            (id.generation, Object::Null)
        });
        if is_whole {
            self.end_loading(id.number);
        } else if matches!(object, Object::Stream(_) | Object::Null) {
            // A stream without its data is not what the cache may answer. A null is kept here as
            // well: asked for itself, an object that is null for a value is null too, and the
            // reverse does not hold of a stream past this reader's bound on one.
            write(&self.named_for_a_value).insert(id.number, (generation, object.clone()));
            return defined_at(generation, id, object);
        }

        let (generation, object) = self.keep(id.number, generation, object);
        defined_at(generation, id, object)
    }

    /// Keeps a loaded object under its number and returns what the cache then holds for it: the
    /// object kept first, where another thread loaded the same number while this one did.
    ///
    /// Two threads that both miss the cache both parse the object, and each parse of a stream is
    /// its own `Arc<Stream>`. Its address is what every reader above this crate takes as the
    /// stream's identity — `pdf-model`'s raster cache, its table of decodes started ahead, the
    /// document's memo and the page's resident account all key by it — so one object number must
    /// answer one allocation for the life of the document. A thread that stored its own copy over
    /// the first would leave the first thread holding an object the cache no longer gives out, and
    /// a page's two `Do`s of one image would find two streams, decode the image twice and charge
    /// its raster twice (ADR 8936).
    pub(super) fn keep(&self, number: u32, generation: u16, object: Object) -> (u16, Object) {
        let mut cache = write(&self.cache);
        let (generation, kept) = cache.entry(number).or_insert((generation, object));
        (*generation, kept.clone())
    }

    /// The generation the file defines `number` at, so that a walk over the file's object
    /// numbers names each object as the file does.
    ///
    /// [`Self::get`] treats a reference at any other generation as undefined (ISO 32000-2
    /// §7.3.10), so a walk that built every identifier at generation zero would read an object
    /// a reused number defines at generation one as null. Zero for a number that defines nothing,
    /// which [`Self::get`] then reads as null either way.
    #[must_use]
    pub fn generation_of(&self, number: u32) -> u16 {
        if let Some((generation, _)) = read(&self.cache).get(&number) {
            return *generation;
        }
        // Loading caches the generation the file states, whichever one is asked for.
        let _ = self.get(ObjectId::new(number, 0));
        read(&self.cache)
            .get(&number)
            .map_or(0, |(generation, _)| *generation)
    }

    /// How many object numbers the object cache holds, for a test that a walk asks no number the
    /// file does not name.
    #[cfg(test)]
    pub(crate) fn cached_objects(&self) -> usize {
        read(&self.cache).len()
    }

    /// The identifier `number` is defined under in this file: [`Self::generation_of`] beside it.
    #[must_use]
    pub fn defined_id(&self, number: u32) -> ObjectId {
        ObjectId::new(number, self.generation_of(number))
    }

    /// Drops every object kept, in each of the places one is kept, where what they were read with
    /// has changed: the table, or the key.
    pub(super) fn forget_what_was_read(&self) {
        write(&self.cache).clear();
        write(&self.named_for_a_value).clear();
        write(&self.expanded_streams).clear();
    }

    /// Whether this thread is reading an object or an object stream, so that what it asks for is
    /// another's value.
    fn is_reading(&self) -> bool {
        read(&self.loading).mine().is_some()
    }

    /// Records that this thread has begun loading `number`, or says that it is reading another
    /// object already, or this one.
    ///
    /// # Why the record is per thread
    ///
    /// It is a guard on the *call stack*, not on the document: `get` is re-entrant because
    /// loading an object can need an indirect `/Length`, an indirect `/Filter` or the object
    /// stream it lives in, and a file may point any of those back at the object being loaded.
    /// A record shared between threads would read an object for its value alone, for a second
    /// thread that wants all of it, merely because a first happened to be reading — a wrong answer
    /// produced by timing, which is the one kind this program must not have. Two threads loading
    /// one object duplicate the parse instead, and the cache makes that the last time.
    pub(super) fn begin_loading(&self, number: u32) -> Loading {
        let mut loading = write(&self.loading);
        let reading = loading.begun();
        match reading.object {
            Some(object) if object == number => Loading::Cycle,
            Some(_) => Loading::ForAnother,
            None if !reading.streams.is_empty() => Loading::ForAnother,
            None => {
                reading.object = Some(number);
                Loading::Begun
            }
        }
    }

    /// Records that this thread has finished loading `number`.
    ///
    /// Empties are removed so that the record is bounded by the threads *currently* inside
    /// [`Self::get`] rather than by every thread that has ever touched the document.
    pub(super) fn end_loading(&self, number: u32) {
        let mut loading = write(&self.loading);
        if let Some(reading) = loading.mine_mut()
            && reading.object == Some(number)
        {
            reading.object = None;
        }
        loading.forget_mine_if_over();
    }

    /// Resolves an object if it is a reference, following chains.
    ///
    /// A reference to a reference is legal outside an object stream — §7.3.10's NOTE: "Any
    /// object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
    /// object reference" — and a compressed member that is one, which §7.5.7 forbids, is followed
    /// the same way once its stream has recorded it. The chain is bounded by
    /// `MAX_REFERENCE_DEPTH`, and a cycle resolves to null rather than looping.
    #[must_use]
    pub fn resolve(&self, object: &Object) -> Object {
        let mut current = object.clone();
        for _ in 0..MAX_REFERENCE_DEPTH {
            match current {
                Object::Reference(id) => current = self.get(id),
                other => return other,
            }
        }
        if let Object::Reference(id) = current {
            self.record_long_chain(id, |id| self.get(id));
        }
        Object::Null
    }

    /// The object that holds the value `named` leads to, and that value, `named` being an object
    /// a reference names: [`place_of`], asked of the file as it stands.
    #[must_use]
    pub fn place_of(&self, named: ObjectId) -> (ObjectId, Object) {
        place_of(named, |id| self.get(id))
    }

    /// Whether references to `one` and to `other` lead to one object: the question of every
    /// comparison of two names of an object, since §7.3.10 lets either be a chain of references.
    /// Two objects that lead to nothing are one only where they are the same number.
    #[must_use]
    pub fn same_object(&self, one: ObjectId, other: ObjectId) -> bool {
        one == other || self.place_of(one).0 == self.place_of(other).0
    }

    /// The value a reference to `id` leads to: [`Self::resolve`], for a caller that holds an object's
    /// number and not the reference that named it.
    #[must_use]
    pub fn value_of(&self, id: ObjectId) -> Object {
        self.resolve(&Object::Reference(id))
    }

    /// Records why a chain of references was given up at `reached`, `MAX_REFERENCE_DEPTH` links
    /// in: a chain that comes back to an object it passed through never reaches a value, which is
    /// the file's fault and a repair; one that does not is this reader's bound and a cut
    /// (ADR 9630). `get` is how the caller read the chain's objects.
    #[cold]
    pub(crate) fn record_long_chain(&self, reached: ObjectId, get: impl Fn(ObjectId) -> Object) {
        let mut passed = std::collections::BTreeSet::from([reached]);
        let mut current = get(reached);
        while let Object::Reference(id) = current {
            if !passed.insert(id) {
                self.record_repair(&repair::REFERENCE_CYCLE, Site::Object(reached));
                return;
            }
            if passed.len() > MAX_REFERENCE_DEPTH {
                break;
            }
            current = get(id);
        }
        self.record_cut(chain_cut(reached));
    }

    /// Looks up a key in a dictionary and resolves the result.
    ///
    /// The common operation by a wide margin: nearly every value in a PDF may be indirect,
    /// so a bare `dict.get` is almost always a bug waiting to happen.
    #[must_use]
    pub fn get_key(&self, dict: &Dictionary, key: &str) -> Object {
        dict.get(key)
            .map_or(Object::Null, |object| self.resolve(object))
    }

    /// The integer the entry `key` of `dict` states, where a table types that entry as one.
    ///
    /// A real of integral value is the integer it spells ([`Object::as_integral`]), logged at the
    /// object the entry refers to, or at the file where the value stands in the dictionary, which
    /// comes here without its own object.
    #[must_use]
    pub fn integer_key(&self, dict: &Dictionary, key: &str) -> Option<i64> {
        let entry = dict.get(key)?;
        let at = || entry.as_reference().map_or(Site::WholeFile, Site::Object);
        self.integer_at(&self.resolve(entry), at)
    }

    /// The integer `value` states for an entry a table types as one, logged at `at` where the file
    /// wrote it as a real (ISO 32000-2 §7.3.3; `doc/questions/A31` and `A39`, ADR 9716).
    #[must_use]
    pub fn integer(&self, value: &Object, at: Site) -> Option<i64> {
        self.integer_at(value, || at)
    }

    /// `value`, a real of integral value replaced by the integer it spells: [`Self::integer`] for a
    /// reader that decides by the type of what stands where an integer may.
    #[must_use]
    pub fn read_as_integer(&self, value: Object, at: Site) -> Object {
        self.integer(&value, at).map_or(value, Object::Integer)
    }

    /// [`Self::integer`] with its site worked out only where it is logged.
    fn integer_at(&self, value: &Object, at: impl FnOnce() -> Site) -> Option<i64> {
        if let Object::Integer(stated) = value {
            return Some(*stated);
        }
        let spelled = value.as_integral()?;
        self.record_repair(&repair::INTEGER_WRITTEN_AS_A_REAL, at());
        Some(spelled)
    }

    /// Looks up a key stated by a **name the document itself supplies**, and resolves the result.
    ///
    /// [`Self::get_key`] is for a key ISO 32000-2 names — `/Type`, `/Kids`, `/CharProcs` — which
    /// is an ASCII literal in this source. This one is for the other half: a key whose bytes came
    /// out of the file, such as the glyph name a Type 3 `/Encoding` maps a code to or the
    /// appearance state an annotation's `/AS` selects. Those must be probed with their own bytes,
    /// because §7.3.5 makes two names one name only when "the resulting sequences of bytes are …
    /// an exact binary match" — and a name carrying a byte no UTF-8 sequence begins survives no
    /// trip through `str`.
    #[must_use]
    pub fn get_key_by_name(&self, dict: &Dictionary, key: &Name) -> Object {
        dict.get_by_name(key)
            .map_or(Object::Null, |object| self.resolve(object))
    }

    /// Looks up one key **inside** an indirect object, without copying the rest of it.
    ///
    /// [`Self::get`] hands back a clone of the whole object, because that is the only thing a
    /// value behind a lock can be handed back as. A dictionary's or an array's clone shares what
    /// the cache holds (ADRs 4413 and 4414), so the clone is a reference count; what this still
    /// saves is that count's increment and decrement and the clone of the object's outer value.
    /// ISO 32000-2 §7.7.3.2's `/Kids` is "an array of indirect references", so a page tree's
    /// walk steps over its neighbours and asks each of them for Table 30's `/Count`, and that
    /// is where a fetch of one entry pays. ADR 0330 has the A/B.
    ///
    /// `None` says the object is **not a dictionary**, which is a different answer from
    /// [`Object::Null`] and is why this returns an `Option` where [`Self::get_key`] does not:
    /// a caller that must tell "this node has no such entry" from "this is not a node" cannot
    /// do it from a null, and the page tree is exactly such a caller — a `/Kids` entry naming
    /// something that is not a dictionary is not a page and must not be counted as one.
    ///
    /// The answer is [`Self::get_key`]'s in every other respect: the entry is resolved, and an
    /// absent one is [`Object::Null`].
    #[must_use]
    pub fn get_key_of(&self, id: ObjectId, key: &str) -> Option<Object> {
        self.stated_key_of(id, key)
            .map(|stated| self.resolve(&stated))
    }

    /// One entry inside an indirect object as the file states it, a reference left unfollowed.
    ///
    /// [`Self::get_key_of`]'s answer before §7.3.10's chain is followed: `None` where the object
    /// is not a dictionary, [`Object::Null`] where the entry is absent, and otherwise the entry
    /// itself. It exists for a caller that shares what an entry names among everything naming
    /// the same object, which ISO 32000-2 §7.8.3 describes for a page's resources:
    ///
    /// > If the content streams of multiple pages require exactly the same set of resources, a
    /// > single Resources dictionary may be shared between them by using indirect references.
    ///
    /// Only the reference says that the pages name one object rather than equal ones (ADR 2588).
    #[must_use]
    pub fn stated_key_of(&self, id: ObjectId, key: &str) -> Option<Object> {
        // The guard is dropped before anything is resolved, because resolving can load another
        // object and that takes this same lock to write.
        let held = {
            let cache = read(&self.cache);
            match cache.get(&id.number) {
                Some((_, Object::Reference(_))) | None => Held::Unread,
                Some((generation, _)) if *generation != id.generation => Held::NotADictionary,
                Some((_, object)) => object.as_dict().map_or(Held::NotADictionary, |dict| {
                    // not a repair: ISO 32000-2 §7.3.7 treats an absent entry as a null one
                    // ("treated the same as if the entry does not exist").
                    Held::Entry(dict.get(key).cloned().unwrap_or(Object::Null))
                }),
            }
        };
        match held {
            Held::Entry(value) => Some(value),
            Held::NotADictionary => None,
            // Either nothing has parsed this object yet, or it is itself a reference and
            // §7.3.10's chain is `resolve`'s to follow. Both are the ordinary path, and the
            // copy it makes is made once per object rather than once per lookup.
            Held::Unread => self
                .resolve(&Object::Reference(id))
                .as_dict()
                // not a repair: ISO 32000-2 §7.3.7 treats an absent entry as a null one ("treated
                // the same as if the entry does not exist").
                .map(|dict| dict.get(key).cloned().unwrap_or(Object::Null)),
        }
    }

    /// Loads an object from wherever the cross-reference table says it is, with the generation
    /// the file defines it at.
    ///
    /// An object at an offset is defined at the generation its own header states; a compressed
    /// object at zero, because ISO 32000-2 §7.5.7 says "The generation number of an object
    /// stream and of any compressed object shall be zero".
    ///
    /// `parse_at` reads an object that stands at an offset.
    pub(super) fn load(&self, id: ObjectId, parse_at: ParseAt) -> Option<(u16, Object)> {
        let Some(location) = self.xref.location(id.number) else {
            // The table's own header said an entry for this number was there and the entry
            // itself was not read, so nothing has said the number names nothing — which is
            // what `XrefTable::declared_and_unread` separates from an absent entry. The
            // object's own header is then the file's one surviving statement about it, read
            // exactly as `load_by_header` reads it for an entry that was disproved.
            return self
                .xref
                .declared_and_unread(id.number)
                .then(|| self.load_by_header(id, parse_at))
                .flatten()
                .map(Placed::into_referred_to);
        };
        match location {
            Location::Offset(offset) => {
                // A table pointing at the wrong object is a real corruption. Returning
                // another object's contents under this number would corrupt the document
                // graph silently, so what is at the offset is used only when it says it is
                // this object — and where it does not, the file's own headers are asked.
                match parse_at(self, offset) {
                    Some(found) if found.id.number == id.number => Some(found.into_referred_to()),
                    _ => self
                        .load_by_header(id, parse_at)
                        .map(Placed::into_referred_to),
                }
            }
            Location::InStream { stream, .. } => {
                // A stream that cannot be opened — itself compressed, located nowhere, not a
                // stream, refused by its filters or its `/N` — takes every member with it, and
                // the member the entry located is lost to that, which is a repair to say rather
                // than §7.3.10's ordinary null of an undefined number (review 2326 F05, ADR 4016).
                let Some(expanded) = self.expand_object_stream(stream) else {
                    self.record_repair(&repair::OBJECT_STREAM_UNREADABLE, Site::Object(id));
                    return None;
                };
                self.member_of(&expanded, id).map(|object| (0, object))
            }
            Location::Supplied => self.supplied(id.number),
        }
    }

    /// The member `id` names among an object stream's `objects`.
    ///
    /// A member is found by the number the stream's own header pairs with it, and the entry's index
    /// is not consulted. Where the stream holds no member of this number the entry pointed at the
    /// wrong stream, and handing back the member at that index would put another object's value
    /// under this number — the silent substitution [`Self::load`]'s offset branch refuses — so the
    /// answer is no object, which §7.3.10 reads as null (ADR 3250).
    pub(super) fn member_of(
        &self,
        objects: &BTreeMap<u32, Object>,
        id: ObjectId,
    ) -> Option<Object> {
        let member = objects.get(&id.number).cloned();
        if member.is_none() {
            self.record_repair(&repair::COMPRESSED_OBJECT_ABSENT, Site::Object(id));
        }
        member
    }
}

/// The object a reference names, given the generation the file defines its number at.
///
/// ISO 32000-2 §7.3.10 identifies an indirect object by its object number *and* its generation
/// number, and:
///
/// > An indirect reference to an undefined object shall not be considered an error by a PDF
/// > processor; it shall be treated as a reference to the null object.
///
/// So a reference naming a defined number at another generation is a reference to null.
pub(super) fn defined_at(generation: u16, id: ObjectId, object: Object) -> Object {
    // not a repair: ISO 32000-2 §7.3.10, a reference at another generation names an undefined
    // object, and that object's value is null.
    if generation == id.generation {
        object
    } else {
        Object::Null
    }
}

/// What [`Document::begin_loading`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Loading {
    /// The object is now being loaded on this thread.
    Begun,
    /// This thread is already loading it: its loading refers back to itself.
    Cycle,
    /// This thread is reading something else, which this object is asked for.
    ForAnother,
}

/// What every thread inside [`Document::get`] is reading, each thread's under its identity.
///
/// **A row searched from its start rather than a hashed map**, because it is asked three times for
/// every object loaded and holds one entry for each thread that is loading at that moment: almost
/// always none or one. Hashing the thread's identity was 420 instructions of each load, 1.4 % of
/// what opening a small form costs (ADR 10184).
#[derive(Debug, Default)]
pub(super) struct Readings(Vec<(ThreadId, Reading)>);

impl Readings {
    /// What this thread is reading, `None` where it is reading nothing.
    pub(super) fn mine(&self) -> Option<&Reading> {
        let thread = std::thread::current().id();
        self.0
            .iter()
            .find_map(|(of, reading)| (*of == thread).then_some(reading))
    }

    /// [`Self::mine`], to be changed.
    pub(super) fn mine_mut(&mut self) -> Option<&mut Reading> {
        let thread = std::thread::current().id();
        self.0
            .iter_mut()
            .find_map(|(of, reading)| (*of == thread).then_some(reading))
    }

    /// What this thread is reading, begun here where it was reading nothing.
    pub(super) fn begun(&mut self) -> &mut Reading {
        let thread = std::thread::current().id();
        let mine = match self.0.iter().position(|(of, _)| *of == thread) {
            Some(at) => self.0.swap_remove(at),
            None => (thread, Reading::default()),
        };
        &mut self.0.push_mut(mine).1
    }

    /// Takes this thread off the row where it is reading nothing more.
    pub(super) fn forget_mine_if_over(&mut self) {
        let thread = std::thread::current().id();
        self.0
            .retain(|(of, reading)| *of != thread || !reading.is_over());
    }
}

/// What one thread is reading.
#[derive(Debug, Default)]
pub(super) struct Reading {
    /// The object it is loading for its own sake. One, since what that asks for is read for its
    /// value.
    pub(super) object: Option<u32>,
    /// The object streams it is reading, each needed by the one before it.
    pub(super) streams: Vec<StreamUnderWay>,
    /// Whether the first of [`Self::streams`] turned out to need more of them than are followed.
    /// What the others came to so far is then no answer and is not kept.
    pub(super) is_given_up: bool,
}

impl Reading {
    /// Whether the thread is reading nothing.
    pub(super) fn is_over(&self) -> bool {
        self.object.is_none() && self.streams.is_empty()
    }
}
