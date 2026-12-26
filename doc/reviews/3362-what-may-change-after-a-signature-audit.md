# Review 3362 — What may change after a signature, read as somebody who hides a change

2026-12-26. A read-only audit of one commit, `6d87f11da` (round 3357, ADRs 10356 to 10360), and of the four files review 3356 had not
read. It was worked in the worktree `pdf-viewer-audit3362`. Nothing was built and no test was run: every finding rests on the code read, and
each names the test a fix round writes first. A test named here has not been seen red. Shapes were counted in 1318 signed files with an
independent reader.

Findings: [findings.json](3362-what-may-change-after-a-signature-audit/findings.json). **3 high, 9 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3362-C01 | high | A catalog written in the trailer replaces the document's, and is told as a new date | G1 |
| 3362-C02 | high | A page written in `/Kids` itself is dropped by the comparison and shown by the reader | G1 |
| 3362-C03 | high | A widget on a page, in no `/Fields`, is "a signature applied" that no window lists | G1 |
| 3362-C04 | medium | An added signature field may have several widgets, and actions | G1 |
| 3362-C05 | medium | An added page may lack its template's annotations, and show those of another page | G1 |
| 3362-C06 | medium | A choice field's options, or a signature field's lock, change as "an annotation modified" | G1 |
| 3362-C07 | medium | A field's widget may leave its page if the update also alters it | G1 |
| 3362-C08 | medium | A forged revocation list with a malformed signature is reported as one that could not be checked | G2 |
| 3362-C09 | medium | A genuine list signed with the authority's other key leaves the report | G2 |
| 3362-C10 | medium | Copies of the issuer's certificate multiply the signature checks, up to a million | G2 |
| 3362-C11 | low | A list whose issuer's key is not at hand is reported without saying it was not checked | G2 |
| 3362-C12 | low | The walk over earlier states has a bound for each signature and none for the file | G4 |
| 3362-C13 | low | A lock does not follow an action or a layer's usage that is an object of its own | G3 |
| 3362-C14 | low | A declared extension is not said where the last update signs | G1 |
| 3362-C15 | medium | A lock does not see its page leave where the trailer names a new catalog | G3 |
| 3362-C16 | medium | A certification taken out of the form and of `/Perms` leaves the report without a word | G1 |

## The three that matter most

Each makes a document certified at level 2 read as holding only permitted changes. None needs a key.

**C01.** What the trailer says has no object number, so it is filed under 0. Two entries can say something: a `/Root` that is a dictionary,
and a changed `/Info`. The second is written over the first. An update that replaces the whole catalog and dates the document in the same
trailer is told as a date.

**C02.** The comparison reads a node's `/Kids` as references and loses any member that is none. The reader shows a page written there. Beside
one template honestly instantiated, any number of pages can be added. It needs a signed document that holds templates, which one of the 1318 files does.

**C03.** The comparison takes a widget with `/FT /Sig` and a value with one octet for a signature applied, wherever it hangs. The windows list
the signatures of `/Fields`. A widget that a page alone names is therefore permitted, covers what it likes, and appears in no list.

The train should not carry the commit as the last word on the matter without these mended. Only C08 (in part), C09, C11 and C14 come from the
commit itself; the rest is older.

## One rule instead of sixteen mends

Most of the holes have one shape: something was read, did not fit, and was left out without a word. **What the comparison cannot place is
reported.** In the code that comes to four habits:

1. A list read out of the file is read whole, or the object that holds it is not judged. `all_references` does this for fields and
   annotations. `Evidence::kids` does not (C02), and `annotated_as` asks in one direction only (C05).
2. What the trailer says is kept apart from what the objects say, and one entry never takes the place of another (C01, C15).
3. A list names what may differ, never what may not. `FILLING_WRITES`, `STAMP_ENTRIES` and `A_PAGES_OWN` do; `FIELD_DEFINING` does not (C06),
   and an added signature field has no list (C04).
4. An answer given to one question is not taken for the answer to another. "It changed, and was judged" is not "it may stand here" (C05,
   C07), and "it holds a value" is not "the form has a signature" (C03).

A test for the rule itself would take one signed document, put each kind of member that is no reference into each array the comparison reads,
and ask that no case comes back permitted.

## The questions of the brief

