# How text is selected and copied

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who has
followed [how a page lands on the screen](how-a-page-lands-on-the-screen.md) and now wants to follow
what the same pass leaves behind *besides* the marks — the page's text — from the `Tj` that shows a
word, through a drag in a window and the document's structure tree, to the string another program
pastes. `doc/crate-map.md` says what each crate is responsible for; this says what happens **in
order**.

**This document is checked and it is also allowed to be wrong, and those two facts are the reason
for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains, and every ADR it
cites to a record. It cannot hold a *sentence* true: when a round moves a stage, the sentence about
the stage is the round's to redraw. Each diagram below ends with a **Maintenance note** that says
which files and records it depends on, so the round that changes one knows which diagram it has
made stale. The rules for that are in [Keeping this document true](#keeping-this-document-true).

## The running example

ISO 32000-2 §14.9.4 gives an EXAMPLE that "shows the use of replacement text to indicate the
correct character content in a case where hyphenation changes the spelling of a word": the German
word *Drucker* (printer), which before the spelling reform was divided at a line's end as *Druk-*
and *ker*. The walk follows that word. Around the clause's own line,
`(Dru) Tj /Span <</ActualText (c)>> BDC (k-) Tj EMC (ker) '` (which `doc/md/` prints with the
conversion's `Actual Text`), is the least a tagged page needs for
the word to have a place in a structure: a paragraph that goes on to a second word divided by a soft
hyphen, a heading the stream draws *after* the paragraph, a page number tagged as an artifact, and a
structure tree that puts the heading first.

```text
1 0 obj  << /Type /Catalog /Pages 2 0 R /StructTreeRoot 10 0 R /MarkInfo << /Marked true >> >>
3 0 obj  << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /StructParents 0
            /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>
4 0 obj  << /Length … >>
stream
/P <</MCID 0>> BDC BT /F1 12 Tf 14 TL 20 240 Td
  (Der Dru) Tj /Span <</ActualText (c)>> BDC (k-) Tj EMC
  (ker) ' [-250 (druckt eine Seiten\255)] TJ
  (zahl.) ' ET EMC
/H1 <</MCID 1>> BDC BT /F1 16 Tf 20 270 Td (Drucken) Tj ET EMC
/Artifact BMC BT /F1 10 Tf 140 20 Td (1) Tj ET EMC
endstream
5 0 obj  << /Type /Font /Subtype /Type1 /BaseFont /Helvetica
            /Encoding << /Differences [173 /softhyphen] >> >>
10 0 obj << /Type /StructTreeRoot /K [11 0 R] /ParentTree 12 0 R >>
11 0 obj << /Type /StructElem /S /Document /P 10 0 R /K [13 0 R 14 0 R] >>
12 0 obj << /Nums [0 [14 0 R 13 0 R]] >>
13 0 obj << /Type /StructElem /S /H1 /P 11 0 R /Pg 3 0 R /K 1 >>
14 0 obj << /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K 0 >>
```

Read aloud: *the paragraph is marked-content sequence 0 and says "Der Druk-", then on the next line
"ker", a gap of a quarter em, "druckt eine Seiten" and code 173, then on a third line "zahl."; the
`k-` is a `Span` whose replacement text is "c"; above it, drawn later, sequence 1 is the heading
"Drucken" (printing); the folio "1" is an artifact; and the structure says the document is the
heading and then the paragraph.* Code 173 is named `/softhyphen` by the encoding, which is how a
producer writes the soft hyphen §14.8.2.3 describes.

A person drags from the left half of the second word's `D` to the right half of the `r` that ends
the next line's `ker`, and presses Ctrl + C; then selects the whole page and copies again. Every
string below was read off the tree, not reasoned out: the page's readback with
`crates/pdf-model/examples/readback.rs`, and the drag and both copies through the C ABI's
`quorra_pointer`, `quorra_select` and `quorra_copy` (`crates/viewer-ffi/include/quorra.h`), on the
objects above written out as `doc/teaching/fixtures/drucker.pdf`.

Three sentences of the standard frame the walk. §14.8.2.5.1 gives one page two orders:

> Page content order shall be defined by the sequencing of graphics objects within a page's content stream.

> Logical content order -the ordering for semantic purposes -shall be defined by a depth-first traversal of the document's logical structure hierarch y.

(the doubled spaces and the split *hierarch y* are the conversion's, and `doc/md/` is quoted as it
stands). §14.9.4 says what a producer's replacement is:

> The ActualText value shall be used as a replacement, not a description, for the content,
> providing text that is equivalent to what a person would see when viewing the content.

And the third is a silence: **selection is not in ISO 32000-2.** The standard says where a glyph is
drawn and which character it stands for; what a drag across a page means is a question about a user
interface, so every step of stage 3 is a choice, and `crates/viewer-core/src/select.rs` writes each
one down.

## The whole walk

Five stages. The first two are *reading* — the same pass that draws the page writes its text, and
then what the producer stated over the glyphs corrects it. The third is *the gesture* — a drag
becomes a range of that text. The fourth is *meaning* — the structure tree reorders the range. The
fifth is *leaving* — a copy asked as an operation, and four clipboards.

```mermaid
flowchart TD
    TJ["(Dru) Tj in the page's content stream"]
    READ["codes to characters, glyph boxes and word gaps<br/>stage 1: pdf-font/src/loading/codes.rs, pdf-model/src/content/text/readback.rs<br/>clause 9.4.4, 9.10.2, 14.8.2.6.2, ADR 1502, ADR 1515"]
    MARK["what the producer stated over the glyphs<br/>stage 2: pdf-model/src/content/run.rs, marked.rs, pdf-model/src/content/text/readback.rs<br/>clause 14.6, 14.9.4, 14.8.2.3, 14.7.5.2, ADR 1948"]
    PAGE["the page walk, its stage 3: the same glyphs drawn<br/>doc/teaching/how-a-page-lands-on-the-screen.md"]
    DRAG["a drag becomes a range of the readback<br/>stage 3: viewer-core/src/viewer/pointer.rs, select.rs, open.rs<br/>clause 9.4.4, Table 120, ADR 0118, ADR 0225"]
    TREE["the structure's order over the range<br/>stage 4: pdf-model/src/structure.rs, viewer-core/src/select.rs<br/>clause 14.8.2.5, 14.8.3.3, ADR 1948, ADR 1970, ADR 2042"]
    COPY["the copy is asked, granted and handed to a clipboard<br/>stage 5: viewer-core/src/viewer/editing.rs, viewer-host/src/copying.rs<br/>clause 7.6.4.2 Table 22, 14.8.2.3, ADR 1144, ADR 0519, ADR 1971"]

    TJ --> READ
    READ -->|"the same pass"| PAGE
    READ -->|"Interpretation::text and text_layer"| MARK
    MARK -->|"marked, artifacts, objects"| DRAG
    DRAG -->|"Open::spans, one range per page"| TREE
    DRAG -->|"Query::Selection, the highlight"| DRAG
    TREE -->|"Query::LogicalSelection"| COPY
    DRAG -->|"Command::Copy"| COPY
```

**Maintenance note.** Depends on: `crates/pdf-font/src/loading/codes.rs`,
`crates/pdf-model/src/content/text/`, `crates/pdf-model/src/content/run.rs`,
`crates/pdf-model/src/content/marked.rs`, `crates/pdf-model/src/content/report.rs`,
`crates/viewer-core/src/viewer/pointer.rs`, `crates/viewer-core/src/select.rs`,
`crates/viewer-core/src/open.rs`, `crates/viewer-core/src/open/interpretation.rs`,
`crates/viewer-core/src/query.rs`, `crates/viewer-core/src/command.rs`,
`crates/pdf-model/src/structure.rs`, `crates/viewer-core/src/viewer/editing.rs`,
`crates/viewer-host/src/copying.rs` and `doc/crate-map.md`. Redraw it when the text stops being written by the pass that draws the page,
when the selection stops being a range of that text, or when a copy stops being a command. The rule
it draws — the text a person copies is the text the page was *drawn* from, reordered only by what
the structure states — is the one to keep true above all; a font this reader refused to draw is
the one place it reads what it did not draw, and only what the dictionary states of its codes.

## Stage 1 — from `Tj` to the readback (`pdf-font`, `pdf-model`)

**Question answered:** what does a show operator leave behind besides the marks, and where do the
spaces and line breaks in it come from?

`crates/pdf-model/src/content/run.rs::run_operator` sends `Tj`, `'`, `"` and `TJ` to the family's
`crates/pdf-model/src/content/run/text_ops.rs::run_text_showing_op` (ADR 2304), which calls
`crates/pdf-model/src/content/text/show.rs::show_text` for each string, a `TJ` array's one by one, each
number between them moving the text matrix by §9.4.3's adjustment. `show_text` does two things with
one string, and the module's own first paragraph is why: *one pass places the glyphs and extracts
the page's text from the same code-to-glyph decisions*, so what the readback says is evidence about
what was drawn. The drawing half is the page walk's stage 3; this is the other half.

`show_text` is the setup of a string and a loop of one call per step of §9.4.4 (ADR 2320): `read_code`
reads the code back, `place_in_text_layer` builds the text rendering matrix and pushes the code's box,
`draw_code` paints the glyph or, through `account_for_a_missing_mark`, counts why no mark was made, and
`advance_past` moves the text matrix. The string's constants and tallies travel between them as one
`ShowString`, which `ShowString::begin` makes once `font_to_show` and `painting_of_show` have decided
the font and the paint for the whole string (ADR 8645).

1. **The string becomes codes.** `crates/pdf-model/src/content/font.rs::decode` hands a program
   font's string to `crates/pdf-font/src/loading/codes.rs::decode`, which splits it — one byte per
   code for a simple font like `/F1`, whatever the `CMap`'s codespace says for a composite one — and
   splits a Type 3 font's itself, one byte per code.
2. **The gap before the string becomes a space or a line break.** A content stream has
   positions, not words, so `crates/pdf-model/src/content/text/readback.rs::separate_text` reads the step
   from where the last glyph left the pen to where this string starts, once per string a show
   operator names and before the string's first code is read (`show_text` calls it between `decode` and the loop over
   the codes): inside one string nothing but code 32 can state a word gap. The step is measured in text space
   (ADR 1490), because §9.4.4 says so of the displacement it is compared with:

   > Both the glyph's shape and its displacement (horizontal or vertical) shall be interpreted in text space.

   A step across the line by more than half the larger of this string's font size and the last
   string's is a line break — the larger, so that a smaller mark raised by moving the pen stays on
   its line (ADR 9482). A step of more than half this string's own size is one too where it also
   goes back to where the last run began: a small line under a large title (ADR 9608). A step along
   the line wider
   than a quarter of the font's space leaves a **provisional** space. A step *back* along the line
   is measured from the end of this string to the start of the last one, and leaves a space by the
   same rule where the two do not overlap — right-to-left words stored in reading order (ADR 7823);
   a string of no width and anything inside `/ReversedChars` leaves none.
   The font's space is its single-byte code 32 only where its code map has one; an Identity-H font
   has none and is read with a quarter em (ADR 7822). The `-250` before
   `(druckt eine Seiten\255)` moves the pen 3 units at 12 points; Helvetica's space is 0.278 em,
   3.336 units, so the step is 0.9 of a space and the readback gets " ".
3. **Each code becomes characters.** `crates/pdf-font/src/loading/codes.rs::text` takes §9.10.2's
   methods by their priority:

   > A PDF processor can use these methods, in the priority given, to map a character code to a
   > Unicode value.

   — the font's `/ToUnicode` first; then, for a simple font, the glyph name the encoding selects
   through the Adobe Glyph List, or, for a composite font on a predefined collection, that
   collection's CID; and last `text_from_program`, the choice the clause permits where its methods
   fail. A choice serves a reader and is not a statement of the file's, so the PDF/A converter, which
   writes a font's characters down, asks `stated_text`: the same route without this reader's own
   choices (ADR 10001), and past a value that says nothing to the method after it (ADR 10098). A `bfrange` stops defining codes
   where §9.10.3 stops it, at the value whose last byte is 255; the reader goes on counting for a code
   past that, as a choice asked after the glyph's name and before the code itself (ADR 10218). The clause prints the glyph name before the collection; the code asks the collection
   first, and the two never compete, because a simple font is opened with glyph names and no
   collection and a composite one with the reverse (`crates/pdf-font/src/loading/opening.rs`). `/F1` has no `/ToUnicode`, so every code here is named by
   its glyph: `D`, `e`, `r`, and code 173's `/softhyphen`, which is U+00AD. Code 32 is
   `crates/pdf-model/src/content/font.rs::text`'s last word: §9.3.3 identifies the single-byte code
   with "the ASCII SPACE character", so the space inside `(Der Dru)` is a character the file
   states.
4. **Each code gets a box.** `glyph_quad` maps the glyph's advance and Table 120's `/Ascent` and
   `/Descent` through §9.4.4's text rendering matrix and the page's transform. `/F1` here has a
   descriptor; one of the fourteen standard fonts without one gets the reach of its published
   metrics, and another font is asked for what else states it
   (`crates/pdf-font/src/metrics.rs::unstated_extent`, ADR 11362). A Type 3 font, which
   Table 120 excuses from both, gives Table 110's required `/FontBBox` carried through its
   `/FontMatrix` instead, and the em box where the box is absent or all zeros
   (`crates/pdf-model/src/type3.rs::Type3Font::extent`, ADR 8758). The code's range
   of the readback and that quadrilateral become one `Placed` in `Interpretation::text_layer`
   (`crates/pdf-model/src/content/report.rs::Placed`, ADR 0118). Text in rendering modes 3 and 7 is
   included — the OCR layer under a scanned page is invisible and is what a person most wants to
   select — and so is text on an optional-content layer that is off: §8.11.3.1 hides a section's
   marks and not its codes, and the redaction (`crates/pdf-transform/src/redact.rs`) holds its own
   walk of the content to one entry here per code shown, so a hidden code left out would be one it
   could not remove (ADR 5557; `crates/pdf-model/tests/text_layer.rs` and
   `crates/pdf-transform/tests/redact.rs`'s `text_on_a_layer_that_is_off_is_removed_as_drawn_text_is`
   pin the two halves). A form `XObject` the layer hides is the exception: §8.11.3.1 lets the
   interpreter skip it whole, and it does, except for a redaction, which asks it to enter such a
   form hidden so its codes are placed like a hidden section's
   (`ViewState::enter_hidden_forms`, ADR 9423;
   `a_form_on_a_layer_that_is_off_is_cut_rather_than_refused`). Each `Placed` also records its `presence`, whether
   it was shown in vertical writing, which share of its box stands under the baseline
   (`crates/pdf-model/src/content/text/readback.rs::baseline_share`, ADR 11418), and whether its mode
   paints nothing, which a mark for removal over it has to know, since the ink a person sees there is
   the picture's (`Placed::unpainted`, ADR 11449). A hidden code is
   `Presence::HiddenByOptionalContent`, and a mode 3 code is `Shown`, because §9.3.6's invisible text
   is content the page shows. Stage 3 reads the presence to keep a pointer off what the screen does not
   show (ADR 7125).

   Text drawn inside a soft mask's group is read back as nothing as well: §11.6.5.1 takes only the
   group's mask values from it, so what a luminosity mask is made of shapes the picture and is not
   text of the page, and the readback, its layer and its marked content are put back where they stood
   once the group is drawn, except for a redaction, whose walk of the content counts the group's codes with the page's
   (`crates/pdf-model/src/content/transparency/soft_mask.rs`, ADR 7821).

   A font refused to metrics only — a program `pdf-font` would not read, or a Type 3 font with no
   `/CharProcs` or no `/Encoding`, kept as its `/Widths` through its `/FontMatrix` (ADR 8064) — is
   `show.rs::advance_through_a_refused_font`'s, and it draws nothing but still reads. It moves the
   text matrix by each code's advance as the drawing path does, and it reads each code back through
   the two of §9.10.2's methods that are statements of the dictionary about a code: the producer's
   `/ToUnicode` and, for a composite font, the registered collection its descendant's
   `/CIDSystemInfo` names. It places each code's box where `/W` or `/Widths` put it, as it does
   text in rendering mode 3, so a search finds the text where its producer set it over paper this
   reader left blank, which the page's own `Unsupported::Font` says. It does not read the glyph-name
   method, whose condition is a glyph selection no refused font made, nor the clause's closing
   permission to choose a code: a refused simple font with no `/ToUnicode` leaves each box with no
   characters, bar the single-byte code 32 that §9.3.3 identifies with a space (ADR 8709). One kind of code is read back as nothing in every font: a code shown inside
   a Type 3 glyph's own description is that glyph's implementation, not the page's text, so
   `readback.rs::read_back` answers nothing for it and `place_in_text_layer` places no `Placed` for
   it (ADR 3356, ADR 9322); the code that invoked the glyph is what the page showed, and its one
   entry is the one the redaction's walk of the page's own content counts.
5. **Which provisional spaces stay is decided when the page is finished.**
   `crates/pdf-model/src/content/text/readback.rs::settle_word_gaps` reads each font's own threshold off
   every step it showed on the page (`crates/pdf-model/src/content/text/word_gaps.rs::own_threshold`,
   once a font shows `STEPS_TO_DECIDE` steps; half a space, `WORD_GAP_SHARE`, below that), takes back the spaces under it and moves every range
   over the text to match (ADRs 1502 and 1515 have the measurements). It is a heuristic and the
   standard names it as one — §14.8.2.6.2 requires a *tagged* producer to state its breaks:

   > For this purpose any white-space characters that would be present to separate words in a pure text representation shall be present in the tagged PDF representation of the text.

   so a conforming tagged page needs none of this, and `Interpretation::inferred_separators` counts
   how many a page used anyway.

```mermaid
flowchart LR
    OP["Tj, quote, TJ<br/>pdf-model/src/content/run/text_ops.rs::run_text_showing_op<br/>clause 9.4.3, ADR 2304"]
    SHOW["show_text<br/>pdf-model/src/content/text/show.rs"]
    STEPS["read_code, place_in_text_layer, draw_code, advance_past<br/>pdf-model/src/content/text/show.rs<br/>clause 9.4.4, ADR 2320"]
    CODES["string to codes<br/>pdf-font/src/loading/codes.rs::decode<br/>clause 9.7.1"]
    CHARS["code to characters<br/>codes.rs::text, pdf-model/src/content/font.rs::text<br/>clause 9.10.2, 9.3.3"]
    QUAD["code to a box: Placed in text_layer<br/>pdf-model/src/content/text/readback.rs::glyph_quad, pdf-model/src/content/report.rs<br/>clause 9.4.4, Table 120, ADR 0118"]
    GAP["step between show operations<br/>pdf-model/src/content/text/readback.rs::separate_text<br/>clause 9.4.4, ADR 1490"]
    SETTLE["provisional spaces kept or taken back<br/>pdf-model/src/content/text/readback.rs::settle_word_gaps<br/>clause 14.8.2.6.2, ADR 1502, ADR 1515"]

    OP --> SHOW
    SHOW --> GAP
    SHOW --> CODES
    SHOW --> STEPS
    CODES --> CHARS
    STEPS --> QUAD
    GAP -->|"at the page's end"| SETTLE
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content/run.rs`, `crates/pdf-model/src/content/run/`,
`crates/pdf-model/src/content/text/`, `crates/pdf-model/src/content/font.rs`,
`crates/pdf-model/src/content/report.rs`, `crates/pdf-font/src/loading/codes.rs`,
`crates/pdf-font/src/loading/opening.rs`, `crates/pdf-font/src/metrics.rs`, `crates/pdf-model/src/type3.rs`, `crates/pdf-transform/src/redact.rs`,
`crates/pdf-transform/tests/redact.rs`, `crates/pdf-model/tests/text_layer.rs`, ADR 0118,
ADR 1490, ADR 1502, ADR 1515, ADR 2304, ADR 2320, ADR 3356, ADR 5557, ADR 8709, ADR 8758, ADR 9322, ADR 9423, ADR 9482, ADR 9608, ADR 10001, ADR 10098, ADR 10218, ADR 11418 and ADR 11449. Redraw it when the readback stops being written by the drawing
pass, when §9.10.2's methods change order, when the word gap stops being decided per font at the
page's end, or when the text layer stops carrying one entry per code.

## Stage 2 — what the producer stated over the glyphs (`pdf-model`)

**Question answered:** how do `/ActualText`, a soft hyphen and a marked-content identifier change
or annotate what stage 1 read back?

A `BDC` is read by the `Operator::BeginMarkedProperties` arm of
`crates/pdf-model/src/content/run/marked_ops.rs::run_marked_content_op`, the method for Table 50's marked-content
family (ADR 2304), which hands it to `begin_marked_properties` in the same file. Its property list may be
written inline or named in the `/Properties` resources (§14.6.2), and
`crates/pdf-model/src/content/marked.rs::property_list` reads both (ADR 0060), once per `BDC`
(ADR 8685). `hides_optional_content` asks whether an `/OC` tag names a layer that is off (the one
place a section is made hidden, §8.11.3.2, and the one lookup that wants the group's reference
rather than its value), and from the one list `read_property_list` takes an `/MCID`, whether the tag
is `/Artifact` or `/ReversedChars`, the associated files of an `/AF` tag (§14.13.5), and §14.9's
`/ActualText`, `/Alt`, `/E` and `/Lang`, and builds the `Marked` that remembers those and where in
the readback the section began, which the method pushes. Everything else happens at the `EMC`.

§14.9's four entries have a second home. The clause puts them on a structure element as well as on
a property list, and a sequence with an `/MCID` names its element through §14.7.5.4's parent tree —
the array of the stream the sequence is in, a form's own where it states `/StructParents`, and none
at all inside a form that states none, whose own sequences §14.7.5.2 forbids an element (ADR 8669) —
so `crates/pdf-model/src/content/marked.rs::accessibility` asks the property list first, entry by
entry, and takes whatever it did not state from the element and its ancestors:
`crates/pdf-model/src/structure.rs::enclosing` walks up `/P` once per element, keeping the nearest
`/Lang` and the outermost `/ActualText`, `/Alt` and `/E`, because an ancestor's replacement covers
everything below it (ADR 2976). In a tagged file this is the common case: the replacement sits on
the element, not in the content stream. Where one element owns several sequences, the first one
met carries its `/ActualText` and the rest are replaced by nothing; one met inside a section that is
itself replaced does not count, since its text is gone (ADR 9713). A reading wanted only for its
marks leaves the element unread and records that it did (`structure_deferred`), so the readback is
taken from a reading that asked (ADR 3285).

1. **A replacement cuts what the section read back and writes the stated text in its place.**
   `crates/pdf-model/src/content/text/readback.rs::cut_replaced` takes away `k-`, and
   `crates/pdf-model/src/content/text/readback.rs::replace_content`, which calls it, writes `c` — and gives **each** code the
   section showed the whole replacement as its range, so both the `k` and the `-` read back as `c`
   and a drag over either finds it (ADR 1515). Every other record made inside the section is restated there
   as well, because the bytes it was over are gone: the first content item inside carries the replacement
   and the others nothing, a description goes, and an artifact covers nothing (ADR 9713).
2. **What the cut leaves alone is the reader's, not the content's** (ADR 1948). The separator
   inferred before the section's first glyph stays. And a replacement that takes away the hyphen its
   content ended on joins its line to the next: `k-` ended on a hyphen and `c` does not, so the line
   break stage 1 would have inferred at `(ker) '` is withheld, and the readback says `Drucker`. This
   is the clause's EXAMPLE read as it is written — the producer replaced the line-end hyphen, which
   is the statement that the word goes on.
3. **Two replacements in a row have no break between them** — "they shall be treated as if no word
   break is present between them", §14.9.4 again — so `replace_content` takes back the whitespace between
   one replaced section's end and the next one's text, and ends there whatever was recorded over it.
4. **The soft hyphen is a character and stays one here.** §14.8.2.3:

   > In tagged PDF, the visible hyphen that is introduced through the incidental division of a word at the end of a line but which would not be present otherwise, may be represented as a soft hyphen , mapped to the Unicode value U+00AD

   so `Seiten` ends on U+00AD and the line break after it is inferred as any other. What a reader
   does with the division is a copy's question and a search's, and stage 5 answers the first (ADR
   1971; ADR 1100 the second).
5. **The ranges the structure will need are recorded after the replacements**, so that they name
   the text as it now stands: a `MarkedSpan` for each sequence with an `/MCID` — the identifier, the
   stream, its range of the readback, and its `presence`, hidden where the sequence opened inside a
   section whose layer is off, which stage 3's accessibility tree reads (`Interpretation::marked`;
   ADR 7189); an `ArtifactSpan` for each
   `/Artifact` (`Interpretation::artifacts`, nothing removed from the text: §14.8.2.2 leaves that to
   the consumer); a `Described` span for §14.9.3's and §14.9.5's substitutions, which are what a
   page is *spoken* as and change nothing a person copies; a phrase inside a section that is itself
   spoken as one is not spoken, so its element's next sequence outside carries it (ADR 10603). An
   annotation's appearance reads back
   after the page's content with no `/MCID`, and the ones the tree claims by object reference are
   `Interpretation::objects` (ADR 1970); so is a form or image `XObject` whose own `/StructParent`
   the tree claims, whose text is the element's content rather than its `Do`'s sequence (ADR 3625).
   A form, image or annotation §8.11 skipped whole — its own `/OC` off, or its `Do` inside a hidden
   section — is never interpreted, so none of those spans can speak for it; the page names it
   instead, in `Interpretation::hidden_objects`, where it was hidden every time the page met it
   (ADR 7213). A skipped form's bytes are still read, by
   `crates/pdf-model/src/content/skipped.rs::walk_skipped_form`, for what they *name* and nothing
   else: the forms and images its `Do`s invoke through its own resources join `hidden_objects`,
   and the `/MCID`s its `BDC`s carry are kept by form in `Interpretation::hidden_identifiers` —
   beside `marked`, never in it, because nothing in that form was interpreted (ADR 7286).

