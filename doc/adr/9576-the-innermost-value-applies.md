# 9576 — In rich text the innermost value applies, over the container's

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/rich_text/{markup,style}.rs` and
`layout/rich.rs`. It retires two choices of ADR 7798: that markup margins add to the `para`'s, and that a stated zero is
as one unstated. Context: review 3169's X15, review 3173's S10; XFA 3.3 pages 44–45, 1189, 1208, 1211 and 1214.

- **Nested values.** Page 1214 says XFA "does not treat properties on nested elements as cumulative. Instead, the
  inner-most value applies." A list's margin, a list inside it and an item's own were summed; the innermost stated
  one now stands. Every property is handed down so, `text-decoration` included, `none` clearing it.
- **Over the container.** Page 45 gives the markup precedence over the object's `para` and `font`. A paragraph's
  margins and indent that the markup states, zero among them, stand in the `para`'s place, and `text-decoration` in the
  `font`'s; what the markup leaves unstated is the container's. An overline is the font's alone, for chapter 27 names
  none.
- **The body.** The top and bottom margins that frame the text are the `body`'s wherever it stands, inside an `html`
  or not; they were read by the element's depth.
- **`text-valign`** of the first paragraph aligns the text where the body states none: Example 27.14 states it on a
  `p`. One region has one vertical alignment, so a later paragraph's has nothing to act on.

`pdf-model`'s fields and notes read the same markup, so a nested margin in one is the innermost too.
