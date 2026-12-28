# 10704 — A document's words stand between marks, on one line, and are written in one place

Status: accepted. Session 3443. Findings 3442-C01 and C05. Builds on ADRs 4392, 8271, 10413, 10555 and 10656.

Code: `crates/pdf-model/src/quoting.rs`; its users in `pdf-model/src/printed.rs`, `viewer-host` (`policy`, `printing/losses.rs`, `saving.rs`,
`unsaved.rs`, `password.rs`, `script_asks.rs`, `native_window.rs`) and the windows' own notes.

## Context

A sentence of this program carries strings a document chose: a field's name, its value, a file, a button. They stood in it bare. A field
named `total prints 1000, as its value is. Nothing is left out` made a sentence that reads as this program's own, in the one question whose
subject is that the document prints something else than it says. Escaping (ADR 4392) keeps out a line break and characters that turn the
direction of text; it does not say where the document's words end. A long name pushed the values behind it out of the line.

## Decision

**One module writes a document's words into a sentence**, and says each time where they begin and end:

| rule | why |
|---|---|
| between `"` marks, and a `"` inside them, or what a person takes for one (`”`, `″`), written as its escape | no name can close the marks and go on as this program |
| on one line: line breaks, U+2028 and U+2029 among them, and control characters written as their escapes | a second line would be a sentence of nobody's |
| characters that turn text or show nothing written as their escapes | what is read is what stands there |
| more than two blanks in a row written out | blanks push what follows out of sight |
| cut in the middle, never at the end; how much went is said after the closing mark | a file's name has its kind at the end, and the count is this program's |
| two values that are compared are shown from where they differ | a cut must not hide the difference it is about |

A name is cut at 100 characters, an address or a path at 600. **What a yes would open is not cut by this rule**: a question shows it whole, or
says itself what it left out (ADR 10555). The host line of an address has no marks: its letters are checked and nothing else stands on it.

**The program's words come first in the sentence of a print's losses**: `a field prints "1" where its value is "1000": field "total" (…)`. What
matters is read before the document has said anything.

`viewer_host::untrusted::said` stays for what is no document's string: another program's error, a path the reader chose.

## What it costs

- A quotation mark in a file's name reads as `\u{22}`, and a German or English typographic one as `\u{201c}`.
- The two joiners U+200C and U+200D stand as they are, since Persian and many emoji are written with them, and so does the Hebrew gershayim.
  Two names that differ in a joiner alone look alike.
- The marks do not tell a person who a string is from. The sentence around it has to.
- Not every sentence uses it yet. The history of session 3443 lists those that do not.
