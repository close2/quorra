# 78 — XFA's dynamic half: page one of the `/NeedsRendering` documents, priced

Status: **in progress** — the merge's first slice is built (ADR 3917), page one's cost is measured
(section 6, ADRs 3918 and 4099), and the owner's `doc/questions/A1607` decided the build's shape: a crate
with no PDF types, `xfa-form` (ADR 4277), whose positioned layout is the first layout slice (section 4b,
ADR 4278). The owner's answer `doc/questions/A840` (2026-11-13) lifts XFA's dynamic half from
`CLAUDE.md`'s exclusions as the near-side construction *a page laid out by a producer's own XFA template* (ADR
2876, `doc/scope-ratifications.md`), and `A1122` (2026-11-28) starts it while §12.10.4 waits on Q1114 alone.
It is built in section 4's order, under section 5's first requirement.
ADR 2837 is the measurement's method.
Priority: the owner's, A840: "agree on 1 and 2".
Instrument: `crates/pdf-model/examples/xfa_dynamic_census.rs` (this tree's own reader: Table 29's
flag by `pdf_model::xfa::stated`, page 333's grammar by `Template::dynamic`, the resource dumped)
and `tools/xfa-census.py` (the layout grammar counted in each dump; its `--self-test` plants every
count and `tools/conformance/tests/xfa_census.rs` runs it). XFA 3.3 is `doc/XFA-3_3.pdf`, read as
`doc/md/XFA-3_3.md`; a page number below is its printed folio.

## 1. The population

Every `*.pdf` under the corpora this machine holds, on 2026-11-12: `doc/pdf.js` (976), `doc/corpora`
(503), `doc/veraPDF-corpus` (2 908), `~/scratch/gwg` (98) and the safedocs cache under
`~/scratch/corpus-cache` (65 968) — 70 453 paths. The tika-issue-tracker and openpreserve caches
are not restored on this machine and are not in it. A second population was fetched for this
measurement: the 55 documents `doc/pdf.js/test/pdfs/xfa_*.link` name (53 arrived; two Bugzilla
attachments did not), held under `~/scratch/agent/r2009/linked/`, never in the repository. They are
pdf.js's own XFA test set, chosen for being XFA, so they say what a dynamic form *contains* and
nothing about how common one is.

Run on 2026-11-12: 70 453 paths, 70 202 opened, 251 refused at the open. "Dynamic by grammar" is
page 333's test; "XFAF" is a resource with neither test.

| corpus | files | state an XFA resource | `/NeedsRendering` true | of those, dynamic by grammar too | dynamic by grammar, flag false | XFAF |
|---|---|---|---|---|---|---|
| safedocs (Common Crawl, `cc-main-2021-31`) | 65 968 | 37 | 3 | 1 | 4 | 30 |
| `doc/pdf.js` | 976 | 7 | 3 | 0 (one has a varying `occur` the reader stops before) | 0 | 4 |
| `doc/veraPDF-corpus` | 2 908 | 4 | 3 | 0 | 0 | 2 |
| `doc/corpora` | 503 | 1 | 1 | 0 | 0 | 0 |
| `~/scratch/gwg` | 98 | 0 | 0 | 0 | 0 | 0 |
| **held, all** | **70 453** | **49** | **10** | **1** | **4** | **36** |
| fetched, pdf.js's `xfa_*.link` | 53 | 53 | 53 | 22 | 0 | 0 |

The instrument found what was known: the four `/NeedsRendering` documents RFC 0011 section 4 named
with `mutool` are among the ten. Two of pdf.js's stop at the reader (`issue14130`, `xfa_issue14315`
state no `datasets` packet, which `Resource::read` requires), so their grammar is
`tools/xfa-census.py`'s count; `issue14130`'s `occur` runs from 0 to unbounded. One veraPDF
fixture states the flag with no resource at all. Re-run:

```sh
cargo build --release -p pdf-model --example xfa_dynamic_census
find <corpus> -name '*.pdf' | <target>/release/examples/xfa_dynamic_census --dump <dir> > census.tsv
python3 -I tools/xfa-census.py <dir> --census census.tsv
```

