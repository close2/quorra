# 7749 — A classic table is read once, and by its layout where an entry keeps it

Session 2943, a perf round. Status: **accepted, built**. Rows: §7.5.4 (`implemented`, unchanged;
its note now says both readings) and §7.5.8.4 (`implemented`, unchanged). Context: ADR 7702, which
left the hybrid ITU-T H.264 open as the next measurement; ADR 7485 item 2, which kept the classic
table tokenised; ADR 0809, which reads a file on disk through windows; `doc/todo/42` item 1.

## The measurement

`crates/pdf-syntax/examples/callgrind_open.rs` under callgrind, built `--release` with line tables,
one open of `doc/ITU-T-H.264-202606.pdf` on `main` (`d1824a272`): **222.85 M instructions**. Of it,
the `/XRefStm`'s inflate is 42.89 M. Nearly all of the rest is the classic section of 114 685 entries,
and its composition answers the question the brief asked:

- **Not the hybrid merge, and not a repair.** Neither §7.5.8.4's reading nor any repair path is among
  the functions above 1 % of the open.
- **The table is read about 2.8 times.** The lexer read 4.82 M digits, against 15 digits for each of
  114 685 entries, which is 1.72 M for one reading. On disk, `FileBytes::parse_from` reads a section
  from a 64 KiB window and doubles the window, *reading again from its start*, whenever the reading
  used all of it. A 2.3 MB table is read through 64 KiB, 128 KiB … 2 MiB and then the rest: seven
  readings, which add up to about 2.8 tables.
- **Each reading tokenises every entry**, about 330 instructions an entry: three `next_token` calls,
  the number parser's digit loop and the token `match`. Filing (`Statements::of_classic`, the sort in
  `Indexed::of`, the vectors' growth) is about 10 M, and the windows' reads and zeroing about 7 M.

## The construction

**One reading, to the end the subsection states.** A classic entry is "exactly 20 bytes long"
(§7.5.4), so when the window runs out inside a subsection, the subsection header's count says where
the subsection ends. `note_subsection_reach` reports that end, plus one more `SECTION_WINDOW` for the
trailer, as how far the reading looked. `parse_from` then makes the next window that long, instead of
twice as long. The reading decides nothing new: the next window is read from its start by the same
rules, and a count that the entries do not bear out ends the reading where the entries end. **The
reach is capped at the section's entry budget.** That budget is `MAX_XREF_ENTRIES` less the sections
read before, which is all the in-use entries the section may state. So a hostile count cannot ask
for more bytes than a section the budget accepts could need. Past the cap the window doubles.

**An entry that keeps the layout exactly is read by it** (`fixed_entry`): ten digits, a SPACE, five
digits, a SPACE, `n` or `f`, and one of "SP CR, SP LF, or CR LF". That is the item ADR 7485 kept
tokenised: "a proved-once 20-byte layout would be a second reading to keep in step with the first".
This is not that construction. Nothing is proved once and then sliced by stride. Each entry is
checked on its own twenty bytes, starting where the lexer's next token would start, and **wherever
the twenty bytes are exactly the layout, the fixed reading is the tokeniser's reading**:

- the same two integers and one-letter keyword;
- no repair;
- the end-of-line it consumes is white space the lexer would skip before its next token.

Any other entry is tokenised: 19- and 21-byte entries, a comment, a sign, an `n` followed by another
regular byte, `outline_goto_action.pdf`'s overrun count. So every repair, the realignment, the
unread-range bookkeeping and the trailer search are reached as they were.
`a_fixed_entry_reads_as_its_tokens` holds the two readings to one answer. Six entries keep the layout
and nine do not; for every one that keeps it, the lexer's three tokens, its empty repair log and its
next token match the fixed reading. `a_classic_table_longer_than_a_window_reads_the_same_on_disk_as_in_memory`
opens three tables of 10 000 entries both ways (whole, a count one past the entries, and a 19-byte
entry past the first window) and compares the trailer, the repairs, the numbers and the objects.

No `unsafe`, no new allocation, and no budget moves. CLAUDE.md principle 3's budgets are unchanged:
`MAX_XREF_ENTRIES` charges the same in-use entries, and the window is still bounded by the file.

## The result

Callgrind, one open each, the same build profile, `main` against this branch:

| document | `main` | window sized | **both (built)** |
|---|---|---|---|
| ITU-T H.264 (hybrid; 114 685 classic entries) | 222.85 M | 110.13 M | **72.00 M (−67.7 %)** |
| PDF 32000-2008 (126 989 entries) | 192.65 M | — | **32.31 M (−83.2 %)** |
| ICC.1:2001-12 | 24.20 M | — | **5.84 M (−75.9 %)** |
| ISO 19444-1 preview | 23.21 M | — | **5.52 M (−76.2 %)** |
| ITU-T X.690 (hybrid) | 5.13 M | — | **2.90 M (−43.5 %)** |
| ISO 32000-2 (a stream, no classic table) | 16.19 M | — | 16.19 M |
| PDF20_AN001-BPC | 592.8 k | — | 590.7 k |

All 50 documents directly in `doc/` were measured: none rose. The 20 with a classic table fell by
12 % to 83 %, and the others by about 2 k instructions, the open's own code. H.264's
open is now its stream's inflate (42.89 M, 60 %) and about 26 M of classic reading, which is
filing, the windows and each fixed entry's checks.

## What it costs

There are two places that know a classic entry's shape: the tokeniser and `fixed_entry`. The test
holds them to one answer, and the function's comment says why that is the price of the 38 M. The
window's reach is one more statement about how far a reading looked. `parse_from` already accepts
that kind of statement from a stream's `/Length` (ADR 0809).

## What is left

H.264's stream inflate (42.89 M) is ADR 7702's question, answered there for the common shape. On
H.264 the stream's furthest record that page one asks for is record 4 of 114 669, so a partial
inflate would pay on this file. ADR 7702's costs (the repairs move off the open, and the budget is held
across calls) are unchanged, and it is not reopened here.
