//! The vfs worker's vocabulary, as bytes.
//!
//! [`crate::worker::Query`] and [`crate::worker::Answer`] made of fixed-width, big-endian fields,
//! length-checked before anything is allocated from them. The *transport* under this — the frame
//! header, the greeting, the socket that carries a descriptor — is `confined_transport`'s and is
//! shared with `viewer-confined`'s wire (ADR 0846); what is here is the half no two protocols
//! could share.
//!
//! # Two properties this module exists to hold
//!
//! **Nothing is dropped in silence.** Every `match` over a [`crate::worker`] enum here names every
//! variant, so a question added to that module fails to compile in this one rather than falling
//! into a catch-all arm.
//!
//! **The exhaustiveness is on the enums and not on the discriminants**, and the difference cost
//! this crate a failing test the round it grew a sixth answer: a `match` over
//! [`crate::worker::Answer`] will not compile with a variant missing, and the `match` over the
//! *byte* on the way back in has a catch-all by construction, so an answer can be encodable and
//! not decodable. The pair is what has to be written, and `tests/confined.rs` is what notices —
//! it asks both workers every question and compares, so a kind only one side knows is a failure
//! rather than a silence.
//!
//! **A message that cannot be decoded is a refusal that says so.** [`WireError`] names what was
//! truncated or unrecognised; nothing here defaults, clamps or guesses. The confined side is the
//! untrusted side of this boundary, so every length it states is a claim: a count is checked
//! against what remains before a single element is reserved.

use std::collections::BTreeMap;

use pdf_transform::attachments::AttachmentEntry;
use pdf_transform::{Consulted, Operation};

use confined_transport::untrusted;

use crate::worker::{Answer, Query, WorkerError};

/// Greeting bytes, changed whenever this format changes incompatibly.
///
/// A host and a worker from different builds must not talk to each other, and the cheapest place
/// to find that out is the first thing either says. It is also what keeps two protocols on one
/// transport apart: `pdf-view-worker` greets with a `PDFVCF` magic of its own, and a host that got the wrong
/// program back refuses at nine bytes rather than at the first answer it misreads.
pub(crate) const MAGIC: &[u8; 8] = b"PDFVFS01";

/// This protocol as its greeting names it: [`MAGIC`], and the build stamp of the sources on both
/// ends, which refuses a worker built from another tree (ADR 4123).
pub(crate) const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(MAGIC, env!("CONFINED_BUILD"));

/// Frame kind: the document and the ceilings, from the host. Sent once, at spawn.
pub(crate) const FRAME_OPEN: u8 = 1;
/// Frame kind: a question, from the host.
pub(crate) const FRAME_QUERY: u8 = 2;
/// Frame kind: the worker has the document open and is ready to be asked.
pub(crate) const FRAME_READY: u8 = 3;
/// Frame kind: the answer to a question, from the worker.
pub(crate) const FRAME_ANSWER: u8 = 4;
/// Frame kind: the worker refused, and this says why.
///
/// A refusal is a *response*, not a transport failure: a page this document does not have keeps
/// the worker, exactly as a malformed image keeps `pdf-sandbox`'s.
pub(crate) const FRAME_REFUSAL: u8 = 5;

/// How a document crosses.
mod document_kind {
    /// The bytes follow, whole.
    pub(super) const BYTES: u8 = 0;
    /// The file's length follows, and its descriptor rides beside the frame (ADR 0812).
    pub(super) const ON_DISK: u8 = 1;
}

/// Query discriminants. One per variant of [`Query`].
mod query_kind {
    pub(super) const PAGE_COUNT: u8 = 1;
    pub(super) const EXTRACT_PAGE: u8 = 2;
    pub(super) const RENDER_PAGE: u8 = 3;
    pub(super) const EXTRACT_IMAGES: u8 = 4;
    pub(super) const PAGE_TEXT: u8 = 5;
    pub(super) const ATTACHMENT_INVENTORY: u8 = 6;
    pub(super) const EXTRACT_ATTACHMENT: u8 = 7;
    pub(super) const INFORMATION: u8 = 8;
    pub(super) const METADATA_STREAM: u8 = 9;
    pub(super) const OUTLINE: u8 = 10;
    pub(super) const INSERT_PAGES: u8 = 11;
    pub(super) const DELETE_PAGE: u8 = 12;
    pub(super) const ATTACH: u8 = 13;
    pub(super) const DETACH: u8 = 14;
    pub(super) const SET_INFORMATION: u8 = 15;
    pub(super) const CONSULT: u8 = 16;
    pub(super) const CONSENTED: u8 = 17;
    pub(super) const REPLACE_PAGE: u8 = 18;
}

/// Answer discriminants. One per variant of [`Answer`].
mod answer_kind {
    pub(super) const COUNT: u8 = 1;
    pub(super) const BYTES: u8 = 2;
    pub(super) const FILES: u8 = 3;
    pub(super) const ATTACHMENTS: u8 = 4;
    pub(super) const ABSENT: u8 = 5;
    pub(super) const WRITTEN: u8 = 6;
    pub(super) const CONSULTED: u8 = 7;
}

/// Refusal discriminants: the six things a face has to be able to tell apart.
///
/// The last two joined when the write side did, and they are the two a face turns into a
/// *different* `errno` from the rest: a document that withholds the operation, and a policy level
/// that wanted somebody asked where a file system has nobody.
mod refusal_kind {
    pub(super) const PASSWORD_REQUIRED: u8 = 1;
    pub(super) const REFUSED: u8 = 2;
    pub(super) const DECLINED: u8 = 3;
    pub(super) const NOT_PRESENT: u8 = 4;
    pub(super) const RESTRICTED: u8 = 5;
    pub(super) const UNANSWERABLE: u8 = 6;
}

/// The most files, or inventory entries, one answer may hold: as many as a tree of objects has
/// nodes in this build ([`crate::mount::MAX_PAGES`]). A choice, and far past what any directory
/// lists ([`crate::Config::max_entries`]); it is here so that a list of empty entries, seventeen
/// bytes each on the wire and a hundred or more in memory, is refused before it is built (ADR
/// 10414).
const MOST_LISTED: usize = 1 << 20;

/// The most bytes an inventory of embedded files may take, names and descriptions and all. A
/// choice (ADR 10414): it holds no file's bytes, and what is kept of it is kept for a generation.
const MOST_INVENTORY: usize = 64 << 20;

