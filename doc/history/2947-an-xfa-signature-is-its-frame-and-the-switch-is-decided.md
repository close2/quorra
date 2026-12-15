# 2947 — An XFA signature is its frame, the census that ranks the slices, and the switch decided

2026-12-15, `pdf-viewer-lane7`, branch `round-2947` on `main` `17468c530`. ADRs 7781 and 7782;
ADRs 7783 to 7788 and Q2448 are unused.

- **Signature** (`xfa_form::layout`): a `signature` field is its frame with no content (page 1517
  leaves it to the implementation, page 567 says it holds no user data), page 54's text-widget margin
  default inside a border; named in the new `Layout::signatures`. `pdf_model::xfa::generated::page_one`
  walks the AcroForm field tree (§12.7.4.1's inherited `/FT`) and, where a `/Sig` field holds a `/V`,
  declines each signature widget by name: the signed state pages 496 and 567 say it displays is not
  drawn (ADR 7781). Three layout remarks whose strings had lost their line continuations now read as
  sentences; one moved into a `const` to keep `lay_container_once` inside its line limit.
- **Census** (`crates/pdf-model/examples/xfa_page_one_census.rs`, new): per `/NeedsRendering` document,
  the decision and everything `Generated` says, then each construction ranked by the documents it holds
  back and the times it is said. Written into `doc/todo/78` section 5 as its command; section 4b's next
  slices are now in its order (rich text, line breaking, a draw's other widgets, non-text captions).
- **Switch** (`pdf_model::xfa::generated::switch`, new): `shown(&Generated)` → `Shown::Generated` (with
  stand-in typefaces and warnings to say) or `Shown::Producer(Held)`; a decline on any page holds back
  page one (ADR 7782). Not wired.
- **Tests**: `layout::tests::a_signature_is_its_frame_and_is_named`; seven in `generated/switch/tests.rs`
  (whole, stand-in, declined, unset, unpainted, signed with a widget, signed without one).
  Ledger: Annex K's rows `implemented` before and after.
- **Seen**: `issue14130` is decided generated with an empty list — its root's `occur` may be zero and it
  has no data; the census line carries the command count so such a page is read before it is trusted.

**Gates.** `final.sh` (`-p` xfa-form, xfa-barcode, pdf-model and their 32 other reverse dependencies;
fuzz, public types changed; pdf-model's walks under `--profile gates`), on the final source: fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (9593 run, 9593 passed; audit-diff: 0 failed, 0 expected), doc 0,
conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0; start and end stamps equal.
conf's one failure: this paragraph's placeholder. This paragraph written, conf rerun on the final
source: conf 0.