**What the count says.** Three of the 65 968 documents a web crawl sampled need their pages
generated (one in about 22 000), and three of the ten held are fixtures veraPDF built to fail a
PDF/A or PDF/UA rule rather than forms anyone filled. The world's share is small and the held
sample of real dynamic forms is four: two Canadian immigration forms (pdf.js's `imm1344e` and
`jhove`'s `MOZILLA-1671648-0`, 811 to 1 432 scripts each) and two of the crawl's (`0100888`, 11
`draw`s and no script; `4605385`, 94 scripts). The four crawl documents with a varying `occur`
and the flag false carry their pages as PDF already — a hybrid whose template says an instance
count may change — and show today what their producer wrote; they are the static half's, not this
measurement's.

## 2. What page one needs

XFA 3.3 does not lay a page out alone. The order is the processing model's: the template is merged
with the data into the Form DOM (chapter 4, pages 171–213, and chapter 9's dynamic merge from
page 333), the `initialize` events and the Form DOM's `ready` run (page 388), and only then does
the layout processor start, at "the first contentArea of the first pageSet which is a child of the
root subform" (page 288), filling it with the root subform's content in document order until a
break, an overflow or the end of the content. So:

- **The whole merge comes before page one.** How many instances a repeated subform has is decided
  by the data (page 333), and the instances page one shows are the first of a list the merge
  builds whole.
- **The scripts come before page one.** Of the 56 `/NeedsRendering` resources (the 53 fetched and
  pdf.js's three), 47 state an `initialize` or `ready` event and 38 set a container's `presence` from a
  script — what page one shows, and whether a hidden subform takes space on it, is decided there.
  DHL's shipment form (`xfa_dhl_shipment`) starts with a `CustomerConfig` subform its scripts hide.
- **The layout can stop after page one, except where page one depends on the end.** Page 308:
  "Because termination processing relies upon reprocessing, the layout processor must be able to
  lay out the last or only page twice" — a page area with `pagePosition` `only` or `last` is chosen
  for page one only once the processor knows nothing follows it (one fetched form states all four
  positions). And a script that reads
  `xfa.layout.pageCount()` (2 of the 53 fetched, and the `imm` forms' "page 1 of N") reads the
  whole layout.
- **Every mark is set from metrics.** A `draw`'s text, a field's caption and value, rich text
  (`exData`, chapter 27), borders, fills, lines, arcs and images; fonts named by typeface, which a
  shell PDF is to carry in `/AcroForm /DR` (page 21) and which may be absent; and barcodes — 14 of
  the 53 fetched forms state one (`pdf417` 24 times, `code3Of9` 7, `dataMatrix` 4), each a
  symbology `crates/xfa-barcode` encodes (ADRs 2877, 2900, 2901).

Read per document (the sample is the held dynamic documents and four fetched ones of each shape):

| document | why it is dynamic | page one's layout needs |
|---|---|---|
| pdf.js `issue14130` | `/NeedsRendering`; one subform `occur` 0 to unbounded | one page area, one content area; a `tb` root flowing a repeated subform bound to the data; one `draw` |
| pdf.js `xfa_issue14315` | `/NeedsRendering` only (no varying `occur`) | one page area; nine `draw`s in five subforms, two of them `tb` |
| pdf.js `xfa_filled_imm1344e` | `/NeedsRendering` only — "traditional static" | two page areas (`Page1` at most once, then `Overflow`); 25 flowed subforms, 19 `keep`s, 4 `breakBefore`s; 269 `draw`s, 63 rich-text values; 1 432 JavaScript scripts; six barcodes; two `pageCount` scripts |
| fetched `xfa_dhl_shipment` | both: 9 varying `occur`s | three page areas chosen by each top-level subform's `breakBefore`; page one is `CustomerConfig`'s, and its scripts decide what shows; 940 `draw`s, 781 scripts |
| fetched `xfa_bug1718740` | both: 12 `subformSet`s, 68 varying `occur`s | one page area of 254 × 152.4 mm; one `tb` subform holding everything; 59 `overflow`s, 77 `keep`s; 1 099 JavaScript and 271 FormCalc scripts, 44 changing an instance count |
| fetched `xfa_issue13679` | both: one `subformSet`, 57 varying `occur`s | 234 flowed subforms, 23 overflows, 67 `keep`s; 795 scripts, 27 changing an instance count |
| fetched `xfa_bug1716047` | `/NeedsRendering` only | two page areas; eight flowed subforms; 17 `draw`s, 14 scripts — the smallest real form in the sample |

**Page one is not a smaller job than the form.** Of the fetched `/NeedsRendering` resources, 31 of 53 have no
varying `occur` and no `subformSet` at all and are not XFAF only by Table 29's flag (XFA 3.3's
"traditional static", page 29); they need the same flowed layout, `draw`s and scripts as the rest.
What page one alone saves is pagination past the first content area — leaders and trailers on
later pages, `breakAfter`, `rest` page areas — and nothing of the merge, the scripts or the drawing.

## 3. What this tree already has

The static half (RFC 0011 section 5, ADR 2380) built the parts a layout reads, and the layout's
positioned half is section 4b's:

- `xfa_form` (re-exported by `pdf_model::xfa`, ADR 4277): the template's containers (`subform`, `subformSet`, `field`, `exclGroup`,
  `area`, `pageSet`, `pageArea`), `bind` (direct, `global`, `dataRef`, `none`), `occur`'s bounds and
  each container's `presence`, a field's default `value`, the `datasets` packet read and written,
  pictures and locales, `config`, calculations and validations; prototypes followed at load where
  they name an ID of the template (ADR 4407); and for the layout the `draw`s, the box model,
  `margin`, `font`, `para`, `caption`, `checkButton` and the `medium` (ADRs 4278, 4409-4411). No
  `border` or `fill` of a container is read: drawing them is section 4b's later slice.
- `xfa_form::merge`: the merge's first slice, section 4a (ADR 3917) — `FormDom::merge`,
  `xfa::merged(document)` and `FormDom::from_xdp(bytes)` (the `xfa_merge` fuzz target), under a node
  budget. Nothing on the launch path calls it.
- `pdf-script` and `pdf-formcalc`: both script languages run, but over the AcroForm object model
  (ADR 1989), at the reader's level and `off` by default; **no XFA SOM object model** —
  `xfa.resolveNode`, `presence`, `instanceManager`, `xfa.layout` — exists for a template script.
- `pdf_model::rich_text` lays out chapter 27's rich text for §12.7.4.3 (ADR 1623) and
  `variable_text` sets a field's text from metrics; both are what a `draw`'s text would reuse.
- The window says, for every `/NeedsRendering` document, that it is an XFA form and what is shown
  instead (ADR 1932), and shows the producer's own page for processors that decline.

## 4. The price

In rounds of this lane's size — one slice, its tests and its gates — read from section 2's needs and
section 3's holdings. Nothing here is measured but the corpus; the estimate is the reading's.

| piece | XFA 3.3 | where it would live | rounds |
|---|---|---|---|
| the template read whole: geometry, `para`, `font`, `margin`, `border`, `fill`, `caption`, `value`, `ui`, every `draw`'s content | chapter 2; the template reference | `xfa_form::template` (the box model, `font` and `draw`s read, ADR 4278) | 2 |
| the merge: instances made from data by `occur`, `subformSet` relations, `global` and `dataRef` in an instance list, the empty merge | chapter 4 (pages 171–213), chapter 9 (333–370) | a merge module beside `datasets` | 3 |
| a template script's object model: SOM resolution, `presence`, `instanceManager`, `rawValue`, `xfa.layout`; `initialize` and `ready` in order | chapters 3 and 10 (events, page 388) | `pdf-script`, `pdf-formcalc` | 3–4 |
| the layout processor: positioned and flowed (`tb`, `lr-tb`, `rl-tb`), growable containers, content-area filling and splitting, pagination by `relation`, `pagePosition` and `oddOrEven`, breaks, overflow leaders and trailers, `keep`, tables | chapter 8 (pages 274–332) | `xfa_form::layout`, a crate with no PDF types below `pdf-model` (A1607, ADR 4277) | 6–8 |
| text from metrics: `para`, a typeface found in `/AcroForm /DR` and then on the system, rich text, line breaking | chapter 8, chapter 27 | `rich_text` and `variable_text` reused | 2 |
| drawing: `draw`s (text, line, rectangle, arc, image), edges, corners and fills, each field's `ui` and caption; barcodes from `xfa-barcode`, a symbology not built refused by name | the template reference | `xfa_form::layout`'s tree, converted into `pdf-render`'s display list in our crates (A1607) | 3–4 |
| the generated pages in the document's page view, fillable, saved by §7.5.6 into the `datasets` packet, and said to be generated | §K.2; ADR 1932 | `pdf_model::view`, `viewer-core` | 2–3 |
| the instruments: a test per rule derived from XFA 3.3's text, the earlier-output reference, a fuzz target, the budgets, page one's launch cost | — | tests, `fuzz/` | 2 |

**About 23 to 28 rounds, and page one alone is about 21 to 26** — what it saves is the pagination
past the first content area, one or two rounds.

**Risks**, each a reason the estimate could grow:

- **Scripts.** The reader's level is `off` by default (`CLAUDE.md`, the JavaScript exclusion), and
  most sampled forms decide page one in `initialize`. At `off`, the page laid out is the template's
  and the data's alone and differs from the producer's intent; that has to be said on the page's
  window, the way ADR 1932 says the form is XFA.
- **No reference.** A generated page has no producer's bytes, so `raster_golden` and the oracle can
  hold it only against this program's earlier output (ADR 1014) and against tests derived from XFA
  3.3's rules; principle 5 refuses Acrobat's output as the target.
- **The launch path.** The merge and the `initialize` scripts run over the whole form before page
  one, and `only`/`last` page areas and `pageCount` scripts reach past it; *nothing eager* still
  binds, so the first implementation round measures page one's cost on the sample before anything
  else.
- **Barcodes.** The three a census of the fetched forms found are built in `crates/xfa-barcode`, where the
  drawing piece above finds them: Code 39 with its check character and extended set, Data Matrix ECC 200 and
  PDF417 with Compact PDF417 (ADRs 2877, 2900, 2901; A857 had the texts not held derived from open source).
  The drawing piece draws them (ADR 7741): the value serialised by `charEncoding` (page 611) and
  `dataPrep` (page 614), PDF417's column count chosen from the field's width (page 438), and the modules
  and a linear symbol's legend placed by the `barcode` reference. `pdf417macro`, QR Code and the other
  identifiers are refused by name.
- **Resource budgets.** A layout loop — an overflow leader that never fits, a `keep` chain longer
  than a content area — needs a budget, and the fuzzer a new target.

## 4a. The merge, slice by slice

**Built (ADR 3917)**, in `consumeData` mode, each rule with a test naming its XFA 3.3
page: instances by `occur` (`initial` in an empty merge, `min` then one per further match below `max`
with data; pages 337–346), a subform to a data group and a field to a data value (181, 198), same-named
siblings paired in order and a bound node not bound again (185, 200), the direct, the ancestor and then
the sibling match (181–188, ADR 7285; the scopes are the groups the form node's ancestors bind, one
bound by `dataRef` included, as page 183 defines a scope match through what an ancestor is bound to), transparent containers (193–194), `bind`'s `once`, `none`, `global` and `dataRef`
(`$data.`, `$record.`, `$.`, a bare name, `[n]`, `[*]`; 176, 199–200, 349), an exclusion group's short and
long formats (196–197), `subformSet`'s three relations (349–353), `xfa:dataNode` (150), and instances made
past the minimum for their contents' indirect matches, page 346's greedy matching (ADR 7261). The defaults of
`occur` are a reading (ADR 3917). No script runs (ADR 3919). Data holding values and no record is data, its values
global (176), the root bound to nothing; and each node's `presence` is its own restricted by every container it is
inside, an inactive node's `initialize` not counted among the scripts withheld (68; ADR 9504).

**The second round**, what the first declines out loud or leaves out:
- **built (ADR 7437)**: data nodes created by the merge, a `dataRef` naming an absent node with its
  ancestors and `[*]`'s next instance (page 199), and attributes matched as data values (step 3, page 202);
- **built (ADR 7501)**: the config's `record` and `range` (pages 530–532), each record merged in turn
  into a Form DOM of its own (page 243) with `$record` and its neighbours, and a global's index
  matched to the record's (page 247). The layout lays out the first; laying out the others on new
  pages (page 531) belongs to section 4b, and `forwardOnly`'s window (page 903) stays declined.

**The third round**:
- **built (ADRs 7533, 7534)**: re-normalisation (step 4, pages 203–210) under the config's
  `adjustData` (page 891), and the `datasets` writer binding through the merge and writing its Data
  DOM — made nodes appended, moved elements cut and appended (page 205);
- **built (ADRs 7541, 7542)**: the readers redaction and the hybrid save use answer what the merge
  bound (pages 181–202), a field bound to an attribute is written into it (page 202), and an empty
  merge's Data DOM carries the template's default values (pages 172, 182 and 213);
- **built (ADR 9503)**: `matchTemplate` mode (page 172) — direct matches alone (175), a node made with default
  content where none matches (185), a field or exclusion group binding data again under another parent subform
  (200), no re-normalisation (203). Declined by name where the sentences part: a subform whose direct match another
  node binds, and an instance past the minimum whose reference names data another container binds (349 against
  Example 4.63);
- the data description (chapter 5), and relational data reached through it (pages 199 and 988);
- the instance manager `_name` and its `occur` copy (page 354), which the script object model reads;
- **built (ADR 7549)**: bind to properties (step 5, pages 210–213) — `setProperty` copies a data value
  named by a qualified `ref` into its object's own property, `bindItems` makes a field's items; the
  layout applies a copied `value`, `font.typeface` and `font.size` and the bound items' labels and
  names the rest. A relative `setProperty` `ref` (a Form DOM SOM resolver) and `..` in `valueRef` are
  declined by name.

**Built (ADRs 9613–9618)**, reviews 3169's and 3173's findings on the merge: every lookup over data nodes linear, the
merge's steps, its values' text and inheritance's bytes bounded and said; a data group named as an exclusion group its
long format, read and written (page 197); a value read through its `bind` picture or its `transform`'s (pages 176 and
527); a page background's field bound by `dataRef` or `global` alone, after the foreground (page 271).

