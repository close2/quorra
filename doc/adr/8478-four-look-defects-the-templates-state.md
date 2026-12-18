# 8478 — Four defects of two generated pages are what their templates state

Session 3034. Status: **accepted**. Context: round 3032 generated `xfa_bug1718741` and
`xfa_issue13213` whole and saw, looking at them, captions set in Courier, a button's caption running
past its button, "Companion Case No.:" cut off, a draw's line laid over the one above it ("État -
Ministère"), and "Commune" starting under its check box. Each was traced to the XFA 3.3 page that
decides it before any change, and to the template that states it; none is a defect of the layout,
and no constant is changed toward a picture (principle 5).

## What the texts and templates state

1. **Courier.** Each such caption has no `font` element; the field around it does (`Myriad Pro`,
   `Times New Roman`). Page 643 gives `caption` its own optional `font`, and no page gives a
   caption its field's: the only font inheritance the specification states is a prototype's
   (page 229). Page 229: where neither the element nor a prototype supplies a value "application
   defaults shall apply"; page 272: "the absolute omission of an element or attribute is almost
   always equivalent to its inclusion with default values"; page 743, the `font` element:
   "The default is Courier" (page 58 agrees).
2. **"Companion Case No.:"** has `reserve="32.0444mm"` and no `font`, so it wraps in Courier 10 pt
   (page 644: a caption beside the content is as wide as its `reserve`) into two lines a field of
   `h="0.25in"` cannot hold.
3. **The button caption** ("Add Another Appellee/ Attorney", 9 pt Times, `Button6`,
   `w="35.571mm"`) states no `reserve`; page 644: "When this attribute is omitted or has a value of
   "0" the height or width (as appropriate) is just enought to hold the content of the caption and
   text auto-wrapping does not occur", so it is one line wider than the button.
4. **"État - Ministère"** (`T75`, `w="179.99mm"`, no `h`) is one line: 71.68 pt bold, two spaces
   and 155 periods come to 508.1 pt of its 510.2 pt. The draw below it (`x="23.493mm"`,
   `h="4.964mm"`, `vAlign="bottom"`) holds about 496 pt of 8 and 9 pt text in 466.7 pt, so it wraps
   into two lines in a 14 pt box, and bottom alignment puts its first line over `T75`.
5. **"Commune"** (`T88`) is a `draw`, not a caption, and its `para` states `textIndent="-18pt"`
   with `marginLeft="0pt"`. Page 803: "A negative value indicates a hanging indent"; page 58 starts
   a paragraph's first line at the margin "plus … the first line indent", so it starts 18 pt left of
   the draw, under the check box beside it.

Where content overflows its container, page 55 makes a caption's behaviour and page 268 a draw's
"implementation-defined. It is the responsibility of the form creator to ensure that the region is
big enough to hold the content."

## Decision

1. **Each is drawn as the template states it**: Courier where the caption names no font, the
   region page 644 gives, the first line where pages 58 and 803 put it.
2. **Overflow is not clipped**, the choice pages 55 and 268 leave to the implementation, kept:
   text that extends past its region is shown rather than hidden, as page 54 requires of a field's
   content in a non-interactive context.

## Consequences

No code changes. The two documents stay generated; what a reader sees there is what the forms
state, and the record says so.
