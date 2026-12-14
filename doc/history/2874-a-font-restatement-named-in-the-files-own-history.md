# 2874 — A font restatement named in the file's own history, and the confined window's chooser again

Lane 4, `round-2874` on `main` (`207249007`); ADRs 7197, 7198.

**The history entries** (round 2869's second item). ADRs 2246, 7157 and 3570 restated fonts that the
report named and `xmpMM:History` did not. Both preparations ran in `Owed::of`, after the packet had
been composed, so there was nothing to record them with. They now run before it, as the restated `cmap` does,
and reach `Owed::of` through `Already`. Each adds one row to `recorded_events`: `converted`, its
parameters and the instant, the 2005 `ResourceEvent` fields (ADR 2295). The `/CIDToGIDMap` entry
says which reading it is: ISO 32000-1's default (part 2's base document, or §I.2's edition of a
label below 2.0), or Table 115's silence read as drawn, at `cid-to-gid-map-as-read`. It names the
fonts and the objects holding direct ones. The maps entry names the clauses, the loss and every
object written. Under A48, a packet that will not take an entry withdraws the write. The default is
included: A48's condition is about interpretations. `wants_metadata` gained both rewrites, without
which the producer's packet was written back unchanged; both loss sentences now name the history.

**Witnesses.** Part 4 `6-2-10-3-2-t01-fail-a` under `as-shown` and `as-if-printed`: veraPDF PASS,
`--passed` lists 6.2.10.3.2 and the five 6.7.2.1 tests, and the entry is in the packet. The same file
converted to 2b writes the default's entry; veraPDF PASS, with 6.6.2.3.1–3 under `--passed`.

**Choosing again** (todo 72 §1's **Owed**). ADRs 1985 and 2001 had built it in `quorra`, GTK, Qt,
the GTK confined window and the C ABI. `quorra-confined` draws no chooser, and its key handler
ignored Control, so Ctrl+Shift+A converted under the held choice. `archive_key(held, again)` now says
how to choose again and converts nothing (ADR 7198). No card is drawn there. The todo line now
says what each window does.

**Tests.** `cid_to_gid_as_read.rs` +2, an assertion in `font_as_read.rs`, `quorra-confined` +2.
**Ledger.** None `unreviewed` before or after (§9.7.4.1, §9.7.4.2, §I.2, §9.6.5.1, §9.7.5.3,
§9.10.3, §14.3.2 all `implemented`). **Docs.** `pdf-a-mitigations.md` (both rows),
`pdf-a-conversion-limits.md`, todo 72 §1. **Teaching.** I re-read and stamped the PDF/A walk's
whole walk and its Stages 2, 3 and 5, and Stage 3 of the selection walk. Stage 3 dropped the
exception sentence. Its claim that `recorded` carries every action was false: it carries three. Its
opening now covers only a remedy whose permission asks for a record. The other stages stayed true.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies, on the final
source (equal stamps): fmt, clippy, bins, windows, nextest (3 540/3 540), doc, fuzz, audit_diff (0
failed, 0 expected), gates_bins, archive_validator_corpus, archive_corpus all 0; conformance 100
on the placeholder record alone, then rerun on this one.

**Left, in order.** Q2370's four witnesses; a `quorra-confined` chooser card, if asked for.
