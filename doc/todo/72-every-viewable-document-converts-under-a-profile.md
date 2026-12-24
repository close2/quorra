# Every viewable document converts under a profile

Status: **open.** The project owner, 2026-10-15: "The pdf-a converter should be able to convert
*all* pdfs which are viewable", under a profile that is a lower bound on what may be lost, never an
instruction to lose it (ADR 1942). This file is the work that sentence still needs, in order.
Priority: the archive slot's standing list — an archive slot takes the top open item.
Instrument: `cargo run --release -p pdf-archive-convert --example archive_unbuilt -- doc/pdf.js/test/pdfs
doc/corpora` ranks every site `--remedy-sites` counts as not built by the documents failing it,
per target, with its kind (`the-fence`, `not-built-yet`, `not-this-target`). The order below is
that ranking's; re-run it rather than trusting it, and the veraPDF corpus (`doc/veraPDF-corpus`)
separately, because its files are built to fail one rule each.
Catalogue: `doc/pdf-a-mitigations.md`, keyed by the same site identifiers.

## 1. Where a person chooses a profile

- **The window converts, chosen at launch** (ADR 1954): `--archive <target>:<profile>` and Shift+A
  in `quorra`, `quorra-gtk` and `quorra-qt`; `Command::Archive` asks Table 22's bit 11, the host runs
  the verb on a thread through `pdf_archive_convert::profiles` and the one executor, says the report's
  lines and writes `<name>.pdfa-<target>.pdf` beside the document; `quorra_archive` in the C ABI.
  The JSON report carries `profile`. **Chosen after launch** (ADR 1966): Shift+A with nothing
  chosen offers the six targets and the shipped profiles with each one's sentence — `quorra`'s
  card, a GTK and a Qt dialogue — and the window keeps the choice. **Under a password** (ADR 1967):
  a document opened with one converts under it, from the window's `password::Kept`. **Chosen
  again** (ADRs 1985, 2001): Ctrl+Shift+A puts the chooser up on the held choice in `quorra`, GTK,
  Qt, the GTK confined window and through the C ABI; `quorra-confined`, which draws no chooser,
  says how to choose again and converts nothing (ADR 7198). Every window, the confined one included, converts in
  `quorra-transform-worker`, one at a time, stopped by Shift+Escape (ADRs 4441 to 4444).

## 2. The sites with no remedy, by how many documents reach them

Each line: the site, and what its remedy would be. `the-fence` rows are refused by argument
(ADR 0816) and leave this list only by an argued amendment or a departure the owner allows.

**The head of the ranking now** (the counts are the instrument's): over pdf.js and `doc/corpora` no
`not-built-yet` site is left at any target, with documents or without — the last,
`graphics/page-output-intents-have-the-same-shape` at part 4, is **built** where a page's entries
carry one profile (ADR 5573; what stays refused is the catalogue entry's). What the census ranks is
`the-fence` — `file-structure/bound-names-are-valid-utf8`, `…/page-tree-holds-a-page-it-counts`,
`…/page-tree-node-kids-is-an-array`, `…/inline-image-filters`'s `Crypt` half, `fonts/cmap-uses-only-predefined-cmaps`,
`graphics/rendering-intent-operator-names-one-of-four`, at 2a `logical-structure/structure-tree-root`
and `fonts/actual-text-covers-private-use-characters` — and `not-this-target`: part 2's section 6.1.13 limits, 4f's attachment, 4e's 3D stream format. A slot
here takes a fence site by argument (ADR 0816), the largest first, or the veraPDF corpus's ranking.

The census counts the documents whose *source* fails a site, so a site a remedy answers in part
keeps its count: `bound-names-are-valid-utf8` is reached by 6 pdf.js and `doc/corpora` documents
and 8 of the veraPDF corpus, of which the converter refuses 1 and 6 under `as-shown` (`issue5010`
and every colourant, structure type and nameless-program witness). **Built**: a font name the
file's own program does not carry goes with the program this conversion embeds (ADRs 2846, 3210),
and a font only a resource entry no content stream names reaches leaves the output with the entry
(ADR 8437, `issue3521`). **Fenced by argument**: a colourant or structure type name, a CFF
program's own Name INDEX (Technical Note 5176 only recommends ASCII there, so renaming it chooses
a name), and a TrueType program with no `name` table, whose name §9.6.3 derives from the host
system. `file-structure/inline-image-filters` (7 in the veraPDF corpus, 0 in pdf.js and
`doc/corpora`) is **built for `LZWDecode`** (ADR 8453): §8.9.7 has the bytes after `ID` treated as a
stream's data and lists `FlateDecode` for an inline image, so the data is written as one
`FlateDecode` inside its `BI` … `EI`, every decoded byte the same — a closed exception of
`doc/pdf-a-conversion-limits.md` section 5.2. Six of the seven convert under `as-shown` at 2b and
4; the seventh names `/Lzw`, which no table lists, and keeps the fence with `Crypt`.
`fonts/actual-text-covers-private-use-characters` (14 and 5, at 2a only) keeps its fence: an
`/ActualText` is evidence of what a character meant, which Level A exists to require, and none
of the 19 witnesses states it anywhere a converter could carry it from (ADR 8469).

1. `optional-content/configuration-names` — **built as a `supply`** (ADR 1952): the three shipped
   lower-bound profiles name a configuration that states none `Configuration {n}`. Left: a name
   two configurations share (no corpus document does).
2. `graphics/only-operators-the-base-standard-defines` (fence) — an operator the standard does
   not define. **Inside a `BX`/`EX` section: built** (ADR 8302): §7.8.2 and Table 33 have it
   ignored with its operands, so both are taken out under `content-as-drawn`. Left, fenced by
   name: one outside a section with an operand before it, where §7.8.2 states an error and what
   the page means is this reader's tolerance.
3. `fonts/embedded-programs-define-every-glyph-shown` (fence) — a shown code the program has no
   glyph for: 29 pdf.js and corpora documents at 2b, 22 of the veraPDF corpus. The row asks
   `pdf_font`'s own `glyph_index`, which carries ADR 1943's step, so every code it counts is one
   that route already failed to reach; it cannot move the count further.
4. `graphics/no-transfer-function-in-a-graphics-state` — **built**: every `/TR` `Identity` is a
   statement (26 of 27 documents; ADR 1952 section 3), any other function the loss
   `transfer-function`, kept in `xmpMM:History` before it goes. Both shipped profiles say `stop`:
   a printer applies the function as a screen does, and the witness (`issue6931_reduced.pdf`)
   turns to a negative without it (ADR 1964). `/TR2` other than `Default` — **built** (ADR 1978
   section 6): written `Default`, the same statement or the same loss; veraPDF's
   `6-2-5-t02-fail-a.pdf` is its witness. Left: a function past the record's bound, refused.
5. `graphics/named-resources-are-defined` — **built** (ADR 2500): a name nothing defines gets an
   empty resource of its category (a graphics state with no parameters, a form with no area, a
   Type 3 font that paints nothing at width zero where the shows moved nothing but widths), and a
   form, pattern or appearance that states no resources is given its page's. A colour space is
   **built** at the loss `content-as-drawn`: written as the `DeviceGray` this reader draws it in,
   refused where the dictionary states a `/DefaultGray` (ADR 8733). Left: a pattern or a shading
   (no empty value), a font whose text moved more than its widths, a
   Type 3 glyph procedure's names, and a form reached from a page that inherits its dictionary from
   the page tree where section 6.2.2's rewrite writes no copy on that page; where the viewer draws
   such a page, the loss can be stated on an appended page under the profile. A form reached from
   pages whose resources differ is **built**, a copy per page whether the page names its dictionary
   as an object (ADR 2523), writes it in its own page dictionary (ADR 8310), or inherits it and is
   written its own copy of it (ADR 8381).
6. `file-structure/stream-filters-are-standard` — **built for Table 92's abbreviations** (ADR
   1952: the name written in full, the bytes kept). Left: `XXXDecode`, `BrotliDecode`, `DCTecode`,
   names this tree does not decode.
