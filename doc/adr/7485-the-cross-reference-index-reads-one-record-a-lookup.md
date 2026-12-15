# 7485 — The cross-reference index reads one record a lookup

Session 2910, a parsers round. Status: **accepted, built**. Rows: §7.5.4, §7.5.6 and §7.5.8.2
(`implemented`, unchanged). Context: ADR 7414, which argued this construction and set its four steps;
review 2326's F11 (group G6); `doc/todo/42` item 1; ADRs 0180, 0677, 3257, 3305, 5806 and 5933.

## The measurement (ADR 7414's first step)

`crates/pdf-syntax/examples/callgrind_open.rs` under callgrind, built `--release` with line tables, one
open each. The instruction counts attribute the open to the four places ADR 7414 named. The figures
are inclusive, and each is a callee's whole cost under the caller it was inlined into.

| | ISO 32000-2 (one stream, 101 318 entries) | PDF20_AN001-BPC |
|---|---|---|
| the whole run | 59.85 M | 697.9 k |
| the stream decode (`decode_with_parms_reported`) | 24.65 M, 41.2 % (inflate 9.39 M, predictor and its copies 15.26 M) | 101.5 k, 14.5 % |
| `read_records` and its pushes (the stream reader less its decode) | 15.61 M, 26.1 % | 94.2 k, 13.5 % |
| `XrefTable::fill` (sort 3.12 M, `BTreeMap` bulk build 8.24 M, the rest of the chain walk) | 14.88 M, 24.9 % | 61.1 k, 8.8 % |
| `read_classic_table` | absent: neither file has a classic section | absent |

**Filing is 30.5 M of the 59.85 M, and decoding is 24.65 M.** So by ADR 7414's own test the build is
worth a round: filing is the larger share and the one a lazy index removes. The small file's open is
mostly the process's fixed costs, so it ranks the same way at a scale where nothing is at stake.

## The construction

The open walks the chain as before: every trailer, every section's frame, each stream inflated whole
(Flate has no random access), and each section's repairs. What changed is what a section leaves behind.

- **A cross-reference stream keeps its decoded records** (`StreamRecords`): `/W`'s layout, and
  `/Index`'s pairs as *runs*, each with the record its first number starts at. §7.5.4 NOTE 1 says the
  fixed-width entry "permits entries in the table to be accessed randomly". Table 17's records are
  fixed width, so a lookup reads the one record its number falls in.
- **`XrefTable::location` asks the sections newest first**, and the first section that states the
  number, in use or free, answers. That is §7.5.6's "most recent copy" read one number at a time.
  Within one section, an in-use statement outranks a free one, and the earlier of two in-use statements
  wins, which is the order `fill` already gave statements of one read position.
- **The whole chain is filed on the first question that needs every number** (`Whole`, behind a
  `OnceLock`): `len`, `object_numbers`, `highest_stated_number`, `next_object_number`, a scan, a
  revision laid over, a compressed object entered. It runs `fill` exactly as before. `is_empty`, the one
  whole-chain question the open asks, is answered by the newest section's first in-use record, because
  nothing outranks it.

**The table stays a function of the bytes.** Both readings are computed from the same immutable bytes,
and `the_lazy_index_and_the_filed_table_agree` holds them to one answer. It asks every number up to two
past the highest stated, for every table read from `doc/` and pdf.js's corpus, both ways. The cache is
interior, so `Document` stays immutable.

ADR 7414's five items, paid:

1. **Whole-chain statements on first ask.** The open asks only `is_empty`, answered as above.
   `entries_lost`, `chain_cut` and `ignored_past_size` were section-level all along and stay so, and
   `declared_and_unread` asks the sections as a lookup does.
2. **A classic table keeps being tokenised.** Its subsections are realigned by the objects' own headers,
   and a proved-once 20-byte layout would be a second reading to keep in step with the first. A classic
   section is filed when it is read, sorted per section (`Indexed`), and answers by binary search. That
   costs it nothing over the open's old sort, so there is one reading and nothing for it to disagree with.
3. **The decode stays whole**, as ADR 7414 said it must.
4. **No repair moves.** A stream's record-level outcomes are section-level here. A record cut short ends
   a run at open. A type 1 or 2 record with no second field refuses the section, and only a `/W` that
   gives that field no bytes can write one, so only such a stream is scanned at open
   (`refuses_a_record`). An unrepresentable record is found by ADR 3561's pass, as before. So the
   chain's repairs are still complete at open.
5. **`MAX_XREF_ENTRIES` and Table 15's `/Size` rule.** A kept stream is charged its runs' record count,
   a bound on its in-use entries known without reading one. A section the bound refuses is read again
   against the exact remainder (`Budget`), so the budget refuses what it refused before. The past-`/Size`
   rule is applied at lookup, and the open reads only the runs that reach past `/Size`: none, for a file
   that keeps to its own `/Size`.

**Three bounds keep laziness from costing more than filing.** Past 16 sections (`LAZY_SECTIONS`), the
chain is filed at its first lookup. A number every update left alone is asked of every section, and a
file of hundreds of updates would pay that walk on every object. Past 64 runs (`LAZY_RUNS`), a stream is
filed when read. Past 32 MiB of kept records across the chain (`MAX_RETAINED_RECORD_BYTES`), so is
every further stream. A kept stream holds its bytes, where a filed one holds nothing per free entry
(ADR 3257). `walk_revisions` files each section as it reads it, so ADR 5806's bound on that walk holds
as it did.

No per-number cache was added. `Document` caches every object it parses, so a number is looked up about
once, and a walk of a few sections costs less than a map's insert.

## The result and the test (ADR 7414's second and third steps)

`callgrind_open` after: **ISO 32000-2 25.25 M (−57.8 %)**, now the decode and little else, and
PDF20_AN001-BPC 608.9 k (−12.8 %). `an_open_reads_only_the_records_page_one_needs` opens ISO 32000-2
and resolves the catalogue, the page tree down to page one, and page one's resources and contents. It
holds the records decoded to at most 100 of 101 318, and the chain unfiled. The launch gate's 1023-page
row moves by ADR 7486.

## What is left

The open of a stream-table file is now its inflate and its predictor. §7.4.4.4's PNG `Up` predictor
makes each row depend on the row before it, so neither can be skipped for a lookup. The predictor and
its copies (15.26 M) cost more than the inflate (9.39 M), and that is the next measurement
`doc/todo/42` item 1 names.
