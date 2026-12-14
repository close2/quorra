# 7325 — A Type 1 program is restated to follow the Adobe Type 1 Font Format where nothing drawn changes

Session 2890. Status: **accepted**, built in `crates/pdf-font/src/type1_followed.rs`
(`pdf_font::type1::with_format_followed`, `FormatFollowed`, `NotFollowed`), `crates/pdf-archive/src/type1_sections.rs`
(`pdf_archive::type1_portions`) and `crates/pdf-archive-convert/src/type1_format.rs`
(`Rewrite::Type1FontFormatFollowed`). Context: ADR 7237, which made the validator's row
`fonts/type1-programs-follow-their-format` and left the converter's answer to lane 4; ADR 7277, the same answer for
CFF, whose shape this follows; ADR 2685, the widths route; ADR 3375, the refiling that unframes a program and measures
its lengths. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Tables 124 and
125); Adobe Type 1 Font Format sections 2.3, 2.4, 5.3, 5.6, 5.8, 5.13, 7.2 and 7.3 and Figure 2b — cited and
paraphrased, never quoted (`doc/third-party-data.md`).

## The question

Which of a Type 1 program's departures can a converter repair without deciding anything the producer did not state —
the authoring line's *does it invent marks?* — and which program does it judge, when three routes may write one?

## The answer, by departure

- **A Private dictionary entry the specification requires and gives the value of.** Section 5.3 requires
  `BlueValues` and tells a font wanting no alignment zones to state the empty array: a program stating none states no
  zones, which is what the empty array states. Section 5.13 requires `MinFeature` and `password` and gives each its
  one value. Each is written as `def` directly after the `begin` opening the Private dictionary, whose stated size is
  raised by as many. Restated.
- **A fixed-content portion other than 512 zeros and `cleartomark`** (`NoFixedContent`, `FewZeros`, `NoCleartomark`).
  Section 2.3 fixes its content, and section 2.4's `closefile` has ended the encrypted text before it, so nothing in
  it defines the font. Written as the section gives it, `/Length3` 532. Restated.
- **Everything else** — a `BlueScale` past section 5.6's restriction, zones closer than section 5.8 allows, a real
  where Figure 2b gives an integer (`BlueShift 5.1`), a `lenIV` of −1 no edition defines, a charstring read and never
  defined, a decrypted text never reaching `closefile`. Each is a value of the producer's; another would be this
  converter's choice. Refused, `NotBuiltYetFrom` with `Cause::Type1Format` naming the byte and the section. A real
  that is an integer written with a fraction (`-10.000`) would be a spelling of one value, but no file here departs
  on that alone, so it is not built.

The restatement decrypts the encrypted portion under section 7.2's key and encrypts it again; the four random bytes
are the plaintext's own, so the first ciphertext bytes section 7.2's two forms are told by do not change, and every
charstring keeps its bytes under section 7.3's encryption. A hexadecimal portion is not restated here: the refiling
(ADR 3375) writes it in binary first, and that is the program judged. The result is judged again, and every glyph's
name, advance and outline are drawn from both programs through `read-fonts`; any difference refuses.

## Which program is judged

The one written at the object: the metrics route's (`Metrics::at`, advances restated) where it restates one, else
the refiling's, else the embedding's, else the source's; and each copy the metrics route writes at a number of its
own (`Metrics::written`). The division into portions is the validator's own (`pdf_archive::type1_portions`, which the
row now calls too), so a program restated here is judged as the validator will judge it. The rewriter asks the
restatement before the metrics route and the refiling, and counts their rewrites with it, since it carries them.

The same holds now for ADR 7277's CFF answer: it judged the embedding's as-read program while the metrics route wrote
the restated one in its place, so a program needing both lost one. It judges the metrics route's program and copies
too.

## Consequences

- The row leaves `archive_unconsidered.txt`.
- Of pdf.js's ten files refused on the row per profile, three are restated (`annotation-text-without-popup`,
  `issue18548_reduced`: no `BlueValues`; `bug1157493`: a fixed-content portion of ciphertext) and one is answered by
  the refiling (`issue11740_reduced`, a Type 1 program under a `CIDFontType0`, written as the CID-keyed CFF ADR 3173
  files there); six stay refused by section: `issue845r` (reals in its blues, section 5.3, and `BlueScale`, 5.6),
  `issue17540` (5.6), `issue1905` (5.8), `issue2176` (`BlueShift 5.1`, Figure 2b), `issue7769` (`lenIV -1`, 5.12 and
  7.3), `issue14462_reduced` (a charstring never defined, 2.4). The format corpora's seven refusals on the row are
  unchanged, every one a value of the producer's. veraPDF passes all four outputs at 2b and at 4.