The example's page reads back, in page content order, as

```text
Der Drucker druckt eine Seiten\u{ad}
zahl.
Drucken
1
```

and `crates/viewer-core/src/open.rs::Interpreted` keeps them beside the page's display list as one
`Readback` — the text, the text layer and those spans — because all three are only knowable while
the page is being interpreted and a drag asks about them sixty times a second. A page's first
reading draws first and leaves the structure's statements unread, so that `Readback` is
provisional; `OnScreen::readback` reads the page once more with the structure asked the first time
anything wants its text, and keeps that one (`settled`, ADR 3285).

```mermaid
flowchart TD
    BDC["BDC: property list inline or named<br/>pdf-model/src/content/run/marked_ops.rs::run_marked_content_op, pdf-model/src/content/marked.rs::property_list<br/>clause 14.6.2, ADR 0060, ADR 2304"]
    OPEN["Marked: where the section began<br/>its ActualText, MCID, artifact, ReversedChars"]
    EMC["EMC<br/>pdf-model/src/content/run/marked_ops.rs::end_marked_content"]
    CUT["the content's readback cut<br/>pdf-model/src/content/text/readback.rs::cut_replaced<br/>clause 14.9.4, ADR 1948"]
    REPL["the replacement written, every code spanning all of it<br/>pdf-model/src/content/text/readback.rs::replace_content<br/>ADR 1515, ADR 9713"]
    SHY["U+00AD stays in the readback<br/>clause 14.8.2.3"]
    SPANS["MarkedSpan, ArtifactSpan, ObjectSpan, Described<br/>pdf-model/src/content/report.rs, pdf-model/src/accessibility.rs<br/>clause 14.7.5.2, 14.8.2.2, ADR 1970"]
    KEPT["Interpreted's Readback: text, placed, marked, artifacts, objects, hidden_objects, hidden_identifiers, described<br/>settled once the structure is asked<br/>viewer-core/src/open.rs, ADR 3285"]

    BDC --> OPEN
    OPEN --> EMC
    EMC -->|"ActualText stated"| CUT
    CUT --> REPL
    EMC --> SPANS
    REPL --> SPANS
    SHY --> KEPT
    SPANS --> KEPT
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content/run.rs`, `crates/pdf-model/src/content/run/`,
`crates/pdf-model/src/content/marked.rs`, `crates/pdf-model/src/content/text/readback.rs`,
`crates/pdf-model/src/content/report.rs`, `crates/pdf-model/src/accessibility.rs`,
`crates/pdf-model/src/structure.rs`, `crates/viewer-core/src/open.rs`, ADR 0060, ADR 1100,
ADR 1515, ADR 1948, ADR 1970, ADR 1971, ADR 2304, ADR 2976, ADR 3285, ADR 3625, ADR 7189, ADR 7213, ADR 7286, ADR 8669, ADR 8685,
ADR 9713 and ADR 10603. Redraw it when a replacement stops being applied to the readback during
interpretation, when the line-end rule changes, when the soft hyphen starts being removed before a
copy asks, when §14.9's entries stop being read from the element an `/MCID` names, or when a span
is recorded before the replacements rather than after them.

