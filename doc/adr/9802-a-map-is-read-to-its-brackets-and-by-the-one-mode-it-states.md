# 9802 — A /ToUnicode array is read to its bracket, and a CMap in the one mode it states

Status: accepted. Session 3231. Review 3223 findings T13, T17. Clauses: ISO 32000-2 §9.10.3, §9.7.5.1, §9.7.5.3 (Table 118).
ADR 8487 stands for a CMap that states two modes.

## Context

The `/ToUnicode` reader left a `beginbfrange` array at the first string past the range, and at any element that is no string.
What was left of the array was then read as ranges, and gave text to codes the file never mapped. The CID reader reads the
same form to its bracket.

A vertical CMap whose stream dictionary omits `/WMode` was refused, and its text not drawn. Table 118's default 0 was taken
for a second statement that contradicts the file.

## Decision

- An array is read to the bracket that closes it. Each element stands for one code; one that is no string maps nothing and is
  reported; those past the range are passed over in silence; an array never closed is reported.
- With `/WMode` absent the CMap file's own mode is used, and `font/wmode-unusable` is logged where that mode is not the
  default. The entry's value "shall be the same as the value of WMode in the CMap file", and §9.7.5.1 has the CMap specify it.
- Two stated modes that differ are still refused.

## Consequences

Vertical text that was missing is drawn. The archive's own check of the entry is a rule of ISO 19005 and is unchanged. The
reverse, a dictionary stating 1 over a file that states none, is still refused: the reader of the file does not say whether
its 0 was written.
