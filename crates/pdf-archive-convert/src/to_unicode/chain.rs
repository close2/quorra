//! A font's own `/ToUnicode` with the whole chain of maps it is based on.
//!
//! ISO 32000-2 §9.10.3 has a map name the one it is based on (Table 118's `/UseCMap`) and bounds no
//! chain of them. The reader follows a chain to a depth of its own, which bounds what a page costs to
//! open. The converter decides what an archive says for good, so it takes the chain up again where the
//! reader left it: what a map past that depth says of a code is the file's word for it, and §9.10.2
//! reads it before the name an encoding gives. Every route that asks what a code means asks this one
//! ([`super::said`]).
//!
//! **A chain is read once for a file, whichever fonts name it.** Fonts of one producer often share a
//! base, and a file may have a thousand of them name one long chain. Each stretch of it is kept by the
//! object it begins at, so all of them together cost each map once for each depth it stands at. What is
//! kept is bounded by [`MOST_KEPT`], and one chain by [`MOST_CUTS_FOLLOWED`]. Past either the chain is
//! not whole, and that is said.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use pdf_font::Code;
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{said_unknown, usable};
use crate::font_maps::based_on;

/// How many times the chain of one map is taken up again where the depth this reader follows cut it: a
/// bound on time.
const MOST_CUTS_FOLLOWED: usize = 256;

/// How many bytes of maps read past that depth are kept for one file, as
/// [`ToUnicode::resident_bytes`] counts them: a bound on memory, and so on the time spent reading them,
/// since none is read past it.
const MOST_KEPT: usize = 64 << 20;

/// What a font's own `/ToUnicode` states, the maps it is based on included.
#[derive(Debug)]
pub(in super::super) struct Stated {
    /// The map as this reader reads it: itself and its chain to the depth it follows.
    read: ToUnicode,
    /// The rest of the chain, nearest first, each map read with what it is based on.
    deeper: Vec<Arc<ToUnicode>>,
    /// Why this converter did not read the chain to its end, where it did not.
    unread: Option<MapUnread>,
    /// Whether that is a bound of its own.
    is_cut: bool,
}

impl Stated {
    /// The map of `font`; `None` where it names no stream.
    pub(in super::super) fn of(document: &Document, font: &Dictionary) -> Option<Self> {
        let stated = document.get_key(font, "ToUnicode");
        let dict = &stated.as_stream()?.dict;
        let read = pdf_font::to_unicode(document, font);
        let mut out = Self {
            deeper: Vec::new(),
            unread: read.unread_map(),
            is_cut: false,
            read,
        };
        let mut next = based_on(document, dict, &out.read);
        let mut entered = BTreeSet::new();
        while let Some(base) = next {
            // A stream is an object of its own (§7.3.8.1), and a published map's name is read by who
            // has it.
            let Some((at, held)) = base.as_reference().map(|at| document.place_of(at)) else {
                break;
            };
            if held.is_null() || !entered.insert(at) {
                // It names no map (§7.3.10), or leads back to one already read, and says nothing more.
                out.unread = None;
                break;
            }
            let Object::Stream(stream) = held else {
                break;
            };
            let read = (out.deeper.len() < MOST_CUTS_FOLLOWED)
                .then(|| stretch(document, at, &stream.dict))
                .flatten();
            let Some(stretch) = read else {
                out.is_cut = true;
                break;
            };
            out.unread = stretch.map.unread_map();
            out.deeper.push(stretch.map);
            next = stretch.next;
        }
        Some(out)
    }

    /// `read` alone, as a reader has it that follows no chain past this one's depth.
    pub(super) fn to_the_depth(&self) -> Self {
        Self {
            read: self.read.clone(),
            deeper: Vec::new(),
            unread: self.read.unread_map(),
            is_cut: false,
        }
    }

    /// The map as this reader reads it.
    pub(in super::super) const fn read(&self) -> &ToUnicode {
        &self.read
    }

    /// Whether a bound of this converter's own ended the reading of the chain.
    pub(super) const fn is_cut(&self) -> bool {
        self.is_cut
    }

    /// Why a map of the chain was not read, where one was not.
    pub(super) const fn unread_map(&self) -> Option<MapUnread> {
        self.unread
    }

    /// The first map of the chain to say anything of `code`.
    fn nearest(&self, code: Code) -> Option<&ToUnicode> {
        std::iter::once(&self.read)
            .chain(self.deeper.iter().map(AsRef::as_ref))
            .find(|map| usable(map, code).is_some() || said_unknown(map, code).is_some())
    }

    /// The characters the chain gives `code`, where they are ones an archive may read.
    pub(super) fn usable(&self, code: Code) -> Option<String> {
        self.nearest(code).and_then(|map| usable(map, code))
    }

