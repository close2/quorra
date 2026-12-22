//! One stream for the fonts of a document that are written over the same program.
//!
//! ISO 32000-2 §9.9's Table 124 has a descriptor name a stream, and nothing there makes a stream
//! one descriptor's. A document merged from many parts names one face in as many descriptors, and
//! a program written once for each would make the archive as many programs long
//! (`doc/adr/9774`).

use std::collections::BTreeMap;

use pdf_font::substitute::Format;
use pdf_syntax::object::ObjectId;
use sha2::{Digest, Sha256};

use super::{Filed, Table124};

/// A program's SHA-256 digest, by which two programs are held to be the same bytes: no two
/// different ones are known to share one, so the bytes are not kept to be compared.
pub(super) type ProgramDigest = [u8; 32];

/// The digest of `program`.
pub(super) fn digest(program: &[u8]) -> ProgramDigest {
    Sha256::digest(program).into()
}

/// The program streams written into the file's own descriptors, by Table 124's row and the bytes.
///
/// The row is part of the key because it writes the stream's `/Subtype` and `/Length1`.
#[derive(Debug, Default)]
pub(super) struct Embedded {
    /// Each stream's object.
    at: BTreeMap<(&'static str, Option<&'static str>, ProgramDigest), ObjectId>,
}

impl Embedded {
    /// The stream already holding the program under `row`.
    pub(super) fn find(&self, row: Table124, digest: &ProgramDigest) -> Option<ObjectId> {
        self.at.get(&(row.key, row.subtype, *digest)).copied()
    }

    /// Records the stream the program was written to.
    pub(super) fn insert(&mut self, row: Table124, digest: ProgramDigest, at: ObjectId) {
        self.at.insert((row.key, row.subtype, digest), at);
    }
}

/// What the metrics route was asked to write: a program of the file, how its bytes were read, and
/// the advances to state in it. Two equal ones are one program.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Restatement {
    /// The program's stream in the file.
    program: ObjectId,
    /// The reader its bytes belong to.
    filed: u8,
    /// Whether the entry states `/Length1`.
    length1: bool,
    /// Whether the bytes restated are the stream's own, and not those this reader repaired.
    as_filed: bool,
    /// The widths, by glyph, as the bits of each number.
    widths: Vec<(u16, u32)>,
    /// The vertical displacements likewise.
    heights: Vec<(u16, u32)>,
}

impl Restatement {
    /// The restatement of `embedded` to `widths` and `heights`.
    pub(super) fn new(
        embedded: &super::Embedded,
        as_filed: bool,
        widths: &BTreeMap<u16, f32>,
        heights: &BTreeMap<u16, f32>,
    ) -> Self {
        let bits = |advances: &BTreeMap<u16, f32>| {
            advances
                .iter()
                .map(|(glyph, advance)| (*glyph, advance.to_bits()))
                .collect()
        };
        Self {
            program: embedded.at,
            filed: match embedded.format {
                Filed::Type1 => 0,
                Filed::Read(Format::BareCff) => 1,
                Filed::Read(_) => 2,
            },
            length1: embedded.length1,
            as_filed,
            widths: bits(widths),
            heights: bits(heights),
        }
    }
}