7. `implementation-limits/values-written-in-content-streams` (not this target) — part 4 lifts it.
8. `fonts/non-symbolic-truetype-differences-are-listed-names` — **built**: the restated `cmap`
   (ADR 2520), and first ADR 1942's names widened (ADR 8309): a name outside the Adobe Glyph List
   is replaced by the list's name for the character the `/ToUnicode` states, proved by loading the
   font again; where it states several characters or an unlisted one, by the list's name for a
   character the program's (3, 1) subtable maps to the glyph drawn (ADR 8382). Left: a code the
   `/ToUnicode` does not map, or whose glyph no listed character reaches, where the restatement
   also refuses.
9. `graphics/no-halftone-name` — **built** as the loss `halftone-name`, `discard` under `as-shown`
   (ADR 1965): `endchar.pdf` converts to 2b. `graphics/halftone-type-is-one-or-five` and part 4's
   `…-no-halftone-origin-…` — **built** as the loss `halftone` (ADR 2034): a threshold halftone's
   graphics states set `Default`, and `HTO` goes. Part 2's `…-no-halftone-phase-…` — **built** as
   a statement (ADR 2035): no base standard defines `HTP`. `graphics/no-overprint-mode-one-under-icc-cmyk` —
   **built** (ADR 1978): the states that set mode 1 for `ICCBased` marks state 0, a statement where
   they govern no `DeviceCMYK` mark (`2018-Lee-Fatherinclusiveperinatal.pdf`, whose next refusal
   is a standard-14 font) and the loss `overprint-mode` where they do (`102952.pdf`, which
   converts to 2b under `as-shown`); a mark in a four-component blending space is refused.
   `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires` — **built** (ADRs 1979,
   1990): a profile drawn through that lacks only `desc` or `cprt` takes the operator's
   `description`/`copyright` (three shipped profiles state both; `issue14814.pdf` converts to 2b,
   pages identical), and one not drawn through is written as its Table 65 alternate with the
   output intent its device space needs (`435321.pdf`, refused elsewhere). Its part 4 row
   (`…-their-version-requires`) — **built** (ADR 2006): the same three answers, the profile held
   to the edition its header names; no corpus document reaches it, fixtures are its witnesses.
   The XMP edition (ADR 1991): part 2 identifies the XMP Specification only as its September 2005
   edition, so a predefined namespace's undefined name needs a container; `102952.pdf`'s 2b
   output now passes veraPDF. Then
   `file-structure/bound-names-are-valid-utf8`,
   `fonts/symbolic-truetype-program-has-a-usable-cmap`, `fonts/cid-system-info-agrees-with-the-cmap`,
   `fonts/non-symbolic-truetype-program-maps-every-code`, `graphics/inline-image-interpolation-is-off`
   — each reached by a handful; the catalogue entry says what each would be.
10. Part 4 only: `annotations/file-attachment-only-in-embedded-file-files` and
    `annotations/three-dimensional-only-in-engineering-files` (a retarget to 4f or 4e is the
    answer), `fonts/type3-glyph-procedures-state-their-width`, `fonts/actual-text-states-no-private-use`.
