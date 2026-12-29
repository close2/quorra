# How a glyph reaches the screen

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who has
followed [how a page lands on the screen](how-a-page-lands-on-the-screen.md), seen its stage 3 hand a
`Tj` to `pdf-font` in one sentence, and wants to follow what happens inside that sentence. This
walk starts at one byte of a string operand and ends at the pixels three rasterisers colour for
it. `doc/crate-map.md` says what each crate is responsible for; this says what happens **in order**.

**This document is checked and it is also allowed to be wrong, and those two facts are the reason
for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains, and every ADR it
cites to a record. It cannot hold a *sentence* true: when a round moves a stage, the sentence about
the stage is the round's to redraw. Each diagram below ends with a **Maintenance note** that says
which files and records it depends on, so the round that changes one knows which diagram it has
made stale. The rules for that are in [Keeping this document true](#keeping-this-document-true).

## The running example

One page, one font, two lines:

```text
3 0 obj  << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 760]
            /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>
4 0 obj  << /Length 78 >>
stream
BT /F1 24 Tf 72 700 Td (AV) Tj ET
BT /F1 24 Tf 1 Tr 0.5 w 72 660 Td (AV) Tj ET
endstream
5 0 obj  << /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>
```

Read aloud: *in a text object, select font `F1` at 24 units, move to 72 across and 700 up, and show
the string `AV`; then do the same 40 units lower with the text rendering mode set to 1, stroke,
and a line width of half a unit.* The font is `Times-Roman` stated by name alone — no `/Widths`, no
`/FontDescriptor`, no program — which Table 109 permits for the standard 14 ("optional in PDF
1.0-1.7 for the standard 14 fonts"). That is the case this walk follows because it touches every
stage: the code table, a program this tree carries itself, the published metrics for the width,
and both a fill and a stroke at the end. Where a composite font (`Type0`) or an embedded program
would leave the route, the stage says where.

The figures below were read off the tree, not reasoned out: the objects above written out as
`doc/teaching/fixtures/av-in-times-roman.pdf`, drawn at scale 2 with `crates/pdf-model/examples/render_at.rs` from a `dev` build, and read
back with `crates/pdf-model/examples/readback.rs`. The drawing is 400 by 1520 pixels, the first
`AV` filled and the second drawn as an outline; the readback prints

```text
AV
AV
--- 4 glyph(s) marked the page; 0 code(s) §9.10.2 could not name
```

so all four codes reached a glyph and every glyph drew something. The pen's positions follow from
Times-Roman's published widths, 722 for both `A` and `V`: each glyph moves the pen 0.722 × 24 =
17.328 units, so `V` starts at 89.328 and the string ends at 106.656 on both lines.

The standard's own sentence about what the `Tj` must do with the two glyphs, §9.2.4:

> In either case, the Tj operator shall position the consecutive glyphs of a string according to their widths.

and, a paragraph later, where those widths live:

> The width information for each glyph shall be stored both in the font dictionary and in the font program itself.

The running example stores them in neither, which is the reason stage 4 has three sources rather
than one.

## The whole walk

Five stages. The first is *selection* — a byte becomes a code and the code a glyph in a face. The
second is *shape* — the face's program is evaluated into an outline, under a budget. The third is
*memory and honesty* — the outline is kept, and a glyph the program could not describe is said
out loud. The fourth is *place* — the width that moves the pen, and the matrix that puts the
outline where the pen is. The fifth is *pixels* — the outline becomes a fill or a stroke in the
display list, and three rasterisers draw it.

```mermaid
flowchart TD
    TJ["(AV) Tj in the page's content stream"]
    SHOW["Interpreter::show_text, one loop per code<br/>pdf-model/src/content/text/show.rs"]
    CODE["a byte becomes a code, the code a glyph in a face<br/>stage 1: pdf-font/src/loading/codes.rs, pdf-font/src/loading/glyphs.rs, standard.rs<br/>clause 9.4.3, 9.6.5.2, 9.7.6.2, 9.7.6.3, ADR 0133"]
    OUTLINE["the face's program becomes an outline, under the operation budget<br/>stage 2: pdf-font/src/loading/drawing.rs, cff.rs, type1.rs, read-fonts and skrifa<br/>clause 9.2.4, ADR 2572, ADR 0396, ADR 0727"]
    CACHE["the outline cache, and a refused glyph named in the page's report<br/>stage 3: pdf-font/src/loading/drawing.rs, pdf-model/src/content/text/show.rs, content.rs<br/>ADR 2586"]
    WIDTH["the width that positions it<br/>stage 4: pdf-font/src/loading/advances.rs, metrics.rs, standard_metrics.rs, pdf-model/src/content/text/placement.rs<br/>clause 9.2.4, 9.4.4, Table 109, ADR 2146"]
    RASTER["a fill or a stroke in the display list, and three rasterisers<br/>stage 5: pdf-model/src/content/text/paint.rs, pdf-render/src/display_list.rs, render-cpu, render-raster, render-gpu<br/>clause 9.3.6, 8.4.3.6, ADR 2570"]

    TJ --> SHOW
    SHOW -->|"LoadedFont::decode"| CODE
    CODE -->|"Placed: a face and a glyph index"| OUTLINE
    OUTLINE -->|"Arc of Path, or OutlineRefused"| CACHE
    SHOW -->|"LoadedFont::advance"| WIDTH
    CACHE -->|"LoadedFont::outline"| RASTER
    WIDTH -->|"glyph_to_text, then the text matrix"| RASTER
    CACHE -->|"nothing drawn: show.rs tallies Coverage, then complete"| REPORT["the page's report: Unsupported::Font"]
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content/text/show.rs`,
`crates/pdf-font/src/loading/codes.rs`, `crates/pdf-font/src/loading/glyphs.rs`,
`crates/pdf-font/src/loading/drawing.rs`, `crates/pdf-font/src/loading/advances.rs`,
`crates/pdf-font/src/standard.rs`, `crates/pdf-font/src/cff.rs`, `crates/pdf-font/src/type1.rs`,
`crates/pdf-font/src/metrics.rs`, `crates/pdf-font/src/standard_metrics.rs`,
`crates/pdf-model/src/content/text/placement.rs`, `crates/pdf-model/src/content/text/paint.rs`,
`crates/pdf-model/src/content.rs`, `crates/pdf-render/src/display_list.rs`, and the three backend
crates', `crates/render-cpu/src/lib.rs`, `crates/render-raster/src/lib.rs` and
`crates/render-gpu/src/lib.rs`. Redraw it when a glyph stops being drawn from an outline the font hands out per code, when
the width stops being a per-code table lookup, or when the display list grows a glyph item of its
own. The rule it draws — **the font answers three questions per code, `decode`, `outline` and
`advance`, and nothing downstream of `pdf-font` knows what kind of program the font is** — is the
one to keep true above all.

## Stage 1 — a byte becomes a code, and the code a glyph (`pdf-font`)

`Tj` reaches `crates/pdf-model/src/content/text/show.rs::show_text` (`TJ`, `'` and `"` reach the
same function), which hands the string to `LoadedFont::decode`. Everything that knows what a font
*is* lives in `pdf-font`; `pdf-model` holds a loaded font behind
`crates/pdf-model/src/content/font.rs` and asks it about codes, never about programs.

**The bytes become codes** in `crates/pdf-font/src/loading/codes.rs::decode`. A simple font takes
one byte per code. A composite font asks its CMap, `crates/pdf-font/src/cmap.rs::next_code`, which
does what §9.7.6.2 says:

> The codespace ranges in the CMap (delimited by begincodespacerange and endcodespacerange ) specify how many bytes are extracted from the string for each successive character code.

trying one byte, then two, up to four, against the ranges. It always consumes at least one byte, so
a string of *n* bytes yields at most *n* codes whatever the CMap says — the bound principle 3 asks
for, held by construction rather than by a counter. The running example yields two codes, 65 and 86.

**A code becomes a glyph** in `crates/pdf-font/src/loading/glyphs.rs::placed_glyph`, whose answer
is a `Placed` — a face and a glyph index in it, the key of everything that follows. It matches on
`CodeMapping` (`crates/pdf-font/src/loading.rs`), decided once when the font loads
(`crates/pdf-font/src/loading/opening.rs::load_simple`, `load_composite`), so nothing per code
re-reads a dictionary. It has four variants: `Named` and `Composite` are the two below;
`Substituted` is a composite font drawn from a substitute face, each code reaching the glyph of
the character §9.10.2 gives it, in that face or in one it borrows for a character it does not draw
(`crates/pdf-font/src/loading/substitution.rs::substituted_glyph`, ADR 3067); and `MetricsOnly` is a font
whose program was refused, which reaches no glyph and keeps what the document's dictionary states of
a code: the widths (ADR 1094), and for reading text back the producer's `/ToUnicode` and a
composite font's registered collection (ADR 8709).

- **A simple font's codes are a table**, `CodeTable` in `crates/pdf-font/src/loading.rs`: 256
  entries of an optional glyph index. For an embedded Type 1 or bare CFF program it is built by
  `crates/pdf-font/src/name_keyed.rs::simple_code_table`, through §9.6.5.2's glyph names; for a
  TrueType program by `crates/pdf-font/src/truetype.rs::truetype_code_table`, through §9.6.5.4's
  choice of `cmap` subtable and the tiers past it that ADR 1943 states as this tree's own. For a
  name a `/Differences` array gives, the `(3, 1)` subtable is asked only if the name is a
  single-character row of the Adobe Glyph List or Table D.6 (`encoding::listed_character`, whose
  one lookup decides the membership and answers the character, ADR 8886); a name the lists do not map — `o.sc`,
  or `uni0041`, whose character the List Specification only derives — goes to `post` first, and the
  derivation is the last recovery (`truetype.rs::named_glyph`, ADR 8797). A `cmap` slot that holds glyph 0
  answers nothing: the clause's next route is asked, and `.notdef` is drawn where none has a glyph (ADR 9709). A code
  the table does not answer reaches no glyph — the code is never used as a glyph index by default.
- **For the running example there is no program**, and the table is built against a face this tree
  carries: `crates/pdf-font/src/substituted.rs::substitute_code_table` turns each name of
  `/WinAnsiEncoding` (`crates/pdf-font/src/glyph_names.rs::encoding_names`) into the glyph of the
  same name in the substitute. A face installed on the machine is an `sfnt` and is reached by
  character instead: the Adobe Glyph List, Table D.6's column for a Dingbats name, then the face's
  own CFF charset and `post` table for a name its `cmap` does not reach (ADR 8326). Which substitute
  is decided in
  `crates/pdf-font/src/substitute.rs::find_styled`: a standard 14 name, or a style of a family that
  copies one (`TimesNewRomanPS-BoldMT`, ADR 10077), is answered by
  `crates/pdf-font/src/standard.rs::face`, compiled in, and not by the machine's installed fonts
  (ADR 0133), so the page is a property of the document. One case reaches the machine:
  `crates/pdf-font/src/substituted.rs::substitute_face` takes a face of the same family installed
  there (`crates/pdf-font/src/substitute.rs::installed_wider`) where the font's dictionary states its
  `/FirstChar` and `/LastChar` and that face answers a code of the range the compiled-in one does
  not, losing none it answers. The running example states no range, so its page is the compiled-in
  face's. `Times-Roman` is `data/standard-fonts/FoxitSerif.pfb`,
  compiled into the binary — and, despite its extension, a bare CFF program; its first four bytes
  are a CFF header (`01 00 04 02`).
- **A composite font's codes go through a CID.** `crates/pdf-font/src/loading/glyphs.rs::composite_selection`
  takes the CMap's CID for the code, then its notdef mapping, then CID 0, which is §9.7.6.3's order
  ("If no glyph exists for that CID, the glyph for CID 0 (which shall be present) shall be
  substituted."); the CID becomes a glyph index through `CidToGlyph`
  (`crates/pdf-font/src/composite.rs::cid_to_glyph`): a CID-keyed CFF's charset, a `/CIDToGIDMap`
  stream bounded at two bytes for each of 65 536 CIDs, or the identity. An index past the program's last
  glyph is no glyph, so such a CID goes on to CID 0 (ADR 9710).

One sentence of the standard is deliberately *not* applied here. §9.6.5.2:

> If an encoding maps to a character name that does not exist in the Type 1 font program, the .notdef glyph shall be substituted.

The substitution happens at the drawing step (`crates/pdf-font/src/loading/drawing.rs::drawn_glyph`,
which `outline` asks before the cache of stage 3), not in the table, because
three instruments read the table to count codes that reached nothing (ADR 0152); writing `.notdef`
into it would obey the `shall` by blinding them. The doc comment on
`crates/pdf-font/src/loading/drawing.rs::outline` argues it at length.

```mermaid
flowchart TD
    BYTES["string bytes 41 56"]
    DECODE["LoadedFont::decode<br/>pdf-font/src/loading/codes.rs"]
    ONE["simple: one byte, one code"]
    CMAP["composite: CMap::next_code<br/>cmap.rs, clause 9.7.6.2"]
    PLACED["LoadedFont::placed_glyph<br/>pdf-font/src/loading/glyphs.rs, on CodeMapping"]
    TABLE["CodeTable of 256 entries<br/>name_keyed.rs, truetype.rs, substituted.rs"]
    FACE["standard 14 name: standard::face<br/>FoxitSerif.pfb, a bare CFF, ADR 0133"]
    CID["composite_selection: CID, notdef CID, CID 0<br/>CidToGlyph in composite.rs, clause 9.7.6.3"]
    OUT["Placed: face and glyph index"]

    BYTES --> DECODE
    DECODE --> ONE
    DECODE --> CMAP
    ONE --> PLACED
    CMAP --> PLACED
    PLACED -->|"Named"| TABLE
    TABLE -.->|"built at load against"| FACE
    PLACED -->|"Composite"| CID
    PLACED -->|"Substituted: the code's character in a substitute, ADR 3067"| SUB["substituted_glyph<br/>pdf-font/src/loading/substitution.rs"]
    SUB --> OUT
    PLACED -->|"MetricsOnly: no glyph, widths and /ToUnicode kept, ADR 1094, 8709"| NONE["no Placed"]
    TABLE --> OUT
    CID --> OUT
```

**Maintenance note.** Depends on: `crates/pdf-font/src/loading/codes.rs`,
`crates/pdf-font/src/cmap.rs`, `crates/pdf-font/src/loading/glyphs.rs`,
`crates/pdf-font/src/loading.rs`, `crates/pdf-font/src/loading/opening.rs`,
`crates/pdf-font/src/name_keyed.rs`, `crates/pdf-font/src/truetype.rs`,
`crates/pdf-font/src/substituted.rs`, `crates/pdf-font/src/substitute.rs`,
`crates/pdf-font/src/standard.rs`, `crates/pdf-font/src/composite.rs`,
`crates/pdf-font/src/glyph_names.rs`, `crates/pdf-font/src/loading/drawing.rs`,
`crates/pdf-font/src/loading/substitution.rs`,
`crates/pdf-model/src/content/text/show.rs`, `crates/pdf-model/src/content/font.rs`,
`crates/pdf-font/src/encoding.rs`, `crates/pdf-model/src/content/run/text_ops.rs` and ADRs 0133, 0152, 1094, 1943, 3067, 8709, 8797,
8886, 9709, 9710 and 10077.
Redraw it when the code-to-glyph decision stops being taken once at load, or when a standard 14
name starts being answered from the machine in more than the one case above.

## Stage 2 — the face's program becomes an outline, under the operation budget (`pdf-font`)

`crates/pdf-font/src/loading/drawing.rs` holds the one place a glyph's program is run,
`build_outline`, and it dispatches on the kind of program the face holds:

- **A bare CFF** — the running example's face, and an embedded `/FontFile3` — goes to
  `draw_bare_cff`, which calls `crates/pdf-font/src/cff.rs::draw_unless_defect`: it resolves the
  sub-font a CID-keyed program keeps for the glyph — the Font DICT its `FDSelect` selects, or, where
  that selects none and the Font DICT INDEX holds one, that one, since every index the format can
  state is then 0 (`selected_font_dict`, ADR 7806), its Private DICT read once for all the font's
  glyphs (`cff::Subfonts`, ADR 11157) — refuses the glyph by name where its charstring
  reaches a construction `read-fonts`' Type 2 evaluator draws wrong (ADR 4027, said in stage 3),
  and otherwise runs the evaluator into a pen. Every glyph is asked: one loop over its bytes
  answers for a plain one, and a walk that follows its calls for the rest
  (`crates/pdf-font/src/embed/reach.rs::plainly_sound`, ADR 10578). A face this program substituted
  is not asked.
- **A Type 1 program** goes to `crates/pdf-font/src/type1.rs::draw`, over the program parsed once
  when the font loaded. Its `/FontMatrix` is read once, all six elements, by
  `crates/pdf-font/src/type1_matrix.rs`: `read-fonts` refuses a zero fourth element (a quarter
  turn) and keeps a translation only in whole units, so it is handed only a plain scale
  `[s 0 0 s 0 0]`, and any other matrix is read at that scale with each point carried through
  the stated matrix here; a matrix with no inverse is refused by name (ADRs 7662 and 7813).
- **An OpenType font's `CFF ` table** is read as a bare CFF is, by `cff::draw_opentype` at the
  face's `head` units per em (ADR 7837).
- **A TrueType `sfnt`** goes to `skrifa`'s outline collection, drawn unhinted at the em; ADR
  0727's hint-reliant family alone is drawn through a
  hinting instance (`hinting`, a `OnceLock`, built only for such a face), and a hinted draw that
  fails is drawn again unhinted and recorded, glyph and interpreter's reason, so that stage 3's
  report can say it (ADR 3894). The interpreter runs under `skrifa`'s own bounds — a million
  instructions, 32 nested calls, a cap on backward jumps — stated on `hinting` and held at their
  edges by tests, not by an argument of ours (ADR 8800). A glyph the program counts and whose
  description cannot be read, a composite containing itself for one, is a refusal like a charstring's (ADR 10023).

**Each point is the one the charstring states.** `read-fonts`' own drawing keeps a Type 1 or CFF
point only in whole units, rounded down, before any matrix; every one of the three routes above
evaluates the charstring through `read-fonts` but carries its points through the program's matrix in
`crates/pdf-font/src/charstring_points.rs` (`StatedPoints`), which is the dependency's arithmetic with
that rounding left out, so a point `100 3 div` states is drawn at 33.333… (ADR 7837).

**The pen does the scaling**: `PathPen` (`crates/pdf-font/src/loading.rs`) multiplies every point
by one over the program's units per em — a bare CFF's or a Type 1 program's taken from its
`FontMatrix` as stated, a fraction kept where `read-fonts` rounds it (ADRs 2180, 7710) — so the outline
leaves in ems, the unit stage 4's matrix expects. A substitute drawn for a document whose
`/Widths` say the original was narrower is also compressed horizontally,
`crates/pdf-font/src/metrics.rs::substitute_stretch`, by the median ratio of the stated widths to
the face's where that lies between `MIN_STRETCH`, a half, and `NO_STRETCH`, one; a median below half
reads as codes reaching the wrong glyphs rather than a narrower cut, and is not compressed at all.

**The outline is tidied, and the substitute is wound one way.** `without_point_contours` first
drops contours of a single point (ADR 2330), and an outline left empty is `Ok(None)`: nothing to
draw, which is not an error. Then a substitute's path goes through
`crates/pdf-font/src/substituted.rs::wound_counter_clockwise`, which measures each contour's signed
area rather than trusting the format's convention, because a face this tree chose must not draw
differently from the same face under another fill rule (ADR 0396); an embedded program's winding is
the producer's and is left as drawn.

**The budget is the evaluator's own.** A charstring can call subroutines that call subroutines, ten
deep by Adobe's limit, so a few hundred bytes can ask for billions of operations. `read-fonts`
counts every operand and operator a glyph's evaluation reads, inside its subroutines, and stops the
glyph at a million (ADR 2572). This crate's own walks over charstrings spend the same number,
`crates/pdf-font/src/cff.rs::CHARSTRING_OPERATIONS`: `calls_local_subr` (the repair's question)
and `crates/pdf-font/src/embed/reach.rs::walk` (the subset writer's, and the check above), each of
which answers on its own safe side when the budget runs out — the repair counts the glyph as calling
a local subroutine, the writer keeps every subroutine, the check leaves the glyph to the evaluator,
which stops it at the same count. The one loop asked before the check's walk leaves it any
charstring of more bytes than that. A Type 1 program's charstrings reach the same evaluator
through `crates/pdf-font/src/type1.rs::draw`, and that file's tests hold the same pair as the CFF
ones in `crates/pdf-font/src/cff_budget_tests.rs`: a fan-out past the budget is refused, a modest
one is evaluated to its answer. Nothing measures a glyph's cost ahead of its evaluation: that would be a second
charstring interpreter in a crate that reads them through `read-fonts` precisely to have one.
`crates/pdf-font/src/cff_conformance.rs`, mounted from `cff.rs` as `cff::conformance`, is not on
this path either: it is the PDF/A validator's reader of a bare CFF's layout against Technical Note
#5176 (ADR 7173), and runs only when a file is judged; its `charstrings` module runs every glyph
against Technical Note #5177 under a budget of its own (ADR 7317), to name departures, never to
draw. Its Type 1 counterpart, `crates/pdf-font/src/type1_conformance.rs` mounted from `type1.rs` as
`type1::conformance` (ADRs 7237, 7373), is off the path the same way. Nor is
`crates/pdf-font/src/cff_followed.rs` (`cff::with_layout_followed`): the PDF/A converter's
restatement of such a program in that layout, which copies charstrings and subroutines verbatim
(ADR 7277); nor `crates/pdf-font/src/cff_charstrings_followed.rs` (`cff::with_charstrings_followed`,
ADR 7726), which removes a charstring's bytes that state nothing — a path operator with no argument,
bytes after `endchar`, a mask over no stem — and writes stems no mask numbers horizontal first; nor its
Type 1 counterpart, `crates/pdf-font/src/type1_followed.rs`
(`type1::with_format_followed`, ADRs 7325, 7445, 7910 and 7973), which re-encrypts a program's
portion, writes the Private dictionary entries the format fixes — an empty `BlueValues`, `MinFeature`,
`password`, and a hint-replacement `OtherSubrs` array no charstring reads — keeps every charstring's
bytes but where a three-stem hint is written as its three zones, bytes after `endchar` are dropped or
a subroutine finishing the glyph is written ending with `return` (`type1_hints_restated.rs`), and
draws each glyph from both programs only to prove them the same.

```mermaid
flowchart TD
    PLACED["Placed: face and glyph"]
    BUILD["LoadedFont::build_outline<br/>pdf-font/src/loading/drawing.rs"]
    CFF["bare CFF, or OpenType's CFF table: cff::draw<br/>read-fonts' Type 2 evaluator, StatedPoints, ADR 7837"]
    T1["Type 1: type1::Program::draw<br/>StatedPoints, ADR 7837"]
    SFNT["TrueType sfnt: skrifa outline, unhinted<br/>hinting only for ADR 0727's family"]
    BUDGET["a million operations per glyph<br/>read-fonts' count, CHARSTRING_OPERATIONS restates it, ADR 2572"]
    PEN["PathPen: one over units per em, substitute_stretch between a half and one"]
    WIND["a substitute: wound_counter_clockwise, ADR 0396"]
    TIDY["without_point_contours, ADR 2330"]
    ANSWER["Ok(Some(outline)), Ok(None) for nothing to draw, Err(OutlineRefused)"]

    PLACED --> BUILD
    BUILD --> CFF
    BUILD --> T1
    BUILD --> SFNT
    CFF -.-> BUDGET
    T1 -.-> BUDGET
    SFNT -.-> BUDGET
    CFF --> PEN
    T1 --> PEN
    SFNT --> PEN
    PEN --> TIDY
    TIDY --> WIND
    WIND --> ANSWER
```

**Maintenance note.** Depends on: `crates/pdf-font/src/loading/drawing.rs`,
`crates/pdf-font/src/cff.rs`, `crates/pdf-font/src/type1.rs`, `crates/pdf-font/src/type1_matrix.rs`,
`crates/pdf-font/src/charstring_points.rs`, `crates/pdf-font/src/embed/reach.rs`,
`crates/pdf-font/src/loading.rs`, `crates/pdf-font/src/metrics.rs`,
`crates/pdf-font/src/substituted.rs`, `crates/pdf-font/src/cff_budget_tests.rs`, the `read-fonts`
and `skrifa` versions in `Cargo.toml`, and ADRs 0396, 0727, 2180, 2330, 2572, 3894, 7662, 7710, 7806, 7813, 7837, 8800 and 10578. Redraw it when a program kind gains an evaluator of this tree's
own, when the budget stops being the evaluator's, or when a substitute stops being re-wound.

## Stage 3 — the outline is kept, and a refused glyph is said out loud (`pdf-font`, `pdf-model`)

**One cache per loaded font.** `OutlineCache` (`crates/pdf-font/src/loading.rs`) maps a `Placed`
to `Result<Option<Arc<Path>>, OutlineRefused>`, behind a mutex in the font. `drawing` in
`crates/pdf-font/src/loading/drawing.rs` reads it first and runs `build_outline` only on a miss.
The faces whose glyphs it keeps are the font's own program, for a CIDFont whose `/FD` names class
faces (§9.8.3.3) each of those, and for a substituted composite font each face it borrows for a
character the chosen face does not draw (ADR 3067). What it holds is bounded in bytes, not in
glyphs, because one glyph's outline is bounded only by the evaluator's budget:
`drawing.rs::keep_outline` keeps an answer until the font holds `MAX_OUTLINE_BYTES`, sixty-four
mebibytes, and nothing kept is ever evicted (ADR 4487). A glyph past that is kept by the page that
shows it, for the page's length (`OutlinesPast`, ADR 10662). So a program is evaluated once per
distinct glyph of a loaded font, whatever it answered, until that bound, and once a page past it.
The page is charged for each outline it holds, once, whoever built it
(`crates/pdf-model/src/content/resident.rs::outline_of`).
The `Arc` is the point of the shape — the second `A` on a page, and the thousandth, is a reference
count, and stage 5's `render-raster` uploads one outline once however many fills name it.

**The cache keeps the refusal, not only the outline.** `outline` answers `None` both for a glyph
with nothing to draw and for one whose program the evaluator stopped on, because nothing is drawn
for either; `outline_refusal` reads the *same* entry and tells them apart (ADR 2586). The one
refusal that draws is a glyph the charstring interpreter would draw wrong: `outline` answers the
font's `.notdef` in its place (ADR 4027), and `notdef_stand_in` is how the page learns it did. Where
the program holds no `.notdef`, or the glyph refused is `.notdef` itself, nothing stands in: the
refusal says so in its reason, and the page counts no code as drawn as `.notdef` (ADR 9203). Principle 1
is why the refusal is kept: a glyph stopped by stage 2's budget is not counted with the glyphs a
program describes as empty, which would make the page say something untrue about the file.

**The report is asked in `pdf-model`**, by
`crates/pdf-model/src/content/text/show.rs::account_for_a_missing_mark`, only for a code that drew
nothing and does not read back as a space. The space is excused because an empty glyph is what it
should draw; a glyph whose description nothing could read is no such answer, so where the font has
refused an outline `draw_code` counts the refusal whatever the code reads back as (ADR 10223). Its
questions run narrowest first: was the glyph lost
to a repair of the program (`glyph_lost_to_repair`, ADR 0808); did the evaluator refuse it
(`outline_refusal`); is it a glyph the program holds and describes as blank; else the code reached
no glyph at all. The answers are tallied per font into `Coverage`
(`crates/pdf-model/src/content/text.rs`), once per string by `tally_glyphs`, under the object the font is and
not its resource name, which a page and a form may each give to a font of their own (ADR 9712) — a
font written into the resource dictionary itself is no object and is known by a digest of its name
and its entries (`font.rs::FontOrigin::stated`, ADR 9925), under which the page also loads it once (ADR 10662) — beside a count of the codes
drawn as a `.notdef` stand-in. When the page is complete,
`crates/pdf-model/src/content.rs::complete` calls `report_glyph_coverage`, which writes each
font's tally as one `Unsupported::Font` sentence per kind of loss: glyphs lost to a repair, glyphs
refused — "the evaluator refuses the outline of glyph …", with the evaluator's own reason and the
number of codes that reached it — glyphs drawn as `.notdef`, codes a substitute reaches no glyph
for (ADR 2880), and a program that drew nothing at all. A font every one of whose empty codes was
lost, refused or unreached does not also get that last sentence.

**A font whose whole program was refused takes no part in that tally.** Its codes never reach
`account_for_a_missing_mark`: `show.rs::advance_through_a_refused_font` moves the pen by the width
the dictionary states, counts no code as unnamed, and — because §9.10.2's `/ToUnicode` and a
composite font's registered collection are statements about a code, not about a program — reads
each code back and places it in the text layer where `/W` or `/Widths` put it, drawing nothing (as
rendering mode 3 does). The page's own `Unsupported::Font` already says the whole font was refused,
so a count per code would say it again (ADR 8709).

**Two more sentences reach the same report, and neither is about a code that drew nothing.** A
hint-reliant TrueType glyph whose instructions did not run was drawn, from its outline unhinted, so
`crates/pdf-model/src/content.rs::report_unhinted_glyphs` asks each font once after the page and
writes one `Unsupported::Font` per font naming the first such glyph, the interpreter's reason and
how many glyphs were drawn so (ADR 3894): the redraw is said, not silent. And a font entry that
reached no dictionary is said before any glyph, by
`crates/pdf-model/src/content/text/show.rs::font_to_show`, which `show_text` asks first, from the
text state's `owed_font_report`, whether the string is then not drawn or drawn in the reader's
substitute (ADR 2550, ADR 2612).

**A font's load has a second voice, in the page's other list.** Every class of repair `pdf-font`
logged while it loaded the font — a `/Widths` holding a non-number, a `/Differences` it read past —
is kept on the font (`LoadedFont::repaired`, gathered by `repair::logged_by` from what
`repair::noted` logs), because a font is loaded once and drawn by many pages and the document's
channel hears of it once. `crates/pdf-model/src/content/font.rs`'s `Interpreter::say_font_repairs`
puts those classes into `Interpretation::repaired` wherever the page says its other per-font
notes: after a fresh load, after the substitute for an unreadable program, after a metrics-only
font, and when a font is served from the cache that outlives the page. The fresh load and the
cache say one list, `Interpreter::say_what_the_font_owes`, so a page served the font says every
note a page that loaded it says (ADR 6293). The one class the page already says in words of its
own, the unreadable program, is left out, as the refusal naming the substitute face (ADR 6261); a
bound that cut a `/ToUnicode` is no repair, and the page names it as a limit reached (ADR 9630). A
Type 3 font says none.

```mermaid
flowchart TD
    ASK["LoadedFont::outline(code)"]
    DRAWN["drawn_glyph: the Placed, or .notdef where clause 9.6.5.2 applies"]
    LOOK["drawing: the font's OutlineCache"]
    HIT["hit: the cached answer"]
    MISS["miss: build_outline, then kept below MAX_OUTLINE_BYTES<br/>keep_outline, ADR 4487"]
    SOME["Some(Arc of Path): to stage 5"]
    NONE["None: nothing drawn"]
    MISSING["account_for_a_missing_mark<br/>pdf-model/src/content/text/show.rs"]
    Q["repair loss, then outline_refusal, then blank, then no glyph"]
    COV["Coverage per font, tally_glyphs, ADR 9712"]
    DONE["complete, report_glyph_coverage: one Unsupported::Font per font and kind of loss<br/>pdf-model/src/content.rs, ADR 2586, ADR 2880"]

    ASK --> DRAWN --> LOOK
    LOOK --> HIT
    LOOK --> MISS
    HIT --> SOME
    HIT --> NONE
    MISS --> SOME
    MISS --> NONE
    NONE --> MISSING --> Q --> COV --> DONE
    UNHINTED["report_unhinted_glyphs: glyphs drawn unhinted<br/>pdf-model/src/content.rs, ADR 3894"]
    OWED["font_to_show: owed_font_report, before any glyph<br/>pdf-model/src/content/text/show.rs, ADR 2550"]
    UNHINTED --> DONE
    OWED --> DONE
```

**Maintenance note.** Depends on: `crates/pdf-font/src/loading.rs`,
`crates/pdf-font/src/loading/drawing.rs`, `crates/pdf-model/src/content/text/show.rs`,
`crates/pdf-model/src/content/text.rs`, `crates/pdf-model/src/content.rs`,
`crates/pdf-model/src/content/font.rs`, `crates/pdf-model/src/content/run/text_ops.rs`,
`crates/pdf-model/src/content/resident.rs`,
`crates/pdf-font/src/loading/findings.rs`, `crates/pdf-font/src/repair.rs` and ADRs 0808, 2550,
2586, 2612, 2880, 3067, 3894, 4027, 4487, 6261, 8709, 9203, 9712, 9925, 10023, 10223 and 10662.
Redraw it when the cache gains an eviction or a second home, when a refusal stops being cached,
or when the report's order of questions changes.

## Stage 4 — the width that positions it (`pdf-font`, `pdf-model`)

**The advance is one lookup.** `crates/pdf-font/src/loading/advances.rs::advance` reads a table by
the code's selector — the code for a simple font, the CID for a composite one — and divides by a
thousand, the unit of Table 109's `/Widths` in §9.6.2.1:

> The glyph widths shall be measured in units in which 1000 units correspond to 1 unit in text space.

The table is built once at load, so the per-character path neither allocates nor consults a
program. **What goes into it** for a simple font is decided once per font by
`crates/pdf-font/src/metrics.rs::simple_widths`, and which list of sources it walks depends on what
the dictionary states:

1. **`/FirstChar` and `/Widths`**, read by `stated_widths`: the document's own statement, which
   governs every code in its range and always wins. A code outside the range takes Table 120's
   `/MissingWidth` (`missing_width`), which `LoadedFont::advance` supplies as the default width —
   except that a font stating no descriptor has no `/MissingWidth` to read, so such a code takes
   the advance of the glyph the drawn face actually paints for it (`painted_glyph_widths`, ADR
   3046). An array it cannot read as Table 109 states it — an element that is no number — is read
   as far as it goes and logged as `font/widths-malformed`, which the font keeps and every page
   selecting it says in its `repaired` (ADR 6261).
2. **No `/Widths`, and one of §9.6.2.2's fourteen**, which Table 109 lets omit the array
   ("Required; optional in PDF 1.0-1.7 for the standard 14 fonts"): **the published metrics of the
   face it names** first — Adobe's Core 14 AFM files, which the test `every_table_is_its_afm_file`
   holds the compiled-in tables equal to (ADR 6280) —
   `crates/pdf-font/src/standard_metrics.rs::for_request` and its `width` by glyph name, so the running example's line is laid out by Times-Roman's metrics and not by the
   Foxit face's, and the layout is a property of the document rather than of the face this tree
   happened to carry (ADRs 0007, 2687). ADR 2146 has the PDF/A converter, `pdf-archive-convert`,
   write the same widths into the dictionary when it embeds that face, so the converted file lays
   out exactly as the viewer showed it; [how a document becomes PDF/A](how-a-document-becomes-pdfa.md)
   is the walk that follows the file there. A code the metrics do not name falls to the advances of the
   program this reader draws (`program_widths`; an embedded Type 1 program under one of the
   fourteen names is not asked), and a code naming a glyph neither holds is advanced by that
   program's `.notdef` (`notdef_advanced`, ADR 2942).
3. **No `/Widths`, and outside the fourteen**: the font is missing an array the table requires,
   and the file states no layout. The order is the owner's (answer A859, ADR 2898): the
   embedded program's own advance for a code that reaches a glyph other than `.notdef` — Table
   109's "consistent with the actual widths given in the font program" — then the resembling
   standard font's published metrics (`resembling_widths`), then `/MissingWidth`, or for a font
   with no descriptor the painted glyph's advance as in item 1. A substitute's face is no program
   of the file's, so it is not the first step. Which steps answered is recorded
   (`SuppliedWidths`) for the report the caller owes and for the archive's
   `layout-from-this-viewer`.

A composite font's table is `/W`, `crates/pdf-font/src/metrics.rs::composite_widths`, with `/DW`
behind it (`crates/pdf-font/src/loading/opening.rs::composite_default_width`) and 1000,
`DEFAULT_CID_WIDTH`, behind that (§9.7.4.3). The public `LoadedFont::program_advance`
(`crates/pdf-font/src/loading/advances.rs`) is not read by layout at all — a program's advances
reach the table only through the steps above — and is there for the PDF/A crates, which compare
the dictionary with the program (§9.2.4's "These widths shall be consistent with the actual
widths given in the font program.").

**The pen moves, and the glyph is placed, in `pdf-model`.** §9.4.4 gives the displacement; for
horizontal writing `crates/pdf-model/src/content/text/placement.rs::advance_step` computes it as
the advance times the font size, plus `Tc`, plus `Tw` where the code is a single-byte 32 the font's codespace holds (`Code::takes_word_spacing`;
a one-byte 32 that §9.7.6.3's recovery returned is not one, ADR 8798), all
times `Th`, and `advance_past` in `show.rs` applies it to the text matrix after the glyph is drawn.
Before it is drawn, `glyph_to_text` builds the matrix that takes the em-sized outline into text
space — the size times the horizontal scale across, the size up, the rise — and the glyph's
transform is that, then the text matrix, then the current transformation matrix. A font this tree
refused outright still runs this stage (`advance_through_a_refused_font`, by the same `advance_past`):
a refused font loses its marks, never the position of everything after it — nor the text its
dictionary states, which [how text is selected and copied](how-text-is-selected-and-copied.md)
follows into the text layer (ADR 8709).

```mermaid
flowchart TD
    CODE["code 65, then 86"]
    ADV["LoadedFont::advance: table by selector, divided by 1000<br/>pdf-font/src/loading/advances.rs"]
    BUILT["built once at load"]
    W["1. /FirstChar and /Widths: stated_widths<br/>outside the range /MissingWidth, or the painted glyph, ADR 3046"]
    STD["2. no /Widths, one of the fourteen: published metrics, then the drawn program, then its .notdef<br/>StandardFont::for_request, ADRs 2146, 2687, 2942"]
    PROG["3. no /Widths, outside the fourteen: the embedded program, resembling metrics, /MissingWidth<br/>A859, ADR 2898; recorded as SuppliedWidths"]
    CW["composite: /W, then /DW, then 1000"]
    G2T["glyph_to_text: size, Th, rise<br/>pdf-model/src/content/text/placement.rs"]
    STEP["advance_step: (w0 times Tfs plus Tc plus Tw) times Th<br/>clause 9.4.4"]
    MATRIX["then the text matrix, then the CTM: the glyph's transform"]

    BUILT -->|"/Widths stated"| W
    BUILT -->|"none, of the fourteen"| STD
    BUILT -->|"none, outside them"| PROG
    BUILT --> CW
    W -.-> ADV
    STD -.-> ADV
    PROG -.-> ADV
    CW -.-> ADV
    CODE --> ADV
    CODE --> G2T --> MATRIX
    ADV --> STEP -->|"advance_past, after the draw"| MATRIX
```

**Maintenance note.** Depends on: `crates/pdf-font/src/loading/advances.rs`,
`crates/pdf-font/src/metrics.rs`, `crates/pdf-font/src/standard_metrics.rs`,
`crates/pdf-model/src/content/text/placement.rs`, `crates/pdf-model/src/content/text/show.rs`,
`crates/pdf-font/src/loading/glyphs.rs`, `crates/pdf-font/src/loading/opening.rs`,
`crates/pdf-font/src/loading.rs`, ADR 0007, ADR 2146, ADR 2687, ADR 2898, ADR 2942, ADR 3046, ADR 6261, ADR 6280 and
ADR 6021, which says why no file of the PDF/A crates is named here, ADR 8709 and ADR 8798. Redraw it when the advance stops being a table built at load, when the order of the width
sources changes, or when `LoadedFont::program_advance` starts being read by layout.

## Stage 5 — a fill or a stroke in the display list, and three rasterisers (`pdf-model`, `pdf-render`, the backends)

**The rendering mode is read once per string.** `GlyphPainting`
(`crates/pdf-model/src/content/text/glyph_painting.rs`) turns §9.3.6's `Tr` into three independent
answers — fill (modes 0, 2, 4, 6), stroke (1, 2, 5, 6), clip (4 to 7) — and
`crates/pdf-model/src/content/text/paint.rs::show_program_glyph` does them in that order. On an
optional-content layer that is off, the fill and the stroke are false and the clip stands, because
§8.11.3.1 keeps the graphics state a hidden section leaves behind. `GlyphPainting` carries more
answers than these three — the knockout and overprint questions of clause 11 — which this walk does
not follow. There is
no glyph item in the display list; a glyph is a path like any other:

- **Fill**: `fill_glyph` emits `Command::Fill` (`crates/pdf-render/src/display_list.rs`) with the
  outline's `Arc` itself, the glyph's transform from stage 4, and the non-zero winding rule. The
  outline is shared with stage 3's cache, not copied. A fill in a tiling pattern is the exception:
  it goes to the interpreter's `tile` (`crates/pdf-model/src/content/pattern.rs`), which repeats the pattern's cell through the outline.
- **Stroke**: `stroke_glyph` copies the outline into user space first and emits `Command::Stroke`
  with the current transformation matrix alone, because §9.3.6 says of the stroke

  > The graphics state parameters affecting those operations, such as line width, shall be interpreted in user space rather than in text space.

  — the running example's second line pays that copy, the first does not. A glyph stroked in a
  tiling pattern is tiled the same way, over the outline already in user space (ADR 0735).
- **Clip**: the outline joins the text object's clip, which
  `crates/pdf-model/src/content/text/end_object.rs` makes the clipping path at `ET`.

**Three rasterisers draw the list**, and the page walk's stage 5 says why there are three; here is
what each does with a glyph:

- **`render-cpu`, the oracle**, fills through `crates/render-cpu/src/fill.rs::draw_fill`: its own
  area-coverage scan converter (`crates/render-cpu/src/scan.rs`) over `tiny-skia`, the fill rule as given, no glyph cache — each fill
  is converted again. It strokes in `crates/render-cpu/src/stroke.rs::draw_stroke`, with
  `tiny-skia`'s stroker and dasher.
- **`render-raster`, quorra's rasteriser on `wgpu`**, the default lane, encodes a fill in
  `crates/render-raster/src/scene/fills.rs::fill`, which uploads the path through
  `crates/render-raster/src/scene/outlines.rs::outline`, asking first
  `crates/render-raster/src/cache.rs`'s cache, keyed by the `Arc`'s identity: one
  glyph outline, any number of fills, one upload. Its stroke is
  `crates/render-raster/src/stroke.rs::encode`: it cuts a dash pattern with `kurbo`'s dasher in
  `dash`, then hands the path to quorra's rasteriser, which widens it and draws its caps and joins
  itself from one device width — except where the placement is anisotropic and one width cannot
  say it, where `expanded` outlines the stroke with `kurbo`'s stroker first and the rasteriser
  fills the result.
- **`render-gpu`, `vello` on `wgpu`**, the cross-backend comparison, encodes in
  `crates/render-gpu/src/scene.rs::encode_fill_command` and `encode_stroke`; `fill_rule` maps the
  rule to `peniko`'s.

**Where the three must agree on a stroke's end**, the rule is in the crate they share. A dash
pattern whose zero-length dash falls exactly on an open subpath's end paints a dot there with its
cap, by §8.4.3.6 and §8.5.3.2; `tiny-skia`'s dasher would stop short of it and `kurbo`'s would
not, so `crates/pdf-render/src/dash_end.rs::extended_to_a_zero_dash_at_the_end` extends the path
by a straight step for all three, and each backend's zero-length-dash route calls it
(`zero_length_dashes` in `render-cpu` and `render-gpu`, `dash` in `render-raster`), ADR 2570.
Whether the dash falls *exactly* on the end is decided on the decimals the file wrote rather than
on their `f32` images (`crates/pdf-render/src/decimal.rs`, ADR 9154), and the step is twice the
length the pattern's own shortest entry allows a zero-length dash (ADR 9152).
`render-cpu`'s route measures the path at the device's resolution, as its other dashing does, so a
dot along a magnified curve lands at its arc length (ADR 7893). The running example's stroke is
solid, so the function answers `None` and the path goes to each
stroker untouched.

```mermaid
flowchart TD
    OUT["the outline: Arc of Path, in ems"]
    GP["GlyphPainting::read: Tr to fill, stroke, clip<br/>glyph_painting.rs, clause 9.3.6"]
    FILL["fill_glyph: Command::Fill, the Arc shared, NonZero<br/>a tiling pattern: tile<br/>paint.rs"]
    STROKE["stroke_glyph: the outline in user space, Command::Stroke<br/>a tiling pattern: tile, ADR 0735<br/>paint.rs, clause 9.3.6"]
    CLIP["the text clip, applied at ET"]
    LIST["pdf-render's display list<br/>pdf-render/src/display_list.rs"]
    DASH["dash_end.rs: a zero-length dash at an open end<br/>clause 8.4.3.6, ADR 2570"]
    CPU["render-cpu: draw_fill, draw_stroke<br/>scan converter over tiny-skia"]
    RAS["render-raster: Encoder::fill, outline cache by Arc identity<br/>stroke::encode, dash"]
    GPU["render-gpu: encode_fill_command, encode_stroke<br/>vello"]

    OUT --> GP
    GP --> FILL --> LIST
    GP --> STROKE --> LIST
    GP --> CLIP
    LIST --> CPU
    LIST --> RAS
    LIST --> GPU
    DASH -.-> CPU
    DASH -.-> RAS
    DASH -.-> GPU
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content/text/glyph_painting.rs`,
`crates/pdf-model/src/content/text/paint.rs`, `crates/pdf-render/src/display_list.rs`,
`crates/pdf-render/src/dash_end.rs`, `crates/render-cpu/src/fill.rs`,
`crates/render-cpu/src/stroke.rs`, `crates/render-raster/src/scene/fills.rs`,
`crates/render-raster/src/scene/outlines.rs`, `crates/render-raster/src/stroke.rs`,
`crates/render-gpu/src/scene.rs`, `crates/render-raster/src/cache.rs`,
`crates/render-cpu/src/scan.rs`, `crates/pdf-model/src/content/text/end_object.rs`,
`crates/pdf-model/src/content/pattern.rs`, `crates/pdf-render/src/decimal.rs` and ADRs 0735, 2570, 7893,
9152 and 9154. Redraw it when the display list grows a
glyph item or a glyph atlas, when a backend gains or loses an outline cache, or when the
zero-length-dash rule moves out of `pdf-render`.

## What the walk leaves out

The walk follows two glyphs of one simple font. It does not follow: a Type 3 font, whose glyphs are
content streams run by the interpreter itself (`crates/pdf-model/src/content/text/type3.rs`,
§9.6.4) rather than outlines; the text a glyph reads back as, which is
[how text is selected and copied](how-text-is-selected-and-copied.md)'s first stage; vertical
writing, whose displacement and position vector come from §9.7.4.3's `/W2` and `/DW2`,
resolved by `crates/pdf-font/src/loading/advances.rs::vertical_metrics`, rather than from the
horizontal table stage 4 follows; a font that
cannot be loaded at all, whose codes still advance the pen; the repair of a damaged CFF program and
the subset writer that `crates/pdf-font/src/embed/reach.rs` serves, which belong to the archive
([how a document becomes PDF/A](how-a-document-becomes-pdfa.md)); and a glyph drawn for the
viewer's own interface text, which reaches the same cache through `cached_outline` without a code.
Each has a row in `doc/crate-map.md`, which is the next document to open.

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
   file, adds a program kind, changes the budget, the cache's shape or the order of the width
   sources reads the Maintenance notes above for the files it touched, redraws the diagram and
   rewrites the sentence beside it **in the present tense, as what is** (ADR 1023), not as what
   changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage of this walk is stamped in
   `doc/teaching/stamps.tsv`, and a change to any file a stage's Maintenance note names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-a-glyph-reaches-the-screen.md#Stage n'`.
3. **The running example's results were read off a build.** A round that changes stage 1, 2 or 4
   runs the two commands of [Run it](#run-it) over the example's file and corrects every figure
   above that moved.
4. **A new stage is a new section** with a diagram and a Maintenance note, in the order the walk
   takes it.
5. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
6. **A bug found while drawing a diagram is reported, not fixed in the same change**: the diagram
   says what the code does, and a bug is a gap between that and what the standard says.

## Run it

The running example is `doc/teaching/fixtures/av-in-times-roman.pdf`, the three objects above with
the catalog, the page tree and the cross-reference table a file needs. Draw it at scale 2, and read
its text back:

```sh
cargo run -p pdf-model --example render_at -- doc/teaching/fixtures/av-in-times-roman.pdf 1 2 av.png
cargo run -p pdf-model --example readback -- doc/teaching/fixtures/av-in-times-roman.pdf
```

The first prints `400x1520` and writes the drawing, the first `AV` filled and the second an
outline; the second prints the three lines [The running example](#the-running-example) quotes, ending
`--- 4 glyph(s) marked the page; 0 code(s) §9.10.2 could not name`. The examples are
`crates/pdf-model/examples/render_at.rs` and `crates/pdf-model/examples/readback.rs`.
