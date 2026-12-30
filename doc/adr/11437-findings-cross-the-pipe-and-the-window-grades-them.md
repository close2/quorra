# 11437 — Findings cross the pipe, and the window's process grades and words them

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.8.2.2, Table 257. For [11105](11105-a-change-is-as-loud-as-what-it-does-to-a-reader.md), point 7.
Code: `crates/pdf-difference/src/{survey,report,wire}.rs`; `crates/viewer-host/src/signed_changes/words.rs`.

## Decision

1. **Two values cross**: the `Survey`, which is what the objects say of every version, and for each page a `Seen`, which is its places. Neither holds a document. They are facts: *this box of a form lies here, it
   covers words, it differs from the first version*.
2. **`Report` in the window's process adds them up** and answers at any moment: each `Change` with its page, box, kind and grade, the signatures it differs from, the one that covers what is there now, whether it is to be
   seen and whether it covers something; whether that is *at least* all; and of what it cannot be said. It is a function of what has come, so an answer that comes late changes the sum and nothing has to be taken
   back by hand: a field is *filled in* until its page was drawn, and then may turn out to show another value.
3. **The bytes are written in `pdf-difference`**, where the match over each kind is whole: a kind of finding added there and not written does not compile. Each value has one spelling. A list grows as it is
   read, never to the length it claims, and a rectangle that is none is refused. The target `difference_wire` fuzzes both directions.
4. **Every sentence is in one module**, `signed_changes::words`, over `Report` and the names of the signers. Windows have none of their own. The document's own words are given apart, cut and escaped, to be put behind *The
   document says:*.

## Why the grade is not the worker's

A worker that a file took over could call its own forgery quiet. It can still lie in what it finds, and no design ends that; but the rule by which a kind is loud stands on this side, and a finding has to be
invented whole. The rule is also what changes most often, and changes without a new protocol.
