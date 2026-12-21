# 9485 — A copy spells a Latin ligature as its letters

Status: accepted. Session 3160. Answers review 2368's X09. Clauses: ISO 32000-2 §9.10.2 (a
`/ToUnicode` naming a presentation form is handed through as stated); ADR 1465 (search folds them).

## Context

A ligature named `/fi` in `/Differences`, or mapped to U+FB01 by a `/ToUnicode`, reads back as the
presentation form. Search already compared it as `fi`, so a search for `file` found it, but the copy
pasted U+FB01, which another program's search and spelling check do not read as the word.

## Decision

A copy spells each character of U+FB00 to U+FB06 as the letters `UnicodeData.txt` decomposes it to
(`pdf_font::shaping::fold`), in both the page-order and the logical text
(`viewer_core::select::ligatures_spelled`). The readback, and so the text layer and the search,
keep the character as read. Arabic and Hebrew presentation forms are not spelled out: a copy of
them keeps the shapes the page drew. The standard says nothing of what a copy holds, so this is a
choice.

## Consequences

Test `copy_and_find_agree::a_latin_ligature_is_copied_as_the_letters_it_is_found_as`, failing first.
