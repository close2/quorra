# 3017 — One title that says every state, and a link read off the loop thread

An audit round, lane 6: queue Q046 (review 2394 U01-U04, review 2396 I02-I04). All seven still held on main.

- **U01, U02, U03** (ADR 8341): `quorra`'s title has one composer, `title::composed`, carrying the unsaved mark,
  Table 147's `/DisplayDocTitle` name, the caption, the drawing notes and `Query::Reports`' incomplete count;
  `retitle_incomplete` is gone. A window on the processor's surface titles `NO_DEVICE_TITLE` (ADR 3984), `--cpu`
  included as in the toolkit windows, and `quorra-confined` does the same from `Presentation::Software`. A frame
  neither lane drew (`Landed::refused`) is titled "this page could not be drawn", not "drawn on the processor".
  `bring_up.rs` is unchanged, so `launch_path` was not run. Tests `quorra` `title::tests::*` (four).
- **U04** (ADR 8342), partly: `loading::may_turn` takes `Activate`, `Find` and `History`, each a turn where it
  turned the page (`turns_whatever_it_meets` is `GoTo` alone), in `quorra` and the toolkit windows. A scroll, zoom or
  resize uncovering an unread page beside an interpreted one still reads in place: `read_out` hands out only the
  page the view stands at, a `viewer-core` change. `GoTo`'s path is unchanged, so `turn_path` was not run. Test
  `viewer-host` `loading::tests::a_link_to_an_unread_page_hands_its_read_out`.
- **I02, I03, I04** (ADR 8343): the Windows host reads each owed record under its own catch (a refused one is said as
  a `SAID` record) and acts on each under its own `Guard`; `Guard` says any exception with its type, and
  `App.UnhandledException` says what escapes and keeps the window. Read-only controls follow ADR 8273's reading of
  §12.7.4.1 Table 227 bit 1: no pointer, focus kept, the keyboard's change put back with nothing sent; bit 2 reaches
  UI Automation. No C# builds here: CI's `build (Windows)` job is its only build.
- Ledger: §12.3.2, §12.6.4.2, §12.7.4, §12.7.4.1 `implemented`, §12.2 `departed`, unchanged.

**Gates.** `final.sh` on the final source (stamps equal at start and end), -p set viewer-accessibility, viewer-confined,
viewer-device, viewer-ffi, viewer-gtk, viewer-host, viewer-qt, viewer-ui: fmt 0, clippy 0, bins 0, windows 0, nextest
0 (1564 passed, 9 skipped; audit-diff: failed 0, expected 0), doc 0, fuzz 0. conf 100: this paragraph's placeholder
alone (558 of 559 passed); conformance rerun on it: exit 0, 559 passed.

Re-read whole and stamped, unchanged: the page walk's stage 7, the form walk's 2 and 6, the text walk's 5, the
signature walk's 5.

**Left.** U04's scroll/zoom/resize half (`viewer-core` `read_out`); Q045's AccessKit live announcement and
viewer-qt's twins of H02, H04 and H10; review 2394's U05-U11 and review 2396's I05-I07.
