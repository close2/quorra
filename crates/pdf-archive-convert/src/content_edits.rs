//! One editor for the content streams: every repair of a stream in turn, each reading the bytes
//! the one before it left.
//!
//! # Why the repairs are composed
//!
//! ISO 32000-2 §7.8.2 makes a content stream one sequence of instructions, and one stream may need
//! several of this crate's repairs at once: an inline image under `LZWDecode` that also states
//! `/I true` needs its data written again and its entry written `false`, each authorised by its own
//! row. Two repairs that each start from the producer's bytes write two streams, of which one can
//! be kept. Here each starts from [`ContentEdits::stream`], so the last stream written carries
//! every repair, and the one object `super::rewrite` writes is that one.
//!
//! # The order, and why it is this one
//!
//! 1. `super::hexadecimal`: the assumed digit written, so that every later reader of the bytes
//!    meets strings of whole bytes.
//! 2. `super::languages`: values inside property lists, which no other repair reads.
//! 3. `super::as_drawn`: the numbers and operators this reader repaired are written out, and the
//!    data of an inline image it never decoded is cut, so that what follows reads tokens and images
//!    that need no repair.
//! 4. `super::inline_smoothing`: one value inside a `BI` dictionary.
//! 5. `super::inline_filters`: the data and the filter of the same images, whose `/L` it restates.
//! 6. `super::type3_widths`: a glyph procedure's first operand. After the five above, because it
//!    may write a copy of the procedure for a second font, and the copy is made of what they left.
//! 7. `super::ascii_data` and `super::base_standard`: a damaged stream as the bytes decoded from
//!    it, for a stream none of the above wrote; one of them that did wrote it from those bytes.
//! 8. `super::integer_reals`: a period after an operand past the integer bound, once the
//!    photographs are known, among them an operand step 3 wrote.
//!
//! No step makes work for one before it: no written digit, value, number or `FlateDecode` is one an
//! earlier step answers. A step that refuses adds nothing, and the ones after it read what was
//! there.
//!
//! # A repair that is added
//!
//! It takes `&ContentEdits`, reads each stream with [`ContentEdits::stream`], finds its places with
//! `pdf_syntax::Lexer` (passing over an inline image with `pdf_model::inline_image::scan`), makes an
//! [`Edit`] of each and writes them with [`applied`] and `super::hexadecimal::repaired`. Its caller
//! gives what it wrote to [`ContentEdits::take`] at its place in the order above, and
//! `super::rewrite` lists it in the same place. Offsets hold for the bytes they were found in, so a
//! repair never keeps one past the next `take`.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId, Stream};

/// The content streams as the repairs made so far leave them.
#[derive(Debug, Default)]
pub(super) struct ContentEdits {
    at: BTreeMap<ObjectId, Object>,
}

impl ContentEdits {
    /// The stream at `id` as the last repair left it, or as the file states it.
    pub(super) fn stream(&self, document: &Document, id: ObjectId) -> Object {
        self.at
            .get(&id)
            .cloned()
            .unwrap_or_else(|| document.get(id))
    }

    /// Whether the stream is an XMP packet too: §14.3.2 Table 347's `/Type`, or the catalog's
    /// `/Metadata`. A producer that reuses an object number may leave a page naming one as its
    /// contents, and what a repair wrote there would be written into the packet (`doc/adr/2640`).
    pub(super) fn is_a_packet_too(document: &Document, id: ObjectId, stream: &Stream) -> bool {
        document
            .get_key(&stream.dict, "Type")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Metadata")
            || document.catalog().is_ok_and(|catalog| {
                catalog.get("Metadata").and_then(Object::as_reference) == Some(id)
            })
    }

    /// Takes the streams a repair wrote, each made from what [`Self::stream`] gave it.
    pub(super) fn take(&mut self, written: &BTreeMap<ObjectId, Object>) {
        for (id, stream) in written {
            self.at.insert(*id, stream.clone());
        }
    }

    /// Leaves out the streams of `taken_off`, the ones a photograph takes off its page
    /// (`super::hexadecimal::taken_off_by`): they are no content stream of the output.
    pub(super) fn leave_out(&mut self, taken_off: &BTreeSet<ObjectId>) {
        self.at.retain(|id, _| !taken_off.contains(id));
    }

    /// Takes streams written from the file's own bytes, for the streams no repair has written.
    pub(super) fn take_the_unwritten(&mut self, written: &BTreeMap<ObjectId, Object>) {
        for (id, stream) in written {
            self.at.entry(*id).or_insert_with(|| stream.clone());
        }
    }
}

/// One edit: a span of a decoded content stream and the bytes written in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Edit {
    /// Where the span starts.
    pub(super) start: usize,
    /// Where it ends; equal to `start` for bytes added.
    pub(super) end: usize,
    /// What stands there afterwards.
    pub(super) with: Vec<u8>,
}

impl Edit {
    /// `with` written at `at`, no byte replaced.
    pub(super) fn added(at: usize, with: &[u8]) -> Self {
        Self {
            start: at,
            end: at,
            with: with.to_vec(),
        }
    }
}

