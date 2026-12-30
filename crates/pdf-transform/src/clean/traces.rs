//! What a file says of who made it, with what and when, and what programs left in it for
//! themselves, taken out of the objects that say it.
//!
//! **Always**, since no reader shows it:
//!
//! - ISO 32000-2 §14.5's `/PieceInfo`: data private to the program that wrote it, which may be the
//!   whole page as it stood on some earlier day;
//! - §12.3.4's `/Thumb`: a small picture of the page as it was when it was made. A reader draws its
//!   own.
//!
//! **Where a person ticks *who and when***:
//!
//! - §14.3.3's information dictionary, but for the title, the subject, the keywords and
//!   `/Trapped`, which say what the document is and not who made it;
//! - §14.3.2's packet of the document, likewise: the same three, the languages, and what it claims
//!   to conform to. One that cannot be read or edited goes whole. The packet of any other object
//!   goes;
//! - `/LastModified` of a page, a form or any other object that states it;
//! - the name (`/T`), the date (`/M`) and the day (`/CreationDate`) of a note that stays, and the
//!   date of any other annotation. A field's `/T` is its name and stays;
//! - the dates of §7.11.4's embedded files;
//! - the program named in a layer (§8.11.4.4's `/CreatorInfo`) and in its settings (`/Creator`);
//! - what a camera or a program wrote into a JPEG beside the picture (`jpeg`).
//!
//! The samples of a picture, a font program and the text of the pages are never touched.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use pdf_model::submission::is_markup;
use pdf_model::xmp;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::MAX_CLOSURE_DEPTH;

use super::Changed;

/// The entries of §14.3.3's Table 349 that say what the document is.
const ABOUT_THE_DOCUMENT: [&str; 4] = ["Title", "Subject", "Keywords", "Trapped"];

/// The schemas of a packet whose every property is a claim about the file and not about its maker:
/// ISO 14289's and ISO 19005's identification, and the description of a schema.
const CLAIMS: [&str; 3] = [
    "http://www.aiim.org/pdfua/ns/id/",
    "http://www.aiim.org/pdfa/ns/id/",
    "http://www.aiim.org/pdfa/ns/extension/",
];

/// The properties of the other schemas that say what the document is.
const DESCRIBING: [(&str, &str); 7] = [
    ("http://purl.org/dc/elements/1.1/", "title"),
    ("http://purl.org/dc/elements/1.1/", "description"),
    ("http://purl.org/dc/elements/1.1/", "subject"),
    ("http://purl.org/dc/elements/1.1/", "language"),
    ("http://purl.org/dc/elements/1.1/", "format"),
    ("http://ns.adobe.com/pdf/1.3/", "Keywords"),
    ("http://ns.adobe.com/pdf/1.3/", "Trapped"),
];

/// What the document is with the traces gone.
pub(super) struct Kept {
    /// The objects that change.
    pub(super) changed: Changed,
    /// The information dictionary, where it is to be another than the document's.
    pub(super) information: Option<Dictionary>,
}

/// The objects of `document` that say something of its making, without it.
///
/// `who` is the person's tick; without it only what no reader shows goes.
pub(super) fn without(document: &Document, root: ObjectId, who: bool) -> Kept {
    let scrub = Scrub {
        document,
        root,
        who,
    };
    let mut starts = vec![Object::Reference(root)];
    if !who {
        starts.extend(document.trailer().get("Info").cloned());
    }
    let mut changed = Changed::new();
    let mut packet = None;
    if who && let Some((id, new)) = scrub.packet() {
        packet = Some(id);
        // An unchanged packet is no change, so that a copy read again has none.
        if let Some(new) = new {
            changed.insert(id, new);
        }
    }
    reached(document, starts, |id, object| {
        if packet == Some(id) {
            return changed.get(&id).cloned();
        }
        let new = scrub.object(id, object)?;
        changed.insert(id, new.clone());
        Some(new)
    });
    Kept {
        changed,
        information: if who { scrub.information() } else { None },
    }
}

