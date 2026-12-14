# Q2370 — What does a conversion write for a CIDFont whose `/CIDToGIDMap` names something other than `Identity`?

Source: round 2869; ADR 7157 decision 4; ADR 1094; ADR 2870; ADR 7093 and `doc/questions/A2328`; `doc/questions/A48`, `A694` item 3.
Status: **open**. It is answered when `A2370-what-does-a-conversion-write-for-a-cidfont-whose-cid-to-gid-map-names-something-other-than-identity.md` exists beside this file.

## What was found

`fonts/cid-to-gid-map-present` is the largest group in the round 2869 census that a remedy can
answer under both shipped profiles. ADR 7157 answers its absent-entry case. That leaves four
witnesses, each refused under both profiles:

| file (`doc/veraPDF-corpus/`) | the entry | refused at |
|---|---|---|
| PDF_A-2b `6-2-11-3-2-t01-fail-a` | `/CIDToGIDMap /NoIdentity` | 2b |
| PDF_A-2b `6-2-11-3-2-t01-fail-c` | `/CIDToGIDMap /` (the empty name) | 2b |
| PDF_A-4 `6-2-10-3-2-t01-fail-b` | `/CIDToGIDMap /identity` | 4 |
| PDF_A-4 `6-2-10-3-2-t01-fail-c` | `/CIDToGIDMap /` | 4 |

ISO 32000-2's Table 115 says "If the value of CIDToGIDMap is a name, it shall be Identity". Each of
these files breaks that rule. The standard says nothing about what a reader does with any other
name. This reader refuses the font (`pdf_font::composite`, `UnsupportedEncoding`). Under ADR 2870
that refusal is not an unreadable program, so ADR 1094's rule applies: the text is drawn as nothing,
at the dictionary's widths. Drawn at 40 dpi, `fail-a` shows its Chinese line and no "Font" heading.
`pass-a` shows both.

## Why it needs the owner

The two answers already given point different ways. Writing `Identity` would make the heading
appear: the producer almost certainly meant that (`/identity`), but it is a mark the window never
showed, and A48 says "never fill in an absence". Writing what the window shows means replacing a
readable program with one that draws nothing, and the producer's glyphs leave the file. A694
item 3 ("bake … the state we currently show") and A2328 (c) chose that road for annotations, but an
annotation's unselected streams are not a whole font program. A third answer is a viewer change:
read such a name as `Identity`. That would be a documented choice where the standard is silent on
an invalid value, and it is the viewer's decision, not the converter's.

## The question

What does a conversion write for an embedded Type 2 `CIDFont` whose `/CIDToGIDMap` is a name other
than `Identity`?

- **(a) Refuse, as now.** Cost: the four files, and every file like them, convert under no
  profile. The report names the row and the producer's value.
- **(b) Write what the window shows: nothing.** The font is embedded with a program whose every
  glyph the page shows draws nothing at the file's widths. That is the route ADR 2830 built for an
  unreadable program, extended to a program this reader refused over its map. It would be named
  under a loss, for instance `refused-map-as-drawn`, and listed in the report and in
  `xmpMM:History` with the producer's value. Cost: the producer's readable glyphs leave the
  archive, and a reader that took the evident intent shows text the archive no longer can.
- **(c) This reader reads a name other than `Identity` as `Identity`.** This is a viewer decision
  recorded as a choice, because the standard defines nothing for an invalid name. The window would
  then draw the heading, and the converter would write `Identity` under `cid-to-gid-map-as-read`,
  the producer's own value named in the report. Cost: the viewer draws glyphs through a mapping the
  file never validly stated. For `/NoIdentity` that is a guess, not a correction.
- **(d) (c) for a name that differs from `Identity` only in case, and (a) or (b) for the rest.**
  Cost: a narrow rule that reads intent into spelling.

**Suggested answer: (b).** It invents no mark and chooses no mapping, so it keeps A48's line, and it
is A694 item 3's rule applied with the machinery ADR 2830 already proves code by code. (c) is the
better archive of the producer's intent, but only if the viewer is willing to make that choice for
every document, not just in the converter.

**Meanwhile** the four stay refused. ADR 7157's sentence names the producer's value as the reason.
Nothing was built for this.
