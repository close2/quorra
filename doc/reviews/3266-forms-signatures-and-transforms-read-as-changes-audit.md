# Review 3266 — Forms, signatures and transforms, read as changes

2026-12-24. A read-only audit of half of round 3256 (`3d0e67bb3`, the written fixes of rounds 3249, 3250 and 3251, built and judged)
before its train lands: signatures, transforms, syntax, scripts, FormCalc, XFA forms, the virtual file system and fuzzing. Round 3265
reads the drawing half. It was read twice; the second pass took what the first had left and found C07 to C11. It was worked in the worktree `pdf-viewer-audit3266`, at that commit. Nothing was built or run; every finding
rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3266-forms-signatures-and-transforms-read-as-changes-audit/findings.json). **1 high, 2 medium, 8 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3266-C01 | medium | a note named by a marked-content reference's `/StmOwn`, by `/3DA` or by a 3D measurement reads as a forbidden change when it is edited or deleted, where the signature permits it | 3256 (ADR 9893) |
| 3266-C02 | medium | a script queued behind a question still reads the old value of a choice field, and old layers and annotations, after the answered script changed them | the base's defect, mended in part (ADR 9886) |
| 3266-C03 | low | a script that makes more than 4 096 different edits makes none, three properties on each field of the census's largest form among them; it is not stopped either, only ignored at its end | 3256 (ADR 9885) |
| 3266-C04 | low | the fields a refused trigger carried never reach the realm | older; ADR 9886 rests on it |
| 3266-C05 | low | a font program after `stream` with no line end loses its first line where an indirect `/Length` is wrong | 3256 |
| 3266-C06 | low | the search for restated words misses a character reference with leading zeros | gap in a function 3256 wrote |
| 3266-C07 | **high** | an object that has `/FT` is ranked as a field even where the signed file uses it as its layers' configuration, so an update can switch layers and be read as a fill, or as a time stamp that no level counts | the base's; ADR 9893 closed the annotation's half |
| 3266-C08 | low | `/T` names an annotation in a hide action only, and is taken for one in a go-to-embedded action and an article's bead too | 3256 (ADR 9893) |
| 3266-C09 | low | an XFA data value whose picture fails is left in the packet marked as a data group | 3256 (ADR 9889) |
| 3266-C10 | low | an overwrite is refused where the mode cannot be set though it is right already | 3256 (ADR 9895) |
| 3266-C11 | low | a tiling cell read and kept leaves its request on a shading the page cut, which then shows holes outside the region | older |

**C07 is the one that weighs on the train.** A changed file reads as unchanged, even where its signature permits no change. Main
has the same fault, so the train makes nothing worse; it closes one half of the hole and its ADR's rule names both. C07 and C01 are
one repair: C07 alone would refuse the filling of a field that a marked-content reference names.

## The questions, answered

1. **Signatures.** Can a changed file read as unchanged? Yes, by C07, and in a small way by C08. C01 is the other direction. Nothing
   else was found: the comparison's new bounds all end in a refusal or an undecided answer. Signature
   identity, the fields walked once, and the certificate status asked of the issuer's own key were each followed through the code.
2. **Redaction.** Can removed text survive? No way was found, in two readings; C06 is a warning not given. C11 changes a mark that
   should stay. The order of the walk's frames, the cut shadings and the associated files hold.
3. **Losses in a save, a split, a merge or an edit.** None found. ADR 9917's listing gives each edit the page the person chose, also
   where one page object is listed twice. The total for a cross-reference chain counts the same bytes in both readers of it.
4. **Scripts.** C02, C03 and C04.
5. **XFA.** C09. The changed functions of all 23 files were read with their surroundings. Layout, merge, binding, occurrence and the
   lookups give the base's answer outside the finding each hunk names. The faster lookups by name and by identifier give the node
   the old scans gave, the order of a form's containers before a prototype's included. The new bounds on pagination and on layout text report themselves.
6. **Cost on a clean file and on page one.** None found: what the round added to the parser is on the malformed path.
7. **Clauses.** C01's sentence in ADR 9893. No misquotation was found in the source diffs read.
8. **Joins.** Found by comparing the files each round's commit changed. Round 3209 shares `page_tree_edit.rs`, `view/writing.rs` and
   `pdf-transform/src/update.rs` with this half, and round 3214 shares `variable_text.rs` and `view/writing.rs`; rounds 3230 and 3234
   share none. In each shared file both rounds' rules stand.
9. **Is `HasValue(x[*])` an error?** It is a sound reading and not one the XFA text states. Page 1068 has an error where a function's
   "description of the formal arguments stipulates that it must be a single value", and says so of "most other" functions than those
   page 1067 gives as examples. Page 1117 describes this function's argument and stipulates nothing of the kind. The answer can stay;
   the comment at `crates/pdf-formcalc/src/eval.rs:1006` should call it a choice.

## Tests that would pass without their fix

The record names F08, F09, F11, H09 and the lookups of `som` and `views` as untested. Each was read and does what it says: F08's test
for an element with no parent answers as the old search of the top elements did, F09 charges a cell where it is read, F11 hashes each
signature once, and H09 changes comments. All but H09 are matters of cost, so a wrong answer would show in existing tests and a
lost saving would not. None is filed again here.

## Looked wrong, and holds

- A run stopped by its budget of edits leaves no half-made state in the realm: what it touched is put back.
- `/C` and `/S` as objects of their own follow the renames of a merge, whichever number they have.
- A child of a kept structure element that holds no content is itself kept, in its place, and its identifier is counted.
- A number read in part keeps its written form, so `5.0.0` is now a real. No reader in this half was found to go wrong by it.
- A shading the page paints again elsewhere keeps the producer's entry, with the colours the region covered in it. The module's rule
  counts a colour as located wherever the shading would paint it, clip or no clip, so those are also located outside the region.
- Page set entries inside page sets are now queued in document order. It is the order the base's arithmetic gave, and right also
  where a page area was refused.
- `content_suite.rs` gains one module, and `thumbnails.rs` drops from its list one file that now agrees.

## Not settled

- C07 was followed through the code from the comparison to its answer and not run; its test is the first thing to write.
- C05 and C06 need files that are broken or odd; none is held.

## Not read

- In `xfa-form`, what lies away from every change in `layout.rs`, `layout/paginate.rs` and `layout/rich.rs`.
- The conformance ledger's notes.
- The C ABI, the windows and the printing code, which are no part of this half.

## Fix groups, in order

No two share a file, so they can run beside each other.

| group | findings | owns |
|---|---|---|
| G1-signatures | C07, C01, C08 | `crates/pdf-signature/src/revision.rs`, `src/revision/reach.rs`, `src/revision/tests/what_a_change_was.rs`, a new ADR |
| G2-scripts | C02, C03, C04 | `crates/pdf-script-worker/src/client.rs`, `tests/end_to_end.rs`; `crates/pdf-script/src/engine/{mod,choices,members,annotations}.rs`, `tests/{members,bridge_cost}.rs`; `crates/pdf-model/src/view/script_model.rs`, a new ADR |
| G3-syntax | C05 | `crates/pdf-syntax/src/parser.rs`, `src/document/parsing.rs`, `tests/stream_keyword_padding.rs` |
| G4-redaction | C06, C11 | `crates/pdf-transform/src/redact/{traces,tiling,located}.rs`, `tests/redaction_walk_state.rs` |
| G5-xfa-data | C09 | `crates/xfa-form/src/datasets.rs` |
| G6-files | C10 | `crates/quorra-transform/src/bin/quorra-transform/files.rs` |