11. Level A only: `logical-structure/structure-tree-root` (fence — auto-tagging; 2u is the answer)
    and `logical-structure/role-map-terminates-at-a-standard-type` — **built as a `supply`** (ADR
    1990 section 6): the operator's `role-map` table; the eleven PDF 1.7 namespace types are
    standard (section 7), which the census's 2a count measured as unmapped. The census still counts it
    because the shipped profiles leave the table empty; a refusal names each type it waits on (ADR 9367) and the standard types it could map to (ADR 9391).

**Over the veraPDF corpus** no pdf.js or `doc/corpora` document reaches a `not-built-yet` site
at 2b, so that corpus ranks them: `graphics/destination-profile-class-and-colour-space` (9) —
**built** where this reader does not draw through the profile and the slot is RGB (ADR 2007) and
where it does (ADR 9816) — and
`graphics/halftone-transfer-function-only-where-required` (3) — **built** as `/TR`'s third row
(ADR 2007; its witnesses are PDF 2.0 files, refused at 2b by their header) — and
`…-carries-the-tags-its-class-requires` with `…-states-a-correct-profile-id` (2 each, one witness
failing both) — **built** where the header alone fails them (ADR 2021): a version 5 header on a
profile written in ICC.1:1998-09's tags and types is restated 2.2.0, a stale `Profile ID` is
written as the digest; `6-2-3-t01-fail-d` converts to 2b and 4 — and
`graphics/halftone-type-is-one-or-five` (2) — **built** as ADR 2034's loss, its witness
`6-2-5-t03-fail-a` holding one threshold halftone where the validator had counted three: two were
graphics states its `ExtGState` table names, now not halftones — and
`graphics/no-halftone-phase-in-a-graphics-state` and
`graphics/pdfa-output-intent-states-a-destination-profile` (1 each) — **built** as ADR 2035's
statements, a `Custom` PDF/A entry stating no profile given its construction's — and
`metadata/extension-schema-structure-fields-are-described` (1, `6-6-2-3-3-t03-fail-b`) — **built**
as ADR 2050's statement, the field described in its own value type; no `not-built-yet` site the
veraPDF corpus reaches is left at 2b or 2u. A part 4 output now writes the identification
namespace erratum #123 states, `http` (ADR 2051), which was the intent witness's one veraPDF
failure. `annotations/three-dimensional-only-in-engineering-files` (19 at 4) — **built** as the
subtype rows' loss and their `preserve` (ADR 2051 section 4), `6-3-1-t01-fail-d` converting to 4
with its poster drawn where it was under `as-shown`. At 2a,
`logical-structure/element-and-property-list-language-identifiers` (41 with the veraPDF corpus)
and `…/catalog-language-identifier` (22) — **built** as ADR 2066's loss, the entry stating
§14.9.2.2's unknown language, and its `supply` of the operator's tag, an inline property list
respelled in its content stream (ADR 2067), and a tag beside bytes with no character written as
that tag at no loss (ADR 9814); 32 of the 63 witnesses convert, veraPDF-compliant, and
the rest stop elsewhere. `annotations/file-attachment-only-in-embedded-file-files` (16 at 4) —
**built** as the subtype rows' removal with the file its `/FS` names filed in `/EmbeddedFiles`
(ADR 2067 section 4); `6-3-1-t01-fail-f` converts to 4 and 4e, veraPDF-compliant, its icon kept
under `as-shown`. The field description is also the operator's `supply` now
(`field-descriptions`, ADR 2082), the converter's sentence for any field it does not name.
At 2b, 2u and 2a the census ranks no `not-built-yet` site with a document. At part 4,
`graphics/no-destination-profile-reference` (1, `6-2-3-t04-fail-a`) — **built** where the intent
embeds its profile (ADR 2083), converting to 4 and 4e. The two duplicate-profile rows (6 and 2,
veraPDF's `6-2-4-2-t03-fail-a` to `-f` and `6-2-4-4-t01-fail-i`, `-j`) — **built** as ADR 2098's
statement, an `ICCBased` array over the profile in force at every use written `DeviceCMYK` in a file
that turns overprinting on nowhere; all eight convert to 4, veraPDF-compliant, pages byte-identical.
`graphics/icc-profiles-conform-to-the-base-standard` (2, `ISO 32000-1/6-2-3-2-t01-fail-b` and
`Undefined/6-2-3-2-t01-undefined-a`, both its `N` sentence) — **built** as ADR 2099's statement, `N`
written from the profile's header. At part 4 the census now ranks no `not-built-yet` site with a
document.

**The validation that did not end, ends** (ADR 1953): Isartor's `6-1-12-t01-fail-a.pdf` (ten
thousand pages in one `/Kids` array) cost 269 s per target in quadratic page lookups and costs
1.5 s with `Pages::every`'s one walk. No gate walks `doc/veraPDF-corpus`; the census over it is
the instrument (`examples/archive_unbuilt -- doc/veraPDF-corpus`).

## 3. What the two shipped lower-bound profiles still owe

**Not owed, by the owner's word**: an annotation stating no flags is not given Print by a run
without a profile (`doc/questions/A448`, which adopts the question's recommendation to keep it
as it is). The site,
`annotations/flags-entry-present`, asks for `--authorise annotation-printing`; the three keeping
profiles answer it with `preserve` (ADR 1942).

- **`as-shown`'s `printable-and-visible` split is built** (ADRs 2210–2211).
  `hidden-at-rest` discards Hidden/NoView with Invisible/ToggleNoView clear;
  `visible-nonprinting` preserves missing Print with forbidden flags clear.
  Mixed objects retain separate report decisions. Negative/malformed flags,
  Invisible/ToggleNoView and discarded widgets remain refused. Closed reciprocal
  hidden markup/Popup pairs may leave together only with independent discard answers,
  once-only same-page membership and no extra relationships (ADRs 2218–2219);
  other linked structures remain refused. Missing F keeps the independent
  flags-entry-present policy.
