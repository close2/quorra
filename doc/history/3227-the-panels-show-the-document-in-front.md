# 3227 — The panels show the document in front, and a search ends

2026-12-23, `pdf-viewer-lane7`, branch `round-3227` on trains Q and R. ADRs 9765 to 9772; no question to the owner. Review 3218's
H01 to H07, H09 and H16 to H21, from an uncompiled draft.

- **H01** (ADR 9765): a search is its document's and waits with its tab. Tests walk the tab closed with its step posted (the C
  library's window and GTK's idle queue), the file replaced in front and behind, and a confined worker killed under a search.
  The last two were not in the draft: the confined window kept a count of pages nobody would read; it now says the search ended.
- **H02** (ADR 9766): the core says when a page turn moves the files list. The draft missed an undo, which brings an annotation's
  file back: the question was put on one side of the step only.
- **H03, H04, H05** (ADRs 9767, 9768): panels are asked for once the core has the document, and what a panel keeps is one
  document's. A row of the document left behind acts on nothing and says why.
- **H06** (ADR 9769): `Event::LayersChanged`; the wire is `PDFVCF35`, and the C library has 37 kinds of event. It compares the
  groups the list names, read through what `pdf-model` already offered, so the draft's new method there was dropped.
- **H07**: ADRs 9742 and 9837 had done all but one path, a cancelled password prompt about a named file, which was declined to
  the document in front. It is declined to the one that named the file.
- **H09** (ADR 9770): a word found is scrolled to, and in `quorra` clear of the find bar over the page. A word at the very top of
  the first page stays under that bar: there is nothing above it to scroll to.
- **H16 to H21** (ADRs 9771, 9772): previews, the opening panel, no find bar in full screen, no window of neither files nor page.

**Red first.** The new tests ran against the tree before this round, where 26 failed for their finding, and 11 more against this
tree with single fixes taken out, where all failed. Five are controls and passed before: no event for a turn between pages that
carry no files, no scroll for a word in view, the bar closed, Escape, and a GTK search that ends one step at a time.

**Seen.** `quorra-gtk` and `quorra-qt` were driven under Xvfb and photographed: a collection with `/Direction` `N` opens on its files,
`o` brings the page up at its full size in both, and again the files; a plain document opens with no panel; one switch of a
radio pair moves the other; Ctrl+F and `/` over a presentation show no bar, and Ctrl+F shows it after Escape. No test holds the Qt
half of H16, H20 and H21, because its suite has no window to act on.

**Left.** The Windows host's findings (H11, H12, H22 to H26) and the confined windows' (H13, H14, H15, H27).

**Gates.** fmt, clippy, bins, the Windows lint, nextest over ten crates (2990 passed), rustdoc, `turn_path`, `launch_path`, fuzz and the
.NET check exit 0; the audits' expected failures are none and none failed. Conformance is red on the teaching stamps alone: 34 stages
are owed, 15 of them also for files changed here, none for those only; none was re-read. An earlier run missed two bounds of two
minutes while another round's walk held the graphics device. One was this round's test, which waited for a dead worker to be reaped
and now waits for it to end; `page_one_s_marks_are_drawn_on_the_graphics_device` missed again alone, and passed once the device was free.
The walks ran on the base too: the twelve `turn_path` counts are equal, and `launch_path`'s 49 figures are inside their bands on both.
