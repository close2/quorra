# Review 3203 — font programs, encodings, and the text a page shows and gives back

2026-12-22. A read-only audit of `pdf-font`'s reading side, of the text side of `pdf-model`'s
interpreter, and of selection, search and copy in `viewer-core`, over what was written since
2026-12-04. It audits `land-O` (`d836292e2`) and was worked in the worktree `pdf-viewer-audit3203`.
Nothing was built, run or timed: every cost below is an estimate from reading the code. Each finding
names the failing test a fix round writes first.

Findings:
[`3203-fonts-and-shown-text-since-december-audit/findings.json`](3203-fonts-and-shown-text-since-december-audit/findings.json),
`3203-F01` to `F14`: **14 findings: 0 high, 7 medium, 7 low.**

## The question

- Does each code select the glyph the clause names, in the clause's order, with the stated width,
  displacement and matrix?
- Is there a second reading of one rule that answers differently from the one that draws?
- What is drawn, and what is said, where a font is absent, partly there or does not read?
- Is the text given back the text the page shows, in order, with its replacements?
- Is a cache or an account keyed by less than what decides it, and is a system font looked for
  before page one needs one?

## The answer

**The showing arithmetic holds.** No finding is against §9.4.4's displacement, a width, a text state
operator, a `Tr` mode, a Type 3 matrix or a code's length. **The gaps are of three kinds.**

- **A fallback the clause states and the code does not reach.** F02 takes an empty `cmap` slot as an
  answer, so `post` is not asked. F05 takes a CID past the last glyph as a glyph, so the notdef
  mapping and CID 0 are not asked. F03 drops a Type 1 encoding written as a literal array.
- **Two readings of one rule.** F04, F05, F08, F11, F13 and F14 each have a second reading in the tree
  that answers correctly.
- **Something recorded against a position or a name that later means something else.** F01 leaves
  ranges behind when text is replaced. F07 adds two fonts together because they share a name.

No cache of fonts is keyed by too little, and no path looks for a system font before a page names a
font it does not embed.

## The findings

| id | severity | one line |
|---|---|---|
| F01 | medium | A section nested in one that `/ActualText` replaces keeps its old byte range, so an inner artifact, language or `/MCID` lands on the text that follows. |
| F02 | medium | A `cmap` slot holding glyph 0 is taken as a mapping, so §9.6.5.4's `post` table is never asked and `.notdef` is drawn. |
| F03 | medium | A Type 1 encoding written as a literal array is dropped: the font is refused, or its codes draw `.notdef`. |
| F04 | medium | A screen reader's caret lines are cut one per glyph in right-to-left, rotated and vertical text. |
| F05 | medium | A CID past a TrueType program's last glyph draws nothing instead of the notdef mapping's glyph or CID 0's, and is counted as a blank glyph. |
| F06 | medium | A `/ToUnicode` map's ranges are all scanned for every character shown; Adobe's own CJK tables state up to 3 953. |
| F07 | medium | What each font drew is counted by resource name, so a form's font that drew nothing is silent beside a page's font of the same name. |
| F08 | low | A program with both a symbol and a Unicode `cmap` subtable gives back no characters from either. |
| F09 | low | A glyph with no text of its own, just before a replaced section, is given that section's replacement. |
| F10 | low | A simple font embedding a CID-keyed CFF draws nothing where every other unreadable program gets a substitute. |
| F11 | low | A `post` name of several components, `f_i`, reads back as nothing. |
| F12 | low | `TimesNewRomanPSMT` is drawn from the carried face and `TimesNewRomanPS-BoldMT` from the machine's. |
| F13 | low | An sfnt under `/FontFile`, or a Type 1 program under `/FontFile3`, is refused though its bytes say what it is. |
| F14 | low | The validator gives a Type 3 `/Differences` name written before any code to code 0; the drawing drops it. |

## What holds

- **Showing.** §9.4.4's displacement with `Tc`, `Tw`, `Tz` and `Ts`; `TJ`; word spacing for a
  single-byte code 32 only; the clipping modes; Type 3 widths, `/FontMatrix`, `/Resources` search
  order and recursion.
- **Codes and CIDs.** Codespace matching, `cidrange` and `notdefrange`, `/UseCMap`, and every name of
  Table 116, which `stated.rs` or `predefined.rs` states. `/W`, `/W2`, `/DW2` and the vertical origin.
- **Simple encodings.** `/Differences` over a base encoding, the symbolic routes of §9.6.5.4 apart from
  F02, Symbol's and ZapfDingbats' own encodings, and Annex D's character column for the second.
