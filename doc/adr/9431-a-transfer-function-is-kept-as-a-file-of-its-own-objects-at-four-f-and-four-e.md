# 9431 — A transfer function is kept as a file of its own objects at 4f and 4e

Status: accepted. Session 3154. A follow-on to ADR 1964, ADR 1978, ADR 2007, ADR 1270 and ADR 9407. Clauses:
ISO 19005-4 section 6.2.5 (paraphrased: a graphics state holds no `TR` key and a `TR2` only as `Default`), section
6.9 and Annexes A and B (paraphrased: a PDF/A-4f or PDF/A-4e file may hold an embedded file of any type); ISO
32000-2 §7.10, §8.4.5 Table 57, §10.5, §7.11.3 Table 43, §7.11.4.1 Table 45, §14.13.2.

## Context

Three shipped profiles answer the transfer-function rows at PDF/A-4f and PDF/A-4e with `preserve`,
`keep = "attach"` and `evidence = "always"`. Nothing read either key, so the rows fell to the table's loss
`transfer-function`, which no shipped profile authorises. Rounds 3149 and 3151 left the build open because it
needs a file format for a function, which the file states only as PDF objects.

## What the held texts say

**None of them defines a file format for a function.** ISO 32000-2 §7.10 defines the four function types only
as dictionaries and streams inside a PDF file, §10.5 says only where a transfer function stands and what it
does, and §14.13.2 asks of an embedded file only a valid MIME type, with `application/octet-stream` where the
type is not known. ISO 19005-4 is not held as text; its section 6.9 and Annexes A and B, as this tree reads them
(ADR 1285), admit a file of any type at 4f and 4e and name no format for this content. Erratum #314 withdraws
the halftone row from part 4 (`pdf_archive::errata`), so at 4f and 4e only the `TR` and `TR2` rows can fail.

## Decision

**The format is a choice, and this is it: the function's objects in clause 7's own syntax, as text.** Each row's
file holds one line for each graphics state (or halftone) whose function its removal took: the holder, then the
statement ADR 1964 already writes into `xmpMM:History`, `/TR 8 0 R, where 8 0 obj << … >>`, every object it
reaches written by `pdf_syntax::write`, and a stream's data decoded and in hexadecimal. The bytes are ASCII. Two
other formats were considered and not taken:

- **a PDF holding the objects** would be readable by any PDF processor, but §7.7.2 requires a catalog and a page
  tree, so this converter would compose a document around the function, which nobody wrote;
- **the stream's raw bytes** exist only for the two stream types (0 and 4), and leave the dictionary that gives
  them meaning behind.

The text is the producer's function and nothing else; the line labels are the history's. Files are
`transfer-functions.txt` for `TR` and `second-transfer-functions.txt` for `TR2`, so a document failing both files
two. The media type is §14.13.2's `application/octet-stream`, because no held text names a type for this text
(ADR 9407's reasoning). The relationship is Table 43's `Source`: the file is the producer's original of what the
archive no longer states (ADR 1270's reasoning).

**The function still goes, and the decision says so.** The decision is `Configured` with the rewrite the loss
takes, `TransferFunctionRemoved`, and the sentence `PRESERVED_TRANSFER_FUNCTION` states that the colours it
adjusted are now drawn as the content states them. The `xmpMM:History` statement stays a condition of the removal
(ADR 1964), with its bound. Where every function removed is `Identity`, the table's statement stands and nothing
is filed. A document with no `/ModDate` is refused by Table 45, as for every attachment (ADR 2820).

**`evidence` is read and not carried out.** `doc/pdf-a-mitigations.md` section 4.3 gives the key the limits
document's section 4.8 meaning: draw the page with the function and without it, and show whether anything
changed, before the function goes. Nothing draws that comparison. A row naming `evidence` therefore stays among
`Configuration::unbuilt`'s answers, and the removal stays the loss nobody authorised. Whether the shipped
profiles should wait for the comparison or drop the key is the owner's: `doc/questions/Q2654`.
The owner kept the key since (`doc/questions/A2654`), and ADR 9817 draws the comparison.

## Consequences

An operator profile answering a transfer-function row `preserve` with `keep = "attach"` and no `evidence`
converts at 4f and 4e, and the file also answers Annex A's embedded-file requirement. The shipped profiles still
refuse until Q2654 is answered. The one corpus witness with a non-identity function, `issue6931_reduced.pdf`,
states no `/ModDate`, so it is refused by Table 45 under such a profile.
