# 3315 — Undo, keys, the focus and assistive technology, built and gated

2026-12-25, `pdf-viewer-lane7`, `round-3315` at `0ba6e49bb`. The draft of rounds 3301 and 3310, which mends the ten findings of review 3298 and the
twelve of review 3308, joined with rounds 3297 and 3302.

- **What the draft does** (ADRs 10106 to 10112, 10146 to 10148). What a person's answer lets a script do is kept with the act that asked, so an undo
  after it takes back what was done and a redo still has its work. A box turned is one edit, `Edit::Turn`: the reader's level is asked once, a "no" runs
  no action, and one undo takes both back. A widget activated is pressed and released. The focus leaves what is hidden and is asked where nothing covers
  it. A full field reads line breaks as a window does. A scanned page's raster excuses only the characters it holds.
- **How it meets an added page** (ADR 10166). A page brought from another file takes object numbers, so it stays a step that gives up what was undone
  (ADR 10082). An answer that adds no page is put in before an undone one and gives nothing up. The test imports a template, types in its field, undoes
  twice, is answered, and redoes twice.
- **Two values a window lost, found and mended.** In GTK's confined window a box ticked while a batch was out was taken back by the batch's answer, or
  sent to the file that had replaced its own. The window asked "is this a field's value" by the old name alone.
- **A page read ahead of a tick.** A box's action may show an unread page; a tick is now among the commands whose page is read off the window's thread.
- **Review 3318's findings, of this tree, mended in it.** A mouse click on a box in GTK's two windows and in Qt ran its action twice: the control's
  edit and the page's press and release. It is the one edit now, and carries where the click was (ADR 10147). In `quorra` a "yes" turned a box and
  ran nothing, since the release behind the card never reached the core. An assistive technology's click was two steps of undo and is one. An undo
  that takes back only a reset is not made again after a worker died; the viewer says so with `Event::PassedNoEdit` (ADR 10167). A box whose action
  asks about something else is still kept. A script's question goes with its runner, and U+2029 is one character as a full field counts.
- **A test that counted the wrong thing.** `script_keystrokes.rs` expected no keystroke between the typing and a choice made in another field. The choice
  ends the typing, whose commit is Table 199's `/K` once more. Round 3310 came to the same line.
- **Seen red.** Each new test fails with its own fix taken out: 3310 showed most, and this round the ones it had only compiled or seen green, the
  added page's, the hybrid form's pointer events, the scripts allowed after an undo, GTK's two and every one for review 3318.
- **Every front end sends the turned box**: `quorra`, GTK in both windows, Qt, the C interface and its header, and the C# host through the window's own
  call. `quorra-confined` turns a box by pressing it on the page, so it sends a value and a pointer as before.
- **What stays.** With the mouse, a click on the page's own box is a value and a release, so it is still two undo steps in `quorra`. A turned box kept for a worker that died is
  given back as its value; its action is not run twice.
- **The teaching walks.** Stages 2 and 3 of the form walk were corrected where this work made them incomplete. No stage is stale by these files alone, so
  none is stamped. Stale through several rounds: the form walk's 1 to 6, the page's 1, 2, 3 and 7, the signature's, the text's, the glyph's 1, 3 and 4,
  and all of PDF/A.

**Gates.** `fmt`, `clippy`, the Windows lint, the rustdoc, the engine's tests, the fuzz targets and the C# build: 0. The touched packages: 11123 of 11125.
The two that failed said that an undo with nothing to undo answers nothing; it now answers `Event::PassedNoEdit`. They were corrected after the chain
and `viewer-core` run again whole, green, with `fmt` and its `clippy`. The conformance checker: 600 of 602, red on the stages named above and on the
outside paths in the two files of round 3303. The raster golden, the drawn-while-read, corpus, save and turn-path gates: 0. `launch_path` is red on
one counted row: `opt_demo.pdf`'s open takes 313.66 thousand instructions of the 313.00 the band allows. The base takes 313.10 by itself; this round
adds 0.63, which is the act each command belongs to. In the first run `xfa_filled_imm1344e.pdf`'s open stood at 173.76 of 173.00, in the second inside.
Round 3322 takes six thousand off the first. The toolkits' launch rows are clocks and ran beside other builds: red, and no judgement.