/// `data` with each edit's span replaced, every other byte as it was. The edits are in order and
/// do not overlap.
pub(super) fn applied(data: &[u8], edits: &[Edit]) -> Vec<u8> {
    let mut written = Vec::with_capacity(data.len().saturating_add(edits.len()));
    let mut from = 0;
    for edit in edits {
        written.extend_from_slice(data.get(from..edit.start).unwrap_or_default());
        written.extend_from_slice(&edit.with);
        from = edit.end;
    }
    written.extend_from_slice(data.get(from..).unwrap_or_default());
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{as_drawn, hexadecimal, inline_smoothing, languages};

    /// A page whose content, object 4, is `content`.
    fn document(content: &[u8]) -> Document {
        let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Resources << >> \
              /Contents 4 0 R >>"
                .to_vec(),
            crate::counted::stream_of("", content),
        ];
        crate::counted::file_of(&objects)
    }

    const CONTENT: ObjectId = ObjectId {
        number: 4,
        generation: 0,
    };

    fn bytes(document: &Document, edits: &ContentEdits) -> String {
        let object = edits.stream(document, CONTENT);
        let stream = object.as_stream().expect("a stream");
        let data = document.decoded_stream_data(stream).expect("it decodes");
        String::from_utf8(data.to_vec()).expect("ASCII")
    }

    /// Three repairs, three lengths: the digit added moves the language, whose shorter value moves
    /// the image's entry. Each stage by hand.
    #[test]
    fn a_digit_a_language_and_an_image_entry_are_written_into_one_stream() {
        let document = document(
            b"/P << /ActualText <414> /Lang (not a tag) >> BDC EMC \
              BI /W 1 /H 1 /BPC 8 /CS /G /I true ID A EI",
        );
        let mut edits = ContentEdits::default();
        let completed = hexadecimal::complete(&document, None).expect("one digit is missing");
        edits.take(&completed.at);
        assert_eq!(
            bytes(&document, &edits),
            "/P << /ActualText <4140> /Lang (not a tag) >> BDC EMC \
             BI /W 1 /H 1 /BPC 8 /CS /G /I true ID A EI"
        );
        let values = languages::Values {
            catalog: "",
            marked: "en",
        };
        let restated = languages::restate(&document, None, &edits, values);
        edits.take(&restated.streams);
        assert_eq!(
            bytes(&document, &edits),
            "/P << /ActualText <4140> /Lang (en) >> BDC EMC \
             BI /W 1 /H 1 /BPC 8 /CS /G /I true ID A EI"
        );
        let unsmoothed = inline_smoothing::write(&document, None, &edits).expect("one entry");
        edits.take(&unsmoothed.at);
        assert_eq!(
            bytes(&document, &edits),
            "/P << /ActualText <4140> /Lang (en) >> BDC EMC \
             BI /W 1 /H 1 /BPC 8 /CS /G /I false ID A EI"
        );
    }

    /// A run written as the number drawn for it, before an image whose entry moves with it.
    #[test]
    fn a_run_and_an_image_entry_are_written_into_one_stream() {
        let document = document(b"12pt 0 m BI /W 1 /H 1 /BPC 8 /CS /G /I true ID A EI");
        let mut edits = ContentEdits::default();
        let drawn = as_drawn::write(&document, None, &edits, false).expect("one run");
        edits.take(&drawn.at);
        assert_eq!(
            bytes(&document, &edits),
            "12 0 m BI /W 1 /H 1 /BPC 8 /CS /G /I true ID A EI"
        );
        let unsmoothed = inline_smoothing::write(&document, None, &edits).expect("one entry");
        edits.take(&unsmoothed.at);
        assert_eq!(
            bytes(&document, &edits),
            "12 0 m BI /W 1 /H 1 /BPC 8 /CS /G /I false ID A EI"
        );
    }

    #[test]
    fn the_last_repair_stands_and_a_decoded_copy_does_not_displace_it() {
        let document = document(b"q Q");
        let plain = |text: &[u8]| {
            let object = document.get(CONTENT);
            let stream = object.as_stream().expect("a stream");
            BTreeMap::from([(
                CONTENT,
                hexadecimal::repaired(stream, text).expect("it encodes"),
            )])
        };
        let mut edits = ContentEdits::default();
        assert_eq!(bytes(&document, &edits), "q Q");
        edits.take_the_unwritten(&plain(b"q  Q"));
        assert_eq!(bytes(&document, &edits), "q  Q");
        edits.take(&plain(b"q 1 w Q"));
        edits.take_the_unwritten(&plain(b"q  Q"));
        assert_eq!(bytes(&document, &edits), "q 1 w Q");
    }

    #[test]
    fn edits_replace_add_and_remove_in_one_pass() {
        let edits = [
            Edit::added(1, b"0"),
            Edit {
                start: 2,
                end: 4,
                with: b"xyz".to_vec(),
            },
            Edit {
                start: 5,
                end: 6,
                with: Vec::new(),
            },
        ];
        assert_eq!(applied(b"abcdefg", &edits), b"a0bxyzeg");
    }
}
