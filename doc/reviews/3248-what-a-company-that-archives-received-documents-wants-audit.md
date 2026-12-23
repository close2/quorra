# Review 3248 — what a company that archives received documents wants

2026-12-23. A read-only study of the PDF/A converter at `4c5c290ea`, asked for by the owner that day: "I would also like a round which
goes over possible mitigations in the pdfa converter. what would a company want as mitigation when it receives such PDFs and needs to
archive them." Nothing was built or run. A finding is evidence from reading, and each names the failing test a build round writes first.

[`findings.json`](3248-what-a-company-that-archives-received-documents-wants-audit/findings.json), `3248-M01` to `M20`: **20 findings: 7
high, 12 medium, 1 low.** [`scenarios.md`](3248-what-a-company-that-archives-received-documents-wants-audit/scenarios.md) has the places
and the public sources. [`problems.md`](3248-what-a-company-that-archives-received-documents-wants-audit/problems.md) has every problem.

ISO 19005 is cited and never quoted. Quotation marks hold the owner's words.

## 1. The answer

A company that receives a PDF wants four things.

1. **The received file, untouched, next to the archive.** Its digest is written in the archive, so anyone can show that the two belong
   together. German tax rules and the Bundesarchiv ask for the original to be kept, and it answers most losses at once: signature,
   spreadsheet, film.
2. **An archive of nearly every file, with text that can be searched.** Something to read in thirty years is better than a refusal.
3. **The loss written down where a stranger will find it.** One page at the end of the archive, in plain words, only where a reader
   would miss something. The rest goes in a record a machine can read.
4. **A folder converted overnight, and a short list in the morning.** Converted; converted with a loss; needs a person. One bad file
   never stops the others.

**The converter has most of what one file needs and almost nothing of what surrounds it.** It repairs, moves, draws and explains. It
does not keep the original beside the archive (M01), does not record which file it read (M02), takes one file a call (M05), and gives
a changed date and a missing page the same exit code (M06).

## 2. Is one of the nine the profile to pick unread?

**No.** `at-least-a-scan` converts the most, and its archive then says nothing of a broken signature or a lost attachment.
`state-every-loss`
says it and stops at problems the first one converts. The others stop more often, and none keeps the original.

**Proposed: `received-documents`, first in every list.** Its first line: *for a company that must archive what it receives: convert
every document that can be drawn, keep what can be kept, put the original beside the archive, and state on a last page what a
reader would miss.* Its answers:

| problem | answer |
|---|---|
| target | 2u, else 2b |
| the original | beside, named in the archive with its digest (M01) |
| signature | what was checked, on which day, with what result, on the last page (M03) |
| attached PDF | converted, still attached (M04) |
| any other attachment, invoice XML, film, model | beside, named with its digest (M04) |
| form that lays itself out | needs a person, its data beside; laid out once that is built (M17) |
| scripts, calculated fields | the values as saved |
| layers | all kept, the first view shown |
| a font that is missing or broken | text stays text in another face; else the letters as outlines; else a picture with the text under it |
| page or data missing | what is there, stated, and a person looks |
| huge page | full sharpness, in tiles if it must be a picture (M13) |
| over-long names and values | names shortened, a value moved, nothing cut |
| hidden notes, unfinished redaction, outside links | kept as the target allows, listed; the redaction asks for a look (M12) |
| password unknown, not a PDF, no page | no archive, the reason, the original's digest, needs a person |

**What differs by company is a rule, never a program.** Four short example files on top of it: *invoices* (4f, XML inside), *public
archive* (nothing
attached but PDF/A), *drawings* (sharpness, model beside, every layer named), *original inside* (4f, for a house that admits it, M08).

### The case against it, once

*A tenth name makes the list worse; `state-every-loss` with two answers changed would do. And a page added by us may be taken for the
sender's.* The owner ordered `state-every-loss` to state **every** loss, so a changed page would break its name, and a page about a
removed key on every letter is noise that hides the one that matters. The list becomes no longer to choose from: two examples move out of it
(M20). The page is a real risk: so it appears only for losses a reader would miss, and is headed as the converter's own, with
the date and the original's digest (M10). A company that wants no page changes one rule. The proposal stands.

## 3. What this changes in review 3239

| 3239 said | now |
|---|---|
| The best last resort is a 4f file with the source attached. | It is right only for a house that admits 4f. For a received file: **2u or 2b with the original beside**. |
| An attachment that cannot stay is drawn as pages. | Beside first. XML set out as pages helps nobody. Pages remain for a profile that wants one single file. |
| `or-else-to = "4f"` keeps an attachment. | Not for received documents, by the same reason. |
| A page too large for a picture is drawn more coarsely. | Tiles at full sharpness first (M13). |
| A problem is solved when a file is written. | It is solved when the right person learns what was lost. Hence classes, outcome and look (M06, M12, M15). |
| Portfolios and redaction marks are hardly treated. | A portfolio's cover alone is no archive (M16). A redaction is never carried out for the sender, and somebody is told (M12). |

Its catalogue stands otherwise. For most of the 233 requirements the holder sees nothing, and the rewrite it lists is what they want.

## 4. Around the file

| wanted | today | missing |
|---|---|---|
| the original kept, with its digest | a file that already conforms is copied byte for byte | M01, M02 |
| a folder that never stops, sorted | one file a call; exit codes; a confined worker for each | M05, M06, M19 |
| one record a file | JSON with every loss, refusal and unchecked row | M02, M11, M12 |
| same input, same output | the library can take a time | M14; fonts of the machine are named in the record |
| reasons in a clerk's words | named causes and long sentences in English | M06: a fixed code and one plain sentence |
| the look checked afterwards | PDF/A is checked, the look is not | M15 |

The third pile holds two kinds: files with no archive, and files archived that a person should open. The record keeps them apart.

## 5. Worth having, taken by no shipped profile

Text recognised by a named tool, laid under a scan. The company's own seal or time stamp on the archive. Private data removed from the
metadata. An unfinished redaction carried out before converting. A page listing outside addresses. Names and values cut. Colours for
a press.
**An envelope**: a file nobody can open, put inside a one-page archive that says so. The last one is
[Q2750](../questions/Q2750-may-a-file-nobody-can-open-be-archived-as-one-page-of-facts.md).

Rejected: adding the signature again, or keeping it across a conversion, since any change to the bytes it covers breaks it; working
out a field's total again;
fetching anything from outside; dropping the page and keeping only a statement (A775).

## 6. Read and not read

Read: the profiles, the converter's reports, signatures, attachments and command line, review 3239 and its catalogue, and the sources in
`scenarios.md`. Not read: the German tax rules themselves, only two reports of them; ISO 19005-3, which the project does not hold,
so a file's claim to be part 3 cannot be checked; most of the font and colour code. Round 3246 was read as a draft, not compiled.
That a one-target row can attach the source (M08), and every other claim about behaviour, was read and not run.