- **Programs.** Bare CFF charsets and encodings, the replaced Font DICTs, the Type 1 `/FontMatrix`
  carried whole, points kept with their fractions, and the four upstream defects refused by name.
- **Substitution.** The request comes from the document alone. The catalogue of the machine's fonts is
  built on first need. Panose, the native-name reading and the condensing are written as choices.
- **Text given back.** §9.10.2's three methods in their order, `bfrange`'s last byte, bidirectional
  order, joining and folding, hidden text, soft hyphens, and the logical and page-order copies.
- **Kerning.** `GPOS` and `kern` by script and language, right-to-left pairs, and the published pairs.

## Looked at and not filed

- **`/WMode` where a `CMap`'s dictionary and its file disagree** is settled (ADRs 0045, 6301 and 8487).
  Comments at `composite.rs:99` and `:170` and `cmap.rs:574` still describe the earlier reading.
- **A substitute that lacks a named character** is reported only when the font drew nothing at all, as
  for a composite font. The sentence then blames the font's program. A wording fault, not a silence.
- **The word-gap and line-break heuristics** are choices with their ADRs (1502, 1515, 7823 and 9482).
- **A hard hyphen** kept in a copy and passed over in a search is ADR 7825's choice.
- **`joins`** has F04's assumption for highlights. It costs seams between rectangles, not lost text.
- **Doc comments fused to the wrong item** at `cff.rs:701-706`, `loading.rs:602`, `cmap.rs:1227`,
  `tounicode.rs:496`, `metrics.rs:851`, `program.rs:717` and `glyph_class.rs:198`. Nothing follows
  from them. A round that opens one of these files can move them.

## What was read

**Whole, or whole but for tests, by the round itself:** in `pdf-font`, `cmap`, `tounicode`,
`composite`, `encoding`, `loading` and all of `loading/`, `truetype`, `post`, `metrics`, `name_keyed`,
`glyph_names`, `glyph_class`, `substitute`, `substitute/native_name`, `substituted`, `fitted`,
`provider`, `predefined`, `shown`, `stated`, `vertical`, `runs`, `program`, `type1`, `type1_matrix`,
`charstring_points`, `standard`, `collection`, `panose`, `pairs` and `pairs/published`, `repair`,
`cff_reals`, `stretch`, `embed/reach`, `upstream_defect` and its `type1`, and `shaping/`. In
`pdf-model`, `content/text.rs` and `content/text/`, the text, Type 3 and marked-content operators of
`content/run/`, `content/marked`, `content/font`, `type3` and `displayed_text`. In `viewer-core`,
`select`, `search`, `readback`, `viewer/search` and `viewer/geometry`.

**In part:** `cff.rs` to line 1279, `cff_stretch.rs` to line 520, `embed/accented.rs` to its line and
curve commands, `stretch_cff.rs`'s opening, `standard_metrics.rs` but not its tables, `content.rs`'s
coverage report, and the copy path of `viewer/editing.rs` and `viewer/accessibility.rs`.

**Not read:** `embed.rs`, `embed/type1c.rs`, the writers of `cff.rs` past line 1279, `variable_text.rs`,
`case.rs` and the text answers of `query.rs`. The files review 3167 read were not read again.

**The standard:** §9.2.4, §9.3, §9.4, §9.6, §9.7, §9.8, the opening of §9.9, §9.10, §14.8.2.2 to
§14.8.2.6 and §14.9.4. Annex D was read only where the encoding tables cite it, and its tables were
not compared with ours row by row. In the dependencies, `read-fonts` 0.44.0's `cmap` lookups and
Type 1 encodings, and `skrifa` 0.47.0's `charmap`.

## Fix groups, in order

The groups share no file and can run beside each other.

1. **G1, replaced ranges** — F01, F09. `content/text/readback.rs`, `content/run/marked_ops.rs`.
2. **G2, glyph selection** — F02, F05, F08, F11. `truetype.rs`, `composite.rs`, `loading.rs`,
   `loading/glyphs.rs`, `loading/codes.rs`.
3. **G3, the Type 1 encoding** — F03. `type1.rs`.
4. **G6, the coverage account** — F07. `content.rs`, `content/text/show.rs`.
5. **G4, caret lines** — F04. `viewer-core/src/select.rs`.
6. **G5, `/ToUnicode` ranges** — F06. `tounicode.rs`.
7. **G7, programs and substitutes** — F10, F12, F13, F14. `program.rs`, `loading/opening.rs`,
   `substitute.rs`, `shown.rs`.

G2 and G3 change which glyphs a page draws, so each owes a corpus comparison before it lands.

## Questions

None for the owner.
