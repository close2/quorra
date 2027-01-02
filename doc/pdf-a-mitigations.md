# Mitigations: what a refusal could do instead, requirement by requirement

Commissioned by the project owner on 2026-09-11:

> Please really take a step back for every refusal and consider what the best mitigation would be
> and if a human could choose this mitigation using a configuration.

This file is the answer, and it is a **catalogue rather than an argument**. `doc/rfc/0007` designs
the mechanism — four remedy kinds, a site-and-target pair, a departure with a predicate — and says
in its own section 4.7.5 that *the catalogue is the bulk of this feature, not the mechanism*. What
follows is that bulk: every requirement this converter refuses today, with four answers beside it.

`doc/pdf-a-conversion-limits.md` is the companion and is not repeated here. Where it already argues
a loss, this file cites its section and adds only what is new.

**The corpus is evidence, and not the gate.** The owner, answering `doc/questions/Q865` on
2026-11-16:

> the corpus is not what counts!  Even if we have no document at all, we should consider such
> mitigations.

So a mitigation is weighed and built from what ISO 19005 and ISO 32000-2 require, and a census that
finds no document reaching it is a fact about the corpora held, never a reason to leave an entry at
*none* (ADR 2907).

**What a problem, a mitigation and a profile are is `doc/profiles/README.md`'s to say**, with what each
shipped profile may lose. An entry below states the mitigations; it does not define a profile again.

## 0. How to read an entry

Each entry answers the owner's four questions in a fixed order:

- **Mitigation** — what the best answer is, from `doc/rfc/0007` section 2's closed vocabulary
  (`stop`, `discard`, `preserve`, `derive`), stated concretely. Where the honest answer is *none*,
  the entry says so with the argument, and that is finished work rather than a gap.
- **By target** — whether the six targets differ, and whether they differ **in kind** (a different
  answer) rather than in availability (the same answer, reachable or not).
- **From a configuration** — what an operator would have to know, and what they would type. A
  mitigation an operator cannot express, or cannot understand the cost of, is not one.
- **Departure** — RFC 0007 section 4.7.5's kind **A** (another part of ISO 19005 already relaxes it
  — computed, not guessed), **B** (no part does, and departing still leaves an archive), or **C**
  (departing defeats what the format is for), and whether a predicate can narrow it.

The header line of each entry carries the requirement identifier, the clause in each part that
states it, which targets bind it, and what the converter answers today.

### 0.1 Provenance, and why nothing from ISO 19005 is in quotation marks

The same rule `doc/pdf-a-conversion-limits.md` states: ISO 19005-2:2011 and ISO 19005-4:2020 are
licensed to a single reader, so this file cites their clauses by number and paraphrases. ISO 32000-2
is quoted normally, in quotation marks, and `cargo test -p conformance` checks those quotations
against `doc/md/`. A `§` is a clause of ISO 32000-2 and nothing else; ISO 19005 clauses are written
out in full.

**How a section reference is written here.** Three documents are cited constantly and the rule about
`§` makes the distinction cheap to state:

- **`§`** is a clause of ISO 32000-2 and nothing else.
- **"the limits document's section 3.5"**, or "section 3.5 of the limits document", is
  `doc/pdf-a-conversion-limits.md`.
- **"RFC 0007 section 4.6"** is `doc/rfc/0007`; where the sentence already names the RFC, the
  reference is a bare "section 4.6".
- **A bare "section 13.3"** with no document named is a section of this file.
- ISO 19005's clauses are written out in full — "ISO 19005-2 6.2.4.3" — never with a `§`.

### 0.2 Three vocabulary findings, before the catalogue

Working the list turned up three things the RFC's vocabulary does not hold. They are reported here
because they are findings about the format, which section 14 of this file collects.

**`supply` is a fifth remedy kind, and it is the direct answer to the owner's question.** RFC 0007
section 2's four kinds all describe what happens to *the document's* content. A whole class of
refusals is unblocked instead by **the operator stating a fact the document does not** — a role map
for a producer's own structure types, the archive's language, which of two conflicting `Separation`
definitions wins, the media type of an attachment, which of a CMap's two write modes its producer
meant. This is not `derive`: no tool makes anything, and nothing is inferred from the document. It
is a human putting their own knowledge into the file, recorded as theirs. It is the single most
common way a refusal in this catalogue becomes a conversion, and `A48`'s line is not crossed by it,
because `A48` binds *this program's* guessing and not an operator's statement. It does need `A48`'s
other half: the report and `xmpMM:History` must say the value came from the configuration rather
than the document. **Built at one of the twelve since session 999**
(`embedded-files/associated-file-media-type`), with both halves of that condition enforced;
`doc/adr/1019` is the record.

**A refusal that is `NOT_BUILT_YET` because a lossless rewrite is owed must not be configurable at
all.** Around a third of the rows below are of that kind: the right answer loses nothing, nobody has
written it, and offering an operator a `discard` to get past it would trade a permanent loss for a
missing afternoon's work. Those entries are marked **owed, not optional** and their configuration
answer is *none by design*.

**Predicates come in two costs and the format should say which.** RFC 0007 section 4.7.2's
`media-type = [...]` is declarative: the converter reads a key and compares it. *"Depart only where
removing the transfer function changes no pixel"* is a **computed** predicate — it needs the
document rendered twice. Both are useful; only the first is free, and a configuration format that
spells them the same way hides that from the person writing it.

**A thing written inside its parent.** ISO 32000-2 §7.3.10 lets any object be labelled as an indirect
one, so what a repair finds by its number is given one before anything is decided (ADR 9853). What the
numbering answers on its way, a missing file identifier or one font written on two pages, is decided and
reported all the same, and an annotation's flags written `2.0` are read as 2 (ADR 9924). An entry
below that refuses a dictionary for having no object of its own speaks of one that pass does not number.

## 1. The list, and what the census computed

The instrument is `crates/pdf-archive-convert/src/census.rs` (ADR 0955):

```sh
cargo run -q -p pdf-archive-convert --example archive_census
```

It counts target-requirement pairs. As **distinct requirements** the refusals are **118**, and every
one has an entry below:

| area | requirements refused |
|---|---|
| graphics (colour, halftones, images, content streams) | 38 |
| fonts | 20 |
| implementation limits | 10 |
| file structure | 10 |
| metadata | 8 |
| annotations | 8 |
| actions | 8 |
| logical structure | 4 |
| forms | 4 |
| embedded files | 4 |
| optional content | 3 |
| signatures | 1 |

### 1.1 Kind A is computed, and the computation over-reports

RFC 0007 section 4.7.5 says the census can decide kind A mechanically, and it can: a requirement
that does not bind all six targets is one some part or flavour of ISO 19005 does not state. **57 of
the 118 are kind A candidates by that test** — every implementation limit, every Level A
requirement, the part-2 JavaScript and `/AS` prohibitions, the part-4 `/Info` rules.

**The computation over-reports, and the over-reporting is itself a finding.** Three shapes make a
candidate spurious:

- **Renumbered siblings.** `annotations/subtype-defined-in-iso-32000-1` binds part 2 only and
  `annotations/subtype-defined-in-iso-32000-2` binds part 4: that is one rule under two spellings,
  not a relaxation. The genuine relaxation inside it is narrower — part 4 admits `3D` and
  `RichMedia` at 4e and `FileAttachment` at 4f.
- **Superseded keys.** `graphics/no-halftone-phase-in-a-graphics-state` (part 2, `/HTP`) and
  `graphics/no-halftone-origin-in-a-graphics-state` (part 4, `/HTO`) forbid the key of their own
  edition. Neither part permits what the other forbids.
- **Requirements that only exist at one target because that target invented the feature.**
  `embedded-files/pdfa-4f-carries-embedded-files` binds 4f alone because only 4f requires an
  attachment at all.

So the census's A is a **candidate list a reader must confirm**, not a verdict. Read one by one,
**43 of the 57 are genuine** and 14 are one of the three shapes above. The remaining sort is a
judgement and the entries carry it: **20 requirements where this catalogue says depart from nothing
(C)**, **8 where the departure splits B/C on a predicate**, and the rest **B**.

One caution about what the sort means, because two entries would otherwise look contradictory. **A
is about evidence, not about advice.** A requirement can be a genuine kind A — some part of ISO
19005 does not state it — and its entry can still say *do not depart here*, because departing at the
target that does bind it defeats what that target is for. `logical-structure/structure-tree-root` is
the standing case: 2b and 2u ask nothing of logical structure, so the evidence is A, and a Level A
file with no structure tree is a claim about the one thing Level A means, so the advice is C. Where
the two diverge, the entry's answer is **retarget** rather than either.

### 1.2 The three general findings that recur

Three answers turn up again and again, and stating them once keeps the entries short.

**The 4f preserve.** ISO 19005-4 Annex A.2 lets a PDF/A-4f file hold an embedded file of *any* type.
So at that one target, **anything this converter would otherwise throw away as a byte string can be
kept as an attachment**: a rejected ICC profile, a media stream from a removed `Screen` annotation,
an XMP packet that would not parse, an XFA packet, a halftone or transfer function sampled to a
file, the source document itself. ISO 19005-4 Annex B admits the same for 4e. This turns a long list
of `discard`s into `preserve`s at two of the six targets, and it is the largest single thing this
catalogue found. The cost is honest and small: a reader has to go looking, and the information is no
longer in the place a PDF reader interprets.

**The appended page.** `doc/rfc/0007` section 4.6.1: all six admit as many pages as a document
likes, so appending is available where attaching is not. Composing such a page is inside
`CLAUDE.md`'s authoring exclusion by its third amendment, which `doc/questions/A58` ratified and
ADR 1014 argues. What it costs is section 4.6.2's list — page labels, the outline, and the
structure tree — and all three are carried out: the labels and the outline by ADR 1025 (over a label
tree of any depth by ADR 2671), the structure entries by ADR 1163.

**The operator's own knowledge.** section 0.2's `supply`. Where the refusal is *nothing in the file
says which*, the operator often knows, once, for their whole archive.

---

## 2. File structure and encryption

### `file-structure/no-encryption`
ISO 19005-2 6.1.3, ISO 19005-4 6.1.3 · all six · **built** (ADR 1187): `Loss::Encryption`, the word
`encryption`, with the permission statement below

- **What was built.** §7.6.2 makes encryption a property of the *file*, so the objects this
  conversion carries were already decrypted when the source was opened and the output's own trailer
  holds no `/Encrypt`: the act was being performed and nobody had named it. What the build adds is
  the *decision* — section 3.5's Ask, so nothing is lost in silence — and the `preserve` below,
  which is now the report's line per document and an `xmpMM:History` entry naming every Table 22
  flag the source withheld. **The `preserve` word is read** (ADR 9062): a row stating it takes the
  same loss, and `record = ["report", "history", "page"]` names where the claim is kept — the first
  two wherever the loss is taken, `page` on the statement page under the loss, as the handler with
  its `/V` and `/R`, one `Permitted:` or `Withheld:` line per Table 22 operation, and whether the
  owner password opened the source. `on-missing-password` takes `stop` alone; `keep-everything`
  answers the row this way at all six targets.
- **A stream the source's decryption refused is outside every remedy** (ADR 9102). The reader holds
  it empty — §7.6.6's `EFOpen` filter opened without its password, or a `/Crypt` name `/CF` does not
  define — so there are no bytes to carry, preserve or state; an output that would reach one is
  refused by name, the source's object and the credential that would decrypt it in the sentence,
  never written with the stream empty.
- **Mitigation** — `discard`, and **a `preserve` nobody had written down beside it**. Decrypting and
  dropping `/Encrypt` is the limits document's section 3.5 Ask and stays that. What the limits
  document's section 3.5 treats as lost with it is Table 22's `/P` flags — *"no printing", "no
  extraction"* — and those are a **statement**, which survives even though the enforcement cannot:
  write the permission set the producer asserted into the report and into `xmpMM:History`, and under
  4f attach the source file's own permission record. The archive then says what the document
  claimed, which is what an archivist actually wants; what it no longer does is enforce it. This is
  the same move `doc/rfc/0007` section 5 makes for a signature, and it applies here for the same
  reason.
- **By target** — no difference: both parts forbid `/Encrypt` outright.
- **From a configuration** — `remedy = "discard"`, and the operator must know two sentences: the
  output is readable by anyone holding it, and the producer's permission flags stop being asserted.
  What a configuration **cannot** carry is the password: it is per document, so it is given beside
  the document, one by `--password-fd` or a list of them by `--password-list` (ADR 10238), with
  `on-missing-password = "stop"` where none opens it. An archive whose queue is its own documents
  usually holds a few owner passwords for the fleet, and the list is those; a queue of documents from
  the public is not, and the configuration should not pretend otherwise.
- **Departure** — **C**. `doc/rfc/0007` section 4.7.5 names encryption as its own example and the
  reasoning holds: an archive nobody can decrypt is not an archive. No predicate rescues it — not
  even *"depart only where the user password is empty"*, because a file that is still encrypted is
  still a file whose readability depends on an algorithm surviving.

### `file-structure/crypt-filter-is-identity`
ISO 19005-2 6.1.7.2, ISO 19005-4 6.1.6.2 · all six · **built** (ADR 1187), by the row above

- **Mitigation** — as above; it is the per-stream half of the same act and has no separate answer.
- **By target** — none.
- **From a configuration** — answered by the encryption site; a separate key for it would let an
  operator authorise half a decryption, which is not a state a file can be in.
- **Departure** — **C**, for the reason above.

### `file-structure/document-information-dictionary-needs-piece-info`
### `file-structure/document-information-dictionary-holds-only-a-modification-date`
ISO 19005-4 6.1.3 · PDF/A-4, 4f, 4e · **built** (ADR 1269)

- **Mitigation** — `preserve`: move what `/Info` holds into the XMP packet and delete the
  dictionary, which is the limits document's section 4.2 answer and §14.3.3's own direction of
  travel. Nothing is lost for the keys XMP defines a home for. For a **custom** `/Info` key there is
  no defined home: `carry` writes its value unchanged under this converter's namespace for a
  dictionary key (ADR 2680), and `discard` drops it.
- **By target** — **kind difference, and it is the whole answer**: part 2 states no such rule, so a
  PDF/A-2 target carries `/Info` through untouched. This is the cleanest *retarget* answer in the
  catalogue: the document is not failing, the target is asking.
- **From a configuration** — `remedy = "preserve"` plus `unmapped = "carry" | "discard" | "stop"`
  and `unreadable = "discard" | "stop"`. `carry` loses nothing, so it is what a row saying nothing
  and a run with no profile take, and a value it cannot carry as stated keeps its refusal there
  (`doc/questions/A2257`, ADR 6533); `at-least-a-scan`, `as-shown` and `only-metadata-loss` say
  `discard`. The operator needs one fact: a reader's File → Properties panel changes where it reads
  from. Nothing else is visible.
- **Built** (ADR 1269). Each entry is written into the XMP packet under the property §14.3.3's
  Table 349 NOTE names for its key, in the shape ISO 19005-2 6.6.2.3.1 makes that property's — a
  `dc:title` written as a simple value would fail `metadata/properties-use-known-schemas` on the
  converter's own output, and §14.3.3's EXAMPLE prints the two container shapes. `xmp::supplement`
  is **additive by construction**, because §14.3.4 permits an addition only into a silence and says
  of the other case that a processor "should leave the inconsistent values unchanged"; the report
  names every entry and what became of it. Where the catalog states a `/PieceInfo` the dictionary
  is kept holding `/ModDate` alone, which the clause's own carve-out is for and §14.5 is the reason
  for — and then both sources are written, so a `/ModDate` the packet's `xmp:ModifyDate`
  contradicts refuses the conversion rather than leaving §14.3.4's fourth `shall` broken.
