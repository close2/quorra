# 3222 — A yes is spent on the question it answered, and a mark lands on the page it was drawn on

2026-12-22, `pdf-viewer-lane5`, branch `round-3222` on `land-O` `727b54134`. ADRs 9741 to 9748; no question. Lane 5, the
windows: review 3206's W01 to W07, W10, W14, W19, W20 and review 3218's H08 and H10. The round started from a draft written
without a compiler. Each new test failed with its fix taken back out of the finished tree.

- **W01, 3218-H08** (ADR 9741): one queue in `viewer-host` holds every dialogue a document raises, and Qt, GTK, `quorra` and
  the C interface take the next from it when a dialogue has come down. In the C interface an answer names its question:
  `quorra_window_answer` is gone, `quorra_owed_question` and `quorra_window_answer_question` stand for it, in the header, the
  C program and the Windows host.
- **Found on the way**: with the queue, a second document's script question stayed in it after the first was answered, and
  Qt would have handed it to the dialogue of one withdrawn; Qt dropped a dialogue posted while the host was in use, and now
  posts it again.
- **W06** (ADR 9742): `Command::SupplyFor` names the document a file is for. An import, a remote go-to and full screen reach
  the document that asked, and the name is resolved beside it. The confined wire is `PDFVCF32`.
- **W07** (ADR 9743): a removal is answered for the file whose names were listed.
- **W02** (ADR 9744): free text is filed on the page it was drawn on; a drag over two pages is refused, and said.
- **W03, W10, W14** (ADR 9745): the free text editor, the files panel, Tab, the focus ring and replies read the page as shown.
- **W04, W05, 3218-H10** (ADR 9746): `quorra` parks what is held with its tab, and Delete takes only what is outlined.
- **W19, W20** (ADRs 9747, 9748): the confined GTK window reads the shared keys, undo and redo among them, and Escape ends
  its worker only while a wait is said to be long.
- **Driven under Xvfb**: Tab, a letter, three times over in the confined window on a page whose `/Tabs /W` order is not the
  order on the page: each letter was saved in the field the walk names, at 1.5 s and at 80 ms between keys. With no pause at
  all the letters go in GTK's own order, there and in the in-process window alike.
- **Cost.** A document opened behind whose own action goes to another file comes to the front. A focused annotation that no
  placed page shows has no ring. An arrow in the confined GTK window scrolls 60 logical pixels, not 48 device pixels.
- **Left.** Review 3208's B05, the confined GTK window's own questions; `Arrivals::declined`, which still answers the
  document in front; the C session's supply, which names no document; Space and Enter on a push-button the page draws in the
  confined GTK window.

**Gates.** On the final source: fmt, clippy, bins, Windows lint, nextest (10068 passed), rustdoc, fuzz check, `turn_path`,
`corpus`, `raster_golden` and `drawn_while_read` 0; no expected audit failure exists and none was met. Conformance 100: 571 of
572, the teaching stamps alone, owed to the merge. `launch_path` 101 on five counted rows. Two, ISO 32000-2's open, are under
their bands. Three are over by up to 0.7 %: `xfa_filled_imm1344e`'s open 174.213 and frame 3262.797, `opt_demo`'s open 313.436.
Round 3220 on the same base reads 174.284, 3262.257 and 313.532, and round 3216 169.839, 3213.645 and 312.104: code no round
touched is compiled in one of two forms, `Compositing::eq` at 13 instructions a call or at 90.
