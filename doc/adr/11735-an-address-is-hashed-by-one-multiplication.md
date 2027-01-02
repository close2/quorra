# 11735 — An address is hashed by one multiplication

Status: accepted and built. Session 3564.
Clauses: none.

## Context

The tenth train's `confined_path` gate found eight `*_worker_kinstructions` rows above their bands by half a per cent to twelve. Callgrind's profiles of the worker at `7a447422e` and `f7a4af4fd`, compared function by function, show the same work on both sides: as many hashes of a `usize`, each about 59 instructions dearer. The compiler had inlined `SipHash`'s `write` into `RandomState::hash_one::<&usize>` in the one build and not in the other; the source of both functions is the standard library's and did not change. Which of the train's four merges tipped it was not pursued, because any change of the program's code may.

All but a few dozen of those hashes are `protocol::display_list::Interned`'s, which gives each shared object of a page its number on the wire and finds it again by its address: once for every glyph drawn, and again for each time the table grows.

## Decision

`Interned` keeps its numbers in a `ByAddress` table (`crates/viewer-confined/src/protocol/address.rs`), whose hasher multiplies the address once and folds the product's upper half into its lower.

`SipHash` and its seed are against somebody who chooses the keys. These are addresses the process's own allocator gave; no number of a document and no field of a message reaches the table. Nothing walks the table in its order: what is written goes by the list beside it.

Thousands of instructions of the worker's serving thread, as `confined_path` counts them, three runs of each build within a tenth of a per cent:

| | inlined, as the bands were taken | called, the tenth train | this |
|---|---|---|---|
| BPC, a turn back | 406 | 429 | 374 |
| BPC, a turn onto a page read ahead | 2451 | 2766 | 1973 |
| WTPDF, a turn back | 531 | 566 | 486 |
| WTPDF, a turn onto a page read ahead | 1245 | 1341 | 1097 |
| ISO 32000-2, a turn back | 711 | 761 | 629 |
| ISO 32000-2, a turn onto a page read ahead | 829 | 893 | 734 |
| `xfa_filled`, the first frame | 5283 | 5338 | 5237 |
| `opt_demo`, the first frame | 3263 | 3321 | 3226 |

Seven bands go down by it; `xfa_filled`'s first frame stays inside its own.

## What was looked at and left

The worker's other tables on this path with an address for a key are `pdf-model`'s (`content::document_memo`, `view::field_tree`, `view::field_name`): a gesture hashes at most two dozen keys in all of them together, where a turn hashes some two thousand for the wire. They keep the standard library's hasher. The tables of the host's side (`display_list::Pool`) are keyed by a fingerprint of bytes the untrusted worker sent, which is somebody choosing the keys; they keep it too.

## Not chosen

Raising the eight bands with the cause written beside them, which `doc/questions/A2949` allows: the next build may inline the hash again or not, and a band wide enough for both hides an eighth of a turn's work.
