//! The files a document holds, filed again in the file of its pictures (ADR 11614).
//!
//! A picture of a page says nothing about the spreadsheet beside it, and nothing about the spreadsheet
//! stopped the document from being converted. So every embedded file the document reaches (ISO 32000-2
//! §7.11.4) is filed in the new file's `/EmbeddedFiles`: the ones its own name tree, its catalog and
//! its document parts name, and then the ones an annotation, a page or a structure element does, which
//! the new file has no such object for. The new file is converted as any source is, so **what the
//! target admits of them is decided where it is for every document** — kept, set as appended pages,
//! attached beside one, or removed and named, as the profile answers the rows for embedded files.
//!
//! A file's bytes are the producer's. Its stream is written anew around them with its media type and
//! its parameters, since the filters that carried it, or an encryption, may be what the target
//! forbids. What cannot be filed is named: a file no filter decodes, the encrypted payload of an unencrypted
//! wrapper (§7.6.7), whose reader would look for it where the wrapper put it, and the other files of a
//! set (§7.11.4.2's `/RF`).

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::attachment::{self, Attachment, Relationship, filing};
use pdf_model::{Pages, page_annots};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::text_string::encode_text_string;

use super::super::attach::NO_SPARE_OBJECT;
use super::super::prepare::Spare;
use super::dictionary;

/// The most bytes of files one document's new file is given (`CLAUDE.md` principle 3): past it a file
/// is left out and named.
const MOST_BYTES: usize = 1 << 30;

/// How many files left out are named before the rest are counted.
const MOST_NAMED: usize = 16;

/// The files filed in a file of pictures, and the ones that are not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    /// How many are filed in the new file, for the rows of the target to judge.
    pub filed: usize,
    /// Each one left out, by its name, with why.
    pub left_out: Vec<String>,
}

impl Files {
    /// What became of them, for the report and the file's history; empty where there is none.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut said = Vec::new();
        if self.filed > 0 {
            said.push(format!(
                "{} attached file(s) are filed in it, each then kept as this target and this profile \
                 answer for an attached file",
                self.filed
            ));
        }
        if !self.left_out.is_empty() {
            let named: Vec<&str> = self
                .left_out
                .iter()
                .take(MOST_NAMED)
                .map(String::as_str)
                .collect();
            let more = match self.left_out.len().saturating_sub(MOST_NAMED) {
                0 => String::new(),
                more => format!("; and {more} more"),
            };
            said.push(format!(
                "{} attached file(s) are not in the archive: {}{more}",
                self.left_out.len(),
                named.join("; ")
            ));
        }
        said.join("; ")
    }
}

/// Every file the document reaches, those of its own lists first, each once.
pub(super) fn of(source: &Document) -> Vec<Attachment> {
    let mut found = attachment::attachments(source);
    let listed = found.len();
    for page in Pages::new(source).every().into_iter().flatten() {
        let annotations = page_annots(source, &page.dict);
        for annotation in annotations.as_array().map_or(&[][..], |listed| listed) {
            if let Some(annotation) = source.resolve(annotation).as_dict() {
                found.extend(attachment::of_annotation(source, annotation));
            }
        }
    }
    // A specification any other object names, a page's or a structure element's associated file most
    // often. Only what the document still reaches: a file somebody deleted may lie in it unnamed.
    let reached = super::super::fonts::reached_by_the_output(source, None);
    for id in reached {
        let object = source.get(id);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        if dict.get("EF").is_some() {
            found.extend(attachment::associated_in_array(
                source,
                &[Object::Reference(id)],
            ));
        }
    }
    // The lists may name one file under two names, and both are the producer's; any other way to a file
    // already listed is the same file.
    let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut kept = Vec::with_capacity(found.len());
    for (at, file) in found.into_iter().enumerate() {
        let first = seen.insert(file.stream.data.to_vec());
        if first || at < listed {
            kept.push(file);
        }
    }
    kept
}

