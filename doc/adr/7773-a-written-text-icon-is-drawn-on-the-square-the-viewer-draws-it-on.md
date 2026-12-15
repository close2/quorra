# 7773 — A written text icon is drawn on the square the viewer draws it on

Session 2946. Status: **accepted**. Answers 2367-E02. Context: ISO 32000-2 §12.5.6.4, §12.5.3,
§12.5.5; `annotation::anchored_icon` (ADR 0471's retirement of the inscribed square); ADR 5648.

## The finding

A `Text` annotation with no `/AP` was drawn by the viewer on the twenty-unit square
`annotation::anchored_icon` hangs from `/Rect`'s upper-left corner, while
`appearance::for_annotation_in` — what a converter or a writer puts into a file — passed the file's
`/Rect` to `construct`, and `text_icon` drew the icon in the largest square inside it. A note with
`/Rect [100 100 300 140]` showed a 20-unit icon at the corner here and a 40-unit one centred in the
rectangle in the file this program wrote.

## Decision

**One answer to where the icon goes, `anchored_icon`, asked on both paths.** `for_annotation_in` now
constructs over the anchored square for a `Text` annotation and keeps `/Rect` as the form's `/BBox`.
§12.5.5's map from `/BBox` onto `/Rect` is then the identity, and §12.5.6.4's "shall behave as if
the NoZoom and NoRotate annotation flags … were always set" pivots both drawings about the same
corner (Table 167's `NoZoom` row), so the written icon lands where this viewer draws it at every
magnification. The artwork stays `crate::icon`'s documented choice and the size `ICON_SIZE`'s.

**A `/Rect` with no area is owed, not hidden.** §12.5.5 maps any written appearance onto a `/Rect`
of no area, which shows nothing, while this viewer draws the icon there. No stream agrees with the
viewer without a different `/Rect`, and choosing one is the writer's decision rather than this
function's, so `Written::owed` names it. A caller that writes owed streams refuses as it does any
partial rendering (`pdf-archive-convert`'s `APPEARANCE_INCOMPLETE`).

`appearance::text_icon_tests` holds both: every point the written content reaches lies in
`[100 120 120 140]` with `/BBox` `[100 100 300 140]`, and the no-area note is owed.

## Cost

`anchored_icon` and `annotation::is_empty` become `pub(crate)`. A converter now refuses a note
whose `/Rect` has no area, where it used to write an appearance no reader shows.
