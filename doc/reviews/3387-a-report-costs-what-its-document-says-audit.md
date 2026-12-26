# Review 3387 — A report costs what its document says, read by somebody who did not write it

2026-12-26. A read-only audit of one commit, `12f655c89` (round 3383, ADRs 10466 to 10468), which answers 3382-C01, C02 and C07.
Worked in `pdf-viewer-audit3387`. Nothing was built and no test was run: every finding rests on the code read, and each names the test a
fix round writes first. No test named here has been seen red.

Findings: [findings.json](3387-a-report-costs-what-its-document-says-audit/findings.json). **0 high, 2 medium, 4 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3387-C01 | medium | A certification taken out by an update that leaves the catalog alone and is over 2 KiB long is not said | said, with a `%%EOF` | G1 |
| 3387-C02 | medium | Fields that share a value or an option still make the comparison read a product; the new tests do not count it | the same | G2 |
| 3387-C03 | low | A signed document is looked through only at a sign, though all of it is read anyway | always looked through | G1 |
| 3387-C04 | low | `quorra`'s title says "signatures not checked yet" of a file nobody signed | new | G3 |
| 3387-C05 | low | `revision_end` still ends a revision at `%%EOF` | the same | G1 |
| 3387-C06 | low | A check box that takes its value from the field above is no longer asked for its state | said | G2 |

**The patch may be gated as it stands.** It ends the high finding 3382-C01, and nothing found is worse than what it mends. C01 is the one to
mend before it lands if the build round has room: the look at the catalog's own entries is small and reads nothing.

## The questions of the brief

**1. What an unsigned document costs.** All of it is after page one, when a host sends `Report`.

| file | read where commands are answered | read beside the document |
|---|---|---|
| one revision, any length (500 MB too) | the form, `/Perms`, three windows of 2 KiB (twice: once to decide, once in the report) and 16 octets for each unknown offset | nothing |
| a long chain of updates | the same, once | the chain, and the form of each revision, up to the bounds |
| linearised | the same; its two sections are not taken for two revisions, and `startxref` 0 is passed over | nothing |
| rebuilt by a scan, or a `/Prev` that reaches nothing | the form and `/Perms` | the last 256 MiB |

The thread that draws still looks through a file in two cases: `Query::Signatures` and `OpenSignedRevision`, sent by a key before the report has
landed (it waits for the other thread if that has begun), and `report_in_place`, where no thread could be had. Both are as they were at the
base. A late report is dropped where the document was closed, opened again or replaced by its credential (`Arc::ptr_eq`), and where the trust
changed (`judged`). It is said once, and for a document behind another when that one is in front again. The kept answer is dropped with the
credential that opens another document.

**2. Out of sight, and what the report says.**

| way | the report |
|---|---|
| no `/Prev`, or one to an older revision than the last | said where the signed revision's end is within 2 KiB before the last section or the catalog; else not: C01, C03 |
| `/Prev` that reaches nothing; a table that has to be rebuilt | said |
| more than 1 024 sections in front | said: the chain counts as cut |
| no `%%EOF` | said, by the same windows |
| two `startxref` | said: each is asked |
| `startxref` planted in a stream or a comment | takes nothing away; over 4 096, or 64 that look like sections, and the report says that it stopped |
| garbage after the end | said: the window before the last section does not move |
| octets before the header | said; the offsets count from the header |
| the update's catalog last, behind 2 KiB | not said; ADR 10466 concedes it |

No honest file is accused: the sentence needs an earlier revision that opens by its own table and names a signature that the current file
lacks. A file with a PDF embedded without a filter only pays for the look.

**3. Where a revision ends.** One disagreement: C05.

**4. The walks.** The three of 3382-C07 are linear for what is an object of its own. What is not, and what is asked outside the module, is C02.
No bound is met there, so nothing is said of one.

**5. The windows.** Before the report lands, GTK, Qt, the C window and the confined windows show nothing for a document that names no signature;
`quorra` has its title (C04). After, all show the notes. A document whose certification was taken out so looks unsigned until then, which is
true of what it now names. Every other note of such a file (a rebuilt table, embedded files) waits with it; none is lost. The confined worker
finishes the report in the exchange after the one that asked, for this kind of wait too.

**6. The lints.** The same behaviour. `kinds()` has each kind once, so `find` answers as `filter` did, and the two functions taken out push the
same sentences in the same order. The sentence for a search that stopped now also names the file's length, on purpose.

**7. The record and the tests.** The quotations of ISO 32000-2 in the added lines are in `doc/md/` (by a script, punctuation aside). Two sentences
are not so: the one on the catalog (C01) and "asked once" (C02). Tests that would pass without their fix: the shared value (C02); no test holds
that an unsigned file with a sound chain is reported beside the document, or that a catalog in an object stream is looked for before that
stream. The bound of 256 MiB and its sentence have none either, which is open in 3382-C10.

## The draft's doubts

There is no `r3383/draft.md`. These are the doubts that the ADRs state.

1. *An update made to hide a revision can keep clear of the signs.* True, and wider than said: C01.
2. *The same hand could write the document anew.* True of a file with no other signature; not where an honest one stands: C03.
3. *`quorra`'s title.* Founded: C04.
4. *Two kilobytes are enough.* They are for an update that writes its catalog first, or is short.

## Doubts not filed

- An unsigned file over 256 MiB whose `/Prev` reaches nothing is told that "a signature a later revision took out may be missing". It is a true
  sentence about the look, for a file that is not sound, and may puzzle its reader.
- A `/Prev` that leads back to its own section is not among the signs, though the parser records it. The windows are what finds it.

## Read, and not read

Read whole: the commit's diff; ADRs 10466 to 10468; review 3382; `filling.rs` now and most of it before; `deferred.rs`; `signed_revision.rs`.

Read in part: `signature.rs` 1420 to 1560, 4330 to 4860; `revision.rs` 2959 to 3085, 4495 to 4625; `declared.rs` 85 to 235; `notes.rs` 180 to 216 and the changed
parts; `navigation.rs` 95 to 185; `anticipation.rs` 1 to 130; `authorizing.rs` 185 to 240; `xref.rs` 60 to 145, 505 to 560, 1515 to 2215, 3386 to 3486; the places in
the five windows where a preparation is taken in; `worker.rs` 560 to 600 and 1190 to 1240. In the standard: §7.5.5, §7.5.6, Tables 225, 226 and 263.

Not read: `FileBytes` and a file that is still arriving; `each_revision` for a chain whose sections are damaged in the middle; the rest of `revision.rs`; §7.5.8 and
§12.8.2.2 beyond the sentences cited; the ledger. No held file was opened.

## Fix groups

- **G1, the signs**: C01, C03, C05. `signature.rs`, `revision/declared.rs`, `viewer-core/src/notes.rs` (tests), ADRs 10466 and 10467.
- **G2, filling in**: C02, C06. `revision/filling.rs`, `revision.rs`, `what_a_change_costs.rs`, `what_an_added_object_needs.rs`, ADR 10468.
- **G3, the title**: C04. `anticipation.rs`, `quorra/app.rs`, `headless/signature_report.rs`.

No two share a file.
