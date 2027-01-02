# 3556 — An archive is made in three steps

2027-01-01, `pdf-viewer-lane5`, `round-3556` on `80da7b6d8`. ADRs 11665 to 11667. Of ADR 11053, the first of three rounds.

- **3554-V01** (ADR 11665). A `/DefaultRGB`, `/DefaultGray` or `/DefaultCMYK` is a resource a page uses though no stream names it, so one that leads to
  nothing is found.
- **What was lost, and what stands in the way, in lines** (ADR 11666). `quorra-transform archive --report=facts`: each loss with its pages, or each problem with
  the answers that would let it pass, several requirements that one answer meets as one problem.
- **The three steps** (ADR 11667). For what, what may be lost, what will be lost: rows of the dialogue *Make Smaller…* has, in GTK, Qt and quorra's own window.
  The conversion runs at the third step, before the place is asked for. Where the profile refuses, that step asks, and the answer runs it again. Shift+A opens them
  where nothing was chosen at launch, Ctrl+Shift+A always. Through the C interface they are `quorra_window_archive_steps_open`.
- **Enter in GTK's dialogue** is the button that goes on, whatever row has the keyboard, as in the two others.
- **Found by driving it.** In Qt the keyboard of a row that went stood on the next heading and not on the choice, so an arrow chose nothing. In GTK an answer that
  stands alone was drawn as a tick. In GTK the Return that opens a file dialogue is let go in that dialogue, where nobody here hears it, and the next question took
  its first Return for a repeat; keys are forgotten once the keyboard is in no window of this program's.
- **Left.** The dialogue in the Windows window; the page before and after (ADR 11054); a press on a loss that goes to its page; an answer kept as a profile; *Copy as
  a command*.
- **Seen in passing.** `600fb11fb` tracks `doc/arlington-pdf-model` as a link; the round's last commit puts the submodule back.

**Gates.** fmt, clippy with warnings as errors and rustdoc exit 0 over `pdf-archive`, `pdf-archive-convert`, `quorra-transform`, `viewer-host`, `viewer-gtk`,
`viewer-qt`, `viewer-ui` and `viewer-ffi`, and so does the Windows lint. Tests of the eight: 5373 passed; after the three faults the drive found were mended, fmt,
clippy, rustdoc and the tests of `viewer-gtk` and `viewer-qt` again, 509 passed. The drive's step `archive_in_steps`, alone: works whole in the three windows, in GTK
and Qt once more with dark colours for GTK and Qt's text at 170 dots an inch; GTK's larger text did not take, and no narrow window was driven. Conformance without
`records`: 610 of 610, with the stages that name a changed file read whole, corrected in four and stamped. `archive_corpus` was not run and is owed after the first
item. The Windows window was not built or run; the launch path did not change and no clock was run.