- **A value not of its key's form** (ADR 2358) — a `/CreationDate` or `/ModDate` that is not
  §7.9.4's date, or a value that is neither a text string nor `/Trapped`'s name. A date is read as
  the text string §7.9.4 makes it first, so a UTF-16BE or UTF-8 spelling of a date moves like any
  other. What no reading makes a date names no instant for `xmp:CreateDate` to hold, and choosing
  one is `doc/questions/A48`'s forbidden repair, so the answer is the operator's: `unreadable =
  "discard"` drops the value and the report names the key, `stop` keeps the refusal by name;
  `at-least-a-scan`, `as-shown` and `only-metadata-loss` say `discard`, as they do for `unmapped`.
  A `/ModDate` the clause keeps beside a `/PieceInfo` is never dropped: it stays as written, and is
  refused only where the packet's `xmp:ModifyDate` names an instant it would have to equal. A
  trailer `/Info` that is empty, or names an object that does not exist (§7.3.9's null), moves
  nothing and goes. A Table 349 value whose text holds a character XML 1.0's `Char` production
  excludes (U+0000 in `poppler-742-0-fuzzed`'s `/Title`) leaves no packet well-formed, and is
  answered as a carried value the packet cannot hold is (ADR 2681): removed and stated under
  `append-statement`, dropped and named under `discard` as the second step or as `unreadable`,
  refused by name otherwise (ADR 3238); the packet's writer refuses such a value itself, by the
  property's name, whatever its caller asked (ADR 3253). A carriage return is no such character: it
  is written as `&#xD;`, which XML 1.0's end-of-line handling leaves, so a Table 349 value and a
  carried one holding it come back as the dictionary stated them (ADR 3254).
- **A string some of whose bytes its encoding defines no character for** (ADR 9857). Zero bytes at the
  end of a `PDFDocEncoding` string are a program's own terminator and hold no character: every profile
  leaves them off, and the report and the history count them (`doc/questions/A2691`). Of any other
  such byte the rest of the value moves: under `append-statement` the page writes the bytes
  in hexadecimal with their offsets, under `discard` the report counts them, and otherwise the value
  is refused by name. A string with no defined byte left, and a date one of whose inner bytes is
  undefined, are answered whole as the entry above says.
- **`unmapped = "extension-schema"` is recognised and refused**, and this entry offered it in
  error. ISO 19005-2 6.6.2.3.2's container describes a schema *a packet uses*, and a `/Info` key is
  in no schema: putting one into the packet needs a namespace URI first, and a namespace URI is the
  property's identity rather than a label for it. Nothing in the file states one, and the de-facto
  URI a large vendor uses is exactly what `CLAUDE.md` principle 5 forbids presenting as derived.
  ADR 1269 section 5 is the argument; `--remedy-sites` names the answer.
- **Departure** — **A**, confirmed: part 2 permits the dictionary. Narrowable by key name — *keep
  `/Title` and `/Author`, drop the rest* — which is the shape an archive with a catalogue index
  actually wants.

### `file-structure/stream-filters-are-standard`
ISO 19005-2 6.1.7.2, ISO 19005-4 6.1.6.2 · all six · **built for Table 92's abbreviations**
(ADR 1952), `not-built-yet` for every other name

- **Built** — a stream naming a filter by the abbreviation ISO 32000-2 §8.9.7's Table 92 gives it
  for inline images (`AHx`, `A85`, `LZW`, `Fl`, `RL`, `CCF`, `DCT`) states the full name instead,
  its bytes untouched (`Stated`): this reader decodes each as the filter it abbreviates, so the
  page was drawn through that filter. Of the census's 26 failing streams, 14 are abbreviations.
- **Built for a stream the window drew as absent** (ADR 2689, the loss `undecodable-stream`): an
  image or form becomes a form drawing nothing, a content stream holds no operator, a font program
  is left out, an object or cross-reference stream is not written. **An ICC profile** is written,
  at the same object, as the profile of the device space Table 65 has the window draw its colour
  space in where the profile is not understood — the assumed inks for `/N 4`, sRGB for `/N 3`
  (ADR 3211); one component, or an `/Alternate` other than that device space, stays refused by
  name.
- **An object that does not parse** — the reader reads it as §7.3.10's null, so the row reads the
  filters its bytes name under `/Filter` before its `stream` keyword, and the converter refuses it
  by its own sentence: with no dictionary read there is no role to write it absent in (ADR 6871).
- **Mitigation** — **none, for a stream anything draws under a name that is no abbreviation**,
  and the argument is short: re-encoding
  needs the decoded bytes and the decoded bytes need a decoder nobody specifies. There is no tool
  the configuration could name, because the filter is not a published format. The one case with an
  answer is a stream **nothing references**, where ISO 19005-2 6.2.2's exemption for an unreferenced
  named resource means the requirement never applied (`doc/todo/62`); that is a validator fix, not a
  remedy.
- **By target** — none. Both parts name the same standard filter set.
- **From a configuration** — nothing to offer. An operator can supply a decoder as a tool only if
  one exists, and if one exists the filter is not really outside the set — so the honest shape is
  `stop` with the filter's name in the report, which lets a human decide whether their world has a
  decoder.
- **Departure** — **C**. A stream whose bytes no conforming reader can turn back into data is the
  external-stream case with the dependency moved from a disk to an algorithm.

### `file-structure/ascii-data-ends-at-its-end-of-data-marker`
ISO 19005-2 5.1, ISO 19005-4 5.1, through ISO 32000-2 §7.4.2 and §7.4.3 · all six · **built in
session 2193**, `discard` at `ascii-data-as-decoded`

- **Mitigation** — `discard`: a stream whose `ASCIIHexDecode` or `ASCII85Decode` stage reaches the
  end of its data before `>` or `~>` is written as the bytes this reader decoded through every stage
  in front of any image codec, re-encoded as one `FlateDecode` with the codec's stages kept — the
  construction `LZWDecode`'s re-encoding makes. §7.4.3 makes a final partial group the encoding of
  the last bytes only where the marker follows it, so the cut group states no bytes; this reader
  draws the complete groups (ADR 3281), and the output is what the window drew. The cut group's
  characters are the loss, which another reader may have padded into bytes; the report names each
  stream, its stage and its length (ADR 3462). An external or undecryptable stream, parameters
  naming another object, or a later stage that reports damage of its own over the bytes the cut
  handed on keeps the refusal, by name.
- **By target** — none; both parts bind the base standard alike.
- **From a configuration** — `[site."file-structure/ascii-data-ends-at-its-end-of-data-marker"]`
  with `remedy = "discard"`, which `as-shown` and `at-least-a-scan` carry; `state-every-loss` answers
  `try = ["append-statement", "discard"]`, whose first step composes no page at this site.

### `fonts/font-maps-read-as-written`
ISO 19005-2 5.1, ISO 19005-4 5.1, through ISO 32000-2 §9.10.3 and §9.6.5.1, over the reader's log
of repairs · all six · **built in session 2217**, `discard` at `font-maps-as-read` (ADR 3570)

- **Mitigation** — `discard`: a font whose `/ToUnicode` is not a stream loses the entry, one whose
  `/Encoding` or `/BaseEncoding` names no predefined encoding loses the name, and a malformed
  `/Differences` is written as the codes and names this reader assigned — each what the reader
  read, proved before writing by every single-byte code of a simple font drawing its outline at its
  advance as it drew. The producer's words at those places are the loss. A font the proof does not
  hold for — a nonsymbolic TrueType font's unknown `/Encoding` name — keeps the refusal, by name.
  The file's own `xmpMM:History` gains one `converted` entry naming the clauses, the loss and every
  object written, `doc/questions/A48`'s condition for writing an interpretation (ADR 7197). A
  `/ToUnicode` `CMap` with entries that do not read is written again at its object from the
  mappings this reader read, proved to answer every code alike at every width, its dropped entries
  named in the report (ADR 3781); a map cut by one of this reader's bounds keeps the refusal. A
  composite font's encoding `CMap` with entries that do not read is written again from its reading,
  proved by reading back into the same codespace ranges and mappings, which is every string cut
  and selected alike; one naming another with `usecmap` in its own text, or with an unusable
  `/WMode`, keeps the refusal, by name (ADR 3804). A Type 3 font's maps are restated alike, its encoding name read as no table written
  as the encoding dictionary assigning no code (Table 110 requires one), proved by every code
  naming the glyph it named (ADR 3793); a font written directly inside another object is restated
  in its holder; and a damaged map that also states placeholders has them taken out of the map as
  read, so the font names one map, whole and free of them (ADR 3794).
- **By target** — none; both parts bind the base standard alike.
- **From a configuration** — `[site."fonts/font-maps-read-as-written"]` with `remedy = "discard"`,
  which `as-shown` and `at-least-a-scan` carry; `state-every-loss` answers `try = ["append-statement",
  "discard"]`.

### `conformance/adheres-to-the-base-standard`
ISO 19005-2 5.1, ISO 19005-4 5.1, over the reader's log of repairs (ADR 3506) · all six · **built in
session 2205** (ADR 3521, ADR 3522), content and page-box classes in session 2214 (ADRs 3557–3560),
per document

- **Mitigation** — by what the reader repaired. A repair outside content and outside stream data is
  answered by the whole-file rewrite, losing nothing. Stream data a filter decoded only in part
  (`syntax/stream-data-damaged`) is `discard` at `damaged-data-as-decoded`: the stream is written as
  the bytes this reader decoded through every stage in front of any image codec, re-encoded as one
  `FlateDecode` — the ASCII row's construction for any stage's damage — and the encoded bytes past
  the damage are the loss; the report and `xmpMM:History` name each stream, the stage and the
  damage. A stream whose one fault is cut ASCII data is left to the row above. A font program no page
  shows text with is not restated: it leaves its font descriptor at `unshown-damaged-program`, here
  and at the three rows that hold a program to its format (ADR 9815). A repair inside a
  content stream (`pdf_syntax::Site::Content`) is answered, in this order: an operator `pdf_model`
  repaired (short of operands, wrong operand type, `Q` with nothing saved, colour operands that do
  not fit, operands left over in front of its own, a wrong-typed `BDC` with its section, an `EMC`
  closing nothing) is written out with its operands where the page draws the same without it,
  proved by drawing both, at `content-as-drawn` (ADR 3558, ADR 3615, ADR 3631); a text-positioning
  or text-showing operator outside a text object is enclosed in a `BT … ET` added around its run,
  opening with a `Tm` stating the matrix this reader drew it by where that is not the identity,
  closed before the first operator §9.4.1 keeps out of a text object (or by the producer's own
  stray `ET`), under the same proof and loss, and refused by name where the walk cannot state the
  matrix (ADR 3661), a `Td` or `TD` from a matrix the walk states being composed onto it (ADR
  3736); where the source's cross-reference table was rebuilt by scanning, the proof's
  second file is written whole rather than appended (ADR 3662); a colour operator whose one, three
  or four operands do not fit the space is written as the device operator this reader drew them by,
  operands kept (ADR 3679), the space judged in a form being
  the one its `Do` left in force (§8.10.1, ADR 3697); an inline image entry this reader did not read, its key stated twice, is written out
  (ADR 3678); a marked-content section left open where its content stream ends is closed there by
  an `EMC` (ADR 3734); inline image data past the end its decoding states, up to the `EI` found by
  searching, is cut, and a hexadecimal string's byte that is neither a digit nor white space is
  written out, which answers ISO 19005-2 section 6.1.6's `hexadecimal-string-holds-only-digits`
  in a content stream too (ADR 3735) — each under the same proof and loss, and a class the proof's
  second file still needs at a page or form is answered nowhere in it, so the page keeps its
  refusal or its photograph (ADR 3733); a number in exponential form is written as the
  decimal of the value read, at `content-as-drawn` with no proof needed (ADR 3677); a property list nothing defines is defined as a membership dictionary
  naming no group, losing nothing (ADR 2684, ADR 3631); under
  `at-least-a-scan` the page holding any other is photographed at `page-as-image` (ADR 3557); a repair
  in an annotation's appearance, and every repair under `as-shown` the first answer leaves, is
  refused by name under the fence, the class, its clause and why no write states it in the sentence
  (ADR 3560 and ADR 3680 list what stays). A page box this reader could not read (`model/media-box-substituted`,
  `model/page-boundary-unusable`) or read by the first four of more numbers (`model/page-boundary-past-four`) is written on a `/Type /Page` object as the box it drew the page
  with, losing nothing (ADR 3559, extending ADR 3142). Data no filter decodes is refused by name; a
  `/DecodeParms` that does not pair with its `/Filter` is answered only where a restatement
  re-encodes the stream anyway.
- **By target** — none; both parts bind the base standard alike.
- **From a configuration** — `[site."conformance/adheres-to-the-base-standard"]` with `remedy =
  "discard"`, which `as-shown` and `at-least-a-scan` carry; `state-every-loss` answers `try =
  ["append-statement", "discard"]`, whose first step lists the row on the appended page where this
  document's decision takes a loss, and no entry where it takes none (ADR 6973).

### `file-structure/no-external-stream-data`
ISO 19005-2 6.1.7.1, ISO 19005-4 6.1.6.1 · all six · **built** (ADR 1199) for the bytes a caller
can resolve, and **the tool route with them** (ADR 1209)

- **What was built.** The conversion embeds the bytes and removes the keys:
  `ArchivePlan::external_data` carries what the caller resolved, §7.3.8.2's Table 5 is the whole
  construction — the external file's bytes where the stream's own were, `/Filter` and
  `/DecodeParms` taken from the `F`-prefixed pair, `/Length` restated, the forbidden keys gone —
  and the decision is `Mechanical`. **A stream stating one of the filter keys and no `/F` needs
  nothing from outside**: Table 5 gives those keys meaning only through `/F`, so a conforming
  reader never consulted them and the removal alone answers the requirement.
- **Who resolves, and the rule.** The caller, for `doc/questions/A54`'s reason and RFC 0002
  section 9's: `apply` opens no path. A conversion names what it needs in
  `Conversion::external_data`, exactly as it names tool invocations in `Report::requested`, and
  `quorra-transform archive --resolve-external-data` reads a name that is a single path component
  beside the document itself and nothing else (ADR 1155's rule, restated at the command-line
  program). Every name refused is printed.
- **Mitigation, built** — **`preserve` with `tool = "resolve-external"`.** §7.11.5's URL
  is not a file name on any filesystem, and fetching one is a network operation this program does
  not have and `CLAUDE.md` principle 3 will not acquire. A declared tool puts the fetch in the
  operator's program, under their trust, bounded by `timeout` and `output-limit`, and the bytes
  land in the same plan entry the switch fills. **That is the shape the corpus needs**: the
  archive sweep counts, per target, how each such stream names its data, and when this was built
  not one witness named a plain file — three state `/FS /URL` and three state `/FS` as a *string*,
  which Table 43 makes no file system at all and leaves an `http:` locator to be read as a
  §7.11.2 string of several components. **What the build added is a request population and a
  config word, not a second mechanism** (ADR 1209): a `preserve` row naming the site and a tool
  makes the conversion return one `ToolRequest` per stream with the document's own file
  specification as its input, the caller's executor runs it, and what comes back lands in the same
  `ArchivePlan::external_data` the switch fills. The report names every fetch — the specification,
  the object, the resolved program and RFC 0007 section 4.4's digest — and the output's own
  `xmpMM:History` says the data came from outside the document, because the rewrite leaves those
  bytes indistinguishable from any other stream's.
- **And the site is enumerable again.** ADR 1199 left a wrinkle: `--remedy-sites` lists the sites a
  configuration has something to say about, and once this row became `Mechanical` it dropped off
  the listing although a URL-named stream still refused. A `Mechanical` answer conditional on what
  a caller supplies is still a site, and `archive::census` now says so (ADR 1209).
- **By target** — none in kind. Every target wants the same bytes in the same place.
- **From a configuration** — `remedy = "preserve"` with `tool = "resolve-external"`, and RFC 0007
  section 4.1's rule does real work here: the `/F` file specification is document-derived, so it
  goes to the tool **on stdin**, never in `args`. The operator must understand that they are handing
  a document's own string to a fetcher — the sharpest instance of RFC 0007 section 4.5's warning,
  and the place the documentation should say *you are choosing to run this program on untrusted
  input*. `on-failure = "stop"` is the only sane default: a half-resolved document is worse than a
  refused one.
- **Departure** — **C**, unchanged. A conforming-shaped file that still points off its own edge is
  exactly what the format exists to prevent. The mitigation is the answer here, not the departure.
- **The third key has two spellings and both are forbidden.** Both parts spell it `FDecodeParams`,
  which names nothing in ISO 32000 — Table 5's is `FDecodeParms` — and the requirement's own NOTE 1
  says the list is the keys that point at data external to the file. The rule forbids the
  *presence* of names rather than the reaching of data, which is why it lists `FFilter`, a key as
  inert without `/F` as the misspelling is without a meaning; so the key that actually carries an
  external file's decode parameters is the one the sentence is about, and
  `pdf_archive::table::EXTERNAL_DATA_KEYS` now holds both names. ADR 1199 section 2 is the
  argument. Nothing in the corpus states either spelling without also stating `/F`, so the added
  spelling moved no verdict.

### `file-structure/permissions-dictionary-keys`
### `file-structure/document-signature-states-no-digest`
ISO 19005-2 6.1.12 (both), ISO 19005-4 6.1.11 (the first) · all six / PDF/A-2 · **built in
session 986** (ADR 1007): the first `Mechanical`, the second an authorised loss

- **What was built, and what the entry below still proposes.** The report half of `preserve` is
  built and is the limits document's section 3.6 verbatim: every signature the source carries is
  named — where, who, when, what its `DocMDP` permitted, and what verifying it over the source
  found — before its value goes, under `--authorise signature-assertion`. A `preserve` row at the
  signature row takes that loss at every target (ADR 9134); its `record` writes the same sentences
  into one `xmpMM:History` entry (`history`) and onto a section of the statement page of its own,
  one entry per signature (`page`), wherever the removal is carried out. `attach-source = true`
  attaches the signed original whole at 4f and 4e (ADR 9166): the bytes every signature was made over,
  filed as `signed-original.pdf` with the media type `application/pdf` — §14.13.2's "valid MIME type"
  for a file this conversion read as a PDF, which Table 240 names — Table 43's `Source`, the
  document's own `/ModDate` and the catalog's `/AF`; each page entry names the file the signature can
  still be verified in, and a conversion whose attachment fails is refused by name rather than
  written with the original nowhere. The permissions row's `preserve` is built too (ADR 9167):
  `history` names each removed key in the output's `xmpMM:History`, `page` is refused because the
  removal takes no loss for the page to state, and `attach-source` files the source the same way
  (`original.pdf` where the signatures' row does not ask).
  **And the first row is not a signature row at all**, which this
  entry had lumped in with the second: a key outside Table 263 names a permission handler ISO 32000
  does not define, so no conforming processor could ever consult it and removing it is
  `Mechanical` — both corpus fail-cases for the row carry `/XX (value)` and no signature. The
  second row's keys are entries of the signature dictionary the rewrite removes, so it is answered
  by section 3.6's loss and not by a removal of its own.
- **Mitigation** — `discard` the keys, and `preserve` what they *meant*, which is the limits
  document's section 3.6 and `doc/rfc/0007` section 5's signature row: write the signer, the signing
  time and whether the signature verified **before** the conversion into the report, into
  `xmpMM:History`, and — where an operator asks — onto an appended page, which is the form a human
  reader can still read in twenty years. Under 4f the original signed file can be attached whole,
  which preserves the cryptography itself in the only way an archive can: as a separate object
  somebody can still verify.
- **By target** — the attach-the-original answer is 4f and 4e only (section 1.2's 4f preserve), and
  naming it at 2a, 2b, 2u or 4 is the configuration error naming both; since a configuration is read
  at all six targets before any document (RFC 0014 section 6), a profile meant for every target
  cannot state it, and the three shipped profiles do not. The signatures' page and history are
  available under all six; the permissions row's history under all six, its page under none.
- **From a configuration** — `remedy = "preserve"`, `record = ["report", "history", "page"]`,
  `attach-source = true` (4f/4e only; naming it under another target is RFC 0007 section 4.6's error
  naming both). The operator needs one sentence: the output carries no valid signature and cannot,
  whatever is configured.
- **Departure** — **B**, and weak. Keeping a `/DocMDP` digest reference leaves an inert key that
  asserts a certification no longer true, which is worse than removing it. Narrowable by key name if
  anybody wants it; nobody should.

### `file-structure/bound-names-are-valid-utf8`
ISO 19005-2 6.1.8, ISO 19005-4 6.1.7 · all six · today `the-fence`, **built for a font the
conversion embeds the program of**

- **Built** — a font name goes with the program the conversion embeds: a composite font's names
  where a route writes its descendant's program (ADR 2846), and a simple font's `/BaseFont` and
  descriptor `/FontName` as the PostScript name of the face embedded for it where the producer's
  name is no UTF-8 (ADR 3210); and a font only a named resource entry no content stream states
  reaches, whose entry ADR 3410's removal takes out with it, section 6.2.2's exemption leaving
  section 6.1.8 binding on it (TechNote 0010 A010; ADR 8437). A simple font that embeds no program is left
  to the substitution, which keeps the page's text.

- **Mitigation** — `discard`, as `name-renamed` (built, ADR 10628): each such name is written as the UTF-8 of its bytes
  read as Latin-1, the same at every place the file states it, never one another name has, and the old
  one stands whole in the report and the history. A name is the same as itself and different from the
  others, and both stay so. A press or a program that looks for the old spelling does not find it. A
  name that selects a glyph of an embedded program keeps its refusal.
- **By target** — none.
- **From a configuration** — nothing, and that is the right answer rather than a gap.
- **Departure** — **B**, and a good one. The rule is about names being interpretable, not about the
  page: a file whose one offence is a font resource name that is not valid UTF-8 renders identically
  in twenty years, because the name is resolved by byte equality through the resources dictionary
  (§7.8.3). Narrowable, and the narrowing is natural — `names = ["font"]` departs for resource names
  while leaving colourant and structure-type names enforced, and those two are where a bad name
  actually costs a reader something.

### `file-structure/inline-image-filters`
ISO 19005-2 6.1.10, ISO 19005-4 6.1.9 · all six · **built for `LZWDecode`** (`Mechanical`, ADR
8453), under every profile; `Crypt` and an unlisted name `the-fence`, and under a profile whose
answer here ends in `picture:page`, at every target but 2a, the page kept as its picture
(the loss `page-as-image`, A1176, ADR 3996, ADR 9870)

- **What was built.** §8.9.7 has the bytes after `ID` treated as a stream's data and lets an
  inline image name `FlateDecode`, so the LZW data is decoded and written as one `FlateDecode`
  inside its own `BI` … `EI`: only `/F`, `/DP`, a stated `/L` and the data change, every decoded
  byte the same, proved by reading the stream back. ADR 8453 closes the exception: an image read
  with a repair, LZW behind an image codec, `Crypt`, an unlisted name, or data that would hold `EI`
  between white-space stay refused.
- **Mitigation** — none for `Crypt`: decoding it needs a key §8.9.7 forbids an inline image.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — **splits by filter name, and that split is the interesting part.** An inline image
  filtered with `LZWDecode` is fully decodable by any conforming reader and will be in decades: the
  rule excludes LZW for reasons that were about licensing rather than legibility, so departing
  leaves an archive — **B**. An inline image naming `Crypt` is the encryption case — **C**. So the
  entry is one requirement with two departure kinds, separated by a *declarative* predicate:
  `filters = ["LZWDecode"]`. It is the cleanest example in the catalogue of `doc/rfc/0007` section
  4.7.2's narrowing doing real work.

### `file-structure/page-tree-node-count-is-an-integer`
ISO 19005-2 5.1, ISO 19005-4 5.1 · all six · **built** (`Mechanical`, ADR 2456)

- **What was built.** Section 5.1 binds the base standard, and ISO 32000-2 §7.7.3.2's Table 30
  (ISO 32000-1's Table 29 for part 2) makes `/Count` a required integer at every page tree node,
  defined as the number of descendant leaves; the NOTE in ISO 32000-2 puts its consistency on the
  writer. A node whose `/Count` is missing or no integer fails, named by its object, and the
  conversion writes there the number of leaves this reader walks beneath it — the value the cell
  defines — so the pages drawn are the pages the source drew. A node written inside
  its parent's `/Kids` is given a number first (ADR 9853). The count stays refused where it is reached
  by two routes with a different number of leaves beneath each, and past the walk's bounds.
- **By target** — none.
- **From a configuration** — nothing: the remedy loses nothing and asks nothing.
- **Departure** — not needed; departing would leave a node veraPDF reported it could not parse, so
  **C**.

### `file-structure/page-tree-node-count-counts-its-leaves`
ISO 19005-2 5.1, ISO 19005-4 5.1 · all six · **built** (`Mechanical`, ADR 2819)

- **What was built.** The same `/Count` cell defines the entry as the number of descendant leaves,
  and its NOTE makes the `/Kids` arrays what "definitively determines the number of descendant
  pages" and the consistency the writer's to ensure. A node whose integer `/Count` is another
  number than the leaves its `/Kids` reach fails, named by its object, and the conversion writes
  there the leaves — so where this reader trusted an under-counting integer and drew fewer pages,
  the archive holds every page the tree names. An over-count at the root is the loss
  `page-not-held`, decided from the source before anything is written (ADR 2596). The count stays
  refused where the node is reached by two routes
  with a different number of leaves beneath each, and past the walk's bounds. `optimize` and
  `redact`, which rewrite no node, refuse such a source by name.
- **By target** — none.
- **From a configuration** — nothing: the remedy loses nothing and asks nothing.
- **Departure** — not needed.

### `file-structure/page-tree-node-kids-is-an-array`
ISO 19005-2 5.1, ISO 19005-4 5.1 · all six · **built** under the loss `recovered-structure` (ADRs 2444,
2502, 7294)

- **Mitigation** — a node that states no `/Kids` array names no child, so the pages a reader draws
  from it — none, or the ones a scan of the file finds — are not the producer's tree. The verb
  declines such a source before it writes anything, and a profile taking `recovered-structure`
  (`[profile] recovered-structure`, a profile key rather than this site's) has it written as the
  structure this viewer recovered: the pages it drew under a root of its own, each the producer's.
  `as-shown`, `at-least-a-scan`, `no-data-loss` and `state-every-loss` take it; the census calls the
  row `declined`, and `--remedy-sites` names the key.
- **By target** — none.
- **From a configuration** — `[profile] recovered-structure = "discard"` or `"append-statement"`.
- **Departure** — not needed.

### `file-structure/page-tree-root-states-no-parent`
### `file-structure/page-tree-kids-name-dictionaries`
ISO 19005-2 5.1, ISO 19005-4 5.1, through ISO 32000-2 §7.7.3.2's Table 30 `/Parent` and `/Kids`
rows · all six · **built** as a statement (ADR 3905)

- **What was built.** The root loses the `/Parent` the row does not permit in it. Each `/Kids` entry
  that names no object is removed from its array: a direct value that is no dictionary, or a reference
  with no cross-reference location, which §7.3.10 makes the null object. The producer's tree is
  otherwise kept, with its nodes, inherited entries and `/Count`s, and a count that counted such an
  entry is restated from the leaves. The report counts the rewrite as `page-tree-restated`. No loss is
  asked for, because the pages beneath every node are the same.
- **By target** — none.
- **From a configuration** — nothing; it is a `Mechanical` answer.
- **Still refused, by name** — a node needing either restatement that is written inside the catalog,
  since it has no object of its own to restate at (no corpus document). An
  entry that the cross-reference information places, with no dictionary there, is not this row's to
  remove: it declines the source and falls under `page-not-held` (below). An entry naming no object
  beside a sibling that is neither a page nor a node declines the source for `recovered-structure`,
  because the restated array would still list a child the row does not allow.
- **Departure** — not needed.

### A document declined as a source: the loss `recovered-structure`
Not a requirement of ISO 19005: the verb's own refusal of a trailer, catalog or page tree node that states no page
tree (ISO 32000-2 §7.5.5's Table 15, §7.7.2's Table 29) · **built** (ADR 2502)

- **What was built.** The standard defines no recovery of a missing catalog or page tree (its Annex
  C.4 is advice on rebuilding a damaged cross-reference table), so the recovery is this reader's
  own choice, and a conversion that writes it says so. Where the loss is authorised the verb writes
  a catalog (the producer's dictionary where `/Root` resolves to one) and one `/Pages` node listing
  the pages this reader draws, each page carried as the source states it with `/Parent` restated
  and the §7.7.3.4 inheritable entries copied down from its old ancestors. The loss is named per
  document, in the report and in `xmpMM:History`.
- **By target** — none.
- **From a configuration** — `[profile] recovered-structure = "discard"`, a key of the profile and
  not of a site; `at-least-a-scan` and `as-shown` carry it. `= "append-statement"` takes it and lists
  the structure on the appended page — the count the source states, the pages held, those found by
  their own declaration, the catalog kept or written — and `state-every-loss` and `no-data-loss`
  carry that (A757, ADR 2669). Any other value leaves the refusal.
- **Still refused, by name** — an encrypted or signed source, one that states more pages than the reader reached unless `page-not-held` is taken (below), a page that is no indirect dictionary
  parsed whole, a source this reader draws no page of. `optimize` and `redact` keep the decline.
  A source whose page tree counts a page and which holds none is refused before any of this, under
  every profile, with the sentence the checker's row `file-structure/page-tree-holds-a-page-it-counts`
  fails it with (A775, ADR 2670).
- **Departure** — not needed.

### A page the tree counts and the file does not hold: the loss `page-not-held`
Not a requirement of ISO 19005: the rebuild's own refusal of a page tree root whose `/Count` (ISO
32000-2 §7.7.3.2 Table 30), or a linearization parameter dictionary's `/N` (Annex F.3.3), states more
pages than the rebuilt file holds · **built** (ADR 2596, A727)

- **What was built.** A `/Kids` entry that names no object — a direct value that is no dictionary, or
  a reference with no cross-reference location — is §7.3.10's null; it is no page. It is restated out
  of the producer's tree with no loss (ADR 3905), and in a source declined for another reason it is
  subtracted from the count before the comparison. An entry the
  cross-reference information places, with no dictionary there, is a page not held: where the loss
  is taken the pages carried are written, and the count stated and the count carried are named in
  the report, the JSON and `xmpMM:History`. Nothing is drawn for the page that is not there.
- **By target** — none.
- **From a configuration** — `[profile] page-not-held = "discard"` takes the loss; `= "append-statement"`
  takes it and lists it on the appended page with both counts and the clause stating the count.
  `at-least-a-scan` and `as-shown` carry `discard` (ADR 9849); `state-every-loss` and
  `no-data-loss` carry `append-statement` beside `recovered-structure = "append-statement"` (A757,
  ADR 2669).
- **Still refused, by name** — every profile not taking the loss, with "authorise page-not-held".
- **Departure** — not needed.

### A document nothing else brings to its target: the loss `document-as-images`
Not a requirement of ISO 19005: the last answer to every one of them · **built** (ADR 11577)

- **When** — the conversion made no file: the structure could not be rebuilt, the output did not open or
  did not conform, a budget or the count of objects ran out, or a requirement had no answer left.
- **What was built.** A new file with one page for each page the window shows, upright and as large as it
  shows there, holding the picture of the page with its annotations and the text under it in rendering
  mode 3 (ISO 32000-2 §9.3.6). The document information, the metadata packet and the language are
  carried; where a file with them does not stand it is written with the information alone, and then with
  none. The new file is converted as any source is, so the target is met by the same rows and checked again.
- **The ways through it** (ADR 11590) — bookmarks, page labels and links are written anew for the new pages:
  a destination as its page and its place in the new page's space, a web address, a place in another file and
  a page turn as they were. A link or a bookmark that led to anything else, or to a page the file does not
  hold, is left out and counted; a bookmark that leads nowhere and heads others is kept as their heading.
- **The attached files** (ADR 11614) — every file the document reaches is filed in the new file, and the rows for
  attached files then answer each as they do in any document: kept, set on appended pages, or removed and
  named. One no filter decodes, an encrypted payload, and the other files of a set are left out, each named.
- **Lost** — tags, layers, form fields and scripts. The
  report, the JSON (`document_as_pictures`) and `xmpMM:History` say so, with what stopped every other answer.
- **By target** — 2b, 2u, 4, 4e, and 4f where the document holds a file, which ISO 19005-4 Annex A.2 asks.
  Not 2a, whose tags a picture has not.
- **From a configuration** — `[profile] document-as-images = "discard"`, which `at-least-a-scan` carries, or
  `= "append-statement"`, which lists it on the appended page. No other shipped profile takes it.
- **Still refused, by name** — a row a profile answers `stop`; a conversion that would lose a signature the
  profile keeps; a file whose tools' answers are awaited; a document no page of which can be drawn; a form that states
  `/NeedsRendering true`, whose pages in the file are not the ones it shows.
- **Departure** — not needed.

---

## 3. Implementation limits — ten requirements with one argument and one exception

ISO 19005-2 6.1.13 states ten hard limits; ISO 19005-4 states none at all, its 6.1 running to
6.1.12. So all ten bind PDF/A-2b, 2u and 2a and none binds a part 4 target, and everything below is
the same four answers with one requirement breaking the pattern.

**The shared mitigation is `stop`, and the reason is uniform**: every way of meeting one of these
limits is an edit to what the document says — re-nesting `q`/`Q`, re-encoding a colour space,
renaming an object, dropping objects until the count falls. The page boundary is the exception: the
limit counts units and `/UserUnit` sizes them, so a page is restated in larger units without moving
a mark (ADR 2888), and a media box with a side of no length, which no unit counts, is written as
the box this viewer draws the page on (ADR 3142).
`doc/pdf-a-conversion-limits.md` sections 2.5 and 9.2 already say this and rank it as the one class
PDF/A-2 cannot take at all.

**The shared target answer is the strongest in the catalogue**: part 4 accepts the document
unchanged. A large-format drawing, a deeply nested content stream and a forty-ink `DeviceN` space
are all PDF/A-4 documents. For an operator who may choose, there is nothing to configure; for one
whose target is fixed, the limits document's section 9 table is the honest reading and the answer is
that the document does not fit the mandate.

**The shared departure is kind A, confirmed and unusually strong.** This is not a sibling clause
renumbered: ISO removed the subclause. The committee has judged that a conforming file need not obey
these, which is exactly the ground RFC 0007 section 4.7.5 describes. One caution belongs in the
report and not in the configuration: the limits existed because readers of the era allocated fixed
buffers, so a departed PDF/A-2 file may fail in an old reader in a way a departed PDF/A-4 file will
not — the departure is safe against the *standard* and not against every program.

A predicate narrows it naturally and declaratively, one key per limit: `limits =
["page-boundary-sizes", "graphics-state-nesting"]`. An operator with one wide-format drawing per
thousand documents can depart for the page size alone and keep the other nine enforced.

All ten are stated at ISO 19005-2 6.1.13. What each adds beyond the shared answer:

- `implementation-limits/integer-values` — **three things** (built, ADR 10628): the real of the same
  value where a real may stand and flags as the integer of the same 32 bits, both losing nothing; and
  the nearest integer, `number-clamped`, which the report names with the value it had.
- `implementation-limits/real-values` — the nearest real the part admits, 0 for one nearer to zero,
  as `number-clamped` (built, ADR 10628).
- `implementation-limits/string-lengths` — **four things** (ADR 10628): a text stream where ISO 32000
  admits one, a text field's value or an annotation's rich text, losing nothing; the string cut at a
  whole character with the whole kept in a stream beside it, `string-moved`; the plain cut,
  `string-cut`, which no shipped profile takes; and, not built, the text attached as a file, which
  needs 4f, where the limit does not exist.
- `implementation-limits/name-lengths` — another name within the bound at every place the file states
  it, `name-renamed`, and the plain cut, `name-cut`, which no shipped profile takes (built, ADR 10628).
- `implementation-limits/indirect-object-count` — **a real remedy, below**.
- `implementation-limits/devicen-colourants` — the page as its picture (built). The marks painted in the
  space's alternate colours are **not built**: a screen would show the same and a press would lose its
  inks (ADR 10631).
- `implementation-limits/page-boundary-sizes` — **not nothing, and this entry said so for a long
  time.** Rescaling a page moves every mark on it and tiling one into several pages composes pages
  nobody produced, both of which are true of the **media box** and of nothing else. §7.7.3.3's
  Table 31 makes the other four boxes *optional*, and §14.11.2.1 gives each a default that is
  another box in the same file — the crop box's is the media box, the bleed, trim and art boxes'
  is the crop box — so removing an over-sized or under-sized optional entry is the page saying
  itself the way Table 31 admits rather than an edit to what it says, and no mark moves. It is
  **mechanical** where §14.11.2.1's own sentence has already collapsed the difference: a box whose
  bounds extend outside the media box is treated by every processor "as its intersection with the
  media box", so where that intersection is what the default gives, removing the entry changes
  nothing a reader computes. It is a **`discard` with a stated cost** where the two differ — a box
  under 3 units, or an over-sized one a narrower crop box stands behind — because a reader would
  then show, clip or trim a different region. The crop box is not removed where it narrows the page: it
  is written on the failing page as the window has it, its intersection with the media box, at no cost,
  and one under 3 units as the least box around it, at `page-boundary` (ADR 9852). Where the failing
  box is the media box, *nothing* stands. ADR 1200 section 1 has the predicate; **built in ADR 1210**, as
  `crates/pdf-archive-convert/src/boundaries.rs`, with `--authorise page-boundary` for the
  second case. Two refusals the build added are the predicate's honest edges: an entry §7.7.3.4
  puts in force from an *ancestor* governs every page beneath it, so a removal that moves what a
  reader computes for a page whose own boundaries met the limit is refused rather than paid for by
  a page that asked for nothing; and the after-picture is taken by putting the page through
  `pdf_model::Page` again without the entry, so the clause has one reader here rather than two.
- `implementation-limits/character-identifiers` — the font written from the outlines the window draws,
  its identifiers counted from the first, `program-redrawn` (built), and the page as its picture. The
  `CMap` without the ranges past the bound, where no page shows a code of them, is **not built**
  (ADR 10631).
- `implementation-limits/graphics-state-nesting` — the part past the bound painted from form XObjects,
  losing nothing, under every profile, a pattern in it placed and begun as the page had it (built, ADR 10629). Where that part does not stand by itself, under `at-least-a-scan` at 2b the page is photographed (A1176, ADR 3996).
- `implementation-limits/values-written-in-content-streams` — an integer where a real may stand is
  written as the real of its value, losing nothing (ADR 3533); a long shown string is written as several,
  losing nothing, a name follows its new spelling and a number is the nearest one (ADR 10628); what is left, under `at-least-a-scan` at 2b its page is photographed (A1176, ADR 7293).

### The exception: `implementation-limits/indirect-object-count`

**Built in session 957**: the row is in `WRITER_EMITS`, because the serializer answers it.

- **Mitigation** — `discard` **of nothing anybody can see**, which makes it mechanical rather than a
  loss. RFC 0002 RFC 0002 section 10's serializer writes the objects the document reaches; an object
  no reference reaches is not carried. A file over 8 388 607 objects **because it accumulated
  orphans across incremental updates** — a twenty-year-old form revised two hundred times is the
  standing shape — therefore converts with nothing lost, and nobody had written that down.
- **By target** — it only matters at PDF/A-2, since part 4 states no limit. But it is worth doing at
  every target anyway, because it is what the serializer does regardless.
- **From a configuration** — nothing to configure, and that is right: this is section 0.2's *owed,
  not optional*. An operator should never be asked to authorise the removal of objects nothing
  reaches.
- **Departure** — kind A as above, and rarely needed once the orphans are gone.

---

## 4. Graphics

### 4.1 Output intents — eight requirements about the file's own colour destination

ISO 19005-2 6.2.3 and ISO 19005-4 6.2.3. The converter's present answer is section 4.1 of the limits
document of the limits document: append a PDF/A output intent to whatever array it found. That is
right where the array was silent and wrong where it was not, and these eight are the *was not*
cases.

#### `graphics/pdfa-output-intent-states-a-destination-profile`
#### `graphics/one-destination-profile-per-output-intents-array`
#### `graphics/page-output-intents-have-the-same-shape`
all six · 4f/4e-and-4 for the third · the second **built in session 966**, the first **built
where the entry is `Custom` and states no profile** (ADR 2035), the third **built where a page's
entries carry one profile** (ADR 5573) · **corrected in session 966**

- **What the first row builds** — a statement. Table 401 makes `Custom` the identifier of a
  condition that is no recognised standard, the profile then defining it, so an entry stating
  `Custom` and no profile defines nothing and this reader drew the page as though no intent were
  stated. That entry is the converter's own construction short of its profile, so it is given the
  profile that construction names — the one another entry names, or the one a file stating no
  intent is given — with its `Info` kept and no second entry appended. Refused by name: an entry
  naming something other than a stream, an identifier other than `Custom`, a page-level array.

- **The three were one refusal sentence and they are three different waits.** That is this
  entry's first correction, and it was invisible while the block read as one mitigation: the
  middle row's answer turns on a question the file itself settles — *are the two entries' profiles
  the same bytes?* — and the other two turn on questions only an operator can. So the middle row
  is built and the sentences the other two now carry are their own.
- **Mitigation** — `preserve`, and it is nearly mechanical: point every entry that states a
  destination profile at **one** profile object, drop a PDF/A entry that names none, and treat a
  page's own array by the same rule. Where two entries name **different** profiles, one has to win
  and the other's identity is lost — that is the only `discard` in the group, and it is small: an
  output intent names the destination a document was prepared for, so the losing entry's *statement*
  can be written into `xmpMM:History` and the report while its object goes.
- **By target** — the page-level array is a part 4 construct, so that requirement binds 4, 4f and 4e
  only. Otherwise no difference in kind.
- **From a configuration** — `remedy = "preserve"` with `winner = "document" | "first" |
  "supplied"`, where `supplied` means the profile `--output-intent-profile` names. The operator
  needs one fact: which press or display the archive's colour is referred to, and they already had
  to know it to choose a profile at all.
- **Departure** — **B**, and thin. Several entries naming several profiles leaves a file whose
  colour destination is ambiguous, which is not a rendering failure but is a legibility one.
  Narrowable by `allow-multiple = true`, and it should not be the answer when `preserve` costs so
  little.
- **What session 966 built, and where it stops.** The clause's own note says where several entries
  arise — a file conforming to ISO 19005 and to PDF/X or PDF/E at once — and such a file carries
  the *same* profile twice as often as not. So the converter decodes both, and where every entry's
  profile is the same bytes under the same stream dictionary it points them all at one object:
  every entry still refers its colours to the profile it already referred them to, the object that
  goes was a copy, and nothing was decided. Where the bytes differ the entries name two
  destinations, the clause admits one, and the loser's statement is discarded — that is the
  `discard` this entry always said it was, it needs the `winner` a configuration supplies, and it
  keeps its refusal with a sentence naming the half that is done. An entry whose
  `DestOutputProfile` is not an indirect reference is refused too: §7.3.8.1 makes every stream an
  indirect object — ISO 32000-1:2008, 7.3.8.1 states the same sentence, so it binds a part 2
  target as well — so that value is not the profile stream the clause requires and there is
  nothing for the others to share.
- **What ADR 5573 built, at a page.** A page's own array is held to the same three rules, and the
  one-object rule is answered there by the same proof, one array at a time: entries whose profiles
  are the same bytes name the first, a dictionary written directly in the page's array is corrected
  in the array. The pages are not brought to each other's profile or the document's, since the
  clause asks that of no two arrays. Still refused, each by its own sentence: profiles that differ,
  a page's PDF/A entry with no profile stream, and one intent object two arrays list whose proofs
  would point it at two copies.
- **What ADR 10510 built, at a page's profile.** One whose header misstates it is restated and
  nothing is lost. One no header makes valid — short of a tag its edition requires, or of a class or
  colour space the clause does not admit — is left to whatever else names it, and the intent names
  another of its colour family, the operator's or a shipped one (ADR 10694). Where the producer's
  drew a colour and an `ICCBased` space admits it, it becomes the default colour space of the pages
  it drew and nothing is lost (ADR 10695); otherwise the loss is `destination-profile-replaced`, asked
  of those pages. A valid profile is asked of a PDF/A entry and of each of several entries, as the
  clause has it.

#### `graphics/destination-profile-class-and-colour-space`
#### `graphics/destination-profile-carries-the-tags-its-class-requires`
#### `graphics/destination-profile-states-a-correct-profile-id`
all six · the first **built** where this reader does not draw through the profile (ADR 2007), the
other two **built** where the profile's header alone fails them (ADR 2021)

- **What is built** — a statement, not the `discard` below. ISO 32000-2 §14.11.5 leaves a
  processor free to disregard an output intent, and this reader disregards one whose profile it
  cannot parse, so the page was drawn as though no intent were stated. Where every catalog entry
  names that one object and its stream states `/N 3`, the profile a file stating no intent is
  given (shipped sRGB, or `--output-intent-profile` where it is RGB) is written at that object; the
  entry's own identification is kept and the report names the profile. A profile this reader does
  draw through is the next bullet's; an unreadable profile's `/N` other than 3, two objects, an inline profile and a page-level array are
  each refused by name. Isartor `6-2-2-t02-fail-a` and veraPDF `6-2-2-t03-fail-b`,
  `6-2-3-t01-fail-b` and `6-2-3-t03-fail-b` convert to 2b, pages identical, veraPDF compliant.
- **What is built where this reader draws through the profile** (ADR 9816, `doc/questions/A2659`): the
  profile becomes the page's `DefaultGray`, `DefaultRGB` or `DefaultCMYK` wherever an `ICCBased` space
  may name it, the intent takes the supplied or shipped one, and no colour moves; `preserve` names that
  choice, and every profile takes it. A profile no such space may name is replaced alone at the loss
  `destination-profile-replaced` (`discard`, which `as-shown` and `at-least-a-scan` carry;
  `state-every-loss` answers `try = ["append-statement", "discard"]`), and 4f and 4e file it where the
  document states the date such a file needs. A `DefaultCMYK` takes overprint mode 1 with it at the loss
  `overprint-mode`, as every other one does; where that loss is not granted the profile is replaced alone. On `6-2-3-t03-fail-a`, whose Adobe RGB profile is of class `scnr`, the shipped sRGB in its
  place alone moves the page's one colour 48 levels in red, and the default colour space moves nothing.
- **What is built for the other two** — a statement as well (ADR 2021). Where the header names
  ICC.2:2023 and every tag ICC.1:1998-09 defines carries the type that edition gives it, with
  the tags its class requires, the version is restated 2.2.0 and the reserved bytes 84 to 99
  cleared; where only the `Profile ID` is stale, the digest of the profile is written. No tag
  moves and this reader draws through the same transform. A tag missing under the header's own
  edition is refused by name, and so is a version 5 profile in later types or with CIELAB tables.
  veraPDF `6-2-3-t01-fail-d` (its `PDF_A-2b` and `PDF_A-4` copies) converts to 2b and to 4, pages
  byte-identical at 72 dpi, veraPDF compliant.

- **Mitigation** — `discard` **plus** `preserve`, and the pairing is the answer. The profile the
  document carries is not one ISO 19005 admits, and this converter cannot repair an ICC profile
  without becoming its author. So: replace it with a profile the operator supplies or with shipped
  sRGB (`--output-intent-profile`, the limits document's sections 4.1 and 10.1), **and keep the
  rejected profile** — attached as a file under 4f or 4e (section 1.2), named in the report and in
  `xmpMM:History` under all six. The document's colour destination is then still recoverable by a
  human even where it is no longer asserted by the file.
- **By target** — differs **in availability, not in kind**: the replacement is the same everywhere,
  and only 4f and 4e can keep the original inside the archive.
- **From a configuration** — `remedy = "discard"`, `replacement = "supplied" | "srgb"`,
  `keep-rejected = "attach" | "report"`. What an operator must understand is stated in the limits
  document's section 10.1 and is the whole cost: every device colour in the file is now referred to
  a different destination, so a print-origin archive should supply its own profile rather than take
  sRGB.
- **Departure** — **C** for the class and colour-space rule and for the missing-tags rule, because
  an output intent whose profile is a link or an abstract profile, or which lacks the tags its class
  needs, does not tell a reader what the file's colours mean, which is the one thing the output
  intent exists for. **B** for the wrong or missing profile identifier: the digest is a bookkeeping
  field and a file with a stale one still renders exactly as intended. Predicate: `fields =
  ["profile-id"]`, declarative, and worth having — a stale identifier is common, harmless, and today
  refuses documents whose colour is entirely well specified.

#### `graphics/no-destination-profile-reference-in-a-pdfx-output-intent`
#### `graphics/no-destination-profile-reference`
PDF/A-2 / part 4 targets · today **built** where the intent embeds its profile (ADR 2083),
`not-built-yet` where the reference is its only one

- **Mitigation** — two cases, and only one of them is a loss. Where the same intent **also** embeds
  a `DestOutputProfile`, removing the reference is mechanical and loses nothing — *owed, not
  optional*. Where it does not, the profile is on somebody else's disk and this is the external-data
  case: the mitigation is section 2's `preserve` through a declared resolver tool, exactly as for
  `file-structure/no-external-stream-data`, and failing that the operator supplies a profile.
- **Built** (ADR 2083) for the first case, as a `Stated` decision under both rows: ISO 32000-2
  §14.11.5 makes an output intent's data informational and Table 401 asks nothing of a processor
  about the reference, the embedded profile stays, and this reader reads no reference, so no page
  moves; what goes is the producer's note of where further copies could be found. Refused by name:
  the reference that is the intent's only profile, a reference whose `URLs` lists an embedded file
  specification (removing it would orphan the file), and an intent written as a direct dictionary.
  `6-2-3-t04-fail-a` converts to 4 and 4e, veraPDF-compliant, its page byte-identical.
- **By target** — no difference in kind; part 2 states the rule for a PDF/X intent and part 4 for
  every intent, which is a scope difference rather than a different answer.
- **From a configuration** — `remedy = "preserve"`, `tool = "resolve-external"`, `on-failure =
  "stop"`, or `replacement = "supplied"`. The operator must know that a fetched profile is trusted
  on their say-so and gets a digest in the report.
- **Departure** — **C**, with the external-data reasoning: a reference is a dependency on something
  outside the archive.

### 4.2 Colour spaces, colourants and overprint

#### `graphics/device-rgb-needs-a-default-or-an-rgb-output-intent` (PDF/A-2)
#### `graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent` (part 4)
ISO 19005-2 6.2.4.3, ISO 19005-4 6.2.4.3 · all six · today **built**: the output intent, or a
`/DefaultRGB` beside a profile of another family

- **Mitigation** — both parts license `DeviceRGB` by an RGB destination profile or by a device
  independent `DefaultRGB`. Where the file's own intent, or the shipped profile chosen for its
  `DeviceCMYK`, is a CMYK one, section 6.2.3's one profile per file closes the first, and the
  converter writes the second: an `ICCBased` space over the shipped sRGB profile in every resource
  dictionary explicitly associated with a content stream, never over the producer's own entry.
  sRGB is section 4.1's convention and what this reader drew `DeviceRGB` as beside a CMYK intent,
  to within one level of 255 (ADR 2114). The six rows that send a space to 6.2.4.3 — a group's `CS`
  (ISO 19005-2 6.2.10, ISO 19005-4 6.2.9), an `Indexed` or `Pattern` base, a `Separation` or
  `DeviceN` alternate — take the same entry where the survey finds the space drawn in `DeviceRGB`:
  ISO 32000-2 §11.6.6's Table 145 remaps a group's device space through the current resources'
  defaults.
- **Part 4 page overrides** (ADR 2230) — the same writer can also run beside the
  actually prepared, byte-identical shipped sRGB profile when a non-RGB page intent
  overrides it. Admission proves every affected resource context: literal device-colour
  paths and Forms only, no Form groups, with absent or neutral kTRC Gray page groups
  and no A2B tables. Existing defaults must be the exact shipped profile. Unsupported,
  incomplete or over-budget graphs retain refusal. The named veraPDF
  `6-2-4-3-t04-fail-n` has no catalog intent, a CMYK page intent and a Gray group;
  its complete output raster is identical. Producer/supplied RGB profiles and general
  independent colour targets are not admitted by this proof.
- **The mirror, `supply`** — `DeviceCMYK` beside an RGB profile, under part 4 and for a group
  under part 2: a `DeviceN` default cannot be a blending space (Table 145), and an ICC
  `DefaultCMYK` over the shipped press profile would state a press this reader does not draw
  `DeviceCMYK` through. So a press is the operator's to name: a CMYK profile supplied with
  `--output-intent-profile` becomes the intent where the file states none, and an `ICCBased`
  `/DefaultCMYK` beside a file's own intent of another family — the same rows, the group, base
  and alternate rows included, reported and recorded in `xmpMM:History` as the operator's
  statement (ADR 2130, `crates/pdf-archive-convert/src/supplied_cmyk.rs`). With nothing
  supplied, either part takes one of the two routes below (ADR 4065).
- **The assumed press, the loss `press-assumed`** (A694 item 2, ADR 2518) — at part 4, with
  nothing supplied and the loss authorised, the CMYK profile this program ships (GRACoL 2006) is
  written as that `/DefaultCMYK`, named in the report and in `xmpMM:History`; an operator's profile
  outranks it and costs nothing. No shipped profile takes it (ADR 9846): it is the press's
  mitigation, for a profile somebody writes for printing (`doc/profiles/README.md`). Part 2
  takes it as part 4 does (ADR 4065).
- **The assumed inks** (A694 item 2 (b), A780, ADRs 2700, 2747 and 4065) — at either part, with nothing
  supplied and `press-assumed` not authorised (every shipped profile, ADR 9846), the profile of this reader's own assumed inks
  (`data/icc/quorra-assumed-inks.icc`) is written as that `/DefaultCMYK`: a statement and no loss,
  because §8.6.5.6 hands the values to a profile whose `A2B` samples the inks the window drew them
  through, within one level of 255 on a fill. A configured press does not replace it. Where a
  `DeviceCMYK` mark overprints under mode 1, which the default would make an `ICCBased` mark the
  mode is forbidden for (section 6.2.4.2), both routes write the governing states `/OPM 0` under a
  profile that accepts ADR 1978's `overprint-mode` (both shipped ones), the loss named in the
  report and the file's history, and keep ADR 2518's refusal elsewhere and where the mark is
  blended in four components (ADR 2750) — except under a profile granting `page-as-image`
  (`at-least-a-scan`), which photographs that page as drawn and writes the default for the rest
  (ADR 3358 at part 4, ADR 6821 at 2b).
- **Unauthorised or refused** (ADRs 6741 and 6774) — where every state setting mode 1 could be
  written 0 but nothing authorised `overprint-mode`, the part 4 row is decided as that loss
  unauthorised, beside `press-assumed` where the press is assumed, and the report names
  `--authorise overprint-mode`; a page that would be photographed keeps the refusal naming the loss.
  Where no rewrite reaches a state (the walk stopped short, the state sits inside a resource
  dictionary, or the mark is blended in four components), the refusal says the rewrite is not
  possible.
- **The formula, the loss `cmyk-by-formula`** (ADR 4065) — part 2's other licence, the `DeviceN`
  `/DefaultCMYK` whose tint transform is ISO 32000-2 10.4.2.5's conversion, is written only where
  neither route above can be (a mark overprinting under mode 1 whose mode may not be written 0):
  ISO 32000-2 8.6.5.6 has the default used for every `DeviceCMYK` mark, which then draws through
  that formula, up to 115 levels of 255 from the inks the window drew it through. A loss by name,
  which `state-every-loss` takes and states on its appended page and every other shipped profile
  refuses. **Where a mark it answers is painted under mode 1 it is `overprint-mode` too** (ADR
  6798): the mark is then painted in the `DeviceN` space, and 8.6.7 applies non-zero overprint
  mode only where the current space is `DeviceCMYK`, so the decision names both flags. Inside a
  group blending in four components, where this reader composites by the mode (11.7.4.3), and past
  a walk a bound stopped, it is refused rather than written.
- **The neutral grey, `/DefaultGray`** (ADR 4066) — beside a CMYK intent this conversion adds,
  section 6.2.4.3 of both parts has `DeviceGray` drawn as the press's black ink alone; where the
  file paints grey, an `ICCBased` `/DefaultGray` over `data/icc/quorra-srgb-grey.icc` (sRGB's tone
  curve) states the grey the window drew, a statement and no loss. It is withheld from a file that
  composites grey in four components (a soft mask built of grey), where the black ink is what the
  source drew too, and from one whose content the survey could not walk to its end. There the
  greys drawn outside such a group move to the ink, which is the loss `grey-as-the-press-black`
  (ADR 4146): `at-least-a-scan` takes it, because nothing built keeps the colour there and the other
  answer is no archive (ADR 9846); `state-every-loss` states it on the appended page, and every other
  shipped profile refuses.
- **The operator's press, named once** (A784, ADRs 2704, 2705 and 9846) — `[profile] press =
  "<file.icc>"` in an operator's configuration, a relative path taken from that file's directory,
  takes the loss `press-assumed` and stands in for GRACoL wherever that is written: the intent ADR
  2701 writes and the `/DefaultCMYK` above. A configuration naming a press and answering that loss's
  row `stop` says two things at once and is refused. It must be an output
  (`prtr`) profile over CMYK of an edition the target admits; the report and `xmpMM:History` name
  it as the operator's with its own `cprt`. `--output-intent-profile` outranks it. A shipped
  profile names none: a European company bases its file on any of them and names the FOGRA
  profile it downloaded from ECI, which this program cannot ship (`data/icc/PROVENANCE.md`).

#### `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires` (PDF/A-2)
ISO 19005-2 6.2.4.2 · today **built**: `supply` for a missing text tag, `Stated` for an unreadable
profile

- **Mitigation** — decided by whether this reader draws through the profile (ADRs 1979, 1990). One
  it draws through that lacks only `desc` or `cprt` is given the operator's text, written as the
  ICC edition's own text type, every byte of the colour data kept: no transform reads either tag,
  so no colour moves. One it does not draw through is written as its Table 65 alternate, which is
  what the page showed; where that is a device space the conversion adds the output intent ISO
  19005-2 6.2.4.3 needs for it. One it draws through that lacks a transform tag is refused, and so is
  a file holding both kinds, an unreadable profile that is a `Default` space, and one stating no
  space to fall back on.
- **From a configuration** — `remedy = "supply"` with `description = "…"` and `copyright = "…"`,
  each 7-bit ASCII. The operator needs one sentence: *the archive states this text as the profile's
  description or copyright, on our authority*. The alternate route needs no configuration.
- **Witnesses** — `issue14814.pdf` (no `cprt`) converts to 2b under `as-shown`, pages identical, and
  veraPDF passes it; `435321.pdf` (two unreadable profiles) is answered here and refused elsewhere.
- **A stream that is no profile at all is short of everything** (ADR 2295): both held editions put
  the profile file signature at bytes 36 to 39, so a stream without it is reported as lacking that,
  and it takes the alternate route, since this reader draws nothing through it.
  `me450f12project10_report.pdf`'s two Lab profiles begin 24 bytes late; its 2b output was passed
  here and failed veraPDF's 6.2.4.2, and now writes their `/DeviceRGB` alternate, pages 156 and 157
  identical, and veraPDF passes it.

#### `graphics/icc-profiles-claim-a-permitted-edition` (PDF/A-2)
#### `graphics/icc-profiles-carry-the-tags-their-version-requires` (part 4)
#### `graphics/icc-profiles-conform-to-the-base-standard` (part 4)
ISO 19005-2 6.2.4.2, ISO 19005-4 6.2.4.2 · the part 4 tag row **built** as the part 2 one is
(ADR 2006: the edition its header names, the same three answers — the operator's text, the
Table 65 alternate, a refusal); the base-standard row's `N` sentence **built** as a statement (ADR
2099: a missing or wrong `N` states the count the profile's header gives, which this reader draws
with; a profile it does not draw through, or of a class or colour space §8.6.5.5 does not admit,
refused); the permitted-edition row **built where this reader does not draw through the profile**
(ADR 3914: a header claiming version 5 or more is iccMAX, and the Table 65 alternate is written as
the tag row's is), and refused by name where it does

- **Mitigation** — **`preserve`, on a route the limits document treats as a loss and the base
  standard actually states.** An `ICCBased` space carries an `/Alternate`, and Table 65 says of it:
  *an alternate colour space that shall be used in case the one specified in the stream data is not
  supported*, adding that where the entry is omitted the space used *shall be* `DeviceGray`,
  `DeviceRGB` or `DeviceCMYK` according to `N`. A converter that rejects the profile is precisely a
  processor that does not support it, so falling back to the alternate is an interpretation the
  standard defines rather than a choice this program made — `doc/adr/0948`'s `Stated` class. Two
  honest costs: the colour becomes device-dependent where it had been managed, and under a part 4
  target `DeviceCMYK` then needs 6.2.4.3's condition met. Keep the rejected profile by section 1.2's
  4f preserve where the target allows.
- **By target** — differs in kind between the two parts. Part 2 names a closed list of ICC editions,
  so a *newer* profile fails it and the document is a PDF/A-4 document unchanged (part 4 asks only
  that the profile match the edition its own header names). That makes **retargeting the first
  answer** and the fallback the second.
- **From a configuration** — `remedy = "preserve"`, `via = "alternate"`, `keep-rejected = "attach"`.
  The operator needs one sentence and it is checkable: *colours drawn through this space stop being
  managed and become device values*. For anybody archiving photographic or brand colour that is a
  real decision; for a logo in flat black it is nothing.
- **Departure** — **B**. A file carrying an ICC profile of an edition the part does not list still
  renders correctly wherever that edition is understood, and ICC editions are published standards
  rather than private formats. Narrowable declaratively by edition: `icc-versions = ["4.4"]`.
- **What ADR 3914 built for the permitted-edition row, and where it stops.** The row fails a
  profile whose header's major version is 5 or more, which names ICC.2's iccMAX. Where this reader
  does not draw through that profile, the page showed the Table 65 alternate, so the alternate is
  written where the array was — the same `profile-alternate-written` statement and the same
  output intent condition as the tag row, prepared once over both rows' profiles. Where it does
  draw through it, the requirement is refused by name: the alternate would move the colour, and
  the version is the one claim left. ADR 2021 already restates a version 5 header on a
  *destination* profile written in ICC.1:1998-09's types as 2.2.0; the same restatement for an
  `ICCBased` space's profile is the next step, and needs the decision to route one row to two
  rewrites, as `CONDITIONAL` does elsewhere.

#### `graphics/no-icc-space-duplicating-the-output-intent-profile`
#### `graphics/separation-alternate-space-does-not-duplicate-a-current-profile`
ISO 19005-4 6.2.4.2 and 6.2.4.4 · PDF/A-4, 4f, 4e · **built** as a statement (ADR 2098, which
reverses ADRs 0965 and 0982 on this pair)

- **Mitigation** — **name `DeviceCMYK` where the array named the duplicated profile, a `Stated`
  rewrite with conditions.** The profile is the one already in force, so the colour is the same
  colour wherever the device space is read through it: ISO 19005-4 6.2.4.3 renders `DeviceCMYK`
  through the current output intent's profile, and §11.7.2 composites a device-space object in a
  four-component CIE-based group as that group's space. What `DeviceCMYK` keeps beyond its colour
  is overprinting (§11.7.2's next sentence), and §8.6.7's mode acts only with overprinting on — so
  a file that turns it on anywhere is refused, and so is a use of the profile under another
  intent's or blending space's profile, a use beside a group space the survey records no profile
  for, a `DefaultCMYK` naming the profile and an array object a group's `CS` shares. Every array
  naming the profile is rewritten, a group's `CS` excepted; the uses are the validator's own
  survey selections (`pdf_archive::cmyk_profile_uses`), so the population is not a second walk.
- **Witnesses** — veraPDF's `6-2-4-2-t03-fail-a` to `-f` and `6-2-4-4-t01-fail-i`, `-j` convert
  to 4 and pass veraPDF, each page byte-identical at 72 and 720 dpi.
- **By target** — part 2 states neither rule, so a PDF/A-2 target never asks (kind A, confirmed).
- **From a configuration** — nothing: a statement asks nothing of the operator.
- **Departure** — **A**, and pointless: the remedy loses nothing.

#### `graphics/spot-colourants-appear-in-the-colorants-dictionary`
ISO 19005-2 6.2.4.4, ISO 19005-4 6.2.4.4 · all six · **partly built in session 966**, the rest
`not-built-yet` · **corrected in session 962 and again in session 966**

- **Mitigation** — synthesise each missing entry from the space's own alternate space and tint
  transform, which is the limits document's section 4.5 Default and invents nothing. This entry then
  said the open question — how a single colourant's transform is derived from an *N*-input one — was
  "arithmetic rather than policy", and **it is not** (ADR 0965): §7.10 gives a PDF function no way
  to call another, so the §8.6.6.4 `Separation` this would write needs a one-input function the
  general route can only obtain by *sampling* the producer's, which is an approximation written into
  an archive as though it were their definition. One shape could be exact and is the thing to build
  first: a §7.10.2 sampled transform already states its values on a grid, so the samples along one
  axis are the producer's own numbers.
- **Both readings above looked only at the `DeviceN` space, and 6.2.4.4 has a second sentence**
  (ADR 0973). The subclause requires every `Separation` array in one file naming a given colourant
  — expressly including the arrays written inside a `Colorants` dictionary — to state the same
  alternate space and the same tint transform, compared as PDF objects rather than by what using
  them computes. So where the file already states a `Separation` for the colourant, the entry that
  requirement admits is **that array and no other**: there is no derivation to make, nothing to
  sample, and the producer's own definition of the ink is what goes in. That is what session 966
  built, and it is exact in a way the sampled route never could be — the sampled route stays owed
  and stays the harder half, for a file whose spot ink is defined nowhere but inside the `DeviceN`
  that uses it.
- **The lesson is the catalogue's rather than this row's.** Two sessions read this requirement's
  mitigation off the one sentence the row's *title* is about, and the answer was in the next
  paragraph of the same subclause. A clause is not read until its neighbours are.
- **Where the ink is defined nowhere else and the transform is a §7.10.5 program, the restriction
  is exact and built** (ADR 2690): the producer's program with the other inputs pushed as zero
  before it runs; **for a §7.10.2 sampled transform it is exact and built too where each absent
  input lands on a sample** (ADR 3337): the row of the table it names, copied bit for bit under the
  producer's `Domain`, `Encode`, `Range`, `Decode` and `BitsPerSample`. The resampled route above is
  owed only where an absent input falls between two samples, and an `NChannel` space stays refused
  because there the entry decides what is drawn.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — **B**, and unnecessary. A `/Colorants` dictionary is what lets a reader render one
  ink alone; a file without it renders the same in composite.

#### `graphics/separations-of-one-name-agree`
ISO 19005-2 6.2.4.4, ISO 19005-4 6.2.4.4 · all six · **built** (ADR 1188): `remedy = "supply"` with
`winner = "first" | "most-used"`

- **The default keeps both** (built, ADR 10630): every definition after the first is given an ink's name of
  its own, `ink-renamed`, so no mark changes on a screen, and every shipped profile but `refuse-any-loss`
  takes it. `All` and `None`, whose definitions §8.6.6.4 has every processor ignore, are given one and
  lose nothing.
- **What was built, and where this entry was wrong.** The explicit table this entry proposed —
  `colourants = { "PANTONE 293 C" = "…" }` — cannot be built honestly: a tint transform is a §7.10
  function, in general a sampled stream or a calculator program, and no configuration file holds
  one. So what the operator supplies is **which of the document's own definitions wins**, and every
  byte written is the producer's. `winner = "first"` keeps the definition the validator reports the
  others against; `winner = "most-used"` keeps the one the most arrays state, counted by
  *definitions written* rather than by marks painted, ties going to the first.
- **What it costs, measured.** On the four corpus witnesses the conversion moves pixels where the
  losing definition drew: worst tile 39.62 and a maximum channel difference of 242 on
  `6-2-4-4-t03-fail-a`. So `stop` staying the default is the answer rather than caution. The two
  words agree on every witness, because each states each definition once and `most-used` then ties
  — a fact about the corpus, not about the requirement. No shipped profile supplies a winner, and
  where a configuration supplies a winner the report says that marks change colour (ADR 9555).
- **Mitigation** — `supply` (section 0.2), and this is the model case. Two `Separation` arrays name
  the same ink and define it differently; nothing in the file says which its producer meant, and the
  two may genuinely render differently. The converter cannot choose and an operator often can — a
  house ink book says what `PANTONE 293 C` is, once, for every document in the archive.
- **By target** — none. Both parts state it identically.
- **From a configuration** — `remedy = "supply"` with either `winner = "first" | "most-used"` or an
  explicit table `colourants = { "PANTONE 293 C" = "…" }` naming the definition that wins. The
  operator must understand that marks drawn through the losing definition change colour, and the
  report should show both renderings, which the limits document's section 4.5 already asks for.
- **Departure** — **B**. A file with two definitions of one ink is ambiguous rather than
  unrenderable; a reader takes each space as it finds it. Narrowable by colourant name, which is the
  right shape: depart for `All` and `None`, decide the real inks.

#### `graphics/no-overprint-mode-one-under-icc-cmyk`
ISO 19005-2 6.2.4.2, ISO 19005-4 6.2.4.2 · all six · **built** (ADR 1978): every graphics state
that set mode 1 for an `ICCBased` CMYK mark painted with overprinting on states mode 0. Where none
of them also governs a `DeviceCMYK` mark painted with overprinting on it is a statement — ISO
32000-2 §8.6.7 applies a non-zero mode to an `ICCBased` mark only where §8.6.5.7's implicit
conversion is done, a processor's choice the file cannot state, and this reader does it only on a
page compositing in a press. Where one does, it is the loss `overprint-mode`: such a mark's zero components stop leaving
the backdrop on a press. Both shipped profiles answer it `discard`, because no window composites by it
outside such a group, and the output's own
`xmpMM:History` names each graphics state and the pages of the marks it governed. A
CMYK mark of either kind under the mode inside a page or group blending in four components — where
this reader's window composites by the mode — is refused by name, as is one behind
a content walk a bound stopped. The witness `102952.pdf` draws its 77 pages
byte-identically at 72 and 720 dpi with the mode at 0, and governs `0 0 0 1 k` text, so it is the
loss.

- **Mitigation** — `discard`: set overprint mode 0 in the graphics state parameter dictionary, which
  is the limits document's section 4.5 Ask. The key is in an object rather than on a page, so no
  fence stands in the way.
- **By target** — none.
- **From a configuration** — `remedy = "discard"`. The cost is statable in one sentence and an
  operator of print-origin material will understand it immediately: *a zero CMYK component stops
  leaving the backdrop alone and starts painting it*, so overlapping marks composite differently.
  For office documents it changes nothing, and that asymmetry is what makes it a good configuration
  question rather than a per-document one.
- **Departure** — **B**, and a strong one for a print archive. Overprint mode 1 is what the file's
  producer meant; the rule exists because the result depends on the device. An archive of
  press-ready artwork may well prefer the producer's intent to the target's determinism, and that is
  a decision only they can make. Predicate: none natural beyond the site itself.

### 4.3 Transfer functions and halftones — seven requirements, two very different subjects

ISO 19005-2 6.2.5 and ISO 19005-4 6.2.5 forbid them in one subclause, and `CLAUDE.md` records why
they must not be answered together: **§10.5's transfer functions decide what a screen shows** — an
inverting one is a photographic negative — while **§10.6's halftones are inapplicable on the
standard's own condition**, describing how a marking device renders continuous tone. So removing a
transfer function can change the page and removing a halftone cannot.

#### `graphics/no-transfer-function-in-a-graphics-state`
#### `graphics/second-transfer-function-is-default`
#### `graphics/halftone-transfer-function-only-where-required`
**First, and asked of nobody, built** (ADR 11618): where every mark under a graphics state's function states a
grey or an RGB colour and is opaque, the function's result is written into the colours and the images, the page
shows the same and keeps its text, and the function stays as data in the report and `xmpMM:History`. What
follows is for the files it cannot do so for: CMYK and other spaces, patterns, shadings, transparency, a
halftone's own function.

all six · `/TR` **built** (the first row): where every `/TR` the file states is `Identity` it is
removed as a statement and nothing drawn moves on this reader's device (ADR 1952 section 3); where
one is a function it is removed as the loss `transfer-function`, each function first written into
the output's own `xmpMM:History` in clause 7's syntax with its data decoded and named in the report
(ADR 1964). Both shipped profiles answer it `stop` — a printer applies the function as a screen
does, and the witness `issue6931_reduced.pdf` is a negative without it — so the loss is the
operator's to authorise by name. **`/TR2` built the same way** (ADR 1978 section 6, the second
row): a `TR2` other than `Default` is written Table 57's `Default`, the function in effect at the
start of the page — a statement where every function the file states is `Identity`, the loss
`transfer-function` with the function kept in `xmpMM:History` where one is not. The third row
**built** the same way (ADR 2007): a halftone's `TransferFunction` where §10.6.5.6 requires none
is removed, `Identity` as a statement wherever it stands and a function as the loss
`transfer-function`, kept in `xmpMM:History`; a component lacking a required function is refused.
Under `at-least-a-scan`, a page reaching a `/TR`, a `/TR2` or a halftone's function other than `Identity`
is photographed as this reader draws it with the function applied (ADRs 2889, 2893).
At 4f and 4e, **`preserve` with `keep = "attach"` built** (ADR 9431): the function goes as the loss's rewrite
does and each row's functions are kept as a text file of their objects in clause 7's syntax, a format chosen
because no held text defines one. A row that also names `evidence` has each page the functions reach drawn with
them and without them first, and the report and `xmpMM:History` say how many pixels changed or why a page was not
drawn (ADR 9817). The halftone row binds no part 4 target:
part 4 no longer states the rule (PDF Association issue #314)

- **Mitigation** — `discard`, with the limits document's section 4.8 evidence attached: render the
  page both ways, show whether anything changed, and remove the function only with that shown. Add a
  `preserve` the limits document does not have: **the function itself is data** — a sampled function
  stream or a set of coefficients — so it can be written into `xmpMM:History` and, at 4f or 4e,
  attached as a file. A later reader can then reconstruct what the producer specified even though
  the archive no longer applies it.
- **By target** — no difference in kind; the keeping-a-copy half is the 4f preserve again.
- **From a configuration** — `remedy = "preserve"`, `keep = "attach"`, `evidence = "always" |
  "when-it-changes"`; or `remedy = "discard"`, which keeps the function in the history and draws no
  comparison, so `evidence` beside it is refused by name (ADR 9817). The operator needs to know that this is the one entry in the halftone
  subclause that can change what a reader sees.
- **Departure** — **B**, and narrowable in both of section 0.2's senses. Declaratively: *depart only
  for `/TR2` with a named function*. Computationally: *depart only where the function is the
  identity*, which is free of cost and needs the file examined. The second is much the better rule
  and the format should be able to say which kind it is.

#### `graphics/halftone-type-is-one-or-five`
#### `graphics/no-halftone-name`
#### `graphics/no-halftone-phase-in-a-graphics-state` (part 2, `/HTP`)
#### `graphics/no-halftone-origin-in-a-graphics-state` (part 4, `/HTO`)
all four **built**. **`HalftoneName`** is the loss `halftone-name` (ADR 1965): the key goes from a
halftone that states a `HalftoneType`, every parameter it defines kept, and one that is only a name
stays refused. **A type other than 1 or 5** is the loss `halftone` (ADR 2034): a threshold array is a
whole screen, so the graphics states whose `HT` names it are written Table 57's `Default`, the
device's own halftone, and the halftone leaves the file; one a type 5 names as a colourant's screen
is refused. A dictionary an `ExtGState` table names is a graphics state, and is judged a halftone
only where an `HT` or a type 5 names it too. **Part 4's `HTO`** is the same loss, removed; a PDF 2.0 source written at part 2
takes it off at the same loss, asked by the file header's decision (ADR 6917), and stated on the
appended page where the part 2 halftone row that grants the loss is `append-statement` (ADR 6949). **Part
2's `HTP`** is a statement (ADR 2035): neither ISO 32000-1 nor ISO 32000-2 defines it, and Annex I.3
makes an entry the specification does not describe change nothing a processor does. `as-shown`
and `at-least-a-scan` answer both losses `discard` (the window does not halftone, ADR 9847), and the
output's own `xmpMM:History` names each halftone and the name it
stated.
At 4f and 4e, **`preserve` with `keep = "attach"` built at all three rows** (ADRs 9447, 9471): each entry goes
as the loss's rewrite takes it, and a file keeps it in clause 7's syntax beside the object that stated it, the
format ADR 9431 chose because no held text defines one — `halftone-names.txt`, `threshold-screens.txt` (the
halftone and every object it reaches, its thresholds decoded, bounded at 16 MiB) and `halftone-origins.txt`.
Each file's Table 45 `/ModDate` is the document's own: its Info `/ModDate`, or where it states none its
packet's `xmp:ModifyDate` naming an instant, Table 349's NOTE 8 (ADR 9487); a document stating neither is refused.

- **Mitigation** — `discard`: remove the key or the halftone. Nothing this renderer draws changes,
  which is what makes the loss narrow and nameable — what changes is what a **press** does with the
  file, and an archived print master is exactly the document kept for that. So pair it with the same
  `preserve`: record the halftone dictionary in `xmpMM:History`, attach it at 4f or 4e.
- **By target** — the phase and origin rows are the same rule in two editions' spellings and are
  **not** a relaxation of each other (section 1.1). Otherwise identical across the six.
- **From a configuration** — `remedy = "discard"`. One sentence of cost, and it is unusually clean:
  *nothing on screen changes; a press will screen the file its own way instead of the producer's.*
  An office archive can answer that once and never think about it again; a prepress archive will
  want `stop`.
- **Departure** — **B**. A halftone in a graphics state is inert for a display reader, so a departed
  file renders identically for the case PDF/A cares most about. Narrowable per key, and the useful
  narrowing is `keys = ["HalftoneName"]` — a name is a pointer into a device's own table and is the
  most obviously inert of the four.

### 4.4 Rendering intent — one requirement in two places, with two different answers

§8.6.5.8 settles what an unrecognised name means: "If a PDF processor does not recognise the
specified name, it shall use the RelativeColorimetric intent by default."

#### `graphics/rendering-intent-entries-name-one-of-four`
ISO 19005-2 6.2.6 · PDF/A-2b, 2u, 2a · **built in session 957** (`Stated`)

- **Mitigation** — restate the entry as `RelativeColorimetric`, which writes down the interpretation
  the standard defines rather than a choice this converter made — `doc/adr/0948`'s `Stated` class.
  **Owed, not optional.**
- **By target** — part 4 does not state the rule (kind A candidate, and confirmed: no part 4 clause
  binds `/RI` or `/Intent` to the four names).
- **From a configuration** — nothing, by design. Offering an operator a choice here would be
  offering them a choice about a sentence the standard has already written.
- **Departure** — **A**, and unnecessary.

#### `graphics/rendering-intent-operator-names-one-of-four`
ISO 19005-2 6.2.6 · PDF/A-2b, 2u, 2a · today `the-fence`; **built** where the profile grants
`content-as-drawn` (ADR 3997); under `at-least-a-scan` at 2b otherwise, the page is photographed
(ADR 3996)

- **Mitigation** — the operand written as `/RelativeColorimetric`, the intent ISO 32000-2 §8.6.5.8
  says a processor uses for a name it does not recognise, where the page draws the same (A1176).
- **By target** — part 4 does not state it, so the document is a PDF/A-4 document unchanged.
- **From a configuration** — nothing.
- **Departure** — **B, and the strongest in the catalogue.** Because §8.6.5.8 tells every conforming
  processor what to do with the name, a departed file renders **identically** to one this converter
  would have produced if it could edit the stream. The departure costs nothing at all except the
  claim, which is precisely the case `doc/questions/Q59` asks about. Not narrowable: the operand is
  a name in a stream and there is no key to predicate on.

### 4.5 Images

#### `graphics/jpeg2000-colour-specification-method`
#### `graphics/jpeg2000-one-best-colour-space-specification`
ISO 19005-2 6.2.8.3, ISO 19005-4 6.2.7.3 · all six · **built in session 971** (`discard`, an
authorised loss); the shapes below keep their refusal · **corrected in session 962 and again in
session 971**

- **Mitigation** — **`discard`, and this entry was wrong about there being none.** Both earlier
  readings — the original, and session 962's correction of it — asked what value could be
  *written* into a `colr` box, and both were right that every one of them is a choice: a `METH`
  outside the three the part admits describes this image's colour in a way the part does not read,
  so writing one of the three states a colour space the box did not, and marking one specification
  best available where the file marks none ranks two of the producer's statements on evidence the
  file lacks. **What neither asked is whether a box can go.** The sentence immediately after the
  method's, in both parts, is the answer: a conforming processor shall use only the selected colour
  space and shall ignore all the other colour space specifications. So the boxes this removes are
  the ones the target's own subclause directs a processor to ignore, and no value of this
  converter's is written anywhere.
- **Which box is selected is the standards' own, in two sentences.** Where exactly one
  specification carries an `APPROX` of `0x01`, both parts' NOTE 2 makes it the best available and
  §7.4.9 sends a processor to the same box — *"a PDF processor should attempt to use the one with
  the highest precedence and best approximation value"*. Where **every** specification states an
  `APPROX` of zero, ISO/IEC 15444-1:2000 I.5.3.3 reserves that field, requires it to be zero, has a
  reader ignore its value, and says a conforming JP2 reader ignores every colour specification box
  after the first — so the first box is the used one by the core part's own rule, and a file
  written to that edition is exactly the file that fails ISO 19005's *exactly one marked best* for
  no other reason. Any other shape — two marked best, or a mixture — is refused, because that is
  the ranking session 962 refused. **Both rules give way to the box this viewer drew**: where the
  dictionary states no `/ColorSpace` and this viewer draws one of the boxes, §7.4.9's own ranking
  (precedence, then approximation, then the first drawn — `pdf_model::image::jpx_drawn_specification`,
  the function the window draws with) has chosen it already, and the box kept is that one, so the
  output draws as the source drew (ADR 4144).
- **What it costs, and why it is an Ask rather than owed.** §7.4.9 makes the removed boxes a
  fallback chain: *"[i]f the colour space is given by an unsupported ICC profile, the next lower
  colour space, in terms of precedence and approximation value, shall be used."* A processor that
  can use the box that stays sees no difference at all — the corpus witness renders byte for byte
  identically — and one that cannot now falls back to a device space rather than to the producer's
  second choice. That is small, real and nameable, so it is a loss an operator authorises.
- **Two shapes keep the refusal and their sentences are now their own**: a file whose *only*
  specification states a forbidden method, where there is nothing to remove and nothing for a
  processor to fall back to; and the second row's second sentence, which requires the *selected*
  specification's ICC profile to conform to the base standard — the profile-replacement case, not
  a box removal.
- **By target** — none.
- **From a configuration** — `remedy = "discard"`, and the operator needs one sentence: a reader
  that cannot use this image's best colour specification no longer has the producer's others to
  try. `--authorise jpeg2000-colour-fallback` is that key today.
- **Departure** — **B**, and pointless for the shapes the rewrite reaches.

#### `graphics/jpeg2000-bit-depth`
#### `graphics/jpeg2000-channel-count`
#### `graphics/jpeg2000-no-ciejab-colour-space`
ISO 19005-2 6.2.8.3, ISO 19005-4 6.2.7.3 · all six · **built** as `preserve` for the
stated-colour-space shape, the baseline row's transcode (ADRs 1400, 1412); the other shape refused
by name

- **Mitigation, carried out** — `preserve` by **transcoding to a permitted codec**, which is
  `doc/rfc/0007` section 5's last table row made concrete: decode the samples and re-encode them
  with `FlateDecode`, losing nothing visible. Each of these sentences has JPEG 2000 data as its
  subject, as the baseline's does, so the transcode below answers them for the same shape — an
  image whose dictionary states its `ColorSpace` — and refuses the same way where it states none.
  The bit-depth row is answered where Table 87 can hold the depths (a codestream whose channels
  differ); a component deeper than sixteen bits is written as JPEG 2000 again, losslessly, by the
  tree's own writer (ADR 2484). Two costs that have to be said
  out loud, and the second is the serious one: the file grows, often by a great deal; and **this
  tree's own JPEG 2000 decoder's output becomes the archive permanently**, so a bug in it is baked
  in rather than re-decodable later. One cheaper case exists for the channel count and is unbuilt —
  a `cdef` box declaring the second channel as opacity leaves one colour channel without a sample
  being touched.
- **By target** — none in kind.
- **From a configuration** — `remedy = "preserve"` at the site, no mechanism key; the shape
  qualifiers are the baseline row's. A growth bound (`max-growth`) is not built; the report
  names each image's size under both filters instead.
- **Departure** — **B**. A codestream with five channels or a 40-bit depth is still ISO 15444-1 and
  still decodable; what the clause protects is the narrower set a PDF reader is obliged to handle.
  Narrowable declaratively per field, `fields = ["bit-depth"]`.

#### `graphics/jpeg2000-uses-the-baseline-feature-set`
ISO 19005-2 6.2.8.3, ISO 19005-4 6.2.7.3 · all six · **checked** against ITU-T T.801 M.9.2 (ADRs
1383, 1399) · **built** as `preserve` for the stated-colour-space shape (ADR 1400); the other shape
refused by name

- **What the validator reports.** Each M.9.2 subclause a file can break, named in the finding: a
  first compositing layer with no colour specification from M.9.2.4's list as ISO 32000 extends it
  with enumerated CMYK — each stated specification named with whether the list holds it — or none
  at an `APPROX` of 3 or less; a codestream requiring a Table A.2 extension other than the
  restricted multiple component transformation (M.9.2.3); a layer registering more than the file's
  first codestream (M.9.2.2); a fragment in another file or out of order (M.9.2.5, M.9.2.6); a
  fragment the first layer cross-references that is not wholly before its codestream's data
  (M.9.2.6); a JP2 Header box after a codestream or header box, or a box of a type it holds found
  again in the first layer's Compositing Layer Header or Codestream Header box (M.9.2.7); a bare
  codestream or data that is not a JPX file at all.
- **Mitigation, carried out** — **transcode where the dictionary states `ColorSpace`, refuse by name
  where it does not**, which is ADR 1371's rule read against these shapes. Where the image
  dictionary states a `ColorSpace`, §7.4.9 has a reader ignore every colour specification in the
  data, so the samples are already in the dictionary's domain: `preserve` decodes them at each
  component's own depth and writes them again under `FlateDecode` in that same space — at the
  depth itself where Table 87 can state it, otherwise in the widest's field with each `Decode`
  pair widened — and every sentence of the subclause is about JPEG 2000 data, so the copy is
  outside all of them. The two costs of section 4.5's universal fallback above stand and are the
  reason it is the operator's answer: the file grows, and this tree's decoder's output is kept as
  the picture. **A bare codestream pays neither**: before any decode, `preserve` gives it the JP2
  file structure §7.4.9 expects, its bytes kept and its header read from its own `SIZ`, where its
  `Rsiz` asks for nothing past ISO/IEC 15444-1, its one or three colour channels share a depth and
  it states no opacity (ADR 2695). `at-least-a-scan`, `as-shown` and `only-metadata-loss` answer the
  four sites with `preserve` as the stating profiles do (ADR 2694). An opacity channel in the data (`SMaskInData` non-zero) becomes the soft-mask image
  Table 87 has a processor create, `DeviceGray` under `FlateDecode`, with a zero `Matte` for code 2
  (ADR 1412). **A component deeper than sixteen bits has no Flate field** (Table 87 stops at 16),
  so such an image is written as a JP2 file of `pdf_jpx_write` under `JPXDecode` — one tile, the
  reversible 5-3 filter, one depth for every colour channel with `Decode` widened where they
  differed, the opacity channel inside the file and `SMaskInData` as it stood (ADR 2484). A grey
  image beside an opacity channel and an opacity channel of another depth than the colour
  channels are written too: the clauses count and equate the colour channels, and veraPDF 1.30.3
  fails both shapes by treating every channel as colour, which is reported upstream
  (`doc/questions/A691`, ADR 2521, `doc/pdfa-blocking-issues/verapdf-jpeg2000-issue.md`). Refused
  by name there: four colour channels (a JPX file's CMYK, which a JP2 file cannot name). Refused by
  name within the shape: code 2 over an `Indexed` space, `SMask` beside a non-zero `SMaskInData`, an
  image mask whose data carries opacity, a decode that is not whole at the ordinary budget, a
  channel count the space does not have — and
  the decode's own failures one sentence each: not whole at the budget or a feature the decoder
  lacks; a colour space no PDF space restates for the samples, PIMA 7667's e-sRGB and e-sYCC
  among them (ADR 2292); a codestream its dictionary contradicts; a depth or filter not unpacked. Where
  the dictionary states none, a specification off the list is what the samples mean: writing a
  baseline code, or a `ColorSpace` beside a Flate copy, relabels the picture, which the catalogue
  refuses everywhere.
- **By target** — none; both parts state the rule.
- **From a configuration** — `remedy = "preserve"` at the site, no mechanism key; the shape
  qualifier `stated-colour-space` names the answered half and `data-colour-space` the refused one.
  `--remedy-sites` prints the sentence; the report lists each image with its depths and its size
  under both filters. The same transcode answers the three rows above for this shape (ADR 1412).
- **Departure** — **B**. A non-baseline JPX file is still ISO/IEC 15444-2 and decodable by a
  reader that implements the extension; what the rule protects is the set every PDF reader is
  obliged to handle.

#### `graphics/jpeg2000-device-colour-the-image-dictionary-states`
#### `graphics/jpeg2000-device-colour-the-codestream-defines`
ISO 19005-2 6.2.8.3, ISO 19005-4 6.2.7.3 · all six · **delegated** to the section 6.2.4.3 rows

- **What the validator reports.** Neither row reports under its own identifier: the survey records
  the device space an image uses by either route — its `ColorSpace` entry, or, where it states
  none, the device space its JPEG 2000 data effectively defines (enumerated CMYK, or no
  specification a processor is obliged to support, drawn by channel count as §7.4.9 says; ADR
  1399) — and the six section 6.2.4.3 rows judge it with every other device colour.
- **Mitigation** — theirs: an output intent, or a default colour space, as section 4.1 and the
  section 6.2.4.3 rows answer them.

#### `graphics/image-interpolation-is-off`
ISO 19005-2 6.2.8.1, ISO 19005-4 6.2.7.1 · all six · **built** (ADR 2498)

- **Mitigation** — the image dictionary's `/Interpolate` is written false; the loss `image-smoothing`
  is named in the report and in one `xmpMM:History` entry that counts the images and names the
  first twenty.
- **By target** — none; both parts state the rule.
- **From a configuration** — `remedy = "discard"` at the site; both shipped profiles carry it. Under
  `as-shown` the loss is real, because this viewer honours the hint (section 4.7 of
  `doc/pdf-a-conversion-limits.md`); `at-least-a-scan` takes the same loss. It can
  be authorised on the command line as `--authorise image-smoothing`.
- **Departure** — **B**, and close to free; the inline form below is written inside the content
  stream (ADR 3373).

#### `graphics/no-image-alternates-or-opi`
ISO 19005-2 6.2.8.1, ISO 19005-4 6.2.7.1 · all six · **built** (ADRs 4143 and 4187)

- **Mitigation** — `/Alternates` and `/OPI` are removed. Where this viewer drew an alternate in
  place of the base image (ISO 32000-2 8.9.5.4 steps c and d), the alternate it drew is written at
  the base's object, a statement and no loss, when screen and paper drew the same one. Where they
  drew different images the window's is written — section 6.9 of both parts has a reader draw the
  default configuration's state on paper as on screen — and the image the source printed is the
  loss `printed-rendition`.
- **From a configuration** — `as-shown`, `at-least-a-scan` (ADR 9847) and `state-every-loss` (stated
  on the appended page) take the loss, because what the archive keeps is the window's; the stricter
  profiles stop. The loss can be authorised on the command line as `--authorise printed-rendition`.
- **An `/OPI`** goes at the loss `postscript-for-print`, the entry below.

#### `graphics/no-form-xobject-opi`, `graphics/no-postscript-passthrough-in-a-form-xobject`, `graphics/no-postscript-xobjects`
ISO 19005-2 6.2.9.1 and 6.2.9.3, ISO 19005-4 6.2.8.1 (the `/OPI` alone) · all six · **built** (ADR 9858)

- **What is wrong** — the file states something for a printer: a PostScript `XObject`, a form's `/PS`
  and `/Subtype2 /PS`, or an `/OPI` naming the picture a prepress server puts in place of a proxy. No
  window shows any of it.
- **Mitigation** — remove it, the loss `postscript-for-print`. No page's picture moves. A PostScript
  printer or a prepress server then draws what the window draws, where it drew something else before.
- **Not built** — the PostScript kept as an attachment at 4f and 4e.
- **From a configuration** — every shipped profile takes the loss but `refuse-any-loss` and
  `only-metadata-loss`, which promise that nothing of the kind is lost and stop. `state-every-loss` and
  `no-data-loss` state it on the appended page. On the command line it is
  `--authorise postscript-for-print`.

#### `graphics/inline-image-interpolation-is-off`
ISO 19005-2 6.2.8.1, ISO 19005-4 6.2.7.1 · all six · **built** under `as-shown` (A978, ADR 3373);
under `at-least-a-scan` the page is photographed (ADR 2516)

- **Mitigation** — the `/I` (or `/Interpolate`) entry inside the inline image's `BI` dictionary is
  written false, the owner's second closed content-stream exception beside `A50`; every other byte
  of the stream, the samples included, is the producer's. The loss `image-smoothing` is named in
  the report and in R02's `xmpMM:History` entry, which names the streams written.
- **By target** — none; both parts state the rule.
- **From a configuration** — the loss `image-smoothing`, which both shipped profiles authorise; a
  stream other repairs also write is written by each in turn (ADR 9855).
- **Departure** — **B**, and close to free: interpolation is a rendering hint about smoothing a
  low-resolution image. Not narrowable.

#### `graphics/no-reference-xobjects`
ISO 19005-2 6.2.9.2, ISO 19005-4 6.2.8.2 · all six · **built** as `preserve` (ADR 1285)

- **What was built.** `remedy = "preserve"` with no other key: the `Ref` entry goes and the form
  stays with the producer's bytes, and the report names the file and page Table 95 named. A form
  dictionary that is not a stream of its own refuses by name. Both lower-bound profiles answer it so
  too (ADR 8903): no host supplies a referenced file by default (ADR 1101), so the window and a print
  both draw the proxy.

- **Mitigation** — `preserve`, and the limits document's section 2.3 already found the good one:
  §8.10.4 makes a reference XObject's containing form a **proxy** — what a processor draws when the
  referenced content is not available. An archive is exactly the case where it will not be, so
  dropping the `/Ref` entry keeps what the file was always going to show. It is an Ask rather than
  mechanical because a reader that *could* have reached the imported content now sees the
  placeholder instead.
- **By target** — none in kind. A second, better answer exists where the referenced file is to hand:
  resolve it with a declared tool (as in section 2's external-stream entry) and import the pages,
  which loses nothing — but that is `derive` territory and needs the owner's ruling on composing
  pages.
- **From a configuration** — `remedy = "preserve"`, and one sentence of cost: *the page shows the
  proxy the producer drew, not the document it pointed at*.
- **Departure** — **C**. A reference XObject is a dependency on another file, which is the external
  data case wearing a form XObject's clothes.

### 4.6 Blend modes — one rule, two shapes, two permanent halves

#### `graphics/graphics-state-blend-modes-are-defined`
#### `graphics/annotation-blend-modes-are-defined`
ISO 19005-2 6.2.10, ISO 19005-4 6.2.9 · all six / part 4 · **array half built in session 957**
(`Stated`); the bare-name half **built** at the loss `content-as-drawn` (ADR 3643)

- **Mitigation** — split by shape, as ADR 0955 found. For an **array** of names, §11.6.3's own entry
  says a reader takes the first mode it recognises or `Normal` if it recognises none, so reducing
  the array to that name is `Stated` and **owed, not optional**. For a **bare name** the standard
  does not define, no sentence of the standard says what it means, so no name is `Stated`; but
  this reader draws it as `Normal` (§11.6.3 gives `Normal` only for the array form), and the
  owner's stance — where the input is bad, bake in the state the viewer shows, at a stated loss —
  makes writing `Normal` the loss `content-as-drawn`, the producer's name gone and named in the
  report (ADR 3643). Removing the entry would not state `Normal`, because a graphics state
  parameter dictionary sets only what it names.
- **By target** — the annotation half is part 4 only (kind A candidate; confirmed, part 2 states no
  rule about an annotation's `/BM`).
- **From a configuration** — nothing for the array half. For the bare-name half a configuration
  *could* offer `remedy = "supply"` with `blend-mode = "Normal"` — the operator asserting what the
  producer's unknown mode should become. It is honest only if the report and `xmpMM:History` say the
  value came from the configuration, and it is the one place in this catalogue where `supply`
  changes **marks on the page** rather than metadata about them. That makes it the `supply` case
  that most needs the owner's ruling.
- **Departure** — **B** for both halves, and the reasoning differs: for an array, every reader
  already ignores what it does not recognise, so departing changes nothing; for a bare name, a
  reader that does not know the mode falls back on its own behaviour, which is undefined — so the
  file's appearance is not determined, and that is uncomfortably close to **C**. The honest entry is
  *B for the array, C for the bare name*, narrowable declaratively by `shape = ["array"]`.

### 4.7 Content streams and resources

#### `graphics/only-operators-the-base-standard-defines`
ISO 19005-2 6.2.2, ISO 19005-4 6.2.2 · all six · today `the-fence`; under `at-least-a-scan` at 2b
and every part 4 flavour, the page is photographed (the loss `page-as-image`, ADR 2516); **built**
(`Mechanical`, the loss `content-as-drawn`, ADR 2638) where every such operator is a run this reader
draws as a number, a lone delimiter (ADR 2859) or an undefined keyword where no operand stands (ADR 3698)

- **Mitigation** — **none on the page** — under `at-least-a-scan` the page itself is photographed,
  and the content stream that carried the operator is no longer in the output. Removing an operator
  edits the producer's page. `A50`'s one exception —
  a closed list of spellings the standard documents as equivalent — does not reach an operator the
  standard does not define at all. **One case is on the page**: a run §7.2.3 makes one token and
  §7.3.3 spells as no number, whose front this reader draws as a number because its tail names no
  operator (ADR 1004), is written as that number, the producer's operators around it untouched; the
  marks are the ones the window drew, the characters after the number are the loss
  `content-as-drawn`, and a document holding any other unlisted operator keeps the answer above.
  **Two more are**: a lone `>` or `)` (ADR 2859), and a keyword no table defines — `sci-notation`'s
  `ETBT`, the producer's `ET BT` run together — where no operand stands before it (ADR 3698). This
  reader clears nothing at either and draws the page as though the bytes were white space, so each
  is written as one white-space character, under ADR 3558's proof and only where the write then
  answers every operator of this row; one after an operand, whose clearing is what drew, is left.
- **By target** — none.
- **From a configuration** — `content-as-drawn`, which `at-least-a-scan`, `as-shown` and
  `state-every-loss` take at this site.
- **What the real corpora hold** (ADR 2294): every one of the 33 `doc/corpora` documents it refuses
  is a damaged content stream rather than a producer's extension — 28 from the format corpus's
  `govdocs1-error-pdfs`, four hand-built malformed tests and one JHOVE error file — whose spellings
  are numbers run into operators (`0.059998re`, `11522559l`), words of text outside a string and
  unbalanced `)`. §7.8.2 makes an unrecognised operator outside a compatibility section an error for
  a reader, so such a page has no rendering its producer specified, and which bytes the damage took
  is nowhere in the file; no edit of them would be this program's to choose.
- **Departure** — **B**, and unusually well grounded when the operator sits inside `BX`/`EX`.
  §7.8.2: "They bracket a compatibility section, a portion of a content stream within which
  unrecognised operators shall be ignored without error." A departed file containing only such
  operators is therefore drawn identically by every conforming reader, now and in twenty years.
  Outside the brackets the same departure leaves a file whose rendering is an error case, and that
  is **C**. Predicate: `inside-compatibility-section = true` — computed rather than declarative, but
  cheaply, and it separates a safe departure from an unsafe one along the standard's own line.

#### `graphics/content-streams-have-an-explicit-resources-dictionary`
ISO 19005-2 6.2.2, ISO 19005-4 6.2.2 · all six · **built** (`Mechanical`): the page in session 957, a
form `XObject`, a tiling pattern and an annotation appearance in ADR 2500; a Type 3 glyph procedure
and a form reached from pages whose resources differ are `NotBuiltYet`

- **Mitigation** — three cases. For a **page**, the dictionary is usually inherited through the page
  tree (§7.7.3.4) and copying it down changes nothing a reader resolves. For a **form XObject, a
  tiling pattern or an annotation appearance** with none, §7.8.3's last bullet ends the search at
  the resource dictionary of the page it is used on, so that dictionary written into the stream's
  own dictionary (the reference where the page's is an object, a copy where it is direct) changes no
  name's resolution. For a **Type 3 glyph procedure** the search ends at the font dictionary's, a
  dictionary several glyph procedures and pages share, and a stream reached from pages whose
  dictionaries differ needs a copy of the stream for each page: both are owed and refused by name.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — none for the built cases, which meet the requirement; **C** for the two refused
  cases until the copy exists.

#### `graphics/named-resources-are-defined`
ISO 19005-2 6.2.2, ISO 19005-4 6.2.2 · all six · **built** (`Mechanical`, ADR 2500) for the
categories that have an empty value, and at the loss `content-as-drawn` for a colour space (ADR 8733)

- **Mitigation** — the reader draws nothing for a name nothing defines, and a resource of the
  category that draws nothing reproduces that without editing a content stream. An `ExtGState`
  gets an empty graphics state parameter dictionary (§8.4.5, Table 57 lists every entry optional);
  an `XObject` gets one shared form whose `/BBox` has no area (§8.10.2, Table 93: the form is
  clipped to it); a `Font` gets one shared Type 3 font whose single glyph procedure paints nothing
  at width zero (§9.6.4, Tables 110 and 111), **only where every show under the name moved the
  text by no more than its widths** — a nonzero character or word spacing, a `TJ` adjustment, a
  `'` or `"`, or a clipping render mode refuses the font by name, because the font would move what
  the reader did not. One of the fourteen standard names (§9.6.2.2), which the reader draws from its own faces, gets a plain `Type1` font of that name instead. A `ColorSpace` name is selected by a `cs` or `CS`,
  which this reader answers with `DeviceGray` and its initial colour, reading the operands after it
  in that space; it is defined as `/DeviceGray` at the loss `content-as-drawn`, the colour being
  this reader's and not the producer's, and stays refused by name where the dictionary it would go
  into states a `/DefaultGray` (§8.6.5.6 would draw the name through it). A `Pattern` or a
  `Shading` has no empty value in the standard (a pattern that paints nothing and a shading that
  covers nothing are inventions of what the producer meant) and stays refused by name, as does a
  name looked up by a soft mask's group.
- **By target** — none; a Type 3 font carries no `/ToUnicode`, so the output is held to `2u` and
  `2a` by the output check and is refused there where the text it stands for needs one.
- **From a configuration** — nothing.
- **Departure** — none for the built categories, which meet the requirement; **C** for the refused
  ones, where the file does not determine the appearance the reader drew, and for a colour space,
  whose colour is this reader's choice.

---

## 5. Fonts

**The group's headline is `doc/rfc/0007` section 5's own sentence and it survives the review**: for
a face nothing can substitute, `stop` is the only honest answer, because a wrong glyph is not a
remedy. What the review adds is that the sentence covers **fewer** of these twenty requirements than
it looks, and two of them have mitigations nobody had written down.

#### `fonts/font-programs-embedded`
ISO 19005-2 6.2.11.4.1, ISO 19005-4 6.2.10.4.1 · all six · `Stated`, the loss `machine-face`
where a font is drawn from this machine's face, the loss `substitute-stretch` where the shipped
face is drawn narrowed to the file's widths, and the loss `layout-from-this-viewer` where the
widths are the viewer's, **built** (`doc/questions/A47`, `A566`, `A687`, ADRs 1209,
2146, 2147, 2162, 2262, 2278, 2279, 2504)

- **A program this reader repaired to draw** — a `loca` rewritten, a table past the program's end,
  a collection cut to one face, a CID-keyed CFF's Font DICTs replaced — is written at its own
  object as the program it read, proved to draw every glyph's outline at its advance as it drew,
  under the key and `/Subtype` Table 124 gives its format; `Mechanical`, losing nothing (ADR 3569).
  A program the proof does not hold for is refused by name.
- **A font the file names and does not carry** gets one of the faces this program ships, embedded
  and reported, with the face's own advances or the program restated to the file's widths
  (`doc/pdf-a-conversion-limits.md` section 4.9).
- **One of the standard 14 stated by name alone** (ISO 32000-2 Table 109's permission) gets the face
  it is drawn from, unmodified. Beside it go a descriptor read off that program (Table 120) and the
  widths the page is already laid out by, which Table 109 obliges once a descriptor is present. A
  Liberation face goes under a `TrueType` dictionary, its encoding restated as names on
  `WinAnsiEncoding` where section 6.2.11.6 asks — including an admitted base whose `Differences`
  names a glyph the Adobe Glyph List does not hold, `.notdef` above all (ADR 2278). The font is read
  back and held to the source code by code before anything is written (ADR 2146).
- **A simple font outside the standard 14 that states neither a descriptor nor `/Widths`** (`/Arial`,
  `/Tahoma`, `/Monaco`; subtype `Type1`, `MMType1` or `TrueType`) is given the face the viewer draws
  it from, a descriptor and the widths the viewer lays it out by, on the same proof as the 14. The
  standard states no layout for such a name, so the widths are this viewer's and the loss is
  `layout-from-this-viewer`: `at-least-a-scan` answers `discard`, and `as-shown` takes it at
  `fonts/simple-font-states-its-widths` (`doc/questions/A687`, ADRs 2504 and 9849). A font naming no `/BaseFont` is given one equal to the
  descriptor's `/FontName` (Table 120), the PostScript name the embedded program states (ADR 2505); one that states `/Widths`
  without a descriptor, a subtype of another kind or a `/BaseFont` that is no name stays refused,
  each by its own sentence.
- **A dictionary of the other kind from its face** (a `TrueType` Times New Roman given Foxit's CFF
  serif) is restated as the face's kind, on the same proof (ADR 2147). A `Type1` dictionary restated
  as `TrueType` has its descriptor copy flagged Nonsymbolic and not Symbolic, since its encoding is
  a Latin one over a Latin face and section 6.2.11.6 gives a symbolic TrueType font none (ADR 2278).
- **A `Type1` font stating no `/Encoding` given a face with none of its own** (Symbol or
  ZapfDingbats, whose shipped CFF program's built-in encoding is the standard one) states an
  `/Encoding` whose `/Differences` name the glyph the window drew each shown code from, and no
  other code: ISO 32000-2 9.6.5.2 would otherwise reach other names in the embedded program. The
  font is written only where the read-back then reaches the glyphs the window drew (ADRs 6685 and
  6773), and the report says `shown-names-stated`.
- **A code ISO 32000-2 Annex D encodes twice, shown at a width other than its twin's** (code 173
  beside the hyphen) is named for the character ISO 32000-1's Annex D says it means, `softhyphen`,
  and reaches a copy of the twin's glyph at its own width, so section 6.2.11.5 asks each glyph's
  advance to equal one number: in a `glyf` face the copy is sent U+00AD by every Unicode `cmap`
  subtable (ADR 2723); in a shipped CFF face, which names no such glyph, the copy is a glyph of that
  name drawing the twin's charstring, under the dictionary kept or restated as `Type1` (ADR 3154);
  in a `glyf` program the file embeds, the restatement of its advances makes the same copy and
  restates the font dictionary's `/Encoding` (ADR 3153). The rename is reported and recorded in the
  file's history; extracted text for the code is U+00AD.
- **A font that names a descriptor the conversion renamed** (the CJK pack's subset, a re-keyed
  face) and that no route embedded into keeps its own `/BaseFont`, so it is pointed at a copy of
  the producer's descriptor, which embeds nothing: Table 120 makes `/FontName` the `/BaseFont` of
  every font that refers to the descriptor (ADR 2476). One written directly inside another
  dictionary is first written out as an object of its own, as below (ADR 2487). Two shown
  descendants over one re-keyed descriptor all state the name the widened program ends with (ADR
  2486).
- **A font written directly inside its resource dictionary** is written out as an object of its
  own holding what it gains, and a reference stands where it stood; §7.3.10 makes the two spellings
  equivalent, and equal dictionaries share the one object (ADR 2162).
- **A font whose embedded program stops short** (ADR 2619's reading) and that this reader cannot
  load is a font naming no program: the `/FontFile*` entry is dropped and the font takes the route
  above under the descriptor's names and the font's widths, under the same losses, the report and
  `xmpMM:History` naming the cut program. One whose front this reader loads whole is not dropped,
  since that would change what the window drew (ADR 2636): where its decoded bytes are exactly the
  extent Table 125 states (`/Length1`, or `/Length1` to `/Length3`), they are written again whole
  at the program's own object, losing nothing (ADR 3256); elsewhere — a `/FontFile3`, or a length
  the decode does not reach — it is refused by its own sentence. A `FlateDecode`
  refused outright or disowned by its Adler-32, and bytes that decode whole and are not a program in
  the format their key and `/Subtype` file them under, take the same route (ADR 2636 decisions 4, 5).
- **A font this machine draws from a face of its own** (ADR 0270, or a TrueType name
  `substitute::find` matches to an installed face) takes the shipped face where that face has a
  glyph for every code the pages show: every mark kept at its width, the shapes changed — the loss
  `machine-face`, which `at-least-a-scan` answers `discard` and `as-shown` leaves at `stop` (ADR 2162).
  The route into a descriptor the file already states, needing no restatement, names it too (ADR
  2279), so no route embeds over a machine's face unasked.
- **A font this viewer draws from the shipped face at a horizontal scale** (ADR 0358's fitting to
  the file's widths) takes that face unmodified on every route: every position and every glyph kept,
  each glyph drawn at the face's own width — the loss `substitute-stretch`, which `at-least-a-scan`
  answers `discard` (`doc/questions/A566`) and `as-shown` leaves at `stop`. The proof holds the
  output's outline, drawn at the viewer's scale, to the source's. **One decision carries every loss
  the embedding incurs**: a document needing both losses names both in the report and in the file's
  own `xmpMM:History`, per font with the scale it lost, and converts only where both are authorised
  (ADR 2262).
- **An `Adobe-Identity` composite font the file does not embed, whose `/ToUnicode` states a usable
  character for every shown code** (§9.7.5.2 forbids the identity `CMap`s with such a font) is
  re-keyed (`doc/questions/A570`, ADR 2378): the shipped face for its name, or the CJK pack's
  collection program where that face lacks a character, gives each CID the glyph its character
  selects — a `glyf` face whole through a `/CIDToGIDMap` stream, a `CFF ` face as a subset whose
  charset carries the document's CIDs — with the content stream, encoding, widths and `/ToUnicode`
  untouched. The losses are `machine-face` and `glyphs-from-to-unicode`; `at-least-a-scan` answers
  both `discard` and `as-shown` leaves them at `stop`.
- **The same font where no face can be keyed to it** — no `/ToUnicode`, or one re-keying refuses —
  has its pages photographed (A570's second remedy, ADR 2394): each page whose content shows it is
  interpreted once without its annotations, drawn by the oracle backend at 300 dpi, the marks of
  that font blank as the window leaves them, and replaced by one `ICCBased` sRGB image placed through
  the inverse of the page's own transform; its annotations stay. The loss is `text-as-image`, and
  **both** shipped profiles carry it — `at-least-a-scan` through the site's `discard`, `as-shown`
  through the site's own `text-as-image = "discard"` beside its `stop`. **The owner's gate** refuses
  the page, by name, where its readback names any character, where the interpreter reports anything
  but the fonts it could not draw, and in a document stating a structure tree or optional content;
  offered at 2b and at part 4, never at 2u or 2a. A font only an annotation shows keeps its refusal.
  A font substituted beside it that only the photographed content reached leaves the report and the
  history with the content; one the output still holds stays named (ADR 2454).
- **The same photograph under `at-least-a-scan`, whatever text the page also shows** (A694 item 1,
  ADR 2516): a company that cannot archive a letter prints it and scans the print, and the print
  carried the glyphs the window drew and no text layer. The profile's `discard` at this site also
  authorises the loss `page-as-image`, which lifts the first of the gate's conditions and admits two
  populations: a page showing a font that any route above refused to embed a face into (R08 —
  except a font whose widths the file states twice, which is redrawn as below;
  a descriptor written inside the font dictionary is copied into the one the substitution writes,
  ADR 3209), and a page holding a fault of its
  content stream the target refuses (R03: an operator the base standard does not define, an inline
  image's interpolation, a hexadecimal string with a byte that is no digit, a bound name that is not
  UTF-8, a Type 3 width and an `/ActualText` that the report places on a page). The page's text is
  named in the JSON report and in the file's `xmpMM:History`, as far as 1 000 characters; at most 32
  pages are photographed. In a document stating a structure tree the profile's `discard` also
  authorises `tagging-of-photographed-pages` (A707, ADR 2516 item 7): the tree's leaves that name a
  photographed page are taken out of it, the rest of the tree kept, and each page's count of leaves
  is named in the report and the history. In a document stating optional content it also
  authorises `optional-content-of-photographed-pages` (A717, ADR 2576): the page is photographed in
  the configuration this viewer opens the document in — the default configuration as §8.11.4.5
  applies it for viewing, never §8.11.4.4's `Print` usage — and each group its content names is
  named in the report and the history with the state it was drawn in, as far as 64 groups; the
  other pages and `/OCProperties` keep their optional content. `as-shown`, Level U and Level A keep
  the refusal. The page must still be one the window drew whole, a fault of its own bytes apart
  (A694 item 3, ADRs 2516 and 2618): an operator short of its operands, an undefined name, a path
  with no current point, a matrix with no inverse, a stream damaged part-way (the page's own
  `/Contents` as well as a form's), a stream that ends inside a text object and a keyword inside an
  array are drawn as the window draws them, and so is an image whose own bytes break a filter this
  reader runs or stop short of its grid (ADR 3325); a part of `/Contents` the window drew nothing
  of, an image or shading this reader cannot build and a drawing stopped at a bound keep the refusal,
  except the operand cap reached on a page whose own `/Contents` failed its decode and put a keyword
  inside an array: the operands behind it are the array the damage left open (ADR 3267).
- **A code the font's own encoding sends to `.notdef`** — named nothing, or `.notdef` in
  `/Differences` — which this reader draws nothing for, in one of the standard 14 stated by name
  alone whose face is a CFF one: an empty glyph of the stated width, named outside the Adobe Glyph
  List, added to the face and named by the restated encoding (`doc/questions/A48`, ADR 2458); the
  codes are reported and recorded in `xmpMM:History` with the clause. Under a `glyf` face, where a
  non-symbolic `TrueType` font reaches a glyph only by a name the list gives a character, the font
  is made the symbolic font ISO 32000-2 §9.6.5.4 describes: no `/Encoding`, the Symbolic flag, a
  (1, 0) and a (3, 0) `cmap` sending each code to the glyph this reader drew and each such code to
  an appended glyph with no outline at its width, and a `/ToUnicode` derived from the file's own
  encoding where it stated none, giving the empty glyph no character (ADR 3125). With the file's
  own descriptor and no program, the same two constructions: the symbolic font under a shipped or
  machine's `glyf` face, the named empty glyph under a shipped CFF face, the dictionary restated
  as `Type1` or kept (ADR 3126). Where the window drew the font from a machine's face and the
  shipped face goes in, the proof holds such a code's empty glyph to the nothing the machine's
  face drew (ADR 3266). Not offered at Levels U and A; still refused beside a code Annex D
  encodes twice, under a face of the Latin-Greek-Cyrillic pack and under a machine's OpenType CFF
  face.
- **A font no route above, and none at the other `fonts/` requirements, brings to the target with its
  producer's program**: written with a program built from the outlines the window drew (ADR 9901).
  One glyph for each code the document shows, at the file's widths and vertical metrics and with its
  text, as a composite font over a bare CFF whatever the source's kind (ADR 9902). Each code is
  proved to draw the outline and take the width it did. It answers one glyph shown at two widths, a
  program broken past repair or not restatable, `.notdef` shown as text, and an encoding, `CMap` or
  collection no conforming statement reaches. It is tried after every rewrite and before a page is kept
  as its picture, for whichever font requirement failed, so a profile answers it once, in its head:
  `[profile] program-redrawn`. A row whose own answer is `stop` keeps its refusal (ADR 9921). The loss
  is the producer's program and its hints: `as-shown` and `at-least-a-scan` say `"discard"`,
  `no-data-loss` and `state-every-loss` say `"append-statement"`, which lists it on the appended page,
  and the other profiles take none of it (ADR 9903). Where the file holds no program that can be read,
  the outlines are a stand-in face's, the loss `stand-in-outlines` of this row: `as-shown`,
  `at-least-a-scan` and `state-every-loss` take it and `no-data-loss` stops (ADR 9922). Not answered: a font the window drew no outline for, a Type 3 font, a
  machine's face whose licence forbids embedding, a code whose character nothing states at Levels U
  and A, and a source opened by a password.
- **Still refused, by name**: a composite font nobody named a program for that the gate refuses or
  that is not `Adobe-Identity`; a font no shipped face covers; a machine's face drawn for a code the page shows that the shipped face lacks; and a
  result the proof finds drawn differently.

#### `fonts/font-programs-filed-by-their-format`
ISO 19005-2 6.2.11.4.1, ISO 19005-4 6.2.10.4.1 · all six · `Mechanical`, **built** (ADRs 2307, 3078, 3089, 3375)

- **A Type 1 program under `/FontFile`** framed in PFB segment headers, with its encrypted portion
  in ASCII hexadecimal (§9.9's NOTE 2: PDF supports only the binary form), or with a `/Length1` or
  `/Length2` that does not divide it where its portions meet, is written whole: unframed, in binary,
  with the three lengths measured (`pdf_archive::type1_sections`, ADR 3375). Losing nothing.

- **Mitigation** — the clause's "as defined in" section 9.9 files each program's format under a key
  (ISO 32000-2 Table 124) and a `/FontFile3` under a name (Table 125), by the font's dictionary. A
  program its bytes say is misfiled is refiled: the name restated under the same key, or the stream
  moved to `/FontFile3` with the lengths a compact program does not state dropped. The program is
  carried byte for byte, and this reader chose its reader by those bytes already, so nothing drawn
  changes. **A CFF-flavoured `OTTO` program under a `CIDFontType2` whose `/CIDToGIDMap` is
  `Identity` and whose Top DICT uses no CIDFont operators** retypes the dictionary to `CIDFontType0`,
  removes the map and moves the program to `/FontFile3` `/OpenType` (ADR 2326): Table 115's
  `Identity` makes each CID its own glyph index, and §9.7.4.2 uses the CIDs of such a program
  directly as glyph indices under `CIDFontType0`, so every CID selects the glyph it selected.
  **Where the map is a stream** (ADR 2342) the CIDs change to the glyph indices they selected: each
  `Type0` font naming the descendant under `Identity-H` or `Identity-V` is given an embedded `CMap`
  (§9.7.5.3) sending every two-byte code to the glyph this reader drew it with, codes that drew glyph
  0 left to a `notdefrange` onto CID 0, and `/W` states each glyph's width as the advance its codes
  had — read for every code through `pdf_font::LoadedFont`, so the re-keyed font is the page as it
  was drawn. The `CMap` states the descendant's own `CIDSystemInfo`, which ISO 19005-2 section
  6.2.11.3.1 holds a non-identity `CMap` to. **A name-keyed CFF-flavoured `OTTO` program under a
  simple `TrueType` dictionary** retypes the dictionary to `Type1` and moves the program to
  `/FontFile3` `/OpenType` (ADR 3078): §9.9.1 selects such a program's glyphs under `Type1` by
  §9.6.5.2's names, so a new `/Differences` gives every code the charset name of the glyph this
  reader drew it with over `/BaseEncoding /StandardEncoding`, and the retyped font is loaded again
  and compared code by code for glyph and advance before anything is written. Those names select glyphs
  and are not the file's word for a character: where one reads differently from what the producer's
  dictionary gave a code, a `/ToUnicode` map states the producer's reading, and the report names the
  font (ADR 10514). A map of the producer's that this reader did not read whole, for an entry that is
  no entry, a chain past its depth or ranges past its bound, costs nothing by itself: it stays, or what
  was read of it is written, and a code shown that nothing read names is U+FFFD, with the part not read
  named. A character this reader only counted on to is the loss `unknown-character` where a name of the
  new encoding answers for its code. **The retyping ends
  section 6.2.11.6's TrueType rows at that font** (ADR 3089): they bind TrueType fonts alone, and a
  font written as `Type1` is outside their population, so their findings at it are taken out of the
  report their preparations read, and a row left with none takes this row's decision.
  **A Type 1 program under a `CIDFontType0`** is written as the CID-keyed CFF Table 124 files
  there under `/FontFile3` `/CIDFontType0C` (ADR 3173, ADR 3155's construction): every charstring
  run through this reader's interpreter and written as the Type 2 path it draws, glyph *n* at CID
  *n*, the written program read back and every glyph's outline and width compared bit for bit before
  it is kept; the dictionary's `/CIDToGIDMap` goes and its `/W` stays. Stem hints are not carried.
- **Refused, by name**: a program no row admits under its dictionary, since a true filing would
  need the program's format changed; a Type 1 program under a `CIDFontType0` whose conversion is
  refused (a `FontMatrix` other than the 1000-unit one, a glyph that does not run, read back the
  same, or state a width, a `CIDFont` stating no
  `/CIDSystemInfo`); a retyped `TrueType` font that one of section 6.2.11.6's TrueType rows also fails at
  where that row's named objects or places were cut short, so its findings at the font cannot be
  told from the rest, and its rewrite would write it as a TrueType font again; a
  CFF-flavoured program under a `CIDFontType2` stating no map, or a CID-keyed one, whose CIDs nothing
  says selected the glyphs `CIDFontType0` would give them; a stream-mapped one whose re-keying would
  move something, each by its sentence — an encoding other than the two identities, a `/W2`, a
  descriptor's `/CIDSet` (both keyed by the CIDs that change), a code reaching no glyph or one past the program's last, two codes reaching one glyph at
  two widths; a collection none of whose faces the descriptor names (below); a move into
  `/FontFile` or `/FontFile2`, whose lengths this does not compute; a finding list the validator
  shortened.
- **A `ttcf` collection is in no row** (ADR 2327): the `FontFile2` row's program shall conform to
  the TrueType Reference Manual, whose font file is one font opening with its own font directory, an
  offset subtable whose scaler type (`true` or 0x00010000 for TrueType outlines, `OTTO` for CFF)
  names that font's outlines; the Manual names no `ttcf` and describes no collection. The OpenType
  specification makes a collection the delivery of several font resources, each with a directory of
  its own, of which a descriptor names none, so the `OpenType` row's single program is not one
  either. The validator fails it under any key, and **the face this reader draws is written out**
  (ADR 2343): the face whose PostScript name the descriptor's `/FontName` states (ADR 0141), its own
  tables byte for byte and no other face's, under a directory written afresh with every table's
  checksum and `head`'s `checkSumAdjustment` (the Manual's font directory), filed by its own format
  with its `/Length1`. Face zero, which this reader draws where no face carries the name, is a choice
  the document did not make, so such a collection stays refused by a sentence of its own.
- **Witnesses** — `issue4668`, `issue5751`, `issue6782`, `issue7598`, `bug921409` convert at 4 and
  2b, page 1 byte-identical to the source's at 100 dpi, veraPDF passing all five; `issue5084`
  converts at 4 and 2b under both shipped profiles, page 1 byte-identical to the source's at 100 dpi
  and at 360, veraPDF passing all four outputs; `bug1186827` (re-keyed), `issue13193` and
  `issue9262_reduced` (a face written out) convert at 4 and 2b under both shipped profiles, page 1
  byte-identical to the source's at 100 dpi and at 360, veraPDF 1.30.3 passing all six outputs,
  every code of the two-byte codespace drawing the source's glyph, advance and outline
  (`archive_corpus`'s `a_refiled_composite_font_draws_every_code_as_its_source_did`);
  `issue11740_reduced` is refused; `issue215` (the `/Differences` naming small capitals outside
  the Adobe Glyph List) converts at 2b and 4 under both shipped profiles, page 1 byte-identical to
  the source's at 300 dpi, veraPDF 1.30.3 passing all four outputs (ADR 3089); ADR 3078's fixture (`pdf-model`'s synthetic
  `cff.otf` under a `TrueType` dictionary) converts at 2b and 4 under `as-shown` and
  `at-least-a-scan`, its page byte-identical to the source's at 300 dpi, veraPDF 1.30.3 passing all
  four outputs.

#### `fonts/cmap-embedded-or-predefined`
#### `fonts/cmap-uses-only-predefined-cmaps`
ISO 19005-2 6.2.11.3.3, ISO 19005-4 6.2.10.3.3 · all six · the first **built** as `preserve` (ADR
1286); the second's `preserve` **cannot be built** and is not offered; under `at-least-a-scan` at 2b
and every part 4 flavour, every page reaching the font is photographed (A1176, ADR 3996)

- **What was built.** `remedy = "preserve"` with `source = "shipped-cmaps"` at the first site:
  `crates/pdf-archive-convert/src/cmaps.rs` writes §9.7.5.3's stream from the published program,
  byte for byte, with Table 118's entries stating what the program states, and the report names
  each CMap embedded. It refuses by name a program that builds on a CMap off the base standard's
  list, one using an operator §9.7.5.4 forbids in an embedded CMap, one that is not `CMapType` 1,
  and a descendant CIDFont whose collection ISO 19005-2 section 6.2.11.3.1 would then find in
  disagreement. **The second site cannot take this answer**: the clause's second paragraph lets a
  CMap reference only the predefined ones, the site reports an embedded CMap that references
  another, and embedding that other one leaves the reference in place, still pointing off the list.
  `source = "shipped-cmaps"` there is a named configuration error.

- **Mitigation** — **`preserve`, and it is new.** The refusal's reasoning is that supplying a CMap
  the file neither embeds nor takes from the predefined set means writing the encoding its producer
  did not. That is true of an *invented* CMap and false of a **published** one: this tree ships all
  239 Adobe predefined CMaps in `data/cmaps/` under BSD-3-Clause (section 10 of the limits document
  of the limits document), so where the file names one of those and the base standard's own list
  does not include it, the CMap can be **embedded from the shipped set**. Nothing is invented — the
  mapping is Adobe's, the same bytes the producer's reader would have used — and the file becomes
  self-contained, which is what the clause is for. A CMap that builds on another through `usecmap`
  is served only where what it builds on is itself on the base standard's list; embedding the chain
  is not an answer, because the embedded CMap would then reference one off the list.
- **By target** — none in kind; both parts state the same rule.
- **From a configuration** — `remedy = "preserve"`, `source = "shipped-cmaps"`, `on-missing =
  "stop"`. The operator needs one fact: a name the shipped set does not hold still refuses, and no
  configuration can conjure the mapping.
- **Departure** — **C**. A composite font whose CMap is neither in the file nor in a published set
  does not determine what its codes select, which is the font half of the format's central promise.

#### `fonts/cid-to-gid-map-present`
ISO 19005-2 6.2.11.3.2, ISO 19005-4 6.2.10.3.2 · all six · **built** (`Stated`) wherever ISO
32000-1 describes the file — every part 2 target, and part 4 for a file labelled PDF 1.7 or
earlier (ADR 2246); **built at the loss `cid-to-gid-map-as-read`** for a part 4 file labelled
2.0, or with no version (ADR 7157); a stated name other than `Identity` **built at the loss
`refused-map-as-drawn`** (`doc/questions/A2370`, ADR 7382); any other value that is neither shape
stays `not-built-yet`

- **Mitigation** — **decided by which edition describes the file.** ISO 32000-1's table gives the
  entry `Identity` as its default; ISO 32000-2's Table 115 requires it and gives none (ADR 0955).
  ADR 0955 read the answer off the target's base document, so part 4 refused every absent entry.
  ADR 2246 reads it off the source instead: ISO 32000-2 §I.2 makes a file's label the version of
  the standard describing it, so a file labelled 1.x said `Identity` by leaving the entry out, and
  a part 4 conversion that relabels it PDF 2.0 writes what it said. At a part 2 target ISO 19005-2
  section 5.1 makes ISO 32000-1 the base document whatever the label. This reader draws an absent
  entry as the identity already, so no glyph moves (`doc/history/1706`'s witnesses).
- **Recorded** — either write is an interpretation `doc/questions/A48` allows on condition that
  the file's own `xmpMM:History` names the clause, so each conversion that writes it adds one
  `converted` entry naming the clauses, the fonts, and which of the two readings it is (ADR 7197); a
  packet that will not take the entry withdraws the write.
- **By target** — the `Stated` rewrite at 2b/2u/2a, and at 4/4f/4e for a 1.x label. At 4/4f/4e
  for a 2.0 label, or none, the absence states no mapping, and this reader draws the font through
  the identity all the same (`pdf_font::composite` reads an absent entry and `Identity` by one
  arm): `Identity` is written as what the window drew, at the loss `cid-to-gid-map-as-read` —
  the producer's silence, which another reader may read otherwise — granted by both shipped
  profiles (ADR 7157; witness `6-2-10-3-2-t01-fail-a` converts under both and passes veraPDF).
  An entry that is present and neither shape is the producer's statement: this reader refuses the
  font over it and draws its text as nothing (ADR 1094), so writing `Identity` would draw glyphs the
  window never drew. Where it is a name, `doc/questions/A2370` writes that nothing instead: the
  substitution embeds a program whose every shown glyph draws no mark, at the dictionary's widths,
  reached by a map stream of its own, at the loss `refused-map-as-drawn`, the producer's value named
  in the report and in `xmpMM:History` — granted by both shipped profiles (ADR 7382; the four
  witnesses Q2370 lists convert under both, pixel-identical, and pass veraPDF). A `CIDFont` written directly into its Type 0
  font's `/DescendantFonts` is in the row's population and is reported at no object (ADR 2413);
  where it was written does not change what its absent entry said, so the same `Stated` rewrite
  writes the entry into the array's element under the same two conditions (ADR 2432). A direct
  `CIDFont` held anywhere else — inside a Type 0 font that is itself direct, or in an array that is
  an object of its own — is still refused by name, and so is the whole row while any finding at no
  object is one `pdf_archive::direct_cid_fonts_stating_no_cid_to_gid_map` does not place.
- **From a configuration** — at a part 4 target with a 2.0 label, `remedy = "supply"` with
  `cid-to-gid = "identity"` is expressible and is the operator asserting that their producer's
  fonts are identity-ordered — which for a subset-embedded TrueType CIDFont is nearly always true
  and is exactly the kind of fact a fleet operator knows.
- **Departure** — none needed for an absent entry, which a rewrite answers at every target; for a
  stated value that is neither shape, **B**, narrowed by the same predicate.

#### `fonts/descendant-fonts-holds-one-cidfont`
ISO 19005-2 6.2.11.2, ISO 19005-4 6.2.10.2 · all six · **built for an `Identity-H` font this reader
draws nothing for** (ADR 3109, `Rewrite::SubstituteFontProgram`, a stated interpretation);
`not-built-yet` elsewhere, refused by name (ADR 2433)

- **The row** — the narrow, implemented half of the general sentence that every font conform to
  the base standard's font clauses, whose remainder (a program against its own format) stays
  `fonts/font-programs-conform-to-their-own-specifications`' `Unchecked` gap. ISO 32000-2
  §9.7.6.1's Table 119 makes a Type 0 font's `/DescendantFonts` a one-element array naming its
  `CIDFont`, and §9.7.4.1's Table 115 makes `CIDFontType0` or `CIDFontType2` the `/Subtype` that
  says a dictionary is one; a missing entry, another shape, or an element that is no such
  dictionary — §7.3.10's null among them, `issue12823.pdf`'s `[ null ]` — fails it.
- **Built** — this reader draws no glyph for such a font and places its codes by its widths alone
  (ADR 1094), which with no `CIDFont` are Table 115's `/DW` default of 1000. The font is given a
  `CIDFontType2` whose program holds glyph 0 and one glyph that draws nothing, restated to that
  width, with `/DW` stating it, a `/CIDToGIDMap` stream sending every CID to the empty glyph and
  `Adobe-Identity-0`; the producer's `/ToUnicode` stays. §9.4.4's spacings and adjustments are the
  graphics state's, so the page draws and places what it did whatever is in force, and an empty
  glyph clips nothing (§9.3.6). The shown CIDs are reported and recorded in `xmpMM:History`, on
  `doc/questions/A48`'s condition; no loss is named.
- **Refused by name** — a font over a `CMap` other than
  `Identity-H`, one whose strings the survey did not keep whole, one this reader draws a glyph of,
  and one whose codes it places at more than one width.
- **By target** — the same at every target.
- **From a configuration** — none needed.
- **Departure** — **C** where it is refused: a font whose codes select nothing is the font half of
  the format's central promise.

#### `fonts/cid-system-info-agrees-with-the-cmap`
ISO 19005-2 6.2.11.3.1, ISO 19005-4 6.2.10.3.1 · all six · **built where this reader reads the
`CIDFont`'s collection for nothing** (ADR 2717, `collection-restated`, a stated interpretation);
`not-built-yet` elsewhere, by the sentence naming the condition that failed

- **Built** — the `CIDFont`'s `/CIDSystemInfo` is restated as its `CMap`'s where the program is
  embedded, the descriptor states no `/FD`, and the two collections are one, or neither is one this
  reader holds a CID to Unicode table (or, set vertically, vertical forms) for. ISO 32000-2
  §9.7.4.2 selects an embedded program's glyphs without the entry and this reader never reads the
  supplement, so no glyph and no extracted character moves; what the paragraphs below call a
  relabelling is a relabelling of a statement nothing consults there. Where the collection *is*
  read, they stand.
- **Built, from the program** — where the collection is read, the `CIDFont` is still restated as
  the `CMap`'s when it embeds a CID-keyed CFF program whose `ROS` names the `CMap`'s registry and
  ordering: §9.7.4.2 has the program identify the collection and the dictionary's entry copied from
  it, so the entry restated is the program's own (ADR 8486). veraPDF's `6-2-11-3-1-t01-fail-a` and
  `-b` convert at 2b; the part 4 pair keep the refusal, their program naming a third collection.
- **Built, the supplement alone** — where the two name one registry and ordering and only the
  `CIDFont`'s supplement is above the `CMap`'s, a predefined `CMap`'s collection read from its
  published program, the descendant is given the `CMap`'s supplement, embedded program or not, and
  under a `Type0` font written directly where the descendant is an object (ADR 3582). Nothing reads
  a `CIDFont`'s supplement, and every CID the `CMap` reaches is in the `CMap`'s own supplement.
- **Mitigation** — **none**, and session 1175 read the clauses against that verdict rather than
  taking it. It holds, and one sentence of it was too strong.
  - **The clause is symmetric where it is about Registry and Ordering** — both parts say "the
    corresponding Registry and Ordering strings in **both** CIDSystemInfo dictionaries shall be
    identical" — so the file does not say which side to move, exactly as this entry said.
  - **And directional where it is about Supplement**: the `CIDFont`'s at most the `CMap`'s, as the
    PDF/A TWG's agreed erratum corrects the printed direction (pdf-issues #77; ADR 3581 makes such
    an erratum the standard). That half has the arithmetic answer above: lowering the descendant's
    number to the `CMap`'s restates a statement nothing reads.
  - **What is too strong is "nothing in the file says which its producer meant".** Often something
    does. §9.7.4.2 makes the CIDFont dictionary's entry a *copy* — "[t]he CIDFont program identifies
    the character collection by a CIDSystemInfo dictionary, which should be copied into the PDF
    CIDFont dictionary" — so a CID-keyed CFF program's own `ROS` is the document's deeper statement
    about the same fact, and an embedded CMap **program** states its own `/CIDSystemInfo` beside its
    stream dictionary's. Correcting a dictionary from the program it describes derives nothing: it
    is the file's own content, and it is the same move ADR 1176 made for a hexadecimal digit.
  - **So the buildable remedy is "correct a dictionary from its program", not "make one match the
    other"**, and it answers only the files where exactly one dictionary disagrees with its own
    program. Where both are faithful copies and the programs genuinely differ, the file uses a CMap
    of one collection with a font of another and no rewrite fixes it without relabelling glyphs —
    which is where this entry's *none* stands unchanged. Not built: it needs a CFF Top DICT `ROS`
    reader and an embedded CMap program's `/CIDSystemInfo`, neither of which this converter has.
- **What this entry used to say about making them agree** — that it relabels every CID — remains
  the reason a `supply` naming a collection is withheld.
- **By target** — none.
- **From a configuration** — `supply` is conceivable — an operator naming the collection they know
  their producer used — but it is the one `supply` that cannot be checked against anything, and a
  wrong answer silently changes every glyph. The catalogue's recommendation is to withhold it.
- **Departure** — **B**, narrowed by a computed predicate that makes it safe: *depart only where the
  CIDFont's program is embedded*. Then the glyphs are in the file and the disagreement is
  bookkeeping; where the font is not embedded, the collection is how a reader finds a substitute,
  and departing is **C**.

#### `fonts/embedded-programs-define-every-glyph-shown`
#### `fonts/no-notdef-glyph-shown`
ISO 19005-2 6.2.11.4.1 and 6.2.11.8, ISO 19005-4 6.2.10.4.1 and 6.2.10.9 · all six · `the-fence`;
**a Type 3 font's half built** as `Mechanical` (ADRs 1942 and 2918)

- **A Type 3 font is not a program.** ISO 32000-2 §9.6.4 keys its glyph procedures by name, so a
  code its encoding names `.notdef` draws the producer's own procedure of that name; the procedure
  is renamed in `/Differences` and `/CharProcs` alike and draws the same marks. The validator
  reports the case since ADR 1942.
- **A Type 3 code with no description** — one its encoding names no glyph for, or whose name
  `/CharProcs` holds no stream for — is reported under section 6.2.11.4.1 / 6.2.10.4.1 since ADR
  2918, and given a procedure `w 0 d0` at the font's `/Widths` entry (`Rewrite::Type3GlyphDescribed`):
  §9.6.4 b) paints nothing for such a code already, so no mark moves and nothing is lost. A named
  code keeps its name; an unnamed one is given `empty` (`empty.1`, … per width) in `/Differences`, a
  name the Adobe Glyph List gives no character. Refused by name: a direct font, an unreadable
  encoding, `/CharProcs` or `/Widths`, a `/Widths` entry that is not a number (a code outside
  `/FirstChar` to `/LastChar` takes Table 110's width of 0, ADR 3110), a name two codes share at two widths,
  and a font the rename or the width restatement also writes. Everything below is about a font that
  carries a program.

- **Mitigation, built for a simple TrueType program** (ADR 2543, `Rewrite::NotdefGlyphGiven`): the
  file carries the program, so the mapping is the producer's; the content stream stays as it is and
  the program is given, for each distinct width among the codes on glyph 0, a copy of glyph 0's own
  outline that the restated `cmap` maps those codes to. The page draws what this reader drew and no
  shown code reaches `.notdef`; nothing is invented, because the outline is the program's (A694
  item 3). A `CIDFontType2`, CFF or Type 1 program keeps the refusal until its glyph map or
  charstrings are written. A code §9.7.6.3 calls invalid under a `Type0` font's own embedded CMap,
  drawn as CID 0, is given a codespace range of its own and sent by a `cidchar` to a fresh CID past
  every CID the collection's `-UCS2` CMap maps, the CMap renamed with it (ADR 3237). A code a
  string ends partway through is shorter than every range its bytes begin, so no such range exists
  for it (ADR 7232). **Under `Identity-H` it is built at the loss `unshown-codes-re-split`**
  (A2379, ADR 7381): the encoding is restated as an embedded CMap with the cut-short byte split out
  of the codespace as a one-byte code of its own, sent to a fresh CID drawing what CID 0 drew, only
  where no string a page shows holds a two-byte code that byte begins; the 256 codes it began no
  longer read as `Identity-H` read them, and `xmpMM:History` names them. Another encoding, or a byte
  a shown code begins, keeps the refusal by name. A CID past 65535
  under a CID-keyed CFF program is refused by name too, since a charset holds 16-bit CIDs (ADR
  7231). An `MMType1` instance's CFF or Type 1 program takes the `Type1` route (ADR 7230). One escape is not a remedy but is worth repeating in the report: where the font is **not** embedded, the limits document's
  section 4.9 substitution applies instead, and `--font <base-font>=<path>` supplying the intended
  face moves the document into that case. **The flag is built** (ADR 1209): the program is the
  operator's, the licence ISO 19005-2 section 6.2.11.4.1 demands is theirs to state, and the report
  and the output's own `xmpMM:History` record whose authority the face was in. **It reaches every
  pairing ISO 32000-2 Table 124 states** (ADRs 1221 and 1222): a bare CFF or a CFF-carrying sfnt
  under a `Type1` dictionary, the second as `/FontFile3` with `/Subtype /OpenType`, and a composite
  font's program into the descendant CIDFont's descriptor, where §9.7.4.2 puts it and where
  §9.7.4.3's `/W` and `/DW` are the advances restated against. What it does not reach is named in
  each refusal: a `glyf`-based face under a `Type1` or `MMType1` dictionary, which Table 124 opens
  no key to at all; a CMap that is not `Identity-H` or `Identity-V`; a CID-keyed program, whose own
  character collection this converter may not copy into `/CIDSystemInfo`; and a `/CIDToGIDMap` the
  producer wrote for a program that was never in the file.
- **The two clauses are not the same shape, and only the remedy is shared.** Section 6.2.11.4.1's
  NOTE 2 exempts a font referenced solely in §9.3.6's text rendering mode 3, because such a font is
  not rendered; section 6.2.11.8 forbids a `.notdef` reference **regardless of text rendering
  mode**, in as many words. So the second binds a population the first does not, and a reading that
  carried the exemption across would under-report. The validator already holds each to its own
  clause.
- **By target** — none.
- **From a configuration** — nothing beyond `--font`, which is `supply` in its oldest form and is
  built (ADR 1209). It is a command-line flag rather than a configuration key deliberately: what
  it states is a licence, and a licence is a fact about one operator's copy of one program rather
  than a policy a team inherits in a file.
- **Departure** — **B**, and the reasoning is worth the space because it is easy to get wrong. This
  is *not* the font-embedding requirement RFC 0007 section 4.7.5 calls kind C. The program **is**
  embedded; it defines `.notdef`; a departed file therefore renders deterministically in twenty
  years, showing the blank or the box the producer's own font supplies. What the clause protects is
  the quality of the producer's mapping, not the file's self-sufficiency. Narrowable by a computed
  predicate — *depart where fewer than N codes reach `.notdef`* — which is what separates a stray
  character from a document whose text is mostly missing.

#### `fonts/charset-lists-every-glyph-in-the-program`
#### `fonts/cidset-lists-every-cid-in-the-program`
ISO 19005-2 6.2.11.4.2 · PDF/A-2b, 2u, 2a · **built** (`Mechanical`, by removal; `crates/pdf-archive-convert/tests/archive/descriptor_sets_removed.rs`)

- **Mitigation** — two lossless routes and the choice between them is the only open part.
  **Recompute** the set from the embedded program, which `pdf_font` already reads; or **remove** the
  entry, which the base standard makes optional and which the clause therefore stops judging. Both
  are mechanical and neither loses anything, because the set is derivable from the program either
  way. **Owed, not optional** in substance. Where the `.notdef` remedy writes a `/CIDToGIDMap`
  stream sending a CID other than 0 to glyph 0, the descriptor it writes states no `/CIDSet`
  (ADR 3239). The check judges a set under a map stream: a CID is present where the stream gives it
  an index the program holds a glyph at, glyph 0 included, by Table 115 and §9.7.6.3 (ADR 3255);
  veraPDF 1.30.3 agrees but for CID 0, which it skips. The check asks both directions: a set
  marking a CID the program does not hold identifies an absent CID as present and fails too, as
  veraPDF fails it, and the same removal answers it (ADR 3265). A `/CharSet` is held both ways too: one naming a glyph the
  program does not define fails, and the same removal answers it (ADR 5949).
- **By target** — part 4 states no such rule and ISO 32000-2's Table 122 deprecates `/CIDSet`
  outright, so a part 4 target wants the entry *gone* rather than corrected. Confirmed **A**.
- **From a configuration** — at most `route = "recompute" | "remove"`, and only because an archive
  may prefer the entry present for its own indexing. Neither costs anything.
- **Departure** — **A**, confirmed, and pointless given two lossless remedies.

#### `fonts/widths-array-covers-character-range`
ISO 19005-2 6.2.11.2, ISO 19005-4 6.2.10.2 · all six · **built** (ADR 2178)

- **Mitigation** — a nonempty short `/Widths` array narrows `/LastChar` to the codes it
  covers; a long array loses the entries past `/LastChar`. Table 109 gives codes outside
  that range `/MissingWidth`, exactly as this reader lays them out. Retained advances
  are unchanged. This is a `Stated` interpretation, recorded in the report and provenance.
- **By target** — the same construction under both parts.
- **From a configuration** — none: no loss is offered in exchange for an invalid count.
- **Remaining refusal** — an empty array may have caused this reader to use substitute
  metrics; inventing widths would require proving those advances separately. Missing
  arrays and invalid byte-code ranges are not claimed checked by this requirement.

#### `fonts/simple-font-states-its-widths`
ISO 19005-2 6.2.11.2, ISO 19005-4 6.2.10.2 · all six · **built** (ADRs 2686, 2687, 2688)

- **Mitigation** — a font a content stream uses that states a `/FontDescriptor` and leaves out
  any of `/FirstChar`, `/LastChar` and `/Widths` is given all three, as the advances this reader
  lays its glyphs out by: for one of the standard 14 names, the published metrics ISO 32000-2
  §9.6.2.1 makes a processor provide when the entries are absent; otherwise `/MissingWidth`. No
  mark moves. This is a `Stated` interpretation, because the source was a dictionary the base
  standard does not admit and another reader may have read it otherwise. A font used only in
  §9.3.6's rendering mode 3 that states no descriptor, which 6.2.11.4.1's NOTE 2 exempts from
  embedding, is given the three and a descriptor with no program, every Table 120 value read off
  the face this reader substitutes for it, and proved to advance and read every code as before
  (ADR 2688); the same `Stated` interpretation, since nothing is painted.
- **By target** — part 2 lets a `Type1` font under one of the fourteen names leave out all four
  entries (ISO 32000-1 Table 111); part 4 lets none (ISO 32000-2 Table 109). A drawn font with no
  descriptor is the embedding route's either way, which writes all four.
- **From a configuration** — none: no loss is offered.
- **Remaining refusal** — a font written directly inside another object, or one this reader
  cannot load, is refused by name; so is a mode 3 font with no `/BaseFont` name, no shipped face
  that answers it, or a descriptor that would change an advance or a code's text.

#### `fonts/vertical-metrics-agree-with-the-program`
ISO 19005-4 6.2.10.5 · PDF/A-4, 4f, 4e · **built in session 976** (`Mechanical`) · corrected in
sessions 962, 966 and 976

- **Mitigation** — the limits document's section 4.9 restatement in the other writing direction,
  **and this entry had the direction backwards** (ADR 0965). It proposed restating `/DW2` and `/W2`
  from the embedded program, "on the same argument that already justifies the horizontal case" — and
  the horizontal case restates the **program**, for the reason that makes the other direction
  unsafe: §9.2.4 makes the font dictionary's numbers what positions a glyph without looking inside
  the program, and §9.7.4.3 gives `/DW2` and `/W2` that role going down the page, so restating them
  moves every glyph on a vertical line. Restating the program's `vmtx` moves nothing.

  **And §9.9.1 says so outright, which is stronger than the inference above and was not found when
  this entry was corrected:** "The "vhea" and "vmtx" tables that specify vertical metrics shall
  never be used by a PDF processor. The only way to specify vertical metrics in PDF shall be by
  means of the DW2 and W2 entries in a CIDFont dictionary." So the direction is not a judgement
  about which side is authoritative — the standard forbids a processor from reading the program's
  side at all. Rewriting `vmtx` to agree with `/DW2` and `/W2` changes nothing any conforming
  processor does, by the clause's own words, and rewriting the dictionary to agree with `vmtx`
  would move marks on the authority of a table the standard says shall never be used.

  **It also says what this PDF/A requirement is *for*, which the entry never asked.** If no
  processor may read `vmtx`, the requirement cannot be about rendering: it is about the archive
  being internally consistent for a reader that is not this one — the same motive as `/CIDSet` and
  `/CharSet`, and the reason those two are deprecated rather than tightened. Worth carrying,
  because it predicts which way *every* agree-with-the-program row should be rewritten.

  **And the sentence *before* §9.9.1's answers a question this entry never asked either.** The
  paragraph above it lists the TrueType tables that "shall always be present if present in the
  original TrueType font program" — `head`, `hhea`, `loca`, `maxp`, `cvt `, `prep`, `glyf`,
  `hmtx`, `fpgm` — and `vhea` and `vmtx` are **not** among them. So the standard declines to
  require their preservation in the sentence before it forbids their use, which makes **removing
  them as lossless as restating them**: this row has the same two routes `/CIDSet` and `/CharSet`
  have. The route taken is *restate*, and for the opposite of the usual reason — removal is the
  **harder** build, a directory record cannot be dropped without rebuilding the directory, while
  an advance already has a field to be written in.

  **Built in session 976** (ADR 0988), and the entry was wrong a third time on the way: it said
  the row waits on `pdf_font::restate`, "which rewrites an sfnt's `hmtx` and nothing vertical".
  That is true of the module's subject and false of its code — `restate.rs` owns the units and the
  tolerance, and the byte surgery is `sfnt.rs`'s, which the round did not hold. What came of the
  constraint is a *better* rewrite: `with_vertical_advances` overwrites the advance field where it
  already is, changing no offset, no length and no outline, and adjusts the two checksums the edit
  invalidates by an exactly computed delta rather than recomputing them — so a program whose
  producer's checksums were already wrong keeps precisely the error it arrived with.
  **What is refused by name** is a glyph in the `vmtx` tail past `numOfLongVerMetrics`, whose
  advance the table states only by inheritance: giving it one of its own means lengthening the
  table and restating every other glyph in the tail with it, and none of those was asked for.
- **By target** — part 2 states no vertical rule (confirmed **A**), so a PDF/A-2 target converts
  unchanged — and that is enforced rather than assumed: the rewrite is its own `Rewrite`, so
  `wanted_by` can ask whether a *failed* requirement called for it.
- **From a configuration** — nothing.
- **Departure** — **A**, and unnecessary.

#### `fonts/type3-glyph-procedures-state-their-width`
ISO 19005-4 6.2.10.5 · PDF/A-4, 4f, 4e · **built in session 2045**, `discard` at
`type3-width-as-drawn`

- **Mitigation** — `discard`: the first operand of the procedure's `d0` or `d1` is written as the
  font's `/Widths` entry, which ISO 32000-2's Table 111 requires it to be "consistent with", and
  nothing else in the procedure changes. §9.2.4 makes `/Widths` what positions every glyph, so the
  page draws as it did; the producer's operand is the loss, kept in `xmpMM:History` and the report.
  A procedure two fonts reach at two widths is copied for the second and that font's `/CharProcs`
  names the copy; one font reaching one procedure at two widths keeps the refusal (ADR 2907, opening
  ADR 0816's fence for this one operand on the owner's word, `doc/questions/A865`).
- **By target** — part 2 states no such rule (confirmed **A**).
- **From a configuration** — `[site."fonts/type3-glyph-procedures-state-their-width"]` with
  `remedy = "discard"`, which `as-shown` and `at-least-a-scan` carry; `state-every-loss` answers
  `try = ["append-statement", "discard"]` and lists each width written on its appended page — font,
  glyph, procedure, the producer's operand and the width written (ADR 2917) — and `refuse-any-loss`
  stops. ADR 2847's photograph is left to a caller's plan that grants `page-as-image` and not this
  loss.
- **Departure** — **B**, and safe, as before: a departed file lays out exactly as it does today.

#### `fonts/non-symbolic-truetype-uses-a-standard-encoding`
#### `fonts/symbolic-truetype-states-no-encoding`
ISO 19005-2 6.2.11.6, ISO 19005-4 6.2.10.6 · all six · **built in session 962**

- **The characters the encoding names** — an encoding written here names a character for every code, and equal glyphs do not make
  the names the file's. Where they are not, a `/ToUnicode` beside it says what the file says, U+FFFD where it says nothing, under every
  profile and at no loss. The encoding alone states text nobody wrote; making the font symbolic, redrawing it, a picture and a refusal
  each cost more (ADR 10272).
- **A character this reader counted on to**, past the last code §9.10.3 defines of a range (ADR 10218), stays where the encoding
  names no character for its code. Where the encoding names one, that name would answer first: at 2b and part 4 the font is made
  symbolic instead, which keeps its map and its count. At Levels U and A a symbolic font owes a character for each code shown, so
  the code is U+FFFD at the loss `unknown-character` (ADR 10302).
- **Mitigation** — the failing entry is in the font dictionary rather than the program, so no fence
  stands in the way: write `WinAnsiEncoding` or `MacRomanEncoding`, or take the symbolic font's
  `/Encoding` away. What made it unbuilt rather than easy is that §9.6.5.4 makes the encoding
  decide which `cmap` subtable a code is looked up through, so the rewrite owes a **proof, per font
  and per code used**, that the program's own tables already agree. **That proof is now made, by
  loading the font twice** — once as the file states it and once as it would be written, comparing
  the glyph every shown code reaches (ADR 0965). A font whose program the file does not carry, or
  whose shown strings outran the survey's budget, is refused instead — unless no content stream
  shows a code in it (a form's `/DR` face nobody typed in), where there is nothing to compare and
  the entry goes without a program (ADR 4854); at levels A and U, where that entry was what
  exempted the font from section 6.2.11.7.2's `/ToUnicode`, the map is written from the encoding
  removed, which no referenced code can contradict because none is referenced (ADR 4917). A shown
  font whose removal ends that exemption — by this rewrite, or by the restatement of its program's
  `cmap` that makes it symbolic (ADR 2520) — is given the map the same encoding states by §9.10.2's
  second method, the reading the source's text was already taken by, over every code it shows; a
  shown code whose name resolves to no character leaves the map unwritten and the output's own check
  refusing (ADR 5038). The
  *per code used* half of this entry turned out to be load-bearing rather than a convenience: over all 256 codes,
  `StandardEncoding` and `WinAnsiEncoding` reach different glyphs at 80 of them in a full Latin
  face, so a proof over the whole domain would never once have fired.
- **By target** — none.
- **From a configuration** — nothing, deliberately. An operator authorising *"write WinAnsiEncoding
  anyway"* would be authorising moved glyphs they cannot see.
- **Departure** — **B**. The program plus the dictionary still determine what is drawn; the rule
  exists so that the standard's own lookup procedure reaches the glyph without a reader's heuristic.
  Narrowable by a computed predicate: *depart where every code used resolves to the same glyph under
  the file's encoding as under the standard's procedure* — which is the same proof the rewrite
  needs, used to justify leaving the file alone instead of changing it.

#### `fonts/non-symbolic-truetype-program-maps-every-code`
#### `fonts/non-symbolic-truetype-differences-are-listed-names`
#### `fonts/non-symbolic-truetype-differences-need-the-unicode-cmap`
#### `fonts/symbolic-truetype-program-has-a-usable-cmap`
ISO 19005-2 6.2.11.6, ISO 19005-4 6.2.10.6 · all six · **built** as `Stated` (ADR 2520, answering
`doc/questions/A694` item 3 under A48)

- **What was built.** The font becomes the symbolic font ISO 32000-2 §9.6.5.4 describes: its
  descriptor states Symbolic and not Nonsymbolic, its dictionary states no `/Encoding`, and its
  program's `cmap` is replaced by two subtables, Macintosh Roman (1, 0) mapping each code to the
  glyph this reader drew and Microsoft Symbol (3, 0) mapping 0xF000 plus the code to the same glyph.
  The glyph outlines, the metrics and every other table are the producer's bytes (§9.6.5.4's NOTE 1:
  "a TrueType/OpenType font program to be used in a PDF file could need modification to conform to
  these guidelines"). A new descriptor and a new program are added and the font names them; the
  old two are referenced by nothing and the rewritten file does not carry them. The font is reloaded from the objects as they will be
  written and every one of its 256 codes has to reach the glyph it reached, by the subclause's own
  steps and through none of the mappings it leaves to a processor; a code that reached glyph 0 is
  left out of the table and held to reaching no other glyph. Where the checker named only a prefix
  of the fonts that fail, or a font is not an embedded TrueType program under a descriptor of its
  own, the refusal stays with the sentence that says so. A font whose program the window refused
  and drew from a substitute (ADR 2870) is restated over the face the substitution embeds for it,
  the font loaded as the window loads it (ADR 3326).
- **Cost, stated in the report** (`TRUETYPE_CMAP_REINTERPRETS`): the file now asserts the route this
  reader took; a reader that chose another mapping drew another glyph before and draws this one now,
  and the encoding's glyph names no longer say which character a code is, so extracted text comes
  from `/ToUnicode` where the font has one.
- **By target** — none.
- **From a configuration** — nothing to choose: the row is `Stated`, and the rewrite is carried out
  whenever the proof passes.
- **Departure** — **B** for the three narrower rules (a glyph is still reached, by another route),
  and the same computed predicate as above makes them safe. The fourth,
  `symbolic-truetype-program-has-a-usable-cmap`, is the one where the lookup may reach nothing at
  all, and that is **C**.
- **The three neighbouring rows** (`truetype-codes-reach-glyphs-by-the-standard-route`,
  `symbolic-truetype-states-no-encoding`, `non-symbolic-truetype-uses-a-standard-encoding`) keep
  their own narrower rewrites and proofs, and a font that fails one of them is restated by this
  rewrite as the row's second answer (`Answer::OrStated`, ADR 2520). The restatement
  is written into the file's `xmpMM:History` naming the clause (`doc/questions/A48`), is bounded by
  32 MiB of copied program a conversion, and is not prepared for a file another requirement
  refuses by name.
- **A font the refiling writes as `Type1`** (ADR 3089) — a simple `TrueType` dictionary over a
  name-keyed CFF-flavoured program, which `fonts/font-programs-filed-by-their-format` retypes (ADR
  3078) — leaves the population of all seven TrueType rows of this subclause, which bind TrueType
  fonts alone. Their findings at it are taken out of the report their preparations read, so no
  TrueType rewrite reaches it, and a row that failed at no other font takes the refiling's
  decision: `Mechanical`, losing nothing, or the refiling's refusal. `issue215` is the witness.
- **A font a photograph takes out of the file** (ADR 3193) — a font whose every route ran through
  the resources of pages the conversion photographs (ADR 2394) is in no object of the output, and
  the subclause binds the fonts a file holds. The restatement passes over it, and a row of the seven
  that failed at no other font takes the photograph's decision at the losses the photograph already
  takes. A page tree node whose every page is photographed is written without its `/Resources`,
  which no page inherits any longer (ISO 32000-2 §7.7.3.4), so a font that node named goes too.
  `issue20489`, `issue13316_reduced` and `sample_fonts_solidconvertor` are the witnesses.

#### `fonts/truetype-codes-reach-glyphs-by-the-standard-route`
ISO 19005-2 6.2.11.6, ISO 19005-4 6.2.10.6 · all six · **built** as `Stated` for a non-symbolic
font (ADR 1942)

- **What was built.** Where the file's own `/ToUnicode` states the code's one character and the
  program's (3, 1) subtable maps it to the glyph this reader drew (ADR 1943), the encoding's
  `/Differences` names that character's Adobe Glyph List name, so the base standard's route
  reaches the same glyph; the font is reloaded and every shown code proved. The program is not
  touched, and the `cmap` restatement above is the other route to the same glyphs, taken by
  the four rows that name the program. A symbolic font, a code the `/ToUnicode` does not state,
  or a failed proof keeps the refusal.
- **Mitigation** — beyond that, **none**, for the reasons above.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — **C**, and it is the requirement that states the promise directly: a file whose
  codes reach glyphs only through a mapping the reader invents is a file whose appearance depends on
  the reader. Departing from it is departing from the format.

#### `fonts/embedded-cmap-states-its-own-write-mode`
ISO 19005-2 6.2.11.3.3, ISO 19005-4 6.2.10.3.3 · all six · **built** as `supply` (ADR 1286)

- **What was built.** `write-mode = "program"` writes the program's value into the stream
  dictionary; `write-mode = "stream"` replaces the digit of the program's own `/WMode … def` with
  the dictionary's, and refuses a program stating no entry, since giving it one would be CMap syntax
  this converter composed. Each CMap is reported and recorded as the operator's statement.

- **Mitigation** — `supply` (section 0.2). The stream's `/WMode` and the CMap program's own write
  mode disagree, and between them they decide whether the text runs down the page or across it. The
  converter cannot choose; a person looking at one rendered page can, in a second. The file does not
  choose either: Table 118 makes the entry a copy of the program's value and §9.7.4.3 has the entry
  select vertical writing, and no third statement of the mode is in the witnesses (ADR 8487).
- **By target** — none.
- **From a configuration** — `remedy = "supply"` with `write-mode = "stream" | "program"`. An
  archive of vertical Japanese text can answer this once for a whole producer's output, which is
  exactly the owner's question having a good answer.
- **Departure** — **B**, and weak: departing leaves both statements in the file and every reader
  choosing for itself, which is the ambiguity the clause removes. Prefer `supply`.

#### `fonts/to-unicode-values-are-usable`
ISO 19005-2 6.2.11.7.2, ISO 19005-4 6.2.10.7 · PDF/A-2u, 2a, 4, 4f, 4e · **built** as a mechanical
rewrite

- **Mitigation** — §9.10.2's second method, the glyph name through the Adobe Glyph List, derives a
  `CMap` over the shown codes of a simple font and keeps every usable value the producer stated
  (ADR 1115). Where nothing derives — a composite font, whose CID names no character, or a private
  glyph name — the producer's own `CMap` is restated without the statements of U+0000, U+FEFF and
  U+FFFE, a span split around the value it passed through, every other byte kept and the rewrite
  proved code by code (ADR 2294). The code is left unmapped, which part 4 admits outright, its
  mapping being a recommendation there; part 2 at Level U and A admits it only where no content
  stream showed the code.
- **Where the file states no character** for a shown code — a name no list maps, a code reaching
  its glyph by no name, a composite font's CID — the embedded program's own Unicode `cmap` subtable is read next. What is
  left after it, §9.10.2 says no method determines. Six mitigations, of which the profiles choose (ADR 10021):
  1. **U+FFFD for each such code**, the loss `unknown-character`: the page, its font and every stated character stay. Built;
     taken by `at-least-a-scan`, `as-shown` and `state-every-loss`.
  2. **The page as its picture**, U+FFFD under it for each such code: the last step of the two that take pictures. Built.
  3. **`--or-else-to 2b`**: everything but the level asked for. Built (ADR 2499); what the four other profiles point to.
  4. **One private-use character for each code**: equal codes stay equal; it means nothing outside the file. Not built.
  5. **A table the operator supplies**: everything, where somebody knows the characters. Not built.
  6. **This viewer's guess**: it reads afterwards as the producer's word (ADR 10001). Refused.
- **At part 4, codes past the last one a range defines** (§9.10.3), for which this reader counts on (ADR 10218): the map
  written again keeps the range to the producer's own end, so they read as before (ADR 10278). Where no defined code is left to
  begin from, the character is the loss `unknown-character` there too, said in the report, on the statement page and in the
  file's history (ADR 10279).
  A font redrawn keeps the counts by the same map, and where it cannot takes the same loss (ADR 10302).
- **By target** — 2b states no Unicode rule.
- **From a configuration** — nothing: the removal states nothing about any character.
- **Witnesses** — 26 of the 32 pdf.js documents part 4 refused on it convert, page 1 within one
  level of the source; veraPDF passes 21 and fails five on a descendant font program
  (6.2.10.4.1): a program filed under a key or name its bytes are not, which
  `fonts/font-programs-filed-by-their-format` now refiles or refuses, or a TrueType collection,
  whose named face it writes out (ADRs 2307, 2327, 2343).

#### `fonts/actual-text-covers-private-use-characters`
ISO 19005-2 6.2.11.7.3 · PDF/A-2a · today `the-fence`

- **Mitigation** — **none.** An `/ActualText` entry covers a span of a content stream, so writing
  one means deciding where inside the producer's page the span begins and ends, and what a Private
  Use character was for. That is the evidence Level A exists to require. Nor does a file state
  it elsewhere (ADR 8469, read over the 19 witnesses): the `/ToUnicode` is the private value
  itself, `/Alt` is a description §14.9.4 NOTE 2 sets apart, the glyph names are absent or map
  into the Private Use Area themselves, and U+F0xx locates a glyph without saying what it means.
- **By target** — **the answer is a retarget, not a departure**: 2b and 2u do not state this rule,
  and neither does part 4. A document with Private Use characters and no `/ActualText` is a PDF/A-2u
  document today.
- **From a configuration** — `supply` is imaginable — a mapping table from the private code points
  to text — and it is the one case where an operator genuinely may know, because a private-use font
  belongs to somebody. It needs the span located, which is content-stream work, so it is not
  available at this fence and should not be promised.
- **Departure** — **C at Level A**, because the level's whole subject is the text the glyphs stand
  for. Confirmed **A** as a census candidate, and that is the honest route: take 2u.

#### `fonts/actual-text-states-no-private-use`
ISO 19005-4 6.2.10.8 · PDF/A-4, 4f, 4e · **built** where an object states it (ADR 2889)

- **Mitigation** — `discard`, the loss `actual-text-private-use`: the entry goes and the content is
  read as its own text. A Private Use value spells nothing to a reader without the producer's private
  agreement (ISO 32000-2 §14.9.4 asks for text "equivalent to what a person would see"), so the
  statement lost is one no standard reader could read; changing the value is `A48`'s forbidden half.
  Both shipped profiles authorise it, and the report names each object and its value; `state-every-loss`
  lists them on its appended statement page (ADR 2892). An entry inline
  in a `BDC` operand is the content stream's, and its page the photograph's.
- **By target** — part 2 states no such rule (confirmed **A**).
- **From a configuration** — `remedy = "discard"`, with a cost sentence an operator will understand:
  *text extraction of that span stops working*.
- **Departure** — **B**. A Private Use character inside `/ActualText` is a worse answer than a
  proper one and a much better answer than nothing; a departed file extracts to the same text it
  does today.

---

## 6. Annotations

#### `annotations/subtype-defined-in-iso-32000-1` (PDF/A-2)
#### `annotations/subtype-defined-in-iso-32000-2` (part 4)
ISO 19005-2 6.3.1, ISO 19005-4 6.3.1 · **two of the four built** (ADR 1099)

- **Mitigation** — section 3.2 of the limits document says removal is the only option. **It is the
  only option for the *annotation*, and not for what the annotation carried**, and separating those
  two is the finding:
  - `discard` the annotation, which is the limits document's section 3.2 Ask and stays the default.
    **Built**: `--authorise forbidden-annotation`, the report naming each annotation, its page and
    whether it drew anything;
  - `preserve` its **normal appearance**, which is content the producer wrote, by appending it as a
    page. **Built**: `remedy = "preserve"`, `placement = "append"`, the producer's stream invoked
    under §12.5.5's own matrix on a page stating the source page's boxes, so no placement choice is
    this program's. Re-badging it as a `Stamp` remains fenced — that invents an annotation. An
    annotation with no `/AP` that this viewer draws (a `Sound`'s icon) keeps that drawing, named as
    this viewer's (ADR 9871); a movie's `/Poster true` is a picture out of the movie, which no page
    here holds, and takes the row's second step; one the window
    draws nothing for — no `/Subtype` (ADR 3359), a `Screen`, `3D`, or a `Movie` stating no poster
    (ADR 8470) — is removed with no page, since there is nothing of it to keep. The marks go back onto the page they came off where nothing forbids it
    (`doc/questions/A65`, ADRs 1120 and 1123). A **tagged** document is refused a structure type for
    the marks: ISO 32000-2 §14.8.2.2.1 puts the producer's real content in the structure tree,
    Table 355 makes a structure type required, and what an appearance *is* semantically is a fact
    only its producer held (ADR 1163 section 6). **Built in session 2202** instead, at PDF/A-2b and
    every PDF/A-4 flavour: the marks go on an appended page — never back onto the producer's
    tagged page — enclosed as §14.8.2.2.2's generic artifact (`/Artifact BMC … EMC`), outside the
    tree, the loss **`tagging-of-preserved-marks`**, named per page in the report and in
    `xmpMM:History`; a profile takes it with `[profile] tagging-of-preserved-marks = "discard"`
    (`as-shown` and `at-least-a-scan` do, the second since `doc/questions/A2596`, ADR 9358), or with
    `"append-statement"`, which also lists each annotation on the statement page by its object,
    subtype and page (`state-every-loss` does, ADR 3518). Where the marks are an embedded
    PDF's, converted by its own run before its pages are drawn, the outer report and history name
    that run's losses on the attachment (ADR 3517). Level U takes the loss as Level B does; Level A
    keeps the refusal (`doc/questions/A1011`, `A1023`, ADRs 3509, 9871). An operator who knows the type is the
    `supply` this site does not have yet. **The outcome is per annotation** (ADR 8942): `on-failure =
    "discard"`, or `try = ["preserve:append", "discard"]`, removes an annotation whose marks no page
    can carry — a poster taken from the movie file, a tagged document without the loss above — named in the report's line for it
    and in `xmpMM:History`, and every other annotation's marks are kept; the row then grants
    `forbidden-annotation` as `discard` does, so section 6.3.3's appearance row for the same
    annotation is answered by the same removal. `at-least-a-scan` and `as-shown` answer all four rows so, and
    `state-every-loss` with `append-statement`, which lists the annotation on the appended page; at 2a
    `as-shown` refuses instead;
  - `picture:page`, between those two steps in a `try` list: where the appearance itself holds what the target
    forbids, or no appended page can be written, the page is kept as a picture drawn with the
    annotation's marks. The page loses its text; the marks stay where the window had them. All three
    profiles take it, at 2b and every part 4 flavour (ADR 9871);
  - `preserve` the **media stream** of a `Screen`, `Movie` or `Sound` annotation by attaching it,
    which 4f and 4e allow for any file type. The sound is then in the archive, as a file, instead of
    being deleted. **Not built**;
  - `derive` a poster frame, key frames or a transcript through a declared tool, which is the
    owner's own example and is never a default. **Not built**.
- **By target** — differs in kind three ways. Part 2 forbids `3D`, `Sound`, `Screen` and `Movie`;
  part 4 forbids only the last three; **4e admits `3D` and `RichMedia` and 4f admits
  `FileAttachment`**, so for those subtypes the target is the shorter route and the report should
  say so rather than offering a remedy. The attach-the-media answer exists only at 4f and 4e.
- **From a configuration** — `remedy = "discard"` is the base; `preserve = ["appearance", "media"]`
  and `derive = { tool = "movie-poster", placement = "append" }` are the additions. The operator
  needs two sentences: *the annotation is gone from the page* and, where a page was appended, *the
  document has more pages than the original*.
- **Departure** — **B**. A `Screen` annotation in an archive is inert for a reader that does not
  play it; the file still renders. What it is not is *self-contained in meaning*, which is why the
  standard excludes it — and an operator who knows their archive never plays media can reasonably
  say so. Narrowable declaratively and well: `subtypes = ["Screen"]`.

#### `annotations/three-dimensional-only-in-engineering-files` (PDF/A-4, 4f)
#### `annotations/file-attachment-only-in-embedded-file-files` (PDF/A-4, 4e)
ISO 19005-4 6.3.1 · today **built** for `3D` and `RichMedia`, and for `FileAttachment` (ADR 2067 section 4)

- **Built for `3D` and `RichMedia`** (ADR 2051 section 4): outside PDF/A-4e the subtype is one the
  target does not admit, so the site is the two subtype rows' loss exactly — `Loss::ForbiddenAnnotation`,
  `Rewrite::ForbiddenAnnotationRemoved`, one removal over both populations
  (`pdf_archive::annotations_outside_the_engineering_flavour`), the artwork leaving with the
  annotation and the sentence naming PDF/A-4e as the target that keeps it. `remedy = "preserve"`,
  `placement = "append"` keeps the poster the producer drew, as at the subtype rows (ADR 1123);
  `keep-everything` and `as-shown` answer it so, `at-least-a-scan` too with `on-failure = "discard"`
  for an annotation whose marks no page can carry (ADR 8942).
- **Built for `FileAttachment`** (ADR 2067 section 4): at PDF/A-4 and PDF/A-4e the annotation goes
  in the same removal and under the same authorisation, and the file specification its `/FS` names
  is filed in the `/EmbeddedFiles` tree under its own `/UF` or `/F`, so the paperclip goes and the
  file stays — the entry below's answer, and `keep-attachment = true` is that construction rather
  than a choice (`false` is refused by name). The appended page of ADR 1014 is not needed for the
  file: the target holds an embedded file where it is, and only the icon's marks need a page, which
  `preserve` with `placement = "append"` keeps as at the subtype rows (`as-shown`,
  `keep-everything`, and `at-least-a-scan` with its per-annotation `discard`, ADR 8942). At plain PDF/A-4 the kept file is still held to section 6.9's
  PDF/A-attachment rule, which is that row's question and was already asked of the input.

- **Mitigation** — `discard` the annotation, **and keep what it pointed at wherever the target
  allows**. The `FileAttachment` case is the one worth stating: at plain PDF/A-4 the *annotation* is
  forbidden but the **embedded file is not**, provided it is itself a conforming PDF/A (ISO 19005-4
  6.9). So dropping the annotation and leaving the file in the name tree keeps the attachment and
  loses only the on-page marker — which the limits document's section 3.2 sentence *"the media
  stream goes too"* does not apply to and nobody had separated out.
- **By target** — both requirements exist only because another flavour admits the subtype, so the
  first answer is always *use that flavour*. Confirmed **A**, and this is the pattern section 1.1
  warns about in reverse: here the relaxation is real and is the point of the requirement.
- **From a configuration** — `remedy = "discard"`, `keep-attachment = true`. One sentence: *the
  paperclip disappears; the file is still in the document*.
- **Departure** — **B** for `FileAttachment` at plain 4 — the annotation is a marker, and a file
  that keeps it is still an archive. **C** for `3D` outside 4e, because the flavour exists precisely
  to say which files may carry 3D, and departing from it makes the flavour meaningless.

#### `annotations/three-dimensional-stream-format`
ISO 19005-4 Annex B.2.2 · PDF/A-4e · today `not-this-target`

- **Mitigation** — three, and the census's `not-this-target` undersells it. `derive`: transcode the
  3D artwork to PRC or U3D with a declared tool, which is a real class of program an engineering
  archive already owns. `preserve`: attach the original 3D stream as an embedded file, which Annex B
  admits for any type — the artwork survives in the archive in its own format even though the
  annotation cannot show it. `discard`: remove the annotation and target plain PDF/A-4.
- **By target** — 4e only, by construction.
- **From a configuration** — `remedy = "derive"`, `tool = "3d-transcode"`, `on-failure =
  "preserve"`, which is the fallback chain `doc/rfc/0007` section 7 question 4 asks about and is a
  good argument for allowing one. The operator must understand that a transcoded model is **not**
  the model that went in — geometry converters approximate — and that `xmpMM:History` will say so.
- **Departure** — **C**. A 3D stream in a format the part does not name is content no conforming
  processor can render, which is the format's promise failing.

#### `annotations/printable-and-visible`
ISO 19005-2 6.3.2, ISO 19005-4 6.3.2 · all six · **the `discard` built** (ADR 1234) and **the
`preserve` built** (ADR 1285)

- **What `preserve` does.** The annotation stays on its page and its `/F` becomes
  `pdf_archive::flags_permitting`'s value — Print set, the four forbidden bits clear, every other
  bit of Table 167 the producer's. The word takes no other key, and the report names every
  annotation shown with the flags it had and has.

- **Per-object flag shapes** (ADRs 2210–2211). `as-shown` discards `hidden-at-rest`
  and preserves `visible-nonprinting` within one document. The first is Hidden or
  NoView with Invisible clear, whatever ToggleNoView says; the second lacks Print with all
  four forbidden flags clear. Shape rows accept only stop/discard/preserve with
  on-failure stop. Typed answers survive until preparation without granting a
  site-wide loss. A third shape, `hidden-on-hover` (ToggleNoView with NoView clear, so drawn at
  rest, whether it prints or not, ADR 9872), is answered `preserve` by both shipped profiles: the bit is cleared and the
  loss of the hiding under the pointer is named per annotation in the report and in
  `xmpMM:History` (A2551, ADR 8677); a profile naming only that shape keeps its site-wide answer
  for the rest. A fourth, `hidden-on-screen` (NoView and Print set, Hidden and Invisible clear, so
  printed and kept off the screen), is answered `preserve` by both as well: NoView is cleared and the
  loss named the same two ways (A2683, ADR 9848). Beside a site-wide `discard`, which
  `at-least-a-scan` states, the flags no shape names leave by that removal; beside a site that stops
  they refuse, and so do discarded widgets. Beside a row that states its loss, as
  `state-every-loss` has it, the appended page lists what the row removed and nothing a shape kept
  (ADR 9872).
  Closed reciprocal hidden markup/Popup pairs may leave together only with independent
  discard answers, once-only same-page membership and no extra relationships
  (ADRs 2218–2219); other linked structures remain refused. The writer unlinks Annots;
  surviving external references retain the original pair dictionaries.

- **What was built.** `--authorise hidden-annotation`, `Loss::HiddenAnnotation` and
  `Rewrite::HiddenAnnotationRemoved`: the annotation goes out of its page's `/Annots` array, its
  popup with it, by the act the subtype rows are answered with. The population is
  `pdf_archive::annotations_the_flags_forbid`, which is the requirement's own predicate read as a
  population, and the report names each annotation, its page, its subtype, whether it drew a mark
  and the `/F` its producer wrote. An annotation written directly into the array refuses the
  document by name, as the subtype removal does.
- **Mitigation** — the limits document's section 3.7 offers two futures, and both are real remedies
  rather than one being a fallback: `preserve` the annotation by clearing the hidden flags so it
  becomes visible and printable, or `discard` it. Section 3.7 of the limits document makes removal
  the default of the two because a hidden annotation was hidden on purpose, and that is the half
  built first. `preserve` here is not a placement — nothing is kept anywhere else — so the word
  alone is the mechanism. The other half already built is the smaller one —
  an annotation stating no `/F` at all, where `--authorise annotation-printing` writes bit 3.
  **Without a profile that annotation is not given Print**, by the owner's word (`doc/questions/
  A448`, which adopts the question's own recommendation to keep it as it is): a run that states no policy does not decide what a
  document says about paper, so the site asks for the authorisation, the three keeping profiles
  answer it with `preserve`, and `refuse-any-loss` stops. **Where every such annotation makes no
  mark the row decides itself**: a `Link` stating no appearance dictionary whose border Table 166
  or Table 168 makes a width of 0, or whose `/C` is the empty array, prints nothing with Print set
  or clear, so writing bit 3 loses nothing and the rewrite is mechanical with no profile at all,
  `refuse-any-loss` included, the report saying why beside it (`doc/questions/A2079`, ADRs 4853
  and 5013). A configured answer does not reach that case — a profile answers refusals, and a
  `try = ["append-statement", "discard"]` would remove a link the rewrite keeps whole. **At a part
  4 target the same holds where no flagless annotation states an appearance dictionary**: ISO
  32000-2 Table 167 says the Print flag of an annotation with no appearance stream "shall be
  ignored", so writing it changes nothing the base standard says about paper (`doc/questions/
  A2235`, ADR 6198); ISO 32000-1's Table 165, part 2's base, has no such sentence. Elsewhere, where
  one flagless annotation may mark, A448 stands and the loss is asked for.
- **By target** — none.
- **From a configuration** — this is the profile question `doc/rfc/0007` section 5a.1 is built
  around, and the flag shapes answer it: what the window shows at rest is kept with the flags the
  target requires, and what it hides goes. An archive that wants everything says
  `remedy = "preserve"` at the site and gets a document with its hidden comments visible on the
  page; one that wants none of them says `remedy = "discard"` there.
- **Departure** — **B**, narrowable declaratively by flag: `flags = ["NoView"]` departs for an
  annotation meant for print only, which is a real production shape, while leaving `Hidden`
  enforced.

#### `annotations/appearance-dictionary-holds-only-normal`
ISO 19005-2 6.3.3, ISO 19005-4 6.3.3 · all six · **the `discard` built** (ADR 1234)

- **What was built.** `--authorise appearance-states`, `Loss::AppearanceStates` and
  `Rewrite::ExtraAppearanceStatesRemoved`: the `/AP` is rewritten to hold `/N` alone. §12.5.5's
  Table 170 gives `/R` and `/D` the default *the value of the N entry*, so a reader draws the
  normal appearance where it drew the producer's — which is also why an appearance dictionary
  stating no `/N` refuses the document by name instead: there is nothing there to fall back to.
- **Mitigation** — `discard` the `/R` and `/D` entries. What goes is what §12.5.5 has a reader draw
  while the pointer is over the annotation or the mouse button is down — interaction states, which
  no printed page ever carried and no archive reader will trigger. It is the cheapest authorised
  loss in the catalogue. Attaching the streams at 4f or 4e is not built, and by the owner's A2608
  is not to be: `keep-everything` answers the row with `stop` at all six targets, 4f and 4e included.
- **By target** — none.
- **From a configuration** — `remedy = "discard"`. One sentence, and the operator will not hesitate:
  *the document loses its hover and pressed appearances*.
- **Departure** — **B**, and equally cheap in the other direction: a file that keeps `/R` and `/D`
  renders identically and archives fine. This is a good example of a requirement where both the
  remedy and the departure are nearly free, which is itself worth reporting to an operator.

#### `annotations/normal-appearance-shape`
ISO 19005-2 6.3.3, ISO 19005-4 6.3.3 · all six · **`/AS` half built in session 957** (`Stated`);
**a push button's single stream built** (`Stated`, ADR 2319); **an appearance dictionary stating
no entry taken away** (`Stated`, ADR 2752); **a check box's or a radio button's single stream
under the state the widget states built** (`Stated`, ADR 6797); the half with no `/AS`, and a
toggle's single stream stating no state, stay `not-built-yet`

- **Mitigation** — split, as ADR 0955 found. Where the annotation states an `/AS` entry, §12.5.5
  already says which stream a reader draws, so collapsing the subdictionary to that one is `Stated`
  and **owed, not optional**. Where it states none, nothing in the file says which state the
  document is in, and choosing is `A48`'s forbidden half: **no mitigation**. A button widget's
  `N` must be a subdictionary (TechNote 0010's A012 reads a push button in, even with one entry):
  a push button's single stream is written as the one entry of a subdictionary its new `/AS`
  selects, which §12.5.5 draws as it drew the stream, under a state name nothing else reads
  (`Normal`, ADR 2319). A check box's or a radio button's single stream is written the same way
  under the state the widget states — its own `/AS`, which §12.7.5.2.3 makes what selects the
  appearance, or else the `/V` of a field that is this widget alone — since §12.5.5 draws a single
  stream whatever the state and §12.7.5.2.3 makes the off appearance optional (ADR 6797). A toggle
  stating neither is not: the state's name is the field's value, and choosing it is `A48`'s
  forbidden half. A `/V` inherited from a parent names no state of this widget's, since
  §12.7.5.2.4 gives each radio button widget an on state of its own.
- **An appearance dictionary stating no entry** — none at all, or only entries whose value is
  null, which §7.3.7 treats as absent — describes no appearance, as an absent `/AP` does, so the key
  is taken away (ADR 2752). `pdf_archive::states_an_appearance` is the one reading both appearance
  rows use, so a subtype that is not exempt is then constructed for, or refused, by
  `appearance-dictionary-present`; a push button with no `/AP` is constructed there under ADR
  2319's state (ADR 2751); a check box or a radio button with no caption, which the window draws
  alike in every state, is given an `/N` subdictionary of the states its `/AS` and §12.7.5.2.3 name,
  each drawing the border and background `/MK` states, or nothing where it states neither, where
  `field-appearances` is granted (ADR 3340, ADR 9849), and is not otherwise.
- **An annotation nothing says a mark for** — one that states no appearance, whose kind the standard
  describes no artwork for (a `Redact` not applied, a `Stamp`, a `Caret`) or whose own entries do not say
  what to draw. The window draws nothing, and nothing is what is written: an `/N` of an empty form, at the
  loss `undrawn-annotation`, with the annotation's text and entries as they were (ADR 11579). `as-shown`,
  `at-least-a-scan`, `no-data-loss` and `state-every-loss` take it, the last on its statement page. A form
  field's widget is not this case: its value would be shown nowhere, so it is refused, and
  `document-as-images` is what is left.
- **An appearance dictionary that selects no stream** — a subdictionary with no `/AS`, an `/AS`
  naming a state the subdictionary does not hold, or other entries and no `N` where the viewer
  constructs no mark for the subtype — is drawn by this reader as nothing (§12.5.5's "reasonable
  behaviour (such as displaying nothing)"), and that nothing is what is written: the annotation
  keeps its `/Contents`, its popup and its place in a structure tree, its `/AP` becomes `<< /N s >>`
  with `s` an empty form over its `/Rect`, and the states nothing selected, with a `/D` or `/R`
  beside a missing `N`, leave the file at the loss `unselected-appearance`, each named in
  `xmpMM:History` with what its dictionary held (`doc/questions/A2328` option c, ADR 7093). Both
  shipped profiles grant it, since each promises what the window or the print showed, and both
  showed nothing. A button widget is not this case: section 6.3.3 keeps its `N` a subdictionary.
- **Refused, one sentence per shape** (trap 252): an appearance dictionary with other entries and no
  `N` where the viewer constructs a mark for the subtype (the window shows that construction, and
  the file states no appearance to move there); a button widget whose dictionary selects no stream;
  a check box's or a radio button's single stream; and, apart from all three, the structural failures — a finding at no object, an object that
  is no dictionary, an `N` or selected entry that is neither stream nor subdictionary, no unused
  object number for a stream written in place — so the census counts what the files hold.
- **By target** — none.
- **From a configuration** — for the second case, `remedy = "supply"` with `state = "Off"` is
  expressible and is the operator asserting what an unstated checkbox means across their archive. It
  changes what a page shows, so it belongs with the blend-mode `supply` in the small set that needs
  the owner's ruling.
- **Departure** — **B**. A file whose appearance dictionary has the wrong shape is one a reader
  resolves by its own rule; it renders, and it renders the same way in twenty years for any reader
  that follows §12.5.5.

---

## 7. Forms and signatures

#### `forms/no-action-on-widget-or-field`
ISO 19005-2 6.4.1, ISO 19005-4 6.4.1 · all six · **built** (`discard`, `Loss::InteractiveBehaviour`, ADR 1175); **the XFDF `preserve` built, the form's values only** (ADR 9407); the `Link` `preserve` is not

- **What was built.** `remedy = "preserve"`, `as = "xfdf"`: the `/A` entries go as the `discard` takes
  them, and the form's field names and values are written to `form-data.xfdf`, embedded with
  `/AFRelationship` `FormData`. The held XFDF text (A97) has an element for a field's value and
  none for an action on a widget or a field, so the actions are not in the file and the report's
  sentence (`PRESERVED_AS_XFDF`) says they stopped working. Built at the targets that hold a file of
  any type; a document with no `/AcroForm` `/Fields` or no `/ModDate` meets the row's `on-failure`.

- **Mitigation** — `discard` the `/A` entry, which is the limits document's section 3.3 Ask. Two
  `preserve`s sit beside it and neither is in the limits document:
  - **the standard's own archival route for form logic**: ISO 19005-4 6.4.1 says a processor that
    removes JavaScript but needs to keep an interactive form's values or logic shall store it as an
    embedded XFDF file whose file specification carries `/AFRelationship` `FormData`. That is
    `preserve`, sanctioned by the part itself — and because XFDF is XML rather than PDF/A, **only
    PDF/A-4f can hold it**;
  - **a widget's `/A` that is a URI action** could become a `Link` annotation over the same
    rectangle, which no clause forbids. It keeps the behaviour a reader actually uses. It also
    creates an annotation the producer did not write, so it sits on `Q58`'s line and is recorded
    here as a candidate needing the owner's ruling rather than as an answer.
- **By target** — in kind. At PDF/A-2 the behaviour is lost with nowhere to put it (the limits
  document's section 3.3 finding that the XFDF route is unavailable there); at 4 the XFDF route is
  named by the standard and still unavailable, because the file cannot be embedded; at **4f** it
  works, and the converter admits it wherever it admits a file of any type.
- **From a configuration** — `remedy = "preserve"`, `as = "xfdf"` (4f only, and an error naming both
  elsewhere), else `remedy = "discard"`. The operator needs: *the form stops computing; what it
  computed is written down as data* — or, at the other targets, *the form stops computing*.
- **Departure** — **B**. A file with a `/A` on a widget archives perfectly well and renders
  identically; what it carries is behaviour a conforming reader may run. Narrowable declaratively
  and usefully by action type: `actions = ["URI"]` keeps a link working while leaving every scripted
  action enforced.

#### `forms/need-appearances-absent-or-false`
ISO 19005-2 6.4.1, ISO 19005-4 6.4.1 · all six · **built** (ADR 1257)

- **Mitigation** — the honest pair is the limits document's section 4.4: construct every field's
  appearance, then write the flag false so the file says what it shows. That is **owed, not
  optional** and is the right answer. A second answer exists and is a legitimate operator choice
  rather than a bug: `discard` the flag **without** constructing, accepting that fields whose
  appearance the producer never wrote show empty. No shipped profile takes it.
- **By target** — none.
- **From a configuration** — `remedy = "discard"`, `construct = true | false`. The cost sentence is
  concrete and checkable: *fields with no appearance stream will be blank in the archive*.
- **Departure** — **B**. `/NeedAppearances` true is a request to a reader, which an archival reader
  may ignore; the file is not thereby unarchivable. Not narrowable.
- **Built** (ADRs 1257, 9773), in both shapes, with `construct = true` the default because Table 224
  makes removing the flag a *claim* that streams have been provided for every visible widget. The
  population is what the flag has a reader construct: a widget visible by §12.5.3's Table 167 with
  no `/N` by §12.5.5's Table 170 (`pdf_archive::visible_widgets`), and one of a text or choice field
  that states an `/N`, whose value is laid out in it again (`pdf_model::appearance::for_widget_in`).
  Any other widget its producer gave a stream keeps the producer's bytes. A button field's widget is never constructed for (§12.7.5.2.3 makes its `/N`
  a subdictionary of states its value selects among), and a widget whose appearance cannot be
  completed leaves the site refused with its **field** named in the report's `unconstructed`, rather
  than clearing a flag the file would then be lying with. `construct = false` is the other answer
  and costs `Loss::FieldAppearances`. A check box or radio button the window draws no
  state of is the exception where that loss is granted: section 6.3.3's row writes its states as the
  window draws the widget (ADR 3340, ADR 9849), and the flag then goes because every visible widget has an appearance.

#### `forms/no-xfa-key`
#### `forms/no-needs-rendering`
ISO 19005-2 6.4.2, ISO 19005-4 6.4.2 · all six · `forms/no-needs-rendering`
**built in session 962**, `forms/no-xfa-key` **built** (ADR 1257)

- **The two are not one question**, which is what building the second half showed (ADR 0965).
  §7.7.2's Table 29 deprecates `/NeedsRendering` in PDF 2.0, names the XFA form as its subject and
  gives it a default of `false`, so removing it states what an absent entry states — and a document
  still holding an `/XFA` fails the row beside it and is refused, so no file the removal reaches had
  a form for any reader to regenerate. The `/XFA` half keeps its refusal and its entry:
- **Mitigation** — the limits document's section 3.4 default: keep the AcroForm's data and drop the
  `/XFA` key, which for a **static** form loses nothing, because ISO 32000-2 Annex K requires a
  conforming hybrid file's AcroForm entries to be consistent with the XFA information.
  `/NeedsRendering` then goes with it, mechanically. For a **dynamic** form the AcroForm is not the
  document and the answer stays a refusal. The addition this review makes: the XFA packet **is
  XML**, so at 4f it can be attached rather than deleted — the form's definition survives in the
  archive even though nothing will render it. That is the owner's *"and only xml"* shape appearing
  as a remedy rather than a departure.
- **By target** — the attach-the-packet answer is 4f (and 4e) only; the key removal is the same
  everywhere.
- **From a configuration** — `remedy = "discard"`, `keep-xfa = "attach"` where the target allows,
  `dynamic = "stop"`. The operator needs to know which kind of form their producer emits, and that
  is a fact about their pipeline rather than about any one document — exactly what a configuration
  is for.
- **Departure** — **B** for a static form, where the `/XFA` key is redundant with the AcroForm the
  standard requires to agree with it; **C** for a dynamic one, because a file whose pages are
  generated by an engine nobody archived does not render at all in twenty years. Predicate: the
  static/dynamic distinction itself, computed, and it is the same test section 3.4 of the limits
  document already owes.
- **Built** (ADR 1257) as `Loss::XfaForm`, and **the predicate is the document's own sentence**
  rather than a reading of the XFA resource: Annex K states no test and says outright that whether
  an XFA schema's pages are materialised as PDF pages is implementation dependent, so the pages
  settle nothing either — while §7.7.2's Table 29 makes `/NeedsRendering` true the claim that the
  document is regenerated when first opened, which is the dynamic case stated by the file.
  `dynamic = "stop"` is the default and refuses such a document by name; `dynamic = "preserve"` takes the
  key and sets the form's data on a page of its own, and refuses where there is none to set (ADR 11619).
  **At part 2 the `datasets` element of any form that goes is kept** in the name tree ISO 19005-2 Annex D
  names, whatever the configuration says. The honest limit is
  written down: a dynamic form whose producer wrote no `/NeedsRendering` is indistinguishable from
  a static one. **`keep-xfa = "attach"` is built too** (ADR 1270), on the same machinery the packet
  site's `original = "attach"` uses: Annex K says what the array form of the resource is — a pair of
  a string and a stream per packet, the first and last carrying the `xdp:xdp` begin and end tags —
  so the streams end to end are the resource, and that is what is attached. An entry that is
  neither shape, or one of whose streams will not decode, refuses by name: part of a resource is not
  the resource.

#### `signatures/signature-widgets-meet-the-annotation-rules`
ISO 19005-2 6.4.3, ISO 19005-4 6.5.1 · all six · **built in session 957** (routed to the
annotation rows its two subclauses state)

- **Mitigation** — none of its own: the requirement asks the annotation flag and appearance rules
  again of a signature field's widget, and the converter already answers those where the annotation
  clauses state them. What is missing is routing — the decision taken per underlying rule rather
  than per requirement identifier. **Owed, not optional**, and a document refused here today is one
  the conversion would in fact have fixed.
- **By target** — none.
- **From a configuration** — nothing, and offering something would be worse than nothing: an
  operator would be configuring a loss to work around a routing bug.
- **A widget no page lists** is judged by this row alone, for its appearance as for its flags, and
  no annotation rewrite reaches it, so the file is refused by name (ADR 9655).
- **Departure** — not applicable; the requirement is a compound of others that have their own
  entries.

---

## 8. Actions

Eight requirements, one subject: an action carries behaviour, and the only way to meet the clause is
to remove it (section 3.3 of the limits document). What the review adds is that **the behaviour and
the information it encoded are not the same thing**, and three of the eight can keep the second.

**All eight are built, with `forms/no-action-on-widget-or-field` from section 7 beside them**, because
one routine answers all nine: `crates/pdf-archive-convert/src/actions.rs`, under
`Loss::InteractiveBehaviour`. What ADR 1175 decided and a reader of this section should know: a
removed action's §12.6.2 `/Next` subtree is **promoted into its place** rather than removed with it,
so the permitted actions behind a forbidden one still run, in the order NOTE 1 states. The report
names every action that went, the dictionary it was written in and the entry it was reached
through.

#### `actions/no-launch-multimedia-or-form-actions`
#### `actions/no-deprecated-set-state-or-no-op-actions`
#### `actions/named-action-is-page-navigation`
ISO 19005-2 6.5.1, ISO 19005-4 6.6.1 · all six · **built** (`discard`, `Loss::InteractiveBehaviour`, ADR 1175)

- **Mitigation** — `discard`. For a `Launch` action the thing it named is a path on somebody's disk,
  which an archive cannot keep and should not try to; for `ResetForm`, `ImportData` and `Hide` the
  behaviour has no representation outside a running reader; a deprecated set-state or no-op action
  encodes nothing at all, which makes its removal the cheapest `discard` here. A `Rendition` or
  `Movie` action's *media* is the annotation entry's business (section 6) and is preserved there
  where the target allows.
- **By target** — none in kind for these three.
- **From a configuration** — `remedy = "discard"`: no page shows any of this. The operator's cost sentence is *buttons stop doing things*.
- **Departure** — **B** for the no-op and set-state actions, which do nothing a reader will notice.
  **B** for `Launch` with a caution worth printing: a departed file keeps a reference to an
  executable path, which an archive's own security policy may care about more than ISO does.
  Narrowable declaratively by action type, which is the natural key for this whole group.

#### `actions/no-javascript-action` (PDF/A-2 only)
#### `actions/no-additional-actions-dictionary` (PDF/A-2 only)
ISO 19005-2 6.5.1, 6.5.2 · **built** (`discard`, ADR 1175)

- **Mitigation** — `discard`, and **a retarget that is better than any remedy**: ISO 19005-4 6.6.2
  permits a JavaScript action outright, on the condition that a conforming processor runs it only on
  explicit user invocation, and 6.6.3 permits `/AA` on a widget annotation. So a document refused
  here for PDF/A-2 **converts to PDF/A-4 untouched**. Where the target is fixed at part 2, the XFDF
  route of section 7 is the only `preserve` and it needs 4f, so at PDF/A-2 the behaviour is simply
  lost.
- **By target** — confirmed **A**, and this is the census's cleanest true positive: part 4 permits
  what part 2 forbids, with no renumbered sibling anywhere.
- **From a configuration** — `remedy = "discard"`. The operator needs one fact and it is a big one:
  *a form that computed its own fields stops computing them, and at this target there is nowhere to
  put what it computed.*
- **Departure** — **A**, and it is the most defensible departure in the catalogue for an operator
  whose archive mandates PDF/A-2: the committee itself decided four years later that a conforming
  file may carry these. Narrowable declaratively — `triggers = ["U"]` for a widget's user-invoked
  action — and worth narrowing, because a document-open JavaScript action and a button's are very
  different risks.

#### `actions/no-optional-content-or-view-action` (PDF/A-2)
#### `actions/optional-content-or-view-action-only-in-engineering-files` (PDF/A-4, 4f)
ISO 19005-2 6.5.1, ISO 19005-4 6.6.1 · **built** (`discard`, ADR 1175; `crates/pdf-archive-convert/tests/archive/optional_content_actions_discarded.rs`)

- **Mitigation** — `discard`. A `SetOCGState` action changes which layers are visible; removing it
  freezes the document in whatever the default configuration says, which is what both parts require
  a reader to render anyway. `GoTo3DView` goes with its annotation.
- **By target** — in kind: **4e permits both**, so an engineering archive keeps them; plain 4 and 4f
  do not; part 2 does not. Confirmed **A**.
- **From a configuration** — `remedy = "discard"` with the cost *layer buttons stop working; the
  default layers are what the archive shows*.
- **Departure** — **A**, narrowable by action type.

#### `actions/additional-actions-outside-widgets-hold-only-annotation-triggers`
ISO 19005-4 6.6.3 · PDF/A-4, 4f, 4e · **built** (`discard`, ADR 1175)

- **Mitigation** — `discard` the keys outside the permitted set, which is a smaller act than
  removing the dictionary: what goes is a document-open or page-open trigger, and what stays is the
  annotation triggers the part admits.
- **By target** — part 2 forbids `/AA` outright, so this narrower rule exists only at part 4;
  confirmed **A** in the direction *part 4 relaxes part 2*, and the entry above is where the PDF/A-2
  answer lives.
- **From a configuration** — `remedy = "discard"`, `keys = [...]` if an operator wants finer
  control, though the part has already drawn the line.
- **Departure** — **B**. A document-level `/AA` is behaviour a non-interactive archival reader never
  fires. Narrowable by trigger name, declaratively.

---

## 9. Metadata

#### `metadata/xmp-packets-well-formed`
#### `metadata/xmp-packets-state-one-rdf-element`
#### `metadata/xmp-packets-meet-the-xmp-data-model`
#### `metadata/xmp-packets-use-only-the-rdf-xmp-presents`
ISO 19005-2 6.6.2.1, ISO 19005-4 6.7.2.1 · all six / part 2 for the third · **built** (the fourth by ADR 11589): `discard`, `preserve` by page (ADR 1245) and `original = "attach"` (ADR 1270)

- **Mitigation** — **`preserve`, and it is the owner's own example arriving exactly where it is most
  needed.** The converter writes into the producer's packet by span, so a packet it cannot parse has
  no spans to write into; replacing it throws away everything the producer recorded, and repairing
  it is `A48`'s forbidden half. The third route nobody had written down: **write a fresh conforming
  packet and keep the original** — attached as a file at 4f or 4e, or rendered as a prefixed or
  appended page at any of the six, which is *"instead of losing metadata it could be appended or
  prefixed as an extra page"* in the owner's words. The producer's metadata then survives the
  conversion in a form a human can read and a machine can re-parse later, which is more than the
  malformed packet offered a validator.
- **By target** — the attach answer is 4f and 4e; the page answer is all six; the fresh packet is
  needed everywhere.
- **Built** (ADR 1245), as the loss and the page the catalogue argued for. `pdf_archive::packet_faults`
  and `metadata_streams` are the four rows' own judgements read as a population, so a packet this
  replaces is exactly one they reported; `Rewrite::FreshMetadataPacket` puts a conforming packet in
  its place, stating no property of its own — the catalog's gaining the identification schema and
  this conversion's recorded actions beside it — and it is the *first* of four writers over a packet, with the
  other three skipping a stream it replaced because an edit by span has nothing left to write into.
  `--authorise metadata-packet` keeps nothing; `remedy = "preserve"` with `original = "page"` and
  `fresh-packet = true` lays the producer's own bytes out on an appended page, and the report names
  every stream replaced with what its packet broke. **`original = "attach"` is built** (ADR 1270):
  the producer's packet stays in the archive as an embedded file at 4f and 4e, filed in §7.7.4's
  name tree with §14.13.3's catalog `/AF` beside it, Table 43's `/AFRelationship` `Source` on its
  specification and §14.13.2's own `application/octet-stream` as its media type — the clause names
  that value for a type the writer does not know, which is the case a site about bytes nobody could
  read is always in. A row asking for it at one of the other four targets is an error naming both.
- **From a configuration** — `remedy = "preserve"`, `original = "attach" | "page" | "both"`,
  `fresh-packet = true`. Two facts for the operator: *the archive's metadata is what this converter
  could read, not what the producer wrote*, and *the producer's packet is kept as text rather than
  as metadata*. Both are plain, and an operator running a queue will recognise which they want.
  **The second step** (ADRs 2678, 2682): with `original = "page"`, `on-failure =
  "append-statement"` removes a packet that is not UTF-8 text and leaves a C0 control character off
  the page, each listed on the statement page; `on-failure = "discard"` does the same and names
  each in the report and `xmpMM:History` only. `state-every-loss` names the first; `at-least-a-scan`
  the second (ADR 3141).
- **Departure** — **B** for the one-`rdf:RDF` and data-model rules, where a tolerant parser still
  reads the packet; **C** for a packet that does not parse at all, because metadata no machine can
  read is the one thing an archival format cannot shrug at. The data-model rule is part 2's only
  (confirmed **A**), which gives an operator a cheaper route than departing — except for a name
  whose prefix no declaration binds, which Namespaces in XML refuses before the data model is
  reached, so the well-formed row reports it at all six targets and the same fresh packet answers
  it (`PacketFault::UndeclaredPrefix`, ADR 2412).

#### `metadata/metadata-streams-state-their-type`
ISO 19005-2 6.6.2.1, ISO 19005-4 6.7.2.1, by way of ISO 32000-2 §14.3.2 Table 347 · all six ·
**built in session 2283** (ADR 3835)

- **What the rule reaches.** Every metadata stream but the catalog's, the population being the
  streams that state `/Type /Metadata` and the streams a `/Metadata` entry names; the packet rows
  read the same population.
- **Mitigation** — `Mechanical`, `Rewrite::MetadataStreamType`: the stream states `/Type
  /Metadata` and `/Subtype /XML`, the one value Table 347 gives each, and nothing else of it
  changes (ADR 9653). Its holder's entry already says what it is.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — **B**, and pointless.

#### `metadata/xmp-packet-header-attributes`
ISO 19005-2 6.6.2.1, ISO 19005-4 6.7.2.1 · all six · **built in session 962**

- **Mitigation** — remove the deprecated `bytes` or `encoding` attribute from the processing
  instruction: byte surgery of exactly the kind `pdf_model::xmp` already does for a property, losing
  nothing a reader of the packet uses, because both attributes describe the packet's own framing.
  Built in `pdf-transform` rather than in `pdf-model` — the change→gate map makes a `pdf-model` edit
  cost every gate in the tree, and the cut is the converter's business (ADR 0965). Three shapes are
  declined rather than guessed at: no `<?xpacket` in the window the validator searches, a header
  padded with the NUL bytes one of ISO 16684-1's wide encodings writes, and a value with no
  quotation marks to cut to.
- **By target** — none.
- **From a configuration** — nothing.
- **Departure** — **B**, and pointless.

#### `metadata/xmp-packets-encoded-as-utf-8`
ISO 19005-4 6.7.2.1, by way of ISO 32000-2 §14.3.2 as Issue #296 corrects it · 4, 4e and 4f ·
**built** (ADR 6373)

- **Mitigation** — **restate the packet in UTF-8, a `Mechanical` rewrite.** ISO 16684-1 section 7.1
  names UTF-8, UTF-16 and UTF-32 as the encodings a packet is serialised in, so a packet behind a
  UTF-16 or UTF-32 byte-order mark is written as the same characters in UTF-8: the mark is dropped,
  and the header's `begin` keeps its U+FEFF, which then signals UTF-8. `producers_packet` is the
  restatement every packet editor already starts from (ADR 6302); this rewrite writes it where no
  editor touches the packet. Three shapes are declined rather than guessed at: bytes no mark names,
  bytes that do not decode as their mark says, and a packet whose XML declaration names the encoding
  it was in, which XML 1.0 would read as false of the restated bytes.
- **By target** — part 4 and its two flavours alone: parts 2 and 3 embed the packet in ISO
  32000-1:2008, whose 14.3.2 states no encoding.
- **From a configuration** — nothing: no value is lost, so there is nothing to authorise. A packet
  this tree cannot read fails `metadata/xmp-packets-well-formed` as well, and that row's fresh
  packet answers both.
- **Departure** — **B**, and pointless.

#### `metadata/xmp-character-data-only-in-simple-values`
ISO 19005-2 6.6.2.1, ISO 19005-4 6.7.2.1 · all six · **built** as a statement (ADR 3913)

- **Mitigation** — **cut the text out, a `Stated` rewrite.** ISO 16684-1 section 7.2 admits only
  white space anywhere but the leaf element of a simple value, so a run elsewhere — directly in a
  description, beside an array's items, in a property whose value a child element carries — is no
  value of the data model. `pdf_model::xmp::remove_stray_character_data` cuts each text and
  `CDATA` token of every element the validator's own reading names, and every other byte crosses.
  The cut is made in the same pass as the header cut, before the writers that rewrite the RDF, so
  every later edit carries it; the packet is read back, and one that still holds stray text or
  states different properties is refused. Stated rather than mechanical because the text is the
  producer's even where it means nothing, and the report says it went.
- **By target** — none.
- **From a configuration** — nothing: no value is lost, so there is nothing to authorise.
- **Departure** — **B**, and pointless.

#### `metadata/properties-use-known-schemas`
ISO 19005-2 6.6.2.3.1 · PDF/A-2b, 2u, 2a · today **`discard` built, `preserve` built**

A structured value of the Media Management schema is held to the fields the September 2005
edition's `ResourceEvent`, `ResourceRef` and `Version` tables define (ADR 2295), so an
`xmpMM:History` whose events carry the later editions' `stEvt:changed`, or an `xmpMM:DerivedFrom`
carrying `stRef:originalDocumentID`, is a property this row reports and the answers below remove.
The edition's other structured types are not yet held to their fields (`doc/todo/72`).

**The largest single refusal the corpus meets** (the limits document's section 3.9: 273 of the
PDF/A-2b documents refused, and for 272 of them it was the only one), and it is in this catalogue
late because it was never a refusal — it was the one built Ask. Both its answers are now built and
they differ in what the archive keeps rather than in what it conforms to:

- **Mitigation** — `discard`, which is `--authorise metadata-property` under another name: the
  property comes out of the packet by span and every other byte of the producer's packet is left
  alone. And **`preserve` with `placement = "append"`**, which does the same removal *and* sets the
  packet the producer wrote on pages appended to the document, so the value the archive may not
  keep as metadata it keeps as content. `doc/adr/1014` is the permission for the page and
  `doc/adr/1025` §4 is every placement decision it makes, each as a choice.
- **By target** — none in kind. Every target admits as many pages as a document likes
  (`doc/rfc/0007` section 4.6.1), so the page is available at all six; part 4 states the same
  subclause, so the requirement binds there too.
- **From a configuration** — `remedy = "discard"`, or `remedy = "preserve"` with
  `placement = "append"`. What an operator has to understand about the second is the cost: the
  archive is one or more pages longer than the document that went in, those pages carry XML a reader
  did not ask to see, and where the document embeds no face that can set the text one this program
  ships is embedded for it and named in the report (`doc/questions/A47`).
- **Not built** — a packet stating a character `/WinAnsiEncoding` has no code for, where the
  document's own fonts cannot set it either; a `/MarkInfo` claim of tagged conventions over a
  document with no structure tree, where the page would have nowhere to be described; and a
  structure tree root the catalog states inline, and a `/ParentTree` that is not a number tree this
  can read (a node not a dictionary, a cycle, keys out of order, deeper than 64). Each refuses by
  name rather than half-doing it. **A document that carries a readable structure tree is built**:
  the appended page is described in it, a `Part` holding a `P` per line, with ISO 32000-2
  §14.7.5.4's `/StructParents`, parent-tree entry and `/ParentTreeNextKey` (ADR 1163). A parent
  tree with `/Kids`, at any depth, takes the appended pages' entries in one new leaf as its root's
  last kid, and a root `/Nums` stated by reference is written into the root (ADR 2672).
- **Departure** — **B**. A packet holding a property its own schema does not define still parses and
  still says what the producer meant; departing would leave a file no validator passes for the sake
  of metadata that a page now keeps anyway.

#### `metadata/extension-schemas-embedded`
ISO 19005-2 6.6.2.3.2 · PDF/A-2b, 2u, 2a · today **built**

- **Mitigation** — emit an extension schema container describing the schema the packet uses, which
  section 4.2 of the limits document permits and calls authoring in a small way, with an Ask where a
  value's type cannot be determined from what is there. The alternative is `discard` — drop the
  property, which is the limits document's section 3.9 machinery and already built for its own
  requirement.
- **Built** (ADR 1245), and as a `Stated` decision rather than a `Mechanical` one. What the container
  says about the schema comes out of the packet — the namespace URI, the prefix, each property's local
  name, and the value type its own serialisation shows (`pdf_archive::undescribed_schemas`) — and the
  three fields 6.6.2.3.3 requires that no file states are one fixed sentence each, so the archive
  carries a description of the *shape* of the producer's metadata and no claim about its meaning. The
  category is `external`, which is true of what happened: this converter derived none of the value.
  A property whose value type the serialisation does not show is a structure, whose own custom value
  type would need fields nobody wrote — that stops the run unless the row says
  `undeterminable = "discard"`, which cuts the property and describes the rest. The fields of such a
  structure are in the file; its type's name is not, and the owner's answer to `doc/questions/Q2332`
  has the converter name it after the property — `<Property>Item` for an array's items,
  `<Property>Structure` for a single structure — with the union of every instance's fields, each
  typed by its serialisation, a nested structure described one level down, and the report's
  `value_types` and `xmpMM:History` saying the name is the converter's (ADR 7030). A structure whose
  fields are all those of a value type the 2005 edition predefines is of that type (`Seq Colorant`);
  one name is one shape across every metadata stream of the file; fields in more than one namespace
  and values of mixed form stay undeterminable as above. A packet already
  stating a container has the schemas it leaves out described as more items of its own bag rather
  than in a second container, because a packet may state `pdfaExtension:schemas` once (ADR 3339);
  one stating two containers, or one with no bag, is refused by name.
- **By target** — part 4 states no extension schema requirement (confirmed **A**), which makes *use
  PDF/A-4* the cheapest answer for a document whose only fault is an undescribed schema.
- **A predefined namespace's undefined name** is described the same way (ADR 1991): ISO 19005-2
  identifies the XMP Specification only as its September 2005 edition, so
  `xmpTPg:HasVisibleTransparency`, `xmpTPg:HasVisibleOverprint`, `xmpTPg:SwatchGroups` and
  `xmpMM:OriginalDocumentID` use no predefined schema and need a container naming each; a cut made
  under `undeterminable = "discard"` is named in the report's removed properties.
- **From a configuration** — `remedy = "preserve"` (emit the container) with `undeterminable =
  "discard" | "stop"`. The operator needs to know that the container describes *shape*, not meaning,
  and that a property whose type nobody can tell will be dropped or will stop the run.
- **Departure** — **A**, confirmed, and narrowable by namespace — which is the ZUGFeRD shape again:
  *accept our own schema, described or not, and nobody else's*.
- **A packet section 6.6.2.1 replaces** states no property, so it uses no extension schema: the
  replacement meets the requirement at that stream, and the row takes the decision the packet's
  own row took — the same loss or `preserve`, nothing lost twice (ADR 2442).

#### `metadata/extension-schema-container-fields`
ISO 19005-2 6.6.2.3.3 · PDF/A-2b, 2u, 2a · today **mechanical for a misspelled field**, **built** as
the `discard` for an absent one

- **Mitigation** — **the subclause asks two different things and only one of them is about content.**
  A field the packet *states*, in the field namespace its table gives it, and spells with another
  prefix is a file that already says what the clause asks for: section 6.6.2.2 makes a prefix mean
  nothing *except* where one is identified as required, and these four tables identify one. So the
  packet is respelled in place — the prefix tokens and the declaration that bound the old prefix,
  nothing else — and the decision is `Decision::Mechanical`, no loss and no question to anybody. ADR
  1087 and `pdf_model::xmp::respell` are the writer; `pdf_archive::extension_container_fields`
  separates the two kinds of fault, so the converter cuts exactly what the requirement's own row
  reported.
  A description's list stated as a bag is restated as the ordered array Tables 3 and 5 give it, its
  items in the order they stand in (ADR 9654).
  **For a field that is absent there is still none that keeps the description honest.** What is
  missing is a name for the
  schema, a description of what a property means, or the category saying whether a value is derived
  from the document or supplied from outside it, and none of those is anywhere in the file.
  Supplying one is writing metadata about metadata that nobody produced. Two real answers remain and
  both are losses: `discard` the incomplete container — and then the properties it described are
  undescribed, so the limits document's section 3.9 removal follows them — or `supply`, where the
  **operator** states the missing field for their own schema. The second is the good one when the
  schema is the archive's own, which it often is: a company that emits `acme:` properties can
  describe them once.
- **A category is held to its closed choice** (ADR 4813). Table 4 types `pdfaProperty:category`
  a closed choice of `internal` and `external`, the only closed choice the four tables state. A
  category in other letter case (`Internal`, as the PDF/UA-2 samples write it) names one value and
  no other, so it is restated in the table's letters by the same mechanical rewrite as a prefix,
  `extension-schema-spellings` (`pdf_model::xmp::restate_field_values`, either spelling of the
  field); a category naming neither value is a category the file does not carry, and the
  description goes by the `discard` below.
- **By target** — part 4 states no such rule (confirmed **A**).
- **Built**, the `discard`: where a container leaves out a field the packet states nowhere, the
  whole `pdfaExtension:schemas` property goes, with every property the packet then leaves
  undescribed — `metadata-property`, section 3.9's loss, decided per document (`CONDITIONAL`), each property
  named in the report and the discard recorded in `xmpMM:History` as its own action naming
  6.6.2.3.3 (`crates/pdf-archive-convert/src/extension_container.rs`). Where the container is one
  bag holding complete descriptions beside the incomplete ones, only the incomplete descriptions go
  (`pdf_model::xmp::remove_items`), with the properties of the namespaces nothing left describes;
  the whole container goes where every description in it is incomplete or the packet does not
  state exactly one container (ADR 2131). A property a predefined schema defines stays either way:
  section 6.6.2.3.1 admits it described or not, so TCPDF's description of Adobe's PDF schema goes and
  `pdf:Producer` stays (ADR 9294). Both lower-bound profiles answer it.
- **From a configuration** — `remedy = "supply"` with a per-namespace table of the missing fields
  (not built), or `remedy = "discard"` (built). This is the clearest case in the catalogue where a configuration turns an
  unanswerable per-document question into a one-time statement, because a schema belongs to an
  organisation rather than to a document.
- **Departure** — **B**. A container missing its human-readable description still identifies the
  schema and its property types, which is what a later reader needs. Narrowable declaratively by
  field name: departing for `description` while enforcing `schema` and `valueType` is a defensible
  line and a much smaller hole than dropping the rule.

#### `metadata/extension-schema-structure-fields-are-described`
ISO 19005-2 6.6.2.3.1 · PDF/A-2b, 2u, 2a · today **built**

- **Mitigation** — a packet that types a property with one of its own custom value types and then
  states, inside the structure, a field that type's description leaves out contradicts its own
  description. Section 6.6.2.3.3's Tables 5 and 6 are the whole of what describes a value type's
  fields, so there are two repairs: describe the field in its type, or cut the field (the limits
  document's section 3.9, a loss).
- **Built** (ADR 2050), as a `Stated` decision for `metadata/extension-schemas-embedded`'s reason one
  level down. The field's namespace and name are the packet's own and its value type is the form its
  serialisation shows (`pdf_archive::undescribed_fields`, the row's own reading as a population);
  Table 6's `pdfaField:description` is nowhere in the file, so it is one fixed sentence saying the
  converter wrote it, and the report's `described_extension_fields` names every field described.
  `pdf_model::xmp::describe_fields` inserts the Table 6 structure into the producer's own
  description of the type, so every other byte of the packet crosses unchanged. Refused by name: a
  field named in another namespace than its type's (Table 5 gives a type one field namespace), a
  field whose value is itself a structure (the undeterminable case one level down), and a type the
  packet does not describe exactly once in a form a field can be added to.
- **By target** — part 4 states no extension schema requirement (confirmed **A**).
- **From a configuration** — `remedy = "supply"` with `field-descriptions = { "<namespace URI><local
  name>" = "<sentence>" }`, **built** (ADR 2082): a field the table names is described with the
  operator's sentence, named in the report and in `xmpMM:History`; one it does not name keeps the
  converter's sentence; an empty sentence is refused when the configuration is read, because Table 6
  requires a description and an empty one describes nothing. The operator needs one sentence: *the
  archive states this as what our field means, on our authority*. The cut is section 3.9's `discard`
  once `pdf_model::xmp` can take a field out of a structure, and is not built.
- **Departure** — **B**, for `metadata/extension-schema-container-fields`' reason: an undescribed
  field still says what the producer wrote.
- **A packet section 6.6.2.1 replaces** states no value type, so no field in it is undescribed: the
  row takes the decision the packet's own row took, as `metadata/extension-schemas-embedded` does
  (ADR 2455).

#### `metadata/identification-amendment-form`
ISO 19005-2 6.6.4 · PDF/A-2b, 2u, 2a · today **unchecked** (ADR 6534)

- **Not a refusal.** The subclause gives an amendment or corrigendum identifier's form for a file
  that conforms to a version of the part an amendment or a corrigendum defines, and its last
  paragraph says the identification values do not by themselves determine conformance. A stated
  identifier therefore does not bring a file under the sentence, and nothing else in the file says
  which version it was written against, so the row judges no value and the converter has nothing to
  answer: the `amendment-identifier` loss and its cut (ADR 1246) went with the judgement.
- **By target** — part 4's identification schema states no such property; section 6.7.3 gives
  `pdfaid:rev`, the dated revision's year, instead.

#### `metadata/provenance-recorded-action-fields-four`
ISO 19005-4 6.7.5 · PDF/A-4, 4f, 4e · `discard` **built** (ADRs 7471, 8501): the incomplete entry is
removed, its fields named in the report and in this conversion's own history entry; both shipped
lower-bound profiles take it, `only-metadata-loss` and `keep-everything` stop

- **Mitigation** — **none that adds anything.** An entry in the producer's history that is missing
  its action or its time records something this converter did not witness, and filling it in is
  writing a provenance nobody has — the opposite of what an audit trail is for. `discard` — remove
  the incomplete entry — is available and is a genuine loss: the archive then has no record of that
  step at all. Between an incomplete record and no record, an archivist will usually prefer the
  incomplete one, which is why this is a case where the departure beats every remedy.
- **By target** — part 2 requires the parameters field part 4 demotes to a recommendation, but
  states no rule this converter refuses on; confirmed **A** in the direction that makes a PDF/A-2
  target accept the document.
- **From a configuration** — `remedy = "discard"` with the cost stated as *one step of the
  document's history is deleted*. Most operators should not take it.
- **Departure** — **B**, and it is this entry's recommended answer. A history entry missing a field
  is still evidence; the file remains an archive in every sense. Narrowable declaratively by field —
  depart for a missing `when`, enforce a missing `action` — and by age, if anybody wants entries
  older than the archive's own policy treated differently.

---

## 10. Logical structure

All four bind PDF/A-2a alone, so the census marks all four kind A, and for three of them the honest
first answer is indeed *take 2u or 2b*. The fourth is the best `supply` case in the catalogue.

#### `logical-structure/structure-tree-root`
ISO 19005-2 6.7.3.3 · PDF/A-2a · today `the-fence`

- **Mitigation** — **none.** Auto-tagging decides that this run of glyphs is a heading and that one
  a table cell, and a wrong reading order misleads confidently. Section 5.1 of the limits document
  is the argument and ISO 19005-2 6.7.1 takes the same position in its own words, advising against
  adding structural information not present in the source solely to achieve conformance.
- **By target** — the answer is the target: 2u and 2b ask nothing of logical structure, and part 4
  has no levels at all. A document without a tree is a PDF/A-2u document.
- **From a configuration** — nothing, and an operator should be told why rather than offered a
  switch. The owner's own framing settles what to do instead: *the logical structure is a nice to
  have, but I would rather lose information I wouldn't have had as paper archive anyway* — choosing
  2b or 2u **is** that choice, made once, in the target rather than in a profile.
- **Departure** — **C**. A Level A claim over a document with no structure tree is a claim about the
  one thing Level A means.

#### `logical-structure/role-map-terminates-at-a-standard-type`
ISO 19005-2 6.7.3.4 · PDF/A-2a · today **`supply` built** (ADR 1990 sections 6 and 7)

- **Mitigation** — **`supply`, and this is the entry that best answers the owner's question.** A
  non-standard structure type has to map, directly or through further non-standard types, to a
  standard one. The converter will not guess — `Chapter` → `Sect` is a guess that happens to be
  right and `Sidebar` → `Note` is one that may not be — but a **producer's type vocabulary is finite
  and belongs to whoever runs the pipeline**. Stating the map once in a configuration converts an
  unanswerable per-document question into a policy an archive writes on its first day and never
  revisits. The limits document's section 5.1 step 3 already describes the interaction as Ask,
  listing each unmapped type with the elements that use it; the configuration is that list answered
  in advance, which is the whole of `doc/rfc/0007` in one requirement.
- **By target** — 2a only; every other target ignores the role map.
- **From a configuration** — `remedy = "supply"` with `role-map = { Chapter = "Sect", Sidebar =
  "Aside" }`, plus `unlisted = "stop"` so a type nobody has mapped refuses rather than being
  guessed. What the operator has to know is what their own types mean, which is the one thing they
  certainly do know. The report and `xmpMM:History` must record that the mapping came from the
  configuration.
- **Built**: the chain an element's `/S` starts is followed through the producer's own map, and the
  type it ends at, neither standard nor mapped, gains the table's entry; every entry the producer
  wrote stays. Refused by name: an element stating a namespace, a chain ending at a type the map
  already names, a type the table does not name. **The PDF 1.7 types are standard**: ISO 32000-2
  §14.8.6.1 makes the PDF 1.7 namespace the default one and Annex M lists its eleven types beyond
  PDF 2.0's (`Note`, `TOC`, `TOCI`, `Reference`, `BibEntry`, `Code`, `Quote`, `BlockQuote`, `Art`,
  `Index`, `Private`), which the validator had reported as unmapped. **The types only PDF 2.0
  defines need an entry at part 2** (ADR 5857), and nobody's map still refuses them; an operator
  who accepts a flattening names it by one word, `role-map-preset = "pdf-2.0-types"`: `H7` and
  deeper to `H6`, `Title` to `H1`, `FENote` to `Note`, `Em`, `Strong` and `Sub` to `Span`, `Aside`
  and `DocumentFragment` to `Div`. `Artifact` is not in it, because ISO 32000-1 has no structure
  type for content that is not real content; the operator's own `role-map` decides before the
  preset, and the report names each entry as the preset's (`doc/questions/A2218`, ADR 6199).
- **The refusal names what it waits on** (ADR 9367): where the row stays refused, the report lists each
  type an element's chain ends at, with the elements ending there, leaving out what the operator's table or
  preset already answers and marking a type only PDF 2.0 defines — the list step 3 of the limits document's
  section 5.1 asks for, read off the validator's own findings. Beside each, the standard types a `role-map`
  could name (ADR 9391): ISO 32000-1 section 14.8.4's list, less Table 333's grouping types where an element of it
  holds content directly (its section 14.8.4.2), with a standard type of the same letters in other case and the
  preset's entry named as facts beside it, never chosen. An element stating no `/S` is passed over by the
  supply as by the validator: it has no type for an entry to name (Table 355's `/S` is its own requirement).
- **Departure** — **B**, and not needed once `supply` exists. An unmapped type leaves a reader
  unable to interpret those elements, which is a real loss at Level A but not an unrenderable file.

#### `logical-structure/catalog-language-identifier`
#### `logical-structure/element-and-property-list-language-identifiers`
ISO 19005-2 6.7.4 · PDF/A-2a · today **`discard` built, `supply` built** (ADRs 2066, 2067)

- **Mitigation** — `supply` or `discard`. The `/Lang` value is not a valid language identifier;
  correcting it means deciding what language the producer meant (`A48`'s forbidden half) and
  removing it drops the only statement the file makes about the text's language, which §14.9.2 has a
  reader use. An **operator** frequently does know — an archive of German municipal records is in
  German — and a configuration that states the default language is making that knowledge explicit
  rather than guessing. Where nobody knows, `discard` is available and its cost is precise: a screen
  reader falls back on its own default.
- **By target** — 2a only among the six; part 4 and Levels U and B state no language rule.
- **From a configuration** — `remedy = "supply"`, `language = "de-DE"`, or `remedy = "discard"`. A
  valid identifier is never overwritten: only an entry the site fails at is written, so the
  `only-when = "malformed"` refinement this entry once proposed is the construction rather than a
  key. The operator needs to know that the value will be asserted for every such entry.
- **Built**: `discard` writes §14.9.2.2's empty identifier, "to indicate that the language is
  unknown", rather than removing the entry, because §14.9.2.3's inheritance would make a removal
  assert the parent's language (ADR 2066); `supply` writes the operator's tag, held to BCP 47 when
  the configuration is read. A property list inside a content stream is respelled in place, every
  other byte of the stream as it was (ADR 2067). Refused by name: a structure element written
  directly in its parent, a property list written directly in a resource dictionary.
- **Built, before either and under every profile**: a value that fails only for bytes ISO 32000-2
  Table D.3 gives no character, and is an RFC 3066 tag without them (`EN-GB` and a zero byte), is
  written as that tag. Every character it keeps is the producer's, so no language is decided and no
  loss is taken; the report and `xmpMM:History` name each (`doc/questions/A2645`, ADR 9814).
- **Departure** — **B**. A malformed `/Lang` is ignorable by a reader; the document still renders
  and still archives. Narrowable declaratively by where the entry sits — depart for a structure
  element's `/Lang`, enforce the catalog's — which matches how much each one costs.

---

## 11. Embedded files

#### `embedded-files/embedded-file-is-itself-pdfa` (PDF/A-2b, 2u, 2a)
#### `embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile` (PDF/A-4)
ISO 19005-2 6.8, ISO 19005-4 6.9 · today **`derive` built, `discard` built** (ADR 1258)

- **Where the specification stands.** Every dictionary carrying `/EF` that the cross-referenced
  objects state is held to the row, a direct `/FS`, `GoToE` `/F` or `/AF` element included, and
  reported at the object it is written in (ADR 3834). `discard` removes the references that only
  list a specification (a name tree's pair, an `/AF` element), and a specification something the
  conversion keeps still names — an annotation's `/FS`, an action's `/F`, a media clip's data —
  stays there naming its file with `/EF` and `/RF` gone, whether it is an object of its own or
  written in place (ADRs 3847, 3851). Written in place, each in the holder is judged on its own:
  a failing one in an `/AF` array leaves the array, one in a name tree leaf leaves it with its
  name. Refused by name (`EMBEDDED_FILE_WRITTEN_IN_PLACE`) only where the finding names no
  object, or an object in which no specification fails on its own reading;
  `file-and-unicode-names` and `relationship-stated` are completed where the specification
  stands.
- **What the rule reaches.** An embedded PDF is held to the part its own identification names; one
  naming part 1 or 3 is passed over, a claim this validator cannot judge, and one naming no part
  fails, because it has established nothing the section's condition rests on (ADR 2278).

- **An attached PDF** is converted by this converter itself and stays an attached file where the row
  says `attached-pdf = "convert"`; one it cannot convert takes the row's own steps (ADR 11651).
- **Mitigation** — this is `doc/rfc/0007` section 4.6's flagship and the catalogue confirms its four
  answers, in order of preference: **attach unchanged** (4f and 4e, nothing lost and nothing
  derived); **convert the attachment to PDF/A and attach the result**, which is running this whole
  verb over the embedded bytes under a budget of their own — lossless where it works, and the
  attachment is then a different byte string, which matters if anything signed or hashed it;
  **derive** a PDF from a non-PDF attachment with a declared tool and attach or append it; **append
  its pages** into the document's body, which every one of the six admits; and `discard` last.
- **By target** — the sharpest in-kind difference in the standard: 4f and 4e take the original file
  as it is; 4 takes a conforming PDF/A; 2b, 2u and 2a take a conforming PDF/A-1 or -2 only. The
  appending route is available under all six, which is RFC 0007 section 4.6.1's correction and the
  reason no target is left with only `discard`.
- **From a configuration** — the RFC's own example, and it is expressible: `remedy = "derive"` with
  `tool = "to-pdf"` and `on-failure = "discard"`, plus per-target qualifiers so 4f attaches
  unchanged and 2b appends. What the operator has to understand is which of those four happened to
  each file, and the report has to say it per attachment rather than per document.
  **Built since session 999**, in the third of those four shapes and only that one: a declared tool
  derives a PDF from the attachment and the derived bytes replace it, at every target that binds the
  rule. **Session 1006 gave that shape its second word**: `remedy = "preserve"` with
  `placement = "attach"` reaches the same derivation, because at a target admitting only conforming
  attachments *keeping the attachment* and *deriving one* are the same act — and the report still
  says derived, because it is. At 4f and 4e the requirement does not bind, so the row is inert and
  the original is held unchanged, which is the first of the four shapes arriving by the target
  rather than by code. The fourth, **appending the attachment's pages**, is still not built and now
  has a named blocker: the page composer exists (section 9's entry below), and what is missing is
  the rewrite that takes a file specification out of the `/EmbeddedFiles` name tree, the catalog's
  `/AF` and any file attachment annotation — until that is written the requirement stays failed
  while the file is still embedded, so appending its text would add a page and keep the refusal. `doc/profiles/derive-attachments.toml` is the shipped example, and the report does say it
  per attachment — the tool, the resolved program, the SHA-256 of what came back, and the owner's
  own sentence *this is derived, not original*, which also goes into the file's `xmpMM:History`.
  The first and third of the four shapes arrive by the target rather than by code, and **the fourth
  of the catalogue's list, `discard`, is built** (ADR 1258): every reference to the file
  specification goes — its entry in the `/EmbeddedFiles` name tree and its place in every `/AF`
  array — and the specification and the stream under it go with them, because the serializer copies
  what the converted document reaches. §7.7.4's Table 31 is why both entries go rather than one, and
  the report names each file that left. Two shapes are refused by name rather than half-answered: a
  specification a file attachment annotation's `/FS` or an embedded `GoTo` still reaches, and one
  the name tree writes directly rather than as an object. **Appending the attachment's pages is
  still not built**, and its blocker is now only the page composition: the name-tree rewrite it also
  needed is this one.
- **Departure** — **B**, and it is the owner's own case: *accept xml (and only xml) attachments when
  targeting PDF/A-2*. A file that is PDF/A-2 in every other respect and carries one XML attachment
  is plainly still an archival document, and no part of ISO 19005 expresses that permission — part 3
  and 4f both admit anything. Narrowable exactly as RFC 0007 section 4.7.2 shows, by media type and
  `/AFRelationship`.

#### `embedded-files/associated-file-media-type`
ISO 19005-4 6.9 · PDF/A-4, 4f, 4e · **built** (`supply`, ADR 1019; `mechanical` where a stream states no type, ADR 3357)

- **Default** — ISO 32000-2 §14.13.2 names the value for a type the writer does not know,
  `application/octet-stream`, and this converter does not read an attachment to learn its type, so
  a stream stating no `/Subtype` is given it, losing nothing. A stream stating a `/Subtype` that is
  no media type is given it too, at the loss `damaged-data-as-decoded`: the name it stated is gone (ADR
  11589). The `supply` below
  outranks the default: its `unlisted = "stop"` keeps an unnamed attachment refused, and its
  `unlisted = "discard"` gives it the general type (ADR 11616).

- **Mitigation** — `supply`. The clause asks an associated file stream for a `/Subtype` that is a
  MIME media type, and nothing in a file specification states one: an extension is a convention
  rather than a declaration, so reading it as one would be this converter asserting what the bytes
  are. An operator whose pipeline produces the attachments **does** know, and can say so by
  extension or by relationship.
- **By target** — part 2 states no associated-file rule at all (confirmed **A**), so the requirement
  does not arise at a PDF/A-2 target.
- **From a configuration** — `remedy = "supply"` with `media-types = { ".xml" = "application/xml",
  ".csv" = "text/csv" }` and `unlisted = "stop"`. This is a good test of the owner's question and it
  passes cleanly: the operator needs to know what their own attachments are, types nothing about any
  individual document, and can read the cost in one line — *the archive asserts these media types on
  our authority*. **Built**, exactly in that shape. `unlisted` says what becomes of an attachment whose
  extension the operator's own table does not name, whose type nobody guesses: `stop` leaves the
  requirement refused, and `discard` writes `application/octet-stream`, the value §14.13.2 gives a type
  nobody knows, over nothing or over a word that is no media type, which the report and the history name
  (ADR 11616). A media type the file states is never written over. The
  extension is matched without regard to case, a file name being a producer's string rather than a
  token.
- **Departure** — **B**. An attachment without a declared media type is still readable; a reader
  guesses, as readers did for decades. Narrowable by relationship or by extension.

#### `embedded-files/pdfa-4f-carries-embedded-files`
ISO 19005-4 Annex A.2 · PDF/A-4f · today `not-this-target`

- **Mitigation** — **none, and it is the only requirement in either part that a document fails by
  holding nothing.** Attaching a file to satisfy it would be adding content no source states.
  **A document that holds a clip a Screen or Movie annotation plays holds something**: the
  section 6.3.1 removal takes the annotation, and the operator's `keep-media = "attach"` on a
  `preserve` row at `annotations/subtype-defined-in-iso-32000-2`, qualified to `4f`, files the clip
  in the tree as the producer wrote it, which meets this row; the refusal names that row rather
  than calling the document empty (ADR 6574).
- **By target** — the answer is plain PDF/A-4, which is what a document with nothing embedded is
  for.
- **From a configuration** — nothing. A configuration that attached a placeholder to satisfy a
  flavour's entry condition would be manufacturing conformance, which is the failure mode this whole
  design exists to avoid.
- **Departure** — **C**, in an unusual direction: departing means writing a file that claims 4f
  while containing none of what 4f exists to carry. The claim would be the only thing the file had.

---

## 12. Optional content

#### `optional-content/configuration-names`
#### `optional-content/order-lists-every-group`
ISO 19005-2 6.9, ISO 19005-4 6.10 · all six · **the `/Order` row built in session 957**
(`Mechanical`); **the name row built as a `supply`** (ADR 1952): `name-template = "Configuration
{n}"`, `{n}` numbered past every name the file uses, in `at-least-a-scan`, `as-shown` and
`keep-everything`; a name two configurations share stays refused. The table default argued below
was not taken, because `A48`'s line forbids the converter filling an absence on its own authority

- **The census** is every group the file references (`pdf_archive::optional_content_groups`), not
  `/OCGs` alone, and a group `/OCGs` leaves out is reported under this row; the completion appends
  it to `/OCGs` and to every `Order` in the same step (ADR 3836).
- **Mitigation** — section 3.8 of the limits document calls both Default work and the review splits
  them. Completing an `/Order` array with the groups it omits, in the file's own order, invents
  nothing: the groups are in the file and the order is the file's. That half is **owed, not
  optional**. A **name** is different — §8.11.4.3 makes `/Name` a label for a user interface, so a
  synthesised one is text no producer wrote, which is why ADR 0955 flagged it as meeting `A48`'s
  line. The honest resolution is that synthesising `Configuration 1` is not an interpretation of
  anything: it asserts no meaning, it fills a slot the clause requires to be non-empty and unique,
  and the report says the label is the converter's. That makes it `supply` with the converter as the
  supplier — the one place in this catalogue where that is defensible, and it should say so out loud
  in the file's history.
- **By target** — none.
- **Repeated names** (ADR 11580) — `repeated-name-template = "{name} ({n})"` answers the other half of the
  clause: the first configuration of a name keeps it and each later one is told apart by a number. A
  configuration the array lists twice is listed once, which loses nothing.
- **From a configuration** — `name-template = "Configuration {n}"` so an operator can choose their
  own wording, or `remedy = "stop"` for an archive that wants no converter-written text in its files
  at all. Both are one line, and the second is a real position.
- **Departure** — **B** for the name (a nameless configuration is a labelling defect), **B** for the
  order. Neither departure is worth taking when the remedies cost this little.

#### `optional-content/no-automatic-states`
ISO 19005-2 6.9 · PDF/A-2b, 2u, 2a · **built** (ADR 1234)

- **What was built.** `--authorise automatic-states`, `Loss::AutomaticStates` and
  `Rewrite::AutomaticStatesRemoved`: the key goes from every configuration the walk reaches — one
  that is an object of its own, one written directly inside an `/OCProperties` object, and one
  inside an `/OCProperties` the catalog states directly. A configuration written inside a
  `/Configs` array that is an object of its own refuses the document by name, which is where the
  `/Order` completion stops for the same reason.
- **Mitigation** — `discard` the `/AS` entry, which is the limits document's section 3.8 Ask: `/AS`
  is what switches layers by zoom, by print-versus-view or by user event, so removing it freezes the
  document into whatever the default configuration states — which is what both parts require a
  reader to render anyway.
- **By target** — **the cleanest kind-A difference in the catalogue**: ISO 19005-4 6.10 keeps the
  key and requires a conforming processor to ignore it. Same effect for a reader, no loss in the
  file. A PDF/A-4 target is strictly better here, and the report should say so.
- **From a configuration** — `remedy = "discard"`, with the cost *the archive shows the default
  layer set and nothing switches*.
- **Departure** — **A**, confirmed, and unusually comfortable: part 4's own answer is *keep it and
  ignore it*, so a departed PDF/A-2 file is doing exactly what a conforming PDF/A-4 file does.
  Narrowing is unnecessary — the key is one key.

---

## 13. What the catalogue found

### 13.1 Mitigations nobody in this project had written down

Sixteen, in rough order of how much they unblock. Each is argued at its own entry.

1. **The 4f preserve** (section 1.2). Under PDF/A-4f — and, for its own material, 4e — *anything
   this converter would otherwise delete as a byte string can stay in the file as an attachment*: a
   rejected ICC profile, a media stream, an unparseable XMP packet, an XFA packet, a halftone or a
   transfer function, the source document itself. One clause turns a long list of `discard`s into
   `preserve`s.
2. **CMaps from the shipped set** (section 5). The 239 Adobe predefined CMaps are already in
   `data/cmaps/` under BSD-3-Clause, so a file naming one the base standard does not predefine can
   have it **embedded** rather than refused. The mapping is Adobe's, not ours, so nothing is
   invented.
3. **External data resolved by a declared tool** (section 2). The refusal's reasoning — *this
   program has no network and will not acquire one* — is about the library and stops being an
   argument once `doc/rfc/0007` section 4 exists. The fetch is the operator's program, under their
   trust, and the result loses nothing at all.
4. **The `ICCBased` alternate space** (section 4.2). Table 65 states what a processor that cannot
   use the profile does; a converter rejecting the profile is exactly that processor, so the
   fallback is `Stated` rather than a loss this project invented.
5. **A document's permissions preserved as a statement** (section 2). The enforcement cannot survive
   decryption; the producer's assertion can, in the report, in `xmpMM:History`, and on a page.
6. **Orphaned objects and the object-count limit** (section 3). A file over ISO 19005-2's limit
   because twenty years of incremental updates left unreachable objects behind converts with nothing
   lost, because the serializer writes only what the document reaches.
7. **Dropping a `FileAttachment` annotation without dropping the file** (section 6). At plain
   PDF/A-4 the annotation is forbidden and the embedded file is not; only the on-page marker has to
   go.
8. **A malformed XMP packet kept as content while a fresh one is written** (section 9). The owner's
   *append or prefix the packet as a page* answers the case the limits document had no answer for.
9. **The XFA packet attached rather than deleted** (section 7). It is XML, so 4f can hold it — the
   owner's *"and only xml"* appearing as a remedy rather than as a departure.
10. **The standard's own XFDF route for form logic** (section 7), which ISO 19005-4 6.4.1 names and
    which only 4f can actually hold — a `preserve` sanctioned by the part itself.
11. **`Identity` for a missing `/CIDToGIDMap` at a part 2 target** (section 5), because ISO 19005-2
    5.1 makes ISO 32000-1 the base document and that edition states the default. The same write at a
    part 4 target is an invention. One requirement, two answers, decided by the target's base.
12. **A multimedia annotation's appearance appended as a page and its media attached** (section 6).
    the limits document's section 3.2 *removal is the only option* is true of the annotation and
    false of what it carried.
13. **A role map supplied by the operator** (section 10) — the best answer in the catalogue to the
    owner's actual question, and the model for `supply` generally.
14. **A 3D stream attached at 4e while the annotation goes** (section 6), which turns a
    `not-this-target` into a document that keeps its artwork.
15. **Removing `/CharSet` and `/CIDSet` rather than recomputing them** (section 5): the base
    standard makes both optional, so the lighter of the two lossless routes was available all along.
16. **Removing a JPEG 2000 colour specification rather than writing one** (section 4.5), found in
    the nine-hundred-and-seventy-first session after two rounds had answered *none*. The sentence
    beside the rule says a conforming processor shall use only the selected colour space and shall
    ignore all the others, so the boxes that fail are the ones the part itself directs a processor
    to ignore; what it costs is §7.4.9's fallback chain and nothing on the page.

### 13.2 Where the answer is honestly *none*

Twenty-nine requirements have no mitigation, and each entry carries the argument. They fall into
four shapes, and the shapes are more useful than the list:

- **The mark is in the content stream** (ADR 0816's fence):
  `graphics/only-operators-the-base-standard-defines`, `graphics/inline-image-interpolation-is-off`,
  `file-structure/inline-image-filters`, `fonts/type3-glyph-procedures-state-their-width`,
  `fonts/actual-text-covers-private-use-characters`, and nine of the ten implementation limits.
- **The file states two things and nothing says which the producer meant**:
  `fonts/cid-system-info-agrees-with-the-cmap`, `file-structure/bound-names-are-valid-utf8`,
  `annotations/normal-appearance-shape` where no `/AS` is stated.
- **The remedy would be a wrong glyph, and a wrong glyph is not a remedy**:
  `fonts/embedded-programs-define-every-glyph-shown`, `fonts/no-notdef-glyph-shown`, the four
  TrueType `cmap` and `/Differences` rules,
  `fonts/truetype-codes-reach-glyphs-by-the-standard-route`, and the bare-name half of the two
  blend-mode requirements.
- **The information is not in the document and nobody but its producer has it**:
  `logical-structure/structure-tree-root`, `metadata/extension-schema-container-fields` where the
  schema is not the operator's own, `metadata/provenance-recorded-action-fields-four`,
  `embedded-files/pdfa-4f-carries-embedded-files`, `file-structure/stream-filters-are-standard`
  outside Table 92's abbreviations.

**None of these is a gap.** ADR 0955's discipline applies: a refusal with an argument is finished
work, and the useful thing a report can add is which of the four shapes it is, because the shapes
have different next steps — the first is *ask the producer to re-export*, the second is *ask the
producer which*, the third is *supply the font*, the fourth is *keep the source*.

### 13.3 Owed, not optional — the refusals no operator should be asked about

Twenty-two requirements were refused although the right answer **loses nothing**. They were waiting
on code, not on a decision, and offering an operator a `discard` to get past one would trade a
permanent loss for a missing afternoon's work.

**Eleven of the twenty-two were built in the nine-hundred-and-fifty-seventh session** (ADR 0957),
and are struck from the list here as they were struck from `decision.rs`'s `REFUSED_BY_NAME`:

- `graphics/rendering-intent-entries-name-one-of-four` — `Stated`, §8.6.5.8's own answer written
  into the entry. An inline image's `/Intent` is refused separately and by the fence.
- `graphics/graphics-state-blend-modes-are-defined` and
  `graphics/annotation-blend-modes-are-defined` — `Stated`, **the array half only**; a bare name
  the standard does not define keeps its refusal, with a sentence that now says which half is
  which.
- `graphics/content-streams-have-an-explicit-resources-dictionary` — `Mechanical`, for a page and
  (ADR 2500) for a form `XObject`, a tiling pattern and an annotation appearance; a Type 3 glyph
  procedure and a form reached from pages whose resources differ are refused as not built yet.
- `graphics/named-resources-are-defined` — `Mechanical` (ADR 2500) for an `ExtGState`, an `XObject`
  and a `Font` whose shows moved nothing but widths; refused by name for the rest.
- `annotations/normal-appearance-shape` — `Stated`, **where the annotation states an `/AS`**.
- `optional-content/order-lists-every-group` — `Mechanical`. Its neighbour
  `optional-content/configuration-names` is answered by a `supply` since ADR 1952, and refused
  without one.
- `fonts/charset-lists-every-glyph-in-the-program` and `fonts/cidset-lists-every-cid-in-the-program`
  — `Mechanical`, by the **remove** route rather than the recompute one. The catalogue offered both
  and the base standard decides — **and session 966 found that the edition named here is the wrong
  one for these two rows**, which bind a part 2 target and nothing else: ISO 32000-2 deprecates both
  keys, ISO 32000-1:2008 does not, and what makes removal lossless at the target these rows actually
  bind is that its Table 122 and Table 124 make both entries optional and give each the same meaning
  when absent — a subset indicated by the subset tag in `/FontName` and by nothing else. The route
  was right; the reason had been written for the other edition.
- `fonts/cid-to-gid-map-present` — `Stated`, **at a part 2 target only**, exactly as the entry
  above reads it.
- `implementation-limits/indirect-object-count` — the **serializer's**, which is what the entry
  said: the writer carries only what the converted document reaches, so a file over the limit
  through accumulated orphans converts with nothing lost. A file genuinely over it is still refused,
  by the output's own verdict.
- `signatures/signature-widgets-meet-the-annotation-rules` — **routing**, as the entry said, and it
  needed a fifth kind of answer in the decision table rather than a rewrite: `Answer::AsUnderlying`
  takes the compound row's decision from the annotation rows it names.

**Four more were built in the nine-hundred-and-sixty-second session** (ADR 0965), and are struck
here as they were struck from `REFUSED_BY_NAME`:

- `metadata/xmp-packet-header-attributes` — `Mechanical`. Byte surgery on the `<?xpacket … ?>`
  processing instruction, declining three shapes rather than guessing at them: no header in the
  window the validator searches, a header padded with one of ISO 16684-1's wide encodings' NUL
  bytes, and a value with no quotation marks to cut to.
- `forms/no-needs-rendering` — `Mechanical`, and **on the refusal of the requirement beside it**.
  §7.7.2's Table 29 deprecates the key, names XFA as its subject and gives it a default of
  `false`; a document still stating an `/XFA` fails `forms/no-xfa-key` and is refused, so no file
  this rewrite reaches had a form for any reader to regenerate.
- `fonts/symbolic-truetype-states-no-encoding` and
  `fonts/non-symbolic-truetype-uses-a-standard-encoding` — `Mechanical`, **with the proof this
  entry asked for**: the font is loaded as the file states it and again as it would be written,
  and every code the content streams showed has to reach the same glyph both ways. A font whose
  program the file does not carry, or whose shown strings outran the survey's budget, is refused.

**Five turned out not to be losslessly buildable at all.** They keep their refusal and lose their
debt: each now carries an argument for why the right answer is a *choice* rather than an unwritten
afternoon, and §13.3.1 has all five — the two duplicate-profile rows
(`graphics/no-icc-space-duplicating-the-output-intent-profile`,
`graphics/separation-alternate-space-does-not-duplicate-a-current-profile`), the two JPEG 2000 box
rows (`graphics/jpeg2000-colour-specification-method`,
`graphics/jpeg2000-one-best-colour-space-specification`), and
`graphics/spot-colourants-appear-in-the-colorants-dictionary` — **and the last of those five did not
stay refused**, which is the correction below. **Nor did the duplicate-profile pair**: ADR 2098
builds it as a statement on conditions that answer both grounds below (section 4.2's entry).

**Two more were built in the nine-hundred-and-sixty-sixth session** (ADR 0973), and are struck here
as they were struck from `REFUSED_BY_NAME`:

- `graphics/one-destination-profile-per-output-intents-array` — `Mechanical`, **the same-profile
  half only**, on a proof rather than on a reading: both entries' destination profiles are decoded
  and the objects are shared only where they are the same bytes under the same stream dictionary,
  so the object that goes carried a copy and no entry changes what it refers its colours to. Two
  entries naming genuinely different profiles keep the refusal, because one destination is then
  discarded; §4.1 carries the split.
- `graphics/spot-colourants-appear-in-the-colorants-dictionary` — `Mechanical`, **where the file
  states a `Separation` array for the colourant itself**, which turns out to need no derivation at
  all. This row had been moved into the fence four rounds earlier on the finding that the entry
  could only be *sampled* from the producer's N-input transform, and both that finding and the
  original entry had read one sentence of 6.2.4.4 and not the next: the subclause requires every
  `Separation` array in a file naming one colourant, in a `Colorants` dictionary or anywhere else,
  to state the same alternate space and tint transform, compared as PDF objects. So where the file
  defines the ink, the entry is *determined* rather than chosen. The sampled route stays owed for a
  file that defines the ink nowhere else.

**Two of the five that were moved out came back, and the second is the nine-hundred-and-seventy-first
session's** (ADR 0982). The two JPEG 2000 box rows —
`graphics/jpeg2000-colour-specification-method` and
`graphics/jpeg2000-one-best-colour-space-specification` — are **not** back on this list, because
they were never owed: they are a `discard` an operator authorises, which is exactly what §0.2 says
this list must not contain. What came back is the *catalogue entry*, which had said **none** where
the honest answer was **an authorised loss nobody had offered**. §4.5 carries the reading; the short
form is that both previous readings asked what value could be written into a `colr` box and neither
asked whether a box could go, and the sentence that answers it is the one after the method's in both
parts. So this list is unchanged, and what changed is §4.5's own four answers: two of them said
*none* and *nothing* where the truthful pair is *`discard`* and *authorise it*.

**The last one was built in the nine-hundred-and-seventy-sixth session** (ADR 0988), and is struck
here as it was struck from `REFUSED_BY_NAME`:

- `fonts/vertical-metrics-agree-with-the-program` — `Mechanical`, by overwriting the program's
  `vmtx` advance field where it already sits. **The list is now empty, and the entry was wrong a
  third time on the way out**: it named `pdf_font::restate` as the writer the row waited on, and
  that module owns the units and the tolerance while the byte surgery is `sfnt.rs`'s. §13.3.1 has
  the correction and the reading of §9.9.1's *preceding* sentence, which turns out to make
  *removing* `vhea` and `vmtx` as lossless as restating them.

**This is the catalogue's most actionable output for the converter itself.** Nearly a fifth of the
refusals were lossless rewrites nobody had written, and every one of them converts documents that
had stopped — with the correction four rounds of building it produced: **of the twenty-two,
eighteen were waiting on code and four were waiting on a decision after all.** A claim that a
refusal is only unwritten work is itself a claim, and it decays the way a ledger row's does —
**and so does a claim that it is not**, which is what the spot-colourant row is now the standing
example of: it was moved out of this list by argument and came back into it by a better one.

**Nothing on this list was ranked by the corpus, and the last one could not have been.** The
veraPDF corpus's conversion figures did not move by a single document when the vertical rewrite
landed: no file in it sets a composite font vertically with a `vmtx` that disagrees. A round
waiting for the corpus to ask would still be waiting, which is `CLAUDE.md`'s two denominators
stated as a fact about this list rather than as a principle.

#### 13.3.1 What building them corrected in this catalogue

Two entries above were wrong about the work and one about the standard, and the corrections belong
here rather than in a session note:

- **The site of a failure is the object a dictionary is *written in*, not the dictionary.** Both
  blend-mode entries and the rendering-intent entry read as though the failing entry were on the
  object the validator names. It usually is not: a graphics state written directly inside a page's
  resource dictionary is reported at the page's object number, so a rewrite that edits the named
  dictionary alone fixes nothing at all. Both rewrites descend the object they are given.
- **`/Intent` is two keys with one spelling.** §8.9.5.1's Table 87 gives an image `XObject` a
  rendering intent and §8.11.2.3 gives an optional content group an `/Intent` of `View` or
  `Design`. The entry did not say so, and a rewrite taking the catalogue at its word would have
  turned a layer's intent into `RelativeColorimetric`.
- **`/CharSet` is deprecated too**, not only `/CIDSet`. The entry gave the part 4 preference for
  removal on `/CIDSet`'s deprecation alone; §9.8.1's Table 122 deprecates both in PDF 2.0, which
  makes *remove* the better of the two lossless routes at every target rather than at one.

Four more, from the four built in session 962 and the five refused there (ADR 0965). Two are
about the standard and two about the work, and the first would have written a wrong file:

- **The vertical metrics entry had the writing direction backwards.** It proposed restating
  `/DW2` and `/W2` from the program "on the same argument that already justifies the horizontal
  case" — and the horizontal case restates the **program**, for the reason that makes the other
  direction unsafe: §9.2.4 makes the font dictionary's numbers what positions a glyph without
  looking inside the program, and §9.7.4.3 gives `/DW2` and `/W2` that role going down the page.
  Restating them moves every glyph on a vertical line. The entry was also wrong about what the row
  waits on: `pdf_font::LoadedFont::program_vertical_advance` already states the program's number —
  the validator's own predicate is built on it — and what is missing is the *writer*,
  `pdf_font::restate`, which rewrites an sfnt's `hmtx` and nothing vertical.
- **The two duplicate-profile rows are neither mechanical nor sited.** ISO 19005-4 6.2.4.2's last
  requirement binds a space that is *used*, so the failure is reported where the content stream
  selected it — a page, with no object — and the colour space array sits in a resource dictionary
  no finding names; siting the rewrite means walking the content streams a second time to decide
  which space was used, which is the validator's reading made again in the converter. And even
  sited it would not be a restatement: §8.6.7 applies non-zero overprint mode only where the
  current space is `DeviceCMYK` or is implicitly converted to it, so the substitution can decide a
  composite §8.6.5.7 leaves open — the very ambiguity 6.2.4.2's NOTE 2 gives as the reason for the
  prohibition. **ADR 2098 reverses both halves**: the uses are the survey's selections and the
  rewrite reaches every array naming the profile, so nothing is sited twice; and the mode acts only
  with overprinting on, which the remedy refuses anywhere in the file.
- **The JPEG 2000 entry was right about the cost and silent about the value.** These two fields do
  live in the JP2 wrapper, and the rewrite is a hundred-odd bytes that touches no sample — but
  every value it could write is a choice. A `METH` outside the three the part admits describes the
  colour in a way the part does not read, so writing one of the three states a colour space the
  box did not; and marking exactly one specification best available, where the file marks none,
  ranks two of the producer's own specifications on evidence the file does not carry. The entry
  also missed the row's second sentence, which requires the *selected* specification's ICC profile
  to conform — the profile-replacement case, not byte surgery.
- **A PDF function cannot call another one.** The colourants entry called deriving a single
  colourant's transform from an *N*-input one "arithmetic rather than policy"; §7.10 gives no way
  to compose functions, so the §8.6.6.4 `Separation` this would write needs a one-input function
  that the general route can only obtain by **sampling** the producer's — an approximation written
  into an archive as though it were their definition. One shape could be exact and is the thing to
  build first: a §7.10.2 sampled transform already states its values on a grid, so the samples
  along one axis are the producer's own numbers.

Three more, from the two built in session 966 (ADR 0973). Two are about the standard and one is
about this catalogue's own habits:

- **A requirement's answer can be in the paragraph after the one its title quotes.** The colourant
  entry above was written twice — once as "arithmetic", once as "sampling, and therefore a loss" —
  and both readings stopped at 6.2.4.4's first sentence. Its second sentence makes every
  `Separation` of one name in a file agree, *including the ones in `Colorants` dictionaries*, which
  settles the value outright for any file that defines the ink anywhere. Neither reading was wrong
  about what it read. Both were wrong about having finished reading.
- **Three rows sharing one refusal sentence were three different waits.** The output-intent group's
  sentence said "a PDF/A entry naming no destination profile, or several entries naming different
  profile objects, or a page's own array doing either", and a reader could not tell that the middle
  clause of it turns on a question the file answers — are the profiles the same bytes? — while the
  other two turn on questions only an operator can. One sentence for several rows hides exactly the
  distinction that decides which of them is buildable.
- **A justification can be right at a target whose base standard never states it.** Walking the
  decision table for rows that cite an ISO 32000-2 clause while binding a **part 2** target found
  three, and none of them wrote a wrong file — ISO 32000-1:2008 states the same rule in two of the
  three cases, and in the third the ISO 19005 clause was doing the work all along. What was wrong
  was the reason written down, which is the thing this catalogue exists to keep. ADR 0973 has all
  three and what each now says.

Three more, from the nine-hundred-and-seventy-sixth session (ADR 0988). One is about the standard,
one about this catalogue's own habit of naming files, and one about the code a rewrite lands in:

- **A clause's neighbour can answer a question the entry did not think to ask.** This row was read
  three times for *which side may move* and never for *whether the table has to be there at all*.
  The paragraph immediately before §9.9.1's vertical sentence lists the TrueType tables that shall
  always be present if the original had them, and `vhea` and `vmtx` are not in it — so the standard
  declines to require their preservation one sentence before it forbids their use, and **remove**
  is a second lossless route this row had beside **restate** the whole time. The entry had even
  predicted it, in the words "it predicts which way *every* agree-with-the-program row should be
  rewritten"; what it did not do was look.
- **Naming a module is not naming a writer.** The entry said `pdf_font::restate` "rewrites an
  sfnt's `hmtx`", which is true of the module's subject and false of its code: the splice, the
  directory update and the checksums are `sfnt.rs`'s, and a round given `restate.rs` alone was
  given the policy and not the mechanism. A catalogue entry that names where work belongs is
  making a claim about the tree, and that claim decays exactly the way a reading of the standard
  does.
- **A rewrite that reaches an object another rewrite already replaces is not a competitor.** Both
  metric restatements replace the same font program stream, and a font disagreeing in both
  directions has to be restated twice into one set of bytes. One replacement map per rewrite
  cannot express that, and the loss is silent — the second write simply never happens. What
  expresses it is one replacement per object plus a set per requirement saying which asked.

Three more, from the nine-hundred-and-seventy-first session (ADR 0982). Two are about this
catalogue's habits and one settles a question it had left open:

- **"There is no mitigation" and "there is no *lossless* mitigation" are different claims, and this
  catalogue conflated them twice on one entry.** The JPEG 2000 colour-box rows were argued through
  two rounds entirely inside the question *what value could be written here* — and every answer to
  that question is a choice, which is true and was never the whole question. Removing what the
  clause itself directs a processor to ignore writes no value at all, and RFC 0007 section 2's
  `discard` had been in the vocabulary the whole time. **An entry whose four answers include *From a
  configuration — nothing* should be read again, because that line is where this mistake shows.**
- **The used box is named by two clauses, one of which is not ISO 19005's.** ISO/IEC 15444-1:2000
  I.5.3.3 — reserve `APPROX`, set it to zero, ignore its value, and ignore every colour
  specification box after the first — is what makes a part-1-era JP2 file's *first* box the used
  one. That file is precisely the file that fails ISO 19005's *exactly one marked best*, so the
  clause that makes the row fail and the clause that makes it fixable are in different documents.
  `CLAUDE.md`'s rule about reading a clause's neighbours extends one step further than it says: the
  neighbour can be in the standard the clause delegates to.
- **The duplicate-profile pair was re-examined against machinery that had arrived since, and held**
  — see §4.2. A rewrite reaching an object of a new *shape* does not site a failure reported
  somewhere else; what sites a rewrite is the finding naming the object. And §8.6.5.7 turns out to
  say outright that the implicit conversion "cannot be specified in PDF", which makes writing
  `/DeviceCMYK` a decision taken away from the processor rather than one restated from the file.
  ADR 2098 later found the decision has no mark to decide in a file that turns overprinting on
  nowhere, and built the pair on that condition.

---

## 14. What the configuration format cannot express

`doc/rfc/0007` section 3 proposes the format, and writing a hundred and eighteen answers against it
is the first test it has had. Ten findings, in the order they cost the most.

**1. A site is finer than a requirement, and the format assumes they are the same.** At least seven
distinctions split one requirement into **two shapes with different answers**, and an operator who
answers the safe shape must not be taken to have answered the dangerous one: a blend mode written as
an array versus a bare name; an inline image filtered with `LZWDecode` versus `Crypt`; a content
stream with no resources dictionary that is a page versus one that is a form XObject; an appearance
dictionary with an `/AS` entry versus without; a static XFA form versus a dynamic one; a
`/CIDToGIDMap` at a part 2 target versus a part 4 one; an unrecognised operator inside `BX`/`EX`
versus outside. `[site."…"]` keyed by requirement identifier alone cannot say any of that. **The
site key needs a shape qualifier**, in the same way RFC 0007 section 4.6 gives it a target qualifier
— and the shapes have to be enumerated by `--remedy-sites`, or an operator cannot discover that the
distinction exists. **Session 992 built the qualifier into the header grammar** — a
`[site."x".shape."array"]` header reads and validates — but no shape-aware *remedy* exists yet, so
a shape-qualified row is inert (like a row for another target), and `--remedy-sites` does not yet
enumerate the shapes. The format slots the shape in; the remedies that read it are the next
converter round's.

**2. There is a fifth remedy kind and it is the one the owner asked about.** section 0.2's `supply`.
Twelve entries reach a mitigation only through it, and it is neither `discard`, `preserve` nor
`derive`: no information moves and no tool runs; a person states a fact the document does not. It
needs its own word precisely because its honesty condition is different — the report and
`xmpMM:History` must say the value came from the configuration rather than from the file. **Session
992's reader recognised it as one of the five remedy words; session 999 built the first of the
twelve** — `embedded-files/associated-file-media-type`, whose own entry calls it the best test of
the owner's question — with both halves of the honesty condition enforced rather than advised: the
conversion report names the supplied value beside the requirement it answered, and the file's own
`xmpMM:History` records that the operator's configuration rather than the document is its source.
The other eleven stay refused with the sentence their requirement carries; each needs its own
rewrite, not another word in the format.

**3. Some sites must be marked *not configurable*.** section 13.3's twenty-two are refused only
because a lossless rewrite is unwritten. If they appear in `--remedy-sites` alongside the rest, some
operator will configure a loss to get past a missing afternoon's work, and the file they archive
will be permanently worse than the one the next release would have produced. The listing needs a
standing for them — *owed*, not *stop* — and the format needs to refuse an answer for such a site.

**4. Predicates have two costs and one spelling.** section 0.2 again: `media-type = [...]` is a key
comparison, while *depart only where the transfer function is the identity* or *where every code
resolves to the same glyph* needs the document examined and sometimes rendered twice. Both are
legitimate and they belong to different risk classes; `--remedy-sites` should say which a predicate
is, and a budget should bound the computed ones.

**5. `on-failure` needs to be a chain for at least one site.** section 6's 3D case wants *transcode,
else attach the original, else drop the annotation*, and that is three answers in preference order.
RFC 0007 section 7 question 4 asks whether to allow a list and warns it is harder to reason about;
the catalogue found exactly one site that needs it and several that would use it, which argues for a
**bounded** chain — a list of remedies, no conditionals, evaluated in order. **The owner answered
it `A57`: `on-failure` picks one alternative, not a chain, defaulting to `stop`.** Session 992's
reader enforces that — an `on-failure` list is a named error — and `keep-everything.toml`'s one
3D chain became a single `on-failure = "preserve"`.

**6. `keep-everything` needs a mechanism preference, or it needs six blocks per site.** The
profile's sentence is *prefer `preserve` wherever it exists, then `derive`, never `discard`*, and
the mechanism that preserves differs per target: attach unchanged at 4f, attach derived at 4, append
as pages anywhere. Written in RFC 0007 section 3's format that is a target-qualified block per
target per site — hundreds of lines saying one thing. **A profile needs to be able to say `prefer =
["attach", "append"]` once** and let the converter pick the first the target admits. That is not a
new mechanism in the sense RFC 0007 section 5a worried about; it is a defaulting rule, and without
it the shipped profile is unreadable. Until it exists, `keep-everything.toml` writes the few sites
whose mechanism differs by target as target-qualified rows — the packet sites' `original`, and
`stop` at the four targets that hold no file for the six rows whose only keeping is an attachment
(ADR 1285).

**7. A profile file has no header, and it needs one.** RFC 0007 section 3's format is a bare table
of sites. A shipped profile has to carry its own name, a one-sentence description an operator reads
instead of the file, and the version of the catalogue it was written against — otherwise a profile
copied between teams cannot be identified, and one written against an older site list fails
confusingly rather than clearly. **This is not the same as the "coherent with" column the RFC used
to propose**: the owner removed that, correctly, because a profile answers refusals and every answer
leaves the file conforming, so no profile is incoherent with any target.

**8. Some remedies need a per-document input, which a fleet configuration cannot hold.** Decryption
needs the document's password. The format can express *what to do*, not *with which secret*, so the
site needs a documented way to say where the per-document input comes from, and `stop` when it is
absent. It is a flag beside the document: `--password-fd` hands over one password and
`--password-list` several, each tried in turn (ADR 10238).

**9. `refuse-any-loss` is the empty file, and that is a problem.** A profile whose every answer is
`stop` names no site, so it is byte-for-byte indistinguishable from having no configuration at all —
and an operator who has to *show* an auditor what their pipeline was told to do cannot. A `default`
key that may only take `stop` costs nothing and makes the statement expressible;
`doc/profiles/refuse-any-loss.toml` uses one and marks it.

**10. The configuration is per site and the outcome is per object.** One document has five
attachments, and the remedy may succeed for three, derive the fourth and fail on the fifth. The
report has to be per object rather than per site, and the report is where an operator's trust in a
queue actually lives. `doc/rfc/0007` section 4.1 says stderr is captured verbatim; what is missing
is that the **result** is a list, not a verdict.

---

## 15. The four shipped profiles

`doc/profiles/` carries them, as TOML in RFC 0007 section 3's format:

| file | its sentence |
|---|---|
| `refuse-any-loss.toml` | every site `stop`; today's behaviour, stated deliberately |
| `at-least-a-scan.toml` | keep at least what a scan of the pages would; convert whenever possible (`doc/profiles/README.md`) |
| `only-metadata-loss.toml` | nothing may be lost but metadata; everything else `stop` |
| `keep-everything.toml` | prefer `preserve`, then `derive`, never `discard`; `stop` before losing |

**Session 992 built the format's reader** (`crates/pdf-archive-convert/src/{toml,config}.rs`),
and all four profiles now load — checked for every one of the six targets by
`crates/pdf-archive-convert/tests/profiles.rs`, so a profile can no longer drift from the format
silently. **Two of the four are expressible as the format stands**, and the two that are not are
the findings — with the note that the format the reader built has since gained three of the keys
section 14 asked for (`default`, the target qualifier, and the shape qualifier), so the gap is
narrower than the drafts:

- `at-least-a-scan` (35 sites) and `only-metadata-loss` (10 sites) use nothing but RFC 0007 section
  3's own shape plus the site-specific keys RFC 0007 section 3 already says a site documents for
  itself.
- `refuse-any-loss` needs the `default` key — section 14's ninth finding — **which session 992
  built**: the reader accepts `default = "stop"` (and only `stop`, section 14 point 9's own limit)
  and refuse-any-loss states it, so today's behaviour is now expressible deliberately.
- `keep-everything` (48 sites) needs **four things the format does not have** — three, since
  session 999 built `supply` at the one site this profile names it for: `prefer`, so one line can
  say *attach where the target allows, else append*; a bounded `on-failure` chain; and per-site
  `keep` lists. Every one of them is marked `NOT-YET-IN-FORMAT` in the file
  itself, which is a more useful artefact than a correct file nobody could maintain — written in RFC
  0007 section 3's format as it stands, it would be one target-qualified block per target per site
  and several hundred lines of repetition.

**Every profile works with all six targets**, and that is a property rather than a coincidence: a
profile answers refusals, every answer leaves the file conforming to the target asked for, and an
answer a target does not admit is `doc/rfc/0007` section 4.6's error naming both — a fact about that
answer, never about the profile.