/// The most warnings one write may have said; the rest are counted in one line (ADR 10413).
const MOST_WARNINGS: usize = 256;

/// Why a message could not be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum WireError {
    /// The message ended before the field being read did.
    #[error("the message ended while reading {what}")]
    Truncated {
        /// Which field.
        what: &'static str,
    },
    /// A discriminant this build does not define.
    #[error("{what}: {value} is not a kind this build defines")]
    Unrecognised {
        /// Which enum.
        what: &'static str,
        /// The byte on the wire.
        value: u8,
    },
    /// A length or count larger than what is left to read it from.
    ///
    /// Checked *before* anything is reserved: the other side is untrusted, and a count is a claim.
    #[error("{what}: {stated} is more than the {remaining} bytes that remain")]
    Overlong {
        /// Which field.
        what: &'static str,
        /// What was claimed.
        stated: u64,
        /// What is left.
        remaining: usize,
    },
    /// A list or an inventory past what this side takes of one, whatever remains to read it from:
    /// an entry costs many times in memory what it costs on the wire.
    #[error("{what}: {stated} is more than the {most} this side takes")]
    PastCeiling {
        /// Which field.
        what: &'static str,
        /// What was claimed.
        stated: usize,
        /// The most taken.
        most: usize,
    },
    /// A text field that is not UTF-8.
    #[error("{what}: not UTF-8: {cause}")]
    NotText {
        /// Which field.
        what: &'static str,
        /// Where the decoder stopped.
        cause: std::str::Utf8Error,
    },
    /// Bytes after a whole message, which no encoder of this build writes.
    #[error("{what}: {left} bytes after its end")]
    Trailing {
        /// Which message.
        what: &'static str,
        /// How many bytes follow it.
        left: usize,
    },
    /// A name that a list holds once was sent twice, so one of the two would be lost.
    #[error("{what}: {name:?} was sent twice")]
    Repeated {
        /// Which field.
        what: &'static str,
        /// The name, as sent.
        name: String,
    },
}

/// Writes fixed-width fields into one buffer.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    /// What has been written.
    out: Vec<u8>,
}

impl Writer {
    /// An empty message.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// One byte.
    pub(crate) fn u8(&mut self, value: u8) -> &mut Self {
        self.out.push(value);
        self
    }

    /// Eight bytes, big-endian.
    pub(crate) fn u64(&mut self, value: u64) -> &mut Self {
        self.out.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// A count as the fixed-width number this format carries.
    ///
    /// `try_from` rather than `as`: on every platform this compiles for `usize` is at most 64
    /// bits, so the conversion cannot fail — and on a hypothetical wider one the fallback is a
    /// length the reader refuses rather than a number that is quietly wrong.
    pub(crate) fn count(&mut self, value: usize) -> &mut Self {
        self.u64(u64::try_from(value).unwrap_or(u64::MAX))
    }

    /// Eight bytes of a signed number, big-endian.
    pub(crate) fn i64(&mut self, value: i64) -> &mut Self {
        self.out.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// A length and then the bytes.
    pub(crate) fn bytes(&mut self, value: &[u8]) -> &mut Self {
        self.count(value.len());
        self.out.extend_from_slice(value);
        self
    }

    /// A length and then the text.
    pub(crate) fn text(&mut self, value: &str) -> &mut Self {
        self.bytes(value.as_bytes())
    }

    /// A presence byte and, where there is one, the text.
    pub(crate) fn optional(&mut self, value: Option<&str>) -> &mut Self {
        match value {
            Some(text) => {
                self.u8(1);
                self.text(text)
            }
            None => self.u8(0),
        }
    }

    /// What was written.
    pub(crate) fn finish(self) -> Vec<u8> {
        self.out
    }
}

/// Reads fixed-width fields out of one buffer, refusing anything the buffer cannot hold.
#[derive(Debug)]
pub(crate) struct Reader<'a> {
    /// What is left to read.
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader over a whole message.
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    /// One byte.
    pub(crate) fn u8(&mut self, what: &'static str) -> Result<u8, WireError> {
        let (first, rest) = self
            .rest
            .split_first()
            .ok_or(WireError::Truncated { what })?;
        self.rest = rest;
        Ok(*first)
    }

    /// Eight bytes, big-endian.
    pub(crate) fn u64(&mut self, what: &'static str) -> Result<u64, WireError> {
        let (head, rest) = self
            .rest
            .split_at_checked(8)
            .ok_or(WireError::Truncated { what })?;
        // `split_at_checked(8)` answered eight bytes, so this refuses only for another length.
        let bytes: [u8; 8] = head.try_into().map_err(|_| WireError::Truncated { what })?;
        self.rest = rest;
        Ok(u64::from_be_bytes(bytes))
    }

    /// Eight bytes of a signed number, big-endian.
    pub(crate) fn i64(&mut self, what: &'static str) -> Result<i64, WireError> {
        #[expect(
            clippy::cast_possible_wrap,
            reason = "the same eight bytes read as the signed number they were written from; \
                      `i64::from_be_bytes` of what `i64::to_be_bytes` wrote"
        )]
        let signed = self.u64(what)? as i64;
        Ok(signed)
    }

    /// A count, checked against what remains before anything is reserved from it.
    pub(crate) fn count(&mut self, what: &'static str) -> Result<usize, WireError> {
        let stated = self.u64(what)?;
        // Past a `usize`'s width is the one refusal; the stated value is carried.
        let count = usize::try_from(stated).map_err(|_| WireError::Overlong {
            what,
            stated,
            remaining: self.rest.len(),
        })?;
        Ok(count)
    }

    /// A length-prefixed run of bytes.
    pub(crate) fn bytes(&mut self, what: &'static str) -> Result<&'a [u8], WireError> {
        let stated = self.u64(what)?;
        let length = usize::try_from(stated)
            .ok()
            .filter(|length| *length <= self.rest.len());
        let Some(length) = length else {
            return Err(WireError::Overlong {
                what,
                stated,
                remaining: self.rest.len(),
            });
        };
        let (head, rest) = self
            .rest
            .split_at_checked(length)
            .ok_or(WireError::Truncated { what })?;
        self.rest = rest;
        Ok(head)
    }

    /// Refuses bytes after a whole message: no encoder of this build writes a tail, so a message
    /// that carries one is not a message this build sent (review 2385's W08).
    pub(crate) fn finish(&self, what: &'static str) -> Result<(), WireError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(WireError::Trailing {
                what,
                left: self.rest.len(),
            })
        }
    }

    /// A length-prefixed run of text.
    pub(crate) fn text(&mut self, what: &'static str) -> Result<String, WireError> {
        let bytes = self.bytes(what)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|cause| WireError::NotText { what, cause })
    }

    /// A sentence a person is to read — a refusal, a warning, a document's reasons — as a face may
    /// show it: the worker read a document nobody vouched for, so its words are escaped and bounded
    /// here, where every face gets them (ADR 10413).
    fn sentence(&mut self, what: &'static str) -> Result<String, WireError> {
        self.bytes(what)
            .map(|bytes| untrusted::sentence(bytes, untrusted::SENTENCE_BYTES))
    }

    /// How many entries of a list follow, each at least a byte: refused past what remains and past
    /// `most`, before anything is reserved for them.
    fn entries(&mut self, what: &'static str, most: usize) -> Result<usize, WireError> {
        let count = self.count(what)?;
        if count > self.remaining() {
            return Err(WireError::Overlong {
                what,
                stated: u64::try_from(count).unwrap_or(u64::MAX),
                remaining: self.remaining(),
            });
        }
        if count > most {
            return Err(WireError::PastCeiling {
                what,
                stated: count,
                most,
            });
        }
        Ok(count)
    }

    /// A presence byte and, where there is one, the text.
    pub(crate) fn optional(&mut self, what: &'static str) -> Result<Option<String>, WireError> {
        match self.u8(what)? {
            0 => Ok(None),
            1 => Ok(Some(self.text(what)?)),
            value => Err(WireError::Unrecognised { what, value }),
        }
    }

    /// How much is left, so that a count can be sanity-checked against it.
    pub(crate) fn remaining(&self) -> usize {
        self.rest.len()
    }
}

