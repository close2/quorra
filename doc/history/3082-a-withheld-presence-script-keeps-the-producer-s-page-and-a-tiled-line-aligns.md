# 3082 — A withheld presence script keeps the producer's page, and a tiled line aligns its members

2026-12-19, `pdf-viewer-lane7`, branch `round-3082` on `main` `8a2ae0374`. ADRs 8854, 8855; ADRs 8856 to 8861 and
Q2582 are unused.

- **A2569** (ADR 8854, ADR 8750's follow-on built as the acting round): `switch::shown` takes `Scripts::Withheld` or
  `Scripts::Run`. Withheld, a Form DOM container whose `initialize` (XFA 3.3 page 390) or `docReady` (page 388) script
  sets a presence (page 408) holds the generated page back; `Held::scripted` names each by container and event, and
  `Scripted::reason` is the window's sentence. Run, they hold nothing back. `generated::scripted` reads the script's
  text, comments removed, for an assignment to `presence` — a choice, since running a withheld script is what the
  level forbids; it errs toward the producer's page. Not seen: a presence reached only through a `variables` script
  object, which the template does not read. `doc/todo/78` section 5 says so.
- **Census** (both corpora, `Scripts::Withheld`; before: this branch's base): corpus generated whole 6 → 4
  (`xfa_filled_imm1344e`, held by `JavaScriptMessage`'s `initialize`; `MOZILLA-1671648-0`); linked 39 → 26, thirteen
  held back (`xfa_imm5257e`, `_imm1295e`, `_imm1344e`, `_issue14071`, `_issue13855`, `_issue13611`, `_issue13994`,
  `_fish_licence`, `_dhl_shipment`, `_bug1717668_2`, `_3`, `_4`, `_bug1720888`); the new row holds 16 documents.
- **Tiled-flow alignment** (ADR 8855, superseding the decline): page 282's text fixes only the default (`left` in
  `lr-tb`, `right` in `rl-tb`); Examples 8.11 and 8.12 are figures. The chosen rule reproduces both: `hAlign` names a
  start, centre or end zone; a member whose zone comes before the previous member's on its line starts a new line; start
  members pack from the flow's edge, end members against the other, a centre run is centred and moved off either.
  `justify`, `justifyAll` and `radix` stay declined. Census: linked 26 → 27 (`xfa_bug1722030_1`, 329 commands); its
  row (3 documents, 296 sayings) gone. Rendered and looked at whole: the RESA journal's title block centred, its
  number left and date right, its footer's page field right; the producer's page is the "requires Adobe Reader" text.
  `xfa_issue13679` is now held by a presence script, `_issue14150` by a comb, `_bug1718670_1` by breaks.
- **Fax TIFF**: not taken. No document in either corpus holds a CCITT TIFF (ADR 8813: `xfa_bug1718670_1`'s are LZW
  greyscale), and no census line declines one.
- **Tests**: `switch::tests` gains three (a withheld presence script held back by name, scripts that set no presence
  shown, the same script at `Scripts::Run` shown) and `scripted::tests` two; `layout::tests::flowed` replaces the
  decline's test with Examples 8.11 and 8.12, a centred run moved off a start run, and `justify` declined.
- Ledger: no row cites the files. Owner audit files: none edited. Stamps: none named.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the census), one run,
both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10044 of 10044; audit-diff: 0 failed, 0
expected), doc 0, conf 100 (562 of 563, this paragraph's placeholder), fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 0, audit_diff 0, census 0 (27 linked, 4 corpus). Conformance alone on this record is the report's.
