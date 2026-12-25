# 10150 — A code shown only under a replacement text loses nothing

Status: accepted, 2026-12-25. Context: ISO 32000-2 §14.9.4; ISO 19005-2 section 6.2.11.7.2; ADRs 10021 and 10098.
Code: `crates/pdf-archive/src/survey.rs` (`Replacement::unreplaced`), `survey/marked_content.rs`,
`crates/pdf-archive-convert/src/to_unicode/unknown.rs`. Test: `tests/archive.rs`,
`a_code_shown_only_under_a_replacement_text_loses_no_character`.

## The question

A producer shows a drawn initial with a code its font names no character for, inside a marked-content sequence with an
`/ActualText`. The file says what is written there. The converter gave the code U+FFFD, said that a character was lost, and a
profile that accepts no loss got no file.

## Decision

**§14.9.4's text stands in the place of what the sequence shows**, so whoever searches, copies or reads aloud there meets the
replacement and never the map's value. The code is still given U+FFFD at part 2, because section 6.2.11.7.2 asks a value of every
shown code. It is not counted as unknown, and the rewrite loses nothing.

**Every showing has to be replaced.** One showing outside such a sequence is read through the map, and the loss is said.

**Only a text the content stream itself states counts, and only where the clause gives it that meaning.** A property list this
reader could not read, and an entry that is not a text string, replace nothing. Nor does an `/ActualText` under a tag other than
`Span`, which §14.9.4 names, or `Artifact`, which its agreed erratum adds: the window shows that text as well, but another reader
of the archive that follows the clause meets the map's value.

## Not taken

- *The `/ActualText` of a structure element* (Table 355), reached from the page's marked-content identifier. The survey of the
  content does not hold the structure tree. Such a code is still counted as unknown: the report says one loss too many,
  and never one too few.
