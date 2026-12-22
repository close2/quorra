# 9591 — Whose text a show is, is asked once a string

Status: accepted. Session 3183. Amends nothing; keeps what ADR 3356 and ADR 9322 decided. Code:
`crates/pdf-model/src/content/text/readback.rs` (`TextOf`, `text_of_a_show`, `read_back`),
`crates/pdf-model/src/content/text/show.rs` (`place_in_text_layer`, `ShowString`).

## The question

Two counted rows of `doc/checks/launch-path.toml` left their bands on a merge of six rounds. Release
builds of `launch_path` from both trees were counted by the walk's own command (callgrind, cleared
environment, rayon at one thread, this program's object) and diffed by function:

| `frame_kinstructions` | before the merge | after it | with this ADR | band |
|---|---|---|---|---|
| `xfa_filled_imm1344e` | 3258.7 | 3266.9 | 3257.3 | 3194 .. 3260 |
| `opt_demo` | 2912.8 | 2919.6 | 2911.7 | 2860 .. 2918 |

The whole change is `show_text`'s: +8.2 and +6.8 thousand. On the first row that is twelve
instructions for each of its 686 glyphs. The cause is ADR 9322's gate, which made
`place_in_text_layer` ask `glyph_depth` of every code. The graphics state stack's new entries
(ADR 9378), changed in the same merge, moved nothing.

## The decision

`read_back` and `place_in_text_layer` both asked, of every code, whether a Type 3 glyph description
shows it and whether a `ReversedChars` sequence holds it. Neither answer can change inside one string:
no marked-content operator runs there, and a description run for one of its glyphs restores the depth
before the next. So `ShowString` holds one `TextOf`, taken before the first code: the page's, a
reversed string's, or a glyph description's. A code then asks one value, not two, at each place.

The page's own text is asked about first, and the other two are answered in functions marked
`#[cold]`. That is measured too. As a `match`, the compiler tested the two rare answers before the
common one, and the rows read 3262.1 and 2915.6: five instructions a glyph above where they stood.

The cost is one enum to read, and a call a code for text in a description or a reversed string.

## Not taken

The readback's cursor is written after every glyph though only the next string reads it. Writing it
once a string would save more, but a tiling cell painted by a glyph may show text between, and
would then measure its gap from another place.
