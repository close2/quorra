# 10628 — A name, a string and a number past a bound are written within it

Status: accepted. Session 3417. Finding 3239-M09. Clauses: ISO 19005-2 sections 6.1.13 and 6.1.8, ISO 19005-4 section 6.1.7; ISO 32000-2 §7.3.3,
§7.3.5, §7.9.3, §9.4.3. Replaces "nothing can be done" in `doc/pdf-a-mitigations.md` for these rows; the picture of ADRs 3127 and 7293 comes
after what is here.

## Context

PDF/A-2 bounds a name at 127 bytes, a string at 32 767, an integer at 32 bits and a real at ±3.403 × 10³⁸. A document past one of
them was refused whole, or its page became a picture. The bounds are those of old machines and say nothing of the document. The owner's own
example of a refusal that should not be was the name of more than 127 bytes.

## A name past 127 bytes, and a font, colourant or structure type name that is no UTF-8

| mitigation | what is lost |
|---|---|
| another name within the bound, the same everywhere, the old one whole in the report and the history (`name-renamed`) | who looks for the old name, a program for its private key or a press for its ink, does not find it |
| the first 127 bytes (`name-cut`) | the same, and the rest of the name |
| the page as a picture | the page's content, and it answers only for names the page draws with |
| stop | the archive |

A name does one thing: it is the same as itself and different from the others (§7.3.5 compares bytes). So one map serves the whole file,
objects and content streams and default appearances. It gives each old name one new one, and no new name is one the file has or
one given before. A name that is no UTF-8 is written as the UTF-8 of its bytes read as Latin-1, which keeps every byte legible. A name that
selects a glyph of an embedded program is not touched: the program holds the other side of it, and the document is refused in those words.

## A string past 32 767 bytes

| mitigation | what is lost |
|---|---|
| a text field's value and an annotation's rich text as a text stream | nothing: ISO 32000 admits either there |
| a string a page shows as several in one `TJ` | nothing: §9.4.3 sets them side by side |
| cut at a whole character, the whole kept in a stream under a key of its own beside it (`string-moved`) | a reader shows the beginning; the rest is in the file and shown nowhere |
| cut (`string-cut`) | the rest |
| stop | the archive |

A signature's value is not cut: a signature of other bytes is none.

## A number past its bound

| mitigation | what is lost |
|---|---|
| an integer as the real of its value, where a real may stand | nothing |
| flags as the integer of the same 32 bits | nothing |
| the nearest number the part admits (`number-clamped`) | the value. The report names it |
| the page as a picture | the page's content |
| stop | the archive |

Which entry takes a real, an integer or flags is asked of the standard's own tables (`pdf-spec`); an entry no table knows takes a real.

## What each profile takes

| profile | names | strings | numbers |
|---|---|---|---|
| `as-shown`, `at-least-a-scan` | renamed | moved | clamped |
| `state-every-loss` | renamed | moved | clamped, each on the appended page |
| `no-data-loss`, `keep-everything`, `only-metadata-loss` | renamed | moved | what loses nothing, else stop |
| `refuse-any-loss` | stop | what loses nothing, else stop | what loses nothing, else stop |

`at-least-a-scan` and `state-every-loss` take the picture where these do not answer. No profile takes `name-cut` or `string-cut`; both are
built and a configuration can ask for them. A changed number is a changed fact, so the profiles that promise to keep data do not take it. The
three that promise what the window shows do: the number they write is the one the window drew with, or one no window can tell from it.

Each change is in `xmpMM:History`. A packet that cannot take the entry refuses the change.

## Consequences

`pdf-archive-convert` depends on `pdf-spec`. `pdf-syntax` writes a whole real past 32 bits with its period, so that it is read back as a real.

Tests: `tests/archive/values_past_a_bound.rs`.
