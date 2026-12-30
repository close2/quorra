# 11371 — A password is tried as the standard has it, and then as it was typed

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.6.4.1, §7.6.4.3.3. Code: `pdf_syntax::crypt`.

## Context

§7.6.4.3.3 has a password of revision 6 prepared by SASLprep, written as UTF-8 and cut to 127 bytes. The preparation makes `ﬁlet` and `filet` one password. Writers exist that leave it out. qpdf 12.2.0, given `ﬁlet`, writes a file
that its own reader does not open with `filet`, and given the bytes of Latin-1 it stores those. A reader that follows the clause alone cannot open these files with the very password they were made with.

## Decision

1. **First the prepared password**, which is the standard's, for every file.
2. **Where that opens nothing, what was typed**, as UTF-8 without the preparation. That is a file whose writer left the step out, and the person has the right password.
3. **Then one byte for each letter**, where every letter is one of the first 256 of Unicode: a file made by an older command line.
4. **This is a repair for the reader and never for the writer.** A copy of ours is made from the prepared password only.
5. **No password in ASCII costs a second try**, since the three forms are then the same bytes. Others cost at most two more, each about two thousandths of a second for each of the two entries.

It opens nothing that is locked: each form is a function of what the person typed, and somebody who guesses can make them too.

## Not chosen

*The other old code pages*: each would be a try more for every wrong password, and no file showed one. *Refusing with a sentence about the writer*: the person has the password.
