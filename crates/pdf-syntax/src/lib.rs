//! PDF lexer, object parser and cross-reference resolution.
//!
//! This is the crate that touches untrusted bytes first, and is consequently the most
//! security-sensitive code in the project. It turns a byte slice into an object graph and
//! nothing more: a page tree is a dictionary here, not a page. Meaning belongs to
//! `pdf-model`.
//!
//! Keeping that split sharp is what makes the fuzzing surface a pure
//! bytes-to-object-graph function with no higher-level state to configure.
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

pub use allowance::Allowance;
pub use crypt::{Credential, HandlerCipher, Permissions, RecipientKey, UnboundPermissions};
pub use date::Date;
pub use document::{
    CompressedRecovery, DecodedStreamCache, Decoding, Document, ImageStream, MAX_FILTER_STAGES,
    MalformedChain, ObjectsLost, StreamRefusal, StreamRole, StreamSource,
};
pub use error::{SyntaxError, SyntaxResult};
pub use file::{FileBytes, NoRoom, read_file};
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