## Stage 3 — a drag becomes a range of the readback (hosts, `viewer-core`)

**Question answered:** which characters did the person drag over, and what shapes does the
highlight draw?

`crates/viewer-core/src/select.rs`'s module comment says what the whole stage is: selection is not
in ISO 32000-2, so everything here is a choice, built on two things that are not —
§9.4.4's placement of each glyph and Table 120's height of its line, which is what stage 1's text
layer holds.

A page shown as an older state of the document had it, while it is read again, answers no question
about its text (ADR 10181).

**A host sends the pointer and nothing else.** `quorra` sends `Command::Pointer` with
`PointerAction::Pressed` from `crates/viewer-ui/src/bin/quorra/window.rs::click_page` and, while the
button is down, `PointerAction::Dragged` from
`crates/viewer-ui/src/bin/quorra/sidebar.rs::pointer_moved`. GTK's drag gesture sends it from
`crates/viewer-gtk/src/host/input.rs`, Qt's C++ half by number through
`crates/viewer-qt/src/host/input.rs::pointer` (from `crates/viewer-qt/cpp/window.cpp`), a C host
with `quorra_pointer`, and a host of a whole window, as the Windows host of
`doc/rfc/0010-a-windows-native-host-in-dotnet-on-the-c-abi.md` is, with `quorra_window_pointer`; a button let go there elsewhere than the pointer was last heard of is a
drag to that place first, so a quick one marks its words too (`crates/viewer-ffi/src/window/noting.rs`).
GTK's former confined window (`crates/viewer-gtk/src/confined.rs`, ADR 11640) sends the drag as
its ordinary window does; `quorra-confined`'s
(`crates/viewer-ui/src/bin/quorra-confined/input.rs::click`) sends a press and a release and no
drag, and for a check box or a radio button the edit that turns it (ADR 10319). In GTK, Qt and the
Windows window a finger's or a pen's press is sent once it moves or lifts, since one that rests asks for a menu, and the press that asks,
a second button's included, is never sent, so the marked words stay marked (ADRs 11212, 11232). No host computes a character. Two gestures take the press before the selection does, both
kept by `viewer_host::Annotating`. With `e`'s arranging mode on, a press and its drag are an
annotation held, moved or resized (`Query::Annotation`, ADR 8389). With `t`'s rectangle armed or a
chosen file carried, the press and its drag are §12.5.6.6's free text drawn or §12.5.6.15's icon
placed, and a press on a free text annotation puts its editor up
(`Query::FreeTextAt`, ADR 4148). Neither sends a `Command::Pointer` that anchors a selection — in
every window, the confined one over its worker's answers (ADRs 8397, 8429) and a `quorra_window` for
its caller (ADRs 8398, 8430) included. With the *Note* tool in the hand a press begins a note and selects
nothing (`crates/viewer-host/src/noting.rs`, ADR 11354), and one inside a note's box or on the bar is theirs. A press let go
on the box of a signature, or on what only looks like one, puts up its card, and the viewer is told that the button was let go beside
the page, so that a link there is not followed, nor one a worker has not ruled out yet (`crates/viewer-host/src/signature_strip/in_a_window.rs::clicked`, ADR 11428). One on words changed after a signature puts
up theirs, and a link in them is followed as ever (ADR 11463). When
the button is let go over marked words, the window puts that bar beside them, clear of every shape of item 4
(`crates/viewer-host/src/marked_bar.rs`, ADR 11355). With *Black Out…* in the hand a press and its drag
over words are held by the window too: it marks them itself with `Selection::Between`, and the words
become a place to black out when the button is let go, a shape drawn in where a letter nobody marked
stands in it (`crates/viewer-core/src/redaction/places.rs::over_the_words`, ADR 11449); a press beside the words, or one with Ctrl held,
draws a frame instead (`crates/viewer-host/src/annotating/blacking.rs`, ADR 11410).

