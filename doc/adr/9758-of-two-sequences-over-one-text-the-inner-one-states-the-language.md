# 9758 — Of two sequences over one text, the inner one states the language

Status: accepted. Answers review 3215's A04.

## Context

ISO 32000-2 §14.9.2.3 has a nested marked-content sequence's language override the one around it. The
page's descriptions are kept as ranges of its text, and the reader sorted them by range to find which
sequence is inside which. Two sequences over the same text have equal ranges, and the sort then kept the
order of the list, in which the inner sequence stands first because it closes first: it was read as the
outer one, and its language lost. A `Span` around the whole of a paragraph's text is the ordinary shape
of a paragraph in another language.

## Decision

1. The list's order is part of its contract: a sequence stands after everything inside it, because it
   is recorded at its `EMC`. `pdf_model::accessibility::outermost_first` is the one reading of that
   order, for the speech and for the language of each character.
2. A run whose language a replacement text states by an escape (§7.9.2.2.2) is recorded before the
   sequence that states the replacement, for the same reason: it is inside it.
3. A language stated inside content an `/ActualText` replaced is dropped with that content. §14.9.4 makes
   the value "a replacement, not a description, for the content", and a language kept for text that is
   gone would be the innermost statement over the replacement.
4. Two sequences over no text at one place keep the order they were recorded in. Neither encloses the
   other's text, and the order says which came first on the page.

## What this does not settle

Two nested sequences over no text, each stating an `/Alt` — a described group inside a described figure
— are indistinguishable from two in a row, and both are spoken. Telling them apart needs the depth
beside each range.
