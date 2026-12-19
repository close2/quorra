# 8713 — A free text annotation's text is laid out in what its border leaves of `/RD`'s rectangle

Session 3064. Status: **proposed** — held for `doc/questions/Q2564` (one `raster_golden` first page moves). Finding 2367-E05. Context: ISO 32000-2 §12.5.6.6 Table 177, §12.5.4; `Border::thickness`.

Table 177 gives one rectangle to both: "[t]he inner rectangle is where the annotation's text should be displayed. Any border styles
and/or border effects specified by BS and BE entries, respectively, shall be applied to the border of the inner rectangle". §12.5.4
puts a border "completely inside the annotation rectangle", so the band the border paints lies inside the rectangle the text is given,
and `free_text` laid the text out to that rectangle's edge: left-justified glyphs began on the stroke. The widget path already gives
text what the border leaves (`frame`, `Border::thickness`), for the reason `thickness` states: text over its own frame is struck
through by it.

**Decision.** `free_text_box` is the inner rectangle less the border's thickness (twice the width under a relief), and for a cloudy
border the cusps' rectangle less half the stroke, since the scallops bulge outward. A border too wide to leave anything returns the
rectangle whole, as text over a fill. `free_text` lays out in it and `free_text_frame` answers it, so the caret and the drawing agree.
The table states no clearance beyond the border, and none is added. Drawing is unchanged for a note with no border.
