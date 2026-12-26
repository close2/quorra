# Review 3375 — Every difference placed or reported, read by somebody who did not write it

2026-12-26. A read-only audit of two commits read as one change, `5415f45a3` and `19858092e` (round 3363, ADRs 10378 to 10386), which answer
review 3362. Worked in `pdf-viewer-audit3375` at `19858092e`. Nothing was built and no test was run: every finding rests on the code read, and
each names the test a fix round writes first. No test named here has been seen red.

Findings: [findings.json](3375-every-difference-placed-or-reported-audit/findings.json). **0 high, 7 medium, 4 low.**

| id | severity | what | at the base | group |
|---|---|---|---|---|
| 3375-C01 | medium | A second seal with NoView is not counted, and is printed, or appears under the pointer | the same | G1 |
| 3375-C02 | medium | A second seal that leaves out `/Subtype` or `/Rect` is not counted, and is drawn on the screen | the same | G1 |
| 3375-C03 | medium | A signature field added with `/Lock` or `/SV` as the standard asks, by reference, is refused | the same | G1 |
| 3375-C04 | medium | Several items chosen in a list (`/I`), or a rich text field filled in (`/RV`), are refused | level 3 is new for `/I` | G1 |
| 3375-C06 | medium | A file attachment added at level 3 is refused, because its file is an object | the same | G1 |
| 3375-C09 | medium | The table asks one direction: a comparison that refuses what is permitted passes it | new test | G3 |
| 3375-C11 | medium | A certification taken out by an update without `/Prev` still leaves the report without a word | the same | G1 |
| 3375-C05 | low | A button's new icon at level 3 is refused, being named by `/MK` and by the appearance | new | G1 |
| 3375-C07 | low | A lock does not follow the script its field runs when pressed (`/AA /D`) | the same | G2 |
| 3375-C08 | low | `/SigFlags` changed alone is "a signature applied" | the same | G1 |
| 3375-C10 | low | A search that met its bound is told as a change that invalidates the signature | the same | G1 |

**The patch may be gated as it stands.** No finding is an update it newly permits. Two honest changes are newly refused, both at level 3
(C04 in part, C05). C01, C02 and C11 are what is left of 3362-C04 and C16, so those two should not be closed as whole.

## The questions of the brief

**The attacker.** The rule holds where it was tried, by reading. Each admission was asked what else travels with it:

| admission | what was tried and refused |
|---|---|
| a signature applied | a field outside the form; a value two fields name; a kid that is not a widget; an action, a layer or an unknown entry; a second page |
| a field filled in | a dictionary as its value; an appearance another widget shows, or draws with; an object the signed page waited for |
| an annotation | a field told as one; an object with another use in the signed revision |
| a page from a template | a page written in `/Kids`; other resources, boxes, actions or count; annotations missing, or another page's |
| a container | an array in another order, a member twice, a member that is no reference, another generation |
| a date, a store, a table or object stream | the same object named by anything else; a trailer whose `/Root` is written there |

An object moved into an object stream is compared by what it says. A number at another generation is out of reach. A hybrid file's second
section is among the sections asked. An encrypted file is read by the one key in both states. A changed `/Encrypt` is placed by nothing.
What passes is C01, C02 and C08 at level 2. Nothing was found that passes at level 1.

**The honest signer.** A second signature, a filled text field, a timestamp and a store pass. C03 to C06 do not, and each is refused with the
sentence that the signature is invalidated. Three of the four have one cause: what the standard requires to be an object of its own has no claim.

**The table.** C09. Beside the two wide lines, each line of the hand list was held against the clause it cites and stands.

**Revocation.** No list is newly trusted: the validation path takes its answers from its own check, and the report's four answers differ only in
words. A list by the authority's second key is said as that. The checks are bounded by the certificates, plus sixteen for each list. Keys above
eight make a list "not checked", never "nobody's".

**The bounds.** The search is held to 64 states and 4096 sections for each signature. What is said there is C10. The walk for earlier signatures is
bounded over all revisions and says when it was cut, but for C11.

**What a person reads.** The trailer's entries are named. The sentences are true but for C08 and C10. The C interface has no value of its own for
these kinds; it carries the notes.

**The record.** The quotations of ISO 32000-2 in ADRs 10378 to 10386 and in the changed files of `revision/` are verbatim in `doc/md/` (by a script); those in `applicability.rs`, `revocation.rs` and `notes.rs` were not checked. ADR 10379 point 2 calls a widget
with NoView one that shows nothing, which Table 167 contradicts (C01). The ledger's two notes were compared by their opening only.

**The tests.** One asserts a hole (C01). `declares_an_extension` and the test of point 6 were not seen red by the draft, which says so.

## The draft's doubts

1. *The list is my own.* Founded: C09. Its wrong lines permit nothing that matters today; what it does not ask is the other direction.
2. *3363-N01, an appearance that says another thing.* Open there. A field that is filled in has the same gap, and its sentence is silent on it.
3. *More dates are unchecked.* Right as it is; the sentence says why.
4. *A signed field gains Print.* Sound for the one seal. Beside C01 it is a second seal that matters.
5. *The search stops after about ten states.* The bound is sound. "And says so" is not true: C10.
6. *Earlier states are read.* Bounded. The larger trouble is what is not reached: C11.
7. *The honest side of lists was not measured.* Still so. This round read code and measured nothing.

## Doubts not filed

- An RSASSA-PSS key and a list stated under PKCS #1 give "not checked" where a no is certain. A forger may name an unknown algorithm with the same
  result, so nothing is gained by it.
- A page whose `/Annots` holds a dictionary written there is refused as soon as an annotation is added. Table 31 asks for references.
- A form that moves from the catalog into an object of its own is refused. It says the same; the careful side.

## Read, and not read

Read whole: the draft's notes; ADRs 10378 to 10386; `revision/claim.rs`, `signing.rs`, `dates.rs`, `declared.rs`, `view.rs`, `reading.rs`; the table test;
the change to `form.rs`, `signature.rs`, `certificate_signature.rs`, `revocation.rs`, `applicability.rs` and `notes.rs`.

Read in part: `revision.rs` 90 to 1240 and 1584 to 4520, `reach.rs` 30 to 670, `what_a_change_was.rs` 1 to 100 and 1470 to 1700,
`what_a_lock_covers.rs` 200 to 250, one test of `what_a_change_costs.rs`, `notes.rs` 2757 to 2885, and in `pdf-model` the flags and the drawing of an annotation.
In the standard: §12.7.5.5, Tables 167, 187, 192, 197, 225, 228, 231, 234, 235 and 257.

Not read: `revision.rs` 1240 to 1583 (the ranking by level, by right and by lock); the parts of `form.rs` the change left alone, `defaults.rs`, `packet.rs`; the other tests, `applicability/tests.rs` among them;
the fixtures; the RFCs, which are cited as the code quotes them; the reading ahead and the confined worker, which stand in the same range of commits and are other
rounds'. No held file was opened.

## Fix groups

- **G1, the comparison and its report**: C01 and C02 together, then C03 to C06, then C11, C08, C10. `revision.rs`, `revision/claim.rs`,
  `revision/declared.rs`, `signature.rs`, `viewer-core/src/notes.rs`, and the tests `what_a_change_was.rs`, `what_a_save_says_besides.rs`, `what_a_change_costs.rs`.
- **G2, the lock**: C07. `revision/form.rs` and `what_a_lock_covers.rs`.
- **G3, the table**: C09. `every_change_is_permitted_or_reported.rs`, after G1, since its second direction fails until C03 is mended.

No two share a file.
