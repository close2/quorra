# How a page lands on the screen

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who wants
to follow one instruction of a PDF page from the bytes of the file to a pixel in a window, and to
know which crate, which module and which decision stands at each step.
`doc/crate-map.md` says what each crate is responsible for; this says what happens **in order**.

**This document is checked and it is also allowed to be wrong, and those two facts are the
reason for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains. It cannot hold a
*sentence* true: when a round moves a stage, the sentence about the stage is the round's to redraw.
Each diagram below ends with a **Maintenance note** that says which files and records it depends on,
so the round that changes one knows which diagram it has made stale. The rules for that are in
[Keeping this document true](#keeping-this-document-true).

## The running example

One fragment of a content stream, four operators (ISO 32000-2 §8.5.2.1's `re`, §8.5.3.1's `f`,
§8.6's `rg`, §8.4.2's `q` and `Q`):

```text
q
0.2 0.4 0.8 rg
72 600 200 100 re
f
Q
```

Read aloud: *save the graphics state; make the fill colour a blue; add a rectangle whose lower-left
corner is 72 points across and 600 up and which is 200 wide and 100 high; fill what the path
encloses; restore the state.* Everything below follows the `re` and the `f` from the file's bytes to
the pixels they colour, and says where a text operator (`Tj`), an image (`Do`) and a transparency
group would leave the path.

The standard's own sentence about what such a stream is, §7.8.2:

> A content stream is a PDF stream object whose data consists of a sequence of instructions
> describing the graphical elements to be painted on a page.

and about the order it is read in:

> the objects in the content stream shall be interpreted and acted upon sequentially.

That second sentence is the reason the interpreter in stage 3 is a loop over a bytecode and not a
tree walk.

## The whole walk

Seven stages. The first four are *meaning* — what the file says; they are the same whichever
rasteriser draws, and they are pure functions of the bytes and the view. The last three are
*drawing*, and there are three implementations of the middle one.

```mermaid
flowchart TD
    FILE["the file's bytes<br/>stage 1: crates/pdf-syntax<br/>ISO 32000-2 clause 7.2 to 7.6"]
    PAGE["a Page: inherited attributes, /Contents<br/>stage 2: crates/pdf-model/src/page.rs<br/>clause 7.7.3"]
    LIST["a DisplayList of Commands<br/>stage 3: crates/pdf-model/src/content<br/>clauses 8, 9, 11 (interpretation)"]
    VOCAB["the list's vocabulary and the shared decisions<br/>stage 4: crates/pdf-render<br/>clause 10.7, 11.3"]
    CPU["render-cpu: the oracle<br/>crates/render-cpu<br/>ADR 1201, ADR 1082"]
    RAS["render-raster over raster/: the window's lane<br/>crates/render-raster, raster/crates/raster-gpu<br/>ADR 0697"]
    GPU["render-gpu: the comparison backend<br/>crates/render-gpu"]
    COMP["compositing: groups, blend modes, soft masks<br/>stage 6: clause 11.3, 11.4<br/>ADR 0026, ADR 0047"]
    WIN["a window presents the frame<br/>stage 7: crates/viewer-core, crates/viewer-seat, crates/viewer-host, crates/viewer-ui, crates/viewer-device<br/>ADR 0391, ADR 0116"]

    FILE -->|objects| PAGE
    PAGE -->|"its /Contents parts, read a window at a time, + the page's transform"| LIST
    LIST --> VOCAB
    VOCAB -->|"one list"| CPU
    VOCAB -->|"the same list"| RAS
    VOCAB -->|"the same list"| GPU
    CPU --> COMP
    RAS --> COMP
    GPU --> COMP
    COMP -->|"pixels, or a texture"| WIN
```

**Maintenance note.** Depends on: `crates/pdf-syntax/src/lib.rs`, `crates/pdf-model/src/page.rs`,
`crates/pdf-model/src/content.rs`, `crates/pdf-render/src/lib.rs`, `crates/render-cpu/src/lib.rs`,
`crates/render-raster/src/lib.rs`, `crates/render-gpu/src/lib.rs`, `crates/viewer-core/src/lib.rs`
and `doc/crate-map.md`. Redraw it when a crate is added to or removed from this path, when a fourth
rasteriser appears, or when the order of two stages changes. The cross-backend rule it draws — one
list, many rasterisers — is stated in `crates/pdf-render/src/backend.rs` and is the thing to keep
true above all.

## Stage 1 — from bytes to objects (`pdf-syntax`)

**Question answered:** given a file's bytes, what is the object numbered *n*?

`pdf-syntax` is the crate that touches untrusted bytes first, and it is `#![forbid(unsafe_code)]`
(`CLAUDE.md` principle 3). It turns bytes into an object graph and nothing more: a page tree is a
dictionary here, not a page. Meaning belongs to the next stage.

The steps for an object, in the order a reader takes them:

1. **Open the file, and read only what is asked for.** A window opens the document with
   `crates/pdf-syntax/src/file.rs::on_disk`, which makes a `FileBytes` over the open file and reads
   nothing yet: each later stage reads the range a document offset points at, and the file is
   read whole only where a reader needs it whole (a scan for object headers in a damaged file,
   `FileBytes::whole`). There is deliberately no `Deref` from `FileBytes` to a slice, because a
   slice of the whole file is exactly what a reader of a large file must not need, because
   `CLAUDE.md` principle 2 asks that a 500-page document reach its first page no slower than a
   5-page one. A reader is handed a window that grows until the parse examined nothing at its
   end, and a window of nothing but white space moves to the run's last byte instead of growing
   over it, because §7.2.3 reads the run as one character (ADR 8037). Step 2 is where the open
   still grows with the file, by the decode of its
   cross-reference streams and the reading of its classic tables.
   `file.rs::read_file` still exists, returning the whole file as a `Vec<u8>`, for a caller that
   has to hold the bytes; a `FileBytes` takes such a `Vec` without copying it, and the
   interpretation is the same function of the bytes either way.
2. **Find the cross-reference table.** `crates/pdf-syntax/src/xref.rs::read` follows the trailer's
   `startxref` to the newest section and then its `/Prev` chain, and produces an `XrefTable` that
   answers `location(n)`. It reads every section's frame and keeps each cross-reference stream's
   decoded records, and a lookup reads the one record its number falls in, newest section first;
   the whole chain is filed only when a question about every number is asked (ADR 7485). Flate has
   no random access, so the stream's decode is the part of the open that still grows with the
   file. A classic table is read whole and filed as it is read, each entry by §7.5.4's fixed
   20-byte layout where it keeps that layout exactly and as tokens where it does not, from a
   window as long as its subsections' counts say (ADR 7749). What the lexer and the parser repair in a table, a
   trailer or a stream's dictionary goes into the table's repair log, which the document takes
   (ADR 7413), and the numbers a section states twice, or in an entry that could not be read, are kept
   beside it (`XrefTable::stated_in_doubt_from`, ADR 11112). §7.5.4 says what the table is for:

   > The cross-reference table contains information that permits random access to indirect objects
   > within the PDF file so that the entire PDF file need not be read to locate any particular
   > object.

   Real files are damaged, so when the table does not work `xref.rs::rebuild` scans the whole file
   for `N G obj` headers (`xref.rs::scan`); `xref.rs::scan_for_objects` is the same scan for a
   table one of whose entries the object at its offset disproved (ADR 0148), handed where the chain
   read its sections so that no damaged stream's data runs across one (ADR 7709). **Both paths are bounded**, because
   unbounded recovery is a denial of service dressed as robustness. ADR 0395 is the recovery that
   reads an object stream's own header, and where the rebuilt table finds one number both as an
   ordinary object and in an object stream, the copy further into the file wins — §7.5.6's most
   recent copy, with position as the evidence of recency once the layering is lost (ADR 4018).
3. **Lex and parse the object at that offset.** `crates/pdf-syntax/src/lexer.rs::Lexer` makes
   tokens (§7.2), `crates/pdf-syntax/src/parser.rs::Parser` makes objects and indirect objects
   (§7.3, `Parser::parse_indirect_object`). `parser.rs::Limits` is what bounds nesting and
   container size.
4. **Decrypt and decode.** An object is decrypted as it is loaded (`Document::decrypt_object`, in
   `crates/pdf-syntax/src/document/encryption.rs`, over `crates/pdf-syntax/src/crypt.rs`, §7.6),
   and `Document::decoded_stream_data` (`crates/pdf-syntax/src/document/decoding.rs`) then runs a
   stream's filter chain, `crates/pdf-syntax/src/filter.rs` (§7.4). That chain decodes the five
   general filters (§7.4.10's `Crypt` stage is `decoding.rs`'s, ahead of them) and answers `None`
   for the four image codecs — `DCTDecode`, `JPXDecode`, `JBIG2Decode` and `CCITTFaxDecode` —
   which are not stage 1's at all: they belong to the image
   pipeline, `crates/pdf-model/src/image.rs`, which stage 3 reaches when a page draws an image.
   Each has a file of its own (`crates/pdf-model/src/image/dct.rs`,
   `crates/pdf-model/src/image/jpx.rs`, `crates/pdf-model/src/image/jbig2.rs`,
   `crates/pdf-model/src/image/ccitt.rs`), and each asks `pdf_sandbox::decode` for its samples. `crates/pdf-sandbox` decodes all four in
   confined worker processes under the sandbox's budgets by default (`CLAUDE.md` principle 3, ADR
   4910); a process that sets `pdf_sandbox::Isolation::InProcess`, for documents whose origin its
   reader trusts, decodes them in place under a deadline on the wait instead. A JPEG frame comes
   back through shared memory, of which the parent copies only what the page can show (ADR 6941).
   A document none of whose own strings and streams are encrypted opens without a key
   when its crypt filters ask for none at the open (§7.6.6's `/AuthEvent /EFOpen`);
   `Document::key_withheld` names the credential still wanted, and every stream that filter
   protects refuses until the same bytes are opened again with it (ADR 9022). A caller holding
   several passwords and not knowing which is this file's may hand over the list: they are tried in
   order after the empty one (`Document::open_with_passwords`, ADR 10238). At revision 6 a password that opens
   nothing as §7.6.4.3.3 prepares it is tried as it was typed, for the writers that leave the step out (ADR 11371).
5. **Resolve.** `crates/pdf-syntax/src/document.rs::Document` ties the above together;
   `Document::resolve` (`crates/pdf-syntax/src/document/objects.rs`) turns a reference into the
   object it names, and compressed objects (§7.5.7) are read through their object stream
   (`crates/pdf-syntax/src/document/object_streams.rs`). A resolved object is cached under its
   number, and the first copy cached answers every later load, even one another thread made at the
   same moment: a stream's address is what stage 3's image caches and resident account take as its
   identity (ADR 8936). A writer that holds an object's number and not the reference follows the same
   chain of references with `Document::value_of`, and `place_of` answers the object that holds the
   value (§7.3.10, ADR 10362). Whether two references lead to one object is asked with
   `Document::same_object` (ADR 10398).

The document is immutable once opened. An edit is a log beside it, never a change to it
(`CLAUDE.md`, the authoring exclusion), which is what lets stages 2 to 4 be pure functions.

```mermaid
flowchart LR
    BYTES["file bytes<br/>pdf-syntax/src/file.rs"]
    XREF["XrefTable<br/>pdf-syntax/src/xref.rs<br/>clause 7.5.4, 7.5.8"]
    REC["rebuild by scanning<br/>xref.rs, bounded<br/>ADRs 0395, 4018"]
    LEX["Lexer, Parser<br/>pdf-syntax/src/lexer.rs, parser.rs<br/>clause 7.2, 7.3"]
    OBJ["Object, Dictionary, Stream<br/>pdf-syntax/src/object.rs"]
    CRYPT["decrypted as it is loaded<br/>pdf-syntax/src/document/encryption.rs, crypt.rs<br/>clause 7.6"]
    DOC["Document::resolve<br/>pdf-syntax/src/document/objects.rs"]
    FILT["a stream's filters<br/>pdf-syntax/src/document/decoding.rs, filter.rs<br/>clause 7.4"]
    IMG["the four image codecs, at stage 3<br/>pdf-model/src/image.rs, pdf-sandbox"]

    BYTES --> XREF
    XREF -->|"a damaged table"| REC
    REC --> XREF
    XREF -->|"offset of object n"| LEX
    LEX --> OBJ
    OBJ --> CRYPT
    CRYPT --> DOC
    DOC -->|"decoded_stream_data"| FILT
    FILT -.->|"DCT, JPX, JBIG2, CCITT: None here; stage 3's image pipeline"| IMG
```

**Maintenance note.** Depends on: `crates/pdf-syntax/src/file.rs`, `crates/pdf-syntax/src/xref.rs`,
`crates/pdf-syntax/src/lexer.rs`, `crates/pdf-syntax/src/parser.rs`, `crates/pdf-syntax/src/object.rs`,
`crates/pdf-syntax/src/crypt.rs`, `crates/pdf-syntax/src/filter.rs`,
`crates/pdf-syntax/src/document.rs` with `crates/pdf-syntax/src/document/`,
`crates/pdf-model/src/image.rs`, `crates/pdf-model/src/image/dct.rs`,
`crates/pdf-model/src/image/jpx.rs`, `crates/pdf-model/src/image/jbig2.rs`,
`crates/pdf-model/src/image/ccitt.rs`,
`crates/pdf-sandbox/src/lib.rs`, ADR 0148, ADR 0395, ADR 4018 and ADR 7709. Redraw it when
the open path changes order (a lazy phase moves, ADR 0890 and ADR 1543 are the two that moved work
off the launch path), when a recovery stops being bounded, or when decryption moves relative to
decoding. `CLAUDE.md` principle 2's "incremental parsing" rule is the constraint a change here has
to respect.

## Stage 2 — from objects to a page (`pdf-model`)

**Question answered:** which dictionary is page *n*, and what does it inherit?

`crates/pdf-model/src/page.rs` is the page tree. The catalog's `/Pages` is a tree whose leaves are
pages, and §7.7.3.4 lets `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate` be set on any ancestor.
`Pages::get` finds a page **lazily** — it walks the tree on demand rather than building a list at
open time, because time-to-first-page is what a person perceives (`CLAUDE.md` principle 2). The walk
is bounded in depth and in nodes visited, a kid named through a chain of references is read where
the chain ends (§7.3.10, ADR 10362), and a node met again beneath itself stands for no pages (ADR 1496). Whatever names a page is
answered by the page its chain of references leads to (`page.rs::index_in`, ADR 10399). What a walk stepped over on its way is noted beside the document, so the next lookup
does not read those siblings again (`crates/pdf-model/src/page/passed.rs`, ADR 9985). Where the tree cannot be walked and a scan of the file found page objects, `Pages::get`
answers with the *n*-th recovered page instead, in ascending object number — a documented choice,
because a file whose tree is gone has stated no order. A page an import added to what a person has open (§12.7.8.3.3) is in no tree: it stands after the tree's own pages (`Pages::with_added`), and whoever asks the open document for its pages gets both (ADR 10227). Where a person put the pages in another order, took some out or turned one, `Pages` answers through that order, and *page n* is the one that stands there now (`crates/pdf-model/src/page_order.rs`, ADR 11675). A `/CropBox` a node states that encloses no area (`[0 0 0 0]`, as damaged files write it) is read as absent where the node states it, so the ancestor's box applies, or the media box where none does (`stated_crop_box`, ADR 7861). A `Page` carries the inherited values already applied, and its `/Contents` — one
stream or an array of them, §7.7.3.3's Table 31 — is what stage 3 reads. The interpreter never
assembles those parts into one buffer: `crates/pdf-model/src/content/reader.rs::ContentReader`
(`for_page`) decodes them a window at a time and chains one part into the next.
`Page::content(&Document)`, the whole concatenation decoded, exists for a caller that wants the
bytes themselves and is not on the drawing path.

The page also says where it sits. `crates/pdf-model/src/content.rs::base_transform` maps the page's
default user space (§8.3.2.3, with the `/CropBox`, `/Rotate` and `/UserUnit` of §14.11.2 and
Table 31) to the **display list's own coordinates**. The interpreter in stage 3 starts with that as
its current transformation matrix. The scale of a window, a zoom or a thumbnail is *not* applied
there: it is the rasteriser's, supplied separately as a `TargetSpec` (stage 4), which is how one
list serves every magnification.

```mermaid
flowchart LR
    CAT["catalog /Pages<br/>clause 7.7.2"]
    TREE["page tree walk, lazy and bounded<br/>pdf-model/src/page.rs::Pages<br/>clause 7.7.3.2, ADR 1496"]
    INH["inherited attributes applied<br/>clause 7.7.3.4"]
    PAGE["Page<br/>pdf-model/src/page.rs::Page"]
    BASE["base_transform<br/>pdf-model/src/content.rs<br/>clause 8.3.2.3, 14.11.2"]
    CONT["/Contents, one stream or several, read by stage 3's ContentReader::for_page<br/>clause 7.7.3.3 Table 31"]

    REC["a tree that cannot be walked:<br/>the n-th recovered page object<br/>Pages::get"]

    CAT --> TREE
    TREE --> INH
    TREE -->|"no usable tree"| REC
    REC --> INH
    INH --> PAGE
    PAGE --> BASE
    PAGE --> CONT
```

**Maintenance note.** Depends on: `crates/pdf-model/src/page.rs`, `crates/pdf-model/src/page_order.rs`, `crates/pdf-model/src/page/passed.rs`,
`crates/pdf-model/src/content.rs`,
`crates/pdf-model/src/content/reader.rs`, `crates/pdf-render/src/backend.rs`, ADR 1496, ADR 0890,
ADR 1543 and ADR 9985. Redraw it when the tree walk stops being lazy, when an attribute is
inherited somewhere else, or when the page's own transform moves out of `content.rs`.

## Stage 3 — from a content stream to a display list (`pdf-model`, `pdf-colour`, `pdf-font`)

**Question answered:** what marks does this page make, in what order, under what state?

This is where PDF's *meaning* lives. In `crates/pdf-model/src/content/`:

| step | where | clause |
|---|---|---|
| the bytes arrive a window at a time, parts of `/Contents` chained | `crates/pdf-model/src/content/reader.rs::ContentReader` (`for_page`) | §7.8.2, Table 31 |
| a long stream is held whole and read in pieces side by side, where it has places to cut it | `crates/pdf-model/src/content/divide.rs` (ADRs 1880, 1894, 11183, 11576) | §7.8.2 |
| a keyword becomes an operator | `crates/pdf-model/src/content/reader.rs::Operator` (`Operator::of`) | Annex A |
| the operator loop, one dispatch to one method per family of Table 50 | `crates/pdf-model/src/content/run.rs` (`Interpreter::run_from`, `Interpreter::run_operator`) | Annex A, §8.2 |
| path construction and painting | `crates/pdf-model/src/content/path.rs` (`begin_subpath`, `end_path`) | §8.5 |
| colour operators | `crates/pdf-model/src/content/colour.rs` | §8.6 |
| text | `crates/pdf-model/src/content/text.rs` with `text/`, `crates/pdf-model/src/content/font.rs` | clause 9 |
| images and forms | `crates/pdf-model/src/content/image.rs`, `crates/pdf-model/src/content/xobject.rs` | §8.9, §8.10 |
| a form optional content skipped, an annotation's appearance stream among them, read for what it names and never drawn — or, where a host asks, as a redaction does, entered hidden so its codes are placed and nothing drawn | `crates/pdf-model/src/content/skipped.rs` (ADR 7286, ADR 7349), `xobject.rs::entered_hidden` (ADR 9423) | Table 93, §8.11.3, §12.5.5, §14.7.5.3 |
| the same loop run for one question and no picture decoded: how large each image is placed, which is what makes a file's pictures smaller | `crates/pdf-model/src/content/placed_pictures.rs::place_pictures` (ADR 11142) | §8.3.3, §8.9.5.1 |
| transparency and overprint | `crates/pdf-model/src/content/transparency.rs` (its group entry points, with a module per concern beside it in `transparency/`, ADR 2080), `crates/pdf-model/src/content/overprint.rs` | clause 11 |
| patterns | `crates/pdf-model/src/content/pattern.rs` (the `scn` and the paints, with a module per concern beside it in `pattern/`, ADR 2081) | §8.7 |

Following the example:

- `0.2 0.4 0.8 rg` sets the non-stroking colour space to `DeviceRGB` and its components. The
  conversion of a colour to the device is not decided here but in `crates/pdf-colour`
  (`crates/pdf-colour/src/colour.rs::ColourSpace`, whose `to_rgb` (`crates/pdf-colour/src/colour/to_rgb.rs`) is the answer
  to §8.6's one question for every space). The split is deliberate: the interpreter is a question about *marks*,
  `pdf-colour` a question about *colour* (see its crate documentation). What `pdf-colour` refuses
  of a space — a profile a bound stopped, a tint transform it would not build — comes back to the
  interpreter and is noted, the same way whether the space was a `cs` operand's or the
  `/ColorSpace` of an image or a shading
  (`crates/pdf-model/src/content/colour.rs::note_refused_space`, ADR 6009) — an inline image's
  under the resource name its `/CS` gave, which its expanded dictionary no longer states
  (`note_refused_image_space`, ADR 6174).
- `72 600 200 100 re` is, by Table 58, `x y m` and three `l`s and an `h`. The `Operator::Rectangle`
  arm of `crates/pdf-model/src/content/run/graphics.rs::run_path_construction_op` builds exactly those path commands into the current path in user space; nothing is
  drawn.
- `f` is where a path becomes a mark. `Interpreter::end_path` (`path.rs`) drops a trailing `m`
  (§8.5.3.3.1), asks `fill_paint` (`crates/pdf-model/src/content/pattern.rs::fill_paint`) for the
  `Paint`, and hands a `Command::Fill` to `draw_painted_mark`
  (`crates/pdf-model/src/content/colour_marks.rs::draw_painted_mark`), which passes it to
  `draw_mark` (`crates/pdf-model/src/content/marked.rs::draw_mark`); `draw_mark` records what the
  mark's transfer function and overprint need, and `Interpreter::draw`, in the same file, pushes
  it onto the `DisplayList`.
  The command carries the path, the CTM at that moment, the fill rule, the paint, the clip, the soft
  mask and the blend mode, and nothing else: it is a complete statement of one mark.
- `Q` restores the graphics state from the stack (§8.4.2). Nothing reaches the list: state is the
  interpreter's, marks are the list's.

A **text** operator takes a different road to the same place. `Tj` asks `crates/pdf-font` for the
outline of each glyph (via `skrifa`, §9.6, §9.7) and, in the text rendering modes that fill,
emits a `Command::Fill` whose path is the glyph's outline, shared by `Arc` among every occurrence of
the letter — the reason `Fill` holds an `Arc<Path>` (`crates/pdf-model/src/content/text/paint.rs`).
The modes that stroke emit a `Command::Stroke` of the same outline, and a Type 3 glyph runs a
content stream of its own (§9.6.4), whose marks take the road above; one that only fills and
places inline images is read once and drawn from that reading at later shows (ADR 10186). A text page is therefore mostly fills, and a rasteriser needs no notion of a font.

**The interpreter has budgets, because the standard describes valid files and the world has others.**
A decompression bomb is turned into time rather than memory by the window the stream is read
through (ADR 0365), and that time is bounded by the bytes every stage of its filter chain emits,
summed, which the window's pump charges against `max_stream_len` (ADRs 3949, 9041); a display list is bounded in bytes while `interpret` takes no clock
(ADR 1507). The entry points are `crates/pdf-model/src/content.rs::interpret` and its variants
(`interpret_with`, which takes the viewer's state, and `interpret_replaceable`, which also takes a
font cache and the documents a reference XObject may name, and answers with a replacement beside
it); each one's `Interpretation` is a pure function of the document, the page and the view state — the font cache changes what a
call costs, never what it answers. Beside the list it says what the page could not draw
(`unsupported`) and, apart from that, each departure from a clause it read past and drew all the
same (`repaired`): a consumer that refuses a page with a mark missing reads the first alone (ADR 6213).
`repaired` also carries each class of repair `pdf-font` logged loading a font the page selects
with `Tf` (`LoadedFont::repaired`, said by `crates/pdf-model/src/content/font.rs`'s
`Interpreter::say_font_repairs`), once a page, whether the font was loaded for this page or served
from the cache that outlives it — which is what keeps the cache from changing the answer. The one
class the page already says in words of its own, an unreadable program, is left out (ADR 6261); a
bound that cut a `/ToUnicode` is no repair, and the page names it as a limit reached (ADR 9630).

```mermaid
flowchart TD
    CONTENT["the page's /Contents parts, decoded a window at a time<br/>ContentReader::for_page; a long stream that is divided is held whole"]
    READER["ContentReader<br/>pdf-model/src/content/reader.rs<br/>clause 7.8.2, ADR 0365"]
    OPERATOR["Operator::of<br/>pdf-model/src/content/reader.rs"]
    RUN["Interpreter::run_from, run_operator<br/>one method per operator family<br/>pdf-model/src/content/run.rs"]
    STATE["GraphicsState: CTM, colour, clip, font<br/>clause 8.4"]
    PATH["current path<br/>pdf-model/src/content/run/graphics.rs, path.rs<br/>clause 8.5.2"]
    COLOUR["fill colour<br/>pdf-colour/src/colour/to_rgb.rs<br/>clause 8.6"]
    TEXT["glyph outlines<br/>pdf-font, pdf-model/src/content/text.rs, text/<br/>clause 9"]
    MARK["end_path, draw_painted_mark, draw_mark<br/>pdf-model/src/content/colour_marks.rs, marked.rs<br/>clause 8.5.3"]
    LIST["DisplayList::push Command::Fill<br/>pdf-render/src/display_list.rs"]

    CONTENT --> READER
    READER -->|tokens| OPERATOR
    OPERATOR --> RUN
    RUN <--> STATE
    RUN -->|"m, l, c, h, re"| PATH
    RUN -->|"rg, k, sc, scn"| COLOUR
    RUN -->|"Tj, TJ"| TEXT
    PATH -->|"f, S, B"| MARK
    TEXT --> MARK
    COLOUR --> STATE
    STATE --> MARK
    MARK --> LIST
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content.rs`,
`crates/pdf-model/src/content/reader.rs`, `crates/pdf-model/src/content/divide.rs`, `crates/pdf-model/src/content/run.rs` with `run/`,
`crates/pdf-model/src/content/path.rs`, `crates/pdf-model/src/content/pattern.rs`,
`crates/pdf-model/src/content/colour.rs`,
`crates/pdf-model/src/content/colour_marks.rs`, `crates/pdf-model/src/content/marked.rs`,
`crates/pdf-model/src/content/text.rs` with `text/`, `crates/pdf-model/src/content/font.rs`,
`crates/pdf-font/src/loading/findings.rs`,
`crates/pdf-colour/src/colour.rs` with `crates/pdf-colour/src/colour/`,
`crates/pdf-render/src/display_list.rs`, ADR 1507, ADR 0365, ADR 9041, ADR 6009, ADR 6174, ADR 6213 and ADR 6261.
Redraw it when an operator family moves to another module, when `draw_mark` and the `draw` it ends
in stop being the single way a mark reaches the list, or when a stage between the lexer and the loop appears. The table above
is the part most likely to go stale first: `ls crates/pdf-model/src/content/` is its check.

## Stage 4 — what the list is, and what every rasteriser must agree on (`pdf-render`)

**Question answered:** what is the vocabulary the interpreter and the rasterisers share?

`crates/pdf-render` has no PDF semantics and no rasteriser. It holds:

- **`DisplayList` and `Command`** (`crates/pdf-render/src/display_list.rs`): five commands, `Fill`,
  `Stroke`, `Image`, `Group` (a transparency group holding a list of its own) and `Shaped` (an
  element whose shape is not its coverage, which a knockout group needs apart). A command is a statement of a mark in
  the list's own coordinate space. A shading is not a command but a `Paint` a fill or a stroke
  carries; clips and soft masks are tables beside the commands, a clip referenced by `ClipId` and a
  soft mask by `SoftMaskId`, resolved the same way, because §11.5.1's NOTE 2 calls a soft mask a
  *soft clip*.
- **The `Rasterizer` trait and `TargetSpec`** (`crates/pdf-render/src/backend.rs`): `rasterize(&mut
  self, list: &DisplayList, target: TargetSpec) -> Result<Raster, _>`. The whole list goes in at
  once, never one command at a time, so a GPU backend can batch. The scale is in the
  `TargetSpec`'s transform — `TargetSpec::for_page` builds the width, height and transform from a
  scale and a pixel bound — so one list is drawn at many magnifications without re-interpreting the content stream, which is
  "the expensive part" in that file's words.
- **The device decisions that must not differ between backends** — for example the whole pixels a
  page's side takes (`whole_pixels` in `crates/pdf-render/src/backend.rs`, which the windows and a printed sheet
  ask too, ADR 9945), the medium the page
  is imposed on (`crates/pdf-render/src/medium.rs`, ADR 0446), the blending-space helpers
  (`crates/pdf-render/src/blending.rs`) and the transfer function chosen per pixel by shape
  (`crates/pdf-render/src/transfer_channel.rs`, each draw of the shapes answering for as many marks as can be told apart
  in it, ADR 9688) — so that the rasterisers cannot disagree about them by construction rather than by test.
- **A limit both processor rasterisers read**, `MOST_PATH_EDGES` (`crates/pdf-render/src/backend.rs`):
  one number, and not one result. Each backend counts its own flattening of a path against it —
  `render-cpu`'s aliased converter a fixed number of chords a curve, raster's processor lane a
  halving until the piece is flat — so one path can be drawn by one and refused by the other, and
  each refuses by name rather than drawing the page without the mark (ADR 6285, ADR 6317).
- **A bound on one command's own cost**, `MAX_MESH_POINT_TESTS` (`crates/pdf-render/src/shading.rs`):
  a mesh shading is the one command whose scan conversion is not bounded by the target's area, because
  each triangle's paint tests its whole box and the boxes overlap. `MeshRaster` and `ShadingRaster`
  count the boxes before painting and refuse past the bound as `BackendError::MeshTooCostly`, and every
  backend reports that refusal by name (ADR 8512).

**Unsupported input is an error, never a skipped command.** A backend that silently omitted a draw
would hand the comparison a plausible-looking wrong image instead of a failure.

```mermaid
flowchart LR
    LIST["DisplayList<br/>pdf-render/src/display_list.rs"]
    TARGET["TargetSpec: width, height, transform<br/>for_page: from a scale and a pixel bound<br/>pdf-render/src/backend.rs"]
    TRAIT["trait Rasterizer<br/>pdf-render/src/backend.rs"]
    SHARED["shared decisions<br/>pdf-render/src/medium.rs, blending.rs, transfer_channel.rs<br/>ADR 0446"]
    OUT["Raster: RGBA, straight alpha"]

    LIST --> TRAIT
    TARGET --> TRAIT
    SHARED --> TRAIT
    TRAIT --> OUT
```

**Maintenance note.** Depends on: `crates/pdf-render/src/display_list.rs`,
`crates/pdf-render/src/backend.rs`, `crates/pdf-render/src/medium.rs`,
`crates/pdf-render/src/blending.rs`, `crates/pdf-render/src/transfer_channel.rs`, ADR 0446 and ADR 9688. Redraw it when the trait's signature changes, when
a command kind is added (every backend must then draw it or refuse it out loud), or when a decision
moves into or out of this crate.

## Stage 5 — three rasterisers behind one list

**Question answered:** how does `Command::Fill` become coverage on a grid of pixels, and why are
there three ways to do it?

The three, and what each is *for*, as ADR 1201 states it:

| rasteriser | crate | job |
|---|---|---|
| the processor's | `crates/render-cpu` (over `tiny-skia`, with its own exact coverage) | **the oracle**; also draws a frame the graphics device refuses |
| quorra's | `crates/render-raster`, over `raster/crates/raster-gpu` | **what a person's frames go through**: the window draws with it |
| Vello's | `crates/render-gpu` | a comparison backend; not on the shipped path |

**Why the processor's is the oracle.** All three consume one `DisplayList`, so any difference
between their pictures is a backend defect and not a difference in how the document was
interpreted — a far tighter test than comparing against another PDF viewer (that crate's own
documentation). Coverage in `render-cpu` is computed as **area**: the integral of §8.5.3.3's winding
number over §10.7.4's half-open pixel square, in `crates/render-cpu/src/area.rs` (ADR 1082), with
nothing between the geometry and the level. Where a mark may overlap itself, that integral is not yet
the area of the set the rule fills, so the mark's rows are settled from the set's own boundary
(ADR 1341); a mark holding subpaths wound both ways is settled so as well, since two portions wound
against each other in one pixel cancel in the integral where the set holds both (ADR 9096). What a mark overlaps beyond the region being drawn is found once for each mark, over all
its own columns, however many regions it is cut into (ADRs 6309 and 9689), and a page composited in four components,
whose fourth is a second list over the same geometry, walks each such mark once and reads it back
the second time (ADR 6421). A copy of a mark a strip has already settled — the cells a tiling
pattern repeats (§8.7.3.1) — is given the first copy's boundary moved, which differs from the boundary
found afresh only by the rounding the copy's traced coordinates already carry, inside the one level
ADR 1758 allows (`crates/render-cpu/src/area/placed.rs`, ADRs 7949 and 8221). The window's lane must agree with it within a stated
tolerance, and the CPU is correct before it is fast (ADR 0002). Where the specification is silent —
§10.7 leaves scan conversion to the device — the choice made is written down as a choice.

### The processor's road for our rectangle

`CpuRasterizer::rasterize` (`crates/render-cpu/src/lib.rs`) cuts the target into strips of whole
rows (`crates/render-cpu/src/strips.rs`, ADR 0139), each drawn on its own thread from its own replay
of the list, and together the strips are the page drawn in one piece to within the one level ADR
1758 measures: a dependency's rounding moves with a strip's offset, and a strip settles afresh the
first copy of a repeated mark it holds, which another division might have placed (ADR 7949). Inside a strip
`crates/render-cpu/src/encode.rs` walks the commands, clipped to the rows their clip admits, and
`CpuRasterizer::draw` dispatches `Command::Fill` to `crates/render-cpu/src/fill.rs::draw_fill`.
That asks `crates/render-cpu/src/scan.rs` for coverage — a rectangle whose sides lie along the
device's axes takes the exact rectangle route (`fill.rs::rectangular_mark`, each pixel's coverage
the product of its two overlaps), a general path `area.rs::region` — and
composites the colour into the surface by coverage (`crates/render-cpu/src/surface.rs`).
A path may also hold a subpath with no area, which §10.7.4 still gives a mark one pixel wide. Those marks and the area
are portions of one object, which §11.6.2 forbids compositing with one another, so where they may share a pixel and the
paint would show it — a translucent one, a blend mode, or any at all through a soft mask, whose value multiplies each portion
(ADR 9879) — `crates/render-cpu/src/one_object.rs` unites them first and the paint goes through once (ADR 9686).
When the strips are done, one more pass runs over the whole target's pixels — §14.11.2.1's crop, then
§11.4.7's medium under the marks — in `crates/render-cpu/src/strips.rs::finish_rows`. It is divided
across the pool by whole rows only where the target holds `PIXEL_PASS_POOL_PIXELS` pixels, a floor
measured on the pass itself, since below it the pool's hand-off costs more than the pass (ADR 8801). A
print bound for a press whose own space the page composited in takes the same road and ends
differently: `CpuRasterizer::rasterize_press` (`crates/render-cpu/src/press.rs`) reads the two
rasters of the page's four components as ink on paper instead of converting them for a screen,
because §11.4.7 converts a page only into a space it is not already in (ADR 9142), after putting
§10.5's transfer functions on those planes, each colourant through its own (ADR 9174). A print
converted into its press at the output instead takes `CpuRasterizer::rasterize_for_conversion`, the
screen's road with the screen's three functions left off, because the device is the press: the
press's four go on the converted ink afterwards (`CpuRasterizer::transfer_converted`, ADR 9206).