- **`at-least-a-scan` keeps what a forbidden annotation drew** (ADR 8942). Its four rows (the two
  subtype rows, 3D, file attachment) answer `preserve`, `placement = "append"`, `on-failure =
  "discard"`: the annotation goes, its normal appearance stays where §12.5.5 had it, and an
  annotation whose marks no page can carry (no producer's appearance stream, no rectangle, no page
  boxes, a tagged document at Level A or Level U) goes with them, named on its line of the report
  and in `xmpMM:History`. The row grants `forbidden-annotation`, so section 6.3.3's appearance row
  for the same annotation is answered by the same removal. `as-shown` keeps `stop` there. At 2b and
  part 4 the profile takes `tagging-of-preserved-marks` (A2596, ADR 9358): a tagged document's marks
  stand outside its tree on an appended page, and a PDF/UA claim goes with it, named in the report.
- **A font this machine draws from a face of its own** (ADR 0270), the reading (ADR 2162). The file
  carries no face and §9.5's NOTE 5 leaves the face of such a font to the processor, so embedding
  the shipped face loses nothing the file states. What it loses is what this viewer's window
  showed on this machine: the machine's shapes. A printed copy carries whatever face the machine
  that printed it had, so `at-least-a-scan` answers the loss `machine-face` with `discard`. `as-shown`
  keeps `stop`, since the window drew those shapes. No owner's word is needed: an operator who
  wants the machine's shapes kept names that face with `--font`, which is already the statement
  §9.9.1 asks for. Where the page shows a code the shipped face lacks, a mark would be lost, and
  both profiles refuse. A font that already states a descriptor and whose dictionary needs no
  restating — on this machine, every TrueType font whose name `substitute::find` matches to an
  installed face — is the same loss and is named by it (ADR 2279, which has the census).
- **Pol.pdf's `DeviceCMYK`** is answered. Part 2 takes the inks' `ICCBased` `/DefaultCMYK` (a
  statement within a level) or, under `at-least-a-scan`, the shipped press as `press-assumed`; the
  §10.4.2.5 `DeviceN` default is written only where neither can be, as the loss `cmyk-by-formula`
  (ADR 4065). The renderer's route stays: §10.3.2 and §10.4.2.1 rank an ICC route above the formula
  (ADR 8421). At part 4 the same page takes the same default beside its RGB intent (ADR 2747).
- **Pol.pdf at 2u is refused by its clause, not owed.** Its Type 3 names `/0`…`/7` are in neither
  the Adobe Glyph List nor Annex D, and §9.10.2 derives no character from them (ADR 5974). The one
  route left would be a fifth amendment, the photograph for such a font, which is the owner's to
  propose and not this file's to owe.

## 4. What the two lower-bound profiles still refuse over the veraPDF corpus, by group

