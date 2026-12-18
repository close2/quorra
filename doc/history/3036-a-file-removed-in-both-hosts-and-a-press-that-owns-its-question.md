# 3036 — A file removed in both hosts, and a press that owns its question

2026-12-18, `pdf-viewer-lane3`, branch `round-3036` on `main` `8ea5c9497`. ADRs 8493, 8494, 8495
(8496 to 8500 unused); no question. Lane 3, general: round 3028's Left, then the confined window's
hover-wait timeouts as a defect.

- **One list** (ADR 8493): `viewer_host::attaching::names_of` builds the names a removal is chosen
  from out of any `panel::ListedFile`; `detachable` is it over the in-process `Query::Attachments`.
- **The confined GTK window** (ADR 8493): "Remove an attached file…" joins the secondary press's two
  attach entries; `Batch::attachments` asks `Query::Attachments` alone with every exchange while a
  removal is owed, and the answer puts up the in-process dialogue, moved to
  `host::annotating::choose_a_file_to_remove`, or says `NOTHING_TO_DETACH`. The choice is `Edit::Detach`.
- **The window ABI** (ADR 8494): `quorra_window_offer_detach` keeps the list and writes its count,
  `quorra_window_detachable_name` reads one name, `quorra_window_detach(index)` removes one and closes
  the offer. Header, library, interop; entry points 469, signatures 451 (round 3026's
  `quorra_written` rebases onto these). The Windows host gains a "Remove an attached file…" button and
  a `ContentDialog` with a `ComboBox`.
- **Held by** `viewer-gtk` `confined::tests::annotating::an_attached_file_is_removed_through_the_worker_as_in_process`
  and `viewer-ffi` `window::annotating_tests::an_attached_file_is_removed_through_the_window_as_in_process`,
  each against an in-process viewer given the same edits.
- **The timeouts** (ADR 8495): the clerk's failure (r3032c) ran the test before 3028's `hovered`.
  Census of the confined waits after a hover or press: the hover helpers retell their point, and two
  waits still read the display's pointer, which a leave clears. A press waiting for its answer was
  asked about through `self.pointer` — now `asked_point` asks the press's own point; the move test's
  wait after Delete read `window.pointer` — now it waits for its own exchange (`filling::settled`).
  Both, planted with `left()`, hung at 120 s, the clerk's signature; held by `arranging::a_waiting_
  press_is_answered_after_the_display_takes_the_pointer_away`. Eight busy loops pinned with the tests
  (`taskset -c 7`, 3 × 18) and a probe of every viewport change found nothing more.
- **Ledger**: §7.11.4 stays `implemented`, gaining both tests and a sentence. **Teaching**: the text
  walk's stages 3 and 5 re-read, unchanged, stamped.
- **Unverified on Windows**: the XAML and the dialogue (`dotnet-check` compiles the C#); **Left**: a
  person on Windows to see it.

**Gates.** `final.sh` (`-p viewer-host -p viewer-gtk -p viewer-ffi -p viewer-qt -p viewer-ui
-p viewer-accessibility -p viewer-confined -p viewer-device`; fuzz; dotnet), the second run on the final
source (the first found three C# imports without `StringMarshalling.Utf8`), stamps equal: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (1581 of 1581; audit-diff failed 0, expected 0),
rustdoc 0, conformance 100 (558 of 559: this paragraph's placeholder), fuzz 0, dotnet 0.
Conformance alone was rerun on the record after this paragraph.