**Built (ADRs 9649–9652)**: a form's SOM searches held to one bound, `\.` read as part of a name (pages 97 and 105), step
3's attributes matched before page background (202, 271), and bound items, several choices and every saved choice taken
through the bind picture (176, 198, 212).

## 4b. The layout, slice by slice

**The shape (A1607, ADR 4277).** `xfa-form` takes the packets' XML and gives back a layout tree of
pages and placed nodes, each with its nominal extent, its content region and its text runs; text is
measured by the host through `layout::TextMetrics`; the tree's conversion into the display list is
our crates'; scripts change data through an interface that relayouts; the API is unstable until an ADR
says the layout covers chapter 8.

**Built (ADR 4278)**, the positioned half, each rule with a test naming its page: page 288's start
(the first content area of the first page area of the root subform's page set, the background
first); offsets from the parent's nominal content region (266, 662); the nine anchors (267, 728);
margins (50, 776), none for an `area` (264); fixed and growable sizes between their bounds, a maximum
of zero no limit and a maximum below the minimum swapped with a warning (275–277); growth away from
the anchor (277); an area grown to its members (264); text lines by newline, as wide as the longest
and as tall as their line heights (52, 278); a figure's minimum (276); `presence` (731–732); a
content area's absent size from its minimum (265); a subform set's members in its parent (851).

