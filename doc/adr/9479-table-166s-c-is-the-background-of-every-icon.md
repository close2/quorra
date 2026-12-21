# 9479 — Table 166's /C is the background of every icon an annotation shows

Status: accepted. Session 3160. Answers review 2367's E03 and E07. Clauses: ISO 32000-2 §12.5.2
(Table 166), §12.5.6.15, §12.5.6.16.

## Context

A text annotation's icon was painted on Table 166's `/C`, and the file attachment and sound icons
(ADR 0906) were not, on a comment that read the row as the text annotation's own. The row sits in
the table of entries common to every annotation, names no subtype, and gives `/C` as a colour for
"The background of the annotation's icon when closed". Tables 187 and 188 state no `/Open` for
either subtype, so neither has an open state.

## Decision

An icon a file attachment or sound annotation shows is always the closed one, and the row applies
as it reads: `/C` is filled behind the icon's square, through §12.5.6.2's group source, exactly as
for a text annotation (`appearance::icon_background`, shared by both). An absent or empty array
is the table's transparent and fills nothing. `text_icon`'s comment no longer calls those two
subtypes refused; only the stamp is.

## Consequences

A file attachment or sound annotation with a `/C` and no `/AP` now shows a coloured square
behind its icon. Test `annotations::a_file_attachment_or_sound_icon_paints_its_c_background`,
failing first.
