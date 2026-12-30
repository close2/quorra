# 11337 — One finding of a signature's check is one sentence

Status: accepted, 2026-12-30. Builds ADR [10915](10915-a-damaged-a-partly-signed-and-a-removed-signature-are-each-called-what-they-are.md) and the names of ADR [10902](10902-a-check-has-three-results-and-a-reason-in-plain-words.md); replaces the table of ADR [11307](11307-notices-has-one-entry-for-each-thing-its-answer-first.md). Clauses: ISO 32000-2 §12.8.1, §12.8.2.2,
§12.8.3.3.1, §12.8.3.4.5, §7.5.6; ETSI EN 319 102-1 clause 5.1.3. Code: `crates/viewer-core/src/signed.rs`, `crates/viewer-host/src/message_line/signed.rs`.

## The question

A window knew of a signature that it was *broken*, and that word held three findings: another digest, a signature that is not under its key, a range that leaves bytes out. A file cut off by a mail server read like a
forged one. What does each check give a person, and in which words?

## Decision

1. **The core hands over what was found, each finding by itself** (`Finding`), the gravest first. The line says the first; the entry in *Notices* begins with it, and puts the others under *Details*.
2. **Three results, in the words of ADR 10902**: *Confirmed*, *Cannot be confirmed*, *Do not rely on this*. They follow EN 319 102-1's passed, undecided and failed. What one finding comes to is `Finding::outcome`,
   and a signature comes to what its gravest finding does. It is confirmed only where nothing was found, and *not asked* is a finding.
3. **One clause for one finding**, written in one place. The line, the entry, the screen reader and a caller of the C interface get the same. The terminal and the reports keep the standard's words.

## How each sentence follows from its check

| finding | what the check found | the words after the result |
|---|---|---|
| `Altered` | the digest over `/ByteRange` is another than the one recorded (§12.8.1) | *what N signed was altered or damaged* |
| `NotUnderTheKey` | the value does not verify under the certificate's key | *the signature of N does not fit the certificate that came with it* |
| `AnotherCertificate` | the signing-certificate attribute names another; the clause calls that invalid (§12.8.3.4.5) | *… is not the one it names* |
| `CutOff` | the range is well formed and goes on behind the last byte | *the file ends before what N signed does* |
| `NamesNoPart` | the range is no range of this file in any other way | *… does not say which part of the file it is for* |
| `PartLeftOut` | the gap holds more than the signature's value | *the signature of N leaves part of the file out* |
| `StopsShort` | the range ends inside the save that added it | *… stops before the end of what was saved with it* |
| `ChangedAgainstTheRule` | a change §12.8.2.2 to §12.8.2.4 do not admit | *something was changed that N did not allow* |
| `Withdrawn` | a revocation, with its day where one is stated | *the certificate of N was withdrawn on …* |
| `NotForSigning` | the certificate states other uses | *… was not issued for signing documents* |
| `Unreadable`, `NoCertificate`, `SaysNotWhatWasSigned`, `UnknownKind` | the check could not be made, and why | *… cannot be read*, and so on |
| `TakenOut` | a later save took it out of the form (§7.5.6) | *a signature of N was removed from this document* |
| `Changed`, `NotCompared`, `Marked`, `FilledIn` | what the comparison of the two states names | *the document was changed after N signed it*, and so on |
| the others | who signed: self-made, run out, an old method, withdrawal not asked, nobody vouches | the reason, by name |

The first ten are *Do not rely on this*; all others are *Cannot be confirmed*.

- *Altered or damaged* stands together, since a digest cannot tell which. What to do stands in the longer words: ask for the file again.
- *Cut off* claims only that the file ends too early, which is a subtraction. That mail did it is said as *probably*.
- `NotCompared` does not say that the document was changed. `Marked` and `FilledIn` are said only where every change has that one name; the least doubt makes it `Changed`.
- A certificate that names another signer was *undecided* before, and a value under its key over attributes that record no digest was said to fit. Both were softer than the clause.
- A certifying level that Table 257 does not define gives nobody leave to change anything, and neither does one that only a later save states.

## A field nobody signed

It is no signature and stands in no line about signatures (§12.7.5.5). *Notices* has an entry that a place is still empty, and the report counts it.

## What it costs

Thirty-one findings must each be worded twice, what it is and what it means. The compiler asks for both, and a test asks of each that its result is the first word and that nothing under it calls the file fine.

## Not chosen

*One word for all that fails*: it is what others do and what made this work. *The number of a clause in the line*: it stands in the facts.