**Built (ADRs 4293, 4294)**, the conversion and its launch cost: `pdf_model::xfa::form_fonts` is the
host's `TextMetrics`, each typeface the `/DR` font Table 120 names it by, a typeface `/DR` lacks set in a
stand-in and named (page 58); `pdf_model::xfa::generated` converts the tree into the display list — the
page the `pageArea`'s `medium` (pages 780–781), each text run its glyphs in its font's colour (page 734),
`invisible` objects placed and not drawn — and `page_one` reads, merges, lays out and converts. Nothing on
the launch path calls it; ADR 4294 says what switches it on and prices page one: the conversion is about
0.12 µs a glyph, the layout's first run is its faces' loads, and the read and merge are still what does
not fit.

**Built (ADR 7581)**, `para` and text: page 56's line breaking at white space (UAX #14's LB18 only,
a broken line holding a character of another class declined by name) at a fixed width, a `maxW`, a
caption's `reserve` and a `multiLine` field's width (pages 58, 278, 644, 866), a word wider than the
line broken between characters; `hAlign` by units with `justify` and `justifyAll` (pages 59–60),
`textIndent` (58), `lineHeight` and the space between paragraphs (61). A plain-text tab advances
to the next of the `para`'s `tabStops` and `tabDefault`'s stops (pages 61–64; ADR 7926, laid out as
rich text's tabs, ADR 7869), and lines break at every UAX #14 opportunity (ADR 7925). `radix` is
declined by name.

**Built (ADR 7605)**, flowed layout within one content area: `tb` stacks members at the left edge and
`lr-tb` tiles them into lines as tall as their tallest, wrapping where the next will not fit the width
— a fixed `w` or a `maxW`; an unbounded width is one line — with `rl-tb` its mirror (pages 280–282);
members' own offsets and anchors ignored (280); a grown member moving the next (284–285); a member of a
`tb` parent aligned by its own `hAlign` (282–284, 845); an exclusion group taking its parent's flow
unless it states a `layout` (268, 280). A member aligned against a tiled flow
(283–284 show it only in figures), a rotated member (286), and content past a bounded height (280) are
declined by name.

**Built (ADR 7613)**, pagination: a flowing root subform laid out once as a galley and cut into its
first page set's content areas — the next of the page, then a new page (294) — text split below a
line, a widget, image, figure, barcode or rotated text never, no split in a margin, a container where
all its members agree (290–294), an unsplittable object moved whole and one taller than any content
area overriding the boundary (295); `orderedOccurrence` by `occur`, minimums and exhaustion (296–302);
`simplexPaginated` and `duplexPaginated` by `pagePosition`, `oddOrEven` and `blankOrNotBlank`, with
termination's `last` and `only` (302–308); `breakBefore`, `breakAfter` and `break` to a content area,
a page area, an odd or an even page, by `#` target and `startNew`, a filler page between, the start
from the first break (269–270, 296, 305, 360–362); `keep`'s `intact`, `next` and `previous` (291–292,
311–314). A break in a tiled or positioned container is taken at the member's top or the bottom of
its line, a tiled member that breaks beginning a new line (ADR 8934); one whose cut another member of
such a container spans, one in a table's row and a scripted break are declined by name. A target is
named by `#` and an XML ID or by a SOM expression evaluated from the object being laid down (pages
360–361, ADRs 8253 and 8261); a target naming nothing of its type, or text that is no SOM expression,
is warned of and the next content area or page taken (pages 361 and 366, ADR 9070); a construction of
chapter 3 the resolver does not follow (`..`, `[*]`, predicates, another DOM) is declined by name.

