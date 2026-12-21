# Review 3170 — the reading core, the saved file, the confined boundary and the hosts, as written since 2026-12-04

2026-12-21. A read-only audit of what was written since `792ec57c3` (2026-12-04) in `pdf-syntax`,
`pdf-model` without its XFA module, `pdf-render`, `render-cpu`, `render-raster`, `pdf-colour`,
`pdf-signature`, `pdf-sandbox`, the `viewer-*` crates and `print-windows`. It audits main at
`a7599dc94`, and was worked in the worktree `pdf-viewer-audit3170`. Nothing was built or run. Each
finding is evidence from reading the code, and each names the failing test a fix round writes first.

Findings:
[`3170-reading-core-since-december-audit/findings.json`](3170-reading-core-since-december-audit/findings.json),
`3170-C01` to `C22`: **22 findings: 7 high, 12 medium, 3 low.** Where one fits a shape of review
2498, its `kind` names that shape.

## The question

Much of what changed in this span is the repair of earlier audits. So the first question was whether
a repair brought a defect of its own: a second reading of one rule, a case no longer handled, a cost
on the launch path, or a bound that cuts silently. The others were whether each changed function does
what its cited clause says for every input the sentence covers; whether a value that crosses a
process boundary is checked where it arrives; and whether §7.5.6's update only appends, a second save
after a first included. The order was the reading of a page, the saved file, the confined boundary,
the hosts.

## Three repairs brought a defect of their own

- **C03.** ADR 5686 shares a function that one tree names twice. The budget now counts the edges of
  a graph, and five walks still expand the graph as a tree.
- **C11.** ADR 7485 made the cross-reference index lazy. Past the entry budget, each further section
  recounts every section before it.
- **C22.** ADR 5687 decodes a profile no further than its bound. The refusal it gets back is dropped,
  so the bound ADR 5958 made loud is silent again for a filtered profile.

## The hairline sweep under Miri

`pdf-render`'s sweep (`collapsed.rs`) stands still for over an hour under Miri. **A page cannot reach
that cost.** The sweep is n log n in the edges of one path, and correct as read. ADR 9190 records
120 000 rules at 0.6 s in the test build. The hour is one test,
`a_grid_of_many_hairline_rules_is_one_fill_and_decided_in_a_sweep`: it runs those 120 000 rules under
Miri's interpreter and asserts five seconds on a clock, and carries no `miri` attribute where heavy
tests beside it do. Round 3165 has the fix.

A page asks for a clip's region once for each clip in `render-raster`, which keeps the answer, and
when a mask is built in `render-cpu`, behind the mask cache. `render-gpu`, the comparison backend,
asks each time a clip layer is pushed (`scene.rs`, about :1560) and keeps nothing; that is a cost
of the comparison and is not filed.

The shape the witness was suspected of, a whole pass repeated for each part, does stand elsewhere: in
C03, C11 and C15.

## The findings

