# 10018 — Every profile embeds first the face the window drew

> **Amended by ADR 10101**: `--font` goes in for a font without a descriptor too, and a face without outlines Table 124 carries is not said to be barred by its licence.

Status: accepted, 2026-12-24. Context: ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1; ISO 32000-2
§9.5 and §9.9.1; the owner's `doc/questions/A2746`. Supersedes ADR 2774; amends ADRs 2770, 2807 and 2828 where they rest on
it. Code: `crates/pdf-archive-convert/src/fonts/machine_bar.rs`, `prepare/font_rewrites.rs`. Tests:
`tests/archive_machine_face_renamed.rs`, `tests/machine_cid.rs`.

## The question

A file names a font it does not carry. The window draws it from a face of this machine's. Which face goes into the archive?

Two profiles, `at-least-a-scan` and `state-every-loss`, put the face this program ships there and named the loss
`machine-face`. The others put the window's own face in. ADR 2774 chose so for one reason: the same file then converts to the
same bytes on every machine. The price was that the profile meant to be the lowest bar changed letters it could have kept,
which is a loss no reader asked for.

## Decision

**Every profile embeds the face the window drew, wherever that face's licence and its form permit it.** The shipped face goes
in only where one of the two bars the other, and only under a profile that accepts `machine-face`.

- *The licence* is `fsType` in the face's `OS/2` table: §9.9.1 has the embedding obey it.
- *The form* is whether a route writes the face so that every shown code reaches the glyph the window drew, at the file's
  width. The route proves that before it writes.
- Where the shipped face goes in, the report, its JSON and `xmpMM:History` name the font, the face the window drew, and
  which of the two stood in the way. A person can act on each: another copy under another licence, or another face, goes in
  with `--font`.
- A profile that stops at `machine-face` still stops there, and only there.

`refuse-any-loss`, `only-metadata-loss`, `keep-everything`, `no-data-loss` and `as-shown` took the window's face already. None
had promised the same bytes everywhere, so no profile is left that ships its own face first.

## What it costs

**Two machines that hold different fonts may write two different archives of one file.** Each profile file says so beside the
problem, with the way round it: `--font <base>=<path>` names the face, and the output then depends on that file and on nothing
the machine holds.

**A test must not depend on it.** A corpus is judged with `pdf_font::substitute::no_machine_fonts()`, which takes every
machine's faces away for the life of the process, and every font is then drawn and embedded from what this program ships. So
the counts in `doc/checks/` are the same on every machine. What a machine's face does is tested with faces the test builds
itself and hands to `pdf_font::provider`.

## Not taken

- *The shipped face first, with the machine's as an option.* It keeps the bytes and changes the letters: the wrong way round
  for a person who wants what they saw.
- *A profile key.* Nobody has asked for the shipped face over the one they were shown. `--font` with the shipped file does it.
