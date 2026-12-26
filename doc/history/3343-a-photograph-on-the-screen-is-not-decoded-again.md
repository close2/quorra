# 3343 — A photograph on the screen is not decoded again, and a panel builds the rows it shows

2026-12-26, `pdf-viewer-lane4`, `round-3343` at `f55d1c708`. Findings 3303-P18, P15, P13, P07, P19, and the print half of P20.
ADRs 10294 to 10299. Each was measured on the base first.

- **P18, the memo** (ADR 10294). A picture past the 64 MiB is remembered by a handle that does not keep it alive, and a page read
  again while its list is on the screen gets the same samples. A photograph of 20 million samples: 87 to 169 ms, now 1.1 to 1.5.
  A page of plans: 399 to 812 ms, now 7 to 13, with a third less memory. The owner's budget is where it was.
- **What the first version missed.** It did nothing for the review's own photograph, whose page shows under half of it, so that the decode
  keeps a window and no key named one. The figure said so; the tests had not. The window now has a key.
- **P18, the decode** (ADR 10297). Nothing is built. A JPEG at half size saves 28 % at the best, because 63 % of the decode is its entropy
  code. JPEG 2000 saves 70 % at half size and does not give the same picture: Q2842.
- **P15** (ADR 10295). A draw of the side panel held 2.7 MB at 10 000 pages and twice that at 20 000. It holds 17 KB at both.
- **P13** (ADR 10296). A second search through 2 046 pages was answered 4 pages from the cache, and now 1 581. A page is still read
  on the event thread: that needs `viewer-core` commands other rounds were changing.
- **P19** (ADR 10298). The window's place was asked of the display server, two round trips a time, for an accessibility reader that was not
  there. It is asked once somebody attends. The test is of the condition and was not seen red, since the condition is new.
- **P07 was already done** by round 3307 (ADR 10140), on this round's base.
- **P20, the print half, is declined** (ADR 10299): a PDF is read from its end, and a job with a failed page must send nothing.
- **Question.** Q2842. ADRs 10300 and 10301 are unused.

**Gates.** One chain, on the finished tree, over the 32 packages that are `pdf-model` or depend on it. Exit 0: fmt, doc, clippy, bins, the
Windows lint, `engine`, the fuzz check, `fixed_documents` (73 documents), `text_extraction`, `corpus`, `raster_golden` (974 held, none
moved) and `drawn_while_read`. Exit 100: nextest, 11 324 of 11 326 with the graphics tests on software Vulkan.
`a_refused_release_leaves_none_of_the_others_held` asks for the card and was refused by the marker of its hang;
`the_last_picture_stands_until_the_size_wanted_last_is_drawn` in `viewer-gtk` gave up at 121 s under the load and passed alone in 1.8 s.
Exit 100: conformance, 601 of 602, on teaching stages. Each one stale names files this round did not change, and none was stamped.
**Owed on the card**: the graphics packages' tests, `turn_path` and `launch_path`, none of which was started. No clock row was run.
