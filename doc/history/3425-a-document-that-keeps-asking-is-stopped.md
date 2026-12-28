# 3425 — A document that keeps asking is stopped, and a yes stays with the document that got it

2026-12-27, a reading-and-fixing round over `0d411d1e0`: a draft, gated by a build round. Mends review 3423 (C01 to C03, C05 to C07), 3405-N02
and 3429-C05. ADRs 10370, 10445, 10554 and 10555 were corrected in place; 10654, 10655, 10656 and 10658 are new. Q2920 was not used.

- **A field left is no act of the person's, a click in the side panel is one (C01, C05, ADR 10654).** Each dialogue took the keyboard from the
  field that had it, and the commit that followed gave the document its next three questions.
- **An opening that is only tried takes no yes (C02, ADR 10655).** What opened decides, and a yes told to a new worker is for the file that waits.
- **A field that prints another value is the first line of a print's question (C03), and every window has the list (C07, ADR 10656).** The part
  of the C interface is a patch of its own, over round 3416's header.
- **A host that is a number in another spelling cannot be told (C06, ADR 10555).**
- **`quorra-qt` scrolls a question; `quorra-confined` stops a chain of them; the second press of a double click answers nothing new (3405-N02, ADR
  10658).**
- **Both that keep a yes hear a page read ahead (3429-C05, ADR 10554).**
- **Left.** C04 is another round's. A C interface that shows its questions itself has no rule for a double click.

**Gates.** The round's own runs were named ones in the shared slot. On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
