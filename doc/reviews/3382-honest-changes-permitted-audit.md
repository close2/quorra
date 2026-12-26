# Review 3382 — Honest changes permitted, read by somebody who did not write it

2026-12-26. A read-only audit of one commit, `93d7a64c1` (round 3378, ADRs 10434 to 10441), which answers review 3375 and half of 3363-N01.
Worked in `pdf-viewer-audit3382`. Nothing was built and no test was run: every finding rests on the code read, and each names the test a
fix round writes first. No test named here has been seen red.

Findings: [findings.json](3382-honest-changes-permitted-audit/findings.json). **1 high, 6 medium, 3 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3382-C01 | high | Every document's report reads the whole file, an unsigned one's on the thread that draws, right after page one | new | G1 |
| 3382-C02 | medium | An update that leaves out `%%EOF` still hides a certification without a word | the same | G1 |
| 3382-C03 | medium | An action that came, and a button shown otherwise, are not said for an ordinary signature | new sentences | G1 |
| 3382-C04 | medium | A radio button field with a value and no button on is not said | new | G2 |
| 3382-C05 | medium | A file, a link's action or a value that is an object is refused when deleted or written again | the same | G3 |
| 3382-C06 | medium | A signed store written again, then replaced by a later program, breaks the signature at every level | the same | G3 |
| 3382-C07 | medium | Three new walks read a product the file chooses | new | G2 |
| 3382-C08 | low | A check box whose rectangle moved too is not asked for its state | new | G2 |
| 3382-C09 | low | `/I` alone between two items of one export value, and `/I []` beside typed text, are refused | the same | G2 |
| 3382-C10 | low | The new sentences and the bounds of the look for revisions have no test | new | G1 |

**The patch should not be gated as it stands: C01 has to be mended first.** C02 is one line in the same function and belongs with it. No
finding is a change that the patch newly permits and a level forbids. The others may follow.

## The questions of the brief

**1. What is admitted now.** Each admission was followed to what it may name:

| admitted | what it may lead to | passes unsaid |
|---|---|---|
| a lock | Table 236's four entries, plain values | nothing found |
| a seed value | any entry, and by reference plain values; no stream, no page | nothing: it speaks to a later signer's program |
| `/I`, `/TI` | numbers that name what `/V` names | nothing |
| `/RV` | text whose characters are the value's | its style, which is the field's look; see the doubts |
| an icon | a form, and what it draws with, as for any appearance | nothing |
| a file, a sound | its own table's entries; `/Thumb` is out | nothing: the annotation is said |
| an action | any type, `/Next`, a script, a file | what it does is said, but not to all: C03 |
| `/SigFlags` | two bits, gained beside a signature | nothing |

A part is taken back where anything else names it, and only a new number is taken. The sentence on an action is true. It stands only where a
certification or a lock permits every change.

**2. What is refused now.** A field's `/AP` that is no form or dictionary of forms (§12.5.5): no program was found that writes one, and a stream
without `/Subtype` passes. An `/I` that disagrees: C09. A form's flags that lose a bit: Table 225 gives a signer no reason to. A widget with
`NoView` and `Print` beside a seal: §12.7.5.5 allows one annotation. A store written again: C06.

**3. The table.** It asks both ways now and each line of the hand list read against its clause stands. Of the second list, the reason for a new null
object is right. The one for the store is a description and not a reason: C06. The table frees objects but none that an annotation names, so C05
is not met by it.

**4. The hidden revisions.** A gigabyte: read once, 256 KiB at a time, so memory is small and time is the disk's; C01 is about who waits. Planted
markers: the last 4096 are kept, 64 revisions are opened, and past either the report says so. A file held in memory is copied for each,
one at a time. A marker inside a stream or a string is passed over unless its offset holds a section of this file and the bytes before it
read as one. An honest file is told of nothing unless a revision holds a signature that the current file lacks. The way past it is C02.

