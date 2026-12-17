# 8349 — A draw's default UI over rich text and over a figure

Session 3018. Status: **accepted**. Context: ADR 8229 drew a `draw`'s `defaultUi` through the
widget pages 490–491 pair with its value's type and declined, by name, a `defaultUi` over rich text
or a geometric figure, drawing it as itself. Round 3018's census ranked that decline second by the
documents it held back (20 of 60 `/NeedsRendering` documents). It reads XFA 3.3 pages 220, 490–491,
673, 865 and 877, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 877: "Including the defaultUi property delegates the decision about what widget to use to the
XFA application", and where the container is a draw "the ui element merely controls the manner in
which the content is presented". Pages 490–491 key the choice on the value's content type and list
`text` among them, with a `textEdit`. Page 865's `allowRichText` "[s]pecifies whether the text may
include styling (also known as rich text)", in a `textEdit`; page 220 supplies rich text through a
`textEdit` with that attribute. No page lists a content type for an `arc`, a `line` or a
`rectangle`, and no widget page 877 names presents one.

## Decision

1. **Rich text is text**, a reading: a `defaultUi` over an `exData` of markup presents it through a
   `textEdit`, as page 865 and page 220 have a `textEdit` present rich text. The `defaultUi` holds
   no border or margin (page 673), so the widget frames nothing.
2. **A geometric figure is drawn as itself**, a choice: the application the pages delegate to is
   this program, no widget presents a figure, and a draw with no `ui` already draws its figure as
   itself. Nothing is declined for it. Every such object is drawn as before; only the decline,
   which held the producer's page, is gone.
3. A value the `value` grammar does not list stays declined by name, now naming that, and a
   `boolean` keeps ADR 8229's decline (page 759).
