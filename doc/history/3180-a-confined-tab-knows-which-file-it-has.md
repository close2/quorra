# 3180 — A confined tab knows which file it has

2026-12-22, `pdf-viewer-lane6`, branch `round-3180` on `round-3175` (`1f86f4ba3`). ADRs 9567 to 9573 (9574 unused);
no question. Review 3174's H01 to H06 and H14, review 3170's C06 (first half), C16, C20 and C21, and review 3186's M04.

- **One file identity** (H01, H02, H03, C16; ADR 9567). Five fields of the GTK tab said which file it had, each set at
  its own site. They are one value in both confined windows, changed when the worker says a file opened. The eleven
  tests of this and the next item failed on the old code and pass. Found on the way: an event early in an answer could
  supply a file that the later events were then read as being about; both windows now read an answer whole first.
- **Unsaved work** (H04, H05, H14, C06's first half, C20; ADR 9568). Marked, said at a close and at a worker's death;
  a closing tab ends its print job and takes its clip's window; a save nobody asked for is refused in both windows,
  and in the GTK tab an embedded file nobody took out, C20's sibling.
- **A link over unsaved edits** (ADR 9569), which record 3175 left: opened beside where Table 203's `/NewWindow` leaves
  the choice, declined by name otherwise. §12.11.6's question about a linked file used to close the open document.
- **H06** (ADR 9570) is refused in the decoder, for every message that carries a page count.
- **C21** (ADR 9571): a runner goes with its document. The test opens seventy, and fails with the release removed.
- **Accessibility tests** (ADR 9572) read no session flag. The account's own `dconf` holds the key a drive stored; the
  drive now keeps its settings in memory. The account's key was not touched.
- **M04** (ADR 9573): an undo starts from what the opening's scripts set. The test failed first.
- **Both confined windows compared**: identity, offers, decline, the loss of a worker and the saves owed are now shared
  code in `viewer-host`. `quorra-confined` already said its unsaved work at a close and already counted its saves.
- **Reproduced by removing the fix**: H06, H14, C21 and the embedded file; each test then fails.
- **Left.** C06's second half, the edits kept across a worker's death. A linked file that needs no password opens
  without §12.11.6's question, as it did before. The GTK confined tab says a file encrypted for a recipient is
  "unserved", where `quorra-confined` names the reason, and puts up a copy's offer that answers no save it asked for,
  which writes nothing until the person chooses.
- **Ledger.** §12.6.4.3 and §12.6.4.4 gained the rule for unsaved edits, and §12.6.4.3's note lost a sentence that said
  the confined window refuses; §7.6.4.1, §12.6.4.3 and §12.11.6 gained tests. No status moved. **Teaching**: 14 stages of
  four walks re-read whole and stamped; the form walk's Stages 3, 4 and 6 changed.

**Gates.** `final.sh` on the round's source, over the 32 crates that rest on `pdf-model`: fmt 0, clippy 0, bins 0,
Windows lint 0, conformance 0 without `records`, fuzz check 0, and under `--profile gates` corpus 0, raster_golden 0 and
drawn_while_read 0. **nextest 100**: 9 781 of 9 782 passed; audit-diff failed 1, expected 0: `quorra-transform`'s confined
`every_verb_writes_what_the_in_process_route_writes`, a known flake fixed on another branch, which passed three times
run again. **rustdoc 101**: one link from a public page to a private item. That one doc comment was changed, and on
the source as it now stands fmt, clippy, rustdoc, `viewer-host`'s tests and conformance are 0. The windows were not
driven, so the drive's memory settings store is unproved. Then `records` alone, on this paragraph: exit 0.
