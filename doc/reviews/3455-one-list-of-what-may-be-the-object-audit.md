# Review 3455 — One list of what may be the object, read by somebody else

2026-12-27. A read-only audit of `b8e422ab8` (round 3444's answer to review 3454, on train AA). It was worked in the worktree
`pdf-viewer-audit3455`. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix round
writes first.

Findings: [findings.json](3455-one-list-of-what-may-be-the-object-audit/findings.json). **6 high, 1 medium, 2 low.** One fix group.

| id | severity | what | new here |
|---|---|---|---|
| 3455-C01 | high | An update's own table entry that this reader cannot read is passed over, and the signed object told as unchanged | no |
| 3455-C02 | high | An entry that leads to a comment or white-space before the header counts as right | no |
| 3455-C03 | high | The rule of the nearer place is dropped where the entry leads into the signed bytes | no |
| 3455-C04 | high | A string between two objects hides a damaged writing | no |
| 3455-C05 | high | A damaged object stream whose dictionary holds text like a header leaves the list | no |
| 3455-C06 | high | A signed member that both states read as null is not asked after | no |
| 3455-C07 | medium | An object stream that states `/N` twice is taken for a sound one | the function is |
| 3455-C08 | low | Four guards no test holds | in part |
| 3455-C09 | low | ADR 10499 and two comments say more than the code does | in part |

**The patch may be gated as it stands.** It closes the five highs of review 3454, and none of the six here comes with it: each is a file that
the base also tells as unchanged. Holding it back would only bring the five back. The six are still open doors, so the crate should not be
called done.

## The rule

One list and one way off it is the right shape. What is on the list holds up better than what decides whether it is asked.

**When the list is not asked at all** (C01, C02, C06). Three gates stand before it, and each takes "read at its entry" for more than it says:

- an entry of the update that was not read falls back to the signed one, so both tables agree;
- an entry that leads to a comment before the header counts as leading to the header;
- a member's extent is its stream's, whether or not the stream holds it.

**How a place leaves the list** (C03, C04, C05). A string, a comment and a stream's data hide what they hold. The scan proves that for an
object's own string, and not for one that stands outside every object. The rule of the nearer place is not asked for every entry.

**How a reader can arrive at a writing.** Checked from the code of the readers:

| way | on the list |
|---|---|
| the scan for headers (`header_start`): digits, white-space, digits, `obj` | yes, each |
| the parser at an entry: a sign, a generation past 65 535, comments between the tokens | yes; a comment makes it any object's |
| an object number past 32 bits | yes, any object's |
| the rebuild's object streams (`/Type /ObjStm`) | yes, and those with `/N` and `/First` alone; not where C05 has it |
| a damaged dictionary (`damaged_dictionaries`) | yes, by its header |
| the update's own table | no (C01) |

## The reverse: honest updates

No honest update was found to be newly refused, but for what the ADR names. What a person is told:

| file | answer |
|---|---|
| linearised, or hybrid (§7.5.8.4), entries right | nothing is looked for |
| several honest updates, each entry right | nothing is looked for |
| an object written twice by one update, the entry some bytes off the second | no change: the first stands before it and is no nearer |
| the same, the entry some bytes off the first | a change nobody can rank, even where both say the same |
| an attached PDF without compression, its `/Length` a number | no change: the data are passed over |
| the same, its `/Length` an object of its own, and an entry off | a change nobody can rank; the ADR says so |
| text like a header in a string or a comment of a sound object | no change |
| entries a few bytes off when the file was signed | no change, unless an update has a later place for that number, or one for any object |
| an object that was null when signed | the same |

The last two are new with this patch, and one damaged object that may be an object stream refuses every such object at once. That follows from the
rule, and by this reading only a broken update does it. The census was not run again, and it does not price this: the writer says so too.

## `Document::packed_at`

- **Bounds.** It decodes within the caller's allowance, counts data without a filter as well, and after one stream that was not read no other is.
- **Encryption.** It reads through `parse_at`, so the stream is decrypted under its own number. One that does not decrypt is unread.
- **`/Extends`.** Not followed, and rightly: the other stream is a place of its own on the list.
- **A filter that fails, a header cut short, offsets out of order, an `/N` by reference:** unread, so any object may be in it.
- **Callers.** One, `unread.rs`. Nothing on the path of opening or drawing a page calls it.
- It leaves repairs in the log of the document at hand, and it can charge that document's allowance for refused streams, once.

## Work

Linear. Headers, scan and the first readings take the bytes once each; the second readings and the object streams have an allowance each. A run of
places that may be any object's is searched and not walked. Memory follows the pairs an object stream lists. By the 16 MiB bound a small
file can make that about a million numbers, some tens of megabytes; this is an estimate and was not measured. The counted tests are not changed
by the commit, and by reading they still count what they counted.

## The tests

Read, not run. Each finding of review 3454 has its rows, with a twin that is no change. They were not traced on the base one by one. C08 has the
guards that no row needs.

## What round 3444 must know

- `FoundAt::Offset` is the entry and not the header's place (C02). Do not compare the two before that is mended. Many honest files have an entry
  one line end early, so an early entry alone must stay no change.
- `declared_and_unread` is silent where an older section describes the number (C01). What a later save left out must not rest on it.
- `is_read_within` says nothing of whether a member is there (C06).
- In `hidden.rs` a reference counts as three values, so "exactly one value" needs care (C04).

## Fix group

- **G1** (C01 to C09): `pdf-signature/src/revision/{unread,hidden,reading}.rs`, `revision.rs`, `tests/what_reads_otherwise.rs`;
  `pdf-syntax/src/xref.rs`, `document/{repair,object_streams,extents}.rs`, `tests/packed_at.rs`; ADR 10499. C01 needs an answer from `xref.rs`
  that is not there today: which numbers a section past a given place declared and did not read, or stated twice.

## Read and not read

Read whole: the diff, `unread.rs`, `hidden.rs`, `reading.rs`, ADR 10499, `document/repair.rs`, `packed_at.rs`, `parsing.rs`, review 3454.
Read in part: `revision.rs` 1195-1330, 1690-1925, 2255-2330, 2370-2500 and 2960-3130; `document/objects.rs` 60-636; `object_streams.rs` 20-64 and
95-740; `extents.rs` 1-150; `reports.rs` 186-282; `encryption.rs` 338-491; `xref.rs` 120-345, 1836-1960, 2355-2636, 2677-2707, 2992-3029 and
3540-3965; `parser.rs` 333-440, 477-1195; `lexer.rs` 300-460; `what_reads_otherwise.rs` 36-132 and 850-1483; `what_a_change_costs.rs` 803-851.

Not read: `lexer.rs`'s number reader, `realigned` (which numbers a subsection anew, and may belong to C01), the reading of cross-reference
streams, how `embedded_file_streams` bears on an object stream's key, the size of the allowance for refused streams, the other modules of the
comparison, and what `tools/round.sh clause` lists.
