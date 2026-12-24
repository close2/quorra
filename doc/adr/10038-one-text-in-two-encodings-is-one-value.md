# 10038 — One text in two encodings is one value

Status: accepted. Session 3286. Review 3174 finding H11. Clauses: ISO 14289-2 section 8.9.4.2, ISO 32000-2 §7.9.2.2. Extends ADR 4753.

## Context

ISO 14289-2 section 8.9.4.2: "the values of Alt and Contents shall be identical". Both entries are text strings, and the check
compared their bytes. A producer that writes `/Contents` in `PDFDocEncoding` and `/Alt` in UTF-16BE was told that it breaches the
section, and a save took the document's PDF/UA claim off.

## Decision

The two are compared as text. The value of a text string is its characters, and §7.9.2.2 gives three encodings of them. The check of
`/RC` against `/Contents` beside this one already reads it so (ADR 4824).

## Consequences

Two strings that differ only in a language escape sequence are one value here, since the escape states no character.
