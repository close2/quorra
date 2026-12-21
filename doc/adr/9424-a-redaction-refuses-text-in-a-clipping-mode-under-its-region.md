# 9424 — A redaction refuses a page whose region meets text shown in a clipping mode

Session 3153. Status: **accepted, built** (`pdf-transform`'s `redact::text`, `rewrite_show`).
Context: review 2324 finding D17; ISO 32000-2 §9.3.6 Table 104, §12.5.6.23.

## The question

Text shown in modes 4 to 7 adds its glyph outlines to the clipping path its `ET` sets. The walk
removed such codes like any other, which takes their outlines out of the clip: content painted
afterwards inside the text object's clip draws differently, outside the region as well as inside it,
and where every clipping glyph goes §9.3.6 is plain: "If no glyphs are shown or if the only glyphs
shown have no outlines (for example, if they are ASCII SPACE characters (20h)), no clipping shall
occur." What the glyphs clipped away would then be drawn whole.

## The decision

A code shown in a clipping mode whose box meets the region refuses the page by name, as the walk's
other §9.4.4 refusals do: the codes are still counted, and a page whose clipping text lies clear of
every region is redacted as before. Keeping the clip while removing the codes would mean writing a
clipping path this program composes in their place — the region's complement intersected with the
outlines — and that construction is not taken here.

## Left

The construction above, which would let such a page be cut: the removed glyphs' outlines replaced by
a clip of the region's complement over what they clipped. It is named, not built.
