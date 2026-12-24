//! The corpus documents no transform can take, held by name for the five corpus walks.
//!
//! A refusal is not a failure where the document has always been refused, so each walk records it
//! and goes on. A walk that only counted its successes would then pass with every document but one
//! refused. So what is refused is held as the names of the documents, both ways: one that starts
//! to be refused fails the walk, and so does one that stops (`gate_ratchet::population`).
//!
//! The corpus is the pinned `doc/pdf.js` submodule, so the names move only with this tree or with
//! the pin. What one verb refuses beside these is a list in that verb's own walk.

/// The documents behind `entries`, each a name and the reason it was recorded for.
pub(crate) fn names(entries: &[(String, String)]) -> impl Iterator<Item = String> + '_ {
    entries.iter().map(|(name, _)| name.clone())
}

/// The documents that do not open. `pdf-model`'s `corpus.rs` holds the same name and argues it.
pub(crate) const REFUSED_OPEN: [&str; 1] = [
    // Its trailer names an `/Encrypt` that resolves to null, so it says it is encrypted and not how.
    "PDFBOX-4352-0.pdf",
];

/// The documents that open and have no page. `pdf-model`'s `corpus.rs` argues each at length.
pub(crate) const PAGELESS: [&str; 5] = [
    // Every object is behind `/BrotliDecode`, a filter ISO 32000-2 does not define.
    "Brotli-Prototype-FileA.pdf",
    // Truncated before its catalogue.
    "REDHAT-1531897-0.pdf",
    // 184 bytes of unterminated dictionaries.
    "bug1020226.pdf",
    // Its one page has a generation number no reader can hold, so `/Kids` names the null object.
    "poppler-85140-0.pdf",
    // Its `/Kids` lost the bracket that made it an array, and names an object that does not parse.
    "poppler-937-0-fuzzed.pdf",
];