/// Files each of `files` in the new file's `catalog`, in `written`.
///
/// # Errors
///
/// That the new file has no object number left.
pub(super) fn carry(
    source: &Document,
    files: &[Attachment],
    (file, spare): (&Document, &mut Spare),
    written: &mut BTreeMap<ObjectId, Object>,
    catalog: &mut Dictionary,
) -> Result<Files, String> {
    let mut out = Files::default();
    if files.is_empty() {
        return Ok(out);
    }
    let of_the_document: Vec<Attachment> = source
        .catalog()
        .map_or_default(|catalog| attachment::associated(source, &catalog));
    let mut names: BTreeMap<Vec<u8>, Object> = BTreeMap::new();
    let mut associated = Vec::new();
    let mut left = MOST_BYTES;
    for one in files {
        if one.payload.is_some() || one.relationship == Relationship::EncryptedPayload {
            out.left_out.push(format!(
                "{}, the encrypted payload of this document",
                one.name
            ));
            continue;
        }
        let Some(bytes) = source.decoded_stream_data(&one.stream) else {
            out.left_out
                .push(format!("{}, whose data no filter decodes", one.name));
            continue;
        };
        let Some(rest) = left.checked_sub(bytes.len()) else {
            out.left_out.push(format!(
                "{}, past the {MOST_BYTES} bytes of files one document is given",
                one.name
            ));
            continue;
        };
        left = rest;
        for (related, _) in one.related_files(source) {
            if Some(&related) != one.file_name.as_ref() && related != one.name {
                out.left_out
                    .push(format!("{related}, a file of the set of {}", one.name));
            }
        }
        let mut take = || spare.take(file).ok_or_else(|| NO_SPARE_OBJECT.to_owned());
        let (stream, specification) = (take()?, take()?);
        written.insert(stream, the_stream(source, one, &bytes));
        let shown = encode_text_string(one.file_name.as_deref().unwrap_or(&one.name));
        let mut stated = filing::file_specification(&shown, stream, one.description.as_deref());
        if let Object::Dictionary(dict) = &mut stated {
            dict.insert(
                Name::new(&b"AFRelationship"[..]),
                Object::Name(Name::new(one.relationship.as_str().as_bytes())),
            );
        }
        written.insert(specification, stated);
        if of_the_document
            .iter()
            .any(|other| other.stream.data == one.stream.data)
        {
            associated.push(Object::Reference(specification));
        }
        names.insert(
            a_name_of_its_own(&one.name, &names),
            Object::Reference(specification),
        );
        out.filed = out.filed.saturating_add(1);
    }
    if names.is_empty() {
        return Ok(out);
    }
    // §7.9.6: the keys of a name tree's node in lexical order, which the map keeps.
    let pairs: Vec<Object> = names
        .into_iter()
        .flat_map(|(key, specification)| [Object::String(key.into()), specification])
        .collect();
    let tree = dictionary([("Names", Object::Array(pairs.into()))]);
    catalog.insert(
        Name::new(&b"Names"[..]),
        Object::Dictionary(dictionary([("EmbeddedFiles", Object::Dictionary(tree))])),
    );
    if !associated.is_empty() {
        catalog.insert(Name::new(&b"AF"[..]), Object::Array(associated.into()));
    }
    Ok(out)
}

/// The embedded file stream of `bytes`, with the media type and the parameters `one` states (Tables 44
/// and 45).
fn the_stream(source: &Document, one: &Attachment, bytes: &[u8]) -> Object {
    let mut stream = filing::embedded_file_stream(bytes, one.media_type.as_deref(), None);
    let stated = source.get_key(&one.stream.dict, "Params");
    if let (Object::Stream(stream), Some(stated)) = (&mut stream, stated.as_dict()) {
        let stream = std::sync::Arc::make_mut(stream);
        let written = source.get_key(&stream.dict, "Params");
        let mut parameters = written.as_dict().cloned().unwrap_or_default();
        // The size and the checksum are of the bytes written here; the dates are the producer's.
        for key in ["CreationDate", "ModDate"] {
            if let value @ Object::String(_) = source.get_key(stated, key) {
                parameters.insert(Name::new(key.as_bytes()), value);
            }
        }
        stream
            .dict
            .insert(Name::new(&b"Params"[..]), Object::Dictionary(parameters));
    }
    stream
}

/// `name` as a key none of `taken` is: with a number after it where another file has it.
fn a_name_of_its_own(name: &str, taken: &BTreeMap<Vec<u8>, Object>) -> Vec<u8> {
    let mut key = encode_text_string(name);
    let mut number = 2_usize;
    while taken.contains_key(&key) {
        key = encode_text_string(&format!("{name} ({number})"));
        number = number.saturating_add(1);
    }
    key
}