/// Every object `starts` lead to, each handed to `look` once with what it holds; where `look`
/// answers another object, the walk follows that one.
pub(super) fn reached(
    document: &Document,
    starts: Vec<Object>,
    mut look: impl FnMut(ObjectId, &Object) -> Option<Object>,
) -> HashSet<ObjectId> {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();
    for start in starts {
        references(&start, 0, &mut |id| queue.push_back(id));
    }
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        let object = document.get(id);
        let new = look(id, &object);
        references(new.as_ref().unwrap_or(&object), 0, &mut |id| {
            queue.push_back(id);
        });
    }
    seen
}

/// Every reference written in `value`, but for a stream's `/Length`, which its writer states anew.
fn references(value: &Object, depth: usize, found: &mut impl FnMut(ObjectId)) {
    if depth >= MAX_CLOSURE_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => found(*id),
        Object::Array(items) => {
            for item in items.iter() {
                references(item, deeper, found);
            }
        }
        Object::Dictionary(dict) => {
            for (_, item) in dict.iter() {
                references(item, deeper, found);
            }
        }
        Object::Stream(stream) => {
            for (key, item) in stream.dict.iter() {
                if key.as_bytes() != b"Length" {
                    references(item, deeper, found);
                }
            }
        }
        _ => {}
    }
}

/// What is taken out of one document's objects.
struct Scrub<'a> {
    document: &'a Document,
    root: ObjectId,
    who: bool,
}

