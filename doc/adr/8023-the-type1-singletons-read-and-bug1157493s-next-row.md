# 8023 — The Type 1 row's singletons, each read against its section; `bug1157493`'s next row

Session 2977. Status: **accepted**; nothing built beyond ADRs 8021 and 8022. Context: ADRs 3558, 3641, 7325, 7910,
7973, 7974. Clauses: ISO 19005-2 sections 5.1 and 6.2.11.2; ISO 32000-2 §8.4.2 and §9.9; Adobe Type 1 Font Format
(1990), cited by section and paraphrased (`doc/third-party-data.md`).

## The question

After round 2971, `fonts/type1-programs-follow-their-format` refuses 18 files on `main` (pdf.js 10, `doc/corpora` 8):
`BlueScale` past section 5.6, 7 (ADR 7325 refuses it); `issue3207r`'s Flex joining point (ADR 7973); and ten files of
one cause each. Which of the ten can be restated without choosing a value, and where does `bug1157493` stop now?

## The singletons

Each cause is the converter's own sentence on `main`, probed file by file:

| file | cause (section) | reading | answer |
|---|---|---|---|
| `issue845r` | `/BlueValues`, `/OtherBlues` reals (5.3, 5.4) | every element an integer written `-10.000` | restated, ADR 8021; next `BlueScale` (5.6), the group's |
| `issue2462` | `vmoveto` inside Flex (8.3) | `dy vmoveto` is `0 dy rmoveto`'s point (6.4) | restated, ADR 8022; converts |
| `issue2176` | `/BlueShift 5.1` (Figure 2b) | a real with a fraction: a threshold of the producer's | refused |
| `issue1905` | two zones 0 units apart (5.8) | the zones' edges are the producer's values | refused |
| `303226` | a Flex 96 units tall (8.3) | the curve's height is the outline | refused |
| `issue1453` | an odd number of `dotsection`s (8.2) | the section defines the hint in pairs and says nothing of an unpaired one: closing it at `endchar`, or dropping it, is this converter's reading | refused |
| `issue18548_reduced` | a call of `Subrs` 5, not held (6.4, ch. 8) | what the glyph draws there is not in the file | refused |
| `issue14462_reduced` | `/.notdef` read, never defined (2.4) | writing one chooses its advance and outline | refused |
| `issue7769` | `lenIV -1` (5.12, 7.3) | a count of no random bytes no edition defines | refused |
| `504076` | no `closefile` (2.4) | two of its programs' encrypted portions decrypt to noise where the text ends (govdocs1's error set): the program is not all there | refused |

## `bug1157493`'s next row

With its Type 1 departure answered (ADR 7974), `bug1157493` stops under `no-data-loss` on
`conformance/adheres-to-the-base-standard`, beside `issue1350` and `issue6298`: a content stream needs the repair
`model/restore-with-nothing-saved`. §8.4.2 pairs every `Q` with a `q` that saved the state it restores, so a `Q` with
nothing saved is not the base standard, which ISO 19005-2 section 5.1 requires. ADR 3641 writes such an operator out
of the stream only where the profile grants `content-as-drawn` and this reader draws the page the same without it
(ADR 3558). `no-data-loss` grants neither that nor `page-as-image`, so the stream crosses byte for byte and the file
is refused by name, on the fence row. Nothing new is decided here: the profiles that grant it (`as-if-printed`,
`as-shown`, `state-every-loss`) convert the file.

## Consequences

The Type 1 row falls from 18 files to 17 (`issue2462` converts); its `BlueScale` group holds 8 (`issue845r` joins).
Eight singletons stay refused by name, each for a value or a text the file does not hold.
