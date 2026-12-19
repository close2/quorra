# 8712 — A line's endings are stroked with the line's dash pattern, by Table 178

Session 3064. Status: **accepted**. Finding 2367-E04. Context: ISO 32000-2 §12.5.6.7 Table 178, §12.5.6.9 Table 181, §8.4.3.6.

`line()` and `polygon()` write `/BS`'s width and dash, then `draw_endings` strokes Table 179's shapes in the same graphics state. The
finding asked whether an ending is part of "the line" and found the code silent. The table answers it in two entries with the same
object: `/BS` is "the width and dash pattern that shall be used in drawing the line", and `/LE` names "the line ending styles that
shall be used in drawing the line". An ending is part of drawing the line, and the dash pattern is the one that drawing uses. A solid
ending on a dashed line would split one border style between two parts of a stroke the table treats as one; no entry states that.
Table 181 gives a polyline's `/BS` the same words.

**Decision.** No change to the drawing; `draw_endings` now says the above, with both rows quoted. A dash longer than an ending's lines
leaves them whole; a shorter one breaks them as it breaks the line.