impl Scrub<'_> {
    /// `object` without its traces, or nothing where it has none.
    fn object(&self, id: ObjectId, object: &Object) -> Option<Object> {
        self.value(object, id == self.root, 0)
    }

    /// The same of a value inside an object.
    fn value(&self, value: &Object, is_the_catalog: bool, depth: usize) -> Option<Object> {
        if depth >= MAX_CLOSURE_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => {
                let mut new = None;
                for (at, item) in items.iter().enumerate() {
                    if let Some(item) = self.value(item, false, deeper) {
                        let items: &mut Vec<Object> = new.get_or_insert_with(|| items.to_vec());
                        if let Some(place) = items.get_mut(at) {
                            *place = item;
                        }
                    }
                }
                new.map(|items| Object::Array(items.into()))
            }
            Object::Dictionary(dict) => self
                .dictionary(dict, false, is_the_catalog, deeper)
                .map(Object::Dictionary),
            Object::Stream(stream) => {
                let dict = self.dictionary(&stream.dict, true, false, deeper);
                let data = if self.who && jpeg::is_one(self.document, &stream.dict) {
                    jpeg::without_what_stands_beside(&stream.data)
                } else {
                    None
                };
                if dict.is_none() && data.is_none() {
                    return None;
                }
                Some(Object::Stream(Arc::new(Stream {
                    dict: dict.unwrap_or_else(|| stream.dict.clone()),
                    data: data.map_or_else(|| stream.data.clone(), Into::into),
                    decryption_failed: stream.decryption_failed,
                })))
            }
            _ => None,
        }
    }

    /// The same of a dictionary, a stream's own among them.
    fn dictionary(
        &self,
        dict: &Dictionary,
        of_a_stream: bool,
        is_the_catalog: bool,
        depth: usize,
    ) -> Option<Dictionary> {
        let kind = Kind::of(self.document, dict, of_a_stream);
        let mut new: Option<Dictionary> = None;
        for (key, value) in dict.iter() {
            if self.goes(dict, &kind, key, value, is_the_catalog) {
                new.get_or_insert_with(|| dict.clone())
                    .remove(&String::from_utf8_lossy(key.as_bytes()));
            } else if let Some(value) = self
                .dates_of_a_file(of_a_stream, key, value)
                .or_else(|| self.value(value, false, depth))
            {
                new.get_or_insert_with(|| dict.clone())
                    .insert(key.clone(), value);
            }
        }
        new
    }

    /// Whether an entry is a trace.
    ///
    /// A dictionary may also be a table of names a producer chose, a page's fonts say, in which a
    /// key means nothing: so an entry goes only where the dictionary says what it is, or the entry
    /// has the value the standard gives it and no table would.
    fn goes(
        &self,
        dict: &Dictionary,
        kind: &Kind,
        key: &Name,
        value: &Object,
        is_the_catalog: bool,
    ) -> bool {
        let holds = |what: fn(&Object) -> bool| what(&self.document.resolve(value));
        let is_text = |value: &Object| matches!(value, Object::String(_));
        match key.as_bytes() {
            b"PieceInfo" => kind.says_what_it_is && holds(|value| value.as_dict().is_some()),
            b"Thumb" => kind.is_a_page && holds(|value| value.as_stream().is_some()),
            _ if !self.who => false,
            b"LastModified" => kind.says_what_it_is && holds(is_text),
            // The document's own is edited, by `packet`.
            b"Metadata" => {
                kind.says_what_it_is
                    && !is_the_catalog
                    && holds(|value| value.as_stream().is_some())
            }
            b"M" => kind.is_an_annotation && holds(is_text),
            b"T" | b"CreationDate" => {
                kind.is_an_annotation && is_markup(self.document, dict) && holds(is_text)
            }
            b"CreatorInfo" => holds(|value| {
                value
                    .as_dict()
                    .is_some_and(|info| info.get("Creator").is_some())
            }),
            b"Creator" => kind.is_a_setting_of_layers && holds(is_text),
            _ => false,
        }
    }

    /// An embedded file's `/Params` (§7.11.4) without the days it was made and changed.
    fn dates_of_a_file(&self, of_a_stream: bool, key: &Name, value: &Object) -> Option<Object> {
        if !(self.who && of_a_stream && key.as_bytes() == b"Params") {
            return None;
        }
        let stated = self.document.resolve(value);
        let mut params = stated.as_dict()?.clone();
        let created = params.remove("CreationDate").is_some();
        let changed = params.remove("ModDate").is_some();
        (created || changed).then_some(Object::Dictionary(params))
    }

    /// The information dictionary with what says what the document is, or nothing where the
    /// document's own says no more than that.
    fn information(&self) -> Option<Dictionary> {
        let stated = self.document.get_key(self.document.trailer(), "Info");
        let stated = stated.as_dict()?;
        let mut kept = Dictionary::new();
        for key in ABOUT_THE_DOCUMENT {
            let value = self.document.get_key(stated, key);
            if matches!(value, Object::String(_) | Object::Name(_)) {
                kept.insert(Name::new(key.as_bytes()), value);
            }
        }
        (kept.len() < stated.len()).then_some(kept)
    }

    /// The catalog's packet: the object it is, and what stands in its place where that is another.
    fn packet(&self) -> Option<(ObjectId, Option<Object>)> {
        let catalog = self.document.get(self.root);
        let id = catalog.as_dict()?.get("Metadata")?.as_reference()?;
        let object = self.document.get(id);
        let Some(stream) = object.as_stream() else {
            return Some((id, Some(Object::Null)));
        };
        let edited = self
            .document
            .decoded_stream_data(stream)
            .and_then(|packet| Some((describing_only(&packet)?, packet)));
        let new = match edited {
            Some((new, old)) if new == *old => None,
            // A packet that cannot be read is not known to be free of what was to go.
            None => Some(Object::Null),
            Some((new, _)) => {
                Some(crate::update::metadata_stream(&stream.dict, new).unwrap_or(Object::Null))
            }
        };
        Some((id, new))
    }
}

/// What a dictionary is, as far as a trace depends on it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one question asked of a dictionary, and a broken file answers any of them with \
              any other"
)]
struct Kind {
    /// It has a `/Type`, or is a stream's: no table of names.
    says_what_it_is: bool,
    /// §7.7.3.3's page.
    is_a_page: bool,
    /// §12.5.2's annotation, known by the two entries every one has.
    is_an_annotation: bool,
    /// §8.11.4.3's configuration of the layers.
    is_a_setting_of_layers: bool,
}

