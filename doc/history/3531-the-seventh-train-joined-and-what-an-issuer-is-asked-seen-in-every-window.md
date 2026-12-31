# 3531 — The seventh train joined, and what an issuer is asked seen in every window

2026-12-31, `pdf-viewer-lane4`, `round-3531`, from 04d5b77ae, with `round-3529`, `round-3527` and `round-3528` merged into it.

- **The join**: one reader of a page's words serves the finds and the black-out marks, one function makes the line on a signature, and a line is said again in one way
  ([ADR 11527](../adr/11527-a-line-is-said-again-in-one-way.md)). A version somebody signed is offered to be printed and to be saved.
- **The issuer's line was looked at** in GTK, Qt and the own window, against a server on this machine that answers, answers late, or refuses: the question, the wait, *not withdrawn*, *could not be
  reached*; light, dark and narrow. Mended: words cut in a narrow GTK window, whose question now has its buttons beneath it
  ([ADR 11529](../adr/11529-what-a-line-asks-and-says-is-whole-however-narrow-the-window.md)); buttons that said yes and no; and a tick over a question nobody had answered yet.
- **A check that lasts longer than a second is said, and a hidden line can be had back** with *View > Show Hidden Notices* ([ADR 11528](../adr/11528-a-long-check-is-said-and-a-hidden-line-can-be-had-back.md)).
  Seen with a signed file of 700 MB.
- **The Windows check goes through more**: the start window after the last tab, the issuer's question, a hidden line had back, the question before printing, *Next Comment*; in four looks.
- **Two finds of the first Windows run**, both right in the second. The words of a dialogue had the keyboard instead of its button, most likely because WinUI gives it late: they are a stop
  of Tab from the first key on. A name typed in the settings was neither in the field nor in the file, once: one way to lose it is mended, where another change makes the rows anew, but nothing proves it was that
  one, and the check now says what the field holds.

- **What the second Windows run said**: the .NET window refused every word whose value is the word after it, `--trust-anchors` among them, and was left empty without saying why where anybody
  would look ([ADR 11530](../adr/11530-a-word-with-a-value-is-taken-in-the-windows-window-and-a-refused-one-leaves-a-way-on.md)). While V is held, the line above the page says what is seen, in every window; it went on
  saying that this is not what was signed. Three steps of the check looked in the wrong place and are mended.

**Gates.** `cargo nextest` over thirteen crates with `round-3528` joined: 9461 run, 9460 passed; the other, `a_damaged_file_says_so_in_a_row_that_was_kept_for_it`, found a row not given back at load 57, and passed 41 times
after, 40 of them eight at a time; its cause is not known. Over the seven viewer crates with `round-3529` joined: 4104 passed. `cargo fmt`, clippy over the workspace with `-D warnings`, rustdoc, the check of
the fuzz targets, the Windows lint and `tools/dotnet-check.sh`: exit 0. `launch_path`, counted: exit 101 on the two rows of `doc/questions/Q2949` alone, both under their bands. Conformance with its records: 613 passed. The
Windows window ran on 6d25e08d8: 706 lines held and 21 did not, of which the two faults and the steps above are the answer. After them 2565 tests of the five window crates passed, and clippy, the Windows lint and
`tools/dotnet-check.sh` ended with 0. The mended steps had not run on Windows when this was written.