| id | severity | shape | one line |
|---|---|---|---|
| C01 | high | two numberings | A save with a filed attachment and an added annotation can write two objects under one number, and the attachment is lost with nothing said. |
| C02 | high | position for state | Save, undo, then another edit: the document says it is saved, and closing it loses the edit with no question. |
| C03 | high | R01 | A shared function graph is walked as a tree: a few kilobytes hold a page's drawing for ever. |
| C04 | high | unbounded recursion | A text field whose /V array holds itself overflows the stack while the page is drawn. |
| C05 | high | R01 | A /Templates name tree that lists itself twice is entered 2^64 times when a signed revision is compared. |
| C06 | high | silent loss | A confined worker's death drops the unsaved edits, and the window goes on claiming them. |
| C07 | high | unhandled case | A sheet that comes back only `converted` is read as not drawn, and cancels the whole print. |
| C08 | medium | key too short | The face embedded for one field is reused for another field's codes, so its widths disagree and the file still claims PDF/UA. |
| C09 | medium | indirect read as direct | An appended template page's fields keep the original's widgets where /Kids is a reference. |
| C10 | medium | uncounted change | Imported field values, which a save writes, do not set the unsaved mark. |
| C11 | medium | R07 | Past the cross-reference entry budget, every later section recounts all the earlier ones, at open. |
| C12 | medium | unbounded recursion | A submitted value whose array holds itself overflows the stack. |
| C13 | medium | recursion as deep as a name | A field name of a hundred thousand full stops overflows the stack on an FDF submission. |
| C14 | medium | unbounded recursion | Moving an ink annotation whose /InkList holds itself overflows the stack. |
| C15 | medium | R07 | Deleting the first note of a long reply chain costs in the order of N^4 comparisons. |
| C16 | medium | stale state | After a link replaces the document, a GTK confined tab refuses every save. |
| C17 | medium | false ending | "Nothing was sent" is said of a job the printer accepted. |
| C18 | medium | partial success | IPP's "ignored or substituted" answers are reported as whole successes. |
| C19 | medium | unchecked across the boundary | The Windows broker believes the length a DEVMODE from the confined worker states of itself. |
| C20 | low | unasked message | A GTK confined tab takes an `Event::Saved` nobody asked for. |
| C21 | low | slot not returned | Script runners are not released when a document closes, so the sixty-fifth is refused. |
| C22 | low | R10 | A filtered ICC profile past 16 MiB falls to /Alternate with no cut recorded. |

## What holds

- **The saved file appends.** `ViewState::save` builds one update against the original document, and
  a second save after a first builds the whole update again, so the producer's bytes stand and the
  second save holds. C01 is a collision inside one update, and C02 is the mark and not the bytes. The free list of a deletion
  (`free_list_entries`) is §7.5.4's.
- The cross-reference readings: hybrid order, free entries, `/Size`, the fixed-width entries. The
  `endstream` index answers as the search it replaced. A stray value where a key belongs is skipped
  whole, and a reference past §7.5.4's range reads as null.
- The filters: the PNG predictor's short last row, the pump's budget, the `Crypt` bounds.
- The image routes: one byte a sample is written only where its expansion is the four bytes the other
  route writes; the window of a large raster keeps every sample the page's boundary can show, and the
  sandbox's window is checked on the parent's side.
- `render-cpu`: the aliased converter follows §10.7.4's half-open squares and refuses a path past its
  edge budget; group windows, buffer reuse and the press ending.
- An import that replaces an annotation of the same /NM decides before it changes anything.
- The confined protocol's decoders, as far as read, check lengths and ranges where they arrive.
- The Windows printer refuses a job Table 22 bit 12 would limit, at `on`. That is ADR 4569's
  decision and is not a finding.

## What was read, and what was not

Read by the auditor, whole or as the change since the base, against the clause text:

- `pdf-syntax`: `xref.rs`; the changes of `tree.rs`, `crypt.rs`, `document.rs`, `serialize.rs`,
  `file.rs`, `filter.rs`, `parser.rs`, most of `write.rs`, the first part of `linearize.rs`.
- `pdf-colour`: `function.rs`, `colour.rs`, `colour/parsing.rs`, `colour/separation.rs`, most of
  `icc.rs`, `mesh.rs`, most of `shading.rs`.
- `pdf-model`: `image/` (`dispatch`, `mask`, `reduced`, `unpack`, `layout`, `combine`, `ccitt`,
  `jbig2`, `dct`, `soft_mask`, most of `visible`), `content.rs`, `content/{resident,skipped,survey}.rs`, most of `content/reader.rs` and
  `text/show.rs`, `appearance.rs`, `popup.rs`, `forms_data.rs`, most of `view/writing.rs`,
  `view/writing/{template_widgets,shipped_faces}.rs`, `view/comments.rs`, `view/markup.rs`; parts of
  `submission.rs`, `variable_text.rs` and `view/attachments.rs`.
- `pdf-render`: `collapsed.rs`, `paint.rs`, `repeat.rs`, the first part of `shading.rs`.
- `render-cpu`: `groups.rs`, `area.rs`, `area/placed.rs`, `composited.rs`, `scan/aliased.rs`,
  `press.rs`, `image.rs`, `lib.rs`, most of `scan.rs`, the first parts of `area/union.rs`,
  `soft_mask.rs` and `scan/hairline_edge.rs`, part of `mask_cache.rs`.
  `render-raster`: `scene/`.
