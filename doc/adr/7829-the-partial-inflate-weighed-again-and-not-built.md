# 7829 — The partial inflate of a cross-reference stream is weighed again, and not built

Session 2953, a perf round. Status: **accepted; nothing built**. Rows: §7.5.8 and §7.5.8.4
(`implemented`, unchanged). Context: ADR 7702, which this amends; ADR 7749, which removed the
classic table's repeated reading from a hybrid file's open and left that open as its stream's
inflate; ADR 7485, whose lookup reads one record; `doc/todo/42` item 1.

## The question

ADR 7702 declined to inflate a cross-reference stream only as far as the records page one asks for,
because on the common shape the furthest record is the stream's last. ADR 7749 then cut ITU-T
H.264's open from 222.85 M to 72.00 M instructions, and what is left of it is mostly the inflate of
its `/XRefStm`, where page one asks for nothing past the first few records. Does that shape now pay
for the construction?

## The measurement

`callgrind_open` (release, line tables, one open on disk) over all 50 documents in `doc/` and the
three pdf.js rows of `doc/checks/launch-path.toml`, on `main` `97a648919`; "stream" is
`filter::decode_with_parms_reported` inclusive, that is the inflate and the predictor. Page one's
furthest record is from a probe (removed) on `entry`, under the walk of
`an_open_reads_only_the_records_page_one_needs` (catalogue, page tree to page one, its resources
and contents), counted from one, against the records the stream carries. A process's own start is
about 0.40 M of each open.

| document | open | stream | page one's furthest record |
|---|---|---|---|
| **launch set:** ISO 32000-2 | 16.19 M | 15.59 M | 109 150 / 110 219 |
| Well-Tagged PDF 1.0 | 1.04 M | 0.53 M | 2 973 / 2 985 |
| PDF20_AN001-BPC | 0.59 M | 0.08 M | 184 / 185 (and 3 / 62, the first-page stream) |
| `bug1815476` | 0.75 M | 0.06 M | not probed; at most 0.06 M to save |
| `xfa_filled_imm1344e`, `opt_demo` | 0.48 M, 0.36 M | none decoded | — |
| **early:** ITU-T H.264 (`/XRefStm`) | 72.00 M | 42.89 M | 5 / 114 669 |
| ITU-T X.690 (`/XRefStm`) | 2.90 M | 0.61 M | 5 / 3 605 |
| ISO TS 32004, 32001, 32003 | 0.85, 0.59, 0.61 M | 0.34, 0.14, 0.13 M | 23 / 1 762, 22 / 628, 23 / 610 |

The other 28 documents with a stream read page one's records at 96 % or more of their largest one,
as ADR 7702 found (XFA 3.3 30 385 / 30 561, XFDF 3.0 27 502 / 27 518, IOGP 373-07-02
35 479 / 35 526). H.264 is a Microsoft Word file: a hybrid whose classic table of 114 685 entries
is read whole at open (§7.5.8.4 sends a lookup to the stream only after the table), and whose
stream inflates 222 728 bytes to 802 683, about 53 instructions a decoded byte.

## The decision

**Not built.** What it would buy: on the launch set, at most about 0.15 M (ISO 32000-2's last 1 %);
on H.264 at most 42.9 M of 72.0 M, and about 1 M over the other four early documents. H.264's open
would still read its whole classic table, so it would still grow with the file, at about 29 M.

What it would cost is ADR 7702's two items and a third, which decides it: **the bound cannot be kept
exact.** A stream that inflates past `Limits::max_stream_len` is refused today
(`FilterRefusal::TooLarge`), so `decode_direct` reads no section: a hybrid's `/XRefStm` is then a
cut chain (`XREF_CHAIN_CUT`), and a file whose only section it was is read by its headers. A
decoder that stops at page one's records cannot know that until it reaches the end, so either a
file's locations would depend on when a number was first asked, or the decode would stop at
`/Index` × `/W` bytes and a stream refused today would be read. The second is a different reading
of Table 17, not an optimisation; it is not taken here. `STREAM_DATA_DAMAGED`, the entries a short
stream `lost`, its `unread` subsections and the `MAX_RETAINED_RECORD_BYTES` charge would each move
from the open to a later lookup as well.

**Reopened when** a row of the launch set (or a document added to it) spends a large share of its
open on a stream whose page one asks only for early records, or when the owner reads Table 17 to
say the bytes past the stated records are not the section's.