1. **The press anchors an empty selection.** `crates/viewer-core/src/viewer/pointer.rs::pointer`
   asks where in the text the point lands *before* anything the press changes — §12.5.5's down
   appearance replaces a widget's normal one and throws the interpretation away — and on
   `Pressed` sets `Chosen::in_page` with both ends there. It asks for a press and a drag alone, since
   the answer passes over every glyph of the page, and a drag that leaves the selection as it was
   draws nothing again (ADR 11266). The viewer remembers the file the button
   went down in, and a drag that comes when another is in front extends no selection of it (ADR
   10373). A drag still inside a pressed push button
   is that button's press and selects nothing (ADR 1370).
2. **A point becomes an offset.** `crates/viewer-core/src/select.rs::position_at` finds the nearest
   glyph by its box (zero inside it). It considers only glyphs that `select.rs::reachable` admits,
   and that function leaves out a code stage 1 marked hidden by optional content: §8.11.3.1 lets an
   interactive processor choose to use the current state of the groups, and this window makes that
   choice (ADR 7125). Then `position_in` projects the point onto that glyph's
   baseline: the left half means the position before the code's range, the right half the position
   after it. The press in the left half of `D` is offset 4, just after `Der `; the drag to the right
   half of `ker`'s `r` is offset 11. Each end is a `Spot` — a page and an offset — so a drag down a
   column of pages selects the first page's tail, the pages between whole and the last page's head
   (ADR 0225 is a click as an offset and a drag as two). Where the pages are put in another order, each end
   goes with its page, and a selection whose page is taken out, or whose pages no longer follow each other, is gone
   (`crates/viewer-core/src/open/page_order.rs::follow_the_pages`, ADR 11675).
