# 7365 — An unnumbered heading takes its level from the sections around it

Session 2895, an audit round. Status: **accepted**. Row: §14.8.4.5 (`implemented`).
Context: review 2325's Y11; ADR 1405 (a titled `Sect` is a region).

## The finding

`viewer_accessibility::role::map` published §14.8.4.5's `H`, like `Title`, as a heading with no
level. A screen reader that moves by heading level reached no `H` heading, and its list of headings
showed them all at one level. Table 366's `H` row says the level exists:

> The heading level is not indicated through this structure element, but instead is derived from
> the nesting of the logical structure within a given Document or DocumentFragment structure
> element.

## The decision

1. **One level for each `Sect` between the `H` and the nearest enclosing `Document` or
   `DocumentFragment`, never less than 1** (`role::unnumbered_heading_level`). The clause does not
   say which nesting counts, so this is a reading, not a derivation. `Sect` alone counts because
   Table 365 makes it the one grouping type that groups "with consideration for their hierarchy".
   A `Part` groups "without consideration for their hierarchy", a `Div` is "orthogonal to the
   semantic structure", and `NonStruct` has "no inherent structural significance". The same row
   says an `H` "should always be the first structure element within its parent", so the nearest
   `Sect` is the one it heads: `Document > Sect > H` is level 1, `Document > Sect > Sect > H` is 2.
2. **The nearest `Document` or `DocumentFragment` ends the count.** The clause derives the level
   "within a given" one, so a fragment nested in a document starts its own outline.
3. **`tree::elements` asks it**, with the ancestors of the element in the page's answer, which
   holds every ancestor of an element it holds. `role::map` stays a function of one element.
4. **`Title` takes no level.** Table 366 gives it none. It encloses "the title of a document or
   high-level division of content", and is a `Heading` so that a person moving by heading lands on
   it. A level here would be invented.

## The cost

An `H` placed directly in a `Document` and an `H` heading its first `Sect` are both level 1,
because level 0 is not one a platform can carry. A nonstandard ancestor (one whose role map
reaches no standard type) is not counted, because it states no hierarchy. ISO 32000-1's `Art` and
`BlockQuote` are not counted either: their rows state no hierarchy.