impl Kind {
    fn of(document: &Document, dict: &Dictionary, of_a_stream: bool) -> Self {
        let kind = document.get_key(dict, "Type");
        let is_named = |key: &str| document.get_key(dict, key).as_name().is_some();
        Self {
            says_what_it_is: of_a_stream || kind.as_name().is_some(),
            is_a_page: kind.as_name().is_some_and(|name| *name == "Page"),
            is_an_annotation: !of_a_stream
                && is_named("Subtype")
                && document.get_key(dict, "Rect").as_array().is_some(),
            is_a_setting_of_layers: !of_a_stream
                && ["Order", "ON", "OFF"]
                    .iter()
                    .any(|key| document.get_key(dict, key).as_array().is_some()),
        }
    }
}

/// `packet` with only what says what the document is; nothing where it cannot be read or edited, or
/// where what was to go is still in what was written.
fn describing_only(packet: &[u8]) -> Option<Vec<u8>> {
    let gone = |packet: &[u8]| -> Option<Vec<xmp::Name>> {
        Some(
            xmp::Xmp::parse(packet)
                .ok()?
                .properties()
                .iter()
                .map(|(name, _)| name)
                .filter(|name| {
                    let (namespace, local) = (name.namespace.as_str(), name.local.as_str());
                    !CLAIMS.contains(&namespace) && !DESCRIBING.contains(&(namespace, local))
                })
                .cloned()
                .collect(),
        )
    };
    // The reader of packets forgives what is cut off or stands in a comment, and answers for the rest
    // alone: what it says nothing of may say who.
    let text = std::str::from_utf8(packet).ok()?;
    if text.contains("<!--") || !text.contains("</rdf:RDF") {
        return None;
    }
    let cleared = xmp::remove(packet, &gone(packet)?).ok()?;
    let cleared = without_the_toolkit(&cleared)?;
    gone(&cleared)?.is_empty().then_some(cleared)
}

/// `packet` without the attribute `x:xmptk` of its outermost element, which names the program that
/// wrote it.
fn without_the_toolkit(packet: &[u8]) -> Option<Vec<u8>> {
    const TOOLKIT: &str = "x:xmptk";
    let text = std::str::from_utf8(packet).ok()?;
    let Some(at) = text.find(TOOLKIT) else {
        return Some(packet.to_vec());
    };
    let (before, rest) = text.split_at(at);
    let rest = rest.strip_prefix(TOOLKIT)?.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (_, after) = rest.strip_prefix(quote)?.split_once(quote)?;
    Some(format!("{}{after}", before.trim_end()).into_bytes())
}

/// What stands in a JPEG beside the picture.
pub(super) mod jpeg {
    use pdf_syntax::Document;
    use pdf_syntax::object::Dictionary;

    /// Whether the stream is a JPEG and nothing around it: §7.4.8's filter alone.
    pub(super) fn is_one(document: &Document, dict: &Dictionary) -> bool {
        let filter = document.get_key(dict, "Filter");
        let alone = match filter.as_array() {
            Some([one]) => document.resolve(one),
            Some(_) => return false,
            None => filter,
        };
        alone
            .as_name()
            .is_some_and(|name| *name == "DCTDecode" || *name == "DCT")
    }

