# 8789 — Seven more phases of the preparations, each a struct `Prepared::of` calls in order

Session 3074. Status: **accepted, built** (`pdf-archive-convert`'s `prepare.rs`: `Destinations`,
`Surveyed`, `Definitions`, `ColourDefaults`, `StreamRepairs`, `InlineRepairs`, `PacketEdits`). Todo 74 section 16; ADR 8768 (the first phase, `FailedRows`), whose
shape these follow; ADRs 2007, 2021, 2035, 2130, 2518, 2705, 2747, 4065 (the destinations), 2114,
2230, 2638, 3358, 3557, 3558, 3997, 4066, 6798, 6821, 7382 (what asks the survey), 1990, 2522,
8381 (the definitions).

## The decision

After `FailedRows::of`, `Prepared::of` worked out seven more groups whose later readers read only
their results, never what they computed on the way. Each is now a struct with an `of`, and
`Prepared::of` calls them in order at the top of the function, destructuring each once no later
phase reads it whole, so every later step reads the same local names it read before:

1. **`Destinations::of`** — the replaced and restated destination profiles, the output intent,
   the supplied destination, whether the intent answers the `DeviceCMYK` sentence itself, the press
   a `/DefaultCMYK` states, and whether that default is prepared. Its steps are named functions
   (`replaced`, `restated`, `intent`, `supplied`, `assumed_press`), called in the order each reads
   the one before: the intent names the replaced profile, the supplied destination names the
   intent's. Only `intent` takes `Spare`.
2. **`Surveyed::of`** — every reason to walk the content streams (the colour defaults the intent
   asks for, the photographs, the runs, operators and intents written as drawn, a refused
   `/CIDToGIDMap`) and the one walk where any holds. Its comment that the survey is walked once is
   its own now. The struct carries eight flags under a `struct_excessive_bools` expectation, for the
   reason `Authorisations` gives: each is read by name, and a set would be read back as words.
3. **`Definitions::of`** — the page resources, the forms' copies, the names the resources row
   defines, and `fonts/font-programs-embedded` raised where a definition names one of this
   reader's faces. It takes the failed rows by value and returns them with the raised row, which
   is the rebinding of `failed` that was there before. The comment saying why the definitions come
   before the fonts stays above the call in `Prepared::of`, where the order is.

4. **`ColourDefaults::of`** — the `/DefaultCMYK` over a press, the formula's where that one is
   not, the alternates shown, and the grey and RGB defaults. It reads `&Destinations` and
   `&Surveyed` whole, which is why those two are destructured only after it: passed field by field
   they were ten arguments.
5. **`StreamRepairs::of`** — the hexadecimal repair, the languages, the content written as drawn
   and the Type 3 widths, each kept from a stream an earlier one writes. The hexadecimal repair
   was prepared before the colour defaults and is now prepared after them: it reads the document
   and the survey and nothing else, takes no `Spare`, so no object number moves, and the proof
   below holds the outputs to that.
6. **`InlineRepairs::of`** — the inline images' `/I` and filter, which read every content-stream
   repair's sites from `&StreamRepairs`.
7. **`PacketEdits::of`** — the XMP packets composed afresh, the framing restated, and the four
   editors (properties removed, prefixes respelled, schemas and fields described), each in what the
   one before left, with the names removed and discarded that their recorded actions carry.

What is left of `Prepared::of` is some 1 200 lines, from the Type 3 glyph procedures, the appended
pages and the annotations on; todo 74 section 16 names the next group.

One finding, not changed: `assumed_press` is always `Some`, since ADR 2747's assumed inks stand in
where nothing else does, so `cmyk_by_supply`'s `plan.profile.is_some() || assumed_press.is_some()`
is always true. Dropping it is a behaviour-neutral simplification this proof-only round did not
make; `Destinations::of` now shows the `Some(…)` it rests on.

## Proved unchanged

`quorra-transform archive` built from `main`'s `prepare.rs` and from the change, after the third,
sixth and seventh cut, over every twenty-fifth file of `doc/pdf.js/test/pdfs` (38 files) to `--to
2b` and `--to 4`, the veraPDF corpus's `PDF_A-2b` directory (986 files) to 2b and its `PDF_A-4`
directory (487) to 4: 1 549 conversions, 1 165 written and 384 refused with exit 4 in every arm.
Every output and every message (2 714 files) is identical once the dates and document identifiers
are masked, and the 74 files that differ before masking are the same 74 in which two runs of one
build differ. Each arm ran from a directory of its own holding its own `quorra-transform-worker`:
the conversion runs in that worker, which the command finds beside itself, so two arms sharing a
directory compare one worker with itself. Callgrind ran `pdf_archive_convert::convert` in process
from a probe over `rotated_freetexts.pdf`, `calrgb.pdf` and `franz_2.pdf` to 2b, five runs an arm
interleaved, since the worker cannot run under Valgrind: median 651 325 362 instructions before and
651 384 610 after the third cut (+0.009%, identical runs spread 0.0095%), 651 361 167 and
651 371 269 after the seventh (+0.002%, spread 0.018%). The command-line comparison was rerun
once more on `5fd6d845a`, whose `prepare.rs` renames a flag method, against the change: all 2 714
identical once masked.

ADR 8768's own run is rerun the same way: its CLI arms shared one directory, so its command-line
comparison held one worker to itself. `prepare.rs` from before it (`c52a84aea`) against `main`'s,
each arm with its own worker, over the 38 pdf.js files to 2b and 4: all 130 files identical once
masked, so its result stands; its callgrind figures ran in process and were never affected.
