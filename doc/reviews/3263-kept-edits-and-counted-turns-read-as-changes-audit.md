# Review 3263 — Kept edits and counted turns, read as changes

2026-12-23. A read-only audit of two rounds before train T lands: 3234 (`812b6b086`, a confined window keeps its editing commands
and sends them once to the worker that replaces a dead one; ADRs 9821 to 9827) and 3189 (`d7d2b6f40`, the page turn counted in
instructions and the daily clock run's records; ADRs 9609 to 9611). It was worked in the worktree `pdf-viewer-audit3263`, at
`812b6b086`. Nothing was built. The daily script was run without its walks (its check for a quiet machine, its dry run, and its
record over planted logs); every other finding rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3263-kept-edits-and-counted-turns-read-as-changes-audit/findings.json). **0 high, 8 medium, 4 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3263-C01 | medium | the daily run builds two release binaries cold under a ceiling lower than such builds have been measured at | 3177, kept by 3189 |
| 3263-C02 | medium | the daily walks give up after ten minutes on the device's lock, which another account holds nearly that long | 3177, kept by 3189 |
| 3263-C03 | low | the check for a quiet machine counts the shell that started the run | 3189 |
| 3263-C04 | medium | a walk that stopped halfway is recorded as if every row was judged, and the next day's range starts after it | 3189 |
| 3263-C05 | medium | the commit recorded is read after the walks and not before them | 3189 |
| 3263-C06 | low | a wrong `--from` is found only after the last walk, and the record is lost | 3189 |
| 3263-C07 | low | finding the page in the page tree is in no row of the turn walk, and ADR 9609 does not say so | 3189 |
| 3263-C08 | medium | after a restart over saved work, a reset or a note's window changed leaves the unsaved mark off | 3234 |
| 3263-C09 | medium | the yes to a document's scripts reaches the new worker after up to 64 of the edits it should judge | 3234 |
| 3263-C10 | medium | an edit waiting in the window is sent to the new worker although the file has changed | 3234 |
| 3263-C11 | low | a drag sent again can ask for a file or a clip again, with the levels off | 3234 |
| 3263-C12 | medium | the confined GTK window never tells a document it was shown: no opening scripts, no signature report | older |

**Nothing holds train T.** C08 comes first: the window closes without a word over work that is in no file, which ADR 9822 says
cannot happen. It is not high because it takes a dead worker, a save before it, and then a change of one of a few kinds with no
ordinary edit after it. Before round 3234 the dead worker's unsaved edits were lost every time.

## Round 3234: the questions, answered

1. **Is an edit lost?** Not in the orders followed: an edit unanswered or answered and not drawn, a save, undo or redo under way,
   a field being typed in, a selection waiting for its view, a death while opening. Where the list is given up, the edits are named.
   What a validation script would have refused is kept instead (C09).
2. **Is one made twice?** No. The worker that may have made it is gone with its log.
3. **On another file or page?** On another file, where it was still waiting in the window (C10). On another page, no: each point
   goes with the view it was measured in.
4. **After a no?** No. An edit behind an unanswered question is named and not sent, and every "no" given while sending was checked.
5. **Does the window say "saved" while work is missing?** C08. The sentence at the end of the list is otherwise right.
6. **A hostile document.** A second death ends the keeping, and three starts in a row bound the openings. A document that lets the
   list finish and then ends the worker goes round again at each command, as it did before. C11 is what passes the reader's levels.
7. **The bounds.** At 20 000 commands or 64 MiB the keeping stops and the window says so, once, and says what helps. A clean
   session pays one stored command per edit. Typing one field letter by letter keeps the whole text each time, so about 11 500
   characters reach the 64 MiB.
8. **The C interface.** Header, Rust and C# agree on `quorra_owed_panel_remade` and on the three counts.
9. **The four fixes of 3247 and 3242-C04** hold in every window they name.

## Round 3189: the questions, answered

- **Dearer with every counted row inside its band**: C07, beside what ADR 9609 already names.
- **Red with nothing changed**: not found for the turn rows. Their spread is 0.13 % at most over five loaded runs, under a band of
  one per cent on each side. The bands are five runs of one day on one machine.
- **The daily run**: C01 to C06.

## Tests and quotations

No test read would pass with its fix taken out, and no clause quoted says something other than the code does. The tests of the list
have no scripts at `ask` whose answer changes a value, no change that is not a command after a save, and no edit waiting as the
file changes, which are C09, C08 and C10.

## Looked wrong, and holds

- A drag that ends off the page gives the same nearest text from the same view.
- What scripts and timers write is no entry of the log, so the undo counts stay right.
- An exchange of 32 KiB cannot block both sides of the pipe, and one where the levels change is read command by command.
- Two documents in turn: the second starts with an empty list.
- One command that always ends the worker costs every edit, although the list itself had gone through. ADR 9824 weighs this and
  chooses it, after the owner's answer that a second death stops the trying, so it is not filed.

## Not settled

- A file supplied while the list is being sent is not told to the window's `OpenFile`: never in `quorra-confined`, and in GTK only
  where it is the exchange's last command. A later question about that file could then be read as being about none. It is rare, and
  what a person would see was not followed to its end.
- A script that changes the page layout is not part of the view kept with a point. Whether a confined window can reach that state
  was not shown.
- C01's need is taken from the project's own log of heavy runs, not from a run of this script.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F3 | C08, C10, C09, C11 | `crates/viewer-host/src/kept_edits.rs`, `crates/viewer-host/tests/edits_made_again.rs`, `crates/viewer-gtk/src/confined.rs`, `src/confined/scripts.rs`, `src/confined/tests/losing.rs`, `crates/viewer-ui/src/bin/quorra-confined/{exchange,worker,tests}.rs` |
| F1 | C01 to C06 | `tools/daily-clocks.sh`, `tools/conformance/tests/daily_clocks.rs`, `crates/viewer-ui/tests/launch_path.rs` |
| F2 | C07 | `crates/render-raster/tests/turn_path.rs`, `tests/support/frame_cost.rs`, `doc/checks/turn-path.toml` |
| F4 | C12 | `crates/viewer-gtk/src/confined.rs`, `src/confined/scripts.rs`, a new test file beside `losing.rs` |

F1, F2 and F3 share no file and can run beside each other. F4 shares two files with F3 and comes after it. If a fix for C08 tells
the worker where the save stood, it adds a command to `crates/viewer-core` and `crates/viewer-confined`, and F3 then owns those too.

## What was read, and what was not

Read whole: `kept_edits.rs`, `edits_made_again.rs`, and the diffs of both rounds in the source, the C interface, the GTK, Qt and Windows
hosts and the two confined windows, with the functions around them; ADRs 9821 to 9827 and 9609 to 9611; the daily script with its
tests; `frame_cost.rs`'s turn and `launch_path.rs`'s page-turn phase. In the core: the pointer, the scripts and their consent, the
unsaved mark, the media and outcome paths, and the parts of `editing.rs` an edit made again passes through.

Not read: the teaching text and `doc/todo/15` beyond their changed lines, and `tools/bounded.sh` and `tools/batch.sh` in full. What the two rounds' records list as left, and Q2689, were not
filed again.
