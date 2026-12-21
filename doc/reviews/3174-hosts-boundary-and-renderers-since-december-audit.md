# Review 3174 — the hosts, the boundaries and the renderers, as written since 2026-12-04

2026-12-21. A read-only audit of what was written since `792ec57c3` (2026-12-04) in the parts review
3170 left unread: `pdf-model`'s `pdfua/`, `pdf-script` and `pdf-script-worker`, `viewer-ffi` against
its header, `windows-sandbox` and `windows-projection`, `print-job`, `viewer-gtk`, the rest of
`render-cpu` and `render-raster`, `viewer-accessibility` and `pdf-media-worker`. It audits main at
`a7599dc94`, and was worked in the worktree `pdf-viewer-audit3174`. Nothing was built or run. Each
finding is evidence from reading the code, and each names the failing test a fix round writes first.

Findings:
[`3174-hosts-boundary-and-renderers-since-december-audit/findings.json`](3174-hosts-boundary-and-renderers-since-december-audit/findings.json),
`3174-H01` to `H25`: **25 findings: 1 high, 12 medium, 12 low.**

## The question

Can a person's work be lost, or a window say something untrue? Is each value that crosses a process
or a language boundary checked where it is received, and is memory freed once and on the right thread?
Does one kind of host drop what another handles? Can recursion, or a product of counts a file states,
run in the person's own process? And what did each repair since December break or leave?

## Where the findings gather

