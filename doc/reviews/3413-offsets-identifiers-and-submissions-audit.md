# Review 3413 — Offsets, identifiers and submissions

2026-12-27. A read-only audit of `33373f895` (round 3397; ADRs 10530 to 10537), in the worktree `pdf-viewer-audit3413`. Nothing was
built and no test was run: every finding rests on the code read, and names the test a fix round writes first.

Findings: [findings.json](3413-offsets-identifiers-and-submissions-audit/findings.json). **1 high, 1 medium, 6 low.**

| id | severity | what | group |
|---|---|---|---|
| 3413-C01 | high | A blank form's new data can land after the end of the XDP | G1 |
| 3413-C02 | medium | A certified blank form is no longer reported as form filling after our own save | G2 |
| 3413-C03 | low | A whole copy of a file with `/O` or `/U` by reference opens for nobody | G3 |
| 3413-C04 | low | A stale `/ID` keeps an unrelated object out of the cipher | G3 |
| 3413-C05 | low | The 64 MiB are counted for each command | G4 |
| 3413-C06 | low | With a direct `/Root` the data is written and not named | G1 |
| 3413-C07 | low | No test reaches the hint refusal | G5 |
| 3413-C08 | low | ADR 10531 and the ledger say more than the tree does | G5 |

**The patch should not be gated before C01 is mended.** C02 is new with it too and should be mended in the same pass, or ADR 10535 should
say what a certified form loses. C04 and C06 are new and rare. C03 is older and needs a damaged file. The rest can follow.

## The findings

**3413-C01.** New with this patch. The first save of a blank XFA form can put its new `datasets` packet after the end tag of the XDP. `with_datasets_packet` takes the last packet for the end tag only where its name starts with `/` or `<`. The clause makes it the end tag because it is last, and gives `/xdp:xdp` only in an example. For `[(preamble) 5 0 R (template) 6 0 R (postamble) 7 0 R]` the packet goes at the end of the array, so the packets joined in order read `…</xdp:xdp><xfa:datasets>…`, which is not well-formed XML. The person's file held a sound form before the save. Nothing is said, because `xfa_unkept` is empty.

*Clause or rule:* ISO 32000-2 §K.2: "Each packet represents a complete XML element, with the exception of the first and last packet, which specify begin and end tags for the xdp:xdp element".
*Where:* crates/pdf-model/src/xfa.rs:318-338; crates/pdf-model/src/view/writing.rs:2146-2196.
*Against it:* Tried to refute: `Resource::read` takes each packet by its name, so this reader still finds the value, which is why the new test is green. `resource_text`, which joins the packets for a submission, adds a root of its own where the first name is not `xdp:xdp`; with a first name `xdp:xdp` and a last name such as `end` it fails here too. The names `preamble` and `postamble` are in this tree's own fixture (xfa/redaction/traces.rs:334); how many producers write them was not counted. No test looks at the place of the packet: one that always appended would pass all six shapes.
*Test first:* xfa_datasets.rs: `blank_form` with `/XFA [(preamble) 5 0 R (template) 6 0 R (postamble) 7 0 R]`, one value typed and saved. The packets' texts joined in the array's order parse as one XML document whose `xdp` root holds `datasets`. The same assertion on the six shapes there. The fix asks the last packet's text whether it is an end tag, not its name; an array with no end tag still gets the packet last.

**3413-C02.** New with this patch. In a form certified at level 2, filling a field of a blank hybrid form and saving changes `/XFA` in the form dictionary, or in the catalog. The comparison of revisions knows no such change (`_ => return None`), and the new stream is an object it cannot place, so this program no longer reports its own save as form filling: it names a change that the level does not permit or that it cannot rank. Before the patch the same save wrote the field's `/V` alone, which is permitted. ADR 10535 says that the change is reported "as it reports the data of any hybrid form"; it does not say that a save that was clean no longer is.

*Clause or rule:* ISO 32000-2 §12.8.2.2, Table 257, /P 2: "Permitted changes shall be filling in forms, instantiating page templates, and signing"; §K.2 on consistent values.
*Where:* crates/pdf-model/src/view/writing.rs:2159-2195; crates/pdf-signature/src/revision.rs:4329-4376.
*Against it:* Tried to refute: `writing.rs` asks nothing about a certification before it writes the packet, and `pdf-signature` names `/XFA` in no rule. The ADR agrees that the change is reported. §K.2 makes the data part of filling in, so the mend belongs in the comparison and the packet should still be written. Read, not run.
*Test first:* every_change_is_permitted_or_reported.rs: a level 2 certified form with `/XFA [(xdp:xdp) … (template) … (/xdp:xdp) …]`, and an update that fills one field and gives the array a `datasets` packet holding that value alone, is form filling; one whose packet also differs from the fields' `/V`, or that changes the `template`, is reported.

**3413-C03.** Older than the patch, and beside what ADR 10531 set out to close. A string that the encryption dictionary names by reference, `/O 20 0 R` or `/U 20 0 R`, is read as written while the key is made, and is not among the numbers kept in the clear. After the key exists it is decrypted like any other string. `fresh_handler` makes the dictionary direct for a whole copy from that reading, so the copy states a wrong `/O` or `/U`. At revisions 2 to 4 the key is made of the true `/O` and no longer matches the stated one; at revision 6 a wrong `/U` refuses the user password. The save is reported as done. `key_for` compares the same two readings and finds the revisions differ.

