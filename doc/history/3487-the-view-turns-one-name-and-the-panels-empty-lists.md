# 3487 — The view turns, one command has one name, and an empty list says why

2026-12-29, `pdf-viewer-lane5`, `round-3487` on the train that holds the right-click menu and the Windows window's ribbon. Beside it 3484 made the line above the page and 3486 the settings file.

- **Rotate View** ▸ Left, Right, As in the File, in every window that takes its commands from the table. It turns what is seen and never the file. The quarters are added to the page's `/Rotate` in the one place the viewer builds a page, so marking, searching, links,
  fields, comments, destinations and two pages side by side follow; printing does not turn. ADR 11248, `crates/viewer-core/tests/turned_view.rs`.
- **One name.** A test holds the five maps in `doc/products/` and the strings of the windows to the table. It found retired words and commands written in another way in dialogues, notes and maps, and they are mended. *Hold a Thing* is *Move or Resize*, as 3484 has it. ADR 11249, `crates/viewer-host/tests/one_name.rs`.
- **The panel.** The order was right already. An empty list is dimmed in its place and says why; Enter in a list goes there and gives the keyboard to the page; the own-drawn window's list takes the keyboard at all for the first time. Nothing is read to learn whether a list is empty. ADR 11250.
- **Left.** The Windows window's C interface has no word yet for an empty list's reason, for Enter, nor for the turn in a stated view. The sentence about the turned view goes to the line above the page once both are joined.

**Gates.** On this worktree, the eight crates of the viewer. Their tests: 3654 run, 3649 passed; the five were a seed script without the new byte, two expectations of the new lines, a test of the panel's ink and a menu test that had to
close its first menu, all mended. After the rename 3384 without the C interface's: 3380 passed; three were the rename's own places and one had met a converter's worker built from older sources and passes with it built. The mended ones and all of
`viewer-host`: 1005 passed. Clippy with every target, rustdoc, formatting and the Windows lint exit 0. Conformance: 612 run, 609 passed; two of the three are the joined train's own (`repair_corpus` has no line in two lists), and one the
teaching stamps: ten stages were read again and stamped here, three wait for the join because others changed their files too.
`launch_path` without its clocks: 48 counted figures, 46 inside their bands. The two outside are the first frame's instructions of `PDF20_AN001-BPC` and `xfa_filled_imm1344e`, both below their bands, as the joined train already has them (Q2949); no band moves. Not run: `turn_path`, `confined_path`, the other walks, and a look at a real window.
