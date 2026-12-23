# 9270 — A program decoded only in part is not judged as its producer's layout

Status: accepted. Session 3134. Context: ADRs 2619, 2636, 3427, 7277, 7557, 9223. Clauses: ISO 19005-2 section
6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2 §7.4 and §9.9; Adobe Technical Note #5176 for CFF and the
TrueType Reference Manual and the OpenType specification for sfnt, cited by section and paraphrased.

## The question

`doc/corpora`'s own refusals at `fonts/compact-font-programs-follow-their-format` (`020747`, `178360`, `477139`)
and `fonts/sfnt-programs-follow-their-format` (`435321`, `498264`), all five from `govdocs1-error-pdfs`. Does the
judge read each right, and is the departure the producer's?

## The five

Each departure is real in the bytes judged, and the judge reads the format right. Each refusing program's
`FlateDecode` data is damaged: it stops short (RFC 1951's data runs out or breaks its grammar) or its RFC 1950
Adler-32 disowns the bytes. mutool hands over the same bytes or none. So the place the judge names is where the
data stops, not a value the producer stated, which is ADR 2619's and ADR 2636's reading of such a stream: the file
holds the front of a program, not the program.

| file | program | damage | departure named | answer |
|---|---|---|---|---|
| `020747` | 112 (`F5`, shown) | Adler-32 | the Private DICT (6 bytes at 10 727) ends a byte past the program's 10 732 | the face `font-programs-embedded` writes replaces it, and the row no longer reaches it |
| `477139` | 114 (`F5`, shown) | Adler-32 | the Private DICT (25 bytes at 4 954) ends 5 bytes past 4 974 | as `020747`; program 116, decoded whole, has `12 15`, restated (ADR 7805) |
| `178360` | 28 programs, 26 named | 19 stop short (14 corrupt, 5 truncated), 9 Adler-32 | Private DICTs, INDEXes and strings past their ends | the shown fonts' programs replaced by faces; the file stays refused by a function stream no filter decodes (the fence) |
| `435321` | 104 (selected, nothing shown) | stops short: 3 373 of `/Length1`'s 10 276 | `DSIG` and nine more tables past the end | refused, naming the damage; 69 and 99, decoded whole, have their `checkSumAdjustment` summed (ADR 7557) |
| `498264` | 40 and 60 (selected, nothing shown) | stops short: 126 and 267 bytes | the directory past the end, its search fields | refused, naming the damage |

## The decision

1. **`compact_layout` passes over a program the embedding drops for a face**, as `sfnt_format` already did (ADR
   7557): no descriptor of the output names it. It judged the source's bytes there, so it refused a file whose
   output never carries them.
2. **A program of the source's whose stream decodes only in part, and that no face replaces, is refused as that**,
   in both modules, before it is judged. Writing it is not open: the base row's `damaged-data-as-decoded` (ADR
   3522) would write the front as a stream that decodes whole, a program its producer never wrote, and what the rest
   held no byte of the file states. The refusal names the damage. Without this, the cause names a byte where the
   data ran out as the producer's departure. `pdf_archive::program_stream_stopping_short` asks the question
   `program_stopping_short` asks of a descriptor's stream, so both rows read the same bytes the same way.

What is not decided: whether a font a page selects and never shows may lose its damaged program, which would change
no pixel and would remove the producer's bytes. That is a loss, and the owner's to grant; it is not asked here.
The owner granted it since (`doc/questions/A2637`), and ADR 9815 builds it.

## Consequences

`020747` and `477139` leave the two rows; `178360` keeps its fence. `435321` and `498264` stay refused with a sentence
that says why. The validator's findings are unchanged: the bytes do depart, and the row's finding says so.
