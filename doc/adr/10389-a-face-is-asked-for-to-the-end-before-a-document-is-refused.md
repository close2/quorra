# 10389 — A face is asked for to the end before a document is refused

Status: accepted, 2026-12-26. ISO 19005-2 section 6.2.11.4.1, ISO 32000-2 §9.6.2.2. Code: `embed_simple`, `loaded_over`, `loaded_for_a_face`, `Asked` and `embed_faces` in
`crates/pdf-archive-convert/src/fonts.rs`, `fonts/described/from_pack.rs`, `fonts/described.rs`, `fonts/composite.rs`,
`fonts/photographed.rs`; `LoadedFont::load_standing_in` in `crates/pdf-font/src/loading.rs`; `stood_in_for` in `crates/pdf-font/src/standard.rs`. Tests: `archive_machine_face_renamed.rs`, `archive/lgc_pack.rs`, `archive/photographed.rs`.

## Context

The search for a face runs from the operator's, over the one the window drew from, to the Latin-Greek-Cyrillic pack and the shipped faces, and ends at the
picture of the page. Six steps ended it, and the document with it, before the last one had been asked:

1. A font is read first as this machine draws it. Where the machine offers no face for any code the font declares, it is not read at all, and neither the
   operator's face nor the pack was asked. What an archive holds then depended on whether the machine had fonts, which a confined window has not.
2. A standard font that a content stream names and nothing defines took the shipped face or none.
3. The pack's face went to a font without a descriptor only where the font was laid out by the standard widths.
4. An undefined font's refusal could not be photographed around, because it is no entry of the survey.
5. The narrow gate, a page no reader can read, was asked for one kind of composite font alone.
6. Past 256 fonts photographed around, the next refusal was the document's.

## Decision

**The window's face comes before a pack's in every route** (A2746, ADR 10018), and only the operator's, which is a statement, comes before it. The orders:

| font | order |
|---|---|
| simple, with a descriptor | operator's, window's, pack's where the shipped face lacks a shown code, shipped |
| simple, without a descriptor; a standard font nothing defines | the same |
| composite of a registered collection | operator's, window's, CJK pack's |
| composite re-keyed by its `/ToUnicode` | operator's, window's, shipped, CJK pack's, Latin-Greek-Cyrillic pack's |
| any that a route refuses | drawn again where the profile takes that, then the picture of the page |
| drawn as nothing by the window, or shown only in mode 3 | the shipped face for its metrics; no mark is chosen |

Where this program ships no face for any code the font declares, the window's face is still asked: what the shipped face is needed for there is the request the
font makes, and not a glyph (`stood_in_for`).

A font no face of the machine draws is read **standing in** over the face the search would come to: the operator's where one is named, the pack's
otherwise. An undefined standard font takes the search every font takes. The pack's face goes to any font without a descriptor, and the widths are written
as the file states them, at the loss `layout-from-this-viewer` where it states none. Every font a route refuses is held for the picture of its page,
whichever gate the profile opened. Where the narrow gate finds text a reader can read, the font's own refusal is the document's, as before. Past the
bound every later font that needs a face is held with the refused one, so the bound limits the work and not the outcome. Such a font was not refused: the report and the history name it as one no face was looked for.

**What a picture leaves blank is named** (`picture-incomplete`), with one exception. A composite font held by the narrow gate chooses glyphs of the program
that is missing (§9.7.4.2), no face could stand for it, and its blank is the loss `text-as-image` itself. A simple font's blank is a missing mark: a face with
the glyph would have shown it. A profile that takes `text-as-image` and not `picture-incomplete` therefore refuses such a page; the shipped ones that take the first
take both.

## What still refuses

- **A face the operator named that lacks a shown code** is not exchanged for another. `--font` states what the font is, and another face would contradict
  the statement. The page is a picture where the profile takes that.
- **One glyph with two widths** is no photograph's, because `program-redrawn` answers it with the text kept.
- **A font whose own program or map cannot be read** has routes of its own, and each ends at the same picture.

## Consequences

`as-shown` gives an archive for a page no reader can read whatever kind of font it shows. The redrawn font is still tried before the picture.
