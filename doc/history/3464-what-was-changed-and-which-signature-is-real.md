# 3464 — What was changed, and which signature is real

A changed place is to be marked on the page by itself, from a strip that belongs to the window, and the same strip tells a real signature from a drawn one.

2026-12-28, `pdf-viewer-product3460`, branch `round-3464`, on round 3463's documents. A design; nothing of it is built and no source changed.

- **The project owner's two impressions were checked.** No viewer was found that marks changes on the open page by itself; Foxit comes nearest. That people trust a drawn frame has
  been measured by others (584 people, November 2026). Pages and dates: [`doc/products/signing-sources.md`](../products/signing-sources.md).
- **Written.** [`doc/products/signature-ideas.md`](../products/signature-ideas.md), twenty-five ideas with a judgement each;
  [`doc/products/signature-layer.md`](../products/signature-layer.md), the design; ADRs 11102 to 11108.
- **Tried.** Thirty-eight documents with one trick each, compared by objects, strokes, words and dots with a small program outside the tree. No single way finds all. Two results
  changed the design: a price changed *between* two signatures is seen only against the first of them, and a file whose signed bytes were altered compares as equal, so
  that the layer has to say that nobody can tell where.
- **Corrected.** ADRs 10900, 10901, 10903 to 10907, 10915, 10925 and 10950 where the new way is better, the five menu maps (two entries renamed), and Okular, which does
  open a signed version. In the plan stage 0 grows by one round and stage 2 by eleven, and stage 8 shrinks by two. `Q2948` was left as it is: its *about 450* and
  *about 140* are now nearer 460 and 150.
- **Not done.** Nobody was watched using the mock-ups. How often a real file is wrongly told to look signed was not measured.
- **Seen in passing**: a document can open itself in full screen (`crates/viewer-host/src/presentation.rs:220`), where the window has no place left to speak. ADR 11106 has it.

**Gates.** Conformance whole, built from this tree after a clean of its package, under the bound: 610 passed, 2 red, exit 101. Red were `records`, which missed this
paragraph and passes with it (run alone afterwards, exit 0), and `teaching`'s stamps, red on the base and naming no file of this round. A first call
ended with 64 before any test, for want of `--` after `tools/bounded.sh`. No other gate was run: no source changed.
