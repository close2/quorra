# 7486 — The launch bands move for the lazy cross-reference index

Session 2910, a parsers round. Status: **accepted**. Context: ADR 7485, which built the index ADR 7414
argued; ADR 7414's fourth step; `doc/checks/launch-path.toml`; ADRs 2666, 2944, 4055 and 4533.

## What moved

The launch walk ran on `round-2910`, release, once, on 2026-12-15. `tools/state.sh launch` prints its
figures. Eight figures left their bands. **Every one of them is lower, and every one is in the open**,
or in the first frame because the frame contains the open:

- the 1023-page row, ISO 32000-2: `open_kinstructions`, `frame_kinstructions`, `open_anon_mib` and
  `open_heap_mib`. Its open no longer holds 101 318 entries filed in a `BTreeMap`, or the vector they
  were sorted in;
- `open_kinstructions` of the five-page row (PDF20_AN001-BPC), of `Well-Tagged-PDF-WTPDF-1.0` and of
  `xfa_filled_imm1344e`, and `frame_kinstructions` of the second of those. Each opens through a
  cross-reference stream, and none of them files it any more.

**No figure rose**, and none left its band upward. The other 41 banded figures stayed inside their
bands. Those include every row's `read_kib` and `read_calls`, so the open reads the same bytes as
before.

## The rule each band follows

Each band follows the rule `launch-path.toml` states for its kind of figure:

- **Instructions**: the observed figure widened by one per cent on each side, rounded outwards. One
  child's figure stands in for the observed range. The figure is an exact count of this program's own
  object, which the file's header measured moving by at most 0.011 % between runs.
- **`open_anon_mib`**: the allocation rule, rounded outwards to a tenth.
- **`open_heap_mib`**: the same rule, rounded outwards to a hundredth.

The 1023-page row's `why` is rewritten. It no longer says that the claim fails to hold of the open. It
names what still grows with the file: the inflate and the predictor of the cross-reference stream,
which no lookup can skip.

## Consequences

- Principle 2's claim, "a 500-page document must reach its first page no slower than a 5-page one",
  is now true of the open for everything except one cost: the decode of the stream that states the
  objects. `doc/todo/42` item 1 names that decode as what is left.
- The clock bands were not judged. This walk ran without `PDFVIEWER_LAUNCH_CLOCKS`. A warm open's
  clock is expected to fall with its instructions, and the merge's walk judges it.
