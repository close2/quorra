//! Parsing one indirect object at an offset: its stated length, and the extent when it is wrong.

use std::sync::Arc;

use super::objects::Placed;
use super::{Document, ENDSTREAM_WINDOW, write};
use crate::object::{Object, ObjectId, Stream};
use crate::parser::Parser;
use crate::shared_bytes::SharedBytes;

impl Document {
    /// The bytes read to parse this document's objects where they stand in the file, each time one
    /// was parsed; what an object stream decodes to is [`Self::bytes_expanded`]'s.
    ///
    /// Reading each object of a file once comes to about the file. Objects a damaged file writes
    /// over one another, a string or a stream open to the end of the file at each of many headers,
    /// come to their number times it, and this is what says so.
    #[must_use]
    pub fn bytes_parsed(&self) -> usize {
        self.bytes_parsed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Counts `bytes` among [`Self::bytes_parsed`].
    fn count_parsed(&self, bytes: usize) {
        self.bytes_parsed
            .fetch_add(bytes, std::sync::atomic::Ordering::Relaxed);
    }

    /// Parses the indirect object at `offset` and decrypts it if the document is encrypted.
    ///
    /// The generation used is the one written in the file rather than the one the
    /// cross-reference table records, because §7.6.3.2 step (a) takes both numbers "from
    /// the object identifier of the string or stream to be encrypted" — that is, from the
    /// object as written.
    pub(super) fn parse_at(&self, offset: usize) -> Option<Placed> {
        let found = self.parse_plain_at(offset)?;
        Some(Placed {
            object: self.decrypt_object(found.id, found.object),
            ..found
        })
    }

    /// [`Self::parse_at`] without §7.6.2's decryption: the object as the file holds it.
    ///
    /// For a reader that wants only what encryption leaves alone — names, numbers and
    /// references — and must not decide how a stream is decrypted while asking, which is
    /// `Document::embedded_file_streams`. Nothing parsed here is cached.
    fn parse_plain_at(&self, offset: usize) -> Option<Placed> {
        // The bytes from `offset`, which is the rest of the file in memory and a window that
        // grows to what the parse examined on disk — a slice that reads the same either way,
        // which is what keeps the object a function of the bytes alone (ADR 0809, ADR 8037). The
        // parser's positions are the slice's, so the ones it hands out are put back into the
        // file's from `at`, where the slice starts.
        // The file's own buffer from `offset` where one holds it, so that a stream's data is a view
        // of the file rather than a copy (ADR 4593); a window of a file on disk has none.
        let buffer = self.bytes.shared_from(offset);
        let (parsed, repairs, at) =
            self.bytes
                .parse_from(offset, crate::file::FIRST_WINDOW, |input, at, _| {
                    let mut parser = Parser::at(input, 0, self.limits);
                    if let Some(buffer) = &buffer {
                        parser = parser.sharing(buffer.clone());
                    }
                    // An object that does not parse is `None` here; the reader that resolved its
                    // reference records it as `OBJECT_UNPARSABLE` (`Document::get`).
                    let parsed = parser.parse_indirect_object().ok().map(|(found, object)| {
                        let data_at = parser.stream_data_at().map(|data| data.saturating_add(at));
                        let padding = parser.stream_keyword_padding().map(|padding| {
                            crate::parser::KeywordPadding {
                                keyword_end: padding.keyword_end.saturating_add(at),
                                bytes: padding.bytes,
                                comment: padding.comment,
                            }
                        });
                        let placed = Placed {
                            id: found,
                            is_defined: !parser.defines_no_object(),
                            object,
                        };
                        (placed, data_at, padding)
                    });
                    self.count_parsed(
                        at.saturating_sub(offset)
                            .saturating_add(parser.bytes_read()),
                    );
                    ((parsed, parser.repairs().to_vec(), at), parser.examined())
                });
        // Recorded whether or not the object parsed, and whichever object it turns out to be:
        // each is a place these bytes needed a repair to be read at all.
        self.record_repairs(repairs, at, None);
        let (placed, data_at, padding) = parsed?;
        let Placed {
            id: found,
            is_defined,
            object,
        } = placed;
        let (object, padding) = self.with_stated_length(data_at, padding, object);
        if let Object::Stream(stream) = &object
            && buffer.is_none()
        {
            self.bytes.charge_copied(stream.data.len());
        }
        // The parser judged a direct `/Length`; an indirect one is judged here, once applied: a
        // length that is no integer, or one the data could not be cut to, left the extent the
        // search for `endstream` found.
        if let Object::Stream(stream) = &object
            && matches!(stream.dict.get("Length"), Some(Object::Reference(_)))
        {
            let stated = self.get_key(&stream.dict, "Length").as_integer();
            if stated.and_then(|value| usize::try_from(value).ok()) != Some(stream.data.len()) {
                self.record_repair(
                    &crate::repair::STREAM_EXTENT_FROM_ENDSTREAM,
                    crate::repair::Site::Object(found),
                );
            }
        }
        if let Some(padding) = padding {
            write(&self.padded).insert(found.number, padding.bytes);
        }
        Some(Placed {
            id: found,
            is_defined,
            object,
        })
    }

    /// [`Self::parse_plain_at`] for a reader that wants no stream: `None` at a stream as at an
    /// object that does not parse, its data never searched for nor held (ADR 5606).
    ///
    /// For `Document::scan_embedded_file_streams`, which reads every object for Table 43's file
    /// specifications — dictionaries — and nothing else.
    pub(super) fn parse_plain_dictionary_at(&self, offset: usize) -> Option<(ObjectId, Object)> {
        self.parse_short_of_data_at(offset)
            .filter(|found| found.is_defined && !matches!(found.object, Object::Stream(_)))
            .map(|found| (found.id, found.object))
    }

    /// [`Self::parse_at`] for an object another one is read with, which wants its value: a stream
    /// has none to give, so one is answered as holding nothing, and what its own `/Length` or
    /// `/Filter` names is not asked for. So this reads one object and leads to no other.
    pub(super) fn parse_value_at(&self, offset: usize) -> Option<Placed> {
        let found = self.parse_short_of_data_at(offset)?;
        let object = match found.object {
            stream @ Object::Stream(_) => stream,
            object => self.decrypt_object(found.id, object),
        };
        Some(Placed { object, ..found })
    }

    /// The object at `offset` as the file holds it, a stream without its data.
    fn parse_short_of_data_at(&self, offset: usize) -> Option<Placed> {
        let (parsed, repairs, at) =
            self.bytes
                .parse_from(offset, crate::file::FIRST_WINDOW, |input, at, _| {
                    let mut parser = Parser::at(input, 0, self.limits);
                    // not a repair: an object that does not parse is no file specification, and
                    // where it is another's value `Document::get` records it.
                    let parsed =
                        parser
                            .parse_indirect_object_short_of_data()
                            .ok()
                            .map(|(found, object)| Placed {
                                id: found,
                                is_defined: !parser.defines_no_object(),
                                object,
                            });
                    self.count_parsed(
                        at.saturating_sub(offset)
                            .saturating_add(parser.bytes_read()),
                    );
                    ((parsed, parser.repairs().to_vec(), at), parser.examined())
                });
        self.record_repairs(repairs, at, None);
        parsed
    }

    /// Applies a `/Length` the parser could not follow, §7.3.8.2.
    ///
    /// > Every stream dictionary shall have a Length entry that indicates how many bytes of the
    /// > PDF file are used for the stream's data.
    ///
    /// §7.3.10's EXAMPLE 3 shows that entry as an indirect reference, which "allows applications
    /// that generate PDF files in a single pass to defer specifying the stream's length", and a
    /// **parser** cannot follow a reference: resolving one needs the document, and the document is built out of
    /// parsed objects. So [`Parser::parse_stream_data`] falls back to searching for `endstream`
    /// and trimming one end-of-line — the delimiter's, per §7.3.8.1's "there should be an
    /// end-of-line marker" — and where the producer wrote none, the byte it trims is the
    /// **data's**. That is a stream one byte short of what the file says it is, and for a
    /// `FlateDecode` stream the byte it loses is usually the last of RFC 1951's final block, so
    /// the stream reads as damaged while being whole. Two of the 65 944 crawled documents are
    /// exactly that, and finding them is what ADR 0366's object-stream rule did first.
    ///
    /// This is where the file's own statement is applied, one layer up, under the same guard the
    /// parser puts on a direct length: the stated end is taken only where `endstream` is actually
    /// there, so a *wrong* `/Length` still loses to the search. §7.3.8.2's "\[a]ll of these
    /// constraints shall be consistent" is what makes that check the right arbiter either way.
    ///
    /// **And it is the indirect half of the guard on the parser's padding recovery** (ADR
    /// 1365): where the parser skipped spaces before the `stream` keyword's end-of-line marker
    /// and the stated length is confirmed only from the keyword's own end, the padding was the
    /// data's by the file's own count, and it is read that way and not reported.
    fn with_stated_length(
        &self,
        data_at: Option<usize>,
        padding: Option<crate::parser::KeywordPadding>,
        object: Object,
    ) -> (Object, Option<crate::parser::KeywordPadding>) {
        let Object::Stream(stream) = &object else {
            return (object, padding);
        };
        // Only an indirect one: a direct `/Length` is the parser's own business and it has
        // already decided, with more context than this has.
        if !matches!(stream.dict.get("Length"), Some(Object::Reference(_))) {
            return (object, padding);
        }
        let Some(start) = data_at else {
            return (object, padding);
        };
        let with = |data: SharedBytes| {
            Object::Stream(Arc::new(Stream {
                dict: stream.dict.clone(),
                data,
                decryption_failed: stream.decryption_failed,
            }))
        };
        // An indirect `/Length` that is no non-negative integer leaves the extent `endstream`
        // gave, which `parse_plain_at` logs as `STREAM_EXTENT_FROM_ENDSTREAM`.
        let stated = self
            .get_key(&stream.dict, "Length")
            .as_integer()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|&stated| stated <= self.limits.max_stream_len);
        if let Some(stated) = stated {
            if stated == stream.data.len() {
                return (object, padding);
            }
            if let Some(data) = self.stated_extent(start, stated) {
                return (with(data), padding);
            }
            if let Some(unpadded) = padding
                && let Some(data) = self.stated_extent(unpadded.keyword_end, stated)
            {
                return (with(data), None);
            }
        }
        // No length fits behind the comment, so nothing says it was one: a font program's first
        // line begins with a PERCENT SIGN too, and the data is read from the keyword's end, as
        // the parser reads it where the length is not indirect.
        if let Some(unpadded) = padding
            && unpadded.comment
            && let Some(end) = start.checked_add(stream.data.len())
            && end.saturating_sub(unpadded.keyword_end) <= self.limits.max_stream_len
        {
            let extent = unpadded.keyword_end..end;
            let length = extent.len();
            let data = self.bytes.shared_from(unpadded.keyword_end).map_or_else(
                || SharedBytes::from(self.bytes.read(extent).into_owned()),
                |from| from.slice(0..length),
            );
            if data.len() == length {
                return (with(data), None);
            }
        }
        (object, padding)
    }

    /// The `stated` bytes from `start`, where `endstream` follows them in the file — the check
    /// the parser puts on a direct length — and `None` where it does not, so that a *wrong*
    /// `/Length` still loses to the search.
    fn stated_extent(&self, start: usize, stated: usize) -> Option<SharedBytes> {
        let end = start.checked_add(stated)?;
        if end > self.bytes.len() {
            return None;
        }
        // Whether `endstream` follows the stated end, read from there: a small window that
        // grows over any whitespace before the keyword, as the parser's own check does.
        let follows = self.bytes.parse_from(end, ENDSTREAM_WINDOW, |input, _, _| {
            let (follows, looked) = crate::parser::endstream_examined(input, 0);
            self.count_parsed(looked.min(input.len()));
            (follows, looked)
        });
        if !follows {
            return None;
        }
        // A view of the file where it is held (ADR 4593), and a copy of the range read from disk.
        let data = self.bytes.shared_from(start).map_or_else(
            || SharedBytes::from(self.bytes.read(start..end).into_owned()),
            |from| from.slice(0..stated),
        );
        (data.len() == stated).then_some(data)
    }
}
