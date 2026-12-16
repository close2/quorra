# 7926 — XFA plain text's tab set as rich text's, and the rule leader still declined

Session 2965. Status: **accepted**. Context: ADR 7869 (rich text's tabs at their stops). It reads
XFA 3.3 pages 61–64 and moves no ISO 32000-2 ledger row.

## The plain-text tab (page 61)

- **What the clause states.** "Within plain text a tab character (U+0009) is interpreted as a
  command to align with the next tab stop", and "[t]he group of text which is aligned by the tab
  stop starts with the character following the tab character and continues until end of record or
  another tab character is encountered". "Tab stops are properties of the enclosing container":
  `para`'s `tabDefault` and `tabStops`, with the alignments of page 62's table and the leaders of
  pages 63–64.
- **The same thing as rich text's.** That is chapter 27's tab with an `xfa-tab-count` of one, in a
  record of one font: `layout::rich::plain_tabbed` cuts a plain record at its tabs into that record
  and lays it out with `rich::tabbed`, so every choice ADR 7869 records holds for plain text too.
  Where it differs: the stops are the `para`'s alone (plain text has no markup to state its own),
  every tab advances by one stop, and the runs are in the object's one font.
- **Placed by the plain layout.** A line of a record that holds a tab carries its runs as the stops
  placed them and is set from its margin; a record without a tab in the same text is broken and
  aligned, justified included, as before. Tests: Examples 2.16 and 2.17 as plain text, default
  stops past a `textIndent`, and a rule leader declined.

## The rule leader (page 63), still declined

`rule(…)` "[d]raw[s] a rule as specified by the parameters. The rule is drawn in the current text
color", in a style (`dashed`, `dotted`, `solid`, and `double`, `groove` and `ridge` as solid, page
64) and a thickness. The layout's text is runs of characters; a rule is a stroked line, which needs
a primitive of its own in the layout's public `Node` and a host that strokes it — two crates and a
public type, not a small change. No census document states one, before or after: the decline stays,
with its room left blank and the text still at its stop. The page-aligned leader stays declined as
well; no census document states one either.
