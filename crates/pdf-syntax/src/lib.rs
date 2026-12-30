//! PDF syntax in both directions: clause 7's lexer, object parser, cross-reference resolution,
//! filters and decryption on the way in, and clause 7's writers on the way out.
//!
//! This is the crate that touches untrusted bytes first, and is consequently the most
//! security-sensitive code in the project. Its reading half turns a byte slice into an object
//! graph and nothing more: a page tree is a dictionary here, not a page. Meaning belongs to
//! `pdf-model`. Keeping that split sharp is what makes the fuzzing surface a pure
//! bytes-to-object-graph function with no higher-level state to configure.
//!
//! # And the writers
//!
//! The crate also holds the tree's only writing of PDF syntax, because a writer has to agree with
//! the reader byte for byte about every token it emits: [`write`](mod@write) is §7.5.6's
//! incremental update, which appends and never rewrites; [`serialize`](mod@serialize) is a
//! whole-file serializer, encryption included, that derives a new document from documents that
//! exist and emits structure, never a page's content; and [`linearize`](mod@linearize) is that
//! serializer's assembly in Annex F's linearised order. None of the three reads a page's meaning
//! either: what they are given to write is objects.
//!
//! # Where things are
//!
//! - `crypt.rs` is §7.6's standard security handler, every algorithm against its own subclause;
//!   `crypt/public_key.rs` is §7.6.5's public-key handler over `pdf-pki`, opened with a
//!   certificate and private key a host hands in and never one read from a path (ADR 2802), with
//!   a key of its own for a crypt filter Table 27 gives its own recipients (ADR 2810).
//! - `document.rs` is the root of `document/`, one module per concern of [`Document`] (ADR 2096).
//!   Its `encryption` module decides *what* is decrypted, because that is where an object's
//!   identity is known (ADR 0031), and `Document::encrypt_for_update` beside `decrypt_object` is
//!   §7.6.2 in the other direction, so an encrypted document can be saved.
//! - `xref.rs` is §7.5 whole, and the thing to know is that an entry is an `Option<Location>`: a
//!   free entry and an unknown entry type both *record* that the number names nothing, because
//!   §7.5.6 makes a deletion the most recent copy of an object (ADR 0100).
//! - A `stream` keyword a producer padded with spaces before its end of line, which §7.3.8.1 does
//!   not allow, is read with the spaces skipped unless a `/Length` fits only with them as data,
//!   and `Document::padded_stream_keywords` says so (ADR 1365).
//! - `tree.rs` is §7.9.6's name trees and §7.9.7's number trees in one module, because the second
//!   clause defines itself as the first with integer keys (ADR 0053).
//! - `text_string.rs` is §7.9.2.2 and Annex D's Table D.3, which is *not* ISO Latin 1; `date.rs`
//!   is §7.9.4, beside it because NOTE 1 makes a date a text string that happens to spell one
//!   (ADR 0092).
//! - `write.rs` appends and never rewrites (ADRs 0121, 0129); `serialize.rs` emits §7.5's
//!   structure and never a page's content (ADR 0817); `linearize.rs` computes Annex F's hint
//!   tables to a fixed point before a byte is written, packs object streams part by part and
//!   applies encryption under the final numbers, and `linearize::state` says whether a file this
//!   tree opens is still linearised (ADRs 1293, 1309).
//! - `filter.rs` is §7.4's ten filters — four decoded here, one a pass-through for §7.6.6, four
//!   image codecs deliberately `None` so a *content* stream naming one is visibly unsupported.
//!
//! # Malformed files are the normal case
//!
//! Real-world PDFs routinely have broken cross-reference tables, wrong `/Length` values,
//! missing `endobj` keywords and truncated streams. A reader that rejects them is not
//! useful, so this crate recovers where recovery is well-defined — and every recovery is
//! *bounded*, because unbounded recovery is a denial of service.
//!
//! # What protects against what
//!
//! Rust removes memory corruption. It does not remove resource exhaustion, so [`Limits`]
//! bounds nesting depth, container sizes and stream lengths. Exceeding a bound is an
//! error naming the bound — never a panic, and never a silently truncated object, which
//! would render a wrong page while reporting success.

#![forbid(unsafe_code)]

pub mod allowance;
pub mod crypt;
pub mod date;
pub mod document;
pub mod error;
pub mod file;
pub mod filter;
pub mod lexer;
pub mod linearize;
pub mod object;
pub mod parser;
pub mod repair;
mod revision;
pub mod secret;
pub mod serialize;
pub mod shared_bytes;
pub mod text_string;
pub mod tree;
pub mod version;
pub mod walk;
pub mod write;
pub mod xref;
mod xref_records;

pub use allowance::Allowance;
pub use crypt::{
    Credential, HandlerCipher, MOST_PASSWORD_BYTES, Permissions, RecipientKey, UnboundPermissions,
    Unusable, prepared_length,
};
pub use date::Date;
pub use document::{
    CompressedRecovery, DecodedStreamCache, Decoding, Document, DocumentIdentity, FoundAt,
    ImageStream, MAX_FILTER_STAGES, MalformedChain, ObjectsLost, Packed, StreamRefusal, StreamRole,
    StreamSource, Supplement, place_of,
};
pub use error::{SyntaxError, SyntaxResult};
pub use file::{FileBytes, NoRoom, Standing, read_file};
pub use filter::{
    Damage, Decoded, Delimiting, EncodedExtent, FilterRefusal, Pump, Pumped, Pumping, Stage,
};
pub use lexer::{HexadecimalStrings, Lexer, Token};
pub use object::{Dictionary, Name, Object, ObjectId, Stream};
pub use parser::{DamagedDictionary, Limits, Parser};
pub use repair::{BoundClass, Cut, Repair, RepairClass, Site};
pub use secret::Secret;
pub use serialize::{
    Access, Assembly, AssemblyError, Entropy, Form, ObjectStreams, Options, Protection,
    SerializeError, Streams, SystemEntropy, Written, serialize, serialize_encrypted,
};
pub use shared_bytes::SharedBytes;
pub use text_string::{
    is_text_string, pdf_doc_encoded_string, text_string, text_string_languages, text_string_noting,
};
pub use version::Version;
pub use walk::{Depth, Mode, Visit, Walk};
pub use xref::{Location, SectionRecord, XrefTable};
