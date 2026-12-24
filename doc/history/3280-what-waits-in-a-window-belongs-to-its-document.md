# 3280 — What waits in a window belongs to the document it was given for

2026-12-24, `pdf-viewer-lane7`, `round-3280` at `1adca38a3`. Builds draft 3278, the fixes of review 3276's C01 to C06.

- **The draft** (ADRs 9993 to 9995). A command, an answer, a save, a report or a chosen file that waited while a worker was replaced or a
  file arrived is done to the document it was given for or is said not done. The 21 GTK tests the draft saw fail were run with workers of other
  builds and without the specifications. With this tree's workers they pass.
- **An action made again** (ADR 10009, the draft's first doubt). A kept markup's press ran with the reader's levels off, so a form reset
  the level had withheld was done after a restart. It runs at the levels it first met. A press held behind a question chose no text,
  and the markup after it is not kept.
- **An embedded document's password** (ADR 10010, the second doubt) no longer replaces the container's.
- **Keys that move the reader** (the third doubt) wait for the document that opens. ADR 9993 says so.
- **3278-L02** (ADR 10011). A caller of the C interface asks which document is in front as its file chooser opens, and names it with the path. The
  Windows application does. Its C# was not compiled here.
- **Qt.** The base did not compile: `refresh` returned nothing where it answers a `bool`. A field typed into is finished with once when its
  page leaves and once when a layer turned off takes every control.
- **Two tests of the confined GTK window** ran scripts against the product's quarter of a second, and failed at a load near 170. They run on
  the clocks ADR 8822 gives the others.
- **Red without its fix.** Each test the draft had not seen fail, and each one new here, failed on its own assertion with the fix taken out.
  The guard on a file chosen through the confined GTK window's own dialogue has no test: nothing here can answer that dialogue.
- **Seen, not changed.** `form::fields` leaves a widget its `Hidden` flag hides among a page's controls, so a window keeps a control over a
  field that a Hide action hid.
- **Not taken.** 3278-L01 is the converter's, and round 3274 has its files. The draft's fourth and fifth doubts stand: the sentence that changes are being made
  again can come just before the one that they were not, and a file carried to the next press stays with the tab.

**Gates.** `final.sh` over the seven crates changed and the three that depend on them: fmt, clippy with its tests, bins, Windows lint, nextest
(3155 passed, `restriction_levels` and `pades_signature_verified_at_open` among them), doc, fuzz check, programs, and the counted rows of
`turn_path` and `launch_path` (no clock) exit 0. Conformance without `records` exited 100 on
`every_stamped_stage_was_read_after_its_files_last_changed` alone. Every stage it names rests on a file the base had already changed since
its stamp, so none is stamped here. `records` was run alone after this paragraph: exit 0.
