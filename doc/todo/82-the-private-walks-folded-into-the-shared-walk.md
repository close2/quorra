# 82 — The private walks and budgets, folded into `pdf_syntax::Walk` where they walk the same graph

Status: **direction, nothing built**. From finding 2498-R15 (review 2498, construction C2). A private walk
migrates when its site is touched for its own reason, never in one sweep.
Priority: low; taken beside the work that touches each file.

## What is asked

`pdf_syntax::Walk` (`crates/pdf-syntax/src/walk.rs`) is C2's one construction for walking a reference graph:
`Mode::Once` or `Mode::Paths`, an `Allowance` charged before each body, a `Depth` bound, `remembered` for a
memo, and the first bound reached kept as one `Cut` that `end` records on the document's channel. Beside it the
tree carries private `Walk`, `Budget` and `Allowance` types and `truncated: bool` flags, each with its own
constants, its own visited set or none, and its own idea of when to charge. The ones that walk the same graph
teach a student several ways to do one thing; they are folded as they are touched.

The census is the command's, never a table here:

    grep -rnE '^\s*(pub(\([a-z]+\))? )?struct \w*(Walk|Budget|Allowance)\b' crates --include=*.rs | grep -v /tests/
    grep -rnE '\btruncated: bool' crates --include=*.rs | grep -v /tests/

## Which are the same thing, and which are not

**Not the same thing, and staying**: a type that bounds something other than a walk of `ObjectId`s — a
charstring's operations (`pdf-font`'s `cff.rs`), DER entries (`pdf-signature`), a display list, an XML element
stack (`xmp/serialisation.rs`, `xfa-form`'s markup), an MP4 box tree, IPC frames, processor time, an evaluation's
steps (`pdf-formcalc`, `pdf-script`), a transform's public `Budget`. Most `truncated: bool` fields are of this kind:
a byte or entry count reached. A crate with no `pdf-syntax` dependency (`pdf-render`, `print-job`,
`confined-transport`, `pdf-media-worker`, `pdf-sandbox`, `pdf-pki`, `xfa-form`) cannot take it at all.

**The same graph, and what folding each costs** (read 2026-12-16):

- `pdf-model/src/media.rs`'s rendition walk — the smallest: its seen set, count and flag map onto `Mode::Once`
  with an `Allowance` and a `Depth` of the existing figures. It needs two bound classes in `pdf-model`'s
  `repair.rs` and their `pdf-archive` mapping, the walk passed apart from the reader (`enter`'s closure takes
  `&mut Walk`), and two behaviour changes stated: a reference met again stops being charged, and the cut is
  recorded on the document's channel besides the report's sentence.
- `pdf-archive-convert/src/removed_structure.rs` — semantically exact (seen, then charge, the same depth test),
  but the crate has no `bound_classes!` yet and the depth is threaded through three functions.
- `pdf-model/src/action.rs` (`Mode::Paths` with other state), `pdf-colour/src/function.rs` (memo-shaped, but it
  charges before the memo lookup), `pdf-transform`'s `images.rs` and `form_subset.rs`, `pdf-archive-convert`'s
  `preserve.rs`, `signatures.rs`, `transfer.rs`, `fonts/untagged.rs`, `pdf-archive`'s
  `table/file_structure.rs` — medium: each lacks a node bound, keeps a second set or memo, or is a worklist
  `enter` does not fit.
- `pdf-model/src/page.rs` (charged at many sites), `pdf-model/src/resource_walk.rs` (an iterator over an explicit
  stack, whose `truncated` is the one reference-walk flag), `pdf-archive/src/reach.rs` (breadth-first, with its
  own public `Limit`) — large; each wants `Walk` to grow an iterative form first, and that is its own argument.

## Not done in the round that wrote this

None was folded: the smallest still adds two repair classes and changes what a re-met reference costs, which is
a behaviour decision for the round that touches `media.rs`, not a tidy-up.