/// Encodes one question.
pub(crate) fn encode_query(query: &Query) -> Vec<u8> {
    use query_kind as k;

    let mut writer = Writer::new();
    match query {
        Query::PageCount => {
            writer.u8(k::PAGE_COUNT);
        }
        Query::ExtractPage { page } => {
            writer.u8(k::EXTRACT_PAGE).count(*page);
        }
        Query::RenderPage { page, dpi } => {
            writer.u8(k::RENDER_PAGE).count(*page).u64(u64::from(*dpi));
        }
        Query::ExtractImages { page } => {
            writer.u8(k::EXTRACT_IMAGES).count(*page);
        }
        Query::PageText { page } => {
            writer.u8(k::PAGE_TEXT).count(*page);
        }
        Query::AttachmentInventory => {
            writer.u8(k::ATTACHMENT_INVENTORY);
        }
        Query::ExtractAttachment { ordinal } => {
            writer.u8(k::EXTRACT_ATTACHMENT).count(*ordinal);
        }
        Query::Information => {
            writer.u8(k::INFORMATION);
        }
        Query::MetadataStream => {
            writer.u8(k::METADATA_STREAM);
        }
        Query::Outline => {
            writer.u8(k::OUTLINE);
        }
        Query::InsertPages { at, document } => {
            writer.u8(k::INSERT_PAGES).count(*at).bytes(document);
        }
        Query::DeletePage { page } => {
            writer.u8(k::DELETE_PAGE).count(*page);
        }
        Query::ReplacePage { page, document } => {
            writer.u8(k::REPLACE_PAGE).count(*page).bytes(document);
        }
        Query::Attach { name, bytes } => {
            writer.u8(k::ATTACH).text(name).bytes(bytes);
        }
        Query::Detach { ordinal } => {
            writer.u8(k::DETACH).count(*ordinal);
        }
        Query::SetInformation { json, language } => {
            writer
                .u8(k::SET_INFORMATION)
                .bytes(json)
                .optional(language.as_deref());
        }
        Query::Consult {
            operation,
            in_place,
        } => {
            writer
                .u8(k::CONSULT)
                .u8(operation_code(*operation))
                .u8(u8::from(*in_place));
        }
        // The inner question, whole, behind one byte. **A `Consented` inside a `Consented` is
        // not a shape the broker builds**, and the decoder refuses one rather than recursing —
        // a nesting depth a peer chooses is a stack a peer chooses.
        Query::Consented(inner) => {
            return encode_consented(inner);
        }
    }
    writer.finish()
}

/// Encodes one question with a person's *yes* behind it — `Query::Consented`, without owning
/// the question.
///
/// The wrapper's own tag and then [`encode_query`]'s bytes, length-prefixed, which is exactly
/// what `encode_query` writes for a `Query::Consented`. Separate so that a consent to an
/// insertion does not cost a copy of the document being inserted (ADR 0874).
pub(crate) fn encode_consented(query: &Query) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(query_kind::CONSENTED).bytes(&encode_query(query));
    writer.finish()
}

/// Decodes one question.
pub(crate) fn decode_query(bytes: &[u8]) -> Result<Query, WireError> {
    use query_kind as k;

    let mut reader = Reader::new(bytes);
    let kind = reader.u8("a query's kind")?;
    let query = match kind {
        k::PAGE_COUNT => Query::PageCount,
        k::EXTRACT_PAGE => Query::ExtractPage {
            page: reader.count("a page ordinal")?,
        },
        k::RENDER_PAGE => {
            let page = reader.count("a page ordinal")?;
            let stated = reader.u64("a resolution")?;
            // Past a `u32`'s width is the one refusal; the stated value is carried.
            let dpi = u32::try_from(stated).map_err(|_| WireError::Overlong {
                what: "a resolution",
                stated,
                remaining: reader.remaining(),
            })?;
            Query::RenderPage { page, dpi }
        }
        k::EXTRACT_IMAGES => Query::ExtractImages {
            page: reader.count("a page ordinal")?,
        },
        k::PAGE_TEXT => Query::PageText {
            page: reader.count("a page ordinal")?,
        },
        k::ATTACHMENT_INVENTORY => Query::AttachmentInventory,
        k::EXTRACT_ATTACHMENT => Query::ExtractAttachment {
            ordinal: reader.count("an attachment's place")?,
        },
        k::INFORMATION => Query::Information,
        k::METADATA_STREAM => Query::MetadataStream,
        k::OUTLINE => Query::Outline,
        k::INSERT_PAGES => Query::InsertPages {
            at: reader.count("a position")?,
            document: reader.bytes("the document being inserted")?.to_vec(),
        },
        k::DELETE_PAGE => Query::DeletePage {
            page: reader.count("a page ordinal")?,
        },
        k::REPLACE_PAGE => Query::ReplacePage {
            page: reader.count("a page ordinal")?,
            document: reader.bytes("the document replacing it")?.to_vec(),
        },
        k::ATTACH => Query::Attach {
            name: reader.text("an attachment's name")?,
            bytes: reader.bytes("an attachment's bytes")?.to_vec(),
        },
        k::DETACH => Query::Detach {
            ordinal: reader.count("an attachment's place")?,
        },
        k::SET_INFORMATION => Query::SetInformation {
            json: reader.bytes("the information file")?.to_vec(),
            language: reader.optional("the language it was typed in")?,
        },
        k::CONSULT => Query::Consult {
            operation: operation_of(reader.u8("an operation")?)?,
            in_place: match reader.u8("whether it changes the document")? {
                0 => false,
                1 => true,
                value => {
                    return Err(WireError::Unrecognised {
                        what: "whether it changes the document",
                        value,
                    });
                }
            },
        },
        k::CONSENTED => {
            let inner = decode_query(reader.bytes("the question consented to")?)?;
            // One level of wrapping and no more: a peer that nested them would be choosing how
            // deep this decoder's own stack goes.
            if matches!(inner, Query::Consented(_)) {
                return Err(WireError::Unrecognised {
                    what: "a consent wrapped in a consent",
                    value: k::CONSENTED,
                });
            }
            Query::Consented(Box::new(inner))
        }
        value => {
            return Err(WireError::Unrecognised {
                what: "a query's kind",
                value,
            });
        }
    };
    reader.finish("a query")?;
    Ok(query)
}

