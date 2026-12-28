# 10700 — An attachment that spells its words otherwise is read or named

Status: accepted. Session 3441. Review 3440's C03. Clauses: ISO 32000-2 §12.5.6.23, §7.11.4. Amends ADR 10682. Code: `redact/spelled.rs`,
`redact/traces.rs` (`searched`).

## Context

An attached file counted as searched where its data are text. Much text does not hold its words letter for letter: a web page may write
`&#83;` for S, a mail message is often base64. The report was then silent as if the word were not there.

## Decision

1. **What stands for one character is read**: character references, the `S` and `\x53` of JSON and scripts, the `%53` of addresses.
   Markup is taken out, because a word may be parted by it, and the text is asked with it too.
2. **What takes a reader of its own is named as not searched**: RTF, PostScript, the encodings of mail, uuencoding, a letter by its name
   (`&uuml;`), and long rows of letters and digits.
3. **A file named so is searched all the same**, and a word found in it is said.

## Not chosen

Reading base64 and quoted-printable. What comes out is often another file: a package, a picture, a message with its own attachments.

## What it costs

Old character sets that have no mark of their own, such as Windows-1251, are read as Latin letters. A word in one is not found, and the file
is not named.