The instrument: `cargo test --profile gates -p pdf-archive-convert --test archive_corpus --
--ignored --nocapture the_shipped_profiles` lists, per profile and target, every requirement that
refused a document, the kind of *no* (or `output-fails`, the second verdict's), the sentence's first
clause and the witnesses. Its counts are the record's (`doc/history/1639`), not this file's. The
groups, in the order a slot should take them:

1. **Remedies RFC 0007's shapes can still build.** (`metadata/extension-schema-container-fields`
   with nothing in the file to complete it was the largest group at 2b: its `discard` is built,
   and takes only the incomplete descriptions where the container is one bag holding complete
   ones beside them — ADR 2131.)
   `annotations/subtype-defined-in-iso-32000-1`
   under `as-shown`, whose `preserve` "by keeping" is section 3's owed item: an annotation with no
   `/AP` the window draws nothing for is removed with no page (ADR 8470: veraPDF's `6-3-3-t01-fail-r`,
   `-t` and `-x` convert); a `Sound` (`-q`), whose icon is this program's picture, keeps the refusal.
   `metadata/provenance-recorded-action-fields-four` at part 4 under both profiles: an `xmpMM:History`
   entry stating no `action` or no `when` is removed at the loss `metadata-property`, both shipped
   profiles' metadata yardstick (ADR 8501; veraPDF's `6-7-5-t01-pass-b` and `-c` convert). The
   groups above it in the ranking are argued: the write modes (ADR 8487), part 4's collection pair
   (ADR 8502), a CFF Private DICT past the program's
   end (ADR 8502: damaged Flate data, bytes the file no longer holds). The named part 4
   `6-2-4-3-t04-fail-n` case is **built** (ADR 2230): it has no catalog intent, a CMYK
   page intent and a neutral Gray page group. A closed all-context proof permits the
   existing `/DefaultRGB` writer beside the actually prepared shipped sRGB profile.
   Other independent targets, arbitrary consumers and producer/supplied RGB profiles
   remain outside that proof; this is not a general page-intent remedy.
   `annotations/printable-and-visible` under `as-shown` at part 4: an annotation whose flags, read
   without an `Invisible` bit Table 167 gives no meaning on a standard subtype, already pass is kept
   with that bit cleared, whatever the configured shapes answer (ADR 8605; veraPDF's
   `6-3-2-t02-fail-a` converts). `at-least-a-scan`'s site-wide removal keeps it the same way, and
   where it then removes nothing the row is mechanical (ADR 8621). `-e`'s ToggleNoView beside a clear
   NoView is the flag shape `hidden-on-hover`, which both shipped profiles answer `preserve`
   (`doc/questions/A2551`, ADR 8677): the bit is cleared, the line stays drawn and printed, and the
   hiding under the pointer is the loss named per annotation in the report and in `xmpMM:History`.

   **Built: the Type 1 `BlueScale` group at `content-as-drawn`** (ADR 8805). A `BlueScale` past Adobe
   Type 1 Font Format section 5.6's restriction decides only how a hinting rasterizer suppresses
   overshoot, and this reader draws Type 1 unhinted, so `pdf_font::type1::with_format_followed` writes
   the largest six-place decimal within it, or adds the entry where section 5.6's default is past it,
   and the row loses `content-as-drawn`. Proved on the eight sources: a copy changed in `BlueScale`
   alone draws all 553 pages byte-equal. Six convert under `at-least-a-scan`. `issue845r` (a `seac`
   departure) and `3253-Article…` (a real `BlueShift`) join ADR 8023's singletons, refused by name.
   **Built: `metadata/extension-schemas-embedded`'s qualified values** (ADR 8806). The 13 files'
   `desc:version` is a qualified text (ISO 16684-1 section 7.8), which the type namer read as a structure
   in two namespaces. It now reads it as ADR 8581's rows do. Nine convert under `as-shown`. Four stop on
   `forms/no-xfa-key`, and two keep a real two-namespace structure under `no-data-loss`.
   **Built: `embedded-files/embedded-file-is-itself-pdfa`'s causes, each named** (ADRs 8862, 8863). Under
   `no-data-loss`'s `stop`, 13 files across pdf.js and `doc/corpora` refused with one sentence listing five
   causes. Each cause now has its own sentence, and a PDF or image the drawing refused carries the drawing's
   own refusal as the cause. By cause: **not decoded** `auth-event-ef-open` (an `/EFOpen` crypt filter);
   **the face** `bug1997343` (19 file specifications of UTF-8 MathML and HTML); **the page budget** `064034` (18 of
   one `.joboptions`); **not text, `derive`'s** (RFC 0014) `multimedia_annotations` (media clips), `fileAttachment`
   (`.WQ2`), `fileAttachment_fileAttachmentAnnotation` (`.WK1`, at 2b), `embedded_zip` and
   `null_PDComplexFileSpecification` (`.docx`); **the drawing's own refusal** `issue18030` at 4 (an inner
   `/Trapped` name), `digitally_signed_3D_Portfolio` (an inner undescribed schema property at 2b, an action at
   4), `preEnc_20141025_105451` (`48.rcpt.pdf`'s signature), `testPDFPackage` and pdfbox's `attachment.pdf` (a
   drawn page in a tagged document). UTF-8 XML was already laid out as text under `MOST_BYTES_AS_TEXT`; a test
   now holds it under `stop`. No file changes verdict: the work names, it converts nothing more.
   **Built: the count bound at the page budget** (ADR 8902). `MOST_ATTACHMENTS_AS_PAGES` is `preserve::MOST_PAGES`,
   64: every laid-out file spends at least one appended page, so the count refuses no file the page budget admits.
   No verdict changes. The two files the count alone refused now meet the next cause: `064034` (18 × 29 KiB of
   text) meets the page budget, and `bug1997343` meets the face rule, since no font it holds and no shipped face
   can set every character of its MathML and HTML (ADR 1014, `doc/questions/A47`).
   **Built: `graphics/no-reference-xobjects` under both lower-bound profiles** (ADR 8903). ADR 1285's `preserve`
   drops the `Ref` entry and keeps the producer's proxy form. A host supplies no referenced file by default (ADR
   1101), so the window and a print both draw the proxy. veraPDF's `6-2-9-2-t01-fail-a` (2b) and
   `6-2-8-2-t01-fail-a` (4) convert under both profiles.
2. **Converter defects, owed a fix and a test.** None is open. Every `xmpMM:History` entry was
   audited against the question that writes the packet (ADR 8701). Seven were lost from a source that
   already claimed its target, and they are now written. `6-6-2-3-3-t02-fail-c` at 2b was the
   last: its container describes `fs:property1` with no `pdfaProperty:name`, so both section
   6.6.2.3.3's row and section 6.6.2.3.2's fail, and the container's `discard` takes `fs:property1`
   with it. The describing editor then found nothing to describe and refused with the
   `NOT_ASKED_FOR` placeholder; the row now takes the discard's decision, and `-c` converts under
   both profiles (ADR 8653). The placeholder's other returns were audited after it (ADR 8678): the
   fresh packet's and the packet's are unreachable where their reason is read, and the information
   dictionary's, reached at part 4 by a trailer `/Info` that is no dictionary, now names that
   cause. (Before it, `6-6-2-3-1-t07-pass-j` and `-fail-j`
   were the validator's: a value stated with qualifiers through ISO 16684-1 section 7.8's
   `rdf:value` was read as a structure field in the RDF namespace, so a conforming packet was replaced
   and its page had no face; it is now the value it qualifies, `-pass-j` conforms and `-fail-j`
   converts by removing its `rdf:Seq` `xmp:Identifier` — ADR 8581. `6-1-3-t01-fail-b`'s `/ID [<><>]`
   was the one before: the whole-file rewrite carried the source's empty first identifier as §14.4's
   permanent one, so the output failed section 6.1.3 again; a first element shorter than ISO 32000-2
   Table 15's sixteen bytes is no permanent identifier, and the output is then written as a first
   file — ADR 7229. `6-6-1-t01-fail-m`'s `Trans`
   action in a widget's `/AA` was another: the edit was tagged with the `/AA` rule nobody failed,
   so the rewriter skipped it, and it is now the type rule's. A PostScript XObject the page invokes
   was the other: ADR 2115 writes it as a form that draws nothing.)