/// Encodes one answer.
pub(crate) fn encode_answer(answer: &Answer) -> Vec<u8> {
    use answer_kind as k;

    let mut writer = Writer::new();
    match answer {
        Answer::Count(count) => {
            writer.u8(k::COUNT).count(*count);
        }
        Answer::Bytes(bytes) => {
            writer.u8(k::BYTES).bytes(bytes);
        }
        Answer::Files(files) => {
            writer.u8(k::FILES).count(files.len());
            for (name, bytes) in files {
                writer.text(name).bytes(bytes);
            }
        }
        Answer::Attachments(entries) => {
            writer.u8(k::ATTACHMENTS).count(entries.len());
            for entry in entries {
                encode_attachment(&mut writer, entry);
            }
        }
        Answer::Absent => {
            writer.u8(k::ABSENT);
        }
        Answer::Consulted(consulted) => {
            let (verdict, operation, reasons) = match consulted {
                Consulted::Proceed => (0u8, "", ""),
                Consulted::Warn { operation, reasons } => (1, *operation, reasons.as_str()),
                Consulted::Ask { operation, reasons } => (2, *operation, reasons.as_str()),
                Consulted::Refuse { operation, reasons } => (3, *operation, reasons.as_str()),
            };
            writer
                .u8(k::CONSULTED)
                .u8(verdict)
                .text(operation)
                .text(reasons);
        }
        Answer::Written { bytes, warnings } => {
            writer.u8(k::WRITTEN).bytes(bytes).count(warnings.len());
            for warning in warnings {
                writer.text(warning);
            }
        }
    }
    writer.finish()
}

/// Decodes one answer.
pub(crate) fn decode_answer(bytes: &[u8]) -> Result<Answer, WireError> {
    use answer_kind as k;

    let mut reader = Reader::new(bytes);
    let kind = reader.u8("an answer's kind")?;
    let answer = match kind {
        k::COUNT => Answer::Count(reader.count("a count")?),
        k::BYTES => Answer::Bytes(reader.bytes("a file's bytes")?.to_vec()),
        k::FILES => {
            let count = reader.entries("a file count", MOST_LISTED)?;
            let mut files = BTreeMap::new();
            for _ in 0..count {
                let name = reader.text("a file's name")?;
                let bytes = reader.bytes("a file's bytes")?.to_vec();
                // A map would keep one of two equal names silently (review 2385's W04).
                if files.contains_key(&name) {
                    return Err(WireError::Repeated {
                        what: "a file's name",
                        name,
                    });
                }
                files.insert(name, bytes);
            }
            Answer::Files(files)
        }
        k::ATTACHMENTS => {
            if reader.remaining() > MOST_INVENTORY {
                return Err(WireError::PastCeiling {
                    what: "the bytes of an inventory",
                    stated: reader.remaining(),
                    most: MOST_INVENTORY,
                });
            }
            let count = reader.entries("an attachment count", MOST_LISTED)?;
            let mut entries = Vec::new();
            for _ in 0..count {
                entries.push(decode_attachment(&mut reader)?);
            }
            Answer::Attachments(entries)
        }
        k::ABSENT => Answer::Absent,
        k::CONSULTED => {
            let verdict = reader.u8("a verdict")?;
            // The operation's word is `Operation::as_str`'s, which is `&'static str` on both
            // sides of the wire: what crosses is the text and what is rebuilt is the static it
            // came from, so a peer cannot invent an operation name this tree does not have.
            let operation = operation_word(&reader.text("an operation")?)?;
            let reasons = reader.sentence("the document's reasons")?;
            Answer::Consulted(match verdict {
                0 => Consulted::Proceed,
                1 => Consulted::Warn { operation, reasons },
                2 => Consulted::Ask { operation, reasons },
                3 => Consulted::Refuse { operation, reasons },
                value => {
                    return Err(WireError::Unrecognised {
                        what: "a verdict",
                        value,
                    });
                }
            })
        }
        k::WRITTEN => {
            let bytes = reader.bytes("an updated document")?.to_vec();
            // Any count is taken, because the document was written and refusing the answer would
            // lose it; past the first of them the rest are read over and counted.
            let count = reader.entries("a warning count", usize::MAX)?;
            let shown = count.min(MOST_WARNINGS);
            let mut warnings = Vec::with_capacity(shown.saturating_add(1));
            for _ in 0..shown {
                warnings.push(reader.sentence("a warning")?);
            }
            for _ in shown..count {
                reader.bytes("a warning")?;
            }
            if count > shown {
                warnings.push(format!(
                    "{} more warnings are left out",
                    count.saturating_sub(shown)
                ));
            }
            Answer::Written { bytes, warnings }
        }
        value => {
            return Err(WireError::Unrecognised {
                what: "an answer's kind",
                value,
            });
        }
    };
    reader.finish("an answer")?;
    Ok(answer)
}

