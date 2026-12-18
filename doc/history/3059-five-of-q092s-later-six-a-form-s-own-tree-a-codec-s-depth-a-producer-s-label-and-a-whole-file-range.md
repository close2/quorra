# 3059 — Five of Q092's later six: a form's own tree, a codec's depth, a producer's label and a whole-file range

2026-12-18, `pdf-viewer-lane5`, `round-3059` (`main` at 670bd80ee), an audit round (lane 5, Q092 from the back). ADRs 8669–8673.

- **2370-T11 fixed (ADR 8669).** A form or stored appearance stream with no `/StructParents` kept the enclosing stream's
  parent-tree array, so its `/MCID 0` took the page's element 0's `/Alt`. §14.7.5.2's first method forbids such a
  form's sequences any element: it now runs with the empty tree. Test `a_form_without_a_tree_of_its_own_names_no_element_through_the_page_s`.
- **2369-G04 fixed (ADR 8670).** A `/BitsPerComponent` contradicting Table 87's codec depth (DCT 8, CCITT and JBIG2 1)
  is logged as the new class `model/image-depth-contradicts-codec` (pdf-archive maps it to section 5.1), and the
  colour key is bounded by the codec's depth. Test `a_depth_the_codec_contradicts_is_recorded`, with twins.
- **2387-Y07 answered (ADR 8671).** Confirmed by a run: a pool caller's wait in `own_threads::map` stacks its own
  outer `par_iter` siblings, though never one of `map`'s items. The claim in ADR 3941 and the comments is corrected.
  The code is kept, because rayon has no injected-only wait and blocking deadlocks. Test
  `a_pool_caller_s_wait_stacks_its_own_siblings_and_never_an_item`.
- **2387-Y10 fixed (ADR 8672).** `merge`, `split` and `update` wrote each page's label as `/P` in this reader's bounded
  spelling (`/S /R /St 4000` became `/P (4000)`). `PageLabels::entry` and `merge::label_entry` now restate the
  producer's `/S`, `/St` and `/P`. Tests in `merge` and `update`.
- **2387-Y32 fixed (ADR 8673).** When a whole-file certification's comparison is refused as `RecoveredByScan`, the
  word is no longer withheld and the report says why. Every other refusal still withholds it. The unit test works
  over `Compared`: a genuinely signed recovered fixture needs the signer's key.
- **2368-X11 held.** Its fix is in `content/text/show.rs`, which round 3056's unmerged split rewrites, its
  refused-font path included. It goes first in the round after that merge.
- Each fix's test failed with its change reverted or disabled; Y07's test confirms the finding. Ledger: §8.9.5.1,
  §12.4.2, §12.8.1, §12.8.2.2.2, §14.7.5.2 and §14.7.5.4 stay `implemented`, and no row moved. Teaching: page walk
  Stage 3, text walk Stage 2 and its whole walk, and the signature walk's whole walk and Stages 1–5 were re-read
  whole and stamped. Text Stage 2 and signature Stage 5 each gained one sentence. Audit files: none edited.
  Repair census and classes: 7 of 7 passed.

**Gates.** `final.sh` ran over the four edited crates, their 28 reverse dependencies and conformance. Its exit
statuses: fmt 0, clippy 0, bins 0, windows 0, nextest 100, audit-diff 0, doc 101, conformance 100, fuzz 0, `corpus` 0,
`raster_golden` 0 and `drawn_while_read` 0. Nextest ran 10048 tests: 10044 passed and 4 failed.
- Two of the failures were `viewer-confined::scripts` tests whose script worker missed its 250 ms answer under the
  `-j 8` load. Run alone afterwards, `scripts` passed 10 of 10.
- The other two were conformance tests. One was this paragraph's placeholder. The other was a blockquote in
  `marked.rs` that `doc/md` spells "markedcontent"; it is now prose.
- doc failed on an unescaped `[p]`, now `\[p]`.

The start and end stamps were equal. After those two comment-only fixes, fmt 0, clippy `-p pdf-model` 0 and doc 0 were
rerun. This paragraph was then filled in, and after restamping the three stages that rest on `marked.rs`, conformance alone was rerun on the record: 0 (563 passed).