3. **The colour family the profile in hand cannot answer.** `DeviceCMYK`, or a group blending in
   it, beside an RGB intent at part 4, and such a group at part 2. **Part 4's `DeviceCMYK` row is
   answered under `at-least-a-scan`** by the loss `press-assumed`: the CMYK profile this program ships
   is written as the `/DefaultCMYK` and named in the report and in `xmpMM:History` (A694 item 2,
   ADR 2518), or the operator's own press where their configuration's `[profile] press` names one
   (A784, ADRs 2704 and 2705); `as-shown` stops there, and a group at part 2 keeps its refusal,
   since part 2's other licence states no press. The rows below it are refused as before — the group, base
   and alternate rows by the output's verdict; the operator's
   `--output-intent-profile` with the press's CMYK profile answers every one, as an `ICCBased`
   `/DefaultCMYK` beside the file's own intent (ADR 2130). `a_supplied_press_profile_answers_the_
   colour_family_refusals` is the census with one supplied. `DeviceRGB` inside a group blending in
   a CMYK or grey `ICCBased` space remains item 1's context-proof obligation, except
   the narrow page-intent case already handled there.
4. **Refusals the standard forces.** The content-stream fence (ADR 0816): a `.notdef` glyph or a
   code the embedded program lacks, an undefined operator, an inline image's filter or intent, a
   hexadecimal string's digits, a content stream naming resources it has no dictionary for, an
   annotation with no appearance whose subtype clause states no artwork. Section 6.1.13's limits
   at part 2 (`not-this-target`; part 4 lifts them). Data outside the file nobody handed over.
   A PDF 2.0 header at part 2. A part 4f file with no attachment, a 3D stream neither U3D nor PRC.
5. **Losses both profiles leave at `stop` by their yardstick.** Transfer functions, halftones under
   `at-least-a-scan`, image interpolation: section 3's argument stands, and an operator's
   `--authorise` answers each.
6. **`not-built-yet` sites each reached by one to three witnesses**: the JPEG 2000 rows (a
   component deeper than sixteen bits is written back as JPEG 2000, ADR 2484; the corpora's
   count of such images is in `doc/history/1825-a-deep-jpeg-2000-image-is-written-back-as-jpeg-2000-and-the-census-finds-none.md`), the
   composite font rows (`cid-to-gid-map-present` for a stated name other than `Identity`, which
   this reader draws as nothing and `doc/questions/Q2370` asks about — an absent entry is written
   for a 1.x label by ADR 2246 and for a 2.0 label at the loss `cid-to-gid-map-as-read` by ADR 7157,
   `embedded-cmap-states-its-own-write-mode` (the operator's: Table 118 and §9.7.4.3 each name
   one statement the authority, ADR 8487), `cid-system-info-agrees-with-the-cmap` at part 4 (its
   program names a third collection; at 2b the program's `ROS` settles it, ADR 8486),
   `font-programs-embedded`'s shapes, the TrueType route), `spot-colourants-appear-in-the-colorants-dictionary`
   with no Separation of its own, `graphics-state-blend-modes-are-defined`,
   `normal-appearance-shape`, `role-map-terminates-at-a-standard-type`
   at 2a. The catalogue entry of each says what its remedy would be.
7. **A shown code the file states no character for, at Level U and A.** It reports `not-this-target`
   (ADR 8485), and where it is the only fault it costs the person the whole document. No character can be
   *derived*, and that is all ADR 8485 decided. ISO 19005-2 section 6.2.11.7.2 asks a value of each code
   and refuses three, U+0000, U+FEFF and U+FFFE, so a value that says the character is unknown meets it.
   It is a loss to name, one for every font with such a code, redrawn (ADR 10026) or the producer's own.
   The mitigations:

   | mitigation | what it keeps and what it costs |
   |---|---|
   | `U+FFFD` for each such code, at a loss of its own | the page, its font and every stated character; the unknown ones read as "unknown character", all alike. Meets Level A too, because it is not a private-use character |
   | one private-use character for each font and code | as above, and equal codes stay equal in the text; no meaning outside the file, and at Level A section 6.2.11.7.3 asks an `/ActualText` of each, which the fence keeps from the content |
   | the page as a picture | the shapes; every character of the page is lost, the stated ones too. `offered` in `fonts/photographed.rs` admits no picture at these levels |
   | a table the operator supplies | everything, where somebody knows the characters |
   | this viewer's guess, at a loss of its own | often the right text and often `!"#$`; it reads as the producer's statement to everybody after (ADR 10001) |
   | `--or-else-to 2b` | everything but the level asked for; built (ADR 2499) |

   Recommended: the first, taken by every shipped profile but `refuse-any-loss`, and the second as an
   option none takes. What the file does state comes first: `to_unicode::derive` still refuses a font whose
   embedded program maps its glyphs by Unicode (`not-built-yet`), where `LoadedFont::stated_text` reads it.
   `doc/pdfa-remedies.md` lists `to-unicode-present` as owing no remedy, which this item contradicts.