**Built (ADR 7637)**, leaders, trailers and nested page sets: the layout's own instances of the
subforms a `#` target names, a `proto`'s among them (pages 322 and 339); a break's leader before the
break and trailer after it (314–316); bookends as a subform's first and last content (317–318);
overflow leaders and trailers at each cut, the trailer's space reserved first (318–320), lists spent
to each `occur` maximum per asserting subform, inherited and stopped by an empty assertion (320–325);
an ordered page set nested in an ordered one by its occurrences, a qualified one entered by a break
that terminates the set left (309–311). A leader or trailer named by a SOM expression is resolved
as a break target is (page 322, ADR 8254), and an overflow's target taken (pages 366 and 791, ADR
8230). A subform set's own `bookend` and `overflow` are carried out (314, 791; ADR 9546). A subform set
as leader and a qualified set in an ordered one are declined by name; a missing
leader, one that is no subform, and one named by text that is no SOM expression are warned (323, ADR
9070).

**Built (ADR 7669)**, tables, orphans and widows: a `table`'s rows aligned into columns of
`columnWidths` or the widest cell, a row as tall as its tallest cell, `colSpan` with `-1`, `rl-row`,
a non-row member unadjusted, nested tables (pages 327–332); a row kept in one content area unless
it says otherwise, and a row as a table's overflow leader or trailer laid in its columns (291, 332);
a paragraph's `orphans` and `widows` at a cut (67, 291, 801, 803); adhesion through a subform set,
which has no node of its own (357). A row outside a table is declined by name; a column only
spanning cells reach (331) is warned of.

**Built (ADR 7685)**, borders, fills and figures: a container's or a `draw`'s `border` — its edges
clockwise from the top left, fewer than four reusing the last, none at all filled and not stroked
(page 38), each edge's thickness, stroke, colour, presence and `hand` (pages 629, 687–689), each
corner's join, radius trimming the edges, inversion and presence (pages 663–665), its own margin
(page 38) and `break="open"` left open where pagination cut the object (page 629, `Node::cut`); a
`fill`'s `solid`, `linear`, `radial`, `pattern` and `stipple` as the display list's colour, axial and
radial shadings and clipped strokes (pages 734–735, 770–771, 806–807, 820, 839); a `draw`'s `line`,
`rectangle` and `arc` (pages 37, 604–605, 768–769, 824). Dash lengths, the 3-D strokes' shades, a
pattern's interval, a stipple's arrangement, a radial's extent and a circular arc's defective radius
sentence are documented choices (ADR 7685). Captions' `placement` and `reserve` were already placed by
the layout (pages 643–644; ADR 7581 wraps their text).

**Built (ADRs 7717, 7718)**, widgets, an inline caption and images: a field's widget fills its usable
region, its own `margin` insetting the value and adding to the natural size with page 54's default for
a text widget in a border, its own `border` drawn about that region under the value (pages 38 and
53–54); a check box its `size` square by `shape`, its `mark` drawn where the value is the on value
(pages 650–651, 759); a choice list displayed open drawn closed and said to be (page 653); an `inline`
caption of one line before the content's first line, on its baseline (pages 643–644); a `draw`'s
`image` and an `imageEdit` field's value decoded — JPEG in the confined worker, PNG under a budget,
each picture once and a page's together under one bound (ADR 9619) —
and placed by `aspect` (pages 750–751), an unsized image 0 as page 54 allows; a BMP by this tree's
own decoder (`BITMAPINFOHEADER`, uncompressed, 1 to 24 bits a pixel, page 1234's [BMP]; ADR 8637),
a stated pixel offset of 0 read as a packed bitmap and recorded as a repair (ADR 8638); a TIFF's
first image in strips, uncompressed, LZW, Deflate or PackBits (ADR 8813), turned by its `Orientation`; a GIF as the picture its
stream shows before any wait (ADR 8814). An external
`href` is never fetched, and it, a `package` encoding, a CMYK JPEG and every other kind are refused
by name.
Where a check box lies, its outline and marks, and an image's corner and `actual` resolution are
documented choices (ADRs 7717, 7718).

**Built (ADRs 7741, 7742)**, barcodes, a `draw`'s `ui`, a multi-line inline caption and a password: a
`barcode` field's value serialised by `charEncoding` — UTF-8, UTF-16, UCS-2 and ISO-8859-1, the rest
refused by name — and `dataPrep` (pages 424, 611–614), encoded by `xfa-barcode` and placed in its
widget as rectangles: Code 39's narrow bar from `moduleWidth`, `dataLength` or the widget's width
within page 440's limits, its bars from `moduleHeight` or the widget's height, its legend by
`textLocation` (pages 430–436, 615–616, 622); Data Matrix's square modules and PDF417's matrix by
`dataRowCount`, `dataColumnCount`, `rowColumnRatio`, `truncate` and the widget's width (pages 437–443).
A `draw`'s `ui` frames its value in a text widget or draws it as a barcode, any other widget declined
by name (page 877); an `inline` caption of several lines ends on the content's first line (page 643);
a password shows its `passwordChar` for each character (page 805). A symbol's corner and colour,
UTF-16's byte order, `none`'s encoding, a two-dimensional symbol's legend and PDF417's row height are
documented choices (ADR 7741).

**Built (ADRs 7781, 7782)**, a `signature` widget and the switch's decision: a signature is its frame —
its own `border` and `margin`, page 54's text-widget default among them — with no content (page 1517
leaves it to the implementation; page 567 says the field holds no user data), and named in
`Layout::signatures`; in a document whose `/Sig` field holds a `/V`, the signed state it displays (pages
496 and 567) is declined by name. `pdf_model::xfa::generated::switch::shown` is ADR 4294's decision as a
pure function, not wired: the generated page where nothing is declined, undrawn, unset or unpainted,
the producer's page and what held it back otherwise.

