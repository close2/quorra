# 11584 — A text string is written without the bytes that are no character

Status: accepted, 2026-12-31; built in `base_standard/text_strings.rs`. Extends ADR 9857, which has the rule for
the document information, and ADR 3522, whose loss it takes. Clauses: ISO 19005 section 5.1, ISO 32000-2
§7.9.2.2 and Annex D.3. Tests: `tests/archive/smaller_answers.rs`.

## The problem

A bookmark titled `Chapter 1` and a zero byte holds a byte `PDFDocEncoding` leaves undefined. The rewrite
carries it, the output then fails section 5.1, and the document was refused or pictured.

## What can be done, by what each costs

1. **Take off zero bytes at the end.** They are the ending of the string in the program that wrote it and are
   no character. Nothing is lost.
2. **Take out any other undefined byte.** What the producer meant by it may be a character of some code page,
   and it goes: the loss `damaged-data-as-decoded`, named by key and object.
3. **Read the string in a guessed code page.** It would keep more where the guess is right and write a wrong
   word where it is not, with nothing to say which.
4. A picture of every page, or no file.

## Decision

The first always, the second where the loss is taken. Only entries that are text for a person are rewritten:
a field's `/T` is not, since actions find a field by it.
