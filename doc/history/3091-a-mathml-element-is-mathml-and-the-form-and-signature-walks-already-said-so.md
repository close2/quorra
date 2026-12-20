# 3091 — A MathML element is MathML's, and the form and signature walks already said so

2026-12-20, `pdf-viewer-lane5`, branch `round-3091` on `main` `c7ae6b6e1`. ADR 8926 (8927 to 8933
unused); no question. Lane 5, audit queue entry Q090 from the back, its glyph walk (2321-W39 to W44)
left to lane 6.

- **2325-Y12, held and fixed** (ADR 8926). ISO 32000-2 §14.8.6.3 names `MathML`'s namespace and
  says "Namespaces identified in this subclause do not require a RoleMapNS entry"; §14.8.6.2 lets an
  element end in it. `Tree::mapped_role` answered `Nonstandard::Foreign` for it, so a host told a
  person a conforming file's `mi` was unmapped. `Nonstandard` gains `MathMl`, kept an `Err` by
  choice (`math` is not one of §14.8.4's types). `viewer-accessibility` maps `math` to
  `Role::Math` and describes every other `MathML` element as `MathML`'s word — the platform mapping
  is a documented choice, the clause states none. PDF/UA's namespace check reads the new answer in
  place of its string comparison; the accessibility census no longer counts `MathML` as undefined;
  the confined wire carries it as value 5, greeting `PDFVCF25` to `PDFVCF26`. Tests on hand-built
  trees in `structure::tests` (a `Formula > math > mi`, and a `math` elsewhere still `Foreign`) and
  `viewer-accessibility`'s `tree`, and the confined round trip carrying one `MathMl` node.
- **2321-W46 to W50 and W54, stale.** Each sentence the audit named was already corrected on `main`:
  the form walk by `8432abe7e` (W46 `CommitField { field, by }` and `form_selection`, W47 the
  question card first, W48 the three other regeneration paths, W49 the four levels) and `10601666c`
  (W50 the lost worker and its restored realm); the signature walk by `10601666c` (W54 the `EdDSA`
  exception, `signed_bytes` handing `eddsa::verify` every range whole). Each checked against the
  code as it stands (`command.rs`, `editing.rs`, `client.rs`'s `Cause`, `DEADLINE`, `MAX_DEATHS`,
  `signature.rs::signed_bytes`); neither walk was edited.
- **Teaching**: the page walk's stage 7 (on the confined protocol) and the text walk's whole walk and
  stages 2 and 4 (on `structure.rs`) re-read whole; none describes the wire byte, the greeting's
  number or `Nonstandard`, so nothing changed; all four stamped. `doc/ui-boundary.md` names the new
  greeting, and stage 7 (which rests on it too) was stamped again after that edit.
- **Ledger**: §14.8.6.3 stays `implemented`, its row gains the test and ADR 8926. **Queue**: Q090's
  seven entries marked (one FIXED, six STALE with the commit).

**Gates.** `final.sh` over `pdf-model`, `viewer-accessibility`, `viewer-confined`, `viewer-core` and
every reverse dependency (32 crates): fmt 0, clippy 0, bins 0, Windows lint 0, rustdoc 0, corpus 0,
raster_golden 0, drawn_while_read 0, fuzz 0, stamps equal; nextest 100 (9 338 of 9 576; audit-diff
failed 238, expected 0): 234 are the shared GPU's hung marker refusing every hardware section
(`render-gpu`, `render-raster`, `viewer-device`, `quorra-draw`), and four `viewer-ffi` tests failed
building their cdylib on "No space left on device" and pass on a rerun (10 of 10). Conformance 100
on two `greetings` tests (`doc/ui-boundary.md` still said `PDFVCF25`); after that sentence and stage
7's stamp, conformance without `records` 0 (562 of 562). Then `records` alone, on this paragraph: 0.