- **The confined tabs of `quorra-gtk`** hold the high one and six of the others (H01 to H05, H14, and
  H06's second half). `quorra-confined` was given each of these repairs; the GTK window that drives the
  same worker was not. It keeps no copy of a file it supplied, shows no unsaved mark, and closes
  without telling its print job or its media window.
- **No window that runs the viewer in its own process asks before unsaved edits are closed** (H13):
  `quorra`, `quorra-gtk`, `quorra-qt` and the Windows host. The title's mark is the only sign.
- **Two repairs stopped one route short.** ADR 9053 made the numbers of a scroll and a zoom finite and
  left `quorra_set_view` (H25). ADR 9030 wrote U+0000 out of the C ABI's strings and left GTK's (H23).
- **The XPS writer** has six: a retry that keeps the first attempt's resources (H09), a mask outside
  the band budget (H10), and four smaller ones.
- **The accessibility tree** is where a product of a file's counts still reaches the person's process
  (H12, H19).

## The findings

| id | severity | what |
|---|---|---|
| H01 | high | In a GTK confined tab, the password typed for an encrypted file a link named is sent with the tab's own file. That file is opened again from its first state under the other's name, and the edits made to it are gone. |
| H02 | medium | The name of a linked file is taken before the worker has opened it. A link that fails leaves it standing, and the next open renames the tab and redirects its save. |
| H03 | medium | Both confined windows end the tab on any `OpenFailed`, also one for a linked file while a document is open and edited. |
| H04 | medium | A GTK confined window shows no unsaved mark, and says nothing when a tab, the window or an abort drops edits. |
| H05 | medium | Closing a confined tab or window during a print leaves GTK's print operation waiting for ever. |
| H06 | medium | The page counts a worker sends for a print are used unchecked. One value aborts the window and every tab in it. |
| H07 | medium | A script's edits past the 4096th are dropped with nothing said, while the script reads them back as made. |
| H08 | medium | A trigger that waits behind a script's question runs afterwards on the fields as they were before the answer. |
| H09 | medium | An XPS page written again with its largest meshes as rasters keeps the first attempt's resources, so keys are stated twice. |
| H10 | medium | A luminosity mask is drawn for an XPS page at its whole device extent, outside the job's band budget. |
| H11 | medium | The PDF/UA-2 check of an annotation's /Contents against /Alt compares bytes and not text, so a conforming file is called a breach. |
| H12 | medium | The headers of a table's cells are a product of two counts of the file, joined into each cell's description in the window's process. |
| H13 | medium | Every in-process window drops unsaved edits at a tab's or the window's close without asking or saying so, a tab behind the front one included. |
| H14 | low | A clip's floating or full-screen window outlives its confined tab. |
| H15 | low | A radial shading whose circles touch from inside is written as a brush that cannot state it. |
| H16 | low | `quorra.h` does not say that two `quad` arguments take eight floats. |
| H17 | low | `set_duplex(0)` forces one-sided printing, where the header says 0 gives the setting back. |
| H18 | low | A read of zero bytes with a null buffer answers "buffer too small" for ever. |
| H19 | low | A page's text costs the square of its changes of language when the accessibility tree is built. |
| H20 | low | A large fan-shaped mesh costs the square of its triangles in the XPS writer. |
| H21 | low | A font's `cmap` past 8189 characters overflows its 16-bit length. What a printer driver does with it was not seen. |
| H22 | low | On a sheet of several pages, a page with many meshes goes to the printer whole as a raster, its text with it. |
| H23 | low | Text holding U+0000 reaches GTK as it is. A field is shown cut or empty, and an edit then loses the rest. GTK's part is read from its contract. |
| H24 | low | A note's editor in GTK and Qt keeps the typed words after an undo from the menu, and the next key writes them back. |
| H25 | low | `quorra_set_view` takes a scroll that is not a number, and the page stays off the screen. |

## What holds

- **`pdfua/`.** Clause 7.2's Table 5 is held as data, and Annex L's Table L.2 is its PDF 2.0 half. The walks are bounded
  by nodes and by work, and every shared child is entered once.
- **The script engine.** What a script may reach is this document's fields and this viewer's state.
  Time, memory and depth are bounded on the engine's side, and the worker's answers are decoded under
  a length each.
- **The C ABI's pointers.** Every entry point read checks for null, takes enumerations through
  `from_code`, and hands out boxes that one named function frees. A consumed handle is taken only
  after every refusal.
- **`windows-sandbox` and `windows-projection`**, read whole: tokens, job limits and handle lists are
  set before the worker runs, and lengths are checked before a view is made.
- **`pdf-media-worker`**: sample tables, picture sizes and access units are bounded before they are
  allocated.
- **The two rasterisers.** The boundary placed again for a repeated mark (ADR 7949) is always found
  under the non-zero rule, so its key owes no fill rule. The plan of rays over `area/union.rs`
  counts an edge once, by its extent or by its ends, and never both. No mark was found to which the
  two lanes give two answers beyond what their records state.

## Alarms that did not stand

- Requests a GTK confined tab does not serve (`Submit`, `RecipientRequired`): a gap `doc/todo/15`
  already states.
- The accessibility tree stale after a scroll, and focus always at the root: 2325-Y01 and Y03, open.
- A tray's name unescaped in the PrintTicket: a driver's qualified name cannot hold markup.
- JPEG verdicts and profile parts kept by address: every page is held for the whole job, and a reused
  address can only answer that there is no codestream.
- A paused clip spending the worker's wall budget: the clock stops while the host holds a picture
  (ADR 3902).
- `/Headers` that name each other: the walk's `seen` ends it.
- A font family name in a note's markup: `popup::family` admits letters, digits, spaces,
  hyphens and underscores only, and the text is escaped.
- A leader drawn over a wide gap: `MOST_CYCLES` bounds it.
- A second script question replacing the first one's window: the first is modal, and no route to a
  second was found.
- `quorra_viewer_new` with a scale that is not finite: the core takes 1.0.

## What was read, and what was not

Read by the auditor against the clause text and the header, whole unless said:

- `pdf-model`: `pdfua/` but its tests and the end of `containment/table.rs`.
- `pdf-script`: the engine's `guard`, `jobs`, `requests`, `mod`, `xfa`, `members`, `util`,
  `annotations`, most of `choices` and `pages`, and the changes of the bridge and the wire. `pdf-script-worker`: `client`, `worker`, `worker/form`,
  `form_wire/refusal`.
- `viewer-ffi`: `abi/{commands,rendering,layouts,queries}`, most of `abi/{window_calls,popup_reads,panel_reads,collection_reads}`,
  parts of `abi/{print_job,page_reads,event_stream}`, the changes of the rest, and the header in part.
- `windows-sandbox`, `windows-projection`.
- `print-job`: `gdi`, `ticket`, `sheet`, `check`, `xgc`, `capabilities`, `jpeg`, part of `image`; in
  `xps/`, `write`, `mesh`, `classify`, `runs`, `figures`, `font`'s writer, `markup`, `native`, `tiles`,
  `names`, `passthrough`, `zip`, `gradient`, most of `read`.
- `viewer-gtk`: most of `confined.rs`; `confined/{tabs,files,asking,saving,courier,archiving,filling,annotating,media,printing,speaking,panels}`
  and most of `heard`; `host/{tabs,react,forms,pictures,questions,notes,rich_text,panels,annotating,printing}`,
  `host/{requests,sounds,typing,presentation,archiving,fresh_copy,opening,preferences,find,restrictions}`,
  `access`, `tree`, `pages`, most of `host/input` and `controls`, the first halves of `host/{media_window,window,observation}`.
- `viewer-accessibility`: `reading`, `tree`, `role`, part of `bridge`; beside it, the parts of
  `viewer-core` it reads.
- `pdf-media-worker`: `wire`, `client`, `client/video`, `mp4`, `aac`, `sound`, `video`, `vui`, most of
  `worker` and `wave`.
- `render-cpu`: `area/placed`, `scan/{surface_edge,hairline_edge}`, and the changes of `area/union`,
  `blend`, `buffer`, `encode`, `live_surfaces`, `fill`, `shading`, `soft_mask`, `stroke`, `strips`,
  `mask_cache` and part of `surface`. `render-raster`: the changes of `lib`, `tiles`, `finish`,
  `present`, `cache`, `video`, `stroke` and `scene/`.

Four subagent sweeps ran over the same crates. A lead is filed only where the code behind it was read
again here.

**Not read**, and no claim is made of it: `pdf-script`'s `bookmarks`, the ends of `choices` and
`pages`, and the unchanged parts of `bridge` and `window`; `viewer-gtk`'s `host/commands` whole, most
of `host/stand_in`, and the ends of `host/{window,media_window,observation}`; the end of
`abi/window_calls`, most of `kinds.rs` and the unchanged parts of `window.rs` and `session.rs`; the end
of `xps/read`; the unchanged code of both rasterisers. ECMA-388 is not held in the tree, so its sections
are cited as the code cites them.

## Fix groups, in order

1. **G1-gtk-confined-files** (H01, H02, H03, H04, H05, H14): `viewer-gtk/src/confined.rs`,
   `confined/{files,tabs,printing,pages,saving}.rs`; `viewer-ui/src/bin/quorra-confined/events.rs`
   for H03. 3170-C16 belongs in the same change as H01.
2. **G6-worker-counts** (H06): `viewer-confined/src/protocol/event.rs`,
   `viewer-gtk/src/confined/printing.rs`. It shares that last file with G1, so it goes with G1 or after.
3. **G2-script-edits-and-queue** (H07, H08): `pdf-script/src/engine/{mod,members,window,bridge}.rs`,
   `pdf-script-worker/src/client.rs`.
4. **G3-xps-writer** (H09, H10, H15, H20, H21, H22): `print-job/src/xps/{write,gradient,mesh,classify,font}.rs`.
   H09 and H22 are in one function.
5. **G5-pdfua-alt** (H11): `pdf-model/src/pdfua/annotation_semantics.rs`.
6. **G7-accessibility-products** (H12, H19): `pdf-model/src/structure.rs`,
   `viewer-core/src/{accessibility.rs,viewer/geometry.rs}`, `viewer-accessibility/src/tree.rs`.
7. **G4-c-abi** (H16, H17, H18, H25): `viewer-ffi/include/quorra.h`,
   `viewer-ffi/src/abi/{print_job,event_stream,page_reads,queries}.rs`,
   `viewer-core/src/viewer/layout.rs`.
8. **G8-gtk-text** (H23): `viewer-gtk/src/controls.rs` and one shared function.
9. **G9-note-editor** (H24): `viewer-gtk/src/host/notes.rs`, `viewer-qt/cpp/window.cpp`.
10. **G10-close-with-unsaved-edits** (H13): `viewer-host/src/{documents,native_window}.rs`,
    `viewer-ui/src/bin/quorra/{app,window}.rs`, `viewer-gtk/src/host/{tabs,sounds}.rs`,
    `viewer-qt/src/host/tabs.rs`, `viewer-qt/cpp/window.cpp`, `viewer-ffi/src/window.rs` and
    `window/owed.rs`, `viewer-ffi/include/quorra.h`, `hosts/windows/Quorra.App/MainWindow.xaml.cs`.
    After 3170's G7, whose C02 and C10 make the mark true, and after G4 and G9, which share a file.

Every group but G6 and G10 can run beside every other.
