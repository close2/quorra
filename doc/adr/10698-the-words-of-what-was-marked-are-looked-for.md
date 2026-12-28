# 10698 — The words of what was marked are looked for, not the whole of it

Status: accepted. Session 3441. Review 3440's C01, C04 and C08. Clauses: ISO 32000-2 §12.5.6.23, §7.9.2.2, §7.8.2, §14.6. Amends ADRs 3725
and 10679. Code: `redact/words.rs`, `redact/traces.rs`, `redact/unread.rs`, `redact.rs` (`look_outside`).

## Context

After a removal the report names each place that still says what was taken. The search asked whether a string held the marked stretch, letter
for letter. A person marks a line and not a word: "3.2 Contract with Smith." was looked for as that, and the bookmark "Smith", the
destination `/Smith` and the comment "Contract with Smith" gave no line. The same question decided which strings of a cut stream go.

It also cost each string times each stretch, with nothing to bound it.

## Decision

1. **Each word that tells something is looked for**: a number of three digits or more, a word of four letters or more, a shorter one that
   begins with a capital, which is then found with a capital only. Of a stretch with no such word, its first four words joined are looked for.
   Where a script has no spaces between words, two to four characters in a row stand for a word.
2. **A word cut by the region's edge, or by a hyphen at a line's end, is also looked for whole.** Half a name is in no bookmark.
3. **Two texts say one word where they differ in** letter case, accents, ligatures, a soft hyphen, spaces between single letters, the marks
   between a number's groups, or an ending of one or two letters. `SmithContract2024` holds "Smith". "Smithson" does not.
4. **Names are asked too**: tags, resources, destinations, and what an inline picture states beyond Table 91. Those that producers give to the parts of any file, such as `/Table` and `/Im1`,
   are left out. A name is said to stay and is not changed, because other parts of the file refer to it.
5. **The lines stay few.** Places share lines, at most eight to a line and 48 in all. A word that stands at more than sixteen places names
   sixteen, and the rarest words are named first. The rest are counted in one line that says so.
6. **A line never quotes the word**, nor a key of a path that holds it. The name of an attached file is the exception, because the
   person finds the file by it.
7. **The search costs the length of the text.** The words are in one table, and each word of a text is looked up a fixed number of times.
   A unit test counts the lookups.

## Not chosen

**A list of common words to leave out.** It would need one for each language, and a common word can be a name.

**Asking the person which words matter.** `redact` may run with nobody there. The report is the place where a person decides.

## What it costs

A common word of four letters gives a line where the old search was silent. It is said to be "a word or a number of" what was taken, so the person can
judge. A word of three small letters and a number of two digits are not looked for by themselves. A cut stream loses the idle strings that
hold any of the words, which no reader shows.

The search for a value in a script (ADR 3725) still asks for the whole value: what it finds refuses the file, and a common word must not.
