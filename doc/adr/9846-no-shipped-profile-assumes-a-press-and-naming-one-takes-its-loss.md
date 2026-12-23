# 9846 — No shipped profile assumes a press, and naming one takes its loss

Status: accepted, 2026-12-23; the built parts are `config.rs` (`PRESS_ROW`, `press_is_assumed`, `authorisations`)
and `doc/profiles/at-least-a-scan.toml`.
Context: the owner's words of 2026-12-22 (`doc/profiles/README.md`), `doc/questions/A780`,
`doc/questions/A784`, ADRs 2518, 2700, 2701, 2704, 2705, 2747, 4065, 4146.

## The question

`DeviceCMYK` that ISO 19005 will not take as it stands has two built mitigations. One states the
profile of this reader's own assumed inks, which draws every value as the window drew it. The other
states a real press, GRACoL 2006 or the operator's, the loss `press-assumed`: every such colour moves.
`at-least-a-scan` took the second, by A780's item, because it was read as a profile for printing. The
owner's newer words say it is none, and that every shipped profile takes the mitigation for display.

## Decision

1. **`at-least-a-scan` no longer answers the `DeviceCMYK` row.** The assumed inks answer it, as they
   do under every other shipped profile: a statement and no loss. No file that converted is refused:
   the inks stand wherever GRACoL stood, and a mark overprinting under mode 1 goes the way it went, at
   the loss `overprint-mode` or as the page's photograph. The owner's newer words replace A780's item
   for this profile; the rest of A780 stands.
2. **`press-assumed` stays a mitigation an operator may name**, with `--authorise press-assumed`, a
   `discard` at the row, or a press.
3. **`[profile] press = "<file.icc>"` takes the loss it stands behind.** It was refused in a file based
   on a profile that did not take `press-assumed`, which with item 1 would be every shipped one. The
   key has one meaning, so it is the instruction. It is still refused where the same configuration
   answers the row `stop`: that file says two things at once.
4. **`grey-as-the-press-black` stays in `at-least-a-scan`, and it is the one answer kept that moves a
   colour.** Where grey is composited in four components beside a CMYK intent, no `/DefaultGray` is
   written (ADR 4066), so nothing built keeps the grey the window showed; with the answer removed the
   document would be refused, which is worse. A default that holds inside such a group, or the page's
   picture there, would let it go, and is owed.

## Consequences

A file `at-least-a-scan` writes from uncharacterised `DeviceCMYK` states other bytes than before and
draws nearer the source. An operator who wants the press names it, once.
