# 3565 — What was not announced is said, and four audit items

2027-01-02, `pdf-viewer-lane5`, `round-3565` on `e2c27350d`. ADRs 11739 to 11745.

- ***Make Smaller…* before and after** (`8965d4046`). The pages that look different stand under the ways and open as they are and as they will be; one that changed by more than
  pictures with fewer dots is marked.
- **The same for the black-out** (`b2c7e931c`). The new file is made while the dialogue is up, every page is held against the earlier one dot by dot, and only then is
  the place asked for. A change outside what had to go is said to be one (ADR 11741).
- **What that found.** 125 documents of a web crawl, marked at random: about half of a first forty were refused because a line had character or word spacing (ADR 11740); a wide
  line that no box came near was cut; the rule of a table came back grey and two dots wide beside black ones (ADR 11742). After the three mends 123 documents have no dot
  changed outside their boxes, and two are refused by name: text that clips, and a bound on pieces.
- **2338-V01** (`252104158`). On a screen of sRGB formats alone every pass draws through a view that stores bytes as they are (ADR 11743).
- **2338-V02** (`8bd8af133`). The clause was with the processor but for one case, and there with the device: both now intersect a group's shape with its clip wherever they hold
  that shape (ADR 11744).
- **2500-W11** (`f4eca47d6`). The structure was read once already; the form's fields are now too (ADR 11745).
- **The C interface lost an act.** *Take Out What Is Marked…* has no list of its own any more: the rows of *Make Smaller…* hold it, which the Windows window shows already.
- **Left.** The dialogue of rows grows while pages are compared, so its buttons move under the pointer, in all its uses. A removal under vertical writing with spacing has code and
  no test. The Windows window's drive was changed by reading and not run.

**Gates.** Over the workspace: clippy with all targets and warnings as errors, and fmt, exit 0; rustdoc with private items of the twelve changed crates, the Windows
lint and `dotnet-check` exit 0, the last without running its keyboard language. Tests, by crate: `viewer-host`, `viewer-ffi` and `viewer-ui` 2144 passed; `pdf-transform`
897; `pdf-archive-convert` 2043; `pdf-difference`, its worker, `quorra-transform`, `viewer-gtk` and `viewer-qt` 700; `raster-gpu` 831; `render-raster` without its walks 211.
`raster-scene`, `raster-pages` and `render-cpu` passed in a run whose two failures, a wait without a bound in a new test and the count of the C interface's acts, were mended and
pass since. In the gates profile: the corpus walk of `pdf-model`, `raster_golden`, `drawn_while_read`, and the corpus of both renderers, 967 of 967 compared pages agreeing and 7 not
comparable. Conformance whole: 613 of 613, with the stages that name a changed file read and stamped. Driven alone on the software device: `smaller_seen`, `archive_seen` and the
black-out's part of `errands` work in the three windows; the rest of `errands` was not run to its end. Not run: the tests of the workspace as one, the other walks, the counted
gates, the clocks, and the Windows window's drive.
