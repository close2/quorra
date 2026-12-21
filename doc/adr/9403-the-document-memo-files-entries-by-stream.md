# 9403 — The document memo files its entries by stream and keeps its order of use as an index

Status: accepted. Answers review 2388's Y08; amends ADR 3999's memo.

## Context

The document memo of rasters, image reports and profiles kept each kind in a list scanned linearly
at every image `Do`: a miss scanned three lists, and an eviction scanned all three for the least
recently used entry and removed it from the middle of a vector. A page of n distinct images cost n²
under the memo's lock, and a long session grew the lists every later `Do` scanned.

## Measurement

User-space instructions (`perf stat -e instructions:u`, `--profile gates`) over a page of n distinct
1×1 `DeviceGray` images interpreted twice against one `FontCache`: 12.20 G with the lists and 8.33 G
filed by stream at n = 20 000; 56.2 G and 40.3 G at n = 40 000. The lists' share grew four times for
twice the images. What remains superlinear is outside the memo and is not this decision's.

## Decision

Rasters and reports are filed in a `HashMap` by their stream's address, each address holding the
short list of entries under it; the order of use is a `BTreeMap` keyed by (last use, serial), which
eviction pops from the front. An entry holds the stream's `Arc`, so its address cannot be reused while
it stands. What it costs is a second structure kept in step with the first, written only by
`Held::enter`, `used_again` and `Held::make_room`.