### The window's road for the same rectangle

`QuorraRasterizer` and `QuorraWindowRenderer` (`crates/render-raster/src/lib.rs`,
`crates/render-raster/src/present.rs`) translate the list into a **scene**
(`crates/render-raster/src/scene.rs`, one walk over the commands, `Encoder::commands`;
`Encoder::fill` for our mark, in `crates/render-raster/src/scene/fills.rs`) that carries no device, no resolution and no viewport
(`raster/crates/raster-scene`, `SceneBuilder::fill`). The device half
(`raster/crates/raster-gpu`, `Device::render`) then decides *at a viewport* how the scene is drawn:
a rectangle whose sides lie along the device's axes, inside a rectangular clip, takes the analytic
rectangle lane (`raster/crates/raster-gpu/src/shaders/rect.wgsl`), a glyph takes the atlas, a
general outline takes a coverage lane. Coverage for the glyph and path lanes comes from one of three
(`raster/crates/raster-gpu/src/startup.rs`, `Coverage`): `Cpu` computes it on the processor
(`raster/crates/raster-gpu/src/raster.rs`, `raster/doc/adr/0008-cpu-coverage-rasterisation.md`),
except that a hardware adapter flattens a fill whose tile the atlas will not hold on the device
instead (raster's ADR 0090) — a reroute that changes the frame's time and a rounding tie by one
level, and not whether a path past `MOST_PATH_EDGES` is refused (ADR 6317), and that is declined for a
tile the device is predicted to hold past a second where the processor is predicted sooner
(`raster/crates/raster-gpu/src/compute/price.rs`, ADR 6469); `Compute` runs the same exact-area
arithmetic on the device (raster's ADR 0080), and refuses a frame one of whose tiles it is predicted
to hold past that second before it draws any of it (ADR 6469); and `Gpu` accumulates winding on the
device (raster's ADR 0016). The window takes `Compute` on a hardware adapter and `Cpu` on a software one
(`crates/viewer-device/src/renderer/sharp.rs`). Whichever lane draws, the oracle comparison bounds
what the adapter's arithmetic changes.
Splitting the scene from the device is the library's whole design
(`raster/doc/adr/0001-three-crates-and-a-scene-that-cannot-see-a-device.md`), and is why zoom,
scroll and resize are the same scene at another viewport.

A frame the device cannot or should not draw — a refusal, or a page predicted faster on the
processor — is drawn by `render-cpu` instead and **said out loud** (`CLAUDE.md` principle 2,
ADR 1831, `crates/viewer-device/src/renderer/lanes.rs`).

```mermaid
flowchart TD
    LIST["DisplayList + TargetSpec<br/>pdf-render"]

    subgraph CPU["render-cpu: the oracle<br/>ADR 1201"]
      direction TB
      STRIPS["strips: whole rows per thread<br/>render-cpu/src/strips.rs, ADR 0139"]
      ENC["encode, then draw<br/>render-cpu/src/encode.rs"]
      FILL["draw_fill<br/>render-cpu/src/fill.rs"]
      AREA["coverage as area<br/>render-cpu/src/area.rs, scan.rs<br/>clause 8.5.3.3, 10.7.4, ADR 1082"]
      SURF["composite into the surface<br/>render-cpu/src/surface.rs"]
      STRIPS --> ENC --> FILL --> AREA --> SURF
    end

    subgraph RAS["render-raster over raster/: the window's lane<br/>ADR 0697"]
      direction TB
      SCENE["list to scene<br/>render-raster/src/scene.rs, scene/"]
      BUILD["SceneBuilder, no device in it<br/>raster/crates/raster-scene/src/scene/builder.rs<br/>raster ADR 0001"]
      DEV["Device::render at a Viewport<br/>raster/crates/raster-gpu/src/device/render.rs"]
      LANES["rect, glyph atlas, coverage, line lanes<br/>raster/crates/raster-gpu/src/encode<br/>coverage: Cpu, Compute or Gpu, raster ADRs 0008, 0080, 0016"]
      SCENE --> BUILD --> DEV --> LANES
    end

    LIST --> STRIPS
    LIST --> SCENE
    SURF --> PIX["pixels"]
    LANES --> TEX["a texture"]
    PIX -. "compared, within a tolerance" .- TEX
```

**Maintenance note.** Depends on: `crates/render-cpu/src/lib.rs`, `crates/render-cpu/src/strips.rs`,
`crates/render-cpu/src/encode.rs`, `crates/render-cpu/src/fill.rs`, `crates/render-cpu/src/area.rs`,
`crates/render-cpu/src/area/placed.rs`, `crates/render-cpu/src/scan.rs`, `crates/render-cpu/src/surface.rs`,
`crates/render-cpu/src/press.rs`, `crates/render-cpu/src/one_object.rs`,
`crates/render-raster/src/lib.rs`, `crates/render-raster/src/scene.rs`,
`crates/render-raster/src/scene/fills.rs`, `crates/render-raster/src/present.rs`,
`raster/crates/raster-scene/src/scene/builder.rs`, `raster/crates/raster-gpu/src/device/render.rs`,
`raster/crates/raster-gpu/src/shaders/rect.wgsl`, `raster/crates/raster-gpu/src/startup.rs`,
`raster/crates/raster-gpu/src/raster.rs`, `raster/crates/raster-gpu/src/compute/price.rs`,
`crates/viewer-device/src/renderer/sharp.rs`,
`crates/viewer-device/src/renderer/lanes.rs`, ADR 1201, ADR 1082, ADR 1341, ADR 9096, ADR 6309, ADR 6421, ADR 7949, ADR 8221, ADR 6469, ADR 0139, ADR 1758,
ADR 0697, ADR 1831, ADR 8801, ADR 9142, ADR 9174, ADR 9206, ADR 9686, ADR 9689 and `doc/oracle-and-corpus.md`. Redraw it when a rasteriser is added or retired, when the oracle
changes, when the window's lane changes the order of scene, viewport and device, or when
ADR 1201 is superseded (it supersedes the *record* of ADR 0002 and is the current account of
which rasteriser does what).

## Stage 6 — compositing

**Question answered:** how does a mark combine with what is already under it?

For an opaque mark with the Normal blend mode the answer is "replace by coverage", and the
rectangle above takes it. Everything else is clause 11's: a blend mode (§11.3.5), alpha (§11.3.6),
and the **transparency group** (§11.4): a set of elements drawn onto a buffer of their own and
composited onto the page once, isolated or not, knockout or not. The page itself is a group
(§11.4.7, ADR 0026).

The interpreter does not composite; it records the group as a `Command::Group` holding its own
list with its alpha, clip, blend mode and soft mask, whether it is isolated and whether it is
knockout, whether its elements' alpha is also their shape (`alpha_is_shape`, an equality that
lets a backend composite without a second channel and that a backend may always ignore; with it the processor and `raster` intersect
the group's shape with the clip it is composited through, as §8.5.4 has it, where a product would thin an edge the two share, ADR 11744), and — where it blends in a colour space other than the device's — that space
(`blending`). An element whose shape is not its coverage arrives as a `Command::Shaped`. Each rasteriser
runs the same arithmetic in its own way:

- `render-cpu`: `crates/render-cpu/src/groups.rs` draws a group onto a buffer of its own;
  `crates/render-cpu/src/compose.rs` chooses over, knockout or the two-stage shaped form; the four
  non-separable modes of §11.3.5.3 are `crates/render-cpu/src/blend.rs`, **written here rather than
  borrowed from `tiny-skia`**, and the GPU lanes' shaders carry their own on purpose (ADR 0047). A soft mask
  is `crates/render-cpu/src/soft_mask.rs`. The marks of a mask may be drawn through masks of their own,
  each evaluated where it is first named, so `crates/pdf-render/src/mask_nesting.rs` refuses a chain
  past sixteen, or a mask that reaches itself, before any backend draws (ADR 9733).
  A non-isolated knockout group (§11.4.6) composites each element against the group's initial
  backdrop, so `groups.rs` makes the element's scratch buffers once for the group and puts each
  back over the rows `blend.rs::knockout_average` reports the element touched, which is the same
  result as a fresh copy per element (ADR 9024). Every buffer a group keeps while deeper groups
  draw — its finished buffer, the scratches beside it, a soft mask's halves — is held against one
  ledger the draw's strips share, and a draw that would hold more than `LIVE_SURFACE_BYTES` at once
  is refused by name rather than handed to the kernel (`crates/render-cpu/src/live_surfaces.rs`,
  ADR 9151).
- `raster`: each layer renders bottom-up into its own premultiplied texture and a child is
  composited onto its parent by a shader, `raster/crates/raster-gpu/src/compose.rs` and
  `raster/crates/raster-gpu/src/shaders/composite.wgsl`; a soft mask is reduced to one channel by
  `raster/crates/raster-gpu/src/shaders/reduce.wgsl`.

Overprint (§8.6.7, §11.7.4) is decided by the interpreter
(`crates/pdf-model/src/content/overprint.rs`): most cells of Table 146 are the Normal blend
function, and those that are not — the cell owed in a group of four components, and the rows a
simulation of separations asks for (§10.8.3) — reach the rasterisers as `BlendMode::Overprint`,
which they draw.

```mermaid
flowchart TD
    MARK["a mark with blend mode, soft mask, alpha<br/>Command in pdf-render/src/display_list.rs<br/>clause 11.3"]
    GROUP["a Group: its own list<br/>clause 11.4, ADR 0026"]
    OWN["drawn onto a buffer of its own<br/>isolated: transparent start (11.4.5)<br/>non-isolated: a copy of the backdrop (11.4.4)"]
    BLEND["blend function, then composite<br/>clause 11.3.5, 11.3.6"]
    BACK["the backdrop"]
    CPUC["render-cpu/src/groups.rs, compose.rs, blend.rs<br/>ADR 0047"]
    GPUC["raster-gpu/src/compose.rs<br/>raster-gpu/src/shaders/composite.wgsl"]

    MARK --> BLEND
    GROUP --> OWN
    OWN --> BLEND
    BACK --> BLEND
    BLEND --> CPUC
    BLEND --> GPUC
```

**Maintenance note.** Depends on: `crates/render-cpu/src/groups.rs`,
`crates/render-cpu/src/compose.rs`, `crates/render-cpu/src/blend.rs`,
`crates/render-cpu/src/soft_mask.rs`, `crates/pdf-render/src/mask_nesting.rs`,
`crates/pdf-render/src/display_list.rs`,
`raster/crates/raster-gpu/src/compose.rs`, `raster/crates/raster-gpu/src/shaders/composite.wgsl`,
`raster/crates/raster-gpu/src/shaders/reduce.wgsl`,
`crates/pdf-model/src/content/overprint.rs`, `crates/render-cpu/src/live_surfaces.rs`, ADR 0026,
ADR 0047, ADR 9151 and ADR 9733. Redraw it when a group kind
changes who owns its buffer, when a third implementation of the blend functions appears, or when the
page group's handling (§11.4.7) moves.

## Stage 7 — from a frame to a window

**Question answered:** what asks for the page, who draws it, and what puts it on the glass?

Interpretation and drawing are not called by the window directly. They sit behind a boundary that is
a **vocabulary and not a trait** (ADR 0116, `doc/ui-boundary.md`): a host sends the viewer a
`Command`, and the viewer answers with `Event`s. Two small pictures go beside it, so that no page waits for them:
that of a step in *What I Changed* and that of a remembered document's first page are read and drawn by the
processor on a thread of the host, over the same immutable document (`crates/viewer-core/src/step_place.rs`,
ADRs 11535, 11536), or, where a worker has the document, read there and drawn here (`crates/viewer-core/src/elsewhere.rs`).
The pages that *Choose Pages* looks at, for their size or for whether anything is on them, are read in the same two ways (`crates/viewer-core/src/pages_reader.rs`, ADR 11705).

1. A person scrolls, zooms or turns the view; the host sends `Command::…` to
   `crates/viewer-core/src/viewer.rs::handle` (a method of `Viewer`). A window does not hold that `Viewer`: it
   holds a `Seat` (`crates/viewer-seat/src/lib.rs`, ADR 11565), which has a method for each of the viewer's a window
   uses, those named below among them, and which alone knows where the document is read: in this process, or by a confined
   worker, as in GTK's window and the Windows window under `--confined` (item 5, ADRs 11640, 11810). A seat that is never given a size draws nothing: an errand begun without a document has one (`crates/viewer-host/src/errand/desk.rs`, ADR 11657). Layout (Table 29's `/PageLayout`, or the
   reader's own where the document states none, ADR 11241) decides which pages are on screen (`crates/viewer-core/src/layout.rs`), and
   `crates/viewer-core/src/viewer/layout.rs` (`interpret_arranged`, `schedule`) reads those pages
   and asks for their renders. A page is built in one place, `crates/viewer-core/src/open/pages.rs`,
   where the quarters a person has turned the view by are added to its `/Rotate` (ADR 11248).
   A move asked for while the document is still being opened is kept, and sent once it is there
   (`crates/viewer-host/src/before_the_document.rs`, ADR 11574).
   A `Command::Open` that carries a credential for a document held open without its key — one
   whose embedded file asked for it at §7.6.6's `/AuthEvent /EFOpen` — is answered by
   `crates/viewer-core/src/viewer/authorizing.rs` and not by a fresh open (ADR 9022).
2. The viewer interprets the page it needs and emits `Event::NeedsRender` carrying a
   `RenderRequest`: a token, the document and the page, the display list, the target and
   which state of the document's ink the list was interpreted against. A page shown for a moment as it was signed is
   asked for under the document's own name and as a later state, and so is the present page after it
   (`crates/viewer-core/src/viewer/looking.rs`, ADR 11509). A page wanted on the screen is read
   by `crates/viewer-core/src/open.rs::interpret_to_draw`, which, where the page has no replacement
   to start from, reads its marks first and leaves §14.9's structure until its text is asked for
   (ADR 3285); page one at launch is read the same way by `open.rs::first_read`, on a thread of
   its own while the document's state is consulted on another (ADR 1855,
   `crates/viewer-core/src/viewer/anticipation.rs`), and is drawn meanwhile for the window as it will be
   with this document in it, beneath the row of the line above the page where there will be one
   (`crates/viewer-host/src/loading.rs::Window`, ADR 11214), and so is a page a window's command brings
   onto the screen unread — a turn, a link followed, or a scroll, zoom or resize that uncovers it
   — which the window handles with `handle_unread` and whose read `Viewer::read_out` hands to a
   thread the window spawns (ADRs 2344, 8342, 8365), or goes on being read where the page was
   being read ahead already (`Viewer::read_ahead_arrived`, ADR 10247). The page
   read ahead is the one the last scroll went toward, read for the size it will be drawn at when
   reached (ADRs 10246, 10404), and a page that ended a confined worker is left out (ADR 10406). A turn then waits for that read; what waits is carried out once it is in, and a command whose
   document or page has gone by then is said and not carried out (`crates/viewer-host/src/in_order.rs`,
   ADR 10262); a scroll, a
   zoom or a resize goes on moving the pages already read, and reads nothing itself
   (`crates/viewer-host/src/loading.rs`'s `waits`, ADR 10139). `first_read` always reaches
   `pdf_model::content::interpret_replaceable`, stage 3, and `interpret_to_draw` does wherever the
   page has no replacement to start from, or `interpret_keeping_content` where somebody has changed
   something on the page; where it has one, `pdf_model::content::replace` starts from it and only the
   annotations are run (ADR 11264).
3. The host owes a `Command::RenderReady { token, rendered }`. `viewer_core::Rendered` states how:
   `Raster` (pixels the viewer keeps), `Presented` (the host drew on its own surface),
   `Listed` (the host took the list and holds the page itself, per page) or `Failed`, which is
   reported and never swallowed.
4. **The windows answer differently.** The GTK and Qt hosts draw on the graphics device by
   default: `device_lane` in `crates/viewer-gtk/src/host/drawing.rs` and
   `crates/viewer-qt/src/host/drawing.rs` brings up `viewer_device::renderer::ReadBack` on a
   thread of its own, and `draw_on_the_device` makes it the window's `PageLane`
   (`crates/viewer-host/src/drawing.rs`, ADR 2070), which draws each page there and reads the
   pixels back. The lane hands a page back to the processor — `CpuRasterizer`, on the window's
   drawing thread — where the device refuses it, where the processor is predicted the faster lane
   (ADR 1831, said in the title), or where no device came up; given `--cpu`, the window holds no
   lane and the processor draws every page. Either lane's page is answered by the same code, as
   `Rendered::Raster`, except for a page zoomed past its window, which is drawn as the window
   shows it and answered `Rendered::Listed` (`crates/viewer-host/src/oversize.rs`, ADR 1892).
   `quorra` (`crates/viewer-ui/src/bin/quorra.rs`) keeps the list and draws it with
   `QuorraWindowRenderer` onto its swapchain, on a render thread that owns the device, while the
   event thread owns the surface and presents on the display's clock. That device renderer is a
   library of its own, `crates/viewer-device`, so that a toolkit window can draw through the same
   chooser (`crates/viewer-device/src/renderer.rs`, ADR 0391, ADR 0461 and ADR 2049). The render
   thread never sees a `Document` or a `Viewer`, which keeps `interpret` a pure function.
5. In the confined build, the document, the interpreter and the rasteriser run in a process that has
   no filesystem and no network (`crates/viewer-confined`, ADR 0218). A page then crosses to the
   host as the smaller of pixels and marks (ADR 0607), and a page past the bound as the window it
   shows (ADR 1944, ADR 1986). A page that is still what the last answer carried does not cross
   again: the worker names it, and the host checks that it holds it
   (`crates/viewer-confined/src/protocol/last_sent.rs`, ADR 10210). A page of marks that a turn has
   just left is kept beside it and named in the same way on the way back (ADR 11198), and a page of
   pixels that an edit changed crosses as the rows that differ
   (`crates/viewer-confined/src/protocol/changes.rs`, ADR 11199). What a host asks after a command
   goes behind it, so that one act is one wait (`Confined::ask_behind`, ADR 11197). A page a turn asks for is read
   on a thread of the worker's own, and a host that asked for its batch "beside" the read has the
   worker's answers while it goes on, the next key among them
   (`crates/viewer-confined/src/worker/turning.rs`, ADR 10620). `Command::RenderReady` and `Event::NeedsRender` never cross that
   pipe: the confined process holds the rasteriser and answers the render round trip itself
   (`crates/viewer-confined/src/protocol.rs`; `Uncarried`, in
   `crates/viewer-confined/src/protocol/error.rs`), so item 3's duty is the worker's there
   and not the window's. A `Seat` over such workers, one for each document, keeps the window's thread from ever waiting on their
   pipes: a thread for each carries commands and questions over and brings back what was said, an answer that has not come is
   `NotYet`, what is only drawn stands as it was last said, and what a window makes out of an answer waits for it
   (`crates/viewer-host/src/native_window/hearing.rs`, ADRs 11641, 11642). A caller of the C interface says how long a call may wait (ADR 11808). Two things do not wait, the question a close puts about
   unsaved work and a key where no field can have the focus (ADR 11724). A page that crosses as pixels is drawn on a thread of the
   worker's own: the answer before it says where the page stands and that it is still drawn, and the window shows its last
   picture there meanwhile, if that was made under the same ink (`crates/viewer-confined/src/worker/drawing.rs`, ADRs 11716, 11717).
   A worker that reads for long is said on the line above the page, and Escape ends it (ADR 11719). Of a page that crossed as marks the seat makes an `Event::NeedsRender` of its own, which the window answers as
   in item 3 (`crates/viewer-seat/src/confined.rs`, `crates/viewer-seat/src/confined/courier.rs`, ADRs 11568, 11569, 11593).
   Where a worker dies, another is sent the file, the edits and the view, and the window goes on
   (`crates/viewer-seat/src/confined/keeper.rs`, ADR 11572).
   What crosses is one codec per concern under `crates/viewer-confined/src/protocol/` (ADR 2256).
   A host sends a command or a question; the worker answers with events or an answer, and a frame
   answer carries the page as pixels, as marks or as a window, or names it as the one last sent. What an
   undo would take back is asked in a frame of its own (`crates/viewer-confined/src/protocol/steps.rs`, ADR 11283), and so is
   whether the document allows an operation (`crates/viewer-confined/src/protocol/by_method.rs`, ADR 11597), sent again only where it is another answer (ADR 11639):

   ```mermaid
   flowchart LR
       H[host] -->|command, query| F[frame.rs<br/>header, greeting]
       F --> C[command.rs / query.rs]
       C --> V[viewer in the worker]
       V --> E[event.rs]
       V --> A[answer.rs]
       A --> L[last_sent.rs<br/>sent already?]
       L --> X[changes.rs<br/>which rows differ?]
       L --> M[marks.rs<br/>pixels or marks?]
       M --> P[payload.rs<br/>raster, list, window]
       P --> D[display_list.rs / windowed.rs]
       E -->|events| H
       A -->|answer| H
       W[wire.rs<br/>Writer, Reader] -.- C
       W -.- E
       W -.- A
   ```

6. The frame is presented as layers (`crates/viewer-device/src/renderer.rs`): the medium (the
   window's background, never page white, ADR 0378), the retained pages a stale stand-in is drawn
   from while the exact frame is being made (`crates/viewer-device/src/stale.rs`, ADR 0443), the
   pages, and the window's chrome — the page and the chrome being two textures
   (`crates/render-raster/src/present.rs`).

```mermaid
sequenceDiagram
    participant H as host toolkit<br/>viewer-gtk, viewer-qt, viewer-ui
    participant V as the window's Seat, and its Viewer<br/>viewer-seat/src/lib.rs, viewer-core/src/viewer.rs
    participant M as interpret<br/>pdf-model/src/content.rs
    participant R as rasteriser<br/>render-cpu or render-raster
    participant S as screen

    H->>V: Command (scroll, zoom, open)
    V->>M: interpret_to_draw, or first_read for page one (open.rs, ADRs 1855, 3285)
    M-->>V: DisplayList
    V-->>H: Event::NeedsRender (RenderRequest)
    H->>R: draw the list at the target
    R-->>H: Raster, or a texture
    H->>V: Command::RenderReady (token, Rendered)
    V-->>H: Event::Damage, for a Raster or a Listed page
    H->>S: present on the display's clock
```

**Maintenance note.** Depends on: `crates/viewer-core/src/viewer.rs`, `crates/viewer-seat/src/lib.rs`,
`crates/viewer-seat/src/confined.rs`, `crates/viewer-seat/src/confined/courier.rs`, `crates/viewer-seat/src/confined/keeper.rs`,
ADR 11568, ADR 11569, ADR 11572, ADR 11593, ADR 11597, ADR 11639, ADR 11640, ADR 11641, ADR 11642, ADR 11716, ADR 11717, ADR 11719, ADR 11724, ADR 11808, ADR 11810, `crates/viewer-confined/src/worker/drawing.rs`, `crates/viewer-core/src/elsewhere.rs`, `crates/viewer-host/src/native_window/hearing.rs`,
`crates/viewer-core/src/command.rs`, `crates/viewer-core/src/event.rs`,
`crates/viewer-core/src/layout.rs`, `crates/viewer-core/src/open.rs`, `crates/viewer-core/src/open/pages.rs`,
`crates/viewer-core/src/viewer/layout.rs`, `crates/viewer-core/src/viewer/opening.rs`,
`crates/viewer-core/src/viewer/anticipation.rs`, `crates/viewer-core/src/viewer/authorizing.rs`,
`crates/viewer-host/src/drawing.rs`,
`crates/viewer-host/src/oversize.rs`,
`crates/viewer-gtk/src/host/drawing.rs`, `crates/viewer-qt/src/host/drawing.rs`,
`crates/viewer-device/src/renderer.rs`, `crates/viewer-device/src/stale.rs`,
`crates/render-raster/src/present.rs`, `crates/viewer-ui/src/bin/quorra.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs`,
`crates/viewer-confined/src/lib.rs`, `crates/viewer-confined/src/protocol.rs` with `crates/viewer-confined/src/protocol/`,
`doc/ui-boundary.md`, ADR 2256, ADR 0116, ADR 0391, ADR 0461, ADR 0607,
ADR 1831, ADR 1855, ADR 1892, ADR 2070, ADR 1986, ADR 3285, ADR 8365, ADR 11214, ADR 11241, ADR 11248, ADR 11264, ADR 11283, ADR 11509, ADR 11535, ADR 11536, ADR 11565, ADR 11574 and ADR 11705, `crates/viewer-core/src/pages_reader.rs`, `crates/viewer-host/src/before_the_document.rs`, `crates/viewer-core/src/step_place.rs`, `crates/viewer-core/src/viewer/looking.rs`. Redraw it when another window than GTK's and the Windows one holds the confined side of a `Seat`, when a host stops answering a `Rendered` it answered, when the render thread's
duties move, or when `Command` or `Event` gain a variant on the path from `NeedsRender` to a
present. This is the stage that changed most often, and the one to check first.

## What the walk leaves out

The walk follows a path fill. It does not follow: annotations and form-field appearances
(`crates/pdf-model/src/annotation.rs`, `crates/pdf-model/src/appearance.rs`; §12.5.5 places an
appearance stream by the annotation's `/Rect`), which re-enter at stage 3 as another content
stream; optional content (§8.11), which is decided while stage 3 interprets the content stream
(`crates/pdf-model/src/optional_content.rs`), before a mark is made; shadings and
patterns, which are paints and not colours; the sandbox's seccomp and Landlock layers; the writer
(`crates/pdf-syntax/src/serialize.rs`); signatures; and scripts. Each has a row in
`doc/crate-map.md`, which is the next document to open.

## Keeping this document true

Written for the round that changes the code, not for the one that reads this.

1. **The test is the floor.** `tools/conformance/tests/teaching.rs` reads this file and holds
   every `crates/…`, `raster/…`, `doc/…` and `tools/…` path to a file or directory that exists, every
   `path::name` pair to a file that contains `name`, every pair of a type and a member to a
   member the type states, every `ADR NNNN` to a record in `doc/adr/`, every `§` to a clause of the standard
   and every blockquote to the words of the clause cited before it, every diagram to its
   **Maintenance note**, every stamped stage to its files (item 2), and `doc/HANDOVER.md` and
   `doc/crate-map.md` to a pointer to this file. Run it with `cargo test -p conformance --test teaching`.
2. **The test cannot read a sentence.** A round that moves a function between modules, splits a file
   or changes which rasteriser a window uses reads the Maintenance notes above for the files it
   touched, redraws the diagram and rewrites the sentence beside it **in the present tense, as what
   is** (ADR 1023), not as what changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage of this walk is stamped in
   `doc/teaching/stamps.tsv`, and a change to any file a stage's Maintenance note names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-a-page-lands-on-the-screen.md#Stage n'`.
3. **A new stage or a new rasteriser is a new section** with a diagram and a Maintenance note, in
   the order the walk takes it.
4. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
5. **A bug found while drawing a diagram is reported, not fixed in the same change** (the owner's
   rule for the round that wrote this): the diagram says what the code does, and a bug is a gap
   between that and what the standard says.

## Run it

The running example is a file in the tree, `doc/teaching/fixtures/a-blue-rectangle.pdf`: the five
operators above as the content stream of one US Letter page, with the catalog, the page tree and the
cross-reference table a file needs around them. Stages 1 to 5 draw it on the processor with

```sh
cargo run -p pdf-model --example render_at -- doc/teaching/fixtures/a-blue-rectangle.pdf 1 1 page.png
```

which prints the drawing's size, `612x792`, and writes `page.png`: at scale 1 a point is a pixel, so
the rectangle covers columns 72 to 272 and, with the device's y axis pointing down, rows 92 to 192,
in the blue `0.2 0.4 0.8 rg` names. The example is `crates/pdf-model/examples/render_at.rs`.
