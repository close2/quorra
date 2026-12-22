//! Counts of the work a preparation does, for the tests that hold it to the size of the file.
//!
//! A cost that is the product of two of a file's counts is shown by counting and never by a clock:
//! a test asks how often a step ran for a document of `n` parts, and the answer does not move with
//! the machine. Compiled into the tests alone.

use std::cell::Cell;
use std::fmt::Write as _;

/// A step whose number of runs a test bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// An object number asked of the document by the walk for the fonts naming a renamed
    /// descriptor.
    ObjectAsked,
    /// Two whole font dictionaries compared with each other.
    FontCompared,
    /// A program's `loca` table decoded.
    LocaDecoded,
    /// A face asked for one glyph's advance by the simple-font route.
    AdvanceAsked,
    /// The page tree walked by the explicit-resources remedy.
    TreeWalked,
    /// A font a `.notdef` finding names, read to learn its descendant.
    DescendantRead,
    /// A font of the survey read in the search for one object's.
    SurveyRead,
    /// A font loaded from its own embedded program.
    ProgramLoaded,
    /// A metadata packet read for the structure fields its value types leave out.
    PacketRead,
    /// One width claimed of a Type 3 procedure compared with a group's.
    ClaimCompared,
    /// An entry of a `/Properties` dictionary examined.
    PropertyExamined,
    /// An object visited by the walk for the pages an object is reached from.
    ObjectReached,
}

thread_local! {
    /// How often each step has run on this thread.
    static COUNTS: [Cell<usize>; 12] = const { [const { Cell::new(0) }; 12] };
}

/// Records that `work` ran once.
pub(crate) fn one(work: Work) {
    COUNTS.with(|counts| {
        if let Some(count) = counts.get(work as usize) {
            count.set(count.get().saturating_add(1));
        }
    });
}

/// What `run` answers, and how often `work` ran in it.
pub(crate) fn during<T>(work: Work, run: impl FnOnce() -> T) -> (T, usize) {
    let read = || COUNTS.with(|counts| counts.get(work as usize).map_or(0, Cell::get));
    let before = read();
    let answer = run();
    (answer, read().saturating_sub(before))
}

/// A file holding `objects`, numbered from 1, the first its catalogue.
pub(crate) fn file_of(objects: &[Vec<u8>]) -> pdf_syntax::Document {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut table = String::from("0000000000 65535 f \n");
    for (number, object) in (1_usize..).zip(objects) {
        writeln!(table, "{:010} 00000 n ", bytes.len()).expect("a string takes text");
        bytes.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        bytes.extend_from_slice(object);
        bytes.extend_from_slice(b"\nendobj\n");
    }
    let (at, size) = (bytes.len(), objects.len().saturating_add(1));
    bytes.extend_from_slice(
        format!(
            "xref\n0 {size}\n{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n\
             %%EOF\n"
        )
        .as_bytes(),
    );
    pdf_syntax::Document::open(bytes).expect("the fixture opens")
}

/// A stream object of `data`, `entries` in its dictionary beside its `/Length`.
pub(crate) fn stream_of(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}