The other corpora — pdf.js's test documents and `doc/corpora`'s four collections, files real
producers wrote — are swept at each part's lowest level by
`the_shipped_profiles_list_what_real_producers_files_refuse_on`, which prints the same census and
names as `FAILED` any document the verb errors or panics on. Its counts are `doc/history/1655`'s.
Its largest refusal, a standard font stating no descriptor, is built (ADR 2146), and so is the
Table 124 pairing a shipped face of the other kind met (ADR 2147). `fonts/font-programs-embedded`
no longer refuses over the viewer's horizontal fitting: removing it is the loss
`substitute-stretch` on every route that embeds the shipped face (A566, ADR 2262), `at-least-a-scan`
discards it and `as-shown` stops on it, and one decision names it beside `machine-face` where a
document needs both. Of ADR 2179's eight, four convert; the other three failed the output's second
verdict on a font rule the fitting refusal had hidden, each the converter's, and now convert under
`at-least-a-scan` (ADR 2278): a `Differences` array naming `.notdef` is restated once the dictionary
is `TrueType`, and a descriptor flagged Symbolic beside the Latin encoding it is given says
Nonsymbolic. The two Symbol refusals had a missing
code-to-name table when TrueType became CFF; stating the source selections clears that font
refusal, while their independent content-stream fences remain. The direct-resource and
machine-face cases were addressed in ADR 2162; `machine-face` remains a named loss, accepted by
`at-least-a-scan` and stopped by `as-shown`.
The sixteen refused because "no face this program ships has a glyph" were no script: fifteen show
a code their own encoding sends to `.notdef` — unnamed (a line feed, a control code, Annex D.6's
unencoded 0200–0215) or `.notdef` written into `/Differences` — and one shows `Delta`, which the
shipped serif lacks. A48's empty glyph is built where the face is a CFF one and the font states no
descriptor (ADR 2458): `ZapfDingbats.pdf` and `issue4304.pdf` convert; the `glyf` half is the
fence's, since every name that reaches a glyph under a non-symbolic `TrueType` dictionary states a
character; a font stating its own descriptor is refused by a sentence of its own, and the seven
govdocs files it holds stop at the content-stream fence besides.
Its largest refusal at part 4 over the two corpora together, an embedded Type 2 CIDFont stating
no `/CIDToGIDMap` in a file labelled PDF 1.x, is built as a statement under both profiles (ADR
2246). Its largest in pdf.js alone, a composite font nobody named a program for, stays refused by
name: every shipped face is a simple font's, and `doc/history/1706` says what a remedy would need.
The next two are answered (ADR 2294). `fonts/to-unicode-values-are-usable` at part 4 — 32 pdf.js
composite fonts whose `CMap` states U+0000, U+FEFF or U+FFFE, nothing derivable from a CID — is a
restatement of the producer's `CMap` without those statements, which part 4 admits because it only
recommends a mapping; part 2 at Level U and A takes it only where no shown code loses its mapping.
The content-stream fence's 33 `doc/corpora` documents are damaged streams (§7.8.2 makes the page an
error), named in the mitigations entry and refused. The five part 4 outputs veraPDF failed at
6.2.10.4.1 were none of them a `FontFile3` with no `Subtype`: three hold a program filed under a key
or name its bytes contradict, which `fonts/font-programs-filed-by-their-format` refiles
(`bug921409`, `issue5751`) or refuses (`issue9949`, a `glyf` program under `CIDFontType0`), and two
hold a TrueType collection under `FontFile2` (`issue13193`, `issue9262_reduced`), which the
TrueType Reference Manual's font file — one font, opening with its own font directory — is not, and
which no row of Table 124 admits (ADR 2327): both now convert with the face this reader draws, chosen
by the descriptor's `/FontName` (ADR 0141), written out of the collection as a TrueType program of its
own (ADR 2343). The row cost pdf.js four documents
(ADR 2307 section 3): `issue9949`, `issue11740_reduced` (a Type 1 program under `CIDFontType0`,
veraPDF agrees), and two CFF-flavoured `OTTO` programs under `/FontFile2` in a `CIDFontType2`. Of
those two, `issue5084`'s `/CIDToGIDMap` is `Identity` over a name-keyed CFF, so the dictionary is
retyped `CIDFontType0` with every CID selecting the glyph it selected (§9.7.4.2, ADR 2326), and it
converts; `bug1186827`'s map is a stream whose CIDs are Unicode values sent to glyph indices, so the
CIDs are re-keyed to the glyphs they selected — an embedded `CMap` for the identity encoding and `/W`
by glyph index — and it converts (ADR 2342).

veraPDF's two disagreements on `me450f12project10_report` were this validator's (ADR 2295): an
`xmpMM` structure is now held to the September 2005 edition's `ResourceEvent`, `ResourceRef` and
`Version` fields, and a stream with no profile file signature is short of it at part 2. The
edition's other structured types are held to their fields the same way, and part 4's tag row finds
a stream that is no profile short of the signature as part 2's does (ADR 2318); neither corpus holds
a structure of the new types outside its fields.

The next refusal by count under `at-least-a-scan`, `annotations/normal-appearance-shape`'s pdf.js
documents, was a push button's single normal appearance stream in every one, which the census's
sentence had named as a subdictionary with no `/AS`: a push button's stream is now the one entry of a
subdictionary its new `/AS` selects (ADR 2319), and the check box and radio button half keeps a
sentence of its own. The one larger, a composite font nobody named a program for, is A570's: an `Adobe-Identity` font
whose `/ToUnicode` answers every shown code is re-keyed (ADR 2378), and the rest — no map, or one
that names no character for a code — have their pages photographed where the owner's gate admits
them, under the loss `text-as-image` both shipped profiles carry (ADR 2394); a page that also shows
extractable text keeps the refusal, and `--font` is its answer.