*Clause or rule:* ISO 32000-2 §7.6.2: "Any strings in an Encrypt dictionary"; and of those strings, "shall be direct objects".
*Where:* crates/pdf-syntax/src/document/encryption.rs:205-216, 368-370, 541-562; crates/pdf-syntax/src/write.rs:1150-1155.
*Against it:* Tried to refute: `for_identifier` restates `/U` at revisions 2 to 4, but not `/O`. `Expansion::object` resolves through the document, which holds the key by then. An incremental update is not affected, as it leaves object 20 alone. The clause asks for direct strings, so the file is damaged, which is why this is low; but it opens here, and the loss is of the whole copy with nothing said. No file with this shape was looked for.
*Test first:* encryption_fixtures.rs: the revision 4 fixture with `/O 20 0 R`, object 20 the clear string; `fresh_copy` under `CopyEncryption::Carried` opens with the user password and with the owner password. The same at revision 6 with `/U 20 0 R`. The fix notes the objects that the strings of the dictionary are reached through.

**3413-C04.** New with this patch. `resolve_in_the_clear` keeps out of the cipher every object `/ID` leads to, whatever it holds. In a revision 6 file whose `/ID 4 0 R` is stale and names page one's content stream, the key does not need the identifier and the file opens; object 4 is then not decrypted and the page is noise or empty. It drew before. In the other direction an update writes object 4 as plaintext, so a crafted `/ID` that names a field's dictionary has the person's value written unencrypted into a protected file.

*Clause or rule:* ISO 32000-2 §7.6.2: "The values for the ID entry in the trailer"; Table 15.
*Where:* crates/pdf-syntax/src/document/encryption.rs:116-126, 205-216, 368-370, 591-593.
*Against it:* Tried to refute: at revisions 2 to 4 such a file has no usable identifier and mostly does not open, so only revision 5 or 6 and public-key files are touched. Table 15 forbids the reference, so the input is damaged or hostile, hence low.
*Test first:* encryption_fixtures.rs: a revision 6 file with `/ID 4 0 R`, object 4 an encrypted content stream, decodes to its content; an update that replaces object 4 by a dictionary with a string holds no such plaintext. The fix exempts the numbers only where the chain ends in an array, or for an element in a string.

**3413-C05.** The sum starts at zero in each `Outcome`: one for a click, one for a form's submits, one for the scripts' requests of each command. A document whose scripts the reader allowed can set a timer that asks for `submitForm` of the whole document. Every tick then composes one body or more, and `QuestionQueue::raise` holds each behind the question on the screen with no limit. So what is held is not "under 64 MiB and one body more", as the ADR says. Nothing more is sent: each still waits for its own yes.

*Clause or rule:* ADR 10534 point 2; CLAUDE.md principle 3 (explicit memory budgets).
*Where:* crates/viewer-core/src/interact.rs:1188-1204; crates/viewer-core/src/viewer/scripts.rs:488, 534; crates/viewer-host/src/question_queue.rs:150-170.
*Against it:* Tried to refute: MAX_SCRIPT_REQUESTS is 4 for each taking, and timers get at most half of the window's time, which slows the growth and does not end it. MOST_WAITING binds the confined GTK window only. Scripts are off by default, hence low.
*Test first:* A window test: with scripts at `run`, a document of 33 MiB whose interval submits it, and ten ticks with the first question unanswered; at most two bodies wait, and the person is told once.

**3413-C06.** `state_datasets` writes the new stream first and then looks for the array. Where the trailer's `/Root` is a direct dictionary it returns, and the save holds a packet that nothing names while `xfa_unkept` is empty. `Document::catalog` reads such a file.

*Clause or rule:* CLAUDE.md principle 1 (no silent error swallowing); ADR 10535.
*Where:* crates/pdf-model/src/view/writing.rs:2159-2195.
*Against it:* Tried to refute: Table 15 asks for an indirect `/Root`, so the file is damaged; the other early returns are not reachable where `Resource::read` found an array. The older path named every field it could not keep.
*Test first:* xfa_datasets.rs: a blank form whose trailer states `/Root << … >>`, one value typed: the save names the field in `xfa_unkept` and adds no orphan stream.

**3413-C07.** No test reaches `LinearizeError::PastAHint`. `a_hint_past_thirty_two_bits_is_not_cut_to_them` asks only the bit writer whether it noted a value. With the check at the end of `hint_data` taken out, or with an item written by `put` again, every test stays green and a file past 4 GiB is written with wrapped hints.

*Clause or rule:* ISO 32000-2 Annex F (F.4.1); ADR 10530 point 3.
*Where:* crates/pdf-syntax/src/linearize.rs:3901-3909, 4225-4227, 4287-4296.
*Against it:* Tried to refute: the name occurs in linearize.rs alone and in no test. `Offsets` is a plain struct that a test can fill without a long file.
*Test first:* linearize.rs: `hint_data` over a small layout with `Offsets` whose objects start past 4 GiB answers `PastAHint` with that location; one below it answers `Ok`.

