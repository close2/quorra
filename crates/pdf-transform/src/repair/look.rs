//! Every object a copy will hold, read before it is written: which are not in the file, and which
//! streams end early.
//!
//! A repair is known when the object it is in has been read (`pdf_syntax::Document::repairs`), so a
//! file is whole only once everything its catalog leads to has been read, streams and all. The same
//! walk is made over the copy, to say what is left in it.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use pdf_syntax::filter::FilterRefusal;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Edits, MAX_CLOSURE_DEPTH, flate_encode};
use pdf_syntax::{Document, SharedBytes, StreamRefusal};

/// The most one stream is unpacked to. A longer one crosses as it is, unlooked at.
const MOST_OF_ONE: usize = 256 << 20;

/// The most a whole file's streams are unpacked to, together: past it the rest cross as they are and
/// their number is said, so that a few kilobytes that unpack to a gigabyte a thousand times end.
const MOST_OF_ALL: usize = 4 << 30;

/// How hard a stream written anew is packed: zlib's own default, since nobody asked for a small file.
const EFFORT: u32 = 6;

/// What the walk found.
#[derive(Default)]
pub(super) struct Looked {
    /// The objects something names and the file does not hold, by number.
    pub(super) gone: BTreeSet<u32>,
    /// The streams that end before their producer's end.
    pub(super) incomplete: BTreeSet<u32>,
    /// The streams read to their end whose bytes are in doubt: a check value that disagrees, or a
    /// character the packing does not have.
    pub(super) doubtful: BTreeSet<u32>,
    /// The streams nothing can be read out of.
    pub(super) unreadable: BTreeSet<u32>,
    /// The streams the file's encryption does not give up, which cannot be written.
    pub(super) locked: BTreeSet<ObjectId>,
    /// The streams whose packing stops early, written as far as they go.
    pub(super) rewritten: Edits,
    /// How many streams were not looked into, for their size.
    pub(super) beyond: usize,
}

/// Reads everything `roots` lead to, over `edits`.
pub(super) fn look(document: &Document, roots: &[Object], edits: &Edits) -> Looked {
    let endless = crate::mend::without_an_end(document);
    let mut walk = Walk {
        document,
        endless: &endless,
        seen: BTreeSet::new(),
        all_or_nothing: BTreeSet::new(),
        queue: VecDeque::new(),
        unpacked: 0,
        looked: Looked::default(),
    };
    for root in roots {
        walk.references(root, 0);
    }
    while let Some(id) = walk.queue.pop_front() {
        // not a repair: an object the copy does not state otherwise is the file's own.
        let value = edits.get(&id).cloned().unwrap_or_else(|| document.get(id));
        match &value {
            Object::Null => walk.null(id),
            Object::Stream(stream) => walk.stream(id, stream),
            _ => {}
        }
        walk.references(&value, 0);
    }
    walk.looked
}

/// The walk.
struct Walk<'a> {
    /// The file.
    document: &'a Document,
    /// The streams §7.3.8.1's `endstream` does not end, by number.
    endless: &'a BTreeSet<u32>,
    /// The objects reached.
    seen: BTreeSet<ObjectId>,
    /// The font programs and colour profiles, which a reader uses whole or not at all.
    all_or_nothing: BTreeSet<ObjectId>,
    /// Those not yet read.
    queue: VecDeque<ObjectId>,
    /// How many bytes came out of streams so far.
    unpacked: usize,
    /// The answer.
    looked: Looked,
}

