# 3427 — A font once, a structure's objects by their place, and a coarse picture first

2026-12-27, `pdf-viewer-lane3`, `round-3427` at `381025006`. Three items, each with its red test first.

- **3423-C04, 3405-N01** (ADR 10662). A font stated directly in `/Resources` is loaded once a page. An outline its font has no room for is
  held once by the page that shows it, and every outline a list holds is charged once. `glyphs_held_once.rs`: six of seven tests failed on the
  base, the seventh is the control.
- **3364-N02** (ADR 10663). The structure reader follows references by `Document::place_of`. `structure_named_through_links.rs`: both tests failed
  on the base.
- **A2842** (ADRs 10664, 10665). A window shows a page with a slow JPEG 2000 picture at a coarser level of its codestream, and then the page.
  `first_looks.rs` and `first_look.rs` name what the base did not have, so they do not compile there.
- **Found on the way.** A first look and the page are asked for under one ink, and three stores took one ink for one picture: the coarse frame would
  have stood in for the page from then on. And a window of the C interface whose caller never says that it rests kept page one coarse; its test failed
  until a launch handed the page's own read out.
- **Refuted.** That a codestream decodes at a coarser level and is refused whole: the decoder is lenient, and none was made that does.
- **Left.** The confined windows and the bare session of the C interface show a page once, whole. Their files were with other rounds, and the worker's
  protocol has one answer to one request.
- **Question.** None; Q2922 is unused.

**Measured.** Lists of 3 443 first pages before and after: none refused, no command count moved, the largest is 34.15 MiB both times.
The instructions a turn executes, before and after, are in ADR 10662: a page of text costs less, `bug1743245.pdf` 0.3 % more.

**Gates.** On the final tree: `cargo clippy --tests` of `pdf-model`, `pdf-render` and `pdf-font` clean; `nextest` of those and `viewer-core`,
6 568 passed. `conformance` is red in `repair_census` (`encryption.rs`), the teaching stamps of other stages, `records` (eight older records) and `xfa_form_boundary`, none of
them this round's. Before the last change to the glyph path, on the whole tree: `raster_golden`, the corpus gate, `drawn_while_read`,
`jpeg2000`, the Windows lint of this round's crates and 13 357 of 13 360 tests passed; of the three, two pass alone and
`a_c_program_drives_a_window_one_call_per_thing` is red in two other rounds.

**Not run.** `turn_path` on the final tree, because another account held the device: its counted rows were taken by callgrind without the gate.
By them page 101 of ISO 32000-2 and `issue19802.pdf` lie under their bands' floors, and `bug1743245.pdf` lies a few tens of thousand instructions
above its band's top. `launch_path` was last run before that change, with four first frames above their bands (`PDF20_AN001-BPC.pdf`,
`bug1815476.pdf`, `xfa_filled_imm1344e.pdf`, `opt_demo.pdf`), and not since. The oracle, selection, accessibility and text walks were not run. No band was
moved. The train runs all of them.
