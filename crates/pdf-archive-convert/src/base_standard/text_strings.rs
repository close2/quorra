//! The text strings a dictionary states with bytes their encoding defines no character for, written
//! as the characters this reader reads in them (ISO 32000-2 §7.9.2.2, ADR 11584).
//!
//! ISO 19005 section 5.1 asks the base standard of the file, and a text string holds one of its three
//! encodings. A bookmark's title that ends in the zero byte of the program that wrote it holds a byte
//! `PDFDocEncoding` leaves undefined, and the whole-file rewrite carries it: it is the string's value,
//! not its spelling. So the string is written again without it, by the rule the document information
//! has (ADR 9857): zero bytes at the end are no character and cost nothing, and any other undefined
//! byte is the loss [`crate::Loss::DamagedDataAsDecoded`], since what the producer meant by it is not
//! in the file.
//!
//! Only entries that are text for a person are touched ([`KEYS`]). A field's `/T` is not among them:
//! an action finds a field by it.

use std::collections::BTreeSet;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::text_string::{encode_text_string, is_text_string};

use super::super::prepare::text_bytes;

/// The entries of the standard's dictionaries that are a text string wherever a string stands under
/// them: a bookmark's or a file's title, an annotation's text and subject, a field's description, a
/// structure element's texts, a layer's or a configuration's name, a page label's prefix, and a file
/// specification's description.
const KEYS: [&str; 10] = [
    "Title",
    "Contents",
    "Subj",
    "TU",
    "Alt",
    "ActualText",
    "E",
    "Name",
    "P",
    "Desc",
];

/// How deep a value is read.
const MOST_DEPTH: usize = 64;

/// The most strings a report names; the rest are counted.
const MOST_NAMED: usize = 64;

/// The strings of one document that are written again.
#[derive(Debug, Default)]
pub(in super::super) struct Restated {
    /// The objects that hold one.
    at: BTreeSet<ObjectId>,
    /// Each string, for the report.
    named: Vec<String>,
    /// How many there are.
    count: usize,
    /// Whether one held an undefined byte other than a zero at its end.
    pub(super) lossy: bool,
}

impl Restated {
    /// Reads every object of `document`.
    pub(super) fn of(document: &Document) -> Self {
        let mut out = Self::default();
        for number in document.xref().object_numbers() {
            let id = document.defined_id(number);
            let object = document.get(id);
            let mut found = Vec::new();
            if value(&object, 0, &mut |key, bytes| {
                found.push((key, bytes.to_vec()));
            })
            .is_none()
            {
                continue;
            }
            out.at.insert(id);
            for (key, bytes) in found {
                out.count = out.count.saturating_add(1);
                let zeros = text_bytes::zeros_at_the_end(&bytes);
                let kept = bytes
                    .get(..bytes.len().saturating_sub(zeros))
                    .unwrap_or_default();
                let undefined = text_bytes::defined(kept).1.len();
                out.lossy |= undefined > 0;
                if out.named.len() < MOST_NAMED {
                    out.named.push(format!(
                        "the text string /{key} in object {} {} is written without {}",
                        id.number,
                        id.generation,
                        if undefined > 0 {
                            format!(
                                "the {} byte(s) its encoding defines no character for \
                                 (damaged-data-as-decoded)",
                                undefined.saturating_add(zeros)
                            )
                        } else {
                            format!(
                                "the {zeros} zero byte(s) at its end, which hold no character, so \
                                 nothing is lost"
                            )
                        }
                    ));
                }
            }
        }
        out
    }

    /// The report's lines, the last a count of those not named.
    pub(in super::super) fn sentences(&self) -> Vec<String> {
        let mut out = self.named.clone();
        let more = self.count.saturating_sub(self.named.len());
        if more > 0 {
            out.push(format!("and {more} text string(s) more, in the same way"));
        }
        out
    }

    /// Object `id`'s value with its strings written again; `None` where it holds none.
    pub(in super::super) fn written(&self, id: ObjectId, stated: &Object) -> Option<Object> {
        if !self.at.contains(&id) {
            return None;
        }
        value(stated, 0, &mut |_, _| {})
    }
}

/// `stated` with every such string in it written again, each handed to `met`; `None` where it holds
/// none.
fn value(
    stated: &Object,
    depth: usize,
    met: &mut dyn FnMut(&'static str, &[u8]),
) -> Option<Object> {
    if depth > MOST_DEPTH {
        return None;
    }
    let deeper = depth.saturating_add(1);
    match stated {
        Object::Array(items) => {
            let mut written: Option<Vec<Object>> = None;
            for (at, item) in items.iter().enumerate() {
                if let Some(changed) = value(item, deeper, met) {
                    let out = written.get_or_insert_with(|| items.to_vec());
                    if let Some(slot) = out.get_mut(at) {
                        *slot = changed;
                    }
                }
            }
            written.map(|items| Object::Array(items.into()))
        }
        Object::Dictionary(dict) => dictionary(dict, deeper, met).map(Object::Dictionary),
        Object::Stream(stream) => {
            let dict = dictionary(&stream.dict, deeper, met)?;
            let mut stream = Stream::clone(stream);
            stream.dict = dict;
            Some(Object::Stream(std::sync::Arc::new(stream)))
        }
        _ => None,
    }
}

/// [`value`] of a dictionary's entries. A signature dictionary's `/Contents` is the signature and
/// not a text (ISO 32000-2 Table 255), so one stating a `/ByteRange` is left alone.
fn dictionary(
    dict: &Dictionary,
    depth: usize,
    met: &mut dyn FnMut(&'static str, &[u8]),
) -> Option<Dictionary> {
    if dict.get("ByteRange").is_some() {
        return None;
    }
    let mut written: Option<Dictionary> = None;
    for key in KEYS {
        if let Some(Object::String(bytes)) = dict.get(key)
            && !is_text_string(bytes)
        {
            met(key, bytes);
            let zeros = text_bytes::zeros_at_the_end(bytes);
            let kept = bytes
                .get(..bytes.len().saturating_sub(zeros))
                .unwrap_or_default();
            let text = encode_text_string(&text_bytes::defined(kept).0);
            written
                .get_or_insert_with(|| dict.clone())
                .insert(Name::new(key.as_bytes()), Object::String(text.into()));
        }
    }
    for (key, entry) in dict.iter() {
        if let Some(changed) = value(entry, depth, met) {
            written
                .get_or_insert_with(|| dict.clone())
                .insert(key.clone(), changed);
        }
    }
    written
}