- `pdf-sandbox`: `decode.rs`, `lockdown.rs`, `protocol.rs`, the first part of `region.rs`.
  `pdf-signature`: parts of `revision.rs`.
- `viewer-core`: `viewer.rs`, `interact.rs`, `open.rs`, `open/{edits,destinations,fragments}.rs`,
  `viewer/{editing,outcomes,pointer,authorizing}.rs`, the first part of `notes.rs`.
- `pdf-script`: the wire (`wire.rs`, `request.rs`) alone.
- The hosts: the print route, sheet drawing and spool, the script runners, the DEVMODE code, and the
  parts the findings name.

Four Sonnet sweeps covered the confined boundary, the GTK, Qt and C hosts, printing, and recursion
over a file's arrays. The code behind each filed lead was read again; C20 rests in part on the sweep
for the count `quorra-confined` keeps.

**Not read**, and no claim is made of it:

- `pdf-syntax`: `shared_bytes.rs`, `lexer.rs`, most of `document/`. `pdf-colour`: the
  end of `shading.rs`, `colour/{conversion,device_cmyk}.rs`.
- `pdf-model`: `xmp.rs`, `page_tree_edit.rs`, `measurement.rs`, `geospatial`, `restriction.rs`, all of
  `pdfua/`, `image/jpx.rs`.
- `render-cpu`: `scan/surface_edge.rs`, most of `scan/hairline_edge.rs`, `blend.rs`, `encode.rs`,
  `stroke.rs`, `strips.rs`. `render-raster` outside `scene/`.
- `pdf-sandbox`: `jpeg.rs`, `windows_start.rs`. `pdf-script*` but for the wire.
- `viewer-core`: `select.rs`, `accessibility.rs`, and the rest of `open/` and `viewer/`.
- The hosts: most of `viewer-gtk`'s `host/` and `confined/`, most of `viewer-ffi`, the Windows
  sandbox, `print-windows/abi/confine.rs`, most of `print-job`.

The reading stopped in the hosts. `pdfua/`, the script engine, the GTK
host and the rest of `render-cpu` are the largest unread parts, and a next audit of this span starts there.

## Not re-filed

Findings of the reviews already open in the audit queue were not filed again, among them 2478's and
2038's on `clip_region`, 2466's on the held lists, and 2501-I09, beside which a C caller's array fit
was seen. 2495-L02 is closed; C03 is what its repair opened.

## Fix groups, in order

No file is in two groups, so the groups can run beside each other.

1. **G1-the-saved-file**: C01, C08, C09. `pdf-model/src/view/writing.rs`,
   `view/writing/{shipped_faces,template_widgets}.rs`, `view.rs`.
2. **G7-the-unsaved-mark**: C02, C10. `viewer-core/src/open.rs`, `open/edits.rs`, `interact.rs`,
   `viewer/outcomes.rs`.
3. **G2b-function-trees**: C03, C22. `pdf-colour/src/function.rs`, `colour/parsing.rs`, `icc.rs`.
4. **G2-recursion-over-a-files-arrays**: C04, C05, C12, C13, C14, C15.
   `pdf-model/src/{variable_text,submission}.rs`, `view/comments.rs`,
   `pdf-signature/src/revision.rs`.
5. **G4-the-confined-windows**: C06, C16, C20, C21. `viewer-gtk/src/confined.rs` and
   `confined/{files,saving}.rs`, `viewer-ui/src/bin/quorra-confined/`,
   `viewer-confined/src/{window_runners,relay}.rs`. C06's second half waits on Q2670.
6. **G5-the-print-route**: C07, C17, C18. `viewer-host/src/{print_route,print_submission}.rs`.
7. **G3-the-open**: C11. `pdf-syntax/src/xref.rs`.
8. **G6-windows-print**: C19. `print-windows/src/abi/gdi.rs`, `confined/mod.rs`.

## Questions

Q2670 asks whether a confined window keeps the log of a person's edits and sends it to the new worker
after a death, or only says that they are lost.