**Built (ADRs 7797, 7798)**, rich text: XFA 3.3 chapter 27's reader moved into `xfa_form::rich_text`
and shared with `pdf_model::rich_text` by re-export; a `draw`'s and a field's default `exData` of
`text/html` (pages 45, 182, 217–220, 708) laid out as runs each in its markup's typeface, size, weight,
posture and colour, paragraphs by their alignment, margins, indent, line height and page 61's spacing,
lines broken by ADR 7581's algorithm measuring each run in its own font. Each run's underline and line
through (page 1208) drawn by the host in its colour (ADR 7845); an embedded object named by a
same-document `#ID` URI replaced by that field's displayed value (pages 221, 228 and 1222; ADR 7845).
Tabs (ADR 7869), a raised run (ADR 8133), justified lines and lists (ADR 8278) are set, and set right
to left where the object's locale flows so, each line reordered by UAX #9 (ADR 8293), a line holding
a tab excepted and declined by name; spaced,
scaled or stretched glyphs, kerning, body margins above or below, an embedded object named any other
way, malformed markup and rich text from a field's data are declined by name.

**Built (ADRs 8349, 8350, 8351)**, the census's two largest layout declines and joining across
runs: a `draw`'s `defaultUi` over rich text presents it through a `textEdit` (pages 220, 490–491
and 865), and over a geometric figure draws it as itself, a choice; a no-break space a face has no
code for is set with its space (ISO 32000-2 Table D.2's note 6, UAX #14's `GL`), and the stand-in
for one of the twelve Latin standard faces is encoded by `WinAnsiEncoding` with the standard Latin
set's twelve other glyphs at codes 1 to 12, a choice; a cursive word whose letters a style change
puts in two runs joins across the boundary, across faces too, with no lam-alef ligature across
runs, choices both. Still unset by name: a character outside the standard Latin set in such a
stand-in, one a `/DR` subset has no glyph for, one a machine stand-in has no code for.

**Built (ADRs 8373, 8374, 8375)**, the census's instrument and its next two declines: the census
finds the sandbox worker before it reads a document, so a JPEG is decoded as the viewer decodes it;
a character a face has no code for — a `/DR` subset's or a stand-in's — is lent by the typeface's
stand-in, loaded with `/Differences` naming its glyph (page 58, a choice per character) and the
`/DR` font named `Supplemented`; rich text's `letter-spacing` and `xfa-font-horizontal-scale`
(pages 1202 and 1204) travel on `template::Font` and are measured and drawn by the host. Found by
the look: a break to an unused content area earlier on the page is taken there (pages 270 and
360), and an `lr-tb` line fits within a rounding. Still declined by name: a vertical scale, a
stretch, spacing as a percentage of a space; unread: the template `font`'s own `letterSpacing`,
`fontHorizontalScale` and `fontVerticalScale` (page 741), which census documents state.

**Built (ADRs 8405, 8406)**, the template `font`'s own properties and an open choice list: every
property page 741 lists is read; `letterSpacing` (a relative measurement, `%` of a space resolved by
the host), `fontHorizontalScale`, `fontVerticalScale` and `baselineShift` are measured and drawn by
the host, plain or rich, the markup's root inheriting them, which lifts chapter 27's declines of a
vertical scale and a `%` spacing. A choice
list `open="always"` or `multiSelect` shows its display items one row each and highlights the rows
its value selects (pages 483 and 653), the merge filling a multiple selection's value as page 198
states. `kerningMode="pair"` and `kerning-mode:pair` kern by the face's own pairs, in each run's
direction, the same in measure and draw (ADR 8445); a face this program chose for a typeface the
document does not supply kerns by the pairs published with the standard face whose widths set it,
and so does one beside widths the document states where those are the published ones for every
glyph a pair names; one whose stated widths depart from them is declined by that reason (ADRs
8550, 8597). A character neither a typeface's face nor its
stand-in draws is lent by the faces carried for the fourteen, in a stated order, and said (ADR
8446), and where none of those draws it by the best installed face this program may write, asked on
first need and at most 32 characters a form (ADR 8477). A caption's image or figure is drawn in its
region (ADR 8197). A prototype reference the reading does not follow declines the page by its text (ADR 8447). A
`use` written as a SOM expression and a `usehref` of `#som(...)` or `.#som(...)` are resolved by
chapter 3's grammar over the template as written (ADR 8461); where that names nothing, again with
every `proto` passed through, a reading where the standard is silent (ADR 8693, A2533), and a
reference naming no element of the template holds nothing back (ADR 8462). A paragraph enabling
auto-hyphenation is declined by name where it wraps (ADR 8463): page 65 leaves its points to a
language's accepted boundaries, which the standard states for none (ADR 8518). What an
`xfa-tab-count` span contains is discarded, as page 1206 permits (ADR 8517), and a tab with nothing
after it starts no line, whatever its stop (ADR 8520). An `exData` holding no element is read as its
character data, a CDATA section's markup included (page 708, ADR 8521). `xfa_issue13597`'s heading
overlaps are its absent faces' widths (ADR 8519).
A comb places one character to a cell between tines drawn with its widget border's bottom edge (page 657, ADR 8749),
and a signature widget is held back only by a signed signature that ISO 32000-2 §12.7.5.5 leaves visible (ADR 8750).
Still declined by name: a stretch, an open list whose value is rich text, auto-hyphenation, a comb's rich or
right-to-left value, a visible signed signature's appearance.

**Built (ADRs 9543–9548)**, the pour's progress and a value's default display: every page laid down
takes content or is asked for by a count that ends, and is charged when it is laid down (pages 295 and
298); a cut found by its height, its looks bounded; a duplex form's last back surface (306); a rich
`draw` that states it may split doing so (292); an `unordered` set in data order (349); a button of a
group bound in the short format taking its state from the group (196); a value with no picture by its
locale's default (165), a null clause for a field with no value (1184); text broken in linear work;
no first-line indent for a list item (1214). A subform set's break is declined by name.

