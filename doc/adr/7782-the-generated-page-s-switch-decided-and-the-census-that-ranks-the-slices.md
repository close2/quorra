# 7782 — The switch's decision as a pure function, and the census that ranks the slices

Session 2947. Status: **accepted**. Context: ADR 4294 § "How the generated page is switched on",
`doc/todo/78` sections 4b and 5. It moves no ledger row and wires nothing.

- **The decision.** `pdf_model::xfa::generated::switch::shown` takes a `Generated` and returns
  `Shown::Generated` where nothing was declined, no font was undrawn, no character unset and no image
  or barcode unpainted, and `Shown::Producer` with every one of those otherwise. A typeface `/DR` did
  not supply (page 58 permits the stand-in) and a layout warning (page 277) do not hold the page back
  and are returned beside it, to be said. It borrows from the `Generated` and decides nothing else.
- **A decline anywhere holds back page one.** A layout remark carries no page, and the layout lays out
  the whole form, so a construction declined on a later page also keeps the producer's page one. This
  is the conservative reading of ADR 4294's "a page this program generated whole", recorded as a choice
  (the orchestrator agreed it, 2026-12-15); a round that gives remarks a page may narrow it.
- **Not wired.** Wiring puts the read and merge beside the device's bring-up and retakes the
  `xfa_filled_imm1344e` memory band (ADR 4294), which is a perf round of its own.
- **The census** is `crates/pdf-model/examples/xfa_page_one_census.rs`, written into `doc/todo/78`
  section 5 as its command, not its table. It prints, per `/NeedsRendering` document, the decision and
  everything `Generated` said, then each construction that holds a page back by the documents it holds
  back and the times it is said; that ranking orders section 4b's next slices. A generated page's line
  carries its command count, because a page the layout placed nothing on and declined nothing in is
  decided whole and should be read before it is trusted.
