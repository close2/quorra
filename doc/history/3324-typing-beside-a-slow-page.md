# 3324 — How a scroll feels, with typing beside a read, built and gated

2026-12-25, `pdf-viewer-lane7`, `round-3324` at `f3d433b01`. The draft of rounds 3313 and 3321, joined with round 3315's one-edit button, and the
seven findings of review 3323 mended in it.

- **What the draft does** (ADRs 10138 to 10141, 10155, 10180, 10181). More than the spread just left is kept, so a scroll back reads nothing. The
  view moves while a page is read. Drawings made while nothing happens stand beside the page. A page stands on a whole device pixel. No rows are drawn
  ahead of a scroll. An edit waits for no read, and a page changed while it was read is shown as it was read and read once more.
- **What waits is done before a value is made** (ADR 10192, C01 to C03), by one rule in every window, `viewer_host::in_order`. Two clicks on a box leave
  it as it was. Letters for a field a turn took away are said and do nothing, where `s` saved. A password's characters go when the keyboard goes; a turn
  past the last page also lost them, with no read at all. A box turned beside a read, round 3315's edit, waits only behind something, as a scroll does.
- **C04 to C07.** The next read is put off for one round of a window's other work, such as a search's step. A page shown behind answers no question about
  its text. A page read with a layer the zoom has switched since, or a `NoZoom` mark at another size, is let go. A frame of a page behind is drawn to its end.
- **A control keeps what was typed while its change waits**, found in the windows. In GTK and Qt a turn asked for beside a read, a press on a field and
  `s`, `e`, `m` left `m`: the window wrote the older value back before each letter. It leaves such a control alone now (ADR 10192).
- **Seen in the windows**, over a form of eight pages whose fourth has 400,000 fills and takes about a second to read. In `quorra`, GTK and Qt alike:
  sixteen letters over three reads are all there; the page appears after its first read and stays; a close asks; a link, a field pressed and `hello` lose
  nothing; four characters of a password around a turn stay four; two clicks on a box leave it off and a third turns it on. For a field that moved,
  `quorra` stood still for the read, said so and saved nothing; GTK and Qt put the letters in the field. A zoom over a tiling pattern was right at rest,
  and a column scrolled down, up and down had every page. Four arrows on a list took the right options in `quorra` and Qt.
- **Seen and not mended**, none compared with a build of the base. In GTK a list box sends option one whichever is taken, with no read out too, and one
  reached by Tab lets the arrows scroll the page. In GTK a zoom before a heavy first page is drawn leaves the opening's picture while the controls move.
  Once no read is out an edit reads the slow page where the window is answered, 0.6 to 1.6 seconds a key here, the cost ADR 10181 names.
- **Counted**, each by a test: view moves withheld by a read, 0 of 10; keys kept, all; reads that showed their page while somebody typed, 5 of 5; pages
  read where the window is answered, 0; ticks of a scroll back over twelve pages that read one, 0 of 90; the first frame after a rest replays. No band moved.
- **Seen red**, each part taken out: a changed page's read dropped, 10 tests; edits made to wait, 8; what waits not done first, 7; the older value written
  back, 3; the guards of kept pages and pictures with C04 to C07, 8.
- **One expectation moved with ADR 10141**: the C program's window over an oversized page was 1201 by 1501 for a fractional edge, and is 1200 by 1500.
- **The teaching walks.** The page's and the glyph's stage 5, stale by these files alone, were read and stamped. The page walk's sentence on what waits is
  corrected; its other stages and the form, text and signature walks are stale through several rounds.

**Gates.** `fmt`, `clippy`, the Windows lint, the rustdoc, the engine's tests, the fuzz targets, the C# build, and the raster golden, drawn-while-read and
corpus gates: 0. The touched packages: 11045 of 11231. **185 of the 186 failures ran on no device**: the shared graphics card was reset during another
round's test, and what asks for it is refused until a person clears the mark. The other was the C program's window; corrected with one rustdoc link,
`viewer-core` and `viewer-ffi` ran again whole, 1265 of 1265. Conformance: 600 of 602, red on the walks above and on round 3303's outside paths.
**Owed, and the tree is not judged green without them**: the device tests, `turn_path`, `launch_path` and the toolkits' launch, each refused with 101.