    /// The file without the segments a camera or a program writes about itself — APP1, which holds
    /// Exif and a packet of its own, APP13, which holds the maker's name in a press agency's form,
    /// and a comment — or nothing where it has none.
    ///
    /// ISO/IEC 10918-1 B.1.1.4 gives every segment before the first scan its length, and the decoder
    /// reads none of these three. What decides colours, APP2's profile and APP14's transform, stays,
    /// and so does every byte from the first scan on. A file whose segments do not follow one
    /// another is left as it is.
    pub(super) fn without_what_stands_beside(data: &[u8]) -> Option<Vec<u8>> {
        const START_OF_SCAN: u8 = 0xda;
        let mut kept = data.get(..2)?.to_vec();
        if kept != [0xff, 0xd8] {
            return None;
        }
        let mut at = 2usize;
        let mut dropped = false;
        loop {
            let [0xff, marker] = *data.get(at..at.checked_add(2)?)? else {
                return None;
            };
            if marker == START_OF_SCAN {
                kept.extend_from_slice(data.get(at..)?);
                return dropped.then_some(kept);
            }
            let stated = data.get(at.checked_add(2)?..at.checked_add(4)?)?;
            let length = usize::from(u16::from_be_bytes([*stated.first()?, *stated.get(1)?]));
            let end = at.checked_add(2)?.checked_add(length)?;
            let segment = data.get(at..end)?;
            if length < 2 {
                return None;
            }
            if matches!(marker, 0xe1 | 0xed | 0xfe) {
                dropped = true;
            } else {
                kept.extend_from_slice(segment);
            }
            at = end;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::without_what_stands_beside;

        /// ISO/IEC 10918-1 B.1.1.4: a segment is its marker, two bytes of length that count
        /// themselves, and the rest. The three that say who or when go; the tables, the colour
        /// transform and the scan stay byte for byte.
        #[test]
        fn a_picture_forgets_its_camera_and_keeps_its_scan() {
            let segment = |marker: u8, body: &[u8]| {
                let length = u16::try_from(body.len().saturating_add(2)).unwrap_or(2);
                [&[0xff, marker], &length.to_be_bytes()[..], body].concat()
            };
            let scan = [0xff, 0xda, 0, 3, 1, 9, 9, 0xff, 0xd9];
            let tables = segment(0xdb, b"tables");
            let colours = segment(0xee, b"Adobe");
            let whole = [
                &[0xff, 0xd8][..],
                &segment(0xe1, b"Exif\0\0Ada"),
                &tables,
                &segment(0xfe, b"made by a program"),
                &colours,
                &segment(0xed, b"Photoshop"),
                &scan,
            ]
            .concat();
            let bare = [&[0xff, 0xd8][..], &tables, &colours, &scan].concat();
            assert_eq!(without_what_stands_beside(&whole), Some(bare.clone()));
            assert_eq!(
                without_what_stands_beside(&bare),
                None,
                "and there is nothing left"
            );
            assert_eq!(without_what_stands_beside(&whole[..12]), None, "cut short");
            assert_eq!(without_what_stands_beside(b"no picture"), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::describing_only;

    /// §14.3.2: what the document is stays, who made it and with what goes, the program named by
    /// the wrapper among it; and a packet that has nothing to lose is the same bytes.
    #[test]
    fn a_packet_keeps_the_title_and_the_claim() {
        let packet = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="A Toolkit 9"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:pdfuaid="http://www.aiim.org/pdfua/ns/id/" xmp:CreatorTool="A Program" pdfuaid:part="1">
<dc:title><rdf:Alt><rdf:li xml:lang="x-default">The Report</rdf:li></rdf:Alt></dc:title>
<dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator>
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#;
        let Some(kept) = describing_only(packet) else {
            panic!("the packet can be edited");
        };
        let text = String::from_utf8_lossy(&kept);
        assert!(text.contains("The Report") && text.contains("pdfuaid:part=\"1\""));
        for gone in ["Ada", "A Program", "A Toolkit"] {
            assert!(!text.contains(gone), "{gone} is still in {text}");
        }
        assert_eq!(describing_only(&kept).as_deref(), Some(kept.as_slice()));
        assert_eq!(describing_only(b"<x:xmpmeta"), None);
        let noted = text.replace("<dc:title>", "<!-- by Ada --><dc:title>");
        assert_eq!(describing_only(noted.as_bytes()), None);
    }
}
