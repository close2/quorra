# 10152 — What a Type 3 font states of a code is its map and its names

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.6.4 and §9.10.2; ADRs 10001 and 10098.
Code: `crates/pdf-model/src/type3.rs` (`Type3Font::stated_text`). Test: `a_code_this_reader_guessed_at_is_not_the_files_statement`
in the same file.

## The question

A reader who copies text from a Type 3 font that names nothing is given a guess: the character the code would be in
`StandardEncoding`. §9.10.2 leaves the choice to the reader. But whoever writes the text down for others has to know that it is a
guess, and `Type3Font::text` does not say.

## Decision

**`Type3Font::stated_text` answers without the guess**, as `LoadedFont::stated_text` does for a font with a program. The map is
asked and then the glyph's name; a placeholder of either is passed over; a U+FFFD the file writes stands where neither names a
character. `text` answers as before.

**A space keeps its character, in every simple font.** Where the content is written down with its text, code 32 of one byte is no
assumption: §9.3.3 has word spacing apply to it in "a simple font (including Type 3) or a composite font that defines code 32 as a
single-byte code", so the file treats it as a space, whatever its `/Differences` call it.
