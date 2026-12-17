# 3009 — SOM's property steps; rich text justified and listed

2026-12-17, `pdf-viewer-lane7`, branch `round-3009` on `main` `328d70d58`. ADRs 8277 and 8278; ADRs
8279 to 8284 and Q2510 are unused.

- **`parent` and properties as steps** (XFA 3.3 pages 96–99, 103, 114, 360; ADR 8277). Over the
  template and the Form DOM, a step matching no child is read among the node's properties (page 97),
  an explicit name winning (page 98): `parent`/`#parent` climbs one level (page 103), to the
  template or form object above a top-level subform and to `xfa` (another DOM) above that; after a
  climb no index is inferred (a choice). Any other property — chapter 17's "Properties:" blocks for
  the nine classes, `template/som/properties.rs` — is declined by name (`Construct::Property`), as is
  an expression ending on the template or form object: page 360 lays out to an object.
- **Rich text justified** (pages 59–60, 1190; ADR 8278): each line but the `p`'s last holding text
  (all, for `justify-all`) is spread by one blank region per breaking space between its units, a
  unit's runs kept together; the white space and its decoration are replaced, not drawn.
- **Rich text lists** (pages 1209–1219): content indented 36 pt a level (minimal: tag and gap),
  the tag in the item's style right aligned 6 pt short of it on the first line; a list's own
  margins now reach every paragraph inside it (`rich_text/markup.rs`, Example 27.34). Not built:
  page 1219's right-to-left mirroring (the layout sets every line left to right).
- **Tests**: Example 3.37 and page 103 over both trees (`$.parent.Total_Price`,
  `Detail[1].parent.Tax`, `$.parent.parent`, a child named `parent`), Examples 3.18/3.19 (`.x`
  the field, `.#x` the attribute, `occur` at a higher level); a justified and a `justify-all`
  paragraph, a unit of two runs; Examples 27.31–27.34. **The look** (throwaway `xfa_look`
  example, deleted before the gates): a justified paragraph filling its draw, its last line left,
  `justify-all`'s last line spread; a numbered list with a wrapped item and a nested bulleted one.
- **Census** (linked; corpus): 989 → 970 lines, 96 unchanged. Removed: all 15 "justifies rich
  text" and both "holds a rich text list" declines (and their two summary lines); none added. No
  SOM decline was in either census before or after.
- `doc/todo/78` states what rich text sets now. Left: the tiled-flow direction (a reading for the
  owner), issue13597's ✃, right-to-left rich text. Ledger: no ISO 32000-2 clause touched, no row
  moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, for the public enum's
new variant; pdf-model's walks; the census), one run, stamps equal: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (9751 of 9751; audit-diff: 0 failed, 0 expected), doc 0, conf 0, fuzz 0, corpus 0,
raster_golden 0, drawn_while_read 0, audit_diff 0, census 0 (byte-identical to the census above).
This paragraph was restated from the run afterwards, and conformance alone rerun on it: conf 0.
