# 3032 — Prototypes named by SOM, a reference naming nothing, and auto-hyphenation declined

2026-12-18, `pdf-viewer-lane7`, branch `round-3032` on `main` `77e942938`. ADRs 8461 to 8463, Q2533;
ADRs 8464 to 8468 are unused.

- **Prototypes by SOM** (pages 226–227, 360, chapter 3; ADR 8461): `prototype::by_som` resolves a
  `use` written as an expression (context: the using element, page 360; page 114's search) and a
  `usehref` of `#som(...)` or `.#som(...)` (context: `xfa`, page 227; `.` is the current document)
  over the template packet as written, with `som::parse` shared with the layout's resolver. Nameable
  elements are chapter 17's thirty with a `name` attribute; others are reached by tag (page 97).
  Declined by name: an inferred index (page 226 asks for one element), relative indexes, `[*]`,
  `..`, `$form`, another packet, an external URI. Loops and the chain bound are as before.
- **A `proto` is opaque** (page 96: "Transparency is limited to nameable objects"): Designer's
  `$template.#subform.designer__stylesheet.X` names its style only through a `proto`, and is said so
  and held. Q2533 asks the owner whether a prototype reference sees through one (recommended).
- **A reference naming nothing** (pages 226, 229; ADR 8462) is recorded (`Unfollowed::names_nothing`)
  but holds nothing back: page 229's defaults are what the form specifies.
- **Auto-hyphenation** (pages 56, 748; ADR 8463): `Para::hyphenate` is read, and a text whose
  paragraph enables it and that wraps is declined by name, plain or rich. It was ignored silently.
- **Census**: linked generated 19 → 21 (corpus 4 → 4). Newly generated: `bug1718741`, `issue13213`
  (a `use` of `designer__defaultHyphenation…`, which neither template holds). Still held by Q2533:
  `bug1716816`, `bug1721600`, `issue13633`. The hyphenation decline fires on no census document.
- **The look**: both producers' pages are a "please wait / upgrade" placeholder. `bug1718741` draws
  whole: captions with no `font` set in Courier, a button caption ("Add Another Appellant / Attorney")
  running past its button, "Companion Case No.:" cut at its box. `issue13213` draws whole but for a
  grown dotted-leader draw (`T75`, "État - Ministère …") wrapping over the draw below it, and
  "Commune" whose first letters sit under its check box. None is reached by this round's change;
  each is a layout question of its own.
- **Tests**: by SOM from `xfa` and `.`; a `proto` by tag and through it; a `use` searched from its
  element; what names nothing marked; a loop by SOM; the layout's two prototype cases; hyphenation
  where it wraps, plain and rich, and not where it fits or is off.
- Left: Q2533's answer; auto-hyphenation itself; the looks above; U+2012 and U+25B6 through this
  machine's faces; a caption whose content is not text. Ledger: no row moved. Owner audit files:
  none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9864 of
9864; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, corpus 0, raster_golden 0, drawn_while_read
0, census 0 (the figures above), audit_diff 0; conf 100 (this paragraph a placeholder). Written from
the run; conformance alone on it: conf 0 (559 of 559).