/// One §7.11.4 inventory entry, every field of Tables 43, 45 and 46 the reader records.
///
/// Every field is named, so a field added to [`AttachmentEntry`] fails to compile here rather than
/// crossing as nothing — the property this module's header states, for a type that has no arms.
fn encode_attachment(writer: &mut Writer, entry: &AttachmentEntry) {
    let AttachmentEntry {
        source,
        name,
        file_name,
        description,
        media_type,
        size,
        created,
        modified,
        relationship,
        page,
    } = entry;
    writer.count(*source).text(name);
    writer.optional(file_name.as_deref());
    writer.optional(description.as_deref());
    writer.optional(media_type.as_deref());
    match size {
        Some(size) => writer.u8(1).i64(*size),
        None => writer.u8(0),
    };
    writer.optional(created.as_deref());
    writer.optional(modified.as_deref());
    writer.text(relationship);
    match page {
        Some(page) => writer.u8(1).count(*page),
        None => writer.u8(0),
    };
}

/// One inventory entry, read back.
fn decode_attachment(reader: &mut Reader<'_>) -> Result<AttachmentEntry, WireError> {
    let source = reader.count("an attachment's source")?;
    let name = reader.text("an attachment's name")?;
    let file_name = reader.optional("an attachment's file name")?;
    let description = reader.optional("an attachment's description")?;
    let media_type = reader.optional("an attachment's media type")?;
    let size = match reader.u8("an attachment's stated size")? {
        0 => None,
        1 => Some(reader.i64("an attachment's stated size")?),
        value => {
            return Err(WireError::Unrecognised {
                what: "an attachment's stated size",
                value,
            });
        }
    };
    let created = reader.optional("an attachment's creation date")?;
    let modified = reader.optional("an attachment's modification date")?;
    let relationship = reader.text("an attachment's relationship")?;
    let page = match reader.u8("an attachment's page")? {
        0 => None,
        1 => Some(reader.count("an attachment's page")?),
        value => {
            return Err(WireError::Unrecognised {
                what: "an attachment's page",
                value,
            });
        }
    };
    Ok(AttachmentEntry {
        source,
        name,
        file_name,
        description,
        media_type,
        size,
        created,
        modified,
        relationship,
        page,
    })
}

/// Encodes a refusal: which of the four it is, and its sentence.
pub(crate) fn encode_refusal(error: &WorkerError) -> Vec<u8> {
    use refusal_kind as k;

    let mut writer = Writer::new();
    match error {
        WorkerError::PasswordRequired(detail) => {
            writer.u8(k::PASSWORD_REQUIRED).text(detail);
        }
        WorkerError::Declined { subject, detail } => {
            writer.u8(k::DECLINED).text(subject).text(detail);
        }
        WorkerError::NotPresent(detail) => {
            writer.u8(k::NOT_PRESENT).text(detail);
        }
        // A worker cannot produce any of the last four — a mismatch is what the *broker* says
        // about an answer's shape, and the others are what the broker says about the worker being
        // gone — so each crosses as what it is from the worker's side: a refusal
        // in its own words.
        WorkerError::Refused(detail) => {
            writer.u8(k::REFUSED).text(detail);
        }
        WorkerError::Restricted(detail) => {
            writer.u8(k::RESTRICTED).text(detail);
        }
        WorkerError::Unanswerable(detail) => {
            writer.u8(k::UNANSWERABLE).text(detail);
        }
        other @ (WorkerError::Mismatched { .. }
        | WorkerError::Transport(_)
        | WorkerError::Overran { .. }
        | WorkerError::NotAsked) => {
            writer.u8(k::REFUSED).text(&other.to_string());
        }
    }
    writer.finish()
}

/// Decodes a refusal.
pub(crate) fn decode_refusal(bytes: &[u8]) -> Result<WorkerError, WireError> {
    use refusal_kind as k;

    let mut reader = Reader::new(bytes);
    let kind = reader.u8("a refusal's kind")?;
    let error = match kind {
        k::PASSWORD_REQUIRED => WorkerError::PasswordRequired(reader.sentence("a refusal")?),
        k::REFUSED => WorkerError::Refused(reader.sentence("a refusal")?),
        k::DECLINED => WorkerError::Declined {
            subject: reader.sentence("what was declined")?,
            detail: reader.sentence("why it was declined")?,
        },
        k::NOT_PRESENT => WorkerError::NotPresent(reader.sentence("a refusal")?),
        k::RESTRICTED => WorkerError::Restricted(reader.sentence("a refusal")?),
        k::UNANSWERABLE => WorkerError::Unanswerable(reader.sentence("a refusal")?),
        value => {
            return Err(WireError::Unrecognised {
                what: "a refusal's kind",
                value,
            });
        }
    };
    reader.finish("a refusal")?;
    Ok(error)
}

/// Encodes the one frame that opens a document: the ceilings, the policy, the password, the bytes.
///
/// **The document is the one thing that may not cross as bytes**, where the platform can pass a
/// descriptor: `on_disk` says its length and the descriptor rides beside the frame's header
/// (ADR 0812), so the broker holds the file and the worker holds a descriptor it cannot have
/// asked for.
pub(crate) fn encode_open(
    policy: pdf_transform::Policy,
    budget: &pdf_transform::Budget,
    password: Option<&str>,
    document: Document<'_>,
) -> Vec<u8> {
    let mut writer = Writer::new();
    // One level per operation, in `Operation::ALL`'s order: the policy is a level per operation
    // (ADR 6637), and a worker that read one level for all of them would obey a policy nobody set.
    for operation in Operation::ALL {
        writer.u8(level_code(policy.level(operation)));
    }
    writer.count(budget.limits.max_depth);
    writer.count(budget.limits.max_array_len);
    writer.count(budget.limits.max_dict_len);
    writer.count(budget.limits.max_string_len);
    writer.count(budget.limits.max_stream_len);
    writer.u64(budget.max_pixels);
    // A presence byte rather than a reserved value: every `u64` is an allowance a host may state,
    // zero included (ADR 6709).
    match budget.form_entries {
        Some(allowance) => {
            writer.u8(1).u64(allowance);
        }
        None => {
            writer.u8(0);
        }
    }
    writer.optional(password);
    match document {
        Document::Bytes(bytes) => {
            writer.u8(document_kind::BYTES).bytes(bytes);
        }
        Document::OnDisk { length } => {
            writer.u8(document_kind::ON_DISK).u64(length);
        }
    }
    writer.finish()
}