**5. Check boxes and radio buttons.** No false alarm was found by the clause. Boxes that share a field are asked against its value, and one that is
off is only said where it has the value's own state. With `/Opt` the names stay those of the appearance states (Table 230), and `/V` "holds a
name object representing the check box's appearance state", so a `/V` that gives the `/Opt` text is the file's departure; the sentence is
then true of the names, though a person might read the two as one answer. A name in two encodings is two names, and `/V` and `/AS` "shall" be
one value. What is missed: C04 and C08.

**6. The record.** The quotations of ISO 32000-2 in the lines the commit adds to the code and the ADRs are in `doc/md/` (by a script, punctuation aside).
No C interface value names a kind; it carries the notes. ADR 10439 says that the look is "never on the launch path", which is true, and
leaves out that every document pays it (C01). The ledger's notes were compared by their opening only. Tests that would pass without their
fix: C10; one asserts a hole (C04).

## The draft's doubts

1. *The scan reads the whole file and was not measured.* Founded, and worse than said: C01.
2. *An `/I` that differs from `/V`.* Careful and defensible where the two disagree. Two honest cases are caught with it: C09.
3. *An annotation deleted with its objects.* Founded, and the same holds of one rewritten in place: C05.
4. *A store written again, then left.* Founded: C06.
5. *A link opening a script is permitted and only said.* Right: level 3 permits annotation creation without a condition. It is not said to all: C03.

## Doubts not filed

- A rich text field given a new `/V` whose old `/RV` stays is permitted, and nothing says that the two now differ. It belongs with 3378-N01.
- White space is left out when `/RV` is held against `/V`, so `1 0` and `10` are one text.
- `/EF` as a reference, `/Measure` or `/RO` of a new annotation as an object of its own, and a media clip's stream are refused. ADR 10434 lists the
  kind of choice this is and not these.
- For a declaration not followed, the ranking calls the catalog "none of the operations the table names"; the list of changes says it right.

## Read, and not read

Read whole: the draft's notes; ADRs 10434 to 10441; the commit's change to `revision.rs`, `claim.rs`, `declared.rs`, `form.rs`, `signature.rs`,
`xml.rs` and `notes.rs`; `part.rs`, `filling.rs`; the table test; the changes to the other tests, and `what_an_added_object_needs.rs` 100 to 500.

Read in part: `revision.rs` 505 to 660, 1115 to 1185, 1620 to 1660, 1735 to 2300, 2415 to 2565, 2700 to 3100, 3200 to 3340 and 4490 to 4790; `claim.rs` 100
to 235; `defaults.rs` 214 to 229; `notes.rs` 2560 to 2906, 2965 to 3445; `navigation.rs` 95 to 160; in `pdf-syntax` the walks of `xref.rs`
(1515 to 1990, 3368 to 3440), `revision.rs`, and `file.rs` 340 to 520. In the standard: §7.5.5, §7.5.6, §12.7.5.2.3, §12.7.5.2.4,
Tables 225, 230, 231, 234, 235 and 257.

Not read: `reach.rs`, `signing.rs`, `dates.rs`, `packet.rs`, `reading.rs`, `view.rs`; `revision.rs` 1186 to 1619 (the ranking by right and by lock); the parts of
`declared.rs` and `form.rs` the change left alone; the notes of the ledger in full; the quotations of other standards. No held file was opened.

## Fix groups

- **G1, the report**: C01 with C02, then C03 and C10. `signature.rs`, `viewer-core/src/notes.rs`, `viewer-core/src/viewer/navigation.rs` and `anticipation.rs`.
- **G2, filling in**: C04, C07, C08, C09. `revision/filling.rs`, `what_an_added_object_needs.rs`, `what_a_change_costs.rs`.
- **G3, the comparison**: C05, C06. `revision.rs`, `revision/part.rs`, `revision/claim.rs`, `what_a_change_was.rs`, the table test.

No two share a file.
