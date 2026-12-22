# 9601 — The XFDF file has one byte budget, and counts what it could not read

Status: accepted. Session 3187. Amends ADR 9407. Answers review 3185's K01 and K02. Clauses: ISO 32000-2
§12.7.4.1 (Table 226), §12.7.4.3 (Table 228), §12.7.5.3, §7.9.3; ISO 19005-4 section 6.4.1. Code:
`crates/pdf-archive-convert/src/xfdf.rs`.

## Context

ADR 9407's writer bounds how deep a field tree nests and refuses a field reached twice. It had no bound on what
it writes. Table 226 makes `/V` inheritable, so one value is written once for each field below it, and an `/RV`
stream many fields name was decoded once for each: a file of about 2 MB could ask for a file of 100 GB.

It also read a field's `/V` as a string or a name alone. §12.7.5.3 lets a text field's value be a
text stream from PDF 1.5 on, in the printed text and in its erratum alike, so
a value stated as a stream was left out, as was an `/RV` whose stream does not decode, while the decision's
sentence and the attachment's description said the values were kept.

## Decision

1. **One budget of 16 777 216 bytes covers a form's reading and its writing.** Every byte read as a name or a
   value is charged, decoded ones included, and every byte written to the file; so is each item of a `/Kids` or
   `/V` array looked at, since one array may serve many fields and an item that writes nothing would otherwise
   be free. Past it the row is refused with a sentence naming the bound, and its `on-failure` decides, as for
   ADR 9407's other refusals: a file of part of a form's values is not written.
2. **`/V` and `/RV` go through one reader** of a string, a text stream or a name.
3. **What was not written is counted.** A value that is no text, or whose stream does not decode, is counted
   into the attachment's description beside the unnamed fields; so is a value whose stream is damaged, which is
   written as far as its data goes. The decision's sentence says that the description counts them.

## Consequences

The figure is a choice, not a reading: no text states one, and forms people fill in state kilobytes. A form past
it keeps its actions' row refused rather than losing part of its values silently.