**Built (ADRs 9575–9580)**, the markup reader `pdf-model`'s fields and notes share, and two
readings of the template: inherited lists shared and bounded; the innermost value applying, and
standing in the `para`'s or `font`'s place, a zero included (1214, 45); item tags, end tags and
prefixes; a rich paragraph's `orphans`, `widows` and `page-break-inside` (1193–1198); a font's
underline, line through and overline (742–744), across a spread line's blank regions; the views
the configuration's `relevant` lists (69, 170). Declined by name: `page-break-before` and
`page-break-after`, which need a break inside one object's text.

**The next slices, in order** — section 5's census ranks what holds pages back, most documents first;
images, layout targets and tab stops hold back none (an external `href`, never fetched, is the only
image row):
1. **Wiring the switch**: the read and merge beside the device's bring-up, sharing the open's
   document, the `xfa_filled_imm1344e` band retaken (ADR 4294; ADR 4120's plan).
2. **Scripts through data** (A1607): the SOM interface that changes data and relayouts, where
   `pdf_model::xfa::calculate` and `validate` decide their crate.

## 5. The order, and the first requirement

The owner accepted the construction (`doc/questions/A840`, items 1 and 2) and it is built in section 4's
order once the ISO 32000-2 ledger rows are in their final states: **the merge and page one's launch cost
first**, so that the first round can still say page one costs too much before the layout is written.

**The first requirement, before any layout is written** (A840 item 2, Q840's recommendation 2): at the
reader's script level `off`, which is the default, page one is laid out from the template and the data
alone — no `initialize`, `ready` or `calculate` script runs, so a `presence` a script would set stays the
template's — and the window says, the way ADR 1932 says the form is XFA, that the form's scripts did not
run and the page may differ from what its producer intended. A dynamic form's layout is never held back
until the reader raises the level. At a level that runs scripts, they run in page 388's order before the
layout processor starts.
Where a script the level withholds would set a presence before page one is shown — an `initialize` or
`docReady` script assigning one, itself or through a function of a named script object it calls, the
object named in the call, through a name bound to it or by `resolveNode` with a literal (ADRs 8894 and
8935) — the layout still runs, and the window shows the page its producer wrote
and names each such script (`doc/questions/A2569`, ADR 8854).

Until the build lands the tree does what A639 says: a `/NeedsRendering` document shows the page its
producer wrote for processors that decline, every window says why, and §K.1's permission is taken out loud.

**The census that ranks the slices** (ADR 7782): for every `/NeedsRendering` document a corpus holds,
what `page_one` reports and what `switch::shown` decides — each construction declined by name, each font
undrawn, each character unset, each typeface stood in for, each image or barcode unpainted — and, last,
each construction that holds a page back, by the documents it holds back and the times it is said:

```sh
cargo build --release -p pdf-model --example xfa_page_one_census
find -L doc/pdf.js doc/veraPDF-corpus doc/corpora -name '*.pdf' \
    | <target>/release/examples/xfa_page_one_census
find ~/scratch/agent/r2009/linked -name '*.pdf' | <target>/release/examples/xfa_page_one_census
```

The second population is section 1's fetched one, pdf.js's XFA test set, never committed. A page
`generated` with no commands is a page the layout placed nothing on and declined nothing in; the line
says how many commands each generated page holds so that such a page is read before it is trusted.

## 6. Page one's cost, measured

`crates/pdf-model/examples/xfa_merge_cost.rs` was run on 2026-11-28 over the 64 documents of section 1 that
have the flag set: the 53 fetched and the 11 held. 62 state a resource the merge reads, and two state the flag
with no `/XFA`. The machine was shared with three other lanes, and each row is the second of two runs.
*Today's page one* is the document opened and page one interpreted into a display list. This is the
producer's own page, and rasterising it is left out of both columns. *The merge* is
`xfa::merged`: the packets decoded and parsed, the template read, and the data merged. *Alone* is
`FormDom::merge` over what `Resource::read` read. Memory is the peak resident set (`VmHWM`, whole RSS) above
the open's, each stage in a process of its own. These timings are **warm**: the file was read before any clock
started. The launch gate's own units, cold and beside the bring-up, are the second table below (ADR 4099).

| document | open + page one today, ms | merge, ms | of it the merge alone, ms | Form DOM nodes (bound) | page one MiB | merge MiB |
|---|---|---|---|---|---|---|
| `xfa_dhl_shipment` | 1.06 | 53.07 | 0.54 | 663 (336) | 3.02 | 26.29 |
| `MOZILLA-1671648-0` | 2.49 | 44.87 | 0.45 | 461 (386) | 3.06 | 16.39 |
| `xfa_filled_imm1344e` | 1.03 | 31.31 | 0.45 | 499 (372) | 2.80 | 18.45 |
| `xfa_issue13679` | 1.19 | 29.57 | 0.89 | 1 024 (654) | 2.96 | 16.25 |
| `xfa_bug1718740` | 1.30 | 20.37 | 0.74 | 632 (572) | 2.70 | 11.00 |
| `4605385` | 1.00 | 5.01 | 0.06 | 68 (54) | 3.07 | 2.86 |
| `xfa_bug1716047` (empty merge) | 1.11 | 2.23 | 0.01 | 44 (0) | 2.91 | 1.24 |
| `0100888` (empty merge) | 1.02 | 1.29 | 0.01 | 53 (0) | 2.84 | 0.91 |
| `issue14130` (no `datasets`) | 1.12 | 0.09 | — | 4 (0) | 2.96 | 0.29 |
| **all 62: median / max** | **1.17 / 2.62** | **6.97 / 53.07** | **0.10 / 6.17** | | **2.90 / 3.39** | **4.16 / 26.29** |

**In the launch gate's units, cold, beside the bring-up** (ADR 4099). The gate's own children, with a probe thread
that reads, opens and merges beside the document thread, interleaved with children without it, two sittings of
nine on 2026-11-30. Memory is `peak_anon_mib`, the anonymous high-water less the device's own, 18 children an
arm. Time is a cold child's timeline, with `dd oflag=nocache` before each; the read's end is less the device's.
The machine's `bring_up_ms` band is 43.9 .. 65.3 ms.

| document | `peak_anon_mib` without / with, MiB | band with it, by the file's rule | cold read, fastest ms | ends after the device |
|---|---|---|---|---|
| `xfa_dhl_shipment` | 1.96 .. 3.05 / 28.75 .. 30.40 | 25.5 .. 33.5 | 68.9 | 16 of 18, median +11 to +14 ms |
| `xfa_filled_imm1344e` | 1.74 .. 2.98 / 18.30 .. 23.33 | 16.0 .. 26.0 | 49.2 | 3 of 18 |
| `xfa_issue13679` | 1.50 .. 3.25 / 17.42 .. 19.39 | 15.5 .. 21.5 | 47.7 | 2 of 18 |
| `xfa_bug1718740` | 1.71 .. 3.15 / 12.93 .. 16.43 | 11.5 .. 18.5 | 37.6 | 0 of 18 |

**After the read's cuts** (ADR 4107): the template's tree dropped before the `datasets` packet is parsed, no
text copied for a packet nobody splices, each name held once, no spare capacity in an element. The example's
unit, `--only merge`, nine processes each, interleaved with `9a6edb2bb`'s build; the read, open and merge with
the file's pages dropped first, on the example's clock and not the gate child's timeline:

| document | read's anonymous high-water, median MiB, before / after | instructions, millions | read + open + merge cold, median ms, before / after |
|---|---|---|---|
| `xfa_dhl_shipment` | 27.08 / 18.12 | 314.0 / 262.4 | 74.4 / 57.3 |
| `xfa_filled_imm1344e` | 20.36 / 11.72 | 179.6 / 146.7 | 68.2 / 57.8 |
| `xfa_issue13679` | 16.66 / 13.14 | 171.5 / 140.7 | 85.7 / 90.4 |
| `xfa_bug1718740` | 13.39 / 10.00 | 107.8 / 88.0 | 70.0 / 48.8 |

The clock column is the loaded machine's (loads of 20 to 60) and moves by more than the cuts on issue13679; the
instruction column is the one to read. The tokenizer, 43 % of dhl's read here, is the module's own since ADR
4211, which takes the four reads a further 23 to 29 % of their instructions (dhl 262.4 → 197.4) and leaves the
Flate decode, the shared filter's and now 32 % of dhl's read.

**After the cuts, on the gate's own children** (ADR 4119): the gate's `PDFVIEWER_LAUNCH_XFA_READ`, which reads,
opens and merges on a thread beside the open, holding the file as the gate's open does. Two sittings of nine on
2026-11-30, both arms interleaved, at loads of 23 to 44, under which the bring-up read 60 to 250 ms. Each read
is set against its own child's device:

| document | `peak_anon_mib` without / with, MiB | read span, fastest / median ms | device up, fastest / median ms | read ends after page one's join |
|---|---|---|---|---|
| `xfa_dhl_shipment` | 1.89 .. 3.15 / 15.68 .. 19.57 | 63.3 / 95.3 | 68.7 / 98.5 | 10 of 18 |
| `xfa_filled_imm1344e` | 1.51 .. 2.80 / 7.64 .. 10.45 | 42.4 / 64.3 | 72.3 / 100.1 | 0 of 18 |
| `xfa_issue13679` | 1.49 .. 3.00 / 10.47 .. 14.09 | 40.2 / 52.4 | 63.3 / 85.3 | 0 of 18 |
| `xfa_bug1718740` | 1.33 .. 2.88 / 6.45 .. 9.36 | 27.9 / 36.7 | 64.5 / 87.4 | 0 of 18 |

**Verdict.** The merge itself fits page one. Its median is 0.1 ms, a tenth of interpreting the producer's page
it would replace, and its worst is 6 ms. Reading the resource does not fit. Page one cannot avoid it, because
section 2's processing model needs the whole template and the whole data before the first content area. It
multiplied page one's allocation by six to eleven, 12 to 27 MiB of anonymous memory against page one's 2 to 3,
and on the gate's own children after ADR 4107's cuts by four to nine, 6 to 16 MiB. On `xfa_dhl_shipment` it is
as long as the device's bring-up and ends after page one's join in about half the cold children, by 27 ms at
their median, so a generated page one there waits for the read before the layout starts. On the other three
forms it ends 33 to 52 ms before the device. The layout and the scripts, which section 2 says page one
also needs, are not priced. Cold is not the cause: that
file's read from disk is 2.6 to 6.0 ms cold against 0.9 to 2.5 warm, and the rest is decoding and parsing the
packets and reading the template. The plan ADR 3918 drew is therefore not one to wire as it stands.
`xfa_filled_imm1344e` is a launch row, its memory band restated from the gate's own figure without the read
(ADR 4121), because nothing reads its XFA. The gate prints the read's span on ADR 1544's timeline whenever
`PDFVIEWER_LAUNCH_XFA_READ` forces it, and judges nothing then. The read stays off the launch path until a page
one reads what it returns (ADR 4120). The round that builds the layout wires it beside the bring-up, sharing the
open's document, and re-takes the band with it (6.5 .. 12.0 by today's figures). No row was added for the
other three: they are Bugzilla attachments pdf.js only links, with no licence stated, and are never
committed. The launch path defers everything else the resource holds: `config`, `localeSet`, the pictures,
the validations and calculations, and the `datasets` writer. It also defers every page past the first
content area. A document without the flag reads no packet, as today. Nothing is wired onto the launch path.
