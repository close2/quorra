# The Latin-Greek-Cyrillic pack — Noto Serif and Noto Sans Mono, the third download

ADR 2630 decided it and ADR 2934 built it: Noto's `latin-greek-cyrillic` family, as a second font
pack beside the CJK pack (A569's shape, A737 item 1), for a simple font the file does not embed
whose shown codes the Foxit serif or fixed face this program ships cannot all draw. Those faces
hold the Standard Latin set and nothing of Greek, Cyrillic or Latin Extended-A, so such a font has
been refused, or its pages photographed; the pack's face draws it as text.

## What it is for

A simple font the file does not embed, whose name asks a serif or an upright fixed-pitch face, and
which shows a code the shipped face has no glyph for. The face of the pack for the same style is
embedded in place of the shipped one, for the whole font: one design draws every code, and the
file's widths are restated into it so no glyph moves. Three dictionaries take it:

- a `Type1` dictionary that states a descriptor and no program: the face goes into that descriptor;
- a `TrueType` one of the same kind, re-filed as `Type1`, because Table 124 admits a bare CFF program
  under no key of a `TrueType` dictionary and §9.6.3 lets the two hold the same entries (ADR 2938);
- one of the standard fourteen stated by name alone: it is given a descriptor measured off the pack
  face, and the widths Table 109 then requires — the ones the page is laid out by (ADR 2938).

An `Adobe-Identity` composite font re-keyed from its `/ToUnicode` (ADR 2378) asks it last, after the
shipped face and the CJK pack.

**What goes in is a subset**: the glyphs the page shows and `.notdef`, a name-keyed CFF whose charset
gives each glyph its own name, named by ISO 32000-2 §9.9.2 in the program, `/BaseFont` and the
descriptor's `/FontName` (`XXXXXX+NotoSerif-Regular`), and held to the whole face glyph by glyph
(ADR 2939). The composite route writes its own CID-keyed subset (ADR 2378).

The face is the pack's and neither the producer's nor the one the window drew, which is the loss
`machine-face` (ADR 2162): `at-least-a-scan` discards it, `as-shown` stops. Ahead of it, where the
profile withholds that loss, comes the machine's own face the window drew the font from, where its
licence permits (ADR 2773). The viewer does not read the pack.

An italic fixed-pitch request takes one of the two obliques the script makes: Noto Sans Mono is
published in no italic, and an upright face is not the italic Table 121's `Italic` flag asks for, so
the upright instance is slanted by 12 degrees, the `ItalicAngle` of the standard fixed-pitch
obliques' metrics (`data/standard-fonts/afm/Courier-Oblique.afm`), and the report names it as a face
this program slanted (ADR 3048).

Not answered, each refused by its sentence as before: a sans-serif request
(Liberation Sans already covers Latin, Greek and Cyrillic), a font outside the fourteen that states
no descriptor (its layout is this viewer's or its own `/Widths`, ADRs 2898 and 3047), and a standard font the conversion
itself defines for a name a content stream uses with no font resource (ADR 2522).

## Layout

One directory, named `lgc-pack`, unpacked **beside the `quorra-transform` executable**, or anywhere
else and named with `--lgc-pack <dir>`:

| file | what it is |
|---|---|
| `NotoSerif-Regular.cff` | Noto Serif at weight 400, width 100 |
| `NotoSerif-Bold.cff` | Noto Serif at weight 700 |
| `NotoSerif-Italic.cff` | Noto Serif Italic at weight 400 |
| `NotoSerif-BoldItalic.cff` | Noto Serif Italic at weight 700 |
| `NotoSansMono-Regular.cff` | Noto Sans Mono at weight 400 |
| `NotoSansMono-Bold.cff` | Noto Sans Mono at weight 700 |
| `NotoSansMono-Oblique.cff` | Noto Sans Mono at weight 400, slanted 12 degrees by the script |
| `NotoSansMono-BoldOblique.cff` | Noto Sans Mono at weight 700, slanted 12 degrees by the script |
| `LICENSE.txt` | the family's `OFL.txt`: the SIL Open Font License 1.1 and its copyright line, verbatim |
| `SHA256SUMS` | each file's SHA-256, in `sha256sum`'s format |

Each program is a bare CFF, which Table 124 admits under a `Type1` dictionary as `/FontFile3
/Type1C` — the form the Foxit faces take — with every charstring desubroutinised so that its width
is its own first operand (ADR 2642). Every glyph is named by the Adobe Glyph List: one glyph under
each name the list gives a character the source maps, and `uniXXXX` where it gives none, so a
simple font's `/Differences` name reaches its glyph by §9.6.5's route. One departure is the owner's
choice (A888, ADR 2952), not a reading of §9.10.2: a name version 1.2 of the list mapped to two
characters, whose 2.0 character the source does not map, is drawn by its other 1.2 character's
glyph — in the four Noto Serif faces, `Delta` by the Greek capital delta, the one name it reaches.

`tools/state.sh` does not count the pack; `python3 -I -B tools/lgc-pack.py --source <dir> --out
<dir>` prints each face's glyph count and size.

**The program never fetches the pack.** A person downloads it — `quorra-lgc-pack-<n>.zip` on the
`snapshot` release, beside the binaries and the CJK pack — and unpacks it, which gives the directory
`lgc-pack`; without it, a font only the pack could draw keeps the shipped face's refusal, whose
sentence names the pack.

## How it is built

```
python3 -I -B tools/lgc-pack.py --fetch <empty dir>
python3 -I -B tools/lgc-pack.py --source <dir> --out <empty dir> [--zip <dir>]
```

The first downloads the inputs from the google/fonts commit the script names and refuses a file
whose SHA-256 is not the one it names: `NotoSerif[wdth,wght].ttf`, `NotoSerif-Italic[wdth,wght].ttf`,
`NotoSansMono[wdth,wght].ttf` and `OFL.txt`. google/fonts publishes the family only as variable
fonts, and the notofonts repositories hold no binaries on their default branch, so each face is one
static instance made by fontTools' `instancer` at its weight and the default width, and its
quadratic outlines are written as the cubic ones that draw the same curves. CI's `lgc-pack` job
runs both with fontTools 4.66.1's wheel fetched by its digest, then the pack's tests against the
built files, and on `main` uploads the zip for `snapshot.yml` to publish. `<n>` is the script's
`PACK_VERSION`, the next one only when a change moves a byte of the output, which is when the
digests `lgc_pack.rs` carries change.

**The licence.** ADR 2630 read `OFL.txt`: SIL Open Font License 1.1, one copyright line ("The Noto
Project Authors"), no Reserved Font Name, so the faces keep the family's name. The obligations are
the CJK pack's (A550's pattern): `LICENSE.txt` in the pack, the notice in `/NOTICE` section 8, and
every program the converter writes from the pack carries the licence verbatim in its stream's
`/Metadata` packet under `xmpRights:UsageTerms`. Every source states `fsType` 0, installable
embedding.

**The build is reproducible**: two builds from the same inputs under fontTools 4.66.1 wrote the
same bytes, and `crates/pdf-archive-convert/src/fonts/lgc_pack.rs` carries those bytes' digests.
A pack built from anything else is refused by name rather than embedded.