**3413-C08.** ADR 10531 says that every reader uses the shared functions, an import's comparison among them. The importer still reads an FDF's own `/ID` by its own `identifier`, which asks for exactly two elements where the shared one takes an array that opens with two. The ledger's row 7.6.2 now says both that `/ID` is "never walked" and that its chain is followed. The rows that gained a sentence gained no test in their `test` lists.

*Clause or rule:* CLAUDE.md principle 5 (a ledger row is a claim).
*Where:* crates/pdf-model/src/forms_data.rs:1467-1475; doc/conformance/ledger.toml (7.6.2, and the rows the commit edits).
*Against it:* Tried to refute: the importer's function does resolve both strings, so nothing is read wrong. Nine of the new tests were looked for in the ledger by name.
*Test first:* forms_data.rs: an FDF with `/ID [(a) (b) (c)]` is read as the other readers read it. The ledger has nothing to run: its rows are corrected by hand.

## The draft's doubts

Round 3397 left no draft; these are the doubts its message, history and ADRs state.

1. *The comparison of a signed file's revisions knows no XFA packet* (ADR 10535). True, and it costs more than the ADR says: C02.
2. *A linearised file past 4 GiB is refused* (ADR 10530). Right by Annex F, whose items have 32 bits. The refusal has no test: C07.
3. *A header with a generation that none has defines no object* (ADR 10533). Agrees with §7.3.10 and with how the reader treats a
   generation that differs from the reference's. A damaged file that opened may now lose that object, its page, or, where it is the only
   catalog, the document. The repair log names it. Where a sound table leads to such a header, an earlier copy of the number is not looked
   for, though a rebuilt table keeps one; the ADR says so.
4. *A ring in `/ID` leaves an encrypted file asking for a password that never fits* (ADR 10531). True at revisions 2 to 4, and there is no
   identifier to make the key of.
5. *One submission is never declined for its size* (ADR 10534). True. A chain cannot start itself again within a click. Across commands
   the bound does not hold: C05.
6. *`revision/dates.rs` takes the first reference from `/Info` and `/Metadata`.* Left as the history says; not read.

## What held

- **Offsets.** The second field is 4 bytes to 0xFFFFFFFF and 8 past it, the third 2, 3 or 4, in all three writers, and `/W` is stated from
  the same value. 255, 65535 and 2^24 are no borders for an offset. `/Prev` and `startxref` are plain integers. A table refuses an offset
  past ten digits by name in the update, the whole file and the linearised one. The layout of a linearised file settles when the width
  changes, since a wider field only moves offsets up. The hybrid form is not touched by the patch.
- **Encryption.** `/ID` and `/Encrypt` are followed before the key exists and the caches are emptied after it. An update states the
  identifier directly and as the key was made of it. The writer's and the reader's search for the clear metadata stream end at one object.
- **A password no old encoding holds** is `PasswordRequired`, with one attempt for each answer. Revision 6 opens as before; only the
  refusal of a new password changed its words.
- **Submissions.** A GET's data cannot reach the host part of an address. Pairs are made of UTF-8 text only, a file's bytes are not
  touched, and a multipart name with a line break is left out and said.
- **An address with `ef`, and a print's layers.** One file is handed over; a switch is compared with both states.
- **Quotations.** The ISO 32000-2 sentences in the new comments that were looked up stand in `doc/md/`. Those from HTML 4.01, the RFCs and
  XFA 3.3's pages were not checked.

## Not read

The unchanged parts of `linearize.rs` (layout, before line 3395), `serialize.rs` outside the parts quoted, `xref.rs` outside the scan, the
GTK and Qt question code, `pdf-signature` outside `revision.rs:4320-4376` and part of `reach.rs`, and the merge in `xfa-form`. The ledger rows
7.11.4.2 and O.2.1, joined by tool, hold both parents' sentences and agree with the code. Objects of an earlier revision
(`Document::as_of`) use the newest revision's list of clear objects; no reader was found that shows a wrong answer for it.

## Fix groups

No two share a file.

- G1, where the new packet goes: crates/pdf-model/src/xfa.rs, crates/pdf-model/src/view/writing.rs, crates/pdf-model/tests/xfa_datasets.rs: C01, C06.
- G2, a certified form's data: crates/pdf-signature/src/revision.rs, crates/pdf-signature/src/revision/reach.rs, crates/pdf-signature/src/revision/tests/every_change_is_permitted_or_reported.rs: C02.
- G3, what stands in the clear: crates/pdf-syntax/src/document/encryption.rs, crates/pdf-syntax/tests/encryption_fixtures.rs: C03, C04.
- G4, the bound across commands: crates/viewer-core/src/interact.rs, crates/viewer-core/src/viewer/scripts.rs, crates/viewer-host/src/presentation_pump.rs, crates/viewer-host/src/question_queue.rs: C05.
- G5, a test and the record: crates/pdf-syntax/src/linearize.rs, crates/pdf-model/src/forms_data.rs, doc/conformance/ledger.toml: C07, C08.