    /// What the chain gives a code it says is unknown.
    pub(super) fn said_unknown(&self, code: Code) -> Option<String> {
        self.nearest(code).and_then(|map| said_unknown(map, code))
    }
}

/// A map of a chain read with what it is based on, to the depth this reader follows.
#[derive(Debug, Clone)]
struct Stretch {
    map: Arc<ToUnicode>,
    /// What the last map read names, where that depth is what ended the reading.
    next: Option<Object>,
}

/// The stretches read for one file, by the object each begins at.
#[derive(Debug, Default)]
struct Stretches(Mutex<Kept>);

#[derive(Debug, Default)]
struct Kept {
    by_object: BTreeMap<ObjectId, Stretch>,
    bytes: usize,
}

/// The stretch that begins at the stream `at`, whose dictionary is `dict`; `None` past [`MOST_KEPT`].
fn stretch(document: &Document, at: ObjectId, dict: &Dictionary) -> Option<Stretch> {
    let kept = document.derived::<Stretches>();
    // A thread that panicked while it held the lock left whole entries.
    let mut kept = kept.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept.by_object.get(&at) {
        return Some(known.clone());
    }
    if kept.bytes >= MOST_KEPT {
        return None;
    }
    let mut font = Dictionary::new();
    font.insert(Name::new(b"ToUnicode".as_slice()), Object::Reference(at));
    #[cfg(test)]
    READ.with(|read| read.set(read.get().saturating_add(1)));
    let map = pdf_font::to_unicode(document, &font);
    kept.bytes = kept.bytes.saturating_add(map.resident_bytes());
    let read = Stretch {
        next: based_on(document, dict, &map),
        map: Arc::new(map),
    };
    kept.by_object.insert(at, read.clone());
    Some(read)
}

#[cfg(test)]
thread_local! {
    /// How many stretches this thread has read.
    static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::{MOST_CUTS_FOLLOWED, READ, Stated};
    use pdf_font::Code;
    use pdf_font::tounicode::MapUnread;
    use pdf_syntax::Document;
    use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

    /// A file of `length` maps, object 2 on, each based on the next, the last alone stating a code.
    fn chain(length: usize) -> Document {
        let mut out = String::from("%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n");
        let last = length.saturating_add(1);
        for number in 2..=last {
            let (base, body) = if number == last {
                (String::new(), "1 beginbfchar\n<41> <0391>\nendbfchar\n")
            } else {
                (format!("/UseCMap {} 0 R", number.saturating_add(1)), "")
            };
            let data = format!(
                "begincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n{body}endcmap\n"
            );
            let _ = write!(
                out,
                "{number} 0 obj\n<< /Type /CMap {base} /Length {} >>\nstream\n{data}\nendstream\n\
                 endobj\n",
                data.len()
            );
        }
        out.push_str("trailer\n<< /Root 1 0 R >>\n");
        Document::open(out.into_bytes()).expect("it opens")
    }

    fn font(map: u32) -> Dictionary {
        let mut font = Dictionary::new();
        font.insert(
            Name::new(b"ToUnicode".as_slice()),
            Object::Reference(ObjectId::new(map, 0)),
        );
        font
    }

    /// Fifty fonts that name one chain cost what one does (§9.10.3 lets any number of maps be based on
    /// one), and each has the character the end of it states.
    #[test]
    fn a_chain_many_fonts_name_is_read_once() {
        let once = |fonts: usize| {
            let document = chain(60);
            READ.with(|read| read.set(0));
            for _ in 0..fonts {
                let stated = Stated::of(&document, &font(2)).expect("a stream");
                assert_eq!(
                    stated.usable(Code::single_byte(0x41)).as_deref(),
                    Some("\u{391}")
                );
                assert_eq!(stated.unread_map(), None);
            }
            READ.with(std::cell::Cell::get)
        };
        let for_one_font = once(1);
        assert!(
            for_one_font > 5,
            "the chain passes the reader's depth: {for_one_font}"
        );
        assert_eq!(once(50), for_one_font);
        // Fonts that enter it at every map of it cost no more than each map once.
        let document = chain(60);
        READ.with(|read| read.set(0));
        for map in 2..62 {
            assert!(Stated::of(&document, &font(map)).is_some());
        }
        assert!(READ.with(std::cell::Cell::get) <= 60);
    }

    /// A chain past the bound is said to be, and none is read past it.
    #[test]
    fn a_chain_past_the_bound_is_cut() {
        let document = chain(MOST_CUTS_FOLLOWED * 6 + 10);
        let stated = Stated::of(&document, &font(2)).expect("a stream");
        assert!(stated.is_cut());
        assert_eq!(stated.unread_map(), Some(MapUnread::PastTheDepth));
        assert_eq!(stated.usable(Code::single_byte(0x41)), None);
    }
}