3. **Two spots become one range per page.** `crates/viewer-core/src/open/interpretation.rs::spans` orders the ends
   and answers each page's part, which is the one place the text, the highlight, the logical order
   and §12.5.6.10's markup read a selection from, so the four cannot disagree. Here it is one range,
   4 to 11 of page 1.
4. **The range becomes text and shapes.** `crates/viewer-core/src/viewer/geometry.rs::selected`
   answers `Query::Selection` with `Selected`: the text, borrowed from the page's readback where it
   is one page's — here `Drucker`, as the page stored it; a copy's reading order is stage 5's — and the shapes from
   `crates/viewer-core/src/select.rs::quads_for`, merged by `joins` into one quadrilateral per run
   of a line: two glyphs join where their left edges stand at the same height — the descent corner
   and the ascent corner each agree — and the second begins no further along than the first ends
   plus a line's height. In a line that does not run across the screen, as when the view is turned
   (ADR 11248), each glyph keeps a shape of its own. The word is two runs, `Dru` with the `k` and the
   `-` that read back as `c`, and `ker` on the next line. A hidden code inside the range adds no
   shape, and its bytes, together with the whitespace written in front of them, are left out of the
   text by `select.rs::Hidden`. A drag across a section on a layer that is off therefore copies the
   words on either side of it and none of its own; the find bar compares past those bytes in the
   same way.
5. **Each host draws the shapes in its own colour**, in device pixels the core already computed —
   `crates/viewer-ui/src/bin/quorra/overlays.rs::selection_list` as a display list over the page,
   `crates/viewer-gtk/src/host/window.rs` and `crates/viewer-qt/src/host/input.rs::selection` for
   the toolkits. Interactive chrome crosses as geometry, not pixels, so a drag never redraws the
   page.

**A caret wants the opposite of a highlight**, and `crates/viewer-core/src/select.rs::Glyphs`
is that other answer: an index of the page's codes by the text each reads back as, whose `lines`
keeps a range one entry per code and groups the entries into lines by
`crates/viewer-core/src/select.rs::continues`. Its tolerances are a twentieth and a half of the
glyph's own height rather than `joins`' hundredth of a unit — under `joins` a tracked display face
falls into a run per syllable, which a highlight does not show and a caret moving through seven
"lines" does — and they are measured along the glyph's own baseline, so a line turned on the page, a
right-to-left line and, where the text layer says a code was shown in §9.7.4.3's vertical writing, a
column are each one line. What has to agree is the baseline itself, which each `Placed` states as a
share of its box's height, and not the foot of the box: the foot is as far down as the font reaches, so
a word in italics or in a smaller size would leave the line it stands in. A mark set smaller and raised
or lowered beside a word, a footnote's number or an index, is in the word's line too (ADR 11418).
An element's items are read in the order its `/K` names them, which is
§14.8.2.5.1's, whatever order the page drew them in (ADR 9764). `crates/viewer-core/src/viewer/geometry.rs::device_lines` hands those lines to the
accessibility tree, for a screen reader's text interface, and speaks the `/ActualText` section once:
the `k` and the `-` are one character `c` whose box covers both glyphs, so the paragraph's first
line is `Der Druc` (ADR 2086). Each line also says where its language leaves its element's — for
each code, the innermost marked-content sequence stating a `/Lang` around it, §14.9.2.3 — and the
element's name carries the same runs, so a voice reading a French word inside an English paragraph
is told to read it as French (`accessibility.rs::Languages`, ADR 8950). A screen reader reads what the screen shows, as a pointer does:
`Glyphs::lines` leaves out a code `reachable` refuses, `device_lines` writes the space between two shown
glyphs from the readback less `Hidden`'s bytes, and the tree's element names leave those bytes out
too (`crates/viewer-core/src/accessibility.rs::spoken`). A section on a layer that is off is
therefore neither a caret position nor a word spoken, which §8.11.3.1 permits (ADR 7149). And an
element every content item of which stage 2 stated hidden — a sequence recorded hidden, a sequence
in a form the page skipped or in a form a skipped form invokes, a sequence whose `/K` states no
`/Stm` where the one stream carrying its identifier is a skipped form, or an object reference to a
form, image or annotation it skipped — is not in the tree at all, its descendants with it, so its
`/T` or `/Alt` is not announced over content nobody is shown
(`crates/viewer-core/src/accessibility.rs::withhold_hidden`, ADRs 7189, 7213 and 7286); turning the
layer on brings it back. An annotation a person deleted is withheld the same way, its object reference
being what the save takes out of the element (`crates/viewer-core/src/viewer/accessibility.rs`, ADR 8165),
and so is one the screen neither shows nor lets a person reach, by its §12.5.3 flags or by a hide action
(ADR 9757).
The walk is bounded, and §14.7.2 bounds nothing, so a page whose structure was read only up to one of
this reader's bounds — its depth, its node count, an element's fan-out, a route from the page to its
elements, the options its lists show, the rows counted before a continued table's own, the text its
fields say, the words its elements state (ADRs 9761, 9762, 9934 and 10487)
— or from the whole tree, because the parent tree and the `/K` chain disagree, says which in
`PageStructure::cut`, and the page's status group tells the person (ADR 8974).
A page with no structure to walk — untagged, or one its document's structure does not reach — has
no nodes, and what a screen reader reads there is the text as the page drew it
(`PageStructure::drawn`, built by `crates/viewer-core/src/viewer/accessibility.rs::drawn_text`):
§12.4.3's article threads bead by bead where a thread has beads on the page, then what no bead
covers, and otherwise §14.8.2.5.1's page content order, with only the artifacts the producer
declared left out. The threads are read once for the document (`Open::articles`, ADR 9402), not at
every tree build. A host over the C ABI reads the same text with `quorra_structure_drawn` and
`quorra_structure_drawn_line` (ADR 9401), and a host of a
whole window has it among everything a screen reader is told, character by character, from
`quorra_window_accessible_read` (ADR 11634).

