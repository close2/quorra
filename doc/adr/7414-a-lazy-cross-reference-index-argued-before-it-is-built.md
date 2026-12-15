# 7414 — A lazy cross-reference index, argued before it is built

Session 2901, an audit round. Status: **accepted as an argument; the construction is its own
round**. Rows: §7.5.4 and §7.5.8.2 (`implemented`, unchanged). Context: review 2326's F11 (group
G6); `doc/todo/42` item 1; ADRs 0180, 1225 and 7413; `doc/checks/launch-path.toml`.

## What holds

`Document::open` reads the whole chain before it can answer one lookup, and the finding holds.
`xref::read_from_startxref` follows every `/Prev` and every `/XRefStm`. Each classic entry is
tokenised, and each stream record is decoded and filed. `XrefTable::fill` then sorts every
statement, deduplicates them and builds the `BTreeMap`. The cost of an open grows with the entries
of every section, while page one needs the records of a few dozen objects. The 1023-page row of
`doc/checks/launch-path.toml` says in its own `why` that principle 2's claim does not hold of the
open. Run `tools/state.sh launch` for the figures; this record states none.

## What the standard allows

Both formats allow a lookup that touches only the record it needs. §7.5.4 NOTE 1 says the fixed
20-byte entry "permits entries in the table to be accessed randomly". Table 17's records are `/W`'s
fixed width, and `/Index` places any number's record by arithmetic. §7.5.6 decides precedence
newest section first, so a number is answered by the first section, in read order, that states it
in use or free.

## The construction, priced in kind

Keep the chain walk at open: the trailers, the offsets of the sections, the decoded data of each
stream and each classic window's subsection ranges. Answer `location(n)` by walking the sections
newest first and reading one record from each section whose subsections hold `n`, with the answer
cached. Five things the whole-chain read gives for free must then be paid for differently.

1. **The statements about the whole chain** are `len`, `object_numbers`, `highest_stated_number`,
   `next_object_number`, `declared_and_unread`, `entries_lost` and `ignored_past_size`. The writer
   (ADR 2362), encryption's walk of every object and the comparison report ask for them. They are
   computed on first ask, so a viewer that only draws never pays for them. The question for the
   build is which of them the open itself asks today.
2. **A classic table cannot be trusted to be 20 bytes an entry.** The reader tokenises because the
   layout "is widely got wrong" (`read_classic_table`), and it realigns a displaced subsection by
   the objects' own headers. Random access then needs each subsection's layout proved once, and a
   tokenised fallback where it fails. Both readings must give one answer, or the oracle loses
   principle 5's guarantee that `interpret` is a function of the bytes alone.
3. **A stream's data is still decoded whole.** Flate has no random access, so a lazy index saves
   the filing of records and not the inflation. How the open's instructions split between those two
   decides whether the build is worth a round, and that is the first measurement.
4. **The repair log of the chain becomes "so far"**, like every other object's (`Document::repairs`
   already says so). ADR 7413 just made the chain's parser repairs complete at open. A lazy index
   keeps the section-level repairs at open, because the walk still reads every section's frame, and
   moves record-level ones (a realignment, a record cut short) to the first lookup that reads them.
5. **`MAX_XREF_ENTRIES` and Table 15's `/Size` rule** are applied at filing time today. Done lazily,
   the budget becomes a bound on what is cached, and the past-`/Size` rule a test at lookup time.

ADR 1225 §6 priced the linearised half of this (a lazy `/Prev`, §F.3.4) at under a millisecond and
left it open. The construction above contains it: a section never asked for is never read.

## The decision

> **Amended by ADR 7485 (session 2910)**: the measurement put filing at 30.5 M of the open's 59.85 M
> instructions and the decode at 24.65 M, so the index was built; ADR 7486 moved the launch band.

The construction is not built in this round. Lane 3 holds the one performance slot, and principle
2's rule is that an optimisation is justified by a benchmark. The build round does four things, in
this order:

1. It runs the finding's first measurement. `crates/pdf-syntax/examples/callgrind_open.rs` under
   callgrind, on `doc/ISO_32000-2_sponsored_EC3.pdf` and `doc/PDF20_AN001-BPC.pdf`, attributes the
   open's instructions to `read_records`, `read_classic_table`, `fill` and the stream decode.
2. It builds the index only if filing, not decoding, is the share worth taking.
3. It adds the finding's test, a counter of records materialised: an open reads no more of a
   cross-reference stream than page one needs.
4. It moves the 1023-page row's `open_kinstructions` band by its own ADR and rewrites that row's
   `why`.

## Consequences

- F11 is closed as argued. The construction becomes its own round, review 2326's G6 build, and
  `doc/todo/42` item 1 remains its home and names this record.
- Nothing in the launch gate moves in this round, and no launch walk was run for it.