impl Walk<'_> {
    /// Queues every object `value` names.
    fn references(&mut self, value: &Object, depth: usize) {
        if depth >= MAX_CLOSURE_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Reference(id) => {
                if self.seen.insert(*id) {
                    self.queue.push_back(*id);
                }
            }
            Object::Array(items) => {
                // §8.6.5.5's colour space is the array of its name and its profile.
                if let [Object::Name(family), Object::Reference(profile)] = &items[..]
                    && family.as_bytes() == b"ICCBased"
                {
                    self.all_or_nothing.insert(*profile);
                }
                items.iter().for_each(|item| self.references(item, deeper));
            }
            Object::Dictionary(dict) => self.entries(dict, deeper),
            Object::Stream(stream) => {
                // The writer states §7.3.8.2's `/Length` itself, whatever became of the one here.
                let mut dict = stream.dict.clone();
                dict.remove("Length");
                self.entries(&dict, deeper);
            }
            _ => {}
        }
    }

    /// The same for a dictionary's values.
    fn entries(&mut self, dict: &Dictionary, depth: usize) {
        for (key, value) in dict.iter() {
            if let Object::Reference(id) = value
                && matches!(
                    key.as_bytes(),
                    b"FontFile" | b"FontFile2" | b"FontFile3" | b"DestOutputProfile"
                )
            {
                self.all_or_nothing.insert(*id);
            }
            self.references(value, depth);
        }
    }

    /// An object that reads as null: lost, unless the file writes a null there, or never placed it.
    ///
    /// §7.3.10 lets a file name an object it does not define, and that is no loss. Where the table
    /// was rebuilt nobody can say what it placed, and a name without an object is what a cut leaves.
    fn null(&mut self, id: ObjectId) {
        let table = self.document.xref();
        let placed = table.location(id.number).is_some()
            || table.recovered_by_scan()
            || table.declared_and_unread(id.number);
        if placed && self.document.found_at(id.number).is_none() {
            self.looked.gone.insert(id.number);
        }
    }

    /// One stream, unpacked to see whether it goes to its end.
    fn stream(&mut self, id: ObjectId, stream: &Stream) {
        if stream.decryption_failed {
            self.looked.locked.insert(id);
            self.looked.unreadable.insert(id.number);
            return;
        }
        if self.unpacked >= MOST_OF_ALL {
            self.looked.beyond = self.looked.beyond.saturating_add(1);
            return;
        }
        let endless = self.endless.contains(&id.number);
        let packed = stream.dict.get("Filter").is_some();
        match self.document.decoded_within(stream, MOST_OF_ONE) {
            Ok(decoded) => {
                self.unpacked = self.unpacked.saturating_add(decoded.data.len());
                match decoded.damage {
                    // Packed anew, its bytes would pass the check they fail now, and a reader would
                    // no longer know that they are in doubt: it crosses as it stands.
                    Some(damage) if damage.questions_the_bytes() && !damage.stops_short() => {
                        self.looked.doubtful.insert(id.number);
                    }
                    Some(damage) => {
                        if damage.stops_short() {
                            self.looked.incomplete.insert(id.number);
                        }
                        // Half a font packed whole would be taken for the font, where a reader
                        // that meets its damage draws the text with another one.
                        if !(damage.stops_short() && self.all_or_nothing.contains(&id)) {
                            self.rewrite(id, stream, &decoded.data);
                        }
                    }
                    // A packing that came to its own end is whole, `endstream` or none.
                    None if endless && !packed => {
                        self.looked.incomplete.insert(id.number);
                    }
                    None => {}
                }
            }
            Err(StreamRefusal::Filter {
                why: FilterRefusal::TooLarge { .. },
                ..
            }) => {
                // What it took to find out was unpacked all the same.
                self.unpacked = self.unpacked.saturating_add(MOST_OF_ONE);
                self.looked.beyond = self.looked.beyond.saturating_add(1);
            }
            Err(StreamRefusal::Cut(_)) => {
                self.looked.beyond = self.looked.beyond.saturating_add(1);
            }
            // A picture's own packing, or a filter this reader has none for: told by its end alone.
            Err(
                StreamRefusal::External
                | StreamRefusal::Filter {
                    why: FilterRefusal::Unsupported,
                    ..
                },
            ) => {
                if endless {
                    self.looked.incomplete.insert(id.number);
                }
            }
            Err(_) => {
                self.looked.unreadable.insert(id.number);
            }
        }
    }

    /// Keeps `data`, which is as much of the stream as could be read, to be written packed whole.
    fn rewrite(&mut self, id: ObjectId, stream: &Stream, data: &[u8]) {
        let Some(packed) = flate_encode(data, EFFORT) else {
            return;
        };
        let mut dict = stream.dict.clone();
        dict.remove("DecodeParms");
        dict.insert(
            Name::new(&b"Filter"[..]),
            Object::Name(Name::new(&b"FlateDecode"[..])),
        );
        self.looked.rewritten.insert(
            id,
            Object::Stream(Arc::new(Stream {
                dict,
                data: SharedBytes::from(packed),
                decryption_failed: false,
            })),
        );
    }
}
