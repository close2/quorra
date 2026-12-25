# 10098 — The order in which a character is looked for is stated once, and a placeholder is passed over

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.2 and §14.9.4; ISO 19005-2 section 6.2.11.7.2, ISO 19005-4 section
6.2.10.7. Amends ADRs 10001, 10021 and 10026. Code: `crates/pdf-font/src/loading/codes.rs` (`LoadedFont::stated_text`),
`crates/pdf-archive-convert/src/to_unicode.rs`. Tests: the unit tests of `codes.rs`; `tests/archive.rs`,
`a_placeholder_in_the_producers_map_does_not_hide_what_the_program_states`.

## The question

A producer's `/ToUnicode` gives a code U+0000. The program embedded beside it names the same glyph U+0416. The converter took
the map's value, found it forbidden, and wrote "unknown", a loss, for a character the file states.

## Decision

**One order, stated in the documentation of `LoadedFont::stated_text` and nowhere else.** The first source that gives a
character answers:

1. the font's `/ToUnicode`, with the map it is based on (ADR 10099);
2. the glyph name the code selects, or the registered collection its CID belongs to;
3. the embedded program's own word for the glyph: its name, then its Unicode `cmap`;
4. the name a symbolic TrueType font's `/Encoding` writes for the code.

The first two are §9.10.2's methods "in the priority given". The rest is what the file still says after them.

**A placeholder answers nothing.** Section 6.2.11.7.2 refuses U+0000, U+FEFF and U+FFFE, and its note asks for useful values
and not placeholders. A source that gives one is passed over, whichever it is: a glyph called `uni0000` too. A producer's
U+FFFD is no forbidden value, and it says that the character is unknown. Another source is asked first; where none
answers, the U+FFFD stays, and nothing is lost.

**That U+FFFD is the file's own word only where the file holds it**: in its map, in a glyph name, in its program. A registered
collection is read through a table Adobe publishes and the file only names, and so is a map whose `/UseCMap` names such a table. For a CID of no character such a table has U+FFFD
(`Adobe-CNS1`) or U+0000 (`Adobe-KR`). Neither is a character, so the next source is asked, and where none answers the
character is unknown and the loss is said.

**Within a program, the name and the Unicode `cmap` are two sources.** A name such as `uni0000` does not hide the character
the `cmap` gives the same glyph. The window reads the name, as it reads whatever comes first.

**A name of Annex D.6's set is a character only in a ZapfDingbats font** (ADR 10151), and a code shown only under a
replacement text loses nothing (ADR 10150). A Type 3 font has no program; its two sources are stated by ADR 10152.

**`/ActualText` is not in the list.** §14.9.4 has it replace what one sequence of the content shows. It speaks of a place on a
page, and a map speaks of a code wherever it stands. It stays in the file, where a reader prefers it at that place.

## What search and copying in the window do

**They answer as before.** They ask `LoadedFont::text`, and §9.10.2 has the first method win with whatever value it gives; no
clause has a reader of text refuse one. The two questions share one route past the map, so that they cannot disagree
about a code the map says nothing of.

## Not taken

- *The window passes over placeholders too.* It would find more text in such files, and §9.10.2's priority speaks against it.