/// How the document crosses in an open frame.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Document<'a> {
    /// Whole, in the frame.
    Bytes(&'a [u8]),
    /// As an open file beside the frame, at this length.
    OnDisk {
        /// What the host says the file is, since the worker may not ask (`statx` is not on the
        /// allow-list, ADR 0812).
        length: u64,
    },
}

/// What an open frame said.
#[derive(Debug)]
pub(crate) struct Opening {
    /// The host's decision about the document's assertions over its reader.
    pub(crate) policy: pdf_transform::Policy,
    /// The ceilings.
    pub(crate) budget: pdf_transform::Budget,
    /// §7.6.4.1's password, where the host supplied one.
    pub(crate) password: Option<String>,
    /// The document's bytes, or the length of the file whose descriptor arrived beside the frame.
    pub(crate) document: Held,
}

/// The document as the worker received it.
#[derive(Debug)]
pub(crate) enum Held {
    /// Whole, out of the frame.
    Bytes(Vec<u8>),
    /// A descriptor arrived, and this is what the host said its file is.
    OnDisk {
        /// The stated length.
        #[cfg_attr(
            all(not(unix), not(test)),
            expect(
                dead_code,
                reason = "off Unix the frame is refused before a handle is read"
            )
        )]
        length: u64,
    },
}

/// Decodes the open frame.
pub(crate) fn decode_open(bytes: &[u8]) -> Result<Opening, WireError> {
    let mut reader = Reader::new(bytes);
    let mut policy = pdf_transform::Policy::default();
    for operation in Operation::ALL {
        policy = policy.with(operation, level_of(reader.u8("a restriction level")?)?);
    }
    let budget = pdf_transform::Budget {
        limits: pdf_syntax::Limits {
            max_depth: reader.count("a depth ceiling")?,
            max_array_len: reader.count("an array ceiling")?,
            max_dict_len: reader.count("a dictionary ceiling")?,
            max_string_len: reader.count("a string ceiling")?,
            max_stream_len: reader.count("a stream ceiling")?,
        },
        max_pixels: reader.u64("a pixel ceiling")?,
        form_entries: match reader.u8("whether an allowance of nested content streams follows")? {
            0 => None,
            1 => Some(reader.u64("an allowance of nested content streams")?),
            value => {
                return Err(WireError::Unrecognised {
                    what: "whether an allowance of nested content streams follows",
                    value,
                });
            }
        },
    };
    let password = reader.optional("a password")?;
    let document = match reader.u8("how the document crosses")? {
        document_kind::BYTES => Held::Bytes(reader.bytes("the document")?.to_vec()),
        document_kind::ON_DISK => Held::OnDisk {
            length: reader.u64("the document's length")?,
        },
        value => {
            return Err(WireError::Unrecognised {
                what: "how the document crosses",
                value,
            });
        }
    };
    reader.finish("an open frame")?;
    Ok(Opening {
        policy,
        budget,
        password,
        document,
    })
}

/// `CLAUDE.md` principle 3's four levels, as one byte.
///
/// Every arm named, so a fifth level added to `pdf_model::restriction::Level` fails to compile
/// here rather than crossing as one of the four.
fn level_code(level: pdf_model::restriction::Level) -> u8 {
    use pdf_model::restriction::Level;

    match level {
        Level::Off => 0,
        Level::On => 1,
        Level::Ask => 2,
        Level::Warn => 3,
    }
}

/// `pdf_model::restriction::Operation`, as one byte.
///
/// Every arm named, for [`level_code`]'s reason: an operation added there fails to compile here
/// rather than crossing as one this side already knows.
fn operation_code(operation: Operation) -> u8 {
    match operation {
        Operation::FillInForm => 0,
        Operation::Annotate => 1,
        Operation::Print => 2,
        Operation::Extract => 3,
        Operation::Modify => 4,
        Operation::Assemble => 5,
        Operation::Process => 6,
        Operation::PrintFaithfully => 7,
        Operation::HandOverMedia => 8,
        Operation::Save => 9,
        Operation::OverridePreference => 10,
        Operation::ChangeReadOnly => 11,
        Operation::SwitchLockedLayer => 12,
        Operation::BreakCertification => 13,
    }
}

/// And back.
fn operation_of(code: u8) -> Result<Operation, WireError> {
    match code {
        0 => Ok(Operation::FillInForm),
        1 => Ok(Operation::Annotate),
        2 => Ok(Operation::Print),
        3 => Ok(Operation::Extract),
        4 => Ok(Operation::Modify),
        5 => Ok(Operation::Assemble),
        6 => Ok(Operation::Process),
        7 => Ok(Operation::PrintFaithfully),
        8 => Ok(Operation::HandOverMedia),
        9 => Ok(Operation::Save),
        10 => Ok(Operation::OverridePreference),
        11 => Ok(Operation::ChangeReadOnly),
        12 => Ok(Operation::SwitchLockedLayer),
        13 => Ok(Operation::BreakCertification),
        value => Err(WireError::Unrecognised {
            what: "an operation",
            value,
        }),
    }
}

/// The `&'static str` an operation's word names, refused where it names none.
///
/// `pdf_transform::Consulted` holds `&'static str`, so the word is *matched* rather than leaked:
/// a peer sending "deleting everything" gets a refusal instead of a sentence this tree would
/// then show to a person as its own.
fn operation_word(word: &str) -> Result<&'static str, WireError> {
    if word.is_empty() {
        return Ok("");
    }
    [
        Operation::FillInForm,
        Operation::Annotate,
        Operation::Print,
        Operation::Extract,
        Operation::Modify,
        Operation::Assemble,
    ]
    .into_iter()
    .map(Operation::as_str)
    .find(|known| *known == word)
    .ok_or(WireError::Unrecognised {
        what: "an operation's word",
        value: 0,
    })
}