```mermaid
flowchart TD
    HOSTS["press and drag from a window<br/>quorra window.rs, sidebar.rs; viewer-gtk/src/host/input.rs; viewer-qt/src/host/input.rs; quorra_pointer"]
    POINTER["Command::Pointer<br/>viewer-core/src/viewer/pointer.rs::pointer<br/>clause 12.5.5, ADR 1370"]
    AT["point to offset: nearest glyph, near edge<br/>select.rs::position_at, position_in<br/>clause 9.4.4, Table 120, ADR 0118"]
    CHOSEN["Chosen: two Spots, page and offset<br/>viewer-core/src/open.rs<br/>ADR 0225"]
    SPANS["one range per page<br/>viewer-core/src/open/interpretation.rs::spans"]
    SEL["Query::Selection: text and merged runs<br/>viewer-core/src/viewer/geometry.rs::selected, select.rs::quads_for, joins"]
    DRAW["each host draws the runs in its colour<br/>quorra overlays.rs, viewer-gtk/src/host/window.rs, viewer-qt/src/host/input.rs"]
    CARET["one entry per shown code, a replacement once, grouped into lines<br/>select.rs::Glyphs, continues<br/>viewer-core/src/viewer/geometry.rs::device_lines<br/>clause 8.11.3.1, ADR 7149"]

    HOSTS --> POINTER
    POINTER --> AT
    AT --> CHOSEN
    CHOSEN --> SPANS
    SPANS --> SEL
    SEL --> DRAW
    SPANS -->|"the accessibility tree"| CARET
```

**Maintenance note.** Depends on: `crates/viewer-core/src/viewer/pointer.rs`,
`crates/viewer-core/src/select.rs`, `crates/viewer-core/src/open.rs`,
`crates/viewer-core/src/viewer/geometry.rs`, `crates/viewer-ui/src/bin/quorra/window.rs`,
`crates/viewer-ui/src/bin/quorra/sidebar.rs`, `crates/viewer-ui/src/bin/quorra/overlays.rs`,
`crates/viewer-gtk/src/host/input.rs`, `crates/viewer-gtk/src/host/window.rs`,
`crates/viewer-gtk/src/confined.rs`, `crates/viewer-ui/src/bin/quorra-confined/input.rs`,
`crates/viewer-qt/src/host/input.rs`, `crates/viewer-qt/cpp/window.cpp`,
`crates/viewer-core/src/open/interpretation.rs`, `crates/viewer-ffi/include/quorra.h`,
`crates/viewer-core/src/accessibility.rs`, `crates/viewer-core/src/viewer/accessibility.rs`,
ADR 0118, ADR 0225, ADR 1370, ADR 2086, ADR 7125,
ADR 7149, ADR 7189, ADR 7213, ADR 7286, ADR 8165, ADR 8389, ADR 8397, ADR 8398, ADR 4148, ADR 8429,
ADR 8430, ADR 8950, ADR 8974, ADR 9401, ADR 9402, ADR 10373, ADR 11212, ADR 11232, ADR 11248, ADR 11266, ADR 11354, ADR 11355, ADR 11410, ADR 11418, ADR 11428, ADR 11449, ADR 11463 and ADR 11640, `crates/viewer-core/src/redaction/places.rs`, `crates/viewer-host/src/noting.rs`, `crates/viewer-host/src/signature_strip/in_a_window.rs`, `crates/viewer-host/src/marked_bar.rs`, `crates/viewer-host/src/annotating/blacking.rs`. Redraw it when a host starts computing positions itself, when a selection stops being two
spots, when the merge or the line rule changes, or when a new host joins.

## Stage 4 — the structure's order over the range (`pdf-model`, `viewer-core`)

**Question answered:** in what order does the document say the selected text is read, and what
lies between its pieces?

The two orders of the opening are both real on this page: the stream draws the paragraph, then the
heading, then the folio; the tree says the heading, then the paragraph. A highlight wants the first —
it is the order the shapes are in — and a person pasting the page wants the second.

1. **The tree is found and walked.** `crates/pdf-model/src/structure.rs::Tree` is built from the
   catalog's `/StructTreeRoot` by `Tree::of`, and `walk` goes depth first through every `/K`,
   bounded by `MAX_DEPTH`, by `MAX_ELEMENTS` and, one `/K` array at a time, by `MAX_CHILDREN`
   (`bounded_children`), and marked `truncated` where a bound stopped it. A truncated walk answers
   no logical range at all, so its copy is the page order's. A
   marked-content item is matched to the readback by its page, whichever object names it
   (ADR 10399), and `/MCID` — the identifier `MarkedSpan` recorded in stage 2. `crates/pdf-model/src/structure/logical.rs::logical_text` is
   the same order for a whole page; the structure's module comment says which concern is in which
   file (ADR 2046).
2. **A range becomes pieces.** `crates/pdf-model/src/structure.rs::logical_range` takes the range
   and the page's three kinds of span, `ContentSpans` — sequences, declared artifacts, claimed
   annotations — and answers `LogicalPiece`s in the tree's order, each with the `Boundary` the
   structure puts before it: `Block` where a block-level element ended, which §14.8.3.3 states as

   > BLSEs shall be stacked within a reference area in block-progression order.

   `Cell` between table cells, and `Flow` inside a block, where a `Span` or an `/ActualText`
   divides no word.
