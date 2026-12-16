# 2983 — A reader places a note, replies to an annotation and sets a state on one

2026-12-16, `pdf-viewer-lane3`, branch `round-2983` on `main` `029e10943`. ADR 8069 (8070 to 8076
unused); no question. Lane 3, general: `doc/todo/33` §4's verbs, in the plan's order.

- **Built, each whole** (ADR 8069), in `pdf-model`'s new `view/comments.rs` and `viewer-core`:
  1. **Place a note** (§12.5.6.4): `ViewState::add_note` → an `Added` Text annotation, `/Rect` the icon's
     square hung from the point, `/Name /Note`, `/Contents`, `/F 4`, and Table 172's `/Popup` — a popup
     whose Table 186 `/Parent` is the note, at `popup::window_beside` (`own_window`'s rule, now one
     function). `Edit::Note { at, text }` / `Done::Note { page, at, text }`, the page under the point.
  2. **Reply** (Table 172): `ViewState::add_reply` → `/IRT` to the annotation answered, no `/RT`, no
     `/Popup`, so §12.5.6.2's threading shows it in the thread's window. `Edit::Reply` / `Done::Reply`.
  3. **State** (§12.5.6.3, Tables 174, 175): `ViewState::set_state` → the reply with `/T`, `/StateModel`
     and `/State` as text strings, answering this user's previous change under the same model; refused
     with no author (`ReplyRefusal::NoAuthor`), said before the log. `Edit::State { to, state }`: the
     state names its model (`CommentState`), so the plan's separate `model` field was dropped.
- **Write-back**: `write_additions` writes no `/AP` for a popup (Table 166's exception) and `/T` only on
  markup. All three are `Operation::Annotate` through the existing policy place; none asks bit 10.
  `Command::Activate` now reads an added annotation through the additions, so a placed note opens.
- **Held by** `pdf-model` `tests/comments.rs` (five: place/save/reopen with `popups` both sides; reply
  threaded after reopen; state with `/T`, `/IRT`, both entries and the chained second change; no author
  refused; a popup and a non-annotation refused) and `viewer-core` `tests/comments.rs` (three, through
  `Command::Edit`, save, reopen and undo); `viewer-confined`'s codec carries bytes 8 to 10, round-tripped.
- **Left in the plan**: 4 (delete) needs Table 167 bit 8 asserted first — a `Restriction` variant of its
  own with its wording and protocol byte — then the removal log and free entries; 5 (move) after it.
- **Ledger**: §12.5.6.2, §12.5.6.3, §12.5.6.4 stay `implemented`, each with code, a test and a sentence.
- **Stamped**, each re-read whole, nothing untrue found: form walk whole, Stages 2, 3, 5, 6; page Stage 7;
  signature Stages 3, 4, 5; text whole walk, Stages 2 to 5.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`, `viewer-core` and `viewer-confined`;
fuzz; the corpus walk, `raster_golden`, `drawn_while_read` in `gates`): walks 0, 0, 0 and nextest 0 (9 282 of
9 282), but clippy 101 and Windows 101 (lints in the two new test files) and conformance 100 (an unattributed
quotation in `comments.rs`). Fixed; `final2.sh`, the same script without the walks (their inputs unchanged),
on the final source, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9 282 of 9 282;
audit-diff failed 0, expected 0), rustdoc 0, fuzz 0; conformance 100, its one failure this paragraph's
placeholder. Conformance alone, rerun on this record: 0 (559 of 559).