/// And back.
fn level_of(code: u8) -> Result<pdf_model::restriction::Level, WireError> {
    use pdf_model::restriction::Level;

    match code {
        0 => Ok(Level::Off),
        1 => Ok(Level::On),
        2 => Ok(Level::Ask),
        3 => Ok(Level::Warn),
        value => Err(WireError::Unrecognised {
            what: "a restriction level",
            value,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pdf_transform::attachments::AttachmentEntry;

    use super::{
        Answer, Consulted, Held, MOST_INVENTORY, MOST_LISTED, MOST_WARNINGS, Operation, Query,
        WireError, WorkerError, Writer, answer_kind, decode_answer, decode_open, decode_query,
        decode_refusal, encode_answer, encode_open, encode_query, encode_refusal,
    };

    /// Every question this build defines, out and back.
    ///
    /// The population is written out rather than derived, and the assertion at the end is what
    /// keeps it honest: a variant added to `Query` and not added here is a question the confined
    /// transport would carry untested.
    #[test]
    fn every_query_round_trips() {
        let queries = [
            Query::PageCount,
            Query::ExtractPage { page: 7 },
            Query::RenderPage { page: 3, dpi: 300 },
            Query::ExtractImages { page: 35 },
            Query::PageText { page: 1 },
            Query::AttachmentInventory,
            Query::ExtractAttachment { ordinal: 2 },
            Query::Detach { ordinal: 3 },
            Query::Consult {
                operation: Operation::Assemble,
                in_place: false,
            },
            Query::Consult {
                operation: Operation::Assemble,
                in_place: true,
            },
            Query::Information,
            Query::MetadataStream,
            Query::Outline,
        ];
        for query in &queries {
            let back = decode_query(&encode_query(query)).expect("a query this build wrote");
            assert_eq!(&back, query);
        }
    }

    #[test]
    fn every_answer_round_trips() {
        let mut files = BTreeMap::new();
        files.insert("01.png".to_owned(), vec![1, 2, 3]);
        files.insert("02.jpg".to_owned(), vec![4, 5]);
        let answers = [
            Answer::Count(72),
            Answer::Bytes(b"%PDF-2.0".to_vec()),
            Answer::Files(files),
            Answer::Attachments(vec![AttachmentEntry {
                source: 0,
                name: "a:b".to_owned(),
                file_name: Some("a:b.txt".to_owned()),
                description: None,
                media_type: Some("text/plain".to_owned()),
                size: Some(-1),
                created: Some("D:20260903000000Z".to_owned()),
                modified: None,
                relationship: "Unspecified".to_owned(),
                page: Some(4),
            }]),
            Answer::Absent,
        ];
        for answer in &answers {
            let back = decode_answer(&encode_answer(answer)).expect("an answer this build wrote");
            assert_eq!(&back, answer);
        }
    }

    /// The four refusals a face has to tell apart, each arriving as itself.
    #[test]
    fn every_refusal_keeps_its_kind_and_its_sentence() {
        let errors = [
            WorkerError::PasswordRequired("source 0: a password is required".to_owned()),
            WorkerError::Refused("source 0: does not open as a PDF".to_owned()),
            WorkerError::Declined {
                subject: "page 4".to_owned(),
                detail: "the rasteriser would not draw it".to_owned(),
            },
            WorkerError::NotPresent("page 900: the document has 72".to_owned()),
        ];
        for error in &errors {
            let back = decode_refusal(&encode_refusal(error)).expect("a refusal this build wrote");
            assert_eq!(back.to_string(), error.to_string());
            assert_eq!(
                std::mem::discriminant(&back),
                std::mem::discriminant(error),
                "{error} changed kind on the way across"
            );
        }
    }

    /// The ceilings and the policy cross whole, because a worker that guessed one would be
    /// working to a budget nobody set — the policy's every operation at its own level (ADR 6637).
    #[test]
    fn an_open_frame_carries_every_ceiling_and_the_policy() {
        use pdf_model::restriction::{Level, Operation};

        let policy = pdf_transform::Policy::uniform(Level::Warn)
            .with(Operation::Extract, Level::On)
            .with(Operation::SwitchLockedLayer, Level::Ask);
        let budget = pdf_transform::Budget::default();
        let encoded = encode_open(
            policy,
            &budget,
            Some("open sesame"),
            super::Document::OnDisk { length: 19_200_000 },
        );
        let back = decode_open(&encoded).expect("an open frame this build wrote");
        assert_eq!(back.policy, policy);
        assert_eq!(back.budget, budget);
        assert_eq!(back.password.as_deref(), Some("open sesame"));
        assert!(matches!(back.document, Held::OnDisk { length: 19_200_000 }));
    }

    /// **A message is exactly what its encoder wrote** (review 2385's W08): one byte past a
    /// whole message is refused rather than ignored, for every message either side decodes.
    #[test]
    fn a_byte_past_a_whole_message_is_refused() {
        let with_tail = |mut bytes: Vec<u8>| {
            bytes.push(0);
            bytes
        };
        for answer in [
            Answer::Count(72),
            Answer::Bytes(b"%PDF".to_vec()),
            Answer::Absent,
        ] {
            let error = decode_answer(&with_tail(encode_answer(&answer)))
                .expect_err("an answer with a byte after it");
            assert!(matches!(error, WireError::Trailing { .. }), "{error}");
        }
        let refusal = encode_refusal(&WorkerError::NotPresent("page 9".to_owned()));
        let error =
            decode_refusal(&with_tail(refusal)).expect_err("a refusal with a byte after it");
        assert!(matches!(error, WireError::Trailing { .. }), "{error}");
        let query = encode_query(&Query::PageText { page: 1 });
        let error = decode_query(&with_tail(query)).expect_err("a query with a byte after it");
        assert!(matches!(error, WireError::Trailing { .. }), "{error}");
        let open = encode_open(
            pdf_transform::Policy::default(),
            &pdf_transform::Budget::default(),
            None,
            super::Document::OnDisk { length: 9 },
        );
        let error = decode_open(&with_tail(open)).expect_err("an open frame with a byte after it");
        assert!(matches!(error, WireError::Trailing { .. }), "{error}");
    }

    /// A resolution past a `u32` is refused with the value the message stated, and a text field
    /// that is not UTF-8 with where the decoder stopped.
    #[test]
    fn a_refused_field_carries_what_the_message_stated() {
        let mut query = encode_query(&Query::RenderPage { page: 3, dpi: 300 });
        let at = query.len().saturating_sub(8);
        query.truncate(at);
        query.extend_from_slice(&(1_u64 << 32).to_be_bytes());
        match decode_query(&query) {
            Err(WireError::Overlong { stated, .. }) => assert_eq!(stated, 1 << 32),
            other => panic!("expected Overlong, read {other:?}"),
        }
        let mut writer = Writer::new();
        writer.bytes(b"a\xFFb");
        let bytes = writer.finish();
        match super::Reader::new(&bytes).text("a name") {
            Err(WireError::NotText { cause, .. }) => assert_eq!(cause.valid_up_to(), 1),
            other => panic!("expected NotText, read {other:?}"),
        }
    }

    /// The budget's allowance of nested content streams crosses as the host stated it — none, zero
    /// and the largest alike — so a confined worker refuses exactly where the in-process one does
    /// (ADR 6709).
    #[test]
    fn an_allowance_of_nested_content_streams_crosses_as_stated() {
        for form_entries in [None, Some(0), Some(1_000), Some(u64::MAX)] {
            let budget = pdf_transform::Budget {
                form_entries,
                ..pdf_transform::Budget::default()
            };
            let open = encode_open(
                pdf_transform::Policy::default(),
                &budget,
                None,
                super::Document::OnDisk { length: 9 },
            );
            let opening = decode_open(&open).expect("the frame this build wrote");
            assert_eq!(opening.budget, budget, "{form_entries:?}");
        }
    }

    /// **No truncation and no flipped byte is ever a panic.** The confined side is the untrusted
    /// side of this boundary, so every message this build can write is cut at every length and
    /// altered at every position, and the decoder answers or refuses — it never unwinds.
    #[test]
    fn no_truncation_or_flip_of_a_message_makes_a_decoder_panic() {
        let mut files = BTreeMap::new();
        files.insert("01.png".to_owned(), vec![9; 40]);
        let messages: Vec<Vec<u8>> = vec![
            encode_query(&Query::ExtractAttachment { ordinal: 1 }),
            encode_answer(&Answer::Files(files)),
            encode_answer(&Answer::Attachments(vec![AttachmentEntry {
                source: 0,
                name: "n".to_owned(),
                file_name: None,
                description: None,
                media_type: None,
                size: None,
                created: None,
                modified: None,
                relationship: "Data".to_owned(),
                page: None,
            }])),
            encode_refusal(&WorkerError::NotPresent("no".to_owned())),
            encode_open(
                pdf_transform::Policy::default(),
                &pdf_transform::Budget::default(),
                None,
                super::Document::Bytes(b"%PDF-2.0\n"),
            ),
        ];
        for message in &messages {
            for cut in 0..=message.len() {
                let short = &message[..cut];
                drop(decode_query(short));
                drop(decode_answer(short));
                drop(decode_refusal(short));
                drop(decode_open(short));
            }
            for at in 0..message.len() {
                let mut altered = message.clone();
                altered[at] ^= 0xff;
                drop(decode_query(&altered));
                drop(decode_answer(&altered));
                drop(decode_refusal(&altered));
                drop(decode_open(&altered));
            }
        }
    }

    /// Review 3208's B10: every sentence of the worker's that a face shows is escaped and bounded
    /// as it is read, so a page's words write no escape sequence and forge no line.
    #[test]
    fn a_workers_sentences_are_escaped_and_bounded_as_they_are_read() {
        use confined_transport::untrusted::{SENTENCE_BYTES, escaped};

        let hostile = format!(
            "\u{1b}[2J\nquorrafs: d.pdf: committed{}",
            "x".repeat(1 << 16)
        );
        let safe = |sentence: &str| {
            assert!(!sentence.chars().any(escaped), "{sentence:?}");
            assert!(sentence.len() <= SENTENCE_BYTES, "{} bytes", sentence.len());
            assert!(
                sentence.starts_with("\\u{1b}[2J\\nquorrafs"),
                "{sentence:?}"
            );
        };
        let of = |error: &WorkerError| {
            decode_refusal(&encode_refusal(error)).expect("a refusal of this build's shape")
        };
        for refusal in [
            WorkerError::PasswordRequired(hostile.clone()),
            WorkerError::Refused(hostile.clone()),
            WorkerError::NotPresent(hostile.clone()),
            WorkerError::Restricted(hostile.clone()),
            WorkerError::Unanswerable(hostile.clone()),
            WorkerError::Declined {
                subject: hostile.clone(),
                detail: hostile.clone(),
            },
        ] {
            match of(&refusal) {
                WorkerError::PasswordRequired(said)
                | WorkerError::Refused(said)
                | WorkerError::NotPresent(said)
                | WorkerError::Restricted(said)
                | WorkerError::Unanswerable(said) => safe(&said),
                WorkerError::Declined { subject, detail } => {
                    safe(&subject);
                    safe(&detail);
                }
                other => panic!("{other:?}"),
            }
        }
        let consulted = Answer::Consulted(Consulted::Ask {
            operation: Operation::Assemble.as_str(),
            reasons: hostile.clone(),
        });
        match decode_answer(&encode_answer(&consulted)) {
            Ok(Answer::Consulted(Consulted::Ask { reasons, .. })) => safe(&reasons),
            other => panic!("{other:?}"),
        }
        let written = Answer::Written {
            bytes: b"%PDF-2.0".to_vec(),
            warnings: vec![hostile; MOST_WARNINGS + 3],
        };
        match decode_answer(&encode_answer(&written)) {
            Ok(Answer::Written { bytes, warnings }) => {
                assert_eq!(
                    bytes, b"%PDF-2.0",
                    "the document is not lost for its warnings"
                );
                let (last, shown) = warnings.split_last().expect("the warnings");
                assert_eq!(last, "3 more warnings are left out");
                assert_eq!(shown.len(), MOST_WARNINGS);
                for warning in shown {
                    safe(warning);
                }
            }
            other => panic!("{other:?}"),
        }
    }

    /// Review 3208's B14: a list whose entries are nearly nothing on the wire and a hundred bytes
    /// each in memory is refused by its count, before any of it is built.
    #[test]
    fn a_list_past_the_ceiling_is_refused_by_its_count() {
        let mut writer = Writer::new();
        writer.u8(answer_kind::FILES).count(MOST_LISTED + 1);
        let mut message = writer.finish();
        message.resize(message.len() + MOST_LISTED + 1, 0);
        match decode_answer(&message) {
            Err(WireError::PastCeiling { stated, most, .. }) => {
                assert_eq!((stated, most), (MOST_LISTED + 1, MOST_LISTED));
            }
            other => panic!("{other:?}"),
        }
        let mut writer = Writer::new();
        writer.u8(answer_kind::ATTACHMENTS).count(1);
        let mut message = writer.finish();
        message.resize(MOST_INVENTORY + 16, 0);
        assert!(
            matches!(
                decode_answer(&message),
                Err(WireError::PastCeiling {
                    most: MOST_INVENTORY,
                    ..
                })
            ),
            "an inventory past its bytes is refused before its entries are read"
        );
    }
}