The largest refusal at part 4 a conversion answers, ISO 19005-4 section 6.1.3's "a CreationDate or
ModDate that is not §7.9.4's date", is answered (ADR 2358): a date is read as the text string
§7.9.4 makes it, so a UTF-16BE or UTF-8 date moves; one no reading makes a date, and a value of no
form Table 349 states, is dropped under the row's `unreadable = "discard"`, which the three
metadata-tolerant profiles say; and an empty or dangling `/Info` moves nothing and goes. The
fuzzed documents that converted into files veraPDF cannot parse — a root page node whose `/Count`
is a stream, or whose `/Kids` is no array — fail two section 5.1 rows of their own: a `/Count`
that is no integer is restated from the leaves this reader walks (ADR 2456), so both `91414`
documents and `T02-02_008` convert, and a node with no `/Kids` array is refused by name before
anything is written (ADR 2444); `optimize` and `redact` refuse both shapes (ADR 2457). A font only an annotation's appearance shows is re-keyed where its `/ToUnicode`
answers; the photographed half is deferred with no corpus witness (ADR 2445). A font substituted
beside a photographed page is reported only where the output still holds it (ADR 2454). A Type 0 font whose `/DescendantFonts` is
not the one `CIDFont` §9.7.6.1's Table 119 asks for — `issue12823.pdf`'s `[ null ]` — fails the
implemented row `fonts/descendant-fonts-holds-one-cidfont` and is refused by name (ADR 2433); the
rest of ISO 19005's "fonts conform to §9.6 and §9.7" sentence stays `Unchecked`. The font population
reaches a font written directly inside an object (ADR 2413), and `Test-plusminus.pdf`'s direct
`CIDFontType2` with no `/CIDToGIDMap` is given `Identity` inside its Type 0 font's array under the
same edition test as an indirect one (ADR 2432). A packet using a namespace prefix nothing declares
is not well-formed at either part, so `issue20453.pdf` meets at part 4 the refusal it met at part 2
(ADR 2412).

The largest 2b refusal a remedy carries under the profiles' own losses, twelve documents refused
at `metadata/extension-schemas-embedded` with a placeholder no report was meant to print, was a
packet section 6.6.2.1 replaces: the fresh packet states no schema, so the replacement meets the
row and the row takes the packet row's decision (ADR 2442). Seven convert; the larger reasons
above it are a profile's `stop`, the fence, a press profile, the CJK pack and a glyph no face has.
The amendment and field-description editors take the same construction, and a fresh catalog packet
is given the identification schema whether or not a row asked for it (ADR 2455).

The CJK pack is a second download, so the census counts a collection's font refused as the pack's
absence unless `QUORRA_CJK_PACK` names it, and its first line now says which (ADR 2460). With the
pack, of the thirteen pdf.js documents refused for its absence nine convert under `at-least-a-scan`,
two stop on an independent fence row, and the last two convert once a descendant stating no
descriptor, or sharing one at other widths, is given a descriptor of its own (ADR 2461).

A font that names a face other than the standard 14 and states neither a descriptor nor `/Widths`
converts behind the loss `layout-from-this-viewer`, with a `/BaseFont` supplied where the font states
none (`doc/questions/A687`, ADR 2504, ADR 2505). A font that names a descriptor this conversion renamed, and that the conversion left its
own `/BaseFont`, keeps a copy of the producer's descriptor, so Table 120's `/FontName` still matches
(ADR 2476), whether it is an object or written directly inside another dictionary (ADR 2487), and
two shown descendants over one re-keyed descriptor all state the name its widened program ends
with (ADR 2486).

Table 109's widths-array count is checked independently for simple fonts. A nonempty short
array narrows LastChar; a long array loses only entries beyond it. This `Stated` rewrite keeps
all effective advances and does not replace dictionary widths with a font program's metrics
(ADR 2178). Empty arrays, missing arrays, malformed byte ranges and Type 3's separate rule are
not invented into conformance. Fonts sharing a descriptor now retain their own proved
programs through separate descriptor copies rather than overwriting each other's metrics
(ADR 2179).

Both shipped profiles discard `image-smoothing` (ADR 2498): an image dictionary's `/Interpolate`
is written false at the site `graphics/image-interpolation-is-off`, the loss named in the report and
in one `xmpMM:History` entry, and the inline form (`/I` inside a content stream) keeps its refusal.
`archive --to 2b --or-else-to 4` is one request that writes part 4 only where 2b refuses, with the
output's `pdfaid:part` and the report saying which; the census of both is ADR 2499.

Owner answer A550 is implemented by ADRs 2194–2195: the archive font emitters attach
`LICENSE_FOXIT` as exact default-language XMP UsageTerms on bundled Foxit program
streams. Modified Liberation programs replace reserved active identities with
QuorraText while preserving legal records and all glyph tables. Unmodified copies
remain unchanged. Existing different usage terms or unreadable name storage refuse
rather than discarding information.

Both shipped profiles discard `recovered-structure` (ADR 2502, as `[profile] recovered-structure`,
no site's key): a document the verb declined as a source because its trailer, catalog or page tree node states no
page tree is written out as a catalog and one flat `/Pages` node over the pages this reader draws,
each page the producer's, the loss named in the report and in one `xmpMM:History` entry. An
encrypted source, a signed one, a direct page and a page that does not parse whole keep their
refusal, each by name, with the elegant remedy written down in the ADR; `optimize` and `redact` keep
the decline.

**What a profile is** is `doc/profiles/README.md`'s to say. The `DeviceCMYK` rows are answered by this
reader's assumed inks written as an ICC table: `pdf_colour`'s `assumed_inks_profile` writes it and
every shipped profile states it (ADR 2700); the assumed press, `press-assumed`, is the press's
mitigation, for a profile an operator writes (ADR 2518, ADR 9846).

**The output check sees a `DeviceCMYK` mark a `/DefaultCMYK` makes `ICCBased`** (ADR 2541): the
survey resolves the default per content stream from the resources that stream reads, and
`no_overprint_mode_one_under_icc_cmyk` reports the mark under ISO 19005-4 section 6.2.4.2. The
witness this paragraph used to state — an sRGB output intent, `/OP true /op true /OPM 1`, `0 0 0 1 k
… f` — is planted at every scope §7.8.3 and §8.7.3.1 give a stream, and veraPDF at part 4 returns
the same verdict at each (ADR 8533). The guard in `supplied_cmyk.rs` stays, by argument: a walk a
bound stopped under-reports, and where every mark was read it names which of ADR 6741's two
refusals stands, which the output check's verdict cannot.