3. **It answers only where every byte is accounted for.** A byte is reached by the traversal, or
   declared an artifact by the producer (§14.8.2.2's marked-content method), or it is content the
   structure says nothing about — and the third makes the answer `None`. §14.8.2.2.2 calls untagged
   content an artifact too, but that is an inference from absence that cannot tell a decoration left
   untagged from a paragraph a tree forgot, and a copy that silently lost a paragraph would be worse
   than one in page order (ADR 1948). The folio is declared, so it is accounted for and left out.
4. **Two kinds of element are read differently.** A `Private` element's content is copied and no
   type inside it is read as its type, because a copy is not the export ISO 32000-1's Table 333
   withholds it from (ADR 2042). And an annotation is placed where the tree's object reference names
   it, which is §14.8.2.5.2's rule (ADR 1970):

   > The position of an annotation in the logical content order is determined from the document's logical structure.

   A form or image `XObject` the tree names the same way, through an object reference and its own
   `/StructParent`, is placed there too: §14.7.5.3 makes the whole object the element's content
   (ADR 3625).

5. **The pieces become a string.** `crates/viewer-core/src/viewer/editing.rs::logical_selection`
   asks `logical_range` for each page of `Open::spans`, and
   `crates/viewer-core/src/select.rs::logical_copy` joins the pieces: a line break for a block's
   end, a tab for a cell's, nothing inside a block, with the readback's own whitespace at either
   side of a boundary giving way to the boundary's. Before the join, each piece is split around the
   bytes stage 3's `Hidden` leaves out, and the boundary the structure stated stays on the first
   part, so a section on a layer that is off is left out of this copy as it is left out of the
   other (ADR 7125). The pages' copies are joined by a line break,
   and one page with no logical range makes the whole selection have none: a copy is in the
   structure's order everywhere or nowhere. No clause states what a clipboard holds, so the
   three characters are a choice, written down there. `Query::LogicalSelection` is the same answer
   asked as a question (`crates/viewer-core/src/viewer/answers.rs`).

The drag over `Drucker` lies inside sequence 0, so it is one piece and copies as `Drucker`. The
whole page is two pieces — the heading's range, which holds the line break stage 1 inferred before
`Drucken`, and the paragraph's after a `Block` — and copies as

```text
Drucken
Der Drucker druckt eine Seiten\u{ad}zahl.
```

where page content order would have given the paragraph first and the folio last. The soft
hyphen's line break is gone already, because `logical_copy` runs each piece through stage 5's
`rejoined`.

```mermaid
flowchart TD
    ROOT["/StructTreeRoot, /K depth first<br/>pdf-model/src/structure.rs::Tree, walk<br/>clause 14.7.2, 14.8.2.5.1, ADR 2046"]
    SPANS["ContentSpans: marked, artifacts, objects<br/>pdf-model/src/structure.rs<br/>clause 14.7.5.2, 14.8.2.2, 14.7.5.3"]
    RANGE["logical_range: pieces in the tree's order<br/>or None where a byte is unaccounted for<br/>ADR 1948, ADR 1970, ADR 2042"]
    BOUND["Boundary: Flow, Cell, Block<br/>clause 14.8.3.3, 14.8.4.1"]
    LOGSEL["each page of the selection<br/>viewer-core/src/viewer/editing.rs::logical_selection"]
    JOIN["pieces joined: line break, tab, nothing<br/>viewer-core/src/select.rs::logical_copy"]
    PAGEWALK["logical_text for a whole page<br/>pdf-model/src/structure/logical.rs"]

    ROOT --> RANGE
    SPANS --> RANGE
    RANGE --> BOUND
    BOUND --> LOGSEL
    LOGSEL --> JOIN
    ROOT --> PAGEWALK
```

**Maintenance note.** Depends on: `crates/pdf-model/src/structure.rs`,
`crates/pdf-model/src/structure/logical.rs`, `crates/viewer-core/src/viewer/editing.rs`,
`crates/viewer-core/src/viewer/answers.rs`, `crates/viewer-core/src/select.rs`,
`crates/viewer-core/src/open/interpretation.rs`, `crates/pdf-model/src/content/report.rs`, ADR 1948,
ADR 1970, ADR 2042, ADR 2046, ADR 3625 and ADR 10399. Redraw it when `logical_range` moves out of the structure's root,
when it starts answering for a range it only partly reaches, when an element's boundary changes, or
when an inferred artifact starts counting as accounted for.

## Stage 5 — the copy is asked, granted and handed to a clipboard (`viewer-core`, `viewer-host`, the hosts)

**Question answered:** may the text leave the document, in which order does it leave, and whose
clipboard takes it?

**A copy is a command, not a question.** `Query::Selection` is asked sixty times a second to draw a
highlight, and refusing it would refuse the highlight; but §7.6.4.2's Table 22 restricts exactly
this, as bit 5:

> Copy or otherwise extract text and graphics from the document.

and `CLAUDE.md`'s rule is that a document's restriction is the reader's to set, at one of four
levels, asked in one place a host can supply. So the gesture is `Command::Copy` and the answer is an
event (ADR 1144). The copy is the route bit 5 gates, not the only route the characters take:
`Query::Text` answers the text of the pages on the screen at every level, as `Query::Find` searches
it and `Query::AccessibilityTree` speaks it, because a question answered at pointer speed cannot
become an ask and the page's text on the boundary is a reading, not a copy
(`crates/viewer-core/src/viewer/answers.rs`, ADR 2844).

1. **A key means copy in every window alike.** `C` and Ctrl + C are `WindowAct::Copy` in
   `crates/viewer-host/src/keys.rs::meaning` and `crates/viewer-host/src/keys.rs::ctrl_meaning`; and
   *Copy* in a menu, a right click's among them, or on the bar beside marked words is the same act
   (`crates/viewer-host/src/menu/table.rs`, ADRs 11212, 11355);
   each window's `copy_selection` sends `Command::Copy` where something is selected
   (`crates/viewer-ui/src/bin/quorra/typing/clipboard.rs::copy_selection`, and
   `crates/viewer-host/src/native_window.rs`'s for the toolkits), and where a worker has still to say what is
   selected, the copy waits for that (`crates/viewer-host/src/native_window/hearing.rs`, ADR 11641).
2. **The text is taken before the policy is asked.**
   `crates/viewer-core/src/viewer/editing.rs::copy` takes the selection in both orders at once — page
   order through `crates/viewer-core/src/select.rs::rejoined`, over stage 3's text with what optional
   content hid already left out and each right-to-left run the page stored in display order put in
   reading order (`crates/viewer-core/src/viewer/geometry.rs::copied_text`, `Order::reading_text`, ADR 7824),
   and logical order through stage 4, which takes the structure's pieces of the stored text and does
   not reorder them —
   because under the `ask` level the answer may come after the person has dragged elsewhere, and a
   `yes` must release what they were asked about. Then the standing of `Operation::Extract` decides:
   refused (`Event::Refused`), granted (`Event::Copied`), granted with a warning, or held as
   `Held::Copy` until `Command::Answer` — through `crates/viewer-core/src/viewer/editing.rs::ask`,
   which asks one question at a time and refuses a copy out loud while another question waits
   (ADR 8416).
3. **The soft hyphen's division is undone, and the character kept.** `rejoined` takes out the
   whitespace after each U+00AD and leaves the U+00AD, because the break was the line's and the
   character is what §9.10.2's mapping produced: the Unicode Standard makes it a format character
   and a line-break opportunity, shown only where a line does break there (ADR 1971). So the paste
   reads `Seitenzahl`, and a program that reflows it may divide it again where the producer marked.
   A Latin ligature the page names as one character, U+FB01 for `/fi`, is spelled in both orders as
   the letters the search already reads it as (`crates/viewer-core/src/select.rs::ligatures_spelled`,
   ADR 9485), so what is pasted is the word another program searches for; the readback keeps the
   character.
4. **One function chooses the order, for every host.**
   `crates/viewer-host/src/copying.rs::copied` turns `Event::Copied`'s two strings into one: nothing
   where nothing is selected, so a person's clipboard is never emptied; the logical order where the
   core could give one; page content order otherwise, said out loud as `ContentOrder::PageContent`
   rather than passed off as the other (ADR 0519). The drag's copy and the page's are both
   `ContentOrder::Logical`; the same page without its `/StructTreeRoot` copies as
   `Der Drucker druckt eine Seiten\u{ad}zahl.`, a line break, `Drucken`, a line break and `1`.
5. **Each host owns only the platform call.** `quorra` has no toolkit to ask, so
   `crates/viewer-ui/src/clipboard.rs::Clipboard` names `arboard`, connected on the first copy and
   never at launch (`CLAUDE.md` principle 2), and the window keeps the string beside it for a paste
   into a field (`crates/viewer-ui/src/bin/quorra/typing/clipboard.rs::copied`). GTK sets the widget's `gdk::Clipboard` (`crates/viewer-gtk/src/host.rs::to_clipboard`); Qt
   raises a flag that the C++ half answers with `QGuiApplication::clipboard()`
   (`crates/viewer-qt/src/host.rs::to_clipboard`, `crates/viewer-qt/cpp/window.cpp`). A C host
   reads `QUORRA_EVENT_COPIED` with `quorra_event_copied`
   (`crates/viewer-ffi/src/events.rs::copied`, which calls `copied`), and its own program owns the
   clipboard — the .NET interop declares it in `hosts/windows/Quorra.Interop/Native.Commands.cs`.
   `quorra_selection_copy_text` (`crates/viewer-ffi/src/session/editing.rs::copy_text`) reads the same
   string back in C's two-call idiom, a U+0000 in it written as U+001A so that the C string is the
   whole text (`crates/viewer-ffi/src/abi/shared.rs::copy_out`, ADR 9030): the session keeps what
   the last granted `Command::Copy` released and answers nothing before one, after a refusal or
   while a question is unanswered
   (ADR 2087). GTK's former confined window copies as its ordinary window does, with the same
   `crates/viewer-host/src/copying.rs::copy_command` and the same `copied`
   (`crates/viewer-gtk/src/confined.rs`, ADR 5069); `quorra-confined`'s reads `C` from the same
   table and has no clipboard to answer it with, so it says so rather than sending
   `Command::Copy` (`crates/viewer-ui/src/bin/quorra-confined/input.rs::window_act`, ADR 9326).

```mermaid
flowchart TD
    KEY["C or Ctrl + C: WindowAct::Copy<br/>viewer-host/src/keys.rs::meaning, ctrl_meaning"]
    CMD["Command::Copy<br/>crates/viewer-ui/src/bin/quorra/typing/clipboard.rs::copy_selection, viewer-host/src/native_window.rs"]
    TAKE["both orders taken first<br/>viewer-core/src/viewer/editing.rs::copy<br/>select.rs::rejoined, logical_selection<br/>clause 14.8.2.3, ADR 1971"]
    POLICY["Operation::Extract at the reader's level<br/>off, on, ask, warn<br/>clause 7.6.4.2 Table 22 bit 5, ADR 1144"]
    EVENT["Event::Copied: logical and page order"]
    CHOOSE["one order chosen and named<br/>viewer-host/src/copying.rs::copied<br/>clause 14.8.2.5.1, ADR 0519"]
    QUO["quorra: arboard, on first use<br/>viewer-ui/src/clipboard.rs"]
    GTK["GTK: gdk::Clipboard<br/>viewer-gtk/src/host.rs::to_clipboard"]
    QT["Qt: QClipboard<br/>viewer-qt/src/host.rs, viewer-qt/cpp/window.cpp"]
    FFI["a C or .NET host: QUORRA_EVENT_COPIED, and its readback<br/>crates/viewer-ffi/src/events.rs::copied, crates/viewer-ffi/src/session/editing.rs::copy_text<br/>ADR 2087"]

    KEY --> CMD
    CMD --> TAKE
    TAKE --> POLICY
    POLICY -->|"granted, or yes to the ask"| EVENT
    EVENT --> CHOOSE
    CHOOSE --> QUO
    CHOOSE --> GTK
    CHOOSE --> QT
    CHOOSE --> FFI
```

**Maintenance note.** Depends on: `crates/viewer-host/src/keys.rs`,
`crates/viewer-host/src/native_window.rs`, `crates/viewer-host/src/copying.rs`,
`crates/viewer-core/src/viewer/editing.rs`, `crates/viewer-core/src/select.rs`,
`crates/viewer-core/src/event.rs`, `crates/viewer-core/src/command.rs`,
`crates/viewer-ui/src/bin/quorra/typing/clipboard.rs`, `crates/viewer-ui/src/clipboard.rs`,
`crates/viewer-gtk/src/host.rs`, `crates/viewer-qt/src/host.rs`, `crates/viewer-qt/cpp/window.cpp`,
`crates/viewer-ffi/src/events.rs`, `crates/viewer-ffi/src/session/editing.rs`,
`crates/viewer-core/src/viewer/answers.rs`, `crates/viewer-core/src/open.rs`,
`crates/viewer-gtk/src/confined.rs`, `crates/viewer-ui/src/bin/quorra-confined/events.rs`,
`crates/viewer-ui/src/bin/quorra-confined/input.rs`,
`crates/viewer-ffi/include/quorra.h`, `crates/viewer-ffi/src/abi/shared.rs`,
`hosts/windows/Quorra.Interop/Native.Commands.cs`, `CLAUDE.md`, ADR 0519, ADR 1144, ADR 1971,
ADR 2087, ADR 2844, ADR 5069, ADR 8416, ADR 9030, ADR 9326, ADR 11212, ADR 11355 and ADR 11641, `crates/viewer-host/src/native_window/hearing.rs`.
Redraw it when the copy stops being a command, when `Query::Text` starts asking a level, when the order is chosen anywhere but
`copying.rs`, when a host gains or loses a clipboard — `quorra-confined`'s window, or the .NET host
of RFC 0010 — or when the soft hyphen's division stops being undone at the copy.

## What the walk leaves out

The walk follows one word across one page. It does not follow: a search, which reads the same
readback with its own rules for case, presentation forms, marks, right-to-left words and a hyphen that
divides a word at a line's end on a page that does not claim §14.8.1
(`crates/viewer-core/src/select.rs::find`, `Command::Find`; ADR 1100, ADR 1465, ADR 1477, ADR 7825); a page
whose producer stored its characters reversed (`/ReversedChars`, §14.8.2.5.3) or writes vertically
(§9.7.4.3); a selection across pages, whose parts `selected` joins with a line break; §12.5.6.10's
markup over a selection (`Edit::Markup`), which reads the same `Open::spans`; the accessibility
tree's names and speech, where §14.9.3's `/Alt` and §14.9.5's `/E` do apply
(`crates/viewer-core/src/accessibility.rs`); and the text inside a form field a person is typing
into, whose caret and selection are the field's (`Query::Offset`, ADR 0225, and
[how a form field is filled](how-a-form-field-is-filled.md)). Each has a row in `doc/crate-map.md`,
which is the next document to open.

## Keeping this document true

Written for the round that changes the code, not for the one that reads this.

1. **The test is the floor.** `tools/conformance/tests/teaching.rs` reads this file and holds
   every `crates/…`, `raster/…`, `doc/…` and `tools/…` path to a file or directory that exists, every
   `path::name` pair to a file that contains `name`, every pair of a type and a member to a
   member the type states, every `ADR NNNN` to a record in `doc/adr/`, every `§` to a clause of the standard
   and every blockquote to the words of the clause cited before it, every diagram to its
   **Maintenance note**, every stamped stage to its files (item 2), and `doc/HANDOVER.md` and
   `doc/crate-map.md` to a pointer to this file. Run it with `cargo test -p conformance --test teaching`.
2. **The test cannot read a sentence.** A round that moves a function between modules, splits a
   file, changes where a word gap is decided or which order a copy takes reads the Maintenance notes
   above for the files it touched, redraws the diagram and rewrites the sentence beside it **in the
   present tense, as what is** (ADR 1023), not as what changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage of this walk is stamped in
   `doc/teaching/stamps.tsv`, and a change to any file a stage's Maintenance note names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-text-is-selected-and-copied.md#Stage n'`.
3. **The running example's strings were read off the tree.** A round that changes stage 1, 2 or 4
   runs the commands of [Run it](#run-it), and a select-all and copy over the example's file, and
   corrects every
   string above that moved — a string reasoned out rather than read off is the kind of sentence this
   section exists to catch.
4. **A new stage or a new host shape is a new section** with a diagram and a Maintenance note, in
   the order the walk takes it.
5. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
6. **A bug found while drawing a diagram is reported, not fixed in the same change**: the diagram
   says what the code does, and a bug is a gap between that and what the standard says.

## Run it

The running example is `doc/teaching/fixtures/drucker.pdf`, the objects above with the page tree and
the cross-reference table a file needs. Stages 1 and 2 read it back with

```sh
cargo run -p pdf-model --example readback -- doc/teaching/fixtures/drucker.pdf
```

which prints the four lines stage 2 ends on, `Der Drucker druckt eine Seiten` with its U+00AD,
`zahl.`, `Drucken` and `1`, then `--- 41 glyph(s) marked the page; 0 code(s) §9.10.2 could not
name`. The clause's own EXAMPLE, on its own, and the structure's order with a copy over it are two
tests:

```sh
cargo test -p pdf-model --test navigation_suite accessibility::the_clauses_hyphenation_example_reads_back_as_one_word
cargo test -p viewer-core --test tagged_copy
```

The first reads `Drucker` back from §14.9.4's line (`crates/pdf-model/tests/accessibility.rs`);
the second runs stage 4 and stage 5's `logical_copy` over tagged pages — the structure's order, an artifact left out, an annotation where
the tree names it, a soft hyphen's word copied whole — and all nine pass.