1. **Admissions.** The table of round 3357 is right in what it lists. Missing from it: C01 to C07. These held: the packet reader and the
   dates after ADR 10356; the content of streams; `/Parent` and `/Count` of pages that are references; `/Extensions`; `/NeedAppearances` and
   `/DR`, whose change is refused; outlines, names, page labels, layers and the document's actions, which need a changed catalog or object and are
   refused; cross-reference and object streams, which are taken for that only where nothing names them; the carve-out of Table 257, which is
   decided for each update by where its bytes stand.
2. **Added pages.** The five holes of ADR 10358 are closed. C05 is the sixth and C02 the seventh.
3. **Earlier states.** The walk opens a state only where the declaration moved. A file with 65 updates that write the catalog, the declaration
   being older than all of them, has its declaration reported as a change at every level, as ADR 10357 says. That refuses an honest file and hides
   nothing. The cost is C12. A hybrid file is read rightly.
4. **Revocation lists.** A genuine list signed with the key that signed the certificate is still used, whatever is planted beside it. One signed with
   the authority's other key is lost (C09). A forged one still frightens (C08), and never moves the verdict. The keys tried cost C10.
5. **What is said.** In C01 to C07 the first sentence is false or leaves out what matters. Doubt 4 of round 3357 is right, and is C14. C16 is
   the report that says nothing at all.

## Doubts not filed

- A changed `/AP` or `/AS` without a changed `/V`, also of a push button, is told as "filled in". Table 257 does not say what filling in is.
- At level 3 the appearance of a signature already made may be replaced as an annotation modified. The signature's value is held.
- The `/StructParents` of an added page is not compared, by ADR 9831's choice, so a screen reader may be led to another page's text.
- A signature in `/Fields` that is only noise is permitted and then listed as broken. That is ADR 9951's choice.
- A field whose new `/V` is a new string object is refused. That is the careful side.
- Where the trailer alone moved, the count names "object 0".

## Read, and not read

Read whole: ADRs 10356 to 10360, 9831, 10344, 9702, 9951, 3938; reviews 3356 and 3357; `revision/form.rs`, `signing.rs`, `defaults.rs`,
`view.rs`, `dates.rs`, `declared.rs`, `reach.rs`, `reading.rs`, `allowance.rs` and `steps.rs`; the test file `what_an_added_page_is.rs`; the
commit's changes to the packet reader, the lists, the report and the notes.

Read in part: `revision.rs` (to line 4185, but for some documentation), `signature.rs` (the walks of the form, permissions, locks and the usage rights),
`revocation.rs` (2190 to 2260, 2611 to 2829), `applicability.rs` (225 to 255, 470 to 540, 929 to 1152), `certificate_signature.rs`, `pkcs1.rs`, `ecdsa.rs`, `cms.rs`,
`notes.rs` (the sentences on signatures and changes), `pdf-model`'s `page.rs`, `pdf-syntax`'s `xref.rs` and `document.rs`, and the other tests
of the comparison. In the standard: §12.8.2.2.2, §12.7.5.5, §12.7.7 and Tables 15, 30, 234, 235, 257 and 259; RFC 5280 sections 4.2.1.1, 5.2.1,
6.1.3 and 6.3.3.

Not read: the certificate and DER readers; the stream decoders; the path validation, but for how it takes a list; most of the older tests; RFC
8017, which is cited as the code quotes it. The earlier reviews the brief lists were searched for in the queue of findings and not read again.

Of 1345 listed files, 1318 were opened by the independent reader; 25 were not and 2 are missing. The counts say what honest files at hand do
and nothing of what this program answers for them.

## Fix groups

- **G1, the comparison and its report**, first: C01, C02, C03; then C04 to C07; then C16 and C14. `revision.rs`, `revision/signing.rs`,
  `signature.rs`, `viewer-core/src/notes.rs`, and the tests `what_a_change_was.rs`, `what_a_save_says_besides.rs` and `what_an_added_page_is.rs`.
- **G2, the lists**: C08, C09, C10, C11. `revocation.rs`, `verdict/applicability.rs` and its tests.
- **G3, the lock**: C15, C13. `revision/form.rs`, `revision/view.rs` and `what_a_lock_covers.rs`.
- **G4, the declaration**: C12. `revision/declared.rs` and `what_a_change_costs.rs`.

No two share a file.
