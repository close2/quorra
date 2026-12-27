//! Clause 6.2.11 of ISO 19005-2 and clause 6.2.10 of ISO 19005-4: fonts.
//!
//! The largest tranche and the one PDF/A exists for. Both parts open it by saying what the whole
//! subclause is *for* — that the same glyphs come back in fifty years, and that the characters
//! behind them can still be recovered — and both then say that a requirement binds every font in
//! the file, including one shown only in text rendering mode 3, unless it says otherwise. Neither
//! of those two opening subclauses (ISO 19005-2 section 6.2.11.1, ISO 19005-4 section 6.2.10.1)
//! constrains a document by itself, so neither is a row here; what they do is fix the population
//! every row below is about, which is why they are named in this paragraph rather than left out.
//!
//! # Where the two parts differ, and it is not where one would guess
//!
//! Most of the subclause is shared word for word. Five places are not:
//!
//! - **Part 2 makes the Unicode rules a `shall` for Levels A and U only** (section 6.2.11.7.1
//!   says a Level B writer may ignore section 6.2.11.7). **Part 4 states the same rules as
//!   `should`** — section 6.2.10.7 and the first half of section 6.2.10.8 — so they bind no part 4
//!   target at all, and the rows carrying them cite part 2 alone.
//! - **Part 4 keeps two `shall`s inside those two subclauses**: the values in a `ToUnicode`
//!   `CMap` that *is* present, and that an `ActualText` entry states no private-use character.
//!   The second has no counterpart in part 2 whatsoever, which makes it the one font rule that
//!   is stricter in part 4 than in part 2.
//! - **Part 2 requires `CharSet` and `CIDSet`, where present, to be complete** (section
//!   6.2.11.4.2). Part 4's section 6.2.10.4.2 dropped both: it now permits subsetting and states no
//!   requirement.
//! - **Part 4's font-metrics subclause grew two rules** (section 6.2.10.5): a Type 3 font's
//!   `d0`/`d1` operands, and a vertical composite font's `DW2`/`W2`. Part 2 section 6.2.11.5 states
//!   neither.
//! - **The two font-metrics subclauses bind different glyphs**, and this list said four for as
//!   long as it missed it. Part 2 section 6.2.11.5 asks that the dictionary and the program agree
//!   for a font that is embedded and used for rendering, and says nothing about *which* of its
//!   glyphs; part 4 section 6.2.10.5 narrows the same rule to the glyphs referenced for rendering
//!   and exempts those referenced only in mode 3. So part 4 is the *weaker* of the two here — the
//!   reverse of the direction the entry above records — and a predicate that judged every stated
//!   width would report a part 4 file for a width it is not asked about.
//!
//! The `cmap`-subtable rules of section 6.2.11.6 and section 6.2.10.6 also differ in their detail —
//! part 2 wants one or more non-symbolic subtables, part 4 names (3,1) or (1,0) — but they are one
//! rule stated twice and are cited as such.
//!
//! # The two base standards number these subclauses differently, and one number is a trap
//!
//! **PDF/A-2 adheres to ISO 32000-1:2008 and PDF/A-4 to ISO 32000-2**, and every `§` in this file
//! is an ISO 32000-2 number (`doc/habits.md`'s convention). Across clause 9.6 the two editions do
//! not merely renumber: ISO 32000-2 removed *Font subsets* as a subclause of its own and
//! everything after it moved up one. So a reader checking a claim below against the edition a
//! PDF/A-2 file actually adheres to needs this table, and **the first row is the trap** — 9.6.4 is
//! a real subclause in both editions and a different one in each, so the wrong number resolves
//! silently instead of failing to resolve:
//!
//! | ISO 32000-2 | ISO 32000-1:2008 | subject |
//! |---|---|---|
//! | §9.6.4 | 9.6.5 | Type 3 fonts (ISO 32000-1's own 9.6.4 is *Font subsets*) |
//! | §9.6.5 | 9.6.6 | character encoding |
//! | §9.6.5.1 | 9.6.6.1 | general |
//! | §9.6.5.2 | 9.6.6.2 | encodings for Type 1 fonts |
//! | §9.6.5.4 | 9.6.6.4 | encodings for TrueType fonts |
//! | §14.7.5.4 | 14.7.4.4 | finding structure elements from content items |
//!
//! Everything else this file cites carries the same number and the same title in both editions,
//! which was checked rather than assumed: clause 7.3's object syntax, 7.9.2.2's text strings,
//! 9.6.2.1, 9.6.3, the whole of 9.7's `CIDFont` subclauses, 9.8's descriptors, 9.9's embedded
//! programs, 9.10's Unicode mapping, 14.9.4's replacement text and Annex D's character sets.
//! **That sentence is a test now**: `crate::editions` holds the whole crate's shifts in one table
//! and checks every `§` in these sources against both editions' headings.
//!
//! # Two populations, and why they are not the same one
//!
//! Almost every rule here is about *a font dictionary*, so its population is **every
//! `/Type /Font` dictionary the cross-reference table reaches** — the same bound
//! `super::file_structure` takes, for the same reason: both parts exempt an indirect object no
//! cross-reference section names. A font written directly inside one of those objects — a
//! descendant inside `/DescendantFonts`, a font inside a `/Font` resource dictionary — is reached
//! through the object holding it, which is what a finding names (`doc/adr/2413`). What the
//! population includes and should not is a font no page ever selects.
//!
//! Embedding is the exception, because its clause defines its own population: a font is used
//! when a content stream references one of its glyphs, and one shown only in rendering mode 3
//! is exempt. That answer cannot be read off a dictionary, so [`crate::survey::Survey`] walks the
//! content streams for it.
//!
//! # The rule every predicate in this file keeps
//!
//! **A predicate reports only what it has established, and stays silent where it cannot
//! decide.** Several of these clauses turn on a fact that lives inside the embedded font
//! program — an Adobe Glyph List name, a `cmap` subtable, a glyph's advance. `pdf-font` is the
//! reader for those and this crate now depends on it (`Cargo.toml` says why that keeps the
//! crate's design rather than bending it), so the rules that were unanswerable for want of it
//! are answered here.
//!
//! **All of the ones this paragraph used to list are answered, and by the same move each time:
//! the fact was inside `pdf-font` rather than on its surface, so `pdf-font` publishes it.** A
//! glyph's advance as the *program* states it is [`pdf_font::LoadedFont::program_advance`] —
//! where [`pdf_font::LoadedFont::advance`] is the *dictionary's*, which is the very number
//! Section 6.2.11.5 / section 6.2.10.5 compare it against — and an sfnt's `cmap` subtables, which
//! Section 6.2.11.6 / section 6.2.10.6 name by platform and encoding ID, are
//! [`pdf_font::LoadedFont::program_cmap_subtables`]. None of them is a second font reader here,
//! which is the condition this crate's dependency on `pdf-font` was taken under.
//!
//! The last four arrived together, because section 6.2.11.7's and section 6.2.11.4.2's rules turn
//! on them (ADR 0924):
//!
//! - **A `ToUnicode` `CMap`'s value set** is [`pdf_font::tounicode::ToUnicode::mappings`], which
//!   hands back what the file *said* rather than answering per code.
//!   [`to_unicode_values_are_usable`] used to ask the map about every code a font's code space
//!   holds, which was exact for no font: ISO 32000-2 §9.7.6.2 lets a code be one to four bytes
//!   and the walk stopped at two.
//! - **Which glyph name a simple font's encoding selected** is
//!   [`pdf_font::LoadedFont::selected_glyph_name`]. Section 6.2.11.7.2's second exemption is about
//!   the
//!   *name*, and every reading of a code — `text`, `naming_gap` — has by then taken §9.10.2's
//!   closing permission to choose a character where its methods fail, which hides exactly the
//!   fonts the exemption does not cover.
//!
//! Section 6.2.11.4.2's two rules came off `Unchecked` the same way and in the same ADR: what a
//! *program* contains, rather than what a code reaches, is
//! [`pdf_font::LoadedFont::program_glyph_names`] and
//! [`pdf_font::LoadedFont::program_character_identifiers`]. A `/CharSet` or `/CIDSet` claims to
//! list the program's whole set including the glyphs nothing draws, so a reader that answers per
//! code cannot check the claim at all.
//!
//! Where such a fact decides *whether the rule applies at all*, the requirement is
//! [`Check::Unchecked`] with the reason; where it decides only *some* of the cases, the
//! predicate checks the cases it can and its doc comment names the ones it declines. What no
//! predicate here does is guess, because a validator that invents a failure is worse than one
//! that admits a gap.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_font::LoadedFont;
use pdf_font::shown::{
    CONSISTENT, CmapWording, NotdefReference, cmap_admits, consistent,
    differences_without_unicode_cmap, embedded_under, program_glyph_count, subtables_as_words,
    unlisted_glyph_name,
};
use pdf_font::stated::{
    CidToGidMap, CollectionSide, ToUnicodeOwed, TrueTypeEncoding, UseCMap, base_encoding_name,
    carries_a_program, cid_to_gid_map, cmap_collection, collection_disagreements,
    collection_omissions, descendant, descriptor, is_symbolic, non_symbolic_truetype_encoding,
    subtype, symbolic_truetype_states_encoding, to_unicode_owed, undefined_cmap,
    unlisted_differences, unusable_to_unicode_values, unusable_value_of, unusable_values, use_cmap,
    write_modes,
};
pub use pdf_font::stated::{cmap_is_predefined, owes_a_cid_to_gid_map};
// One reading of a Type 3 font's encoding, `/Differences` over its base as ISO 32000-2 §9.6.4's
// step a) and §9.6.5.3 read it, for this validator, the converter and ISO 14289's checks alike
// (ADR 6560).
pub use pdf_font::shown::type3_encoding;
use pdf_font::tounicode::{MapUnread, Mapping, SourceCode, ToUnicode};
use pdf_model::structure::ParentTree;
use pdf_syntax::{Dictionary, Document, Lexer, Name, Object, ObjectId, Stream, Token, text_string};

use crate::Examination;
use crate::finding::{Findings, Where};
use crate::requirement::{Applies, Check, Clauses, Requirement};
use crate::survey::{MarkedIdentifier, SelectedFont};
use crate::table::states;
use crate::target::{Level, Part};

/// The rows this module contributes, which `super::TRANCHES` concatenates.
pub(super) static REQUIREMENTS: &[Requirement] = &[
    Requirement {
        id: "fonts/font-programs-conform-to-their-own-specifications",
        asks: "Every font and font program in the file shall conform to the base standard's \
               font clauses and to the format specifications those clauses refer to.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Unchecked(
            "judging a font program against its own format specification takes a validator of \
             each format, and an sfnt program's TrueType instructions and its tables beyond those \
             fonts/sfnt-programs-follow-their-format reads are judged by none; doc/adr/6439 says \
             what it would take. An sfnt program's directory and its head, maxp, hhea, hmtx, \
             loca, glyf, cmap and CFF tables are judged within a budget by \
             fonts/sfnt-programs-follow-their-format (doc/adr/7429). A bare CFF \
             program's structure under Technical Note #5176, and its Type 2 charstrings under \
             Technical Note #5177 within a budget, are judged by \
             fonts/compact-font-programs-follow-their-format (doc/adr/7173, doc/adr/7317), and a \
             Type 1 program's structure and charstrings under the Adobe Type 1 Font Format within \
             a budget by fonts/type1-programs-follow-their-format (doc/adr/7237, doc/adr/7373); \
             each leaves a program past its budget unjudged here. `pdf-font` reads \
             those formats to draw from them and reports what it could not use, not whether \
             the program is well-formed. The dictionary's \
             widths-array length is checked separately by \
             fonts/widths-array-covers-character-range (doc/adr/2178), and a Type 0 font's \
             descendant by fonts/descendant-fonts-holds-one-cidfont (doc/adr/2433)",
        ),
    },
    Requirement {
        id: "fonts/font-dictionary-states-type-font",
        asks: "Every font dictionary and CIDFont dictionary shall state its Type entry as the \
               name Font, which each of the base standard's font dictionary tables requires.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(font_dictionary_states_type_font),
    },
    Requirement {
        id: "fonts/cidfonttype0-glyphs-selected-by-cid",
        asks: "A CIDFontType0 whose embedded CFF program does not use CIDFont operators shall \
               not state a CIDToGIDMap stream, since the base standard selects its glyphs by \
               CID alone and the map would select others.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(cidfonttype0_glyphs_selected_by_cid),
    },
    Requirement {
        id: "fonts/cid-to-gid-map-only-on-embedded-type2",
        asks: "A CIDFont shall state a CIDToGIDMap only where it is a Type 2 CIDFont whose \
               TrueType program is embedded, as ISO 32000-1:2008's Table 117 restricts the entry.",
        clauses: Clauses::only_two("6.2.11.2"),
        applies: Applies::Always,
        check: Check::Implemented(cid_to_gid_map_only_on_embedded_type2),
    },
    Requirement {
        id: "fonts/compact-font-reals-state-a-number",
        asks: "Every real operand of an embedded Compact Font Format program's Top, Font and \
               Private DICTs shall state a number, as the format's specification encodes one.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(compact_font_reals_state_a_number),
    },
    Requirement {
        id: "fonts/compact-font-programs-follow-their-format",
        asks: "Every embedded bare Compact Font Format program shall be laid out as Adobe \
               Technical Note #5176 lays the format out — its header, INDEXes, DICTs and their \
               operands, charset, encoding and FDSelect — with Type 2 charstrings written as \
               Technical Note #5177 writes them, and hold exactly one font, as the base standard \
               requires of an embedded CFF.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(compact_font_programs_follow_their_format),
    },
    Requirement {
        id: "fonts/type1-programs-follow-their-format",
        asks: "Every embedded Type 1 font program shall be written as the Adobe Type 1 Font \
               Format writes the format — its opening comment, a clear-text portion ending in \
               eexec, an encrypted portion that decrypts to its Private and CharStrings \
               dictionaries with the entries the format requires of them, and the zeros and \
               cleartomark of its fixed-content portion — with charstrings whose commands are \
               written as the format's chapters 6 and 8 write them.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(type1_programs_follow_their_format),
    },
    Requirement {
        id: "fonts/sfnt-programs-follow-their-format",
        asks: "Every embedded TrueType or OpenType font program shall be laid out as the \
               TrueType Reference Manual and ISO/IEC 14496-22 lay the sfnt format out — its \
               table directory and checksums, and the head, maxp, hhea, hmtx, loca, glyf and \
               cmap tables it carries — with an OpenType program's CFF table laid out as Adobe \
               Technical Note #5176 lays the format out and its charstrings written as Technical \
               Note #5177 writes them.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(sfnt_programs_follow_their_format),
    },
    Requirement {
        id: "fonts/font-dictionary-states-its-subtype",
        asks: "Every font dictionary and CIDFont dictionary shall state its Subtype entry as one \
               of the names the base standard's font dictionary tables give it.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(font_dictionary_states_its_subtype),
    },
    Requirement {
        id: "fonts/base-font-is-a-name",
        asks: "Every font dictionary and CIDFont dictionary that states BaseFont shall state it \
               as a name, the type each of the base standard's font dictionary tables gives the \
               entry.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(base_font_is_a_name),
    },
    Requirement {
        id: "fonts/descendant-fonts-holds-one-cidfont",
        asks: "A Type 0 font's DescendantFonts shall be a one-element array whose element is a \
               CIDFont dictionary.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(descendant_fonts_holds_one_cidfont),
    },
    Requirement {
        id: "fonts/widths-array-covers-character-range",
        asks: "A simple font's stated Widths array shall have LastChar - FirstChar + 1 entries.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(widths_array_covers_character_range),
    },
    Requirement {
        id: "fonts/simple-font-states-its-widths",
        asks: "A Type 1, multiple master or TrueType font dictionary shall state FirstChar, \
               LastChar, Widths and FontDescriptor; under part 2 a Type 1 font named for one of \
               the standard 14 may instead leave all four out, and only all four. The descriptor \
               shall state its Flags.",
        clauses: Clauses::both("6.2.11.2", "6.2.10.2"),
        applies: Applies::Always,
        check: Check::Implemented(simple_font_states_its_widths),
    },
    Requirement {
        id: "fonts/cid-system-info-agrees-with-the-cmap",
        asks: "A composite font whose encoding is not one of the identity CMaps shall have the \
               same registry and ordering in the CIDFont and in the CMap, and the CIDFont's \
               supplement shall be at most the CMap's (the clause as the PDF/A working group's \
               agreed erratum corrects it).",
        clauses: Clauses::both("6.2.11.3.1", "6.2.10.3.1"),
        applies: Applies::Always,
        check: Check::Implemented(cid_system_info_agrees_with_the_cmap),
    },
    Requirement {
        id: "fonts/cid-to-gid-map-present",
        asks: "An embedded Type 2 CIDFont shall state a CIDToGIDMap entry that is either a \
               stream or the name Identity.",
        clauses: Clauses::both("6.2.11.3.2", "6.2.10.3.2"),
        applies: Applies::Always,
        check: Check::Implemented(cid_to_gid_map_present),
    },
    Requirement {
        id: "fonts/cmap-embedded-or-predefined",
        asks: "A CMap used in the file shall either be one the base standard predefines or be \
               embedded in the file as a CMap stream.",
        clauses: Clauses::both("6.2.11.3.3", "6.2.10.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(cmap_embedded_or_predefined),
    },
    Requirement {
        id: "fonts/embedded-cmap-states-its-own-write-mode",
        asks: "An embedded CMap's WMode entry shall be the same integer as the write mode the \
               CMap program itself states.",
        clauses: Clauses::both("6.2.11.3.3", "6.2.10.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(embedded_cmap_states_its_own_write_mode),
    },
    Requirement {
        id: "fonts/encoding-cmap-maps-codes-to-cids",
        asks: "An embedded CMap used as a Type 0 font's Encoding shall not state its mappings \
               with beginbfchar and endbfchar, the operators of a ToUnicode CMap.",
        clauses: Clauses::both("6.2.11.3.3", "6.2.10.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(encoding_cmap_maps_codes_to_cids),
    },
    Requirement {
        id: "fonts/cmap-uses-only-predefined-cmaps",
        asks: "A CMap shall not build on any CMap other than the ones the base standard \
               predefines.",
        clauses: Clauses::both("6.2.11.3.3", "6.2.10.3.3"),
        applies: Applies::Always,
        check: Check::Implemented(cmap_uses_only_predefined_cmaps),
    },
    Requirement {
        id: "fonts/font-programs-embedded",
        asks: "The font program of every font a content stream renders shall be embedded in \
               the file, the fourteen standard fonts included.",
        clauses: Clauses::both("6.2.11.4.1", "6.2.10.4.1"),
        applies: Applies::Always,
        check: Check::Implemented(font_programs_embedded),
    },
    Requirement {
        id: "fonts/font-maps-read-as-written",
        asks: "A font dictionary's ToUnicode entry shall be a CMap stream whose entries read \
               as §9.10.3 states them, its Encoding a name the base standard predefines or an encoding dictionary whose BaseEncoding is \
               one, and its Differences an array of codes each followed by glyph names.",
        // Section 5.1 in both parts, through ISO 32000-2 §9.10.3 (Table 109 and Table 121 give
        // `/ToUnicode` as a stream), §9.6.5.1 (Table 112's `/BaseEncoding` and `/Differences`)
        // and Table 109's `/Encoding`: a departure this reader read past is a file that does not
        // adhere to the base standard, read from the reader's log (ADR 3570).
        clauses: Clauses::both("5.1", "5.1"),
        applies: Applies::Always,
        check: Check::Implemented(font_maps_read_as_written),
    },
    Requirement {
        id: "fonts/font-programs-filed-by-their-format",
        asks: "A font program shall be embedded as the base standard's section 9.9 defines it: \
               under the descriptor key, and for a FontFile3 the Subtype, that the section's \
               table gives the program's format under the font's dictionary.",
        clauses: Clauses::both("6.2.11.4.1", "6.2.10.4.1"),
        applies: Applies::Always,
        check: Check::Implemented(font_programs_filed_by_their_format),
    },
    Requirement {
        id: "fonts/font-programs-embeddable-without-permission",
        asks: "Only a font program that may lawfully be embedded for unlimited, universal \
               rendering shall be used.",
        clauses: Clauses::both("6.2.11.4.1", "6.2.10.4.1"),
        applies: Applies::Always,
        check: Check::Unchecked(EMBEDDING_PERMISSION_IS_A_LICENCE),
    },
    Requirement {
        id: "fonts/embedded-programs-define-every-glyph-shown",
        asks: "An embedded font program shall contain a definition for every glyph the file \
               renders from it.",
        clauses: Clauses::both("6.2.11.4.1", "6.2.10.4.1"),
        applies: Applies::Always,
        check: Check::Implemented(embedded_programs_define_every_glyph_shown),
    },
    Requirement {
        id: "fonts/embedded-programs-are-what-a-processor-renders",
        asks: "A conforming processor shall render from the embedded font programs rather than \
               from a locally resident, substituted or simulated face.",
        clauses: Clauses::both("6.2.11.4.1", "6.2.10.4.1"),
        applies: Applies::Always,
        check: Check::Processor(
            "the last sentence of the embedding subclause, and the one that says what the four \
             sentences before it are for: a file that carries every program it uses proves \
             nothing if the program reading it reaches for a system face instead. No document \
             can fail it — it is an obligation on this program, which `doc/PLAN.md` section \
             5a's ledger is where a claim about our own font loading belongs",
        ),
    },
    Requirement {
        id: "fonts/charset-lists-every-glyph-in-the-program",
        asks: "Where an embedded Type 1 font's descriptor states a CharSet string, it shall \
               name every glyph the font program contains and not only the glyphs the file \
               uses, and no glyph the program does not define.",
        clauses: Clauses::only_two("6.2.11.4.2"),
        applies: Applies::Always,
        check: Check::Implemented(charset_lists_every_glyph_in_the_program),
    },
    Requirement {
        id: "fonts/cidset-lists-every-cid-in-the-program",
        asks: "Where an embedded CIDFont's descriptor states a CIDSet stream, it shall mark \
               every CID the font program contains and not only the CIDs the file uses, and no \
               CID the program does not contain.",
        clauses: Clauses::only_two("6.2.11.4.2"),
        applies: Applies::Always,
        check: Check::Implemented(cidset_lists_every_cid_in_the_program),
    },
    Requirement {
        id: "fonts/widths-agree-with-the-program",
        asks: "The glyph widths the font dictionary states shall agree with the embedded font \
               program's own, to within a thousandth of a text-space unit.",
        clauses: Clauses::both("6.2.11.5", "6.2.10.5"),
        applies: Applies::Always,
        check: Check::Implemented(widths_agree_with_the_program),
    },
    Requirement {
        id: "fonts/type3-glyph-procedures-state-their-width",
        asks: "A Type 3 font used for rendering shall have d0 or d1 operands in each glyph \
               procedure that agree with the width the font dictionary states.",
        // Part 2 through section 5.1: ISO 32000-1 9.6.5's Table 113 says of `d0`'s and `d1`'s
        // horizontal displacement that it shall be consistent with the corresponding width in
        // the font's Widths array, and a conforming PDF/A-2 file adheres to all of ISO 32000-1's
        // requirements (ADR 5856).
        clauses: Clauses::both("5.1", "6.2.10.5"),
        applies: Applies::Always,
        check: Check::Implemented(type3_glyph_procedures_state_their_width),
    },
    Requirement {
        id: "fonts/vertical-metrics-agree-with-the-program",
        asks: "Where a composite font is rendered in vertical writing mode and its program \
               carries vertical metrics, those shall agree with the DW2 and W2 entries.",
        clauses: Clauses::only_four("6.2.10.5"),
        applies: Applies::Always,
        check: Check::Implemented(vertical_metrics_agree_with_the_program),
    },
    Requirement {
        id: "fonts/non-symbolic-truetype-program-maps-every-code",
        asks: "A non-symbolic TrueType font used for rendering shall have a cmap subtable in \
               its embedded program through which every needed glyph lookup can be made.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(non_symbolic_truetype_program_maps_every_code),
    },
    Requirement {
        id: "fonts/non-symbolic-truetype-uses-a-standard-encoding",
        asks: "A non-symbolic TrueType font shall name MacRomanEncoding or WinAnsiEncoding, \
               either as its Encoding entry or as the BaseEncoding of its encoding dictionary.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(non_symbolic_truetype_uses_a_standard_encoding),
    },
    Requirement {
        id: "fonts/non-symbolic-truetype-differences-are-listed-names",
        asks: "A non-symbolic TrueType font shall state a Differences array only when every \
               name in it is in the Adobe Glyph List.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(non_symbolic_truetype_differences_are_listed_names),
    },
    Requirement {
        id: "fonts/non-symbolic-truetype-differences-need-the-unicode-cmap",
        asks: "A non-symbolic TrueType font shall state a Differences array only when its \
               embedded program carries the Microsoft Unicode (3,1) cmap subtable.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(non_symbolic_truetype_differences_need_the_unicode_cmap),
    },
    Requirement {
        id: "fonts/symbolic-truetype-states-no-encoding",
        asks: "A symbolic TrueType font shall not state an Encoding entry in its font \
               dictionary.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(symbolic_truetype_states_no_encoding),
    },
    Requirement {
        id: "fonts/symbolic-truetype-program-has-a-usable-cmap",
        asks: "A symbolic TrueType font's embedded program shall carry a cmap subtable of the \
               kind its part names.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(symbolic_truetype_program_has_a_usable_cmap),
    },
    Requirement {
        id: "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
        asks: "A TrueType font that is rendered shall let every character code reach its glyph \
               by the base standard's own procedure, without a mapping the reader invents.",
        clauses: Clauses::both("6.2.11.6", "6.2.10.6"),
        applies: Applies::Always,
        check: Check::Implemented(truetype_codes_reach_glyphs_by_the_standard_route),
    },
    Requirement {
        id: "fonts/to-unicode-present",
        asks: "Every font shall carry a ToUnicode CMap mapping its referenced codes to Unicode, \
               unless it falls under one of the clause's four exemptions.",
        clauses: Clauses::only_two("6.2.11.7.2"),
        applies: Applies::FromLevel(Level::U),
        check: Check::Implemented(to_unicode_present),
    },
    Requirement {
        id: "fonts/to-unicode-maps-every-shown-code",
        asks: "A ToUnicode CMap a font outside the clause's four exemptions carries shall map \
               every character code a content stream shows with that font.",
        clauses: Clauses::only_two("6.2.11.7.2"),
        applies: Applies::FromLevel(Level::U),
        check: Check::Implemented(to_unicode_maps_every_shown_code),
    },
    Requirement {
        id: "fonts/to-unicode-values-are-usable",
        asks: "Every Unicode value a ToUnicode CMap states shall be greater than zero and \
               shall be neither U+FEFF nor U+FFFE.",
        clauses: Clauses::both("6.2.11.7.2", "6.2.10.7"),
        applies: Applies::FromLevel(Level::U),
        check: Check::Implemented(to_unicode_values_are_usable),
    },
    Requirement {
        id: "fonts/actual-text-covers-private-use-characters",
        asks: "A character mapped into the Unicode Private Use Area shall be covered by an \
               ActualText entry, alone or as part of a sequence.",
        clauses: Clauses::only_two("6.2.11.7.3"),
        applies: Applies::FromLevel(Level::A),
        check: Check::Implemented(actual_text_covers_private_use_characters),
    },
    Requirement {
        id: "fonts/actual-text-states-no-private-use",
        asks: "An ActualText entry shall not itself contain a character from the Unicode \
               Private Use Area.",
        clauses: Clauses::only_four("6.2.10.8"),
        applies: Applies::Always,
        check: Check::Implemented(actual_text_states_no_private_use),
    },
    Requirement {
        id: "fonts/no-notdef-glyph-shown",
        asks: "No text-showing operator in any content stream shall reference the .notdef \
               glyph, whatever the rendering mode.",
        clauses: Clauses::both("6.2.11.8", "6.2.10.9"),
        applies: Applies::Always,
        check: Check::Implemented(no_notdef_glyph_shown),
    },
];

// --------------------------------------------------------------------------------------------
// The population every dictionary-shaped rule is about.
// --------------------------------------------------------------------------------------------

/// Visits every font dictionary the cross-reference table reaches, with where it is: every one
/// that states `/Type /Font`, and every one a font's position names ([`font_population`]).
///
/// Bounded by that table for the reason `super::file_structure::for_each_stream` gives: ISO 19005-2
/// Section 6.1.4 and ISO 19005-4 section 6.1.4 exempt an indirect object no cross-reference section
/// names, so this is the population the requirements bind. **A font written directly inside one of
/// those objects is in it**, the way a direct descendant inside a Type 0 font's
/// `/DescendantFonts` array or a font written into a `/Font` resource dictionary is: the object
/// the table names holds the dictionary, and the clauses bind fonts, not objects (`doc/adr/2413`).
/// [`FontSite::place_named`] says where a finding about either kind is reported.
fn for_each_font(exam: &Examination<'_>, mut visit: impl FnMut(FontSite, &Dictionary)) {
    let document = exam.document;
    let by_position = exam.fonts_by_position();
    for (id, object) in exam.objects() {
        if let Object::Dictionary(dict) = object
            && (is_a_font(document, dict) || by_position.contains(&id.number))
        {
            visit(
                FontSite {
                    object: *id,
                    own: true,
                },
                dict,
            );
        }
    }
    for (id, dict) in exam.direct_fonts() {
        visit(
            FontSite {
                object: *id,
                own: false,
            },
            dict,
        );
    }
}

/// The streams font descriptors file under `key`, each once: the ones a descriptor that is an
/// object of its own names, and the ones a descriptor written directly in its font names. ISO
/// 32000-2 §7.3.8.1 makes every stream indirect, so the program itself is always an object.
fn programs_filed_under(exam: &Examination<'_>, key: &str) -> BTreeSet<ObjectId> {
    let document = exam.document;
    let mut programs = BTreeSet::new();
    for (_, object) in exam.objects() {
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        programs.extend(
            dict.get(key)
                .and_then(|value| crate::named(document, value)),
        );
    }
    for_each_font(exam, |_, font| {
        let direct_descendant = descendant(document, font).filter(|(id, _)| id.is_none());
        for holder in std::iter::once(font).chain(direct_descendant.as_ref().map(|(_, dict)| dict))
        {
            if let Some(descriptor) = descriptor(document, holder) {
                programs.extend(
                    descriptor
                        .get(key)
                        .and_then(|value| crate::named(document, value)),
                );
            }
        }
    });
    programs
}

/// The objects `of` names for each font a content stream renders — for a Type 0 font, of its
/// descendant, which holds the descriptor and the widths — where the reader's log places a repair
/// of that font (ADR 3565).
fn rendered_font_objects(
    exam: &Examination<'_>,
    of: impl Fn(&Dictionary) -> Vec<ObjectId>,
) -> BTreeSet<ObjectId> {
    let document = exam.document;
    let mut objects = BTreeSet::new();
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        let holder = if subtype(document, &used.dict).as_deref() == Some("Type0") {
            descendant(document, &used.dict).map(|(_, dict)| dict)
        } else {
            Some(used.dict.clone())
        };
        if let Some(holder) = holder {
            objects.extend(of(&holder));
        }
    }
    objects
}

/// Loads every font the population holds, so that what reading each one needed is in the
/// reader's log ([`crate::repairs`], ADR 3565): `pdf_font` records a repair when it loads the font
/// that needs it, and a row that never loaded a font would leave the log without it.
///
/// A `CIDFont` is loaded through the Type 0 font above it, which is how a reader reaches one. A
/// Type 3 font has no program, and is read as the page interpreter reads it
/// (`pdf_model::type3`), whose `/Encoding` and `/Widths` readings log what they read past (ADR
/// 3793). A program the loader refuses is read again as the viewer reads it, through the
/// substitute, because that substitution is itself a repair.
pub(crate) fn load_every_font(exam: &Examination<'_>) {
    let document = exam.document;
    for_each_font(exam, |_, dict| {
        match subtype(document, dict).as_deref() {
            Some("CIDFontType0" | "CIDFontType2") => return,
            Some("Type3") => {
                // A font that does not read logs what it read before refusing; the refusal is the
                // interpreter's to report where a page shows it.
                let _ = pdf_model::type3::Type3Font::read(document, dict, "");
                return;
            }
            _ => {}
        }
        if let Err(refusal) = LoadedFont::load(document, dict, "") {
            let _ = LoadedFont::substitute_for_unreadable(document, dict, "", &refusal);
        }
    });
}

#[derive(Debug, Clone, Copy)]
struct FontSite {
    /// The object the cross-reference table names that holds the dictionary.
    object: ObjectId,
    /// Whether the dictionary is that object, rather than written directly inside it.
    own: bool,
}

impl FontSite {
    /// The font's own object, where it is one; a direct dictionary has none.
    const fn own_object(self) -> Option<ObjectId> {
        if self.own { Some(self.object) } else { None }
    }

    /// Where a finding about this font is reported, naming the entry it is about.
    ///
    /// **A font written inside another object is reported at no object**, with the object that
    /// holds it named in words. The converter reads a finding's object as the font to edit
    /// (`pdf-transform`'s `archive::sites`, `font_widths` and `descriptor_sets`), and the holder
    /// is a page, a resource dictionary's object or a Type 0 font — so naming it there would aim
    /// an edit at the wrong dictionary, where no object makes each of those refuse by name.
    fn place_named(self, entry: impl Into<String>) -> Where {
        let entry = entry.into();
        if self.own {
            Where::object(self.object).named(entry)
        } else {
            Where::file().named(format!("{entry}, in {}", self.held()))
        }
    }

    /// The words that say where a direct font is.
    fn held(self) -> String {
        format!(
            "a font written directly inside object {} {}",
            self.object.number, self.object.generation
        )
    }
}

/// Whether a dictionary states itself a font: ISO 32000-2 §9.6.2.1's Table 109 and §9.7.4.1's
/// Table 115 make `/Type /Font` required of every font and `CIDFont` dictionary.
///
/// Compared as bytes rather than through [`named`]: every font row asks this of every dictionary
/// in the population, and a string built per dictionary per row was an eighth of a report's
/// samples on a file of 65 563 objects (ADR 6013).
fn is_a_font(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Font")
}

/// The two halves of the font population the cross-reference table's own list does not give.
#[derive(Debug, Default)]
pub(crate) struct FontPopulation {
    /// Every font dictionary written directly inside an object the table names, with that
    /// object, in object order.
    pub(crate) direct: Vec<(ObjectId, Dictionary)>,
    /// The numbers of the objects a font's position names a font, stated `/Type` or not.
    pub(crate) by_position: BTreeSet<u32>,
}

/// The keys whose value holds font dictionaries by where they stand, whatever those state.
///
/// ISO 32000-2 §7.8.3's Table 34 states of a resource dictionary's `/Font` entry: "A dictionary
/// that maps resource names to font dictionaries". §9.7.6.1's Table 119 states of a Type 0
/// font's `/DescendantFonts`: "A one-element array specifying the `CIDFont` dictionary that is the
/// descendant of this Type 0 font". No other
/// dictionary of the standard's tables carries either key with that shape — a graphics state's
/// `/Font` is an array, which [`held_fonts`] does not read as a holder — so the position is a
/// statement of the file's that the dictionary there is a font (`doc/adr/2608`).
const FONT_HOLDING_KEYS: [&str; 2] = ["Font", "DescendantFonts"];

/// The population's two halves: fonts written directly inside another object, and the objects a
/// font's position names a font.
///
/// **A font is a font by its `/Type` or by where it stands.** Table 109, Table 110, Table 115 and
/// Table 119 each make `/Type /Font` required, which is why a dictionary that states it is
/// judged wherever it is; and a dictionary a `/Font` resource or a `/DescendantFonts` array
/// names is a font the file uses whether or not it says so, which is why its missing `/Type` is
/// a finding of its own ([`font_dictionary_states_type_font`]) rather than a way out of every
/// other font row.
///
/// The direct half starts at what each object holds: a dictionary's values, a stream's
/// dictionary's values, an array's items, and inward through every direct dictionary and array
/// they contain, a font's own included, since a direct font may hold a direct descendant. A
/// reference is not followed: what it names is an object of its own, which the table's walk
/// visits on its own turn; a holder that is one is read once, after the walk, from the set of
/// such references. Direct objects form a tree the parser has already bounded, and each holder
/// object is read once, so the walk is linear in what was parsed and needs no budget of its own.
pub(crate) fn font_population(exam: &Examination<'_>) -> FontPopulation {
    let document = exam.document;
    let mut population = FontPopulation::default();
    let mut indirect_holders: BTreeSet<(ObjectId, &'static str)> = BTreeSet::new();
    let mut pending: Vec<&Object> = Vec::new();
    for (id, object) in exam.objects() {
        let top = match object {
            Object::Dictionary(dict) => Some(dict),
            Object::Stream(stream) => Some(&stream.dict),
            _ => None,
        };
        if let Some(dict) = top {
            held_fonts(document, dict, *id, &mut population, &mut indirect_holders);
        }
        match object {
            Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value)),
            Object::Stream(stream) => pending.extend(stream.dict.iter().map(|(_, value)| value)),
            Object::Array(items) => pending.extend(items.iter()),
            _ => {}
        }
        // Reversed onto the stack, so that what is popped comes out in the order it is written.
        pending.reverse();
        while let Some(held) = pending.pop() {
            match held {
                Object::Dictionary(dict) => {
                    if is_a_font(document, dict) {
                        population.direct.push((*id, dict.clone()));
                    }
                    held_fonts(document, dict, *id, &mut population, &mut indirect_holders);
                    let at = pending.len();
                    pending.extend(dict.iter().map(|(_, value)| value));
                    pending[at..].reverse();
                }
                Object::Array(items) => {
                    let at = pending.len();
                    pending.extend(items.iter());
                    pending[at..].reverse();
                }
                _ => {}
            }
        }
    }
    for (holder, key) in indirect_holders {
        let fetched = document.get(holder);
        let elements: Vec<&Object> = match (key, &fetched) {
            ("Font", Object::Dictionary(map)) => map.iter().map(|(_, value)| value).collect(),
            ("DescendantFonts", Object::Array(items)) => items.iter().collect(),
            _ => continue,
        };
        for element in elements {
            positioned_font(document, element, holder, &mut population);
        }
    }
    // A holder read after the walk adds its direct fonts out of object order; a stable sort puts
    // them back without disturbing the order each object's fonts were written in.
    population.direct.sort_by_key(|(holder, _)| *holder);
    population
}

/// Records the fonts `dict`'s font-holding entries name, where the holder is written in `dict`;
/// a holder that is a reference is left in `indirect_holders` for [`font_population`] to read.
fn held_fonts(
    document: &Document,
    dict: &Dictionary,
    object: ObjectId,
    population: &mut FontPopulation,
    indirect_holders: &mut BTreeSet<(ObjectId, &'static str)>,
) {
    for key in FONT_HOLDING_KEYS {
        match (key, dict.get(key)) {
            (_, Some(value @ Object::Reference(_))) => {
                indirect_holders.extend(crate::named(document, value).map(|holder| (holder, key)));
            }
            ("Font", Some(Object::Dictionary(map))) => {
                for (_, element) in map.iter() {
                    positioned_font(document, element, object, population);
                }
            }
            ("DescendantFonts", Some(Object::Array(items))) => {
                for element in items.iter() {
                    positioned_font(document, element, object, population);
                }
            }
            _ => {}
        }
    }
}

/// One element a font-holding entry names, its holder written in or being `object`.
///
/// A direct dictionary that states `/Type /Font` is pushed by the walk itself when it reaches
/// it, so only one that does not is pushed here, and none is pushed twice.
fn positioned_font(
    document: &Document,
    element: &Object,
    object: ObjectId,
    population: &mut FontPopulation,
) {
    match element {
        Object::Reference(font) => {
            population
                .by_position
                .insert(document.place_of(*font).0.number);
        }
        Object::Dictionary(font) if !is_a_font(document, font) => {
            population.direct.push((object, font.clone()));
        }
        _ => {}
    }
}

/// Every font dictionary whose `/Type` is not the name `Font`.
///
/// ISO 32000-2 §9.6.2.1's Table 109 (inherited by TrueType fonts through §9.6.3), §9.6.4's
/// Table 110, §9.7.4.1's Table 115 and §9.7.6.1's Table 119 each make `/Type` required, and each
/// states that it "shall be Font"; ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2
/// make every font conform to those clauses. A dictionary that states `/Type /Font` cannot fail
/// this, so the population is the one [`font_population`] finds by position alone: the value of
/// a `/Font` resource or a `/DescendantFonts` element that does not say it is a font
/// (`doc/adr/2608`).
fn font_dictionary_states_type_font(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if is_a_font(document, font) {
            return;
        }
        let said = match named(document.get_key(font, "Type").as_name()) {
            Some(other) => format!(
                "a font dictionary states the Type {other} where the base standard requires Font"
            ),
            None => "a font dictionary states no Type entry, which the base standard's font \
                     dictionary tables require to be Font"
                .to_owned(),
        };
        findings.record(site.place_named("Type"), said);
    });
}

/// The `/Subtype` values the base standard's font dictionary tables state: Table 109's `Type1`
/// and `MMType1` (§9.6.2.1, §9.6.2.3), Table 110's `Type3`, §9.6.3's `TrueType`, Table 115's two
/// `CIDFont` kinds and Table 119's `Type0`.
const FONT_SUBTYPES: [&str; 7] = [
    "Type1",
    "MMType1",
    "Type3",
    "TrueType",
    "CIDFontType0",
    "CIDFontType2",
    "Type0",
];

/// Every font dictionary that states no `/Subtype`, or one no font dictionary table names.
///
/// ISO 32000-2 §9.6.2.1's Table 109, §9.6.4's Table 110, §9.7.4.1's Table 115 and §9.7.6.1's
/// Table 119 each make `/Subtype` required, and the value is what says which of them describes
/// the dictionary at all: which program it may embed, how its codes are read, which entries it
/// owes. ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold every font to those
/// clauses. The population is the one the other font rows read, by `/Type` or by position
/// (`doc/adr/2608`) save one that is a font by its `/Type` alone, so a dictionary standing in a
/// `/Font` resource dictionary that states nothing else is judged here: no other row can, because
/// each asks a question only its kind answers (ADR 3409).
fn font_dictionary_states_its_subtype(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let by_position = exam.fonts_by_position();
    for_each_font(exam, |site, font| {
        // A dictionary that is a font only by its `/Type` — a catalog or a page that states
        // `/Type /Font` — is the misnamed dictionary another row reports, not a font of no kind.
        if site.own && !by_position.contains(&site.object.number) {
            return;
        }
        let stated = document.get_key(font, "Subtype");
        let said = match (stated.as_name(), &stated) {
            (Some(name), _) => {
                let name = String::from_utf8_lossy(name.as_bytes());
                if FONT_SUBTYPES.contains(&name.as_ref()) {
                    return;
                }
                format!(
                    "a font dictionary states the Subtype {name}, which none of the base \
                     standard's font dictionary tables names"
                )
            }
            (None, Object::Null) => "a font dictionary states no Subtype entry, which each of \
                                     the base standard's font dictionary tables requires"
                .to_owned(),
            (None, other) => format!(
                "a font dictionary states Subtype as a {} where the base standard's font \
                 dictionary tables require a name",
                other.type_name()
            ),
        };
        findings.record(site.place_named("Subtype"), said);
    });
}

/// Every `CIDFontType0` whose CFF program, bare or under `/OpenType`, is name-keyed and which
/// states a `/CIDToGIDMap` stream.
///
/// ISO 32000-2 §9.7.4.2 selects such a font's glyph by the CID alone:
///
/// > The "CFF" font program has a Top DICT that does not use CIDFont operators: The CIDs shall
/// > be used directly as GID values, and the glyph procedure shall be retrieved using the
/// > CharStrings INDEX (refer to Adobe Technical Note #5177, The Type 2 Charstring Format ).
///
/// and Table 115 gives `/CIDToGIDMap` to a Type 2 `CIDFont`. This reader draws such a font
/// through the map all the same (`pdf_font`'s `composite::cid_to_glyph` argues why), so the
/// glyph the page shows is one the clause does not select, and the widths ISO 19005-2 section
/// 6.2.11.5 compares are read from two glyphs by two readings. ISO 19005-2 section 6.2.11.2 and
/// ISO 19005-4 section 6.2.10.2 hold the font to the base standard's font clauses, which is where
/// this is recorded (`issue7901`, ADR 3446).
fn cidfonttype0_glyphs_selected_by_cid(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut read = BTreeSet::new();
    for_each_font(exam, |site, font| {
        if subtype(document, font).as_deref() != Some("Type0") {
            return;
        }
        let Some((id, cidfont)) = descendant(document, font) else {
            return;
        };
        if subtype(document, &cidfont).as_deref() != Some("CIDFontType0")
            || id.is_some_and(|id| !read.insert(id))
        {
            return;
        }
        if !matches!(document.get_key(&cidfont, "CIDToGIDMap"), Object::Stream(_)) {
            return;
        }
        let Some((key, at)) =
            descriptor(document, &cidfont).and_then(|d| embedded_under(document, &d))
        else {
            return;
        };
        let Object::Stream(stream) = document.get(at) else {
            return;
        };
        let Some(data) = document
            .decoded_stream_data(&stream)
            .filter(|_| key == "FontFile3")
        else {
            return;
        };
        if pdf_font::cff::name_keyed_cff(&data).is_some() {
            findings.record(
                id.map_or_else(
                    || site.place_named("CIDToGIDMap"),
                    |id| Where::object(id).named("CIDToGIDMap"),
                ),
                "a CIDFontType0 whose CFF program does not use CIDFont operators states a \
                 CIDToGIDMap stream, where ISO 32000-2 section 9.7.4.2 uses the CIDs directly \
                 as glyph indices"
                    .to_owned(),
            );
        }
    });
}

/// Every `CIDFont` that states a `/CIDToGIDMap` and is not a Type 2 `CIDFont` carrying a program.
///
/// ISO 19005-2 section 6.2.11.2 holds every font to ISO 32000-1:2008's 9.6 and 9.7, and that
/// edition's Table 117 says the entry may appear only in a Type 2 `CIDFont` whose TrueType program
/// is embedded; its 9.7.4.2 repeats the prohibition for a Type 2 `CIDFont` referenced by name.
/// ISO 32000-2's Table 115 makes the entry required for an embedded Type 2 `CIDFont` and drops the
/// "only", and its §9.7.4.2 has a processor ignore the entry where the program is not embedded:
///
/// > If the TrueType font program is not embedded but is referenced by name, and the Type 2
/// > CIDFont dictionary contains a CIDToGIDMap entry, the CIDToGIDMap entry shall be ignored,
/// > since it is not meaningful to refer to glyph indices in an external font program.
///
/// So ISO 19005-4, whose base is ISO 32000-2, states no such rule and the row binds part 2 only
/// (ADR 5823). A `CIDFontType0` over a name-keyed CFF program that states a map stream is also
/// [`cidfonttype0_glyphs_selected_by_cid`]'s, which both parts state through the glyph selection.
fn cid_to_gid_map_only_on_embedded_type2(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        let Some(kind) = cid_to_gid_map_not_permitted(document, font) else {
            return;
        };
        findings.record(
            site.place_named("CIDToGIDMap"),
            format!(
                "{kind} states a CIDToGIDMap, which ISO 32000-1:2008's Table 117 permits only in \
                 a Type 2 CIDFont whose TrueType program is embedded"
            ),
        );
    });
}

/// The kind of `CIDFont` `font` is, where it states a `/CIDToGIDMap` ISO 32000-1:2008's Table 117
/// does not permit it: `None` for a Type 2 `CIDFont` whose program is embedded, for any other
/// dictionary, and for one stating no map.
fn cid_to_gid_map_not_permitted(document: &Document, font: &Dictionary) -> Option<&'static str> {
    let kind = match subtype(document, font).as_deref() {
        Some("CIDFontType0") => "a Type 0 CIDFont",
        Some("CIDFontType2") if !owes_a_cid_to_gid_map(document, font) => {
            "a Type 2 CIDFont whose TrueType program is not embedded"
        }
        _ => return None,
    };
    (!matches!(document.get_key(font, "CIDToGIDMap"), Object::Null)).then_some(kind)
}

/// Every embedded bare CFF program a DICT real operand of which states no digit.
///
/// ISO 32000-2 §9.9's Table 124 holds a `/FontFile3` of `/Subtype` `Type1C` or `CIDFontType0C` to
/// Adobe Technical Note #5176, whose section 4 encodes a real operand as a decimal number's digits
/// in nibbles; ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the program to
/// that note. A real whose nibbles reach an exponent or their end with no digit states no number
/// (`pdf_font::cff::digitless_reals`, ADR 3426). This is one corner of what
/// `fonts/font-programs-conform-to-their-own-specifications` asks, the one a reader that parses the
/// number as a decimal string refuses a whole program over: `bug1068432`'s Top DICT and
/// `bug1308536`'s Private DICT. A program `/OpenType` wraps is not read here; its `CFF ` table sits
/// under a table directory whose checksums a restatement would have to restate too.
fn compact_font_reals_state_a_number(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut read = BTreeSet::new();
    for_each_font(exam, |_, font| {
        let holder = if subtype(document, font).as_deref() == Some("Type0") {
            descendant(document, font).map(|(_, dict)| dict)
        } else {
            Some(font.clone())
        };
        let Some((key, at)) = holder
            .and_then(|holder| descriptor(document, &holder))
            .and_then(|descriptor| embedded_under(document, &descriptor))
        else {
            return;
        };
        if key != "FontFile3" || !read.insert(at) {
            return;
        }
        let Object::Stream(stream) = document.get(at) else {
            return;
        };
        let bare = document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .is_some_and(|name| matches!(name.as_bytes(), b"Type1C" | b"CIDFontType0C"));
        let Some(data) = document.decoded_stream_data(&stream).filter(|_| bare) else {
            return;
        };
        let Ok(found) = pdf_font::cff::digitless_reals(&data) else {
            return;
        };
        if let Some(first) = found.first() {
            findings.record(
                Where::object(at),
                format!(
                    "the embedded CFF program states {} real operand(s) with no digit, the first \
                     in its {:?} DICT at byte {}, which Adobe Technical Note #5176's encoding of a \
                     real number does not admit",
                    found.len(),
                    first.dict,
                    first.bytes.start
                ),
            );
        }
    });
}

/// Every embedded bare CFF program whose bytes depart from the layout Adobe Technical Note #5176
/// gives the format or whose Type 2 charstrings depart from Technical Note #5177, or that holds more
/// than one font.
///
/// ISO 32000-2 §9.9's Table 124 holds a `/FontFile3` of `/Subtype` `Type1C` or `CIDFontType0C` to
/// the note, and §9.9 requires an embedded CFF file to consist of exactly one font or `CIDFont`;
/// ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a conforming file to both.
/// [`pdf_font::cff::conformance::judge`] reads the whole layout and names each departure with the
/// section it breaks; which of the note's rules it holds a program to, and which it does not, is
/// its module comment and ADR 7173. Section 14 of #5176 hands the `CharStrings` INDEX's objects to
/// #5177, and [`pdf_font::cff::conformance::charstrings::judge`] runs every glyph to its end within
/// a budget (ADR 7317); a program past the budget, or whose charstrings the layout does not let
/// be found, is not refused here for its charstrings but named by
/// `fonts/font-programs-conform-to-their-own-specifications`' unjudged population. The population is every program a font descriptor files under
/// `/FontFile3` with one of the two names, drawn or not: the part's sentence is about every font
/// program in the file. A stream that does not decode, or decodes to nothing, is
/// `fonts/font-programs-embedded`'s, and a
/// program `/OpenType` wraps is an sfnt whose `CFF ` table this row does not reach. A real that
/// states no digit is `fonts/compact-font-reals-state-a-number`'s and is not repeated here. One
/// finding a program, at its stream, naming the first departure and how many there are, the
/// layout's before the charstrings'.
fn compact_font_programs_follow_their_format(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for at in programs_filed_under(exam, "FontFile3") {
        if !filed_as_bare_compact(document, at) {
            continue;
        }
        let Object::Stream(stream) = document.get(at) else {
            continue;
        };
        // A stream that decodes to nothing holds no program at all, which is
        // `fonts/font-programs-embedded`'s finding (ADR 3427) and not a layout to judge.
        let Some(data) = document
            .decoded_stream_data(&stream)
            .filter(|data| !data.is_empty())
        else {
            continue;
        };
        let judged = pdf_font::cff::conformance::judge(&data);
        if let Some(first) = judged.departures.first() {
            findings.record(
                Where::object(at),
                format!(
                    "the embedded CFF program departs from the layout Adobe Technical Note \
                     #5176 gives the format in {} place(s); the first: {first}",
                    judged.count()
                ),
            );
            continue;
        }
        let charstrings = pdf_font::cff::conformance::charstrings::judge(&data);
        if let Some(first) = charstrings.departures.first() {
            findings.record(
                Where::object(at),
                format!(
                    "the embedded CFF program's Type 2 charstrings depart from Adobe Technical \
                     Note #5177 in {} place(s); the first: {first}",
                    charstrings.count()
                ),
            );
        }
    }
}

/// Every embedded Type 1 program whose bytes depart from the structure Adobe Type 1 Font Format
/// gives the format, or whose charstrings depart from the commands its chapters 6 and 8 give.
///
/// ISO 32000-2 §9.9's Table 124 holds a `/FontFile` program to that specification (and/or Technical
/// Note #5015, whose additions are entries the judge does not hold either way); ISO 19005-2 section
/// 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a conforming file to it.
/// [`pdf_font::type1::conformance::judge`] reads the program's three portions and names each
/// departure with the section it breaks; which rules it holds a program to, and which it does
/// not, is its module comment and ADR 7237. The population is every program a font descriptor
/// files under `/FontFile`, drawn or not, whose bytes are a Type 1 program ([`type1_program`]); a
/// stream that does not decode, or decodes to nothing, is `fonts/font-programs-embedded`'s, and one
/// in another format under that key is `fonts/font-programs-filed-by-their-format`'s. That row also
/// reports a program framed in PFB segment headers, an encrypted portion in hexadecimal and
/// lengths that do not divide the portions, so this one reads the program unframed and divided
/// where its own structure divides it ([`type1_divided`]), and does not repeat them.
/// [`pdf_font::type1::conformance::charstrings::judge`] then runs every glyph to its end within a
/// budget (ADR 7373); a program past the budget, or whose charstrings the structure does not let
/// be found, is not refused here for its charstrings but named by `programs_not_judged`. One
/// finding a program, at its stream, naming the first departure and how many there are: the
/// structure's before the charstrings'.
fn type1_programs_follow_their_format(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for at in programs_filed_under(exam, "FontFile") {
        let Object::Stream(stream) = document.get(at) else {
            continue;
        };
        let Some(data) = document
            .decoded_stream_data(&stream)
            .filter(|data| !data.is_empty())
        else {
            continue;
        };
        if !type1_program(&data) {
            continue;
        }
        let (program, portions) = type1_divided(document, &stream, &data);
        let judged = pdf_font::type1::conformance::judge(&program, portions);
        if let Some(first) = judged.departures.first() {
            findings.record(
                Where::object(at),
                format!(
                    "the embedded Type 1 program departs from the structure Adobe Type 1 Font \
                     Format gives the format in {} place(s); the first: {first}",
                    judged.count()
                ),
            );
            continue;
        }
        let charstrings = pdf_font::type1::conformance::charstrings::judge(&program, portions);
        if let Some(first) = charstrings.departures.first() {
            findings.record(
                Where::object(at),
                format!(
                    "the embedded Type 1 program's charstrings depart from the commands Adobe \
                     Type 1 Font Format's chapters 6 and 8 give the format in {} place(s); the \
                     first: {first}",
                    charstrings.count()
                ),
            );
        }
    }
}

/// Every embedded TrueType or OpenType program whose bytes depart from the sfnt format as the
/// TrueType Reference Manual and the OpenType specification lay it out, or whose `CFF ` table
/// departs from Technical Notes #5176 and #5177.
///
/// ISO 32000-2 §9.9's Table 124 holds a `/FontFile2` program to the Manual and a `/FontFile3`
/// `OpenType` program to ISO/IEC 14496-22, for which the OpenType specification 1.9.1 stands
/// (`doc/questions/A2310`); ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a
/// conforming file to both. [`pdf_font::sfnt_conformance::judge`] reads the directory and the
/// tables its module comment lists and names each departure with the page that states the rule,
/// within a budget; where both texts differ, what either admits is admitted (ADR 7429). An
/// `OpenType` program's `CFF ` table is then judged as `fonts/compact-font-programs-follow-their-format`
/// judges a bare one (ADRs 7173 and 7317), since the table is a CFF program. The population is
/// every program a font descriptor files under `/FontFile2`, or under `/FontFile3` with the
/// `/Subtype` `OpenType`, drawn or not, whose bytes open with a scaler type either text names for
/// one font ([`sfnt_data`]); a collection, a program in another format and one that does not
/// decode are `fonts/font-programs-filed-by-their-format`'s and `fonts/font-programs-embedded`'s.
/// A program past the budget is not refused here for what was not read but named by
/// `programs_not_judged`. One finding a program, at its stream, naming the first departure and how
/// many there are: the sfnt's before the `CFF ` table's layout, the layout's before its charstrings'.
fn sfnt_programs_follow_their_format(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut read = BTreeSet::new();
    for key in ["FontFile2", "FontFile3"] {
        for at in programs_filed_under(exam, key) {
            if !read.insert(at) {
                continue;
            }
            let Some(data) = sfnt_data(document, key, at) else {
                continue;
            };
            if let Some(departure) = sfnt_departure(&data) {
                findings.record(Where::object(at), departure);
            }
        }
    }
}

/// The first departure of an sfnt program, its `CFF ` table's included, with how many there are.
fn sfnt_departure(data: &[u8]) -> Option<String> {
    use pdf_font::cff::conformance as compact;
    let judged = pdf_font::sfnt_conformance::judge(data);
    if let Some(first) = judged.departures.first() {
        return Some(format!(
            "the embedded sfnt program departs from the TrueType Reference Manual and the \
             OpenType specification in {} place(s); the first: {first}",
            judged.count()
        ));
    }
    let cff = data.get(judged.cff?)?;
    let layout = compact::judge(cff);
    if let Some(first) = layout.departures.first() {
        return Some(format!(
            "the embedded OpenType program's CFF table departs from the layout Adobe Technical \
             Note #5176 gives the format in {} place(s); the first: {first}",
            layout.count()
        ));
    }
    let charstrings = compact::charstrings::judge(cff);
    let first = charstrings.departures.first()?;
    Some(format!(
        "the embedded OpenType program's CFF table's Type 2 charstrings depart from Adobe \
         Technical Note #5177 in {} place(s); the first: {first}",
        charstrings.count()
    ))
}

/// The decoded bytes of the stream at `at`, filed under `key`, where Table 124 files it as an sfnt
/// program — `/FontFile2`, or `/FontFile3` stating `/Subtype /OpenType` — and they open with a
/// scaler type the TrueType Reference Manual or the OpenType specification names for one font:
/// `0x00010000`, `true`, `typ1` or `OTTO`.
fn sfnt_data(document: &Document, key: &str, at: ObjectId) -> Option<Vec<u8>> {
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    let filed = match key {
        "FontFile2" => true,
        "FontFile3" => document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"OpenType"),
        _ => false,
    };
    if !filed {
        return None;
    }
    let data = document.decoded_stream_data(&stream)?;
    let scaler = data.get(..4)?;
    matches!(scaler, [0, 1, 0, 0] | b"true" | b"typ1" | b"OTTO").then(|| data.to_vec())
}

/// A `/FontFile` Type 1 program as the Type 1 judges read it, unframed, and divided into Table 125's
/// portions.
///
/// `fonts/font-programs-filed-by-their-format` reports a program framed in PFB segment headers, an
/// encrypted portion in hexadecimal and lengths that do not divide the portions, so the program is
/// read unframed and divided where its own structure divides it, and those are not repeated.
fn type1_divided<'d>(
    document: &Document,
    stream: &Stream,
    data: &'d [u8],
) -> (Cow<'d, [u8]>, pdf_font::type1::conformance::Portions) {
    // §9.9's Table 125: a `/Length3` of 0 says the zeros and `cleartomark` were left out, for the
    // PDF processor to add.
    let fixed_included = document.get_key(&stream.dict, "Length3").as_integer() != Some(0);
    let stated = |name: &str| {
        document
            .get_key(&stream.dict, name)
            .as_integer()
            .and_then(|length| usize::try_from(length).ok())
    };
    crate::type1_sections::type1_portions(
        data,
        stated("Length1"),
        stated("Length2"),
        fixed_included,
    )
}

/// Whether a `/FontFile` program's bytes are a Type 1 program: one that opens with its `%!`
/// comment, or is framed in PFB segment headers around one (`crate::type1_sections`).
fn type1_program(data: &[u8]) -> bool {
    data.starts_with(b"%!") || crate::type1_sections(data).is_some()
}

/// Whether the stream at `at` decodes to a Type 1 program ([`type1_program`]).
fn filed_as_type1(document: &Document, at: ObjectId) -> bool {
    let Object::Stream(stream) = document.get(at) else {
        return false;
    };
    document
        .decoded_stream_data(&stream)
        .is_some_and(|data| type1_program(&data))
}

/// Whether the stream at `at` is a `/FontFile3` program filed as a bare CFF (`Type1C` or
/// `CIDFontType0C`, ISO 32000-2 §9.9's Table 125).
fn filed_as_bare_compact(document: &Document, at: ObjectId) -> bool {
    let Object::Stream(stream) = document.get(at) else {
        return false;
    };
    document
        .get_key(&stream.dict, "Subtype")
        .as_name()
        .is_some_and(|name| matches!(name.as_bytes(), b"Type1C" | b"CIDFontType0C"))
}

/// Every font dictionary whose `/BaseFont` is of a type other than a name.
///
/// ISO 32000-2 §9.6.2.1's Table 109, §9.7.4.1's Table 115 and §9.7.6.1's Table 119 each give
/// `/BaseFont` the type *name*, and §9.6.3 gives a TrueType font Table 109's entries; ISO 19005-2
/// section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold a font to those clauses. A string is not
/// a name however it is spelled: a name is §7.3.5's object, and a string's bytes may hold what no
/// name may, a NUL among them (`issue1350`'s UTF-16 text, ADR 3395). A Type 3 font is left out:
/// §9.6.4's Table 110 states no `/BaseFont` to give a type. An absent entry is the
/// required-entries gap the conformance row carries, not this row's.
fn base_font_is_a_name(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if subtype(document, font).as_deref() == Some("Type3") {
            return;
        }
        let stated = document.get_key(font, "BaseFont");
        if matches!(stated, Object::Name(_) | Object::Null) {
            return;
        }
        findings.record(
            site.place_named("BaseFont"),
            format!(
                "a font dictionary states BaseFont as a {} where the base standard's font \
                 dictionary tables give the entry the type name",
                stated.type_name()
            ),
        );
    });
}

/// The count Table 109 states, also inherited by TrueType fonts through §9.6.3.
///
/// Only a stated array and a readable byte-code range are judged. Missing entries and invalid
/// ranges remain part of the general dictionary-conformance gap; a Type 3 font has Table 110's
/// distinct width interpretation and is not judged here. No glyph needs to be rendered.
fn widths_array_covers_character_range(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if !matches!(
            subtype(document, font).as_deref(),
            Some("Type1" | "MMType1" | "TrueType")
        ) {
            return;
        }
        let (Some(first), Some(last), Object::Array(widths)) = (
            document.get_key(font, "FirstChar").as_integer(),
            document.get_key(font, "LastChar").as_integer(),
            document.get_key(font, "Widths"),
        ) else {
            return;
        };
        if !(0..=255).contains(&first) || !(first..=255).contains(&last) {
            return;
        }
        let Ok(wanted) = usize::try_from(last.saturating_sub(first).saturating_add(1)) else {
            return;
        };
        if widths.len() != wanted {
            findings.record(site.place_named("Widths"), format!(
                "the Widths array has {} entries for character codes {first} through {last}, which require {wanted}", widths.len()
            ));
        }
    });
}

/// Every simple font dictionary that leaves out an entry its base standard requires of it.
///
/// ISO 19005-2 section 6.2.11.2 holds a font to ISO 32000-1's font clauses, and ISO 19005-4
/// section 6.2.10.2 to ISO 32000-2's, and the two editions differ here. ISO 32000-1 Table 111
/// marks `/FirstChar`, `/LastChar`, `/Widths` and `/FontDescriptor` each required except for the
/// standard 14, and binds that exemption with the sentence ISO 32000-2 §9.6.2.1's Table 109 still
/// prints in its `/FontDescriptor` row:
///
/// > For the standard 14 fonts, the entries FirstChar, LastChar, Widths , and FontDescriptor shall
/// > either all be present or all be absent.
///
/// The same Table 109 states each of the four "Required; optional in PDF 1.0-1.7 for the standard
/// 14 fonts", and a part 4 file is a PDF 2.0 file, so there the exemption is gone. §9.6.2.3 and §9.6.3 give a multiple master and a TrueType font dictionary the same
/// entries; the standard 14 are Type 1 fonts, §9.6.2.2's fourteen names spelled exactly
/// ([`pdf_font::standard::is_standard_name`]), so only a `Type1` dictionary is exempt. A `null`
/// value is §7.3.9's absence. A Type 3 font is Table 112's (Table 110 in ISO 32000-2), with a
/// descriptor of its own condition, and is not judged here (`doc/adr/2686`).
///
/// **The population is the fonts a text-showing operator ran with, in any rendering mode** —
/// [`crate::survey::Survey::fonts`] — because both parts bind the fonts *used* in the file. An
/// interactive form's `/DR` routinely names `/Helvetica` and `/ZapfDingbats` with no entry but
/// `/BaseFont`, and no content draws with them; this tree's part 4 outputs carry such fonts and
/// veraPDF 1.30.3 passes them, and they are no font the file uses in the clause's sense.
///
/// **A descriptor stating no `/Flags` is reported here too.** ISO 32000-2 Table 120 requires the
/// entry of every descriptor, and the rows on a `TrueType` font's encoding ask it whether the font
/// is symbolic; without it none of them can judge the font, so this row says why (ADR 9590).
fn simple_font_states_its_widths(exam: &Examination<'_>, findings: &mut Findings) {
    const ENTRIES: [&str; 4] = ["FirstChar", "LastChar", "Widths", "FontDescriptor"];
    let document = exam.document;
    let mut judged = BTreeSet::new();
    for used in exam.survey().fonts() {
        let key = match used.id {
            Some(id) => (Some(id), 0, String::new()),
            None => (None, used.page, used.name.clone()),
        };
        if !judged.insert(key) {
            continue;
        }
        let font = &used.dict;
        let Some(kind) = subtype(document, font) else {
            continue;
        };
        if !matches!(kind.as_str(), "Type1" | "MMType1" | "TrueType") {
            continue;
        }
        let missing: Vec<&str> = ENTRIES
            .into_iter()
            .filter(|key| document.get_key(font, key).is_null())
            .collect();
        let place = || {
            used.id.map_or_else(
                || Where::page(used.page).named(used.name.clone()),
                |id| Where::object(id).named(used.name.clone()),
            )
        };
        if descriptor(document, font)
            .is_some_and(|stated| document.get_key(&stated, "Flags").as_integer().is_none())
        {
            findings.record(
                place(),
                format!(
                    "the font descriptor of a {kind} font states no integer Flags, which ISO \
                     32000-2 Table 120 requires and which says whether the font is symbolic"
                ),
            );
        }
        if missing.is_empty() {
            continue;
        }
        let name = named(document.get_key(font, "BaseFont").as_name());
        let standard = kind == "Type1"
            && name
                .as_deref()
                .is_some_and(pdf_font::standard::is_standard_name);
        let font_named = name.map_or_else(
            || format!("a {kind} font naming no BaseFont"),
            |name| format!("the {kind} font {name}"),
        );
        let said = match exam.target.part() {
            Part::Two if standard && missing.len() == ENTRIES.len() => continue,
            Part::Two if standard => format!(
                "{font_named} states {} but not {}, where ISO 32000-1 Table 111 lets one of the \
                 standard 14 leave out FirstChar, LastChar, Widths and FontDescriptor only all \
                 together",
                listed(ENTRIES.iter().filter(|key| !missing.contains(key)).copied()),
                listed(missing.iter().copied()),
            ),
            Part::Two => format!(
                "{font_named} states no {}, which ISO 32000-1 Table 111 requires of every font but \
                 the standard 14",
                listed(missing.iter().copied()),
            ),
            Part::Four => format!(
                "{font_named} states no {}, which ISO 32000-2 Table 109 requires of every font, \
                 the standard 14 included",
                listed(missing.iter().copied()),
            ),
        };
        findings.record(place(), said);
    }
}

/// Entry names joined as a sentence names them: `A`, `A and B`, `A, B and C`.
fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Every Type 0 font a content stream uses whose `/DescendantFonts` is not the one `CIDFont`
/// Table 119 asks for.
///
/// ISO 32000-2 §9.7.6.1's Table 119 makes `/DescendantFonts` required of a Type 0 font, as a
/// "one-element array specifying the `CIDFont` dictionary that is the descendant of this Type 0
/// font", and §9.7.4.1's Table 115 makes `/Subtype` `CIDFontType0` or `CIDFontType2` the entry
/// that says which kind of `CIDFont` a dictionary is. ISO 19005-2 section 6.2.11.2 and ISO 19005-4
/// section 6.2.10.2 make every font conform to those clauses, so a Type 0 font whose entry is
/// missing, is not an array, holds other than one element, or holds an element that is not such a
/// dictionary fails them. **Only that is judged**: the rest of the general sentence — a font
/// program against its own format — stays `fonts/font-programs-conform-to-their-own-specifications`'
/// gap. A `null` element, or a reference to an object the file does not define, is §7.3.10's null
/// and is no dictionary (`doc/adr/2433`).
///
/// **The population is the fonts a text-showing operator ran with, in any rendering mode** —
/// [`crate::survey::Survey::fonts`] — because both parts bind the fonts *used* in the file,
/// whatever the mode they are shown in, rather than every font dictionary it holds; a Type 0 font
/// only an interactive form's `/DR` names, and no content shows, is not judged here.
fn descendant_fonts_holds_one_cidfont(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if subtype(document, &used.dict).as_deref() != Some("Type0") {
            continue;
        }
        let fault = match document.get_key(&used.dict, "DescendantFonts") {
            Object::Null => "a Type 0 font states no DescendantFonts".to_owned(),
            Object::Array(items) => match &items[..] {
                [only] => match document.resolve(only) {
                    Object::Dictionary(dict) => match subtype(document, &dict).as_deref() {
                        Some("CIDFontType0" | "CIDFontType2") => continue,
                        Some(other) => format!(
                            "a Type 0 font's descendant states the Subtype {other}, which is not \
                             a CIDFont's"
                        ),
                        None => "a Type 0 font's descendant states no Subtype, so it is no \
                                 CIDFont dictionary"
                            .to_owned(),
                    },
                    other => format!(
                        "a Type 0 font's DescendantFonts array holds {}, not a CIDFont dictionary",
                        other.type_name()
                    ),
                },
                items => format!(
                    "a Type 0 font's DescendantFonts array holds {} elements, where it is a \
                     one-element array",
                    items.len()
                ),
            },
            other => format!(
                "a Type 0 font's DescendantFonts is {}, not an array",
                other.type_name()
            ),
        };
        let place = used.id.map_or_else(
            || Where::page(used.page).named(used.name.clone()),
            |id| Where::object(id).named(used.name.clone()),
        );
        findings.record(place, fault);
    }
}

/// A name as a string a report can print.
fn named(name: Option<&Name>) -> Option<String> {
    name.map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

// --------------------------------------------------------------------------------------------
// 6.2.11.3 / 6.2.10.3 — composite fonts.
// --------------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.2.11.3.1, ISO 19005-4 section 6.2.10.3.1, as the PDF/A working group's
/// agreed erratum corrects them.
///
/// The clause exempts the identity `CMaps` outright and otherwise asks the two `CIDSystemInfo`
/// dictionaries to describe one character collection, which is ISO 32000-2 §9.7.3's own
/// condition:
///
/// > In order for a CIDFont and a CMap to be compatible, their Registry and Ordering values
/// > shall be the same.
///
/// on top of which the PDF/A clause bounds the `CIDFont`'s supplement by the `CMap`'s. The printed
/// clause says *greater than or equal to*; the PDF/A Technical Working Group agreed that wording
/// was wrong and published the correction, *less than or equal to*, at
/// <https://pdf-issues.pdfa.org/19005-4-2020/clause06.html#H6.2.10.3.1> (pdf-association/pdf-issues
/// #77). A working-group-agreed erratum is the standard and the printed text is retired
/// (`CLAUDE.md` principle 5, ADR 3581), so this compares `CIDFontSupplement <= CMapSupplement`
/// (ADR 3582). The reason #77 gives is a `CMap`'s: supplements only add CIDs, so a `CMap` of a
/// later supplement than its font still means every CID the font's collection names, and a
/// producer states the least supplement that covers its font's glyphs.
///
/// **A predefined `CMap` is compared as well, by the collection its own program states.** Its
/// `CIDSystemInfo` is stated by the `CMap` program rather than by the file, and `data/cmaps` holds
/// Adobe's programs, every one of which states its `/Registry`, `/Ordering` and `/Supplement`
/// ([`pdf_font::predefined::collection`]) — a predefined `CMap` *is* its program. What #77 still
/// holds open is whether a validator should instead take a predefined `CMap`'s supplement from
/// the newest collection the base standard has a processor support; the program's own statement
/// is the lower of the two, so a font that meets it meets either reading. A name this binary
/// carries no program for is passed over here and refused by
/// `fonts/cmap-embedded-or-predefined`.
fn cid_system_info_agrees_with_the_cmap(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if subtype(document, font).as_deref() != Some("Type0") {
            return;
        }
        for (side, key) in collection_omissions(document, font) {
            let side = match side {
                CollectionSide::CMap => "embedded CMap",
                CollectionSide::CidFont => "CIDFont",
            };
            findings.record(
                site.place_named(key),
                format!(
                    "a composite font's {side} states no {key}, so its character collection is \
                     not the other's"
                ),
            );
        }
        for key in collection_disagreements(document, font) {
            findings.record(
                site.place_named(key),
                format!("the CMap and its CIDFont state different {key} strings"),
            );
        }
        let (Some((_, _, Some(stated))), Some((_, cid_font))) =
            (cmap_collection(document, font), descendant(document, font))
        else {
            return;
        };
        let Object::Dictionary(used) = document.get_key(&cid_font, "CIDSystemInfo") else {
            return;
        };
        let Some(used) = document.get_key(&used, "Supplement").as_integer() else {
            return;
        };
        // Where the two differ the direction decides the row, and the direction is erratum #77's,
        // which the PDF/A TWG has parked since; the verdict says so whichever way it went
        // (`doc/questions/A1043`, ADR 3605).
        if used != stated {
            findings.note(crate::errata::SUPPLEMENT_DIRECTION);
        }
        if used > stated {
            findings.record(
                site.place_named("Supplement"),
                format!(
                    "the CIDFont's supplement {used} is above the CMap's {stated}, where the \
                     agreed correction of the clause bounds it by the CMap's"
                ),
            );
        }
    });
}

/// ISO 19005-2 section 6.2.11.3.2, ISO 19005-4 section 6.2.10.3.2.
///
/// The base standard makes `/CIDToGIDMap` optional with a default of `Identity`; both parts of
/// ISO 19005 make it required for an embedded Type 2 `CIDFont`, so an absent entry is a failure
/// here even though it is legal in the base document.
///
/// `CIDToGIDMap` is the entry ISO 32000-2 §9.7.4.2 selects a Type 2 `CIDFont`'s glyphs through.
fn cid_to_gid_map_present(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if !owes_a_cid_to_gid_map(document, font) {
            return;
        }
        match cid_to_gid_map(document, font) {
            CidToGidMap::Stated => {}
            CidToGidMap::Absent => findings.record(
                site.place_named("CIDToGIDMap"),
                "an embedded Type 2 CIDFont states no CIDToGIDMap",
            ),
            CidToGidMap::Other(kind) => findings.record(
                site.place_named("CIDToGIDMap"),
                format!(
                    "an embedded Type 2 CIDFont's CIDToGIDMap is {kind}, which is neither a stream \
                     nor the name Identity"
                ),
            ),
        }
    });
}

/// The object each embedded Type 2 `CIDFont` is written in, for every one written directly inside
/// another object and stating no `/CIDToGIDMap`: one entry a font, in the order
/// `fonts/cid-to-gid-map-present` reports them.
///
/// The row reports such a font at no object (`doc/adr/2413`), so a converter answering it needs
/// the holder in another form, and the number of entries is the number of findings it has to
/// answer. The holder is wherever the font is written — the Type 0 font object whose
/// `/DescendantFonts` holds it, which ISO 32000-2 §9.7.6.1 allows (`doc/adr/2432`), or the object
/// a Type 0 font that is itself written directly is written in (`doc/adr/2722`). An entry that is
/// present and of the wrong type is not listed: the row reports it, and no write answers it.
#[must_use]
pub fn direct_cid_fonts_stating_no_cid_to_gid_map(
    document: &Document,
    target: crate::Target,
) -> Vec<ObjectId> {
    let exam = Examination::new(document, target);
    let mut out = Vec::new();
    for_each_font(&exam, |site, font| {
        if site.own_object().is_none()
            && owes_a_cid_to_gid_map(document, font)
            && document.get_key(font, "CIDToGIDMap").is_null()
        {
            out.push(site.object);
        }
    });
    out
}

/// The object each `CIDFont` is written in, for every one written directly inside another object
/// and stating a `/CIDToGIDMap` ISO 32000-1:2008's Table 117 does not permit it: one entry a font,
/// in the order `fonts/cid-to-gid-map-only-on-embedded-type2` reports them (ADR 9224).
///
/// The row reports such a font at no object (`doc/adr/2413`), so a converter removing the entry
/// needs the holder in another form — the Type 0 font object whose `/DescendantFonts` holds it,
/// which ISO 32000-2 §9.7.6.1 allows, or the object a Type 0 font itself written directly is
/// written in — and the number of entries is the number of findings it has to answer.
#[must_use]
pub fn direct_cid_fonts_stating_a_cid_to_gid_map_not_permitted(
    document: &Document,
    target: crate::Target,
) -> Vec<ObjectId> {
    let exam = Examination::new(document, target);
    let mut out = Vec::new();
    for_each_font(&exam, |site, font| {
        if site.own_object().is_none() && cid_to_gid_map_not_permitted(document, font).is_some() {
            out.push(site.object);
        }
    });
    out
}

/// The object each font dictionary is written in, for every font that is written directly inside
/// another object and does not state `/Type /Font`: one entry a font, in the order
/// `fonts/font-dictionary-states-type-font` reports them.
///
/// The row reports such a font at no object (`doc/adr/2413`), so a converter that writes the
/// entry needs the holder in another form, and the number of entries is the number of findings
/// it has to answer (`doc/adr/2608`).
#[must_use]
pub fn direct_fonts_stating_no_font_type(
    document: &Document,
    target: crate::Target,
) -> Vec<ObjectId> {
    let exam = Examination::new(document, target);
    let mut out = Vec::new();
    for_each_font(&exam, |site, font| {
        if site.own_object().is_none() && !is_a_font(document, font) {
            out.push(site.object);
        }
    });
    out
}

/// Every composite font whose `/Encoding` names a `CMap` the file neither embeds nor may name.
///
/// `cmap_embedded_or_predefined`'s population read as a list, font object and `CMap` name, so a
/// converter answering the requirement acts on exactly what it reported.
#[must_use]
pub fn fonts_naming_an_undefined_cmap(
    document: &Document,
    target: crate::Target,
) -> Vec<(ObjectId, String)> {
    let exam = Examination::new(document, target);
    let mut out = Vec::new();
    // A font written directly inside another object has no object a converter could edit as the
    // font, so it is left to the row, which reports it, and to the validation of the output.
    for_each_font(&exam, |site, font| {
        let Some(id) = site.own_object() else {
            return;
        };
        if subtype(document, font).as_deref() != Some("Type0") {
            return;
        }
        let Object::Name(name) = document.get_key(font, "Encoding") else {
            return;
        };
        if let Some(name) = named(Some(&name))
            && !cmap_is_predefined(&name)
        {
            out.push((id, name));
        }
    });
    out
}

/// Every `CIDFont` that is an object of its own, under a composite font of any shape, whose
/// registry and ordering are its `CMap`'s and whose supplement is above the `CMap`'s, with the
/// `CMap`'s supplement.
///
/// `cid_system_info_agrees_with_the_cmap`'s supplement finding read as a list, reaching the
/// `Type0` fonts a resource dictionary writes directly as well: the entry a converter restates is
/// in the descendant, so the descendant's object is what it edits (ADR 3582).
#[must_use]
pub fn cid_fonts_above_their_cmaps(
    document: &Document,
    target: crate::Target,
) -> BTreeMap<ObjectId, i64> {
    let exam = Examination::new(document, target);
    let mut out = BTreeMap::new();
    for_each_font(&exam, |_, font| {
        if subtype(document, font).as_deref() != Some("Type0") {
            return;
        }
        let Some((Some(registry), Some(ordering), Some(stated))) = cmap_collection(document, font)
        else {
            return;
        };
        let Some((Some(id), cid_font)) = descendant(document, font) else {
            return;
        };
        let Object::Dictionary(used) = document.get_key(&cid_font, "CIDSystemInfo") else {
            return;
        };
        let text = |key: &str| document.get_key(&used, key).as_string().map(<[u8]>::to_vec);
        if text("Registry") == Some(registry)
            && text("Ordering") == Some(ordering)
            && document
                .get_key(&used, "Supplement")
                .as_integer()
                .is_some_and(|used| used > stated)
        {
            out.insert(id, stated);
        }
    });
    out
}

/// ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3.
///
/// The predefined `CMap`s are ISO 32000-2 §9.7.5.2's.
fn cmap_embedded_or_predefined(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        // A stream is an embedded CMap and satisfies the rule; anything else is a font the base
        // standard already rejects, and saying so is not this requirement's job.
        if let Some(name) = undefined_cmap(document, font) {
            findings.record(
                site.place_named(name.clone()),
                format!(
                    "a composite font names the CMap {name}, which the base standard does not \
                     predefine and the file does not embed"
                ),
            );
        }
    });
}

/// The `CMap`s a file embeds: every stream the cross-reference table reaches that states
/// `/Type /CMap`, every stream a font names as its `/Encoding`, and every stream one of either
/// builds on.
///
/// The font's entry makes a stream its `CMap` whatever the stream says of itself, and ISO 32000-2
/// Table 118 requires the `/Type` it may have left out (ADR 9590). The table's streams are read as
/// well, because a chain of `/UseCMap` entries reaches a `CMap` no font mentions.
fn embedded_cmaps(exam: &Examination<'_>) -> BTreeMap<ObjectId, Arc<Stream>> {
    let document = exam.document;
    let mut wanted: Vec<ObjectId> = Vec::new();
    for (id, object) in exam.objects() {
        if let Object::Stream(stream) = object
            && named(document.get_key(&stream.dict, "Type").as_name()).as_deref() == Some("CMap")
        {
            wanted.push(*id);
        }
    }
    for_each_font(exam, |_, font| {
        if subtype(document, font).as_deref() == Some("Type0") {
            wanted.extend(
                font.get("Encoding")
                    .and_then(|value| crate::named(document, value)),
            );
        }
    });
    let mut cmaps = BTreeMap::new();
    while let Some(id) = wanted.pop() {
        if cmaps.contains_key(&id) {
            continue;
        }
        let Object::Stream(stream) = document.get(id) else {
            continue;
        };
        wanted.extend(
            stream
                .dict
                .get("UseCMap")
                .and_then(|value| crate::named(document, value)),
        );
        cmaps.insert(id, stream);
    }
    cmaps
}

/// ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3, second paragraph.
///
/// Read over every one of [`embedded_cmaps`], for the dictionary's `/UseCMap` and the program's
/// `usecmap` operator alike. A `/UseCMap` stream is the `CMap` its `/CMapName` identifies
/// ([`use_cmap`], ISO 32000-2 §9.7.5.4 a)), so a stream carrying a predefined `CMap` under its
/// name is one the clause lists.
///
/// The predefined `CMap`s are ISO 32000-2 §9.7.5.2's.
fn cmap_uses_only_predefined_cmaps(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for (id, stream) in embedded_cmaps(exam) {
        match use_cmap(document, &stream) {
            UseCMap::Permitted => {}
            UseCMap::Unpredefined(name) => findings.record(
                Where::object(id).named(name.clone()),
                format!("an embedded CMap builds on {name}, which is not predefined"),
            ),
            UseCMap::Embedded => findings.record(
                Where::object(id).named("UseCMap"),
                "an embedded CMap builds on another embedded CMap rather than a predefined one",
            ),
        }
    }
}

/// ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3 — the sentence about `/WMode`.
///
/// A `CMap` states its writing mode twice: once as `/WMode` in the stream dictionary and once
/// as a `/WMode … def` in the `CMap` program. ISO 32000-2 §9.7.5.3's Table 118 already requires
/// the two to agree —
///
/// > The value of this entry shall be the same as the value of WMode in the CMap file.
///
/// — and both parts of ISO 19005 restate it, which is why it is a row here: a PDF/A verdict has
/// to name the ISO 19005 clause a file failed, not the base standard's.
///
/// **A program that states no `/WMode` states 0**, because Table 118 gives the entry a default
/// of 0 and §9.7.5.1 makes 0 the horizontal mode every `CMap` has unless it says otherwise. So a
/// dictionary claiming 1 over a silent program is the mismatch this clause is about, not a
/// silence to be excused.
///
/// The population is [`embedded_cmaps`]: one a font reaches only through a `/UseCMap` chain is
/// embedded in the file just the same.
fn embedded_cmap_states_its_own_write_mode(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for (id, stream) in embedded_cmaps(exam) {
        // A stream this tree cannot decode is not a stream whose write mode disagrees.
        let Some((stated, programs)) = write_modes(document, &stream) else {
            continue;
        };
        if stated != programs {
            findings.record(
                Where::object(id).named("WMode"),
                format!(
                    "an embedded CMap's dictionary states WMode {stated} and its program states \
                     {programs}"
                ),
            );
        }
    }
}

/// Every embedded `CMap` a Type 0 font names as its `/Encoding` whose program maps with
/// `beginbfchar`.
///
/// ISO 19005-2 section 6.2.11.3.3 and ISO 19005-4 section 6.2.10.3.3 have such a `CMap` embedded
/// as ISO 32000 section 9.7.5 describes, and ISO 32000-2 §9.7.5.4 constrains what its program may
/// state:
///
/// > c) The beginbfchar and endbfchar shall not appear in a CMap that is used as the Encoding
/// > entry of a Type 0 font; however, they may appear in the definition of a ToUnicode CMap.
///
/// The program is read as tokens, so an operator inside a comment or a string is not one
/// (`bug920426`'s Encoding `CMap` maps every code with `beginbfchar`, ADR 3428).
fn encoding_cmap_maps_codes_to_cids(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut read = BTreeSet::new();
    for_each_font(exam, |_, font| {
        if subtype(document, font).as_deref() != Some("Type0") {
            return;
        }
        let Some(at) = font
            .get("Encoding")
            .and_then(|value| crate::named(document, value))
        else {
            return;
        };
        if !read.insert(at) {
            return;
        }
        let Object::Stream(stream) = document.get(at) else {
            return;
        };
        let Some(bytes) = document.decoded_stream_data(&stream) else {
            return;
        };
        let mut lexer = Lexer::new(&bytes);
        let mut sections = 0usize;
        while let Some(token) = lexer.next_token() {
            if matches!(token, Token::Keyword(b"beginbfchar")) {
                sections = sections.saturating_add(1);
            }
        }
        if sections > 0 {
            findings.record(
                Where::object(at),
                format!(
                    "a Type 0 font's embedded Encoding CMap maps its codes in {sections} \
                     beginbfchar section(s), which ISO 32000-2 section 9.7.5.4 c) reserves for a \
                     ToUnicode CMap"
                ),
            );
        }
    });
}

// --------------------------------------------------------------------------------------------
// 6.2.11.4 / 6.2.10.4 — embedding, and the content walk that decides who it binds.
// --------------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1 — the rule the whole standard is
/// for.
///
/// The population is [`crate::survey::Survey`]'s: a font a content stream shows in a rendering mode
/// other than 3. Both parts state the definition themselves — a font is used when a glyph of it
/// is referenced from a content stream — and both exempt mode 3 in a note, so a font dictionary
/// that is merely present in a resource dictionary is not what this rule is about and is not
/// reported.
///
/// A Type 3 font is passed over because it has no font program to embed: ISO 32000-2 §9.6.4
/// makes its glyphs content streams inside the font dictionary, which are in the file by
/// construction.
fn font_programs_embedded(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    // A program this reader repaired to draw is not the program the window drew (ADR 3569); the
    // row's population is the fonts a content stream renders, so the log is read at their
    // programs alone, and a repair in a font no page renders is section 5.1's.
    crate::repairs::record_logged_at(
        exam,
        crate::repairs::EMBEDDED,
        &rendered_font_objects(exam, |holder| {
            let Some(descriptor) = descriptor(document, holder) else {
                return Vec::new();
            };
            PROGRAM_KEYS
                .into_iter()
                .filter_map(|key| {
                    descriptor
                        .get(key)
                        .and_then(|value| crate::named(document, value))
                })
                .collect()
        }),
        findings,
    );
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        // A font stating no `/Subtype` is no Type 3 font, the one kind whose glyphs are in the
        // file by construction, so it owes a program like any other; what it is otherwise is
        // `fonts/font-dictionary-states-its-subtype`'s finding (ADR 3409).
        let subtype = subtype(document, &used.dict).unwrap_or_default();
        if subtype == "Type3" {
            continue;
        }
        let (holder_id, holder) = if subtype == "Type0" {
            match descendant(document, &used.dict) {
                Some((id, dict)) => (id.or(used.id), dict),
                None => continue,
            }
        } else {
            (used.id, used.dict.clone())
        };
        let place = holder_id.map_or_else(
            || Where::page(used.page).named(used.name.clone()),
            |id| Where::object(id).named(used.name.clone()),
        );
        match descriptor(document, &holder) {
            None => findings.record(
                place,
                format!(
                    "the font {} is rendered and has no font descriptor, so it embeds no font \
                     program — the fourteen standard fonts have no exemption from this",
                    used.name
                ),
            ),
            Some(descriptor) if !carries_a_program(document, &descriptor) => findings.record(
                place,
                format!(
                    "the font {} is rendered and its descriptor states no FontFile, FontFile2 \
                     or FontFile3",
                    used.name
                ),
            ),
            Some(descriptor) => {
                if let Some((key, damage)) = program_stopping_short(document, &descriptor) {
                    findings.record(
                        place,
                        format!(
                            "the font {} is rendered and its {key} stream's data does not decode whole \
                             ({damage:?}), so the file holds only part of its program",
                            used.name
                        ),
                    );
                } else if let Some(refused) = program_refused(document, &used.dict, &used.name) {
                    let sentence = match refused {
                        ProgramRefused::Unparsed { key, detail } => format!(
                            "the font {} is rendered and its {key} stream's data decodes whole and \
                             is not a program in the format it is filed under: this reader's parse \
                             of that format refuses it ({detail}), so the file holds no program for \
                             it",
                            used.name
                        ),
                        ProgramRefused::NotDecoded { key, detail } => format!(
                            "the font {} is rendered and its {key} stream's data was not decoded \
                             ({detail}), so nothing read shows the file holds its program",
                            used.name
                        ),
                    };
                    findings.record(place, sentence);
                }
            }
        }
    }
}

/// ISO 19005-2 section 5.1, ISO 19005-4 section 5.1, through ISO 32000-2 §9.10.3 and §9.6.5.1:
/// every font map this reader read past, from its log (ADR 3570). The population is the file's,
/// as section 5.1's is, so a font no page renders is named too.
///
/// **A nonsymbolic `TrueType` font naming the standard encoding is not this row's** (ADR 3753):
/// section 6.2.11.6 asks that font to name `MacRomanEncoding` or `WinAnsiEncoding`, which
/// [`non_symbolic_truetype_uses_a_standard_encoding`] reports and the converter's `TrueType`
/// rewrite answers by restating the name, where restating it as read would move the font onto
/// another of §9.6.5.4's routes. The reader places the repair where `pdf_font` places every
/// encoding repair — the `/Encoding` object, else the descriptor — so a repair placed where only
/// such fonts are is passed over here.
fn font_maps_read_as_written(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut truetype = BTreeSet::new();
    let mut other = BTreeSet::new();
    for_each_font(exam, |_, font| {
        if base_encoding_name(document, font).as_deref() != Some("StandardEncoding") {
            return;
        }
        let Some(at) = font
            .get("Encoding")
            .and_then(|value| crate::named(document, value))
            .or_else(|| {
                font.get("FontDescriptor")
                    .and_then(|value| crate::named(document, value))
            })
        else {
            return;
        };
        if subtype(document, font).as_deref() == Some("TrueType")
            && is_symbolic(document, font) == Some(false)
        {
            truetype.insert(at);
        } else {
            other.insert(at);
        }
    });
    let answered_elsewhere: BTreeSet<ObjectId> = truetype.difference(&other).copied().collect();
    exam.read_whole();
    for repair in crate::repairs::placed_at_the_value(document) {
        if repair.class.name == pdf_font::repair::ENCODING_NAME_STANDARD.name
            && matches!(repair.at, pdf_syntax::Site::Object(id) if answered_elsewhere.contains(&id))
        {
            continue;
        }
        crate::repairs::record_repair(&repair, crate::repairs::MAPS_READ, findings);
    }
}

/// §9.9's Table 120 keys a descriptor names its embedded program under.
const PROGRAM_KEYS: [&str; 3] = ["FontFile", "FontFile2", "FontFile3"];

/// The descriptor key of an embedded program this reader repaired to draw, and the class of each
/// repair the reader's log holds at its stream — the classes [`crate::repairs`] maps to
/// `fonts/font-programs-embedded`, read from the same log the row reads (ADR 3569).
///
/// The converter asks this of the same descriptor, so that the program it writes as read is the
/// one the row fails. The log holds what loading the font recorded, so a caller that has not
/// loaded the font is told nothing; the converter asks after the examination loaded every font.
#[must_use]
pub fn program_read_repaired(
    document: &Document,
    descriptor: &Dictionary,
) -> Option<(&'static str, Vec<&'static str>)> {
    let (key, at) = PROGRAM_KEYS.into_iter().find_map(|key| {
        Some((
            key,
            descriptor
                .get(key)
                .and_then(|value| crate::named(document, value))?,
        ))
    })?;
    let classes: Vec<&'static str> = crate::repairs::placed_at_the_value(document)
        .into_iter()
        .filter(|repair| {
            matches!(repair.at, pdf_syntax::Site::Object(id) | pdf_syntax::Site::Within(id, _) if id == at)
                && crate::repairs::breaches_row(repair.class.name, crate::repairs::EMBEDDED)
        })
        .map(|repair| repair.class.name)
        .collect();
    (!classes.is_empty()).then_some((key, classes))
}

/// The descriptor key and the damage of an embedded program whose decode stops short of the data
/// its filters describe, the one reading of a stream's bytes this row makes.
///
/// ISO 32000-2 §9.9 embeds a program as the data a stream holds — "a font program can be embedded
/// in a PDF file as data contained in a PDF stream object" — and a decode that ran out, or met
/// what its filter's grammar does not admit ([`pdf_syntax::filter::Damage::stops_short`]), has
/// handed over the front of a program and not the program: what the rest of it held, no byte of
/// the file states. So the program is not embedded, and the clause binds it as it binds a font
/// that names none (ADR 2619). So has a decode this reader's filter refuses from its first byte,
/// which hands over no program at all, and one whose check value disagrees, which hands over bytes
/// the stream's own checksum disowns: neither is a program the file holds (ADR 2636). A filter
/// this reader does not decode says nothing about whether the program is there, and is passed
/// over.
///
/// The converter asks the same question of the same bytes, so that the font it hands to a
/// substitute is the font this row fails (ADR 2636).
#[must_use]
pub fn program_stopping_short(
    document: &Document,
    descriptor: &Dictionary,
) -> Option<(&'static str, pdf_syntax::filter::Damage)> {
    let (key, at) = embedded_under(document, descriptor)?;
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    program_stream_stopping_short(document, &stream).map(|damage| (key, damage))
}

/// The damage of a program stream whose decode stops short of the data its filters describe, or
/// whose check value disowns it: the question [`program_stopping_short`] asks of the stream a
/// descriptor names, asked of the stream itself.
///
/// A program row that judges the bytes a stream holds asks it first, because the bytes such a
/// decode hands over are the front of a program and not the program (ADR 2619, ADR 2636): a
/// departure found in them is where the data stops, not a statement the producer made.
#[must_use]
pub fn program_stream_stopping_short(
    document: &Document,
    stream: &Stream,
) -> Option<pdf_syntax::filter::Damage> {
    let damage = match document.decoded_stream_data_reported(stream) {
        Ok(decoded) => decoded.damage?,
        Err(pdf_syntax::StreamRefusal::Filter {
            why: pdf_syntax::filter::FilterRefusal::Corrupt,
            ..
        }) => pdf_syntax::filter::Damage::Corrupt,
        Err(_) => return None,
    };
    (damage.stops_short() || matches!(damage, pdf_syntax::filter::Damage::CheckValue))
        .then_some(damage)
}

/// The descriptor key of a rendered font's embedded program that decodes whole and is not a
/// program in the format it is filed under, with the reason this reader's parse of that format
/// gives.
///
/// ISO 32000-2 §9.9's Table 124 files each program under the format its key and Table 125's
/// `/Subtype` state — a `/Type1C` stream holds "Type 1 compact fonts", a `CFF` program as Adobe
/// Technical Note #5176 describes one — and bytes that are not a program in that format are not
/// the font program §9.9 embeds, however whole their stream decodes: a program under a key or
/// name its bytes contradict, in ADR 2307's words, read here by the grammar the name selects
/// rather than by the signature alone. `178360`'s `ICLJGJ+Glypha` is
/// the witness: 1009 unfiltered bytes under `/Type1C` in which every zero byte of the program
/// reads `0x20`, so the header states minor version 0x20 and the Name INDEX after it a count of
/// 8193 names whose offsets alone overrun the program. The reading is [`LoadedFont::load`]'s
/// [`pdf_font::FontError::Malformed`], the variant whose subject is a program read and rejected,
/// so a font this crate refuses for its dictionary, or for a program it names none of, is not
/// this row's (ADR 2636).
///
/// **A stream that decodes to no bytes is the same finding**, though [`LoadedFont::load`] gives
/// no refusal for it: no format Table 124 names admits the empty string, so `pdf_font` reads such
/// a descriptor as one that provides no program and draws a substitute in its place, which is
/// §9.8.1's state of a font whose program "is unavailable" and not a program the file holds.
/// `bug866395`'s `/FontFile3` is the witness: ten bytes of a valid Flate stream of nothing (ADR
/// 3427).
///
/// **And so is a program stream whose data was not decoded at all**
/// ([`pdf_font::FontError::ProgramNotDecoded`]): no byte of it was read, so nothing shows the
/// file holds a program under the key, and the reason given is the decode's refusal (ADR 6366).
///
/// The converter asks the same question of the same font, so that the font it hands to a
/// substitute is the font this row fails.
#[must_use]
pub fn program_unparsed(
    document: &Document,
    font: &Dictionary,
    name: &str,
) -> Option<(&'static str, String)> {
    match program_refused(document, font, name)? {
        ProgramRefused::Unparsed { key, detail } | ProgramRefused::NotDecoded { key, detail } => {
            Some((key, detail))
        }
    }
}

/// Why [`program_unparsed`] answers, kept apart so that the row's sentence for each is true.
enum ProgramRefused {
    /// The data decodes whole, or to nothing, and is not a program in its format.
    Unparsed {
        /// The descriptor key.
        key: &'static str,
        /// The parse's reason.
        detail: String,
    },
    /// The data was not decoded.
    NotDecoded {
        /// The descriptor key.
        key: &'static str,
        /// The decode's refusal, as `pdf_font` words it.
        detail: String,
    },
}

/// [`program_unparsed`]'s reading, with which of its two answers it is.
fn program_refused(document: &Document, font: &Dictionary, name: &str) -> Option<ProgramRefused> {
    let holder = if subtype(document, font).as_deref() == Some("Type0") {
        descendant(document, font)?.1
    } else {
        font.clone()
    };
    let (key, at) = embedded_under(document, &descriptor(document, &holder)?)?;
    if let Object::Stream(stream) = document.get(at)
        && document
            .decoded_stream_data(&stream)
            .is_some_and(|data| data.is_empty())
    {
        return Some(ProgramRefused::Unparsed {
            key,
            detail: PROGRAM_OF_NO_BYTES.to_owned(),
        });
    }
    match LoadedFont::load(document, font, name) {
        Err(pdf_font::FontError::Malformed { detail, .. }) => {
            Some(ProgramRefused::Unparsed { key, detail })
        }
        Err(error @ pdf_font::FontError::ProgramNotDecoded { .. }) => {
            Some(ProgramRefused::NotDecoded {
                key,
                detail: error.to_string(),
            })
        }
        _ => None,
    }
}

/// [`program_unparsed`]'s reason for a program stream that decodes to nothing.
const PROGRAM_OF_NO_BYTES: &str = "the stream decodes to no bytes, and no format ISO 32000-2 \
     Table 124 names admits the empty string";

/// The three names ISO 32000-2 §9.9's Table 125 lets a `/FontFile3` stream state as `/Subtype`.
const FONT_FILE3_SUBTYPES: [&str; 3] = ["Type1C", "CIDFontType0C", "OpenType"];

/// The tables Table 124's `FontFile2` row, and its `OpenType` row's first bullet, require of a
/// `glyf` program.
const GLYF_PROGRAM: [[u8; 4]; 6] = [*b"glyf", *b"head", *b"hhea", *b"hmtx", *b"loca", *b"maxp"];

/// The tag a font collection's header opens with, where a single font's offset subtable has its
/// scaler type.
const TRUETYPE_COLLECTION: &[u8] = b"ttcf";

/// One way ISO 32000-2 §9.9's Table 124 embeds a font program: the descriptor key, and the
/// `/Subtype` the stream states where the key is `/FontFile3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table124Row {
    /// `FontFile`, `FontFile2` or `FontFile3`.
    pub key: &'static str,
    /// The name Table 125 makes a `/FontFile3` state; `None` under the other two keys.
    pub subtype: Option<&'static str>,
}

/// The rows of §9.9's Table 124 that admit `program` under a font dictionary whose `/Subtype` is
/// `dictionary`.
///
/// Empty where the bytes settle a format no row admits under that dictionary, a `ttcf` font
/// collection among them; `None` where they settle no format this reader names — a header it does
/// not know, a `CFF ` Top DICT it cannot read — of which it says nothing rather than guess. The
/// table pairs each key and name with the dictionaries that may carry it, and its `OpenType` row
/// decides on what the program contains:
///
/// > • A TrueType font dictionary or a CIDFontType2 CIDFont dictionary, if the embedded font
/// > program contains a "glyf" table.
///
/// A Type 1 program is the one whose clear-text portion opens with `%!` (Adobe's Type 1 Font
/// Format; §9.9 admits only the binary form of its encrypted portion, so no segment header comes
/// first). §9.7.4.2 puts both keyings of a bare CFF under a `CIDFontType0` dictionary; `MMType1` is
/// in the `FontFile` and `Type1C` rows and in no `OpenType` bullet.
///
/// **A collection is in no row** (ADR 2327). The `FontFile2` row's program "shall conform to the
/// TrueType Reference Manual", whose font file is one font opening with its own font directory —
/// an offset subtable whose scaler type names that font's outlines — and a `ttcf` header is no
/// scaler type the Manual names, nor does the Manual describe a collection; the `OpenType` row's
/// is one program whose tables its bullets name, and the OpenType specification makes a
/// collection the delivery of several font resources, each with a directory of its own.
///
/// The converter's writer asks the same rows for a face it embeds and takes the first; this is
/// also the reading of a program a file already holds (ADR 2307).
#[must_use]
pub fn table_124_rows(dictionary: &str, program: &[u8]) -> Option<Vec<Table124Row>> {
    use pdf_font::embedding::{Keying, cff_keying, sfnt_tables};
    use pdf_font::substitute::Format;
    const fn row(key: &'static str, subtype: Option<&'static str>) -> Table124Row {
        Table124Row { key, subtype }
    }
    let type1 = matches!(dictionary, "Type1" | "MMType1");
    if program.starts_with(TRUETYPE_COLLECTION) {
        return Some(Vec::new());
    }
    if program.starts_with(b"%!") {
        return Some(if type1 {
            vec![row("FontFile", None)]
        } else {
            Vec::new()
        });
    }
    let rows = match pdf_font::standard::program_format(program)? {
        Format::Sfnt => {
            let tables = sfnt_tables(program)?;
            if tables.carries(b"CFF ") {
                let keying = tables.cff?;
                let admitted = tables.carries(b"cmap")
                    && (dictionary == "CIDFontType0"
                        || (dictionary == "Type1" && keying == Keying::ByName));
                if admitted {
                    vec![row("FontFile3", Some("OpenType"))]
                } else {
                    Vec::new()
                }
            } else if tables.carries_all(&GLYF_PROGRAM)
                && matches!(dictionary, "TrueType" | "CIDFontType2")
            {
                vec![row("FontFile2", None), row("FontFile3", Some("OpenType"))]
            } else {
                Vec::new()
            }
        }
        Format::BareCff => match dictionary {
            "CIDFontType0" => vec![row("FontFile3", Some("CIDFontType0C"))],
            _ if type1 => match cff_keying(program, Format::BareCff)? {
                Keying::ByName => vec![row("FontFile3", Some("Type1C"))],
                Keying::ByCid => Vec::new(),
            },
            _ => Vec::new(),
        },
        // A format a later reader names is one this table has no row for yet, so it is unsettled
        // here rather than refused.
        _ => return None,
    };
    Some(rows)
}

/// The objects `fonts/font-programs-conform-to-their-own-specifications` would judge and does not:
/// every stream a font descriptor files under one of Table 124's three program keys, whether or
/// not any page draws with it, because the row's sentence is about every program in the file —
/// but a bare CFF program whose Type 2 charstrings were run whole, which
/// `fonts/compact-font-programs-follow-their-format` judged in full (ADR 7317).
///
/// An sfnt program is judged by `fonts/sfnt-programs-follow-their-format` in its directory and
/// the tables that row reads, never in its TrueType instructions or its other tables (ADR 7429),
/// so it stays here, the place saying what was judged and what was not.
///
/// One place a program, named by the key it is filed under. Read by [`crate::unjudged::unjudged`], which
/// says why a row that judges nothing still names what it did not judge (ADR 5637).
pub(crate) fn programs_not_judged(exam: &Examination<'_>, findings: &mut Findings) {
    for (_, object) in exam.objects() {
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        for key in ["FontFile", "FontFile2", "FontFile3"] {
            if let Some(at) = dict
                .get(key)
                .and_then(|value| crate::named(exam.document, value))
            {
                // A bare CFF's layout and its charstrings are judged by their own row (ADR 7173,
                // ADR 7317); only a program whose charstrings that row could not run whole is
                // left unjudged, and the place says why rather than naming the whole program.
                let what = if key == "FontFile3" && filed_as_bare_compact(exam.document, at) {
                    match compact_charstrings_unjudged(exam.document, at) {
                        Some(why) => why,
                        None => continue,
                    }
                } else if key == "FontFile" && filed_as_type1(exam.document, at) {
                    // A Type 1 program's structure and charstrings are judged by their own row
                    // (ADR 7237, ADR 7373); only a program whose charstrings that row could not
                    // run whole is left unjudged here.
                    match type1_charstrings_unjudged(exam.document, at) {
                        Some(why) => why,
                        None => continue,
                    }
                } else if let Some(data) = sfnt_data(exam.document, key, at) {
                    sfnt_unjudged(&data)
                } else {
                    "a font program, judged against no format specification of its own"
                };
                findings.record(Where::object(at).named(key), what);
            }
        }
    }
}

/// What of an sfnt program [`sfnt_programs_follow_their_format`] did not judge.
fn sfnt_unjudged(data: &[u8]) -> &'static str {
    use pdf_font::cff::conformance::{self as layout, charstrings};
    use pdf_font::sfnt_conformance::{Reach, judge};
    let judged = judge(data);
    if judged.reach == Reach::PastBudget {
        return "an sfnt program, whose tables ran past the judging budget before every one was \
                read (doc/adr/7429)";
    }
    let cff = judged.cff.and_then(|range| data.get(range));
    if cff.is_some_and(|cff| layout::judge(cff).past_budget) {
        return "an sfnt program, whose CFF table's structures overlap and pass the judging budget \
                before every one was read (doc/adr/9562)";
    }
    let cff_whole = cff.is_none_or(|cff| {
        matches!(
            charstrings::judge(cff).reach,
            charstrings::Reach::Whole { .. }
        )
    });
    if cff_whole {
        "an sfnt program, judged in its directory and its head, maxp, hhea, hmtx, loca, glyf, \
         cmap and CFF tables, and against no format specification in its TrueType instructions \
         and its other tables (doc/adr/7429)"
    } else {
        "an sfnt program, whose CFF table's Type 2 charstrings were not run whole, and which is \
         judged against no format specification in its TrueType instructions and its other \
         tables (doc/adr/7317, doc/adr/7429)"
    }
}

/// Why a Type 1 program's charstrings were not judged whole, or `None` where they were.
///
/// A stream that does not decode, or decodes to nothing, holds no program: that is
/// `fonts/font-programs-embedded`'s finding, not a charstring left unjudged.
fn type1_charstrings_unjudged(document: &Document, at: ObjectId) -> Option<&'static str> {
    use pdf_font::type1::conformance::charstrings::{Reach, judge};
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    let data = document
        .decoded_stream_data(&stream)
        .filter(|data| !data.is_empty())?;
    let (program, portions) = type1_divided(document, &stream, &data);
    match judge(&program, portions).reach {
        Reach::Whole { .. } => None,
        Reach::PastBudget { .. } => Some(
            "a Type 1 program, whose charstrings ran past the judging budget before every glyph \
             was run (doc/adr/7373)",
        ),
        Reach::NotLocated => Some(
            "a Type 1 program, whose charstrings its structure does not let be found, and so were \
             judged against no format specification",
        ),
    }
}

/// Why a bare CFF program's Type 2 charstrings were not judged whole, or `None` where they were.
///
/// A stream that does not decode, or decodes to nothing, holds no program: that is
/// `fonts/font-programs-embedded`'s finding, not a charstring left unjudged.
fn compact_charstrings_unjudged(document: &Document, at: ObjectId) -> Option<&'static str> {
    use pdf_font::cff::conformance::charstrings::{Reach, judge};
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    let data = document
        .decoded_stream_data(&stream)
        .filter(|data| !data.is_empty())?;
    if pdf_font::cff::conformance::judge(&data).past_budget
        || matches!(
            pdf_font::cff::digitless_reals(&data),
            Err(pdf_font::cff::CffError::PrivatesOverlap)
        )
    {
        return Some(
            "a CFF program, whose structures overlap and pass the judging budget before every one \
             was read (doc/adr/9562)",
        );
    }
    match judge(&data).reach {
        Reach::Whole { .. } => None,
        Reach::PastBudget { .. } => Some(
            "a CFF program, whose Type 2 charstrings ran past the judging budget before every \
             glyph was run (doc/adr/7317)",
        ),
        Reach::NotLocated => Some(
            "a CFF program, whose Type 2 charstrings its layout does not let be found, and so \
             were judged against no format specification",
        ),
        Reach::NotType2(_) => Some(
            "a CFF program whose CharstringType is not 2, whose charstrings were judged against \
             no format specification",
        ),
    }
}

/// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a font program is embedded *as
/// ISO 32000 section 9.9 defines it*, and ISO 32000-2 §9.9's Table 124 "summarises the ways in
/// which font programs shall be embedded in a PDF file, depending on the representation of the font
/// program" while §9.9's Table 125 makes a `/FontFile3` stream say what the program is:
///
/// > A name specifying the format of the embedded font program. The name shall be Type1C for Type
/// > 1 compact fonts, CIDFontType0C for Type 0 compact CIDFonts, or OpenType for OpenType fonts.
///
/// So a `/FontFile3` stating no name or one outside those three, and a program filed under a key or
/// name its bytes contradict, or in a pairing no row admits under the font's dictionary, is not
/// embedded as section 9.9 defines it. Whether a program conforms to its own format's specification
/// beyond what the table asks of it is section 6.2.11.2's, which this table does not judge (ADR 2307).
///
/// The population is [`font_programs_embedded`]'s, a font a content stream renders, and one finding
/// per program stream, at that stream: a converter refiling it edits it there.
fn font_programs_filed_by_their_format(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut judged = BTreeSet::new();
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        let Some(font_subtype) = subtype(document, &used.dict) else {
            continue;
        };
        let holder = if font_subtype == "Type0" {
            match descendant(document, &used.dict) {
                Some((_, dict)) => dict,
                None => continue,
            }
        } else {
            used.dict.clone()
        };
        let (Some(dictionary), Some(descriptor)) =
            (subtype(document, &holder), descriptor(document, &holder))
        else {
            continue;
        };
        let Some((key, at)) = embedded_under(document, &descriptor) else {
            continue;
        };
        let Object::Stream(stream) = document.get(at) else {
            continue;
        };
        if !judged.insert(at) {
            continue;
        }
        let place = Where::object(at).named(used.name.clone());
        let stated = if key == "FontFile3" {
            let name = document
                .get_key(&stream.dict, "Subtype")
                .as_name()
                .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned());
            let Some(name) = name.filter(|name| FONT_FILE3_SUBTYPES.contains(&name.as_str()))
            else {
                findings.record(
                    place,
                    format!(
                        "the font {}'s FontFile3 states no Subtype that names a format the base \
                         standard defines, which a FontFile3 stream is required to state",
                        used.name
                    ),
                );
                continue;
            };
            Some(name)
        } else {
            None
        };
        // A program that does not decode is section 6.1.7's to judge, and its format is unknown.
        let Some(program) = document.decoded_stream_data(&stream) else {
            continue;
        };
        // A Type 1 program framed in PFB segment headers names no format until it is read
        // unframed, and it is filed here only once it is (`crate::type1_sections`).
        let sections = (key == "FontFile")
            .then(|| crate::type1_sections(&program))
            .flatten();
        let sniffed = sections
            .as_ref()
            .filter(|sections| sections.framed)
            .map_or(&program[..], |sections| &sections.program[..]);
        let Some(rows) = table_124_rows(&dictionary, sniffed) else {
            continue;
        };
        let filed = |row: &Table124Row| row.key == key && row.subtype == stated.as_deref();
        let named = stated
            .as_deref()
            .map_or_else(String::new, |name| format!(" /{name}"));
        if !rows.iter().any(filed) {
            misfiled(
                place,
                &used.name,
                (key, &named),
                &dictionary,
                &rows,
                &program,
                findings,
            );
            continue;
        }
        // Filed where its format belongs, a Type 1 program is still the format Table 124 names
        // only unframed and divided where its three lengths say (`crate::type1_sections`,
        // `doc/adr/3375`).
        if let Some(sections) = sections {
            let place = Where::object(at).named(used.name.clone());
            type1_portions_stated(
                document,
                &stream.dict,
                &sections,
                &used.name,
                place,
                findings,
            );
        }
    }
}

/// What [`font_programs_filed_by_their_format`] says of a program filed where no row admits it.
fn misfiled(
    place: Where,
    font: &str,
    (key, named): (&str, &str),
    dictionary: &str,
    rows: &[Table124Row],
    program: &[u8],
    findings: &mut Findings,
) {
    match rows.first() {
        None if program.starts_with(TRUETYPE_COLLECTION) => findings.record(
            place,
            format!(
                "the font {font}'s program, under {key}{named}, is a font collection holding \
                 several fonts, which the base standard's table of embedded font programs \
                 admits under no key: a TrueType font program is one font, as the TrueType \
                 Reference Manual describes it"
            ),
        ),
        None => findings.record(
            place,
            format!(
                "the font {font}'s program, under {key}{named}, is in a format no row of the base \
                 standard's table of embedded font programs admits under a {dictionary} \
                 dictionary"
            ),
        ),
        Some(row) => findings.record(
            place,
            format!(
                "the font {}'s program is under {key}{named}, and its bytes are the format the \
                 base standard's table files under {}{} in a {dictionary} dictionary",
                font,
                row.key,
                row.subtype
                    .map_or_else(String::new, |name| format!(" /{name}")),
            ),
        ),
    }
}

/// A Type 1 program filed under `/FontFile`, held to the format Table 124 files there: unframed,
/// its encrypted portion binary, and its lengths dividing it where its portions meet
/// (`crate::type1_sections`, `doc/adr/3375`).
fn type1_portions_stated(
    document: &Document,
    dict: &Dictionary,
    sections: &crate::Type1Sections,
    font: &str,
    place: Where,
    findings: &mut Findings,
) {
    let stated = |name: &str| {
        document
            .get_key(dict, name)
            .as_integer()
            .and_then(|length| usize::try_from(length).ok())
    };
    let said = if sections.framed {
        format!(
            "the font {font}'s Type 1 program under FontFile is framed in PFB segment headers, \
             which are no part of the Type 1 font format the base standard's table files there"
        )
    } else if sections.hexadecimal {
        format!(
            "the font {font}'s Type 1 program under FontFile writes its encrypted portion in \
             ASCII hexadecimal, where the base standard supports only the binary form"
        )
    } else if !sections.stated_by(stated("Length1"), stated("Length2")) {
        let spelled =
            |name: &str| stated(name).map_or_else(|| "none".to_owned(), |n| n.to_string());
        format!(
            "the font {font}'s Type 1 program under FontFile states Length1 {} and Length2 {}, \
             where its clear-text portion is {} bytes and its encrypted portion {}",
            spelled("Length1"),
            spelled("Length2"),
            sections.clear,
            sections.encrypted
        )
    } else {
        return;
    };
    findings.record(place, said);
}

// --------------------------------------------------------------------------------------------
// 6.2.11.4.2 — subset embedding, which part 4 dropped and part 2 alone still states.
// --------------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.2.11.4.2, second requirement, and part 2 only: ISO 19005-4 section
/// 6.2.10.4.2 dropped both of this subclause's rules and states none.
///
/// The clause makes normative what §9.8.1's Table 122 describes: a `/CharSet` present in an
/// embedded Type 1 font's descriptor names every glyph **in the program**, not merely the glyphs
/// the file uses. So the comparison is against
/// [`LoadedFont::program_glyph_names`], which answers for the program's own charset, less
/// [`pdf_font::shown::OMITTED_FROM_CHARSET`].
///
/// # What is passed over, and why each would otherwise accuse a sound file
///
/// - **A font with no `/CharSet`.** The rule is conditional on the entry being present.
/// - **A substituted font, or one `pdf-font` refuses.** The names would be this machine's.
/// - **A font whose program is an sfnt.** It keys glyphs by index and has no charset to compare;
///   `/CharSet` is "meaningful only in Type 1 fonts" by Table 122's own words.
/// - **A `/CharSet` this crate read no name out of.** See [`pdf_font::shown::charset_names`]. **A string of
///   nothing but white space is not one of those**: it is written in the one form every reading
///   agrees on, it lists no name, and so it omits every glyph the program has (`issue2462`'s
///   `/CharSet ()`, `doc/adr/3374`).
///
/// # Both directions
///
/// A name the program has and the string omits is the fault the clause's sentence names. A name
/// the string has and the program does not define is the same row's second finding: the
/// subclause's second note makes ISO 32000-1:2008 9.8's statements normative, and Table 122
/// defines the entry as
///
/// > A string listing the character names defined in a font subset.
///
/// so a name no glyph of the subset carries makes the string something the entry is not, the
/// reading ADR 3265 gave Table 124's `/CIDSet` (ADR 5949).
fn charset_lists_every_glyph_in_the_program(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        let Some(disagreement) = pdf_font::shown::charset_disagreement(document, font) else {
            return;
        };
        if let Some(first) = disagreement.omitted.first() {
            findings.record(
                site.place_named("CharSet"),
                format!(
                    "the CharSet string omits {} of the font program's glyph names, including \
                     /{first}",
                    disagreement.omitted.len(),
                ),
            );
        }
        if let Some(first) = disagreement.undefined.first() {
            findings.record(
                site.place_named("CharSet"),
                format!(
                    "the CharSet string lists {} names the font program defines no glyph for, \
                     including /{first}",
                    disagreement.undefined.len(),
                ),
            );
        }
    });
}

/// ISO 19005-2 section 6.2.11.4.2, third requirement, and part 2 only.
///
/// The `CIDFont` counterpart of [`charset_lists_every_glyph_in_the_program`]: a `/CIDSet` present
/// in an embedded `CIDFont`'s descriptor marks every CID the program defines rather than only the
/// ones the file uses. §9.8.3.1's Table 124 gives the stream's shape, and it is read here as the
/// table states it:
///
/// > The stream's data shall be organised as a table of bits indexed by CID. The bits shall be
/// > stored in bytes with the high-order bit first.
///
/// # Which CIDs a map stream makes present
///
/// A `CIDFontType2`'s program has glyph indices rather than CIDs, and §9.7.4.2's `/CIDToGIDMap`
/// is what relates the two. [`LoadedFont::program_character_identifiers`] answers for the
/// identity map, which is that entry's default: every glyph index is the CID it equals.
///
/// Under a *stream*, a CID is present where the stream holds a glyph index for it and the program
/// holds a glyph at that index — glyph 0 included (`doc/adr/3255`). Table 115 gives every CID
/// whose two bytes the stream holds a glyph index, the two bytes at 2c and 2c + 1, and nothing in
/// it sets 0 apart; and the one absence §9.7.6.3 names for such a map is a CID the stream does not
/// reach:
///
/// > For an embedded TrueType font with a CIDtoGIDMap stream, if a (character) code does not have
/// > a corresponding GID in the CIDtoGIDMap stream, the glyph for CID 0 shall be substituted.
///
/// A glyph index at or past the program's last glyph names no description, so that CID is
/// absent too.
///
/// Passed over: a descendant with no `/CIDSet`, a substituted or unreadable font, a
/// `CIDFontType0` stating a map stream (Table 115 states the entry for Type 2 alone, and this
/// check does not guess what one means on a CFF program), and a `CIDFontType0` whose CFF is
/// name-keyed rather than CID-keyed — the last because its glyphs carry names and not CIDs, so
/// there is no set of the clause's kind to compare.
fn cidset_lists_every_cid_in_the_program(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        let Some(disagreement) = pdf_font::shown::cidset_disagreement(document, font) else {
            return;
        };
        if let Some(&first) = disagreement.unmarked.first() {
            findings.record(
                site.place_named("CIDSet"),
                format!(
                    "the CIDSet stream leaves {} of the font program's CIDs unmarked, including \
                     CID {first}",
                    disagreement.unmarked.len(),
                ),
            );
        }
        if let Some(&first) = disagreement.absent.first() {
            findings.record(
                site.place_named("CIDSet"),
                format!(
                    "the CIDSet stream marks {} CIDs the font program does not hold, including \
                     CID {first}",
                    disagreement.absent.len(),
                ),
            );
        }
    });
}

// --------------------------------------------------------------------------------------------
// The two rules about a *code*: 6.2.11.4.1 / 6.2.10.4.1's last requirement, and
// 6.2.11.8 / 6.2.10.9.
// --------------------------------------------------------------------------------------------

/// One selected font loaded from **its own embedded program**, or nothing.
///
/// Every condition below is here to keep a report honest rather than to be thorough, and each
/// one is a way this check could otherwise fail a conforming file:
///
/// - **A font with no embedded program is passed over.** `pdf-font` substitutes a system face for
///   one, and the glyphs a substitute happens to have are a fact about this machine. Whether the
///   program should have been embedded is [`font_programs_embedded`]'s question, asked once.
/// - **A substituted font is passed over** even when a program *is* embedded, because
///   substitution means the embedded one could not be read — and a program this tree cannot read
///   is not a program whose glyphs are missing.
/// - **A font `pdf-font` refuses outright is passed over**, for the same reason: the refusal is a
///   statement about this reader.
/// - **A Type 3 font is passed over**, because ISO 32000-2 §9.6.4 makes its glyphs content
///   streams in the font dictionary; it has no program for a glyph to be absent from.
fn font_with_its_own_program(document: &Document, used: &SelectedFont) -> Option<LoadedFont> {
    pdf_font::shown::with_its_own_program(document, &used.dict, &used.name)
}

/// Where a selected font's fault is reported, by object where it has one.
fn font_place(used: &SelectedFont) -> Where {
    used.id.map_or_else(
        || Where::page(used.page).named(used.name.clone()),
        Where::object,
    )
}

/// Why the embedding-permission row is unchecked, in two claims kept apart on purpose.
///
/// The row's reason used to run them together, and they are not the same kind of statement.
///
/// **The reading.** Neither section 6.2.11.4.1 nor section 6.2.10.4.1 names a font program's
/// embedding flags, or any other structure a file carries. Each states a condition on the *licence*
/// — the program has to be one that may lawfully be embedded for unlimited, universal rendering —
/// and each explains itself with a note about programs whose legality rests on a special agreement
/// with the copyright holder, and about the burden of verifying such an agreement. So the clause's
/// subject is a legal fact about a font, and a legal fact is not something a document asserts.
///
/// **The judgement**, which is this crate's and not the standard's: that an sfnt `OS/2` table's
/// embedding-rights field is evidence of what a vendor asserted rather than of what the
/// copyright holder permits. It is defensible and it is not derived, so it is named as a
/// judgement here rather than presented as a reading.
const EMBEDDING_PERMISSION_IS_A_LICENCE: &str = "the clause states a condition on a licence rather than on the file: a font program may be \
     used only if it may lawfully be embedded for unlimited, universal rendering, and each \
     part's note explains that in terms of a special agreement with the copyright holder. \
     Nothing in either part makes a font program's own embedding-rights field the test — and \
     the judgement that such a field is evidence of a vendor's assertion rather than of what the \
     copyright holder permits is this crate's rather than the standard's, so it is named as a \
     judgement";

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6 — the last sentence of each.
///
/// Both parts close their character-encoding subclause with the same requirement: for a TrueType
/// font that is to be rendered, a character code has to reach its glyph by the base standard's own
/// procedure, with no non-standard mapping the conforming processor chose. Part 2 cites ISO 32000-1
/// Section 9.6.6.4 and part 4 ISO 32000-2 9.6.5, whose 9.6.5.4 is that same subclause under the
/// later edition's numbering (the module comment's table).
///
/// # Why the base standard leaves a processor anything to choose
///
/// Because §9.6.5.4 says so outright, in its last sentence:
///
/// > If a character cannot be mapped in any of the ways described previously, a PDF processor
/// > may supply a mapping of its choosing.
///
/// So a code the subclause's own steps do not reach is not an error in the base standard — it is
/// a code whose glyph is whatever the reader decides. That is exactly the ambiguity ISO 19005
/// removes, and the reason this rule exists: two conforming processors may draw the same file
/// differently, which section 6.2.11's own preamble says the font subclauses are there to prevent.
///
/// # How the question is answered
///
/// [`pdf_font::LoadedFont::glyph_needed_a_reader_chosen_mapping`] reports it, because the fact
/// is knowable only while the code table is built and is gone from the table that comes out.
/// This row was `Unchecked` for exactly that reason until that accessor existed.
///
/// # Three narrowings, each of which under-reports on purpose
///
/// - **Only a font whose `/Subtype` is `TrueType`.** Both clauses say "TrueType fonts", and a
///   simple font that embeds an `OpenType` program under another subtype takes §9.6.5.4's route
///   without being one of the fonts the sentence names.
/// - **Only a font rendered from its own embedded program**, through
///   [`font_with_its_own_program`]: a substituted face's mapping is a fact about this machine,
///   and reporting it would name the file for something the file did not do.
/// - **Only the codes a content stream showed.** Read as a requirement about all 256 codes it
///   would fail every subset ever made, since a subset's unused codes reach nothing at all.
fn truetype_codes_reach_glyphs_by_the_standard_route(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if !used.rendered || subtype(document, &used.dict).as_deref() != Some("TrueType") {
            continue;
        }
        let Some(font) = font_with_its_own_program(document, used) else {
            continue;
        };
        // One finding per code: a page showing the same code a hundred times has one fault.
        let mut reported = BTreeSet::new();
        for text in used.shown.keys() {
            for code in font.decode(text) {
                if !font.glyph_needed_a_reader_chosen_mapping(code)
                    || !reported.insert(code.value())
                {
                    continue;
                }
                findings.record(
                    font_place(used).named(used.name.clone()),
                    format!(
                        "code {} in the TrueType font {} reaches a glyph only through a mapping \
                         ISO 32000 leaves to the processor, not through the encoding procedure \
                         the clause requires",
                        code.value(),
                        used.name
                    ),
                );
            }
        }
    }
}

/// ISO 19005-2 section 6.2.11.8, ISO 19005-4 section 6.2.10.9.
///
/// A code whose glyph selection lands on glyph 0 has referenced `.notdef`, which is what both
/// parts forbid from any text-showing operator. ISO 32000-2 states glyph 0's meaning twice —
/// §9.6.5.2 substitutes it where an encoding names a glyph the program does not have, and
/// §9.7.6.3 substitutes "the glyph for CID 0 (which shall be present)" where no glyph exists for
/// a CID — so the two routes agree on where a failed selection ends.
///
/// **In a composite font `.notdef` is also a character, CID 0**, and a code that selects it has
/// referenced `.notdef` whatever glyph index a `/CIDToGIDMap` sends CID 0 to. ISO 32000-2
/// §9.7.4.2:
///
/// > Every CIDFont shall contain a glyph description for CID 0, which is analogous to the
/// > .notdef character name in simple fonts (see 9.7.6.3, "Handling undefined characters").
///
/// So the CID read is [`pdf_font::LoadedFont::drawn_cid`], the one whose glyph is drawn once
/// §9.7.6.3's fallbacks are taken, and a code that ends on CID 0 by a fallback is a reference
/// as surely as one the `CMap` maps there (ADR 2582).
///
/// **Every rendering mode, including 3**, which is the clause's own wording and is why this reads
/// [`SelectedFont::shown`] rather than filtering it by [`SelectedFont::rendered`]. The corpus
/// carries a file that is a failure for exactly that reason.
///
/// A code that reaches *no* glyph is not reported here. That answer means `pdf-font`'s selection
/// route ended nowhere rather than at glyph 0 — a shortfall of this reader is possible there, and
/// a rule that named the file for it would be reporting our gap as the producer's fault. The one
/// exception is a code whose selected name is `.notdef`, a slot a Type 1 program's own array
/// leaves to its fill: the name is the program's statement, and section 6.2.11.7.2's exemption
/// reads the same one (ADR 6645).
///
/// **A Type 3 font is asked by name**, because it has no program and no glyph 0: §9.6.4's
/// `/CharProcs` keys its glyph descriptions by glyph name and the encoding's `/Differences`
/// selects them, so a code the encoding names `.notdef` references the glyph of that name
/// whatever its procedure draws (ADR 1942).
fn no_notdef_glyph_shown(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if subtype(document, &used.dict).as_deref() == Some("Type3") {
            type3_notdef_shown(document, used, findings);
            continue;
        }
        let Some(font) = font_with_its_own_program(document, used) else {
            continue;
        };
        // One finding per code rather than per occurrence: a page that shows the same code a
        // thousand times has one fault in it.
        let mut reported = BTreeSet::new();
        for text in used.shown.keys() {
            for code in font.decode(text) {
                let what = match pdf_font::shown::notdef_reference(&font, code) {
                    Some(NotdefReference::Cid0) => {
                        "which selects CID 0, the CIDFont's .notdef character"
                    }
                    Some(NotdefReference::Glyph0) => {
                        "which its embedded program maps to the .notdef glyph"
                    }
                    None => continue,
                };
                if !reported.insert(code.value()) {
                    continue;
                }
                findings.record(
                    font_place(used).named(used.name.clone()),
                    format!(
                        "a text-showing operator draws code {} in the font {}, {what}",
                        code.value(),
                        used.name
                    ),
                );
            }
        }
    }
}

/// [`no_notdef_glyph_shown`] for one Type 3 font: every shown code its encoding names `.notdef`.
///
/// A Type 3 font is a simple font, so each byte a string shows is one code (§9.6.4); the names are
/// [`type3_encoding`]'s, the same reading the width rule takes.
fn type3_notdef_shown(document: &Document, used: &SelectedFont, findings: &mut Findings) {
    let notdef: BTreeSet<i64> = type3_encoding(document, &used.dict)
        .into_iter()
        .filter(|(_, name)| name == ".notdef")
        .map(|(code, _)| code)
        .collect();
    if notdef.is_empty() {
        return;
    }
    let mut reported = BTreeSet::new();
    for text in used.shown.keys() {
        for &byte in text {
            let code = i64::from(byte);
            if !notdef.contains(&code) || !reported.insert(code) {
                continue;
            }
            findings.record(
                font_place(used).named(used.name.clone()),
                format!(
                    "a text-showing operator draws code {code} in the Type 3 font {}, whose \
                     encoding names the .notdef glyph for it",
                    used.name
                ),
            );
        }
    }
}

/// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1 — the requirement after embedding
/// itself.
///
/// Subsetting is permitted by both parts, and this is the sentence that bounds it: whatever the
/// file draws, the embedded program has to define. So the population is the codes a content
/// stream showed, and the test is whether the font's own selection route reaches a glyph for
/// each of them.
///
/// **A code reaching glyph 0 is the same failure**, because ISO 32000-2 §9.6.5.2 and §9.7.6.3
/// both put a *failed* selection there; the two rules therefore report the same file, under the
/// two clauses that each state a requirement it breaks.
///
/// **So is a code reaching an index at or past the program's last glyph** — a `/CIDToGIDMap`
/// naming a glyph a subset was cut without — because a glyph index is a position in the program,
/// and the program defines nothing there ([`program_glyph_count`]). A reader that draws nothing
/// for such an index has not been given a definition; it has been given none. Section 6.2.11.5's
/// widths are not asked of it: the program states no width for a glyph it does not hold, so the
/// failure is this clause's, whatever a validator also prints under that one.
///
/// **A glyph referenced only in rendering mode 3 is excused**, as the clause has it, so the codes
/// judged are those of the strings some showing painted ([`SelectedFont::painted`]); a font that
/// paints one string and lays another down invisibly answers for the first alone (ADR 9585).
///
/// **A font whose strings did not fit the survey's budget is judged on the ones that did.** A
/// prefix cannot show the clause met and can show it broken, and where it shows nothing the cut
/// the survey recorded says the file was not fully read (ADR 9583).
fn embedded_programs_define_every_glyph_shown(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        if subtype(document, &used.dict).as_deref() == Some("Type3") {
            type3_glyphs_shown_are_described(document, used, findings);
            continue;
        }
        let Some(font) = font_with_its_own_program(document, used) else {
            continue;
        };
        let glyphs = program_glyph_count(document, &used.dict);
        let mut reported = BTreeSet::new();
        for text in used.painted() {
            for code in font.decode(text) {
                let defined = pdf_font::shown::defines(&font, glyphs, code);
                if defined || !reported.insert(code.value()) {
                    continue;
                }
                findings.record(
                    font_place(used).named(used.name.clone()),
                    format!(
                        "the font {} is rendered with code {}, and its embedded program defines \
                         no glyph for it",
                        used.name,
                        code.value()
                    ),
                );
            }
        }
    }
}

/// [`embedded_programs_define_every_glyph_shown`] for one Type 3 font, whose glyph descriptions
/// are its `/CharProcs` streams rather than a program (ISO 19005-2 section 6.2.11.4.1, ISO
/// 19005-4 section 6.2.10.4.1).
///
/// ISO 32000-2 §9.6.4 states the two steps a code takes to its description, and a code fails at
/// either: step a) reads the name from the font's encoding ([`type3_encoding`]), so a code it
/// names no glyph for has none; and step b) looks the name up in `/CharProcs`, and paints no glyph for a name
/// that is not a key there. Either way the file renders a glyph
/// the font does not define, which is what the embedding clause forbids. A key whose value is not
/// a stream is the second case, because step b) asks for "a stream object containing a glyph
/// description" and §7.3.10 reads a reference to an object the file does not hold as `null`.
///
/// A font whose `/CharProcs` is not a dictionary is passed over: what it defines is unknown, and
/// the base standard's own fault is not this clause's. A code its encoding names `.notdef` is
/// asked like any other, since the description is looked up by name either way;
/// [`type3_notdef_shown`] reports it besides under its own clause.
fn type3_glyphs_shown_are_described(
    document: &Document,
    used: &SelectedFont,
    findings: &mut Findings,
) {
    let procedures = document.get_key(&used.dict, "CharProcs");
    let Some(procedures) = procedures.as_dict() else {
        return;
    };
    let names: BTreeMap<i64, String> = type3_encoding(document, &used.dict).into_iter().collect();
    let mut reported = BTreeSet::new();
    for text in used.painted() {
        // A Type 3 font is a simple font, so each byte a string shows is one code (§9.6.4).
        for &byte in text {
            let code = i64::from(byte);
            let fault = match names.get(&code) {
                None => "whose encoding names no glyph for it".to_owned(),
                Some(name) => match procedures.get(name.as_str()).map(|at| document.resolve(at)) {
                    Some(Object::Stream(_)) => continue,
                    _ => format!(
                        "whose encoding names the glyph /{name}, which its CharProcs does not \
                         describe"
                    ),
                },
            };
            if !reported.insert(code) {
                continue;
            }
            findings.record(
                font_place(used).named(used.name.clone()),
                format!(
                    "the Type 3 font {} is rendered with code {code}, {fault}",
                    used.name
                ),
            );
        }
    }
}

// --------------------------------------------------------------------------------------------
// 6.2.10.5 — font metrics, in the one shape that can be read without the font program.
// --------------------------------------------------------------------------------------------

/// How many tokens of a glyph procedure are read looking for its first operator.
///
/// ISO 32000-2 §9.6.4 requires `d0` or `d1` to be the procedure's *first* operator, so a
/// procedure that has not reached one within this many tokens has not got one where the clause
/// puts it. The bound is what keeps a hostile `/CharProcs` stream from being read to its end
/// once per glyph.
const GLYPH_PROCEDURE_TOKENS: usize = 64;

/// The length in text space of one unit along the glyph x axis of a Type 3 font, by its
/// `/FontMatrix`.
///
/// ISO 32000-2 §9.6.4 makes the matrix required and arbitrary for a Type 3 font — that is the
/// whole of what distinguishes it from the 1/1000 every other font type is fixed at — so the
/// tolerance has to be applied after it rather than before. Both widths compared are displacements
/// along the glyph x axis, which the matrix takes to the vector (`a`, `b`): a matrix that turns
/// the glyph a quarter has a zero first element and still gives every glyph its width. `None`
/// where the entry is absent or unreadable, because a rule stated in text-space units cannot be
/// applied to a font whose mapping into text space the file never gave.
fn font_matrix_scale(document: &Document, font: &Dictionary) -> Option<f64> {
    let matrix = document.get_key(font, "FontMatrix");
    let mut elements = matrix.as_array()?.iter();
    let mut next = || document.resolve(elements.next()?).as_number();
    Some(next()?.hypot(next()?))
}

/// What a Type 3 glyph procedure states as its glyph's width.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ProcedureWidth {
    /// The `w_x` operand, with which of `d0` and `d1` states it.
    Stated(&'static str, f64),
    /// The first operator is neither, or there is none, or it has no operand.
    Unstated,
    /// The procedure's first operator stands past what is read of it, or its operand is one no
    /// `i32` can hold.
    Unread,
}

/// The `w_x` operand of a glyph procedure's `d0` or `d1`, with which of the two it was.
///
/// ISO 32000-2 §9.6.4's Table 111 gives both operators the same first two operands — the glyph's
/// horizontal and vertical displacement in glyph space — so the width is the first number either
/// way, and `d1` differs only by the bounding box after it.
fn glyph_procedure_width(bytes: &[u8]) -> ProcedureWidth {
    let mut lexer = Lexer::new(bytes);
    let mut first: Option<f64> = None;
    let stated = |operator, first: Option<f64>| {
        first.map_or(ProcedureWidth::Unstated, |width| {
            ProcedureWidth::Stated(operator, width)
        })
    };
    for _ in 0..GLYPH_PROCEDURE_TOKENS {
        match lexer.next_token() {
            // An operand no `i32` can hold is not a width; the procedure is read no further
            // rather than having the *next* number taken for its first one.
            Some(Token::Integer(value)) if first.is_none() => match i32::try_from(value) {
                Ok(value) => first = Some(f64::from(value)),
                Err(_) => return ProcedureWidth::Unread,
            },
            Some(Token::Real(value)) => first = first.or(Some(value)),
            Some(Token::Keyword(b"d0")) => return stated("d0", first),
            Some(Token::Keyword(b"d1")) => return stated("d1", first),
            Some(Token::Keyword(_)) | None => return ProcedureWidth::Unstated,
            Some(_) => {}
        }
    }
    ProcedureWidth::Unread
}

/// ISO 19005-4 section 6.2.10.5, second paragraph; ISO 19005-2 section 5.1, through ISO 32000-1
/// 9.6.5's Table 113.
///
/// Part 4 states the rule in its own words. Part 2's section 6.2.11.5 does not reach a Type 3
/// font — its subject is an embedded font program, which §9.9 makes a `FontFile` stream and a
/// Type 3 font has none — but part 2's section 5.1 holds a conforming file to every requirement of
/// ISO 32000-1, and that edition's Table 113 requires each operator's horizontal displacement to
/// be consistent with the corresponding `/Widths` entry. Consistency is read with part 2's own
/// measure from section 6.2.11.5, a thousandth of a unit, the only one either part states
/// (ADR 5856).
///
/// A Type 3 font states each glyph's width twice: in the font dictionary's `/Widths` array, and
/// in the `d0` or `d1` operator its glyph procedure has to open with. The clause requires the two
/// to agree to within [`CONSISTENT`] of a text-space unit, which is why the `/FontMatrix` is
/// applied to the difference: both numbers are in the font's own glyph space, and only the matrix
/// says how large a unit of that is.
///
/// **The population is the fonts a content stream rendered**, which is the clause's own
/// condition, so a Type 3 font that is merely present in a resource dictionary is not reported.
///
/// **A procedure opening with neither `d0` nor `d1` is reported**: Table 110 requires one of the two
/// as its first operator, and without it the font program states no width for the dictionary's to
/// agree with (ADR 9590).
fn type3_glyph_procedures_state_their_width(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if !used.rendered || subtype(document, &used.dict).as_deref() != Some("Type3") {
            continue;
        }
        let (Some(scale), Some(first)) = (
            font_matrix_scale(document, &used.dict),
            document.get_key(&used.dict, "FirstChar").as_integer(),
        ) else {
            continue;
        };
        let widths = document.get_key(&used.dict, "Widths");
        let procedures = document.get_key(&used.dict, "CharProcs");
        let (Some(widths), Some(procedures)) = (widths.as_array(), procedures.as_dict()) else {
            continue;
        };
        for (code, name) in type3_encoding(document, &used.dict) {
            let Some(stated) = usize::try_from(code.saturating_sub(first))
                .ok()
                .and_then(|at| widths.get(at))
                .and_then(|width| document.resolve(width).as_number())
            else {
                continue;
            };
            let Some(procedure) = procedures.get(name.as_str()) else {
                continue;
            };
            let Object::Stream(procedure) = document.resolve(procedure) else {
                continue;
            };
            let Some(bytes) = document.decoded_stream_data(&procedure) else {
                continue;
            };
            let place = || {
                used.id.map_or_else(
                    || Where::page(used.page).named(name.clone()),
                    |id| Where::object(id).named(name.clone()),
                )
            };
            let (operator, drawn) = match glyph_procedure_width(&bytes) {
                ProcedureWidth::Stated(operator, drawn) => (operator, drawn),
                ProcedureWidth::Unread => continue,
                ProcedureWidth::Unstated => {
                    findings.record(
                        place(),
                        format!(
                            "the Type 3 glyph procedure /{name} at code {code} opens with neither \
                             d0 nor d1 and a width, which ISO 32000-2 Table 110 requires"
                        ),
                    );
                    continue;
                }
            };
            if ((stated - drawn) * scale).abs() > CONSISTENT {
                findings.record(
                    place(),
                    format!(
                        "the Type 3 glyph /{name} at code {code} is {stated} wide in the font's \
                         Widths array and {drawn} wide in its own {operator} operator"
                    ),
                );
            }
        }
    }
}

/// ISO 19005-2 section 6.2.11.5, first paragraph; ISO 19005-4 section 6.2.10.5, first paragraph.
///
/// A file states every glyph's advance twice — once in the font dictionary, where §9.6.2.1's
/// `/Widths` or §9.7.4.3's `/W` puts it, and once inside the embedded program — and both parts
/// require the two to agree to within [`CONSISTENT`]. ISO 32000-2 §9.6.2.1's Table 109 states
/// the same obligation on the producer:
///
/// > These widths shall be consistent with the actual widths given in the font program.
///
/// [`pdf_font::LoadedFont::advance`] is the first statement and
/// [`pdf_font::LoadedFont::program_advance`] the second; the second was added to `pdf-font` for
/// this rule, because asking `advance` twice would have compared the dictionary with itself and
/// passed every file.
///
/// # The population, and why one predicate serves two clauses that differ
///
/// The parts disagree about *which* glyphs, and part 4 is the weaker: section 6.2.11.5 says only
/// "embedded … and used for rendering" and puts no condition on the glyph, while section 6.2.10.5
/// narrows it to the glyphs referenced for rendering and exempts those referenced only in text
/// rendering mode 3. So a part 4 file is asked about the strings some showing painted
/// ([`SelectedFont::painted`]), and a part 2 file about every string shown in a font a content
/// stream rendered, whatever the mode it was shown in (ADR 9585). That is a subset of part 2's
/// population: the glyphs no page draws are not asked about, which is the direction of error
/// this module always takes.
///
/// # What is passed over, and why each one would otherwise accuse a sound file
///
/// [`font_with_its_own_program`] supplies half the answer: no program, a substituted face, a font
/// `pdf-font` refuses, or a Type 3 font (whose own rule is
/// [`type3_glyph_procedures_state_their_width`]). The other half is
/// [`pdf_font::LoadedFont::program_advance`]'s own contract — its `None` is never a finding here
/// — and two of its reasons matter to this rule in particular:
///
/// - **A code whose glyph selection falls back to `.notdef`.** Its advance is a statement about
///   a character the program does not have, not about this one — and a file that shows it is
///   already failing [`no_notdef_glyph_shown`], under the clause that is about it. A code whose
///   encoding selects `.notdef` *by name* is not passed over — in a Type 1 program the program's
///   own fill or a `/Differences` entry, in a bare CFF a `/Differences` entry: that is the glyph
///   referenced for rendering, the program states its width, and section 6.2.11.5 puts no
///   condition on which glyph (ADRs 6678 and 7109). A code a bare CFF's own encoding leaves
///   without a glyph is the first kind, not the second: Technical Note #5176 makes glyph 0
///   unencoded by definition (its section 11) and every glyph no encoding specifies unencoded
///   (its section 12), and Appendix B's `.notdef` rows are a predefined table's spelling of that,
///   so the program names no glyph for such a code (ADR 7038). `pdf-font` keeps which encoding
///   gave each name, so the two are told apart by origin rather than by spelling.
/// - **A code the program states no advance for.** That is a fact about this reader — a Type 1
///   charstring its evaluator refuses, a repaired CFF — and naming the file for it would report
///   our gap as the producer's fault.
///
/// # An `OpenType` program states each advance twice
///
/// One with PostScript outlines carries them in a `CFF ` table whose Type 2 charstrings each
/// state a width, beside the `hmtx` record [`pdf_font::LoadedFont::program_advance`] reads. The
/// clause asks the *program* to agree and names neither table, so a glyph is judged against both:
/// [`pdf_font::LoadedFont::program_charstring_advance`] is the second statement, read in the
/// table's own `FontMatrix` scale the way a bare CFF's is. A program whose `hmtx` agrees and
/// whose charstrings do not is named under the second sentence.
///
/// A Compact Font Format program's `FontMatrix` need not be the reciprocal of a whole number.
/// `pdf_font::cff::units_per_em` preserves that fractional scale (ADR 2180): `wp315.pdf`'s
/// `dcbx100120` states `0.00049`, so its 649-unit glyph is 0.31801 text-space units. The
/// dictionary's 317, which is 0.317 units, misses that by 0.00101, more than the thousandth, and
/// the file is named. A whole-number reciprocal would read the advance a fraction of a unit short
/// and pass it, which is why the scale is the program's own (ADRs 2163, 2180).
fn widths_agree_with_the_program(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    crate::repairs::record_logged_at(
        exam,
        crate::repairs::WIDTHS_AGREE,
        &rendered_font_objects(exam, |holder| {
            ["Widths", "W", "W2", "FontDescriptor"]
                .into_iter()
                .filter_map(|key| {
                    holder
                        .get(key)
                        .and_then(|value| crate::named(document, value))
                })
                .collect()
        }),
        findings,
    );
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        let Some(font) = font_with_its_own_program(document, used) else {
            continue;
        };
        let mut reported = BTreeSet::new();
        for (text, replacement) in &used.shown {
            if exam.target.part() == Part::Four && !replacement.painted {
                continue;
            }
            for code in font.decode(text) {
                if !reported.insert(code.value()) {
                    continue;
                }
                // An `OpenType` program with PostScript outlines states the advance a second
                // time, as its `CFF ` table's charstring width, and the clause names the program
                // rather than one of its tables; `width_disagreement` asks both.
                let Some(disagreement) = pdf_font::shown::width_disagreement(&font, code) else {
                    continue;
                };
                let program = if disagreement.charstring {
                    "embedded OpenType program's CFF table"
                } else {
                    "embedded program"
                };
                findings.record(
                    font_place(used).named(used.name.clone()),
                    format!(
                        "the font {} draws code {}, which its dictionary makes {} wide and \
                         its {program} {} wide",
                        used.name,
                        code.value(),
                        disagreement.stated,
                        disagreement.program
                    ),
                );
            }
        }
    }
}

/// ISO 19005-4 section 6.2.10.5, third paragraph — part 4's second addition, absent from part 2.
///
/// A composite font shown in writing mode 1 has its vertical metrics in §9.7.4.3's `/DW2` and
/// `/W2`, and an embedded `OpenType` program may state the same quantity in its `vmtx` table.
/// Where both exist the clause requires them to agree to within [`CONSISTENT`].
///
/// The condition is threefold and each part is the clause's own: the font is composite, it is
/// *rendered* in vertical writing mode — which ISO 32000-2 §9.7.5.1 makes the `CMap`'s `/WMode`,
/// so [`pdf_font::LoadedFont::is_vertical`] is the question — and the program states vertical
/// metrics at all. The third is where most fonts leave: a face never meant to be set vertically
/// carries no `vmtx`, and [`pdf_font::LoadedFont::program_vertical_advance`] answers `None`,
/// which is an absence of a statement rather than a disagreement with one.
///
/// # Only the displacement is compared, and the position vector deliberately is not
///
/// §9.7.4.3 gives a vertical glyph two quantities: the displacement `w1`, whose vertical
/// component `/DW2`'s second number and `/W2`'s first state, and the position vector `v`, which
/// `/DW2`'s first number and `/W2`'s remaining two state. `vmtx` states the first outright, as an
/// advance height. It does not state the second: a program's vertical origin is `VORG` where the
/// font has one and otherwise the top side bearing plus the glyph's own `yMax`, which is a
/// quantity derived from two tables rather than one the program asserts. Comparing a derivation
/// against the file's assertion would report a font for arithmetic this crate chose, so the
/// clause's "information about vertical metrics" is read here as the one the program states.
/// The cost is that a `/DW2` or `/W2` whose *position* disagrees is not reported.
fn vertical_metrics_agree_with_the_program(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for used in exam.survey().fonts() {
        if !used.rendered {
            continue;
        }
        let Some(font) = font_with_its_own_program(document, used) else {
            continue;
        };
        if !font.is_vertical() {
            continue;
        }
        let mut reported = BTreeSet::new();
        for text in used.painted() {
            for code in font.decode(text) {
                if !reported.insert(code.value()) {
                    continue;
                }
                let Some(program) = font.program_vertical_advance(code) else {
                    continue;
                };
                let (displacement, _) = font.vertical_metrics(code);
                let stated = displacement[1];
                if consistent(stated, program) {
                    continue;
                }
                findings.record(
                    font_place(used).named(used.name.clone()),
                    format!(
                        "the font {} draws code {} downwards, and its DW2 or W2 entry displaces \
                         the glyph by {} where its embedded program's vmtx states {}",
                        used.name,
                        code.value(),
                        stated,
                        program
                    ),
                );
            }
        }
    }
}

// --------------------------------------------------------------------------------------------
// 6.2.11.6 / 6.2.10.6 — character encodings.
// --------------------------------------------------------------------------------------------

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, second paragraph.
///
/// Applied to a TrueType font whose descriptor says it is non-symbolic. A font whose file
/// states no descriptor or no `/Flags` is passed over, because the rule's own subject is
/// undecided there.
///
/// The encodings are those ISO 32000-2 §9.6.5.4 reads a TrueType font's codes through.
fn non_symbolic_truetype_uses_a_standard_encoding(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        match non_symbolic_truetype_encoding(document, font) {
            None | Some(TrueTypeEncoding::Standard) => {}
            Some(TrueTypeEncoding::Other(other)) => findings.record(
                site.place_named(other.clone()),
                format!(
                    "a non-symbolic TrueType font's encoding is {other} rather than \
                     MacRomanEncoding or WinAnsiEncoding"
                ),
            ),
            Some(TrueTypeEncoding::Unstated) => findings.record(
                site.place_named("Encoding"),
                "a non-symbolic TrueType font names neither MacRomanEncoding nor \
                 WinAnsiEncoding",
            ),
        }
    });
}

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, fourth paragraph.
///
/// The encodings are those ISO 32000-2 §9.6.5.4 reads a TrueType font's codes through.
fn symbolic_truetype_states_no_encoding(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        if symbolic_truetype_states_encoding(document, font) {
            findings.record(
                site.place_named("Encoding"),
                "a symbolic TrueType font states an Encoding entry",
            );
        }
    });
}

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, third paragraph.
///
/// The clause permits a non-symbolic `TrueType` font to state a `/Differences` array only under
/// two conditions at once: every name in it is in the Adobe Glyph List, **and** the embedded
/// program carries the (3, 1) Microsoft Unicode `cmap` subtable. Failing either is failing the
/// rule, so the first condition alone decides a font that fails it.
///
/// **This is the first condition; the second is
/// [`non_symbolic_truetype_differences_need_the_unicode_cmap`]**, which is a row of its own
/// because the two bind different populations — a glyph name is readable from the font
/// dictionary, and the subtable is not.
///
/// # Which list of names
///
/// The rows of the Adobe Glyph List the part references by its date, 20 September 2002, which is
/// [`pdf_font::encoding::is_listed`]. The clause asks whether a name is *listed* there, and the
/// Adobe Glyph List Specification's algorithm ([`pdf_font::encoding::text_for`]) is not that
/// question: it derives a value for a `uniXXXX` name, a `_` ligature and a `.suffix` variant, none
/// of which is a row, so asking it passed `issue6961`'s `uni0042` fonts (`doc/adr/2540`).
///
/// The encodings are those ISO 32000-2 §9.6.5.4 reads a TrueType font's codes through.
fn non_symbolic_truetype_differences_are_listed_names(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        for name in unlisted_differences(document, font) {
            findings.record(
                site.place_named(name.clone()),
                format!(
                    "a non-symbolic TrueType font's Differences array names /{name}, which \
                     the Adobe Glyph List does not hold"
                ),
            );
        }
    });
}

// --------------------------------------------------------------------------------------------
// The `cmap` subtable rules of 6.2.11.6 / 6.2.10.6, where the two parts ask different things.
// --------------------------------------------------------------------------------------------

/// Which wording of the `cmap` paragraphs the target's part prints: ISO 19005-2's, which ISO
/// 14289-1 shares, or ISO 19005-4's, which ISO 14289-2 shares ([`CmapWording`], ADR 4887).
fn wording(exam: &Examination<'_>) -> CmapWording {
    match exam.target.part() {
        Part::Two => CmapWording::NonSymbolicEntries,
        Part::Four => CmapWording::NamedSubtables,
    }
}

/// The `cmap` subtables a rendered simple `TrueType` font's own program carries.
///
/// The population every rule below shares, and it is narrower than the clause's in one way that
/// is written down rather than hidden: it is the fonts a content stream *selected*, because
/// [`font_with_its_own_program`] is what loads a program without standing a substitute in for it
/// and it is handed a [`SelectedFont`]. A `TrueType` font dictionary that no page uses is
/// therefore not asked. Both parts' first and fourth paragraphs are about a font "used for
/// rendering" anyway; what this misses is the general sentence of ISO 19005-2 section 6.2.11.1 and
/// ISO 19005-4 section 6.2.10.1, which extends a requirement to fonts shown only in mode 3.
///
/// `None` — nothing to judge — for every font whose program this tree could not read as an sfnt,
/// which is the module's standing rule: a program this reader declines is not a program whose
/// subtables are missing.
fn rendered_truetype_subtables<'a>(
    exam: &'a Examination<'a>,
    symbolic: bool,
) -> impl Iterator<Item = (&'a SelectedFont, Vec<(u16, u16)>)> {
    let document = exam.document;
    exam.survey().fonts().filter_map(move |used| {
        if !used.rendered
            || subtype(document, &used.dict).as_deref() != Some("TrueType")
            || is_symbolic(document, &used.dict) != Some(symbolic)
        {
            return None;
        }
        let font = font_with_its_own_program(document, used)?;
        Some((used, font.program_cmap_subtables()?))
    })
}

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, first paragraph.
///
/// **The one place in this subclause where the two parts genuinely ask different questions**, so
/// this is one of the few predicates that reads [`Examination::target`]:
///
/// - **Part 4** names the two subtables it will accept, Microsoft Unicode (3, 1) or Macintosh
///   Roman (1, 0), and requires the program to carry at least one of them.
/// - **Part 2** asks instead for one or more *non-symbolic* `cmap` entries. §9.6.5.4 makes
///   exactly one of the subtables it names symbolic — Microsoft Symbol (3, 1)'s companion (3, 0),
///   which the same clause's first rule reaches only when the font descriptor's symbolic flag is
///   set — so a non-symbolic entry is read here as any entry that is not (3, 0). A program
///   carrying nothing but the symbolic subtable is what the paragraph excludes, and it is what
///   this reports.
///
/// The clause's closing condition — that the subtables be such that all necessary glyph lookups
/// can be carried out — is **not** checked, and that is deliberate rather than an omission.
/// Whether a lookup succeeds is [`embedded_programs_define_every_glyph_shown`]'s question, asked
/// per code under the clause that is about it; what this paragraph adds beyond that is the
/// requirement on the *inventory*, which is what a file has to satisfy before any lookup is
/// possible at all.
fn non_symbolic_truetype_program_maps_every_code(exam: &Examination<'_>, findings: &mut Findings) {
    for (used, subtables) in rendered_truetype_subtables(exam, false) {
        if cmap_admits(&subtables, false, wording(exam)) {
            continue;
        }
        findings.record(
            font_place(used).named(used.name.clone()),
            format!(
                "the non-symbolic TrueType font {} is rendered, and its embedded program's cmap \
                 carries {}",
                used.name,
                subtables_as_words(&subtables)
            ),
        );
    }
}

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, fourth paragraph, second half.
///
/// The first half — that a symbolic `TrueType` font state no `/Encoding` — is
/// [`symbolic_truetype_states_no_encoding`], which needs no font program and so binds every font
/// dictionary rather than only the rendered ones. This is the half that reads the program, and
/// here too the parts differ:
///
/// - **Part 4** names Microsoft Symbol (3, 0) or Macintosh Roman (1, 0) and requires one of them.
/// - **Part 2** accepts either of two shapes: a `cmap` carrying exactly one subtable, whatever it
///   is, or one carrying at least the Microsoft Symbol (3, 0) subtable. The first is the older
///   convention for a symbolic face — a font with one encoding has no ambiguity about which
///   subtable a code goes to — and it is stated in the clause rather than inferred.
///
/// The `cmap` subtables are those ISO 32000-2 §9.6.5.4 reads a TrueType font's codes through.
fn symbolic_truetype_program_has_a_usable_cmap(exam: &Examination<'_>, findings: &mut Findings) {
    for (used, subtables) in rendered_truetype_subtables(exam, true) {
        if cmap_admits(&subtables, true, wording(exam)) {
            continue;
        }
        findings.record(
            font_place(used).named(used.name.clone()),
            format!(
                "the symbolic TrueType font {} is rendered, and its embedded program's cmap \
                 carries {}",
                used.name,
                subtables_as_words(&subtables)
            ),
        );
    }
}

/// ISO 19005-2 section 6.2.11.6, ISO 19005-4 section 6.2.10.6, third paragraph, second condition.
///
/// The paragraph permits a `/Differences` array only where *both* conditions hold, and
/// [`non_symbolic_truetype_differences_are_listed_names`] is the first of them. This is the
/// second: the embedded program has to carry the Microsoft Unicode (3, 1) subtable, which both
/// parts name identically and neither qualifies.
///
/// It is a second predicate rather than a second loop inside the first because the two
/// conditions have different populations. A glyph name can be judged from the font dictionary
/// alone, so that one binds every dictionary the cross-reference table reaches; this one needs
/// the program, so it binds the rendered fonts [`rendered_truetype_subtables`] can load. Merging
/// them would have quietly narrowed the first to the second's population.
///
/// The encodings are those ISO 32000-2 §9.6.5.4 reads a TrueType font's codes through.
fn non_symbolic_truetype_differences_need_the_unicode_cmap(
    exam: &Examination<'_>,
    findings: &mut Findings,
) {
    let document = exam.document;
    for (used, subtables) in rendered_truetype_subtables(exam, false) {
        if !differences_without_unicode_cmap(document, &used.dict, &subtables) {
            continue;
        }
        findings.record(
            font_place(used).named(used.name.clone()),
            format!(
                "the non-symbolic TrueType font {} states a Differences array, and its embedded \
                 program's cmap carries {} rather than the Microsoft Unicode (3, 1) subtable",
                used.name,
                subtables_as_words(&subtables)
            ),
        );
    }
}

// --------------------------------------------------------------------------------------------
// 6.2.11.7 / 6.2.10.7 and 6.2.10.8 — Unicode, which is where the parts separate.
// --------------------------------------------------------------------------------------------

/// The orderings of the four Adobe character collections ISO 19005-2 section 6.2.11.7.2 exempts:
/// Adobe-GB1, Adobe-CNS1, Adobe-Japan1 and Adobe-Korea1.
///
/// The list is closed, and Adobe-KR, which ISO 19005-4 names, is not in it; the rows reading this
/// bind part 2 alone (ADR 9590).
static EXEMPT_ORDERINGS: &[&str] = &["GB1", "CNS1", "Japan1", "Korea1"];

/// Whether a Type 1, multiple-master or Type 3 font draws a glyph whose name is in neither list.
///
/// This is the second exemption of ISO 19005-2 section 6.2.11.7.2 being **ruled out**, and only
/// that: `false` means the exemption stands or could not be settled, and the two are deliberately
/// the same answer here. The exemption asks about "the glyphs referenced", so the population is the
/// codes the content streams showed ([`crate::survey::SelectedFont::shown`]) rather than the codes
/// the encoding could reach. The reading of the names is [`unlisted_glyph_name`], which ISO
/// 14289's check shares (ADR 4887). A code that selects `.notdef` is among them and rules the
/// exemption out: section 6.2.11.8 calls showing it a reference to that glyph, and its rule
/// ([`no_notdef_glyph_shown`]) reports the same code for its own requirement (ADR 6621).
fn references_an_unlisted_glyph_name(
    exam: &Examination<'_>,
    site: FontSite,
    font: &Dictionary,
) -> bool {
    let document = exam.document;
    // The survey names an indirect font by its object and a direct one by nothing, so a direct
    // font is matched by its dictionary, which is all that identifies it.
    let own = site.own_object();
    let Some(used) = exam
        .survey()
        .fonts()
        .find(|used| used.id == own && (own.is_some() || used.dict == *font))
    else {
        // A font no content stream selected references no glyph, so nothing rules the
        // exemption out. One whose strings overran the survey's budget is asked about those
        // kept, since one unlisted name among them already rules it out.
        return false;
    };
    unlisted_glyph_name(
        document,
        &used.dict,
        &used.name,
        used.shown.keys().map(Vec::as_slice),
    )
    .is_some()
}

/// ISO 19005-2 section 6.2.11.7.2, and part 2 only: ISO 19005-4 section 6.2.10.7 states the same
/// rule with `should`, which binds nobody.
///
/// # Which fonts this reports, and which it will not
///
/// The clause excuses four kinds of font, and all four are ruled out here rather than three:
/// [`references_an_unlisted_glyph_name`] settles the second — a Type 1 or Type 3 font all of
/// whose referenced glyph names are in the Adobe Glyph List or the Symbol set — for the fonts
/// whose names this tree can establish, and answers "exempt" for the rest. So what is reported
/// is still only the fonts that are *certainly* not exempt: a composite font over a character
/// collection the clause does not name, a symbolic TrueType font with no predefined encoding,
/// and a Type 1 or Type 3 font that draws a glyph neither list holds.
///
/// A `CIDFont` is skipped outright: ISO 32000-2 §9.10.3 puts `/ToUnicode` on the Type 0 font
/// dictionary, and a descendant is not a font a content stream can select.
fn to_unicode_present(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        let Some(subtype) = subtype(document, font) else {
            return;
        };
        match to_unicode_owed(document, font, EXEMPT_ORDERINGS) {
            ToUnicodeOwed::No => return,
            ToUnicodeOwed::Owed => {}
            // The clause names Type 1 and Type 3; a multiple-master font is a Type 1 font with
            // interpolated designs (ISO 32000-2 §9.6.3) and its glyph names are Type 1 names, so
            // it takes the same route.
            ToUnicodeOwed::ByReferencedGlyphNames => {
                if !references_an_unlisted_glyph_name(exam, site, font) {
                    return;
                }
            }
        }
        findings.record(
            site.place_named("ToUnicode"),
            format!("a {subtype} font outside the clause's exemptions states no ToUnicode CMap"),
        );
    });
}

/// How the codes a font showed are read off its strings, for the two rules that ask about a
/// *code* through the font's `/ToUnicode` (ADRs 5855 and 5858).
///
/// **A Type 3 font needs no program to say what its codes are**, and that is why this is not
/// [`LoadedFont`] alone: `LoadedFont::load` refuses a Type 3 font, whose glyphs are content
/// streams rather than a program, and a rule that asked it would pass over every Type 3 font in
/// silence. ISO 32000-2 §9.4.3 settles the codes without it:
///
/// > With a simple font, each byte of the string shall be treated as a separate character code.
///
/// and a Type 3 font is a simple font (§9.6.1). Every other font's codes are its own `CMap`'s
/// answer (§9.7.6.2), which is what [`LoadedFont::decode`] reads.
enum ShownCodes {
    /// A Type 3 font: one code per byte.
    OneBytePerCode,
    /// Any other font this tree can load, boxed because a loaded font is large beside a unit
    /// variant and the reader lives only as long as one font's strings.
    Font(Box<LoadedFont>),
}

impl ShownCodes {
    /// The reader for `used`, or `None` for a font `pdf-font` cannot load, whose codes cannot be
    /// read off the strings without it.
    fn of(document: &Document, used: &SelectedFont) -> Option<Self> {
        if subtype(document, &used.dict).as_deref() == Some("Type3") {
            return Some(Self::OneBytePerCode);
        }
        LoadedFont::load(document, &used.dict, &used.name)
            .ok()
            .map(|font| Self::Font(Box::new(font)))
    }

    /// The codes `text` shows, in order.
    fn codes(&self, text: &[u8]) -> Vec<SourceCode> {
        match self {
            Self::OneBytePerCode => text
                .iter()
                .map(|byte| SourceCode {
                    value: u32::from(*byte),
                    length: Some(1),
                })
                .collect(),
            Self::Font(font) => font
                .decode(text)
                .into_iter()
                .map(SourceCode::from)
                .collect(),
        }
    }
}

/// What a font's `/ToUnicode` stream maps its codes to, the map it is based on included; `None`
/// where the font states no such stream or its data does not decode.
///
/// `pdf_font::to_unicode` reads it, as it does for the page, because a map read without the one its
/// `/UseCMap` names (ISO 32000-2 §9.10.3) is not the map the file states: Table 118 has it hold
/// only what differs. [`load_every_font`] has read each of them for the log already.
fn stated_map(document: &Document, font: &Dictionary) -> Option<ToUnicode> {
    let Object::Stream(stream) = document.get_key(font, "ToUnicode") else {
        return None;
    };
    document.decoded_stream_data(&stream)?;
    Some(pdf_font::to_unicode(document, font))
}

/// ISO 19005-2 section 6.2.11.7.2, the half [`to_unicode_present`] does not ask: what the map
/// says.
///
/// The clause asks for a `ToUnicode` entry that maps the codes of at least every referenced glyph,
/// so a map that is present and silent about a code the page shows meets the letter of
/// the presence half and not the clause. The population is the codes the survey saw shown
/// ([`crate::survey::SelectedFont::shown`]), in every rendering mode, as the clause says whatever
/// the mode; a code the map states anything about, through a
/// `usecmap` base included, is mapped ([`ToUnicode::states`]).
///
/// **A code mapped to a placeholder by a published base alone is reported here.** The file names that
/// base and holds none of its values, so [`to_unicode_values_are_usable`] has nothing to say of it;
/// what a shown code reads as is the referenced glyph's value all the same (ADR 10099).
///
/// **A map this reader stopped reading at a bound of its own fails no font.** What it maps past the
/// bound is not known here, and "maps it to no value" would give this reader's limit out as the
/// file's silence. The cut stands in the report, which says there that the file was not read whole
/// (ADR 10100). A chain past the depth followed is such a bound. A base whose data does not decode
/// and one named that this program does not carry are the file's to answer for, and the finding says
/// which it was.
///
/// # The exemptions are the presence row's, asked of the dictionary without its map
///
/// [`to_unicode_owed`] answers "no" for any font that states a map, which is the presence
/// question; the exemptions themselves are about the font's encoding, its subtype and its
/// collection, none of which the map changes. So they are asked of the dictionary with the entry
/// taken out, and a Type 1 or Type 3 font is reported only where a shown code selects a glyph name
/// neither list holds, exactly as [`references_an_unlisted_glyph_name`] rules the second exemption
/// out for the presence row. A Type 3 font's codes are its bytes ([`ShownCodes`]); any other font
/// `pdf-font` cannot load is passed over: its codes cannot be
/// read off the strings without it, and the direction of error here is to under-report.
fn to_unicode_maps_every_shown_code(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut reported: BTreeSet<(Option<ObjectId>, u32)> = BTreeSet::new();
    for used in exam.survey().fonts() {
        let Some(map) = stated_map(document, &used.dict) else {
            continue;
        };
        let mut bare = used.dict.clone();
        bare.remove("ToUnicode");
        match to_unicode_owed(document, &bare, EXEMPT_ORDERINGS) {
            ToUnicodeOwed::No => continue,
            ToUnicodeOwed::Owed => {}
            ToUnicodeOwed::ByReferencedGlyphNames => {
                if unlisted_glyph_name(
                    document,
                    &used.dict,
                    &used.name,
                    used.shown.keys().map(Vec::as_slice),
                )
                .is_none()
                {
                    continue;
                }
            }
        }
        if map.truncated().is_some() || map.unread_map() == Some(MapUnread::PastTheDepth) {
            continue;
        }
        let Some(reader) = ShownCodes::of(document, used) else {
            continue;
        };
        let published = map.base().is_some() && unusable_values(&map).is_empty();
        let not_read = map
            .unread_map()
            .map_or_default(|why| format!(" that was read: {}", why.describe()));
        for text in used.shown.keys() {
            for code in reader.codes(text) {
                let placeholder = published.then(|| unusable_value_of(&map, code)).flatten();
                if (map.states(code) && placeholder.is_none())
                    || !reported.insert((used.id, code.value))
                {
                    continue;
                }
                let to = placeholder.map_or_else(
                    || format!("no Unicode value{not_read}"),
                    |value| {
                        format!(
                            "U+{:04X}, through the published CMap it is based on, which is a \
                             placeholder and no usable value",
                            u32::from(value)
                        )
                    },
                );
                findings.record(
                    used.id.map_or_else(
                        || Where::page(used.page).named("ToUnicode"),
                        |id| Where::object(id).named("ToUnicode"),
                    ),
                    format!(
                        "code {} is shown with a {} font whose ToUnicode CMap maps it to {to}",
                        code.value,
                        subtype(document, &used.dict).unwrap_or_default()
                    ),
                );
            }
        }
    }
}

/// ISO 19005-2 section 6.2.11.7.2's last sentence, ISO 19005-4 section 6.2.10.7's last sentence.
///
/// Both parts state this one as a `shall` — part 4 conditions it on a `/ToUnicode` being present at
/// all, which is the same population, since a font without one states no values. It is the one rule
/// of section 6.2.10.7 that binds a part 4 file, the rest of that subclause being `should`.
///
/// # Reading the values off, which is what the clause asks
///
/// The rule is about every value the `CMap` **states**, so the map is read rather than
/// interrogated: [`ToUnicode::mappings`] hands back each statement in the form the producer
/// wrote it, and a `beginbfrange` span is one statement rather than up to sixty-five thousand.
/// A span is judged by arithmetic — a forbidden value falls in it exactly when it lies between
/// the span's first scalar and that scalar plus the span's width — so a `<0000> <FFFF>` line
/// costs three comparisons and the code that maps to the offending value is still named.
///
/// **This used to ask the map about every code a font's code space holds**, 256 or 65 536 of
/// them under a document-wide bound, which was exact for no font: §9.7.6.2 lets a code be one
/// to four bytes, so the space is four billion wide and the walk stopped at two bytes. Reading
/// the statements covers three- and four-byte codes as well, and needs no budget, because the
/// number of statements is what `ToUnicode`'s own parse limits already bound.
///
/// A descendant `CIDFont` is passed over with the rest: §9.10.3 puts `/ToUnicode` on the Type 0
/// dictionary, so a `/ToUnicode` on a descendant is not a map any code reaches.
fn to_unicode_values_are_usable(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for_each_font(exam, |site, font| {
        // One finding per offending value rather than per code, because a `bfrange` spanning a
        // hundred codes onto U+0000 is one thing the producer did wrong and not a hundred.
        for (code, character) in unusable_to_unicode_values(document, font) {
            findings.record(
                site.place_named("ToUnicode"),
                format!(
                    "a ToUnicode CMap maps code {code} to U+{:04X}, which the clause names as a \
                     placeholder rather than a usable value",
                    u32::from(character)
                ),
            );
        }
    });
}

/// Unicode's three Private Use Areas, as inclusive scalar-value bounds.
///
/// The same three ranges [`is_private_use`] matches, in the form a `beginbfrange` span has to be
/// intersected with: a span states its values arithmetically, so the question "does this span
/// reach the area" is answered by arithmetic rather than by visiting each code.
static PRIVATE_USE_AREAS: [(u32, u32); 3] = [
    (0xE000, 0xF8FF),
    (0xF_0000, 0xF_FFFD),
    (0x10_0000, 0x10_FFFD),
];

/// Whether a character is in one of Unicode's three Private Use Areas.
const fn is_private_use(character: char) -> bool {
    matches!(character,
        '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

/// The codes of `shown` that one font's `/ToUnicode` maps into the Private Use Area, each with the
/// private-use scalar it stands for.
///
/// Every code of a `beginbfrange` span that lands in the area counts, because the clause asks about
/// each character shown and a span is only how the producer wrote the map (ADR 9590). A span is
/// intersected with the codes rather than walked, and a code is settled by the first statement
/// that maps it there, so the work is bounded by the statements and the codes, not their product.
fn private_use_codes(map: &ToUnicode, mut shown: BTreeSet<u32>) -> BTreeMap<u32, u32> {
    let mut out = BTreeMap::new();
    for mapping in map.mappings() {
        match mapping {
            Mapping::Single { code, text, .. } => {
                if let Some(character) = text.chars().find(|it| is_private_use(*it))
                    && shown.remove(&code)
                {
                    out.insert(code, u32::from(character));
                }
            }
            Mapping::Span {
                low, high, first, ..
            } => {
                let last = first.saturating_add(high.saturating_sub(low));
                for (area_low, area_high) in PRIVATE_USE_AREAS {
                    let (start, end) = (first.max(area_low), last.min(area_high));
                    if start > end {
                        continue;
                    }
                    let code_of = |value: u32| low.saturating_add(value.saturating_sub(first));
                    let held: Vec<u32> = shown
                        .range(code_of(start)..=code_of(end))
                        .copied()
                        .collect();
                    for code in held {
                        shown.remove(&code);
                        out.insert(code, first.saturating_add(code.saturating_sub(low)));
                    }
                }
            }
        }
    }
    if map.base().is_some() {
        // A value the referencing map replaces is not what the code stands for (Table 118).
        out.retain(|&code, _| {
            let mut text = String::new();
            map.append(code, &mut text) && text.contains(is_private_use)
        });
    }
    out
}

/// Whether the document states an `ActualText` entry anywhere this crate can reach one.
///
/// ISO 32000-2 §14.9.4 puts the entry in two places, and both are read: a structure element's
/// dictionary or a marked-content property list, the latter either an object of its own or
/// written straight into a `BDC` operator's operands. So this asks the objects a cross-reference
/// section names *and* [`crate::survey::Survey::names_actual_text`] — the second is the only
/// route to an inline property list, and the corpus's passing witnesses are mostly of that shape.
///
/// # The measurement that moved the second half onto the survey
///
/// This used to decode every content stream again and lex it, and `examples/cost.rs` said what
/// that was worth: [`actual_text_states_no_private_use`] cost about 180 ms of object walk plus
/// 118 ms of content on ISO 32000-2's 1023-page specification, which made it the dearest single
/// requirement in a 2.5 s part 4 report — for a second decode of streams the survey had already
/// decoded. The survey now records the two facts as it goes and this reads them, which takes the
/// content half to nothing.
///
/// **Deliberately an over-approximation.** It answers "does the file say `ActualText` at all",
/// not "does it say it about the right character". Since the survey carries §14.6.1's
/// marked-content stack it is no longer what decides the whole rule: it stands in front of the
/// one showing the stack cannot settle — a string no marked-content sequence encloses, which
/// §14.7.5.4's object content items can still put an entry on. Where the answer is *no*, no
/// analysis of spans is needed to be certain.
fn states_any_actual_text(exam: &Examination<'_>) -> bool {
    /// How deep a direct dictionary is followed. An indirect one is an object of its own and is
    /// reached by the outer walk, so this only has to cover what a producer writes inline.
    const MAX_DEPTH: u32 = 8;

    fn in_object(object: &Object, depth: u32) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        match object {
            Object::Dictionary(dict) => in_dictionary(dict, depth),
            Object::Stream(stream) => in_dictionary(&stream.dict, depth),
            Object::Array(items) => items
                .iter()
                .any(|item| in_object(item, depth.saturating_add(1))),
            _ => false,
        }
    }

    fn in_dictionary(dict: &Dictionary, depth: u32) -> bool {
        dict.get("ActualText").is_some()
            || dict
                .iter()
                .any(|(_, value)| in_object(value, depth.saturating_add(1)))
    }

    if exam
        .objects()
        .iter()
        .any(|(_, object)| in_object(object, 0))
    {
        return true;
    }
    exam.survey().names_actual_text()
}

/// ISO 19005-2 section 6.2.11.7.3, and part 2 Level A only: part 4 states no counterpart to it.
///
/// A character a font maps into the Private Use Area means nothing on its own — the area is by
/// definition unassigned — so the clause requires an `ActualText` entry saying what it stands
/// for, either for that character or for a sequence of characters it is part of.
///
/// # The two facts, and where each is read
///
/// - **Which shown codes map into the area** is read off the font's own `/ToUnicode` with
///   [`ToUnicode::mappings`], against the strings [`crate::survey::SelectedFont::shown`]
///   recorded — every rendering mode included, which is what the clause says in as many words.
/// - **Whether an `ActualText` covers a given showing** is ISO 32000-2 §14.9.4's question, and
///   §14.9.4 answers it in two places: the property list of the marked-content sequence
///   enclosing the string, and the dictionary of the structure element that sequence belongs
///   to. [`crate::survey::Replacement`] is the first, recorded as the content walk passes; the
///   second is [`ParentTree`], read at the entry of the content stream the sequence stands in
///   ([`crate::survey::MarkedIdentifier`]), and `/P` upward from there, because Table 355 makes a structure
///   element's entry a replacement for "the content enclosed by the structure element and its
///   children" — so an ancestor's entry covers a descendant's content.
///
/// **Both routes have to be read together or neither may be.** `6-2-11-7-3-t01-fail-b` states
/// its entry on a `Span` in the content stream and encloses the *other* of two shown codes with
/// it; `-fail-c` states it on a structure element instead; and `-t01-pass-b` is a **conforming**
/// file whose only entry is on a structure element. A rule that read the content stream alone
/// would fail that third one, which is the outcome this crate may not produce.
///
/// # Where it stays silent, and why each silence is there
///
/// - A showing whose enclosing sequence stated the entry, or whose property list this walk
///   could not read: [`crate::survey::Replacement`] records nothing for it.
/// - A marked-content identifier that reaches no structure element — no parent tree, no
///   `/StructParents`, an index past the array. The file may still be tagged in a way this
///   crate did not follow, and a validator that reported it would be inventing a failure.
/// - A showing past the identifiers the survey kept ([`crate::survey::Replacement::elided`]):
///   it is not judged, though the kept showings are — each on its own, because each is a
///   character the clause asks about (ADR 5858). Where they show nothing the drop is recorded as
///   a cut, so the report says the file was not fully read.
/// - A showing enclosed by no marked-content sequence at all, in a file that states an
///   `ActualText` *somewhere*. §14.7.5.4 lets a structure element own whole objects as content
///   items rather than only marked-content sequences, and text drawn inside such an object is
///   covered by an entry no marked-content walk can see. So the unenclosed case keeps the
///   document-wide test [`states_any_actual_text`] in front of it, which is the one condition
///   under which no analysis of spans is needed to be certain.
///
/// A font whose `shown` set overran the survey's budget is still read: the question is whether
/// a private-use character was shown uncovered, so a prefix can establish it and can only
/// under-report.
fn actual_text_covers_private_use_characters(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    let mut trees = BTreeMap::new();
    // Kept apart because the second list is reported only where the document states no entry
    // at all; see the silences above. Each font is named by where the survey holds it, because a
    // font written directly in a resource dictionary has no object (ADR 9590).
    let mut marked: Vec<(usize, u32, u32)> = Vec::new();
    let mut unenclosed: Vec<(usize, u32, u32)> = Vec::new();
    let fonts: Vec<&SelectedFont> = exam.survey().fonts().collect();
    for (at, used) in fonts.iter().enumerate() {
        let Some(map) = stated_map(document, &used.dict) else {
            continue;
        };
        if !reaches_private_use(&map) {
            continue;
        }
        let Some(reader) = ShownCodes::of(document, used) else {
            continue;
        };
        let codes_of = |text: &[u8]| -> BTreeSet<u32> {
            reader
                .codes(text)
                .into_iter()
                .map(|code| code.value)
                .collect()
        };
        let all = used.shown.keys().flat_map(|text| codes_of(text)).collect();
        let private = private_use_codes(&map, all);
        if private.is_empty() {
            continue;
        }
        for (text, replacement) in &used.shown {
            let held: Vec<(usize, u32, u32)> = codes_of(text)
                .into_iter()
                .filter_map(|code| Some((at, code, *private.get(&code)?)))
                .collect();
            if held.is_empty() {
                continue;
            }
            // Each identifier is one showing of the string, and the clause asks about every
            // character, so one showing no replacement text covers is the finding — whatever
            // the other showings had, and however many the survey dropped past its bound, since
            // a kept prefix can establish a failure and cannot hide one (ADR 5858).
            if replacement
                .identifiers
                .iter()
                .any(|identifier| !reaches_replacement_text(exam, &mut trees, *identifier))
            {
                marked.extend(held.iter().copied());
            } else if replacement.elided {
                document.record_cut(crate::survey::identifiers_dropped());
            }
            if replacement.bare {
                unenclosed.extend(held);
            }
        }
    }
    // Asked only once something was found, because it walks every object the document has and a
    // document with no private-use character owes nothing for the answer.
    if !unenclosed.is_empty() && !states_any_actual_text(exam) {
        marked.append(&mut unenclosed);
    }
    let mut reported: BTreeSet<(usize, u32)> = BTreeSet::new();
    for (at, code, value) in marked {
        if !reported.insert((at, code)) {
            continue;
        }
        let Some(used) = fonts.get(at) else {
            continue;
        };
        findings.record(
            font_place(used).named("ToUnicode"),
            format!(
                "code {code} is shown and maps to U+{value:04X}, which is in the Unicode Private \
                 Use Area, and no ActualText entry covers the text it was shown in"
            ),
        );
    }
}

/// Whether a `/ToUnicode` maps any code at all into the Private Use Area, which is what a font owes
/// before its strings are decoded.
fn reaches_private_use(map: &ToUnicode) -> bool {
    map.mappings().any(|mapping| match mapping {
        Mapping::Single { text, .. } => text.chars().any(is_private_use),
        Mapping::Span {
            low, high, first, ..
        } => {
            let last = first.saturating_add(high.saturating_sub(low));
            PRIVATE_USE_AREAS
                .iter()
                .any(|(area_low, area_high)| first.max(*area_low) <= last.min(*area_high))
        }
    })
}

/// Whether one marked-content identifier reaches §14.9.4's entry on a structure element.
///
/// `true` where an entry is found **and** where the identifier reaches no element at all: the
/// second is not a pass, it is this crate declining to report a file it could not read the
/// structure of. See the silences on [`actual_text_covers_private_use_characters`].
///
/// The walk upward is §14.7.2's `/P`, which Table 355 makes required on every structure element
/// and which stops at the structure tree root — Table 354 makes `/Type` required there, which is
/// what tells the top of the chain from the rest of it.
fn reaches_replacement_text(
    exam: &Examination<'_>,
    trees: &mut BTreeMap<(usize, Option<ObjectId>), ParentTree>,
    identifier: MarkedIdentifier,
) -> bool {
    /// How far the `/P` chain is followed. §14.7.2's hierarchy is a tree and real ones are a
    /// handful of levels deep; a file may state a chain that is neither.
    const MAX_ANCESTRY: usize = 64;

    let document = exam.document;
    // ISO 32000-2 §14.7.5.4 takes the parent tree's key from "the page object or other content
    // stream in which the sequence resides", so a sequence inside a form is looked up by the
    // form's own `StructParents` (ADR 9586).
    let MarkedIdentifier { page, stream, mcid } = identifier;
    let tree = trees.entry((page, stream)).or_insert_with(|| match stream {
        Some(id) => match document.get(id) {
            Object::Stream(stream) => ParentTree::for_page(document, &stream.dict),
            _ => ParentTree::default(),
        },
        None => exam
            .pages()
            .get(page)
            .map_or_default(|sheet| ParentTree::for_page(document, &sheet.dict)),
    });
    let Some(element) = tree.element(document, mcid) else {
        return true;
    };
    let mut at = element;
    for _ in 0..MAX_ANCESTRY {
        if !document.get_key(&at, "ActualText").is_null() {
            return true;
        }
        if document
            .get_key(&at, "Type")
            .as_name()
            .is_some_and(|kind| kind.as_bytes() == b"StructTreeRoot")
        {
            return false;
        }
        let Some(above) = document.get_key(&at, "P").as_dict().cloned() else {
            return false;
        };
        at = above;
    }
    // A chain this long is one no reader can follow to an answer, so it is not one this rule
    // reports against.
    true
}

/// ISO 19005-4 section 6.2.10.8, last sentence — the one font rule part 4 states and part 2 does
/// not.
///
/// The surrounding paragraph recommends an `ActualText` for a private-use character with
/// `should`, so it binds nothing; this sentence is a `shall` and says the replacement text may
/// not itself be private-use, which would make the substitution circular.
///
/// ISO 32000-2 §14.9.4 puts the entry in two places and both are read: a structure element's
/// dictionary, and a marked-content property list — which may be an object of its own or written
/// straight into the `BDC` operator's operands. The second form is why
/// [`crate::survey::Survey::inline_actual_texts`] is read as well as the objects; a corpus
/// witness of each shape exists, and reading only the objects passed the inline one.
fn actual_text_states_no_private_use(exam: &Examination<'_>, findings: &mut Findings) {
    let document = exam.document;
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let dict = match document.get(id) {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => stream.dict.clone(),
            _ => continue,
        };
        if !states(document, &dict, "ActualText") {
            continue;
        }
        let Some(bytes) = document
            .get_key(&dict, "ActualText")
            .as_string()
            .map(<[u8]>::to_vec)
        else {
            continue;
        };
        if let Some(character) = text_string(&bytes).chars().find(|it| is_private_use(*it)) {
            findings.record(
                Where::object(id).named("ActualText"),
                format!(
                    "an ActualText entry contains U+{:04X}, which is in the Unicode Private Use \
                     Area",
                    u32::from(character)
                ),
            );
        }
    }
    for (page, bytes) in exam.survey().inline_actual_texts() {
        if let Some(character) = text_string(bytes).chars().find(|it| is_private_use(*it)) {
            findings.record(
                Where::page(*page).named("ActualText"),
                format!(
                    "an ActualText entry written into a marked-content operator contains \
                     U+{:04X}, which is in the Unicode Private Use Area",
                    u32::from(character)
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Examination;
    use crate::{Flavour, Level, Target};
    use pdf_font::shown::charset_names;
    use std::fmt::Write as _;

    use pdf_font::tounicode::ToUnicode;
    use pdf_syntax::Document;

    use super::{
        Findings, ProcedureWidth, REQUIREMENTS, actual_text_covers_private_use_characters,
        actual_text_states_no_private_use, cid_system_info_agrees_with_the_cmap,
        cid_to_gid_map_only_on_embedded_type2, cid_to_gid_map_present,
        cidfonttype0_glyphs_selected_by_cid, cmap_embedded_or_predefined,
        compact_font_programs_follow_their_format, compact_font_reals_state_a_number, consistent,
        descendant_fonts_holds_one_cidfont, embedded_cmap_states_its_own_write_mode,
        encoding_cmap_maps_codes_to_cids, font_dictionary_states_type_font, font_programs_embedded,
        font_programs_filed_by_their_format, glyph_procedure_width, is_private_use,
        no_notdef_glyph_shown, non_symbolic_truetype_differences_are_listed_names,
        non_symbolic_truetype_uses_a_standard_encoding, private_use_codes, programs_not_judged,
        sfnt_programs_follow_their_format, simple_font_states_its_widths,
        symbolic_truetype_states_no_encoding, table_124_rows, to_unicode_maps_every_shown_code,
        to_unicode_present, to_unicode_values_are_usable, type1_programs_follow_their_format,
        type3_glyph_procedures_state_their_width, widths_array_covers_character_range,
    };

    #[test]
    fn a_width_one_unit_from_the_program_is_consistent_and_one_and_a_tenth_is_not() {
        // ISO 19005-2 section 6.2.11.5: consistent is a difference of at most a thousandth of a unit,
        // so 544 against 543 at a 0.001 matrix is at the bound and passes, though f32 stores the
        // two 0.00100005 apart; 544 against 542.9, and 0004-637X's 778 against 776.89, do not.
        assert!(consistent(0.544, 0.543));
        assert!(consistent(0.272, 0.271));
        assert!(consistent(0.5, 0.5));
        assert!(!consistent(0.544, 0.5429));
        assert!(!consistent(0.778, 0.776_89));
    }

    /// Wraps numbered objects in a header, a cross-reference table and a trailer.
    ///
    /// The same shape `tests/verdict.rs` uses, kept here because a predicate that walks the
    /// cross-reference table needs a document whose table is real.
    fn document(body: &str) -> Document {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(out.len());
            out.push_str(object);
        }
        let xref_at = out.len();
        let size = offsets.len().saturating_add(1);
        let _ = writeln!(out, "xref\n0 {size}");
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
    }

    /// A one-page document whose page draws `content` with the font objects in `extra`.
    fn page_with(content: &str, extra: &str) -> Document {
        let length = content.len();
        document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {length} >>\nstream\n{content}\nendstream\nendobj\n{extra}"
        ))
    }

    fn findings(
        document: &Document,
        predicate: fn(&Examination<'_>, &mut Findings),
    ) -> Vec<String> {
        let mut found = Findings::default();
        let exam = Examination::new(document, Target::Four(Flavour::Plain));
        predicate(&exam, &mut found);
        found
            .kept()
            .iter()
            .map(|finding| finding.what.clone())
            .collect()
    }

    /// Table 109 counts the array even for a font used only in rendering mode 3.
    #[test]
    fn a_simple_fonts_widths_array_covers_exactly_its_character_range() {
        for (widths, expected) in [("", 1), ("500", 1), ("500 600", 0), ("500 600 700", 1)] {
            let source = page_with(
                "BT /F1 12 Tf 3 Tr (AB) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 66 /Widths [{widths}] >>\nendobj\n"
                ),
            );
            assert_eq!(
                findings(&source, widths_array_covers_character_range).len(),
                expected
            );
        }
    }

    /// ISO 32000-1 Table 111 at part 2 and ISO 32000-2 Table 109 at part 4 (`doc/adr/2686`):
    /// `issue11150_reduced`'s shape, one of the standard 14 stating a descriptor and no widths,
    /// fails both; the same name stating none of the four passes only part 2, the one edition
    /// whose exemption it is; a `TrueType` dictionary under that name and a font of any other name
    /// have no exemption at either.
    #[test]
    fn a_simple_font_states_its_widths_unless_a_standard_one_states_none_of_the_four() {
        let widths = "/FirstChar 65 /LastChar 66 /Widths [500 600]";
        let standard = format!("Type1 /BaseFont /Symbol {widths} /FontDescriptor 6 0 R");
        let truetype = format!("TrueType /BaseFont /F {widths} /FontDescriptor 6 0 R");
        let cases = [
            ("Type1 /BaseFont /Symbol /FontDescriptor 6 0 R", [1, 1]),
            ("Type1 /BaseFont /Symbol /FontDescriptor null", [0, 1]),
            ("Type1 /BaseFont /Helvetica /FirstChar 65", [1, 1]),
            ("TrueType /BaseFont /Helvetica", [1, 1]),
            ("Type1 /BaseFont /Fixture /FontDescriptor 6 0 R", [1, 1]),
            ("MMType1 /BaseFont /Fixture", [1, 1]),
            (standard.as_str(), [0, 0]),
            (truetype.as_str(), [0, 0]),
            ("Type3 /FontMatrix [1 0 0 1 0 0]", [0, 0]),
        ];
        let targets = [Target::Two(Level::B), Target::Four(Flavour::Plain)];
        for (font, expected) in cases {
            let source = page_with(
                "BT /F1 12 Tf (AB) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /{font} >>\nendobj\n\
                     6 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 4 >>\nendobj\n"
                ),
            );
            for (target, expected) in targets.into_iter().zip(expected) {
                let mut found = Findings::default();
                simple_font_states_its_widths(&Examination::new(&source, target), &mut found);
                let said: Vec<String> = found.kept().iter().map(|f| f.what.clone()).collect();
                assert_eq!(said.len(), expected, "{font} at {target:?}: {said:?}");
            }
        }
        let source = page_with(
            "BT /F1 12 Tf (AB) Tj ET",
            "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Symbol /FontDescriptor 6 0 R \
             >>\nendobj\n6 0 obj\n<< /Type /FontDescriptor /FontName /Symbol /Flags 4 >>\nendobj\n",
        );
        let mut found = Findings::default();
        simple_font_states_its_widths(
            &Examination::new(&source, Target::Two(Level::B)),
            &mut found,
        );
        assert_eq!(
            found.kept()[0].what,
            "the Type1 font Symbol states FontDescriptor but not FirstChar, LastChar and Widths, \
             where ISO 32000-1 Table 111 lets one of the standard 14 leave out FirstChar, \
             LastChar, Widths and FontDescriptor only all together",
            "the finding names the font and the rule"
        );
    }

    /// Table 119's one-element array, read through §7.3.10's null: `issue12823.pdf`'s
    /// `[ null ]` is the first case, and a direct `CIDFont` is as much the descendant as an
    /// indirect one (`doc/adr/2433`).
    #[test]
    fn a_type_0_fonts_descendant_fonts_holds_exactly_one_cidfont_dictionary() {
        let cases = [
            ("/DescendantFonts [null]", 1),
            ("/DescendantFonts [9 0 R]", 1),
            ("", 1),
            ("/DescendantFonts 6 0 R", 1),
            ("/DescendantFonts []", 1),
            ("/DescendantFonts [6 0 R 6 0 R]", 1),
            ("/DescendantFonts [<< /Type /Font /BaseFont /F >>]", 1),
            (
                "/DescendantFonts [<< /Type /Font /Subtype /Type1 /BaseFont /F >>]",
                1,
            ),
            ("/DescendantFonts [6 0 R]", 0),
            (
                "/DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F >>]",
                0,
            ),
        ];
        let unused = page_with(
            "BT /F1 12 Tf ET",
            "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H >>\nendobj\n",
        );
        assert!(
            findings(&unused, descendant_fonts_holds_one_cidfont).is_empty(),
            "a font no text-showing operator runs with is not a font the file uses"
        );
        for (entry, expected) in cases {
            let source = page_with(
                "BT /F1 12 Tf <0001> Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H {entry} >>\nendobj\n\
                     6 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /F >>\nendobj\n"
                ),
            );
            assert_eq!(
                findings(&source, descendant_fonts_holds_one_cidfont).len(),
                expected,
                "{entry}"
            );
        }
    }

    #[test]
    fn a_rendered_font_with_no_program_is_reported_and_a_mode_three_one_is_not() {
        let helvetica = "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n";

        let drawn = page_with("BT /F1 12 Tf (hi) Tj ET", helvetica);
        assert_eq!(
            findings(&drawn, font_programs_embedded).len(),
            1,
            "a standard-14 font shown normally has no exemption"
        );

        let invisible = page_with("BT /F1 12 Tf 3 Tr (hi) Tj ET", helvetica);
        assert!(
            findings(&invisible, font_programs_embedded).is_empty(),
            "a font shown only in rendering mode 3 is exempt from embedding"
        );

        let clipped = page_with("BT /F1 12 Tf 7 Tr (hi) Tj ET", helvetica);
        assert_eq!(
            findings(&clipped, font_programs_embedded).len(),
            1,
            "mode 7 adds the glyphs to the clipping path, so it is not mode 3's exemption"
        );

        let never_shown = page_with("BT /F1 12 Tf ET", helvetica);
        assert!(
            findings(&never_shown, font_programs_embedded).is_empty(),
            "a font no text-showing operator ran with is not a font the file uses"
        );
    }

    #[test]
    fn a_program_whose_decode_stops_short_is_not_embedded_and_a_whole_one_is() {
        // ISO 32000-2 §7.4.4.2 requires LZW's end-of-data code 257, so the codes 256 and 97 alone
        // stop short of the program the stream holds, and 256, 97, 257 are whole (ADR 2619).
        let with = |lzw: &str| {
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile2 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Filter [/ASCIIHexDecode /LZWDecode] /Length {} \
                     >>\nstream\n{lzw}\nendstream\nendobj\n",
                    lzw.len()
                ),
            )
        };
        let short = findings(&with("801840>"), font_programs_embedded);
        assert_eq!(short.len(), 1, "{short:?}");
        // The whole decode, the one byte "a", is no TrueType program either, which is the other
        // arm's sentence and not this one's.
        let whole = findings(&with("80186020>"), font_programs_embedded);
        assert!(
            whole
                .iter()
                .all(|found| !found.contains("does not decode whole")),
            "{whole:?}"
        );
    }

    /// A Type 0 font whose `CIDFontType0` holds a one-glyph name-keyed CFF and states `map` as
    /// its `/CIDToGIDMap`.
    fn cidfonttype0_with_map(map: &str) -> Document {
        cidfonttype0_document(map, false)
    }

    /// [`cidfonttype0_with_map`]'s document, its `CIDFont` written into `/DescendantFonts` itself
    /// where `direct`.
    fn cidfonttype0_document(map: &str, direct: bool) -> Document {
        // Header, Name INDEX ("F"), Top DICT INDEX (`25 CharStrings`), empty String and Global
        // Subr INDEXes, and a CharStrings INDEX of one `endchar` (Adobe Technical Note #5176).
        let cff = "01000401 000101010246 00010101071D0000001911 0000 0000 00010101020E>";
        let stream = "00000001>";
        let cid_font = format!(
            "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
             (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /CIDToGIDMap \
             {map} >>"
        );
        let (named, own) = if direct {
            (cid_font.as_str(), "null")
        } else {
            ("6 0 R", cid_font.as_str())
        };
        page_with(
            "BT /F1 12 Tf <0001> Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
                 /DescendantFonts [{named}] >>\nendobj\n\
                 6 0 obj\n{own}\nendobj\n\
                 7 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 4 /FontBBox [0 0 1 1] \
                 /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 9 0 R \
                 >>\nendobj\n\
                 8 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{stream}\n\
                 endstream\nendobj\n\
                 9 0 obj\n<< /Subtype /CIDFontType0C /Filter /ASCIIHexDecode /Length {} >>\n\
                 stream\n{cff}\nendstream\nendobj\n",
                stream.len(),
                cff.len()
            ),
        )
    }

    #[test]
    fn a_name_keyed_cidfonttype0_stating_a_map_is_reported_and_one_stating_identity_is_not() {
        // ISO 32000-2 §9.7.4.2 uses such a program's CIDs directly as glyph indices (ADR 3446).
        let mapped = findings(
            &cidfonttype0_with_map("8 0 R"),
            cidfonttype0_glyphs_selected_by_cid,
        );
        assert_eq!(mapped.len(), 1, "{mapped:?}");
        let direct = findings(
            &cidfonttype0_document("8 0 R", true),
            cidfonttype0_glyphs_selected_by_cid,
        );
        assert_eq!(direct.len(), 1, "written into the array: {direct:?}");
        assert_eq!(
            findings(
                &cidfonttype0_with_map("/Identity"),
                cidfonttype0_glyphs_selected_by_cid
            ),
            Vec::<String>::new()
        );
    }

    /// A Type 0 font over an embedded `Encoding` `CMap` whose program is `program`.
    fn composite_with_cmap(program: &str) -> Document {
        page_with(
            "BT /F1 12 Tf <0041> Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding 6 0 R \
                 /DescendantFonts [7 0 R] >>\nendobj\n\
                 6 0 obj\n<< /Type /CMap /CMapName /C /CIDSystemInfo << /Registry (Adobe) \
                 /Ordering (Identity) /Supplement 0 >> /Length {} >>\nstream\n{program}\n\
                 endstream\nendobj\n\
                 7 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /F /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> >>\nendobj\n",
                program.len()
            ),
        )
    }

    #[test]
    fn an_encoding_cmap_mapping_with_bfchar_is_reported_and_one_with_cidchar_is_not() {
        // ISO 32000-2 §9.7.5.4 c) reserves beginbfchar for a ToUnicode CMap (ADR 3428).
        let codespace = "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n";
        let bf = composite_with_cmap(&format!(
            "{codespace}1 beginbfchar\n<0041> <0003>\nendbfchar\n"
        ));
        let found = findings(&bf, encoding_cmap_maps_codes_to_cids);
        assert_eq!(found.len(), 1, "{found:?}");
        let cid = composite_with_cmap(&format!(
            "{codespace}1 begincidchar\n<0041> 3\nendcidchar\n"
        ));
        assert_eq!(
            findings(&cid, encoding_cmap_maps_codes_to_cids),
            Vec::<String>::new()
        );
        let commented = composite_with_cmap(&format!(
            "% 1 beginbfchar\n{codespace}1 begincidchar\n<0041> 3\nendcidchar\n"
        ));
        assert_eq!(
            findings(&commented, encoding_cmap_maps_codes_to_cids),
            Vec::<String>::new(),
            "an operator in a comment is not one"
        );
    }

    /// A name-keyed CFF of one name and a Top DICT whose `ItalicAngle` (12 2) is `real`, in hex.
    fn cff_with_italic_angle(real: &[u8]) -> String {
        let mut top = real.to_vec();
        top.extend_from_slice(&[12, 2]);
        let mut program = vec![1u8, 0, 4, 1, 0, 1, 1, 1, 2, b'A', 0, 1, 1, 1];
        program.push(u8::try_from(top.len().saturating_add(1)).unwrap_or(0));
        program.extend_from_slice(&top);
        program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
    }

    #[test]
    fn a_cff_real_with_no_digit_is_reported_and_one_with_a_digit_is_not() {
        // Adobe Technical Note #5176 section 4 through §9.9's Table 124 (ADR 3426).
        let with = |real: &[u8]| {
            let hex = format!("{}>", cff_with_italic_angle(real));
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Subtype /Type1C /Filter /ASCIIHexDecode /Length {} \
                     >>\nstream\n{hex}\nendstream\nendobj\n",
                    hex.len()
                ),
            )
        };
        let digitless = findings(&with(&[0x1e, 0xff]), compact_font_reals_state_a_number);
        assert_eq!(digitless.len(), 1, "{digitless:?}");
        assert_eq!(
            findings(&with(&[0x1e, 0x0f]), compact_font_reals_state_a_number),
            Vec::<String>::new(),
            "a real stating the digit 0 is the number zero"
        );
    }

    /// A one-glyph name-keyed CFF laid out as Technical Note #5176 lays it out, header first, with
    /// the header's major version `major`, in hex: Name INDEX `A`, a Top DICT stating
    /// `CharStrings` at 32 and an empty Private DICT at 38, empty String and Global Subr INDEXes,
    /// and a `CharStrings` INDEX holding glyph 0's `endchar`.
    fn laid_out_cff(major: u8) -> String {
        let mut program = vec![major, 0, 4, 1, 0, 1, 1, 1, 2, b'A', 0, 1, 1, 1, 14];
        program.extend_from_slice(&[29, 0, 0, 0, 32, 17, 139, 29, 0, 0, 0, 38, 18]);
        program.extend_from_slice(&[0, 0, 0, 0, 0, 1, 1, 1, 2, 14]);
        program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
    }

    /// A page drawing with a font whose `/FontFile3` `Type1C` program is `hex`.
    fn page_with_cff(hex: &str) -> Document {
        let hex = format!("{hex}>");
        page_with(
            "BT /F1 12 Tf (hi) Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                 /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                 << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                 /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R \
                 >>\nendobj\n7 0 obj\n<< /Subtype /Type1C /Filter /ASCIIHexDecode /Length {} \
                 >>\nstream\n{hex}\nendstream\nendobj\n",
                hex.len()
            ),
        )
    }

    #[test]
    fn a_cff_program_whose_charstrings_depart_is_reported_and_one_run_whole_is_not_unjudged() {
        // Technical Note #5177 through #5176 section 14, at ISO 19005-2 section 6.2.11.2 and
        // ISO 19005-4 section 6.2.10.2 (ADR 7317): glyph 0's `endchar` (0e) made a `return` (0b)
        // runs `return` outside any subroutine, section 4.7.
        let laid_out = laid_out_cff(1);
        let departing = format!("{}0b", laid_out.strip_suffix("0e").unwrap_or(&laid_out));
        let departs = findings(
            &page_with_cff(&departing),
            compact_font_programs_follow_their_format,
        );
        assert_eq!(departs.len(), 1, "{departs:?}");
        assert!(
            departs[0].contains("Technical Note #5177 section 4.7"),
            "{departs:?}"
        );
        // Run whole, the program is judged in full and leaves the umbrella row's unjudged
        // population; the departing one was run whole too.
        for hex in [laid_out, departing] {
            assert_eq!(
                findings(&page_with_cff(&hex), programs_not_judged),
                Vec::<String>::new()
            );
        }
    }

    #[test]
    fn a_cff_program_departing_from_its_layout_is_reported_and_one_following_it_is_not() {
        // Adobe Technical Note #5176 through §9.9's Table 124, at ISO 19005-2 section 6.2.11.2
        // and ISO 19005-4 section 6.2.10.2 (ADR 7173).
        let with = |major: u8| {
            let hex = format!("{}>", laid_out_cff(major));
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Subtype /Type1C /Filter /ASCIIHexDecode /Length {} \
                     >>\nstream\n{hex}\nendstream\nendobj\n",
                    hex.len()
                ),
            )
        };
        assert_eq!(
            findings(&with(1), compact_font_programs_follow_their_format),
            Vec::<String>::new()
        );
        let departs = findings(&with(2), compact_font_programs_follow_their_format);
        assert_eq!(departs.len(), 1, "{departs:?}");
        assert!(departs[0].contains("major version 2"), "{departs:?}");
    }

    /// A Type 1 program laid out as Adobe Type 1 Font Format section 2.3's example lays one out, its
    /// clear text stating `FontType` `font_type` and its `.notdef` the charstring `notdef`, in hex,
    /// with the lengths Table 125 states for it.
    fn laid_out_type1(font_type: u8, notdef: &[u8]) -> (String, usize, usize, usize) {
        let clear = format!(
            "%!FontType1-1.1: F 001.000\n11 dict begin\n/FontName /F def\n/PaintType 0 def\n\
             /FontType {font_type} def\n/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n\
             /Encoding StandardEncoding def\n/FontBBox {{0 0 1 1}} readonly def\n\
             currentdict end\ncurrentfile eexec\n"
        );
        let mut plain = b"\xa5\x5a\x00\xffdup /Private 6 dict dup begin\n\
            /RD{string currentfile exch readstring pop}executeonly def\n\
            /ND{noaccess def}executeonly def\n/NP{noaccess put}executeonly def\n\
            /BlueValues [] def\n/MinFeature {16 16} def\n/password 5839 def\n\
            2 index /CharStrings 1 dict dup begin\n"
            .to_vec();
        // Section 7.3's charstring encryption, under the key 4330, behind four random bytes.
        let charstring = type1_encrypt(&[&[0_u8; 4], notdef].concat(), 4330);
        plain.extend_from_slice(format!("/.notdef {} RD ", charstring.len()).as_bytes());
        plain.extend_from_slice(&charstring);
        plain.extend_from_slice(
            b" ND\nend\nend\nreadonly put\nnoaccess put\n\
            dup /FontName get exch definefont pop\nmark currentfile closefile\n",
        );
        // Adobe Type 1 Font Format section 7.1's encryption, from section 7.2's eexec key.
        let mut r: u16 = 55_665;
        let cipher: Vec<u8> = plain
            .iter()
            .map(|&byte| {
                let cipher = byte ^ r.to_be_bytes()[0];
                r = u16::from(cipher)
                    .wrapping_add(r)
                    .wrapping_mul(52_845)
                    .wrapping_add(22_719);
                cipher
            })
            .collect();
        let fixed = format!("{}cleartomark\n", "0".repeat(512));
        let program = [clear.as_bytes(), &cipher, fixed.as_bytes()].concat();
        let hex = program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        (hex, clear.len(), cipher.len(), fixed.len())
    }

    #[test]
    fn a_type1_program_departing_from_its_format_is_reported_and_one_following_it_is_not() {
        // Adobe Type 1 Font Format through §9.9's Table 124, at ISO 19005-2 section 6.2.11.2 and
        // ISO 19005-4 section 6.2.10.2 (ADR 7237); section 2.3 makes FontType 1.
        let with = |font_type: u8| type1_page(font_type, &NOTDEF);
        assert_eq!(
            findings(&with(1), type1_programs_follow_their_format),
            Vec::<String>::new()
        );
        let departs = findings(&with(3), type1_programs_follow_their_format);
        assert_eq!(departs.len(), 1, "{departs:?}");
        assert!(departs[0].contains("FontType is not 1"), "{departs:?}");
    }

    /// `0 500 hsbw endchar`: Adobe Type 1 Font Format section 6.2's numbers, then section 6.4's
    /// `hsbw` (13) and `endchar` (14).
    const NOTDEF: [u8; 5] = [139, 248, 136, 13, 14];

    #[test]
    fn a_type1_program_whose_charstrings_depart_is_reported_and_one_run_whole_is_not_unjudged() {
        // Adobe Type 1 Font Format chapters 6 and 8 through §9.9's Table 124, at ISO 19005-2
        // section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 (ADR 7373): `.notdef`'s `endchar`
        // made a `return` (11) runs `return` outside any subroutine and ends without `endchar`.
        let departing = [139, 248, 136, 13, 11];
        let departs = findings(
            &type1_page(1, &departing),
            type1_programs_follow_their_format,
        );
        assert_eq!(departs.len(), 1, "{departs:?}");
        assert!(departs[0].contains("in 2 place(s)"), "{departs:?}");
        assert!(departs[0].contains("section 6.4, page 56"), "{departs:?}");
        // Run whole, the program is judged in full and leaves the umbrella row's unjudged
        // population; the departing one was run whole too.
        for notdef in [NOTDEF, departing] {
            assert_eq!(
                findings(&type1_page(1, &notdef), programs_not_judged),
                Vec::<String>::new()
            );
        }
    }

    /// A page drawing with [`laid_out_type1`]'s program under `/FontFile`.
    fn type1_page(font_type: u8, notdef: &[u8]) -> Document {
        let (hex, length1, length2, length3) = laid_out_type1(font_type, notdef);
        let hex = format!("{hex}>");
        page_with(
            "BT /F1 12 Tf (hi) Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                 /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                 << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                 /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile 7 0 R \
                 >>\nendobj\n7 0 obj\n<< /Filter /ASCIIHexDecode /Length {} /Length1 {length1} \
                 /Length2 {length2} /Length3 {length3} >>\nstream\n{hex}\nendstream\nendobj\n",
                hex.len()
            ),
        )
    }

    #[test]
    fn a_program_stream_of_no_bytes_is_not_embedded() {
        // ISO 32000-2 §9.9's Table 124: every format it names begins with a header, so a
        // `/FontFile3` that decodes to nothing holds no program, and `pdf_font` substitutes for it
        // without a refusal (ADR 3427). An empty `ASCIIHexDecode` stream is the shortest witness.
        let with = |hex: &str| {
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Subtype /Type1C /Filter /ASCIIHexDecode /Length {} \
                     >>\nstream\n{hex}\nendstream\nendobj\n",
                    hex.len()
                ),
            )
        };
        let empty = findings(&with(">"), font_programs_embedded);
        assert_eq!(empty.len(), 1, "{empty:?}");
        assert!(empty[0].contains("decodes to no bytes"), "{empty:?}");
        let one_byte = findings(&with("01>"), font_programs_embedded);
        assert!(
            one_byte.iter().all(|found| !found.contains("no bytes")),
            "a byte that is no CFF is the parse's refusal, not this one: {one_byte:?}"
        );
    }

    #[test]
    fn a_flate_program_refused_outright_or_disowned_by_its_checksum_is_not_embedded() {
        // RFC 1950 frames RFC 1951's stored block of "hi" (§7.4.4.1 makes both normative): 78 01,
        // the block 01 0200 FDFF 68 69, then the Adler-32 of "hi", 013B00D2. A header that is no
        // zlib header hands over no program, and a checksum that disagrees disowns the bytes;
        // neither is a program the file holds (ADR 2636).
        let with = |flate: &str| {
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile2 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Filter [/ASCIIHexDecode /FlateDecode] /Length {} \
                     >>\nstream\n{flate}\nendstream\nendobj\n",
                    flate.len()
                ),
            )
        };
        let refused = findings(&with("FFFFFFFF>"), font_programs_embedded);
        assert_eq!(refused.len(), 1, "{refused:?}");
        let disowned = findings(&with("7801010200FDFF686900000000>"), font_programs_embedded);
        assert_eq!(disowned.len(), 1, "{disowned:?}");
        let whole = findings(&with("7801010200FDFF6869013B00D2>"), font_programs_embedded);
        assert!(
            whole
                .iter()
                .all(|found| !found.contains("does not decode whole")),
            "{whole:?}"
        );
    }

    #[test]
    fn a_whole_program_that_is_not_one_in_its_format_is_not_embedded() {
        // ISO 32000-2 §9.9's Table 125 files a `/Type1C` stream as a CFF program, which Adobe
        // Technical Note #5176 describes. These are the first 40 bytes of 178360's ICLJGJ+Glypha,
        // in which every zero byte of the program reads 0x20: the header states minor version
        // 0x20, which the note admits, and the Name INDEX after it counts 8193 names whose
        // offsets overrun the bytes, which it does not (ADR 2636).
        let with = |program: &str| {
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Subtype /Type1C /Filter /ASCIIHexDecode /Length {} \
                     >>\nstream\n{program}\nendstream\nendobj\n",
                    program.len()
                ),
            )
        };
        let spaced = findings(
            &with(
                "01200402200101010E49434C4A474A2B476C797068612001010122F81B01F81704F81C0C16FB3AFB63>",
            ),
            font_programs_embedded,
        );
        assert_eq!(spaced.len(), 1, "{spaced:?}");
        assert!(
            spaced
                .iter()
                .all(|found| found.contains("decodes whole and is not a program")),
            "{spaced:?}"
        );
    }

    #[test]
    fn an_sfnt_program_departing_from_its_directory_is_reported_and_one_following_it_is_not() {
        // The TrueType Reference Manual's chapter 6 and the OpenType specification through §9.9's
        // Table 124, at ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 (ADR 7429):
        // both derive searchRange from the table count, and two tables give 2 × 16, not the 0
        // `an_sfnt_naming` writes. A directory of no tables states nothing to derive.
        let page = |hex: &str| {
            page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n\
                     << /Type /FontDescriptor /FontName /F /Flags 32 /FontBBox [0 0 1 1] \
                     /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile2 7 0 R \
                     >>\nendobj\n7 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n\
                     {hex}>\nendstream\nendobj\n",
                    hex.len() + 1
                ),
            )
        };
        let departing = an_sfnt_naming(*b"\0\x01\0\0", &[b"head", b"maxp"]);
        let departs = findings(&page(&departing), sfnt_programs_follow_their_format);
        assert_eq!(departs.len(), 1, "{departs:?}");
        assert!(departs[0].contains("states searchRange"), "{departs:?}");
        let empty = an_sfnt_naming(*b"\0\x01\0\0", &[]);
        assert_eq!(
            findings(&page(&empty), sfnt_programs_follow_their_format),
            Vec::<String>::new()
        );
        // Judged or not, its instructions and other tables are judged by no row, so the umbrella
        // row still names it, saying what was judged.
        let unjudged = findings(&page(&empty), programs_not_judged);
        assert_eq!(unjudged.len(), 1, "{unjudged:?}");
        assert!(unjudged[0].contains("doc/adr/7429"), "{unjudged:?}");
    }

    /// An sfnt whose table directory names `tags`, each table empty, written as hexadecimal for
    /// an `ASCIIHexDecode` stream: the directory is all Table 124's rows ask of the bytes.
    fn an_sfnt_naming(version: [u8; 4], tags: &[&[u8; 4]]) -> String {
        let count = u16::try_from(tags.len()).expect("a handful of tables");
        let end = u32::from(count)
            .checked_mul(16)
            .and_then(|directory| directory.checked_add(12))
            .expect("a handful of tables fits a directory");
        let mut bytes = version.to_vec();
        bytes.extend_from_slice(&count.to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        for tag in tags {
            bytes.extend_from_slice(*tag);
            bytes.extend_from_slice(&[0; 4]);
            bytes.extend_from_slice(&end.to_be_bytes());
            bytes.extend_from_slice(&[0; 4]);
        }
        bytes.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        })
    }

    /// One shown font of `dictionary` whose descriptor files `program` under `key`, its stream
    /// dictionary stating `stated` besides.
    /// Adobe Type 1 Font Format section 7.1's encryption, under the key `r`.
    fn type1_encrypt(plain: &[u8], mut r: u16) -> Vec<u8> {
        plain
            .iter()
            .map(|&byte| {
                let cipher = byte ^ r.to_be_bytes()[0];
                r = u16::from(cipher)
                    .wrapping_add(r)
                    .wrapping_mul(52845)
                    .wrapping_add(22719);
                cipher
            })
            .collect()
    }

    /// A bare Type 1 program holding `.notdef` and each of `names`, every glyph `0 500 hsbw
    /// endchar` (section 6's charstring numbers 139 + v, then `hsbw` 13 and `endchar` 14), in the
    /// PFA shape: a cleartext header and a binary `eexec` section (sections 7.1 and 7.2).
    fn type1_program(names: &[&str]) -> Vec<u8> {
        // 500 is past 107, so it takes section 6.2's two-byte form: 247 + (v - 108) / 256, then
        // (v - 108) % 256.
        let body = [139, 248, 136, 13, 14];
        let mut charstring = vec![0_u8; 4];
        charstring.extend_from_slice(&body);
        let charstring = type1_encrypt(&charstring, 4330);
        let mut private = b"dup /Private 8 dict dup begin\n\
            /RD{string currentfile exch readstring pop}executeonly def\n\
            /ND{noaccess def}executeonly def\n\
            /NP{noaccess put}executeonly def\n\
            /lenIV 4 def\n/Subrs 0 array\n"
            .to_vec();
        let glyphs: Vec<&str> = std::iter::once(".notdef")
            .chain(names.iter().copied())
            .collect();
        private.extend_from_slice(
            format!("2 index /CharStrings {} dict dup begin\n", glyphs.len()).as_bytes(),
        );
        for name in glyphs {
            private.extend_from_slice(format!("/{name} {} RD ", charstring.len()).as_bytes());
            private.extend_from_slice(&charstring);
            private.extend_from_slice(b" ND\n");
        }
        private.extend_from_slice(b"end\nend\nmark currentfile closefile\n");
        let mut plain = b"\xff\xff\xff\xff".to_vec();
        plain.extend_from_slice(&private);
        let mut data = b"%!PS-AdobeFont-1.0: Fixture 001\n/FontName /Fixture def\n\
            /FontMatrix [0.001 0 0 0.001 0 0] readonly def\n/Encoding StandardEncoding def\n\
            currentfile eexec\n"
            .to_vec();
        data.extend_from_slice(&type1_encrypt(&plain, 55665));
        data
    }

    /// ISO 19005-2 section 6.2.11.4.2, as ISO 32000-2 §9.8.1's Table 122 describes the entry: a
    /// `/CharSet` present lists every glyph name the embedded Type 1 program holds, `.notdef`
    /// aside. One that lists both of the program's glyphs passes; one that leaves out `/b`, or
    /// lists none, fails.
    #[test]
    fn a_charset_omitting_a_glyph_the_program_holds_fails() {
        let program = type1_program(&["a", "b"]);
        let hex = program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        });
        let data = format!("{hex}>");
        let font = |charset: &str| {
            page_with(
                "BT /F1 12 Tf (ab) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 97 \
                     /LastChar 98 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n\
                     6 0 obj\n<< /Type /FontDescriptor /FontName /Fixture /Flags 32 \
                     /FontBBox [0 0 1 1] /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 \
                     /StemV 1 /CharSet ({charset}) /FontFile 7 0 R >>\nendobj\n\
                     7 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}\n\
                     endstream\nendobj\n",
                    data.len()
                ),
            )
        };
        let rule = super::charset_lists_every_glyph_in_the_program;
        assert_eq!(findings(&font("/a/b"), rule).len(), 0);
        assert_eq!(findings(&font("/a"), rule).len(), 1);
        assert_eq!(findings(&font(" "), rule).len(), 1);
    }

    /// The other direction, ADR 5949: section 6.2.11.4.2's second note makes ISO 32000-1 9.8's
    /// statements normative, and Table 122 defines the string as listing the character names
    /// defined in the subset, so a name the program does not define is a breach of the same row,
    /// as a `/CIDSet` bit for a CID the program lacks is (ADR 3265). Naming `/c` beside both
    /// glyphs is one finding; leaving out `/b` and naming `/c` is two.
    #[test]
    fn a_charset_naming_a_glyph_the_program_lacks_fails() {
        let program = type1_program(&["a", "b"]);
        let hex = program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        });
        let data = format!("{hex}>");
        let font = |charset: &str| {
            page_with(
                "BT /F1 12 Tf (ab) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 97 \
                     /LastChar 98 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n\
                     6 0 obj\n<< /Type /FontDescriptor /FontName /Fixture /Flags 32 \
                     /FontBBox [0 0 1 1] /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 \
                     /StemV 1 /CharSet ({charset}) /FontFile 7 0 R >>\nendobj\n\
                     7 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}\n\
                     endstream\nendobj\n",
                    data.len()
                ),
            )
        };
        let rule = super::charset_lists_every_glyph_in_the_program;
        assert_eq!(findings(&font("/a/b"), rule).len(), 0);
        assert_eq!(findings(&font("/a/b/c"), rule).len(), 1);
        assert_eq!(findings(&font("/a/c"), rule).len(), 2);
    }

    /// ADR 6678: ISO 19005-2 section 6.2.11.5 holds every glyph a font draws to the program's
    /// width, `.notdef` among them where the encoding selects it by name. The program's glyphs,
    /// `.notdef` included, are all 500 units wide; code 98 names `.notdef` through `/Differences`,
    /// so a `/Widths` entry of 500 agrees and one of 700 is named. Code 98 naming `c`, which the
    /// program lacks, draws a `.notdef` substituted for it (§9.6.5.2) and is not judged here.
    #[test]
    fn a_code_that_names_notdef_is_held_to_notdefs_width() {
        let program = type1_program(&["a"]);
        let hex = program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        });
        let data = format!("{hex}>");
        let font = |name: &str, width: u32| {
            page_with(
                "BT /F1 12 Tf (ab) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 97 \
                     /LastChar 98 /Widths [500 {width}] /Encoding << /Differences [98 /{name}] >> \
                     /FontDescriptor 6 0 R >>\nendobj\n\
                     6 0 obj\n<< /Type /FontDescriptor /FontName /Fixture /Flags 32 \
                     /FontBBox [0 0 1 1] /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 \
                     /StemV 1 /FontFile 7 0 R >>\nendobj\n\
                     7 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}\n\
                     endstream\nendobj\n",
                    data.len()
                ),
            )
        };
        let rule = super::widths_agree_with_the_program;
        assert_eq!(findings(&font(".notdef", 500), rule).len(), 0);
        assert_eq!(findings(&font(".notdef", 700), rule).len(), 1);
        assert_eq!(
            findings(&font("c", 700), rule).len(),
            0,
            "a substituted .notdef"
        );
    }

    fn a_font_program(dictionary: &str, key: &str, stated: &str, program: &str) -> Document {
        let font = if dictionary == "CIDFontType0" {
            "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
             /DescendantFonts [8 0 R] >>\nendobj\n8 0 obj\n<< /Type /Font /Subtype /CIDFontType0 \
             /BaseFont /F /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor 6 0 R >>\nendobj\n"
                .to_owned()
        } else {
            format!(
                "5 0 obj\n<< /Type /Font /Subtype /{dictionary} /BaseFont /F /FirstChar 104 \
                 /LastChar 105 /Widths [500 500] /FontDescriptor 6 0 R >>\nendobj\n"
            )
        };
        let data = format!("{program}>");
        page_with(
            "BT /F1 12 Tf (hi) Tj ET",
            &format!(
                "{font}6 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 32 \
                 /FontBBox [0 0 1 1] /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 \
                 /{key} 7 0 R >>\nendobj\n7 0 obj\n<< {stated} /Filter /ASCIIHexDecode \
                 /Length {} >>\nstream\n{data}\nendstream\nendobj\n",
                data.len()
            ),
        )
    }

    #[test]
    fn a_font_program_is_filed_under_the_key_and_name_of_its_format() {
        // ISO 32000-2 §9.9's Table 124 files each format under a key, and a `/FontFile3` under a
        // name Table 125 requires, by the dictionaries that may carry it (ADR 2307).
        let glyf = an_sfnt_naming(
            [0, 1, 0, 0],
            &[
                b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp",
            ],
        );
        let judged = |dictionary: &str, key: &str, stated: &str| {
            findings(
                &a_font_program(dictionary, key, stated, &glyf),
                font_programs_filed_by_their_format,
            )
        };
        assert!(
            judged("TrueType", "FontFile3", "/Subtype /OpenType").is_empty(),
            "a glyf program under a TrueType dictionary is the OpenType row's first bullet"
        );
        assert!(
            judged("TrueType", "FontFile2", "").is_empty(),
            "and the FontFile2 row"
        );
        let misnamed = judged("TrueType", "FontFile3", "/Subtype /Type1C");
        assert_eq!(
            misnamed.len(),
            1,
            "a glyf program is not a Type 1 compact font"
        );
        assert!(misnamed[0].contains("FontFile2"), "{misnamed:?}");
        assert_eq!(
            judged("TrueType", "FontFile3", "").len(),
            1,
            "Table 125 makes the Subtype required of a FontFile3"
        );
        assert_eq!(
            judged("TrueType", "FontFile3", "/Subtype /CFF").len(),
            1,
            "and one of three names"
        );
        let unpaired = judged("CIDFontType0", "FontFile3", "/Subtype /CIDFontType0C");
        assert_eq!(unpaired.len(), 1, "no row admits glyf under a CIDFontType0");
        assert!(unpaired[0].contains("no row"), "{unpaired:?}");
        assert_eq!(
            judged("Type1", "FontFile", "").len(),
            1,
            "and none admits it under a Type1 dictionary"
        );
        let type1: String = b"%!FontType1-1.0: F"
            .iter()
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02X}");
                hex
            });
        let compact = findings(
            &a_font_program("Type1", "FontFile3", "/Subtype /Type1C", &type1),
            font_programs_filed_by_their_format,
        );
        assert_eq!(compact.len(), 1, "a Type 1 program is not a compact one");
        assert!(compact[0].contains("under FontFile in"), "{compact:?}");
    }

    #[test]
    fn a_font_program_whose_format_cannot_be_read_is_not_judged_by_its_bytes() {
        // A header this reader names no format for leaves the pairing unsettled; the Subtype the
        // stream states is still one of Table 125's three, so nothing is reported.
        let font = a_font_program(
            "Type1",
            "FontFile3",
            "/Subtype /Type1C",
            "00000000000000000000000000",
        );
        assert_eq!(
            findings(&font, font_programs_filed_by_their_format),
            [] as [String; 0]
        );
        assert_eq!(
            table_124_rows("Type1", &[0_u8; 13]),
            None,
            "unsettled, rather than refused"
        );
    }

    #[test]
    fn the_rendering_mode_is_restored_with_the_graphics_state() {
        let helvetica = "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n";
        // `Tr 3` is set inside a `q`/`Q` pair, so the show operator after `Q` is back in mode 0.
        let restored = page_with("q 3 Tr Q BT /F1 12 Tf (hi) Tj ET", helvetica);
        assert_eq!(
            findings(&restored, font_programs_embedded).len(),
            1,
            "Q restored the rendering mode the file set before q"
        );
    }

    #[test]
    fn a_font_reached_only_through_a_form_xobject_is_still_used() {
        let inner = "BT /F9 12 Tf (hi) Tj ET";
        let inner_length = inner.len();
        let outer = "/X1 Do";
        let outer_length = outer.len();
        let drawn = document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /XObject << /X1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {outer_length} >>\nstream\n{outer}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] \
             /Resources << /Font << /F9 6 0 R >> >> /Length {inner_length} >>\n\
             stream\n{inner}\nendstream\nendobj\n\
             6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n"
        ));
        assert_eq!(
            findings(&drawn, font_programs_embedded).len(),
            1,
            "the page draws nothing itself; the font is selected inside the form it invokes"
        );
    }

    #[test]
    fn a_cid_font_without_a_cid_to_gid_map_is_reported_only_when_it_is_embedded() {
        let embedded = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile2 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(findings(&embedded, cid_to_gid_map_present).len(), 1);

        let not_embedded = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor >>\nendobj\n",
        );
        assert!(
            findings(&not_embedded, cid_to_gid_map_present).is_empty(),
            "the clause binds embedded Type 2 CIDFonts"
        );

        let identity = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R \
             /CIDToGIDMap /Identity >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile2 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(
            findings(&identity, cid_to_gid_map_present),
            [] as [String; 0]
        );
    }

    /// ISO 32000-1:2008's Table 117: the entry may appear only in a Type 2 `CIDFont` whose
    /// TrueType program is embedded, so a Type 0 `CIDFont` and a Type 2 one referenced by name
    /// each fail for stating it, whatever its value, and the embedded Type 2 one does not.
    #[test]
    fn a_cid_to_gid_map_fails_outside_an_embedded_type2_cid_font() {
        let type0 = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /FontDescriptor 3 0 R \
             /CIDToGIDMap /Identity >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile3 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Subtype /CIDFontType0C /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(
            findings(&type0, cid_to_gid_map_only_on_embedded_type2).len(),
            1,
            "a Type 0 CIDFont states the entry, which only a Type 2 one may"
        );

        let by_name = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R \
             /CIDToGIDMap /Identity >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor >>\nendobj\n",
        );
        assert_eq!(
            findings(&by_name, cid_to_gid_map_only_on_embedded_type2).len(),
            1,
            "a Type 2 CIDFont referenced by name shall not state the entry"
        );

        let embedded = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R \
             /CIDToGIDMap /Identity >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile2 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(
            findings(&embedded, cid_to_gid_map_only_on_embedded_type2),
            Vec::<String>::new()
        );

        let absent = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /FontDescriptor 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor >>\nendobj\n",
        );
        assert_eq!(
            findings(&absent, cid_to_gid_map_only_on_embedded_type2),
            Vec::<String>::new()
        );
    }

    /// A font is a font by where it stands as well as by its `/Type`: the descendant a Type 0
    /// font names without `/Type` — pdf.js's `issue7544.pdf` — is judged by the font rows, and
    /// its missing entry is a finding of its own (`doc/adr/2608`).
    /// Table 109 gives `/BaseFont` the type name: a string fails however it reads, a name and an
    /// absent entry do not, and a Type 3 font, whose Table 110 states no `/BaseFont`, is not
    /// judged (ADR 3395).
    #[test]
    fn a_base_font_that_is_no_name_fails() {
        let font = |base_font: &str, subtype: &str| {
            page_with(
                "BT /F1 12 Tf (A) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /{subtype} {base_font} /FirstChar 65 \
                     /LastChar 65 /Widths [500] >>\nendobj\n"
                ),
            )
        };
        for (base_font, subtype, failing) in [
            ("/BaseFont <feff0041>", "TrueType", 1),
            ("/BaseFont 12", "Type1", 1),
            ("/BaseFont /Arial", "TrueType", 0),
            ("", "Type1", 0),
            ("/BaseFont (A)", "Type3", 0),
        ] {
            let found = findings(&font(base_font, subtype), super::base_font_is_a_name);
            assert_eq!(found.len(), failing, "{base_font} on {subtype}: {found:?}");
        }
    }

    #[test]
    fn a_font_its_position_names_is_judged_whatever_its_type_says() {
        let descendant = |ty: &str| {
            page_with(
                "BT /F1 12 Tf <0001> Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /A /Encoding /Identity-H \
                     /DescendantFonts [6 0 R] >>\nendobj\n\
                     6 0 obj\n<< {ty} /Subtype /CIDFontType2 /BaseFont /A \
                     /FontDescriptor 7 0 R >>\nendobj\n\
                     7 0 obj\n<< /Type /FontDescriptor /FontFile2 8 0 R >>\nendobj\n\
                     8 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n"
                ),
            )
        };
        for (ty, typed) in [("/Type /Font", 0), ("", 1), ("/Type /FontDescriptor", 1)] {
            let source = descendant(ty);
            assert_eq!(
                findings(&source, font_dictionary_states_type_font).len(),
                typed,
                "{ty:?}"
            );
            assert_eq!(
                findings(&source, cid_to_gid_map_present).len(),
                1,
                "the descendant stating {ty:?} is still judged as the CIDFont it stands as"
            );
        }

        // A simple font a resource names: indirect, behind a `/Font` subdictionary that is an
        // object of its own, and written directly into the resource dictionary.
        let untyped = "/Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 66 \
                       /Widths [500]";
        let indirect = page_with(
            "BT /F1 12 Tf (AB) Tj ET",
            &format!("5 0 obj\n<< {untyped} >>\nendobj\n"),
        );
        let held = document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /Font 4 0 R >> >>\nendobj\n\
             4 0 obj\n<< /F1 5 0 R /F2 << {untyped} >> >>\nendobj\n\
             5 0 obj\n<< {untyped} >>\nendobj\n"
        ));
        let direct = document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /Font << /F1 << {untyped} >> >> >> >>\nendobj\n"
        ));
        for (source, fonts) in [(&indirect, 1), (&held, 2), (&direct, 1)] {
            assert_eq!(
                findings(source, font_dictionary_states_type_font).len(),
                fonts
            );
            assert_eq!(
                findings(source, widths_array_covers_character_range).len(),
                fonts
            );
        }
        assert_eq!(
            findings(&direct, font_dictionary_states_type_font),
            vec![
                "a font dictionary states no Type entry, which the base standard's font \
                  dictionary tables require to be Font"
                    .to_owned()
            ]
        );

        // The control: a graphics state's `/Font` is an array, and a dictionary only it names is
        // not taken for a font by position.
        let state = document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /ExtGState << /G1 << /Font [4 0 R 12] >> >> >> >>\nendobj\n\
             4 0 obj\n<< {untyped} >>\nendobj\n"
        ));
        assert_eq!(
            findings(&state, font_dictionary_states_type_font),
            [] as [String; 0]
        );
        assert_eq!(
            findings(&state, widths_array_covers_character_range),
            [] as [String; 0]
        );
    }

    /// The population is fonts, not objects: a `CIDFont` written directly into a Type 0 font's
    /// `/DescendantFonts` — pdf.js's `Test-plusminus.pdf` — and a Type 0 font written directly into
    /// a page's `/Font` resource dictionary are both in it, each reported with the object holding
    /// it named (`doc/adr/2413`).
    #[test]
    fn a_font_written_directly_inside_an_object_is_in_the_population() {
        let direct_descendant = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Tahoma /Encoding /Identity-H \
             /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Tahoma \
             /FontDescriptor 3 0 R >>] >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile2 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        let mut found = Findings::default();
        cid_to_gid_map_present(
            &Examination::new(&direct_descendant, Target::Four(Flavour::Plain)),
            &mut found,
        );
        assert_eq!(
            found
                .kept()
                .iter()
                .map(|finding| (finding.place.object, finding.place.name.as_deref()))
                .collect::<Vec<_>>(),
            vec![(
                None,
                Some("CIDToGIDMap, in a font written directly inside object 2 0")
            )],
            "the descendant is reported once, at no object — a converter reads a finding's object \
             as the font to edit — and the Type 0 font holding it is named in words"
        );

        // A whole composite font written into the resource dictionary, its descendant inside it:
        // both are reached, and the page is the object that holds them.
        let in_resources = document(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /Font << /F1 << /Type /Font /Subtype /Type0 /BaseFont /T \
             /Encoding /NotACMap /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 \
             /BaseFont /T /FontDescriptor 4 0 R >>] >> >> >> >>\nendobj\n\
             4 0 obj\n<< /Type /FontDescriptor /FontFile2 5 0 R >>\nendobj\n\
             5 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(findings(&in_resources, cid_to_gid_map_present).len(), 1);
        assert_eq!(
            findings(&in_resources, cmap_embedded_or_predefined).len(),
            1
        );
        assert!(
            super::fonts_naming_an_undefined_cmap(&in_resources, Target::Four(Flavour::Plain))
                .is_empty(),
            "a direct font has no object of its own for a converter to edit, so the converter's \
             list leaves it to the row"
        );

        // The control the walk is held to: the same font as an object of its own is found once,
        // not once as an object and again as a dictionary inside one.
        let indirect = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /FontDescriptor 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /FontFile2 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(findings(&indirect, cid_to_gid_map_present).len(), 1);
    }

    #[test]
    fn an_unlisted_cmap_name_is_reported_and_a_listed_one_is_not() {
        let unlisted = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding /Nonesuch-H >>\nendobj\n",
        );
        assert_eq!(findings(&unlisted, cmap_embedded_or_predefined).len(), 1);

        let listed = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding /Identity-H >>\nendobj\n",
        );
        assert_eq!(
            findings(&listed, cmap_embedded_or_predefined),
            [] as [String; 0]
        );
    }

    /// The owner's answer to Q1043 (`doc/questions/A1043`, ADR 3605): where the two supplements
    /// differ, the verdict on the row carries erratum #77's note whichever way it went, in both
    /// parts and in the text report; where they agree the direction decides nothing and no note
    /// is printed. The failing font's `CIDFont` is a supplement above its `CMap`'s, the passing
    /// one below, so a plant that noted only failures, only passes, or every composite font fails
    /// one of the three.
    #[test]
    fn the_supplement_direction_is_noted_wherever_it_decides_the_row() {
        const ROW: &str = "fonts/cid-system-info-agrees-with-the-cmap";
        let with = |font: u8, cmap: u8| {
            document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding 3 0 R \
                 /DescendantFonts [4 0 R] >>\nendobj\n\
                 3 0 obj\n<< /Type /CMap /Length 0 \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement {cmap} >> >>\n\
                 stream\n\nendstream\nendobj\n\
                 4 0 obj\n<< /Type /Font /Subtype /CIDFontType0 \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement {font} >> >>\n\
                 endobj\n"
            ))
        };
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let judged = |document: &Document| {
                let report = crate::check(document, target);
                let row = report
                    .judgements
                    .iter()
                    .find(|judgement| judgement.id == ROW)
                    .cloned()
                    .expect("the row binds both parts");
                (row, report.render())
            };

            let (above, text) = judged(&with(4, 2));
            assert!(matches!(above.outcome, crate::Outcome::Failed { .. }));
            assert_eq!(
                above.noted,
                [crate::errata::SUPPLEMENT_DIRECTION],
                "{target}"
            );
            let failed = text.split("\nnot checked").next().unwrap_or_default();
            assert!(
                failed.contains(&format!("{ROW} (")) && failed.contains("note on erratum #77"),
                "the rejection says it: {text}"
            );

            let (below, text) = judged(&with(2, 4));
            assert_eq!(below.outcome, crate::Outcome::Met);
            assert_eq!(
                below.noted,
                [crate::errata::SUPPLEMENT_DIRECTION],
                "{target}"
            );
            assert!(
                text.contains("met, under a reading that is noted:")
                    && text.contains("note on erratum #77"),
                "the acceptance says it too: {text}"
            );

            let (equal, text) = judged(&with(3, 3));
            assert_eq!(equal.outcome, crate::Outcome::Met);
            assert!(equal.noted.is_empty(), "{target}");
            assert!(!text.contains("#77"), "{text}");
        }
    }

    #[test]
    fn a_cid_system_info_is_compared_against_an_embedded_and_a_predefined_cmap() {
        let mismatched = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding 3 0 R \
             /DescendantFonts [4 0 R] >>\nendobj\n\
             3 0 obj\n<< /Type /CMap /Length 0 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 2 >> >>\n\
             stream\n\nendstream\nendobj\n\
             4 0 obj\n<< /Type /Font /Subtype /CIDFontType0 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 4 >> >>\nendobj\n",
        );
        let found = findings(&mismatched, cid_system_info_agrees_with_the_cmap);
        assert_eq!(
            found.len(),
            2,
            "the orderings differ and the supplement is above the CMap's: {found:?}"
        );

        // The agreed erratum's direction (pdf-issues #77, ADR 3582): a CIDFont of an earlier
        // supplement than its CMap's is what a producer stating its font's least supplement
        // writes, and it conforms.
        let earlier = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding 3 0 R \
             /DescendantFonts [4 0 R] >>\nendobj\n\
             3 0 obj\n<< /Type /CMap /Length 0 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 4 >> >>\n\
             stream\n\nendstream\nendobj\n\
             4 0 obj\n<< /Type /Font /Subtype /CIDFontType0 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 2 >> >>\nendobj\n",
        );
        assert_eq!(
            findings(&earlier, cid_system_info_agrees_with_the_cmap),
            [] as [String; 0]
        );

        // `EUC-H`'s program states Adobe-Japan1 supplement 1, so a descendant of supplement 2
        // fails on the supplement, and one of another ordering on the ordering.
        let predefined = |ordering: &str, supplement: u8| {
            document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding /EUC-H \
                 /DescendantFonts [3 0 R] >>\nendobj\n\
                 3 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /CIDSystemInfo << /Registry \
                 (Adobe) /Ordering ({ordering}) /Supplement {supplement} >> >>\nendobj\n"
            ))
        };
        assert_eq!(
            findings(
                &predefined("Japan1", 2),
                cid_system_info_agrees_with_the_cmap
            )
            .len(),
            1
        );
        assert_eq!(
            findings(&predefined("GB1", 0), cid_system_info_agrees_with_the_cmap).len(),
            1
        );
        assert_eq!(
            findings(
                &predefined("Japan1", 1),
                cid_system_info_agrees_with_the_cmap
            ),
            [] as [String; 0]
        );
    }

    #[test]
    fn the_truetype_encoding_rules_turn_on_the_symbolic_flag() {
        // Bit position 3 is the Symbolic flag, so 4 is symbolic and 32 (bit 6) is not.
        let symbolic_with_encoding = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /TrueType /FontDescriptor 3 0 R \
             /Encoding /WinAnsiEncoding >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /Flags 4 >>\nendobj\n",
        );
        assert_eq!(
            findings(
                &symbolic_with_encoding,
                symbolic_truetype_states_no_encoding
            )
            .len(),
            1
        );
        assert!(
            findings(
                &symbolic_with_encoding,
                non_symbolic_truetype_uses_a_standard_encoding
            )
            .is_empty(),
            "the non-symbolic rule does not reach a symbolic font"
        );

        let non_symbolic_odd_encoding = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /TrueType /FontDescriptor 3 0 R \
             /Encoding /MacExpertEncoding >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /Flags 32 >>\nendobj\n",
        );
        assert_eq!(
            findings(
                &non_symbolic_odd_encoding,
                non_symbolic_truetype_uses_a_standard_encoding
            )
            .len(),
            1
        );

        let no_flags = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /TrueType /Encoding /MacExpertEncoding >>\nendobj\n",
        );
        assert!(
            findings(&no_flags, non_symbolic_truetype_uses_a_standard_encoding).is_empty(),
            "a font that never said whether it is symbolic is not judged by either rule"
        );
    }

    /// §9.8.2: "The value of the Flags entry in a font descriptor shall be an unsigned 32-bit
    /// integer". `-4` and `2^32 + 4` both carry bit position 3 as an integer's bits, and neither is
    /// such a word, so each is every bit clear: the font is judged non-symbolic, as it is drawn.
    #[test]
    fn a_flags_word_outside_thirty_two_unsigned_bits_is_judged_non_symbolic() {
        for word in ["-4", "4294967300"] {
            let excluded = document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /Font /Subtype /TrueType /FontDescriptor 3 0 R \
                 /Encoding /MacExpertEncoding >>\nendobj\n\
                 3 0 obj\n<< /Type /FontDescriptor /Flags {word} >>\nendobj\n",
            ));
            assert_eq!(
                findings(&excluded, non_symbolic_truetype_uses_a_standard_encoding).len(),
                1,
                "/Flags {word} is no flags word, so the font is non-symbolic"
            );
            assert!(
                findings(&excluded, symbolic_truetype_states_no_encoding).is_empty(),
                "/Flags {word} does not make the font symbolic"
            );
        }
    }

    #[test]
    fn to_unicode_is_asked_of_the_fonts_whose_exemption_can_be_settled() {
        let identity_composite = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding /Identity-H \
             /DescendantFonts [3 0 R] >>\nendobj\n\
             3 0 obj\n<< /Type /Font /Subtype /CIDFontType2 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> >>\n\
             endobj\n",
        );
        assert_eq!(
            findings(&identity_composite, to_unicode_present).len(),
            1,
            "an Identity ordering is not one of the four collections the clause names"
        );

        let japanese = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /Encoding /UniJIS-UCS2-H \
             /DescendantFonts [3 0 R] >>\nendobj\n\
             3 0 obj\n<< /Type /Font /Subtype /CIDFontType0 \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> >>\nendobj\n",
        );
        assert_eq!(findings(&japanese, to_unicode_present), [] as [String; 0]);

        let type1 = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Nonesuch >>\nendobj\n",
        );
        assert!(
            findings(&type1, to_unicode_present).is_empty(),
            "the Adobe Glyph List exemption cannot be settled here, so a Type 1 font is passed \
             over"
        );
    }

    /// A Type 3 font carrying `/ToUnicode` 7 0 R, whose `/Differences` names `A` and `B` as given,
    /// on a page that shows `(AB)` outside any marked-content sequence.
    fn type3_page_mapped(names: &str, to_unicode: &str) -> Document {
        let length = to_unicode.len();
        page_with(
            "BT /F1 12 Tf (AB) Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
                 /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /G 6 0 R >> \
                 /Encoding << /Differences [65 {names}] >> /FirstChar 65 /LastChar 66 \
                 /Widths [750 750] /ToUnicode 7 0 R >>\nendobj\n\
                 6 0 obj\n<< /Length 15 >>\nstream\n750 0 d0 0 0 m\nendstream\nendobj\n\
                 7 0 obj\n<< /Length {length} >>\nstream\n{to_unicode}\nendstream\nendobj\n"
            ),
        )
    }

    /// ISO 32000-2 §9.10.3: a `beginbfrange` destination's last byte "shall not be incremented
    /// past 255; otherwise, the result of mapping is undefined", so the span `<41> <42> <00FF>`
    /// maps code 65 to U+00FF and code 66 to nothing (ADR 8799). Shown, code 66 is a referenced
    /// code the map gives no Unicode value, which ISO 19005-2 section 6.2.11.7.2 answers once,
    /// through the row asking that every shown code be mapped; the row about the values a map
    /// states has none to judge for it (`doc/questions/A2586`).
    #[test]
    fn a_shown_code_carried_past_its_destinations_last_byte_is_mapped_to_nothing() {
        let carried = type3_page_mapped("/C65 /C66", "1 beginbfrange <41> <42> <00FF> endbfrange");
        assert_eq!(
            findings(&carried, to_unicode_maps_every_shown_code),
            ["code 66 is shown with a Type3 font whose ToUnicode CMap maps it to no Unicode value"]
        );
        assert_eq!(
            findings(&carried, to_unicode_values_are_usable),
            [] as [String; 0]
        );
    }

    /// ISO 32000-2 §9.4.3: a Type 3 font's codes are its string's bytes, so the two rows that ask
    /// about a shown code through the map reach it without a program (ADRs 5855, 5858); both
    /// passed over every Type 3 font while they asked `LoadedFont`, which refuses one.
    #[test]
    fn a_type3_fonts_shown_codes_are_read_without_a_program() {
        let silent = type3_page_mapped("/C65 /C66", "1 beginbfchar <41> <0041> endbfchar");
        assert_eq!(
            findings(&silent, to_unicode_maps_every_shown_code),
            ["code 66 is shown with a Type3 font whose ToUnicode CMap maps it to no Unicode value"]
        );
        let whole = type3_page_mapped(
            "/C65 /C66",
            "2 beginbfchar <41> <0041> <42> <0042> endbfchar",
        );
        assert_eq!(
            findings(&whole, to_unicode_maps_every_shown_code),
            [] as [String; 0]
        );
        let private = type3_page_mapped(
            "/C65 /C66",
            "2 beginbfchar <41> <0041> <42> <E000> endbfchar",
        );
        assert_eq!(
            findings(&private, actual_text_covers_private_use_characters),
            [
                "code 66 is shown and maps to U+E000, which is in the Unicode Private Use Area, \
                 and no ActualText entry covers the text it was shown in"
            ]
        );
    }

    /// A page whose Type 3 font maps its two codes by `own`, based through `/UseCMap` on `base`.
    fn type3_page_mapped_over(own: &str, base: &str) -> Document {
        let mapped = format!(
            "{own}\nendstream\nendobj\n8 0 obj\n<< /Length {} >>\nstream\n{base}",
            base.len()
        );
        let length = own.len();
        page_with(
            "BT /F1 12 Tf (AB) Tj ET",
            &format!(
                "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
                 /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /G 6 0 R >> \
                 /Encoding << /Differences [65 /C65 /C66] >> /FirstChar 65 /LastChar 66 \
                 /Widths [750 750] /ToUnicode 7 0 R >>\nendobj\n\
                 6 0 obj\n<< /Length 15 >>\nstream\n750 0 d0 0 0 m\nendstream\nendobj\n\
                 7 0 obj\n<< /UseCMap 8 0 R /Length {length} >>\nstream\n{mapped}\nendstream\n\
                 endobj\n"
            ),
        )
    }

    /// ISO 32000-2 §9.10.3 and Table 118: a `/ToUnicode` based on another holds only what differs,
    /// so each row about what the map says is asked of the two together (ADR 10099).
    #[test]
    fn the_rows_about_a_map_read_the_map_it_is_based_on() {
        let whole = type3_page_mapped_over(
            "1 beginbfchar <41> <0041> endbfchar",
            "1 beginbfchar <42> <0042> endbfchar",
        );
        let nothing = [] as [String; 0];
        assert_eq!(findings(&whole, to_unicode_maps_every_shown_code), nothing);
        for (forbidden, row) in [
            (
                "0000",
                to_unicode_values_are_usable as fn(&Examination<'_>, &mut Findings),
            ),
            ("E000", actual_text_covers_private_use_characters),
        ] {
            let stated = format!("1 beginbfchar <42> <{forbidden}> endbfchar");
            let stands = type3_page_mapped_over("1 beginbfchar <41> <0041> endbfchar", &stated);
            assert_eq!(findings(&stands, row).len(), 1, "{forbidden}");
            let replaced =
                type3_page_mapped_over("2 beginbfchar <41> <0041> <42> <0042> endbfchar", &stated);
            assert_eq!(findings(&replaced, row), nothing, "{forbidden}");
        }
    }

    /// A map past this reader's bound is not read whole, so no code is called unmapped by it; the
    /// report's cut says that the file was not (ADR 10100).
    #[test]
    fn a_map_this_reader_stopped_reading_calls_no_code_unmapped() {
        let mut map = String::from("65537 beginbfchar\n");
        for code in 65_536..131_072 {
            let _ = writeln!(map, "<{code:08X}> <0058>");
        }
        map.push_str("<41> <0041>\n<42> <0042>\nendbfchar");
        let document = type3_page_mapped("/C65 /C66", &map);
        assert_eq!(
            findings(&document, to_unicode_maps_every_shown_code),
            [] as [String; 0]
        );
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert!(cuts.contains(&"font/to-unicode-singles"), "{cuts:?}");
    }

    /// ISO 19005-2 section 6.2.11.7.2 over ISO 32000-1 section 9.10.2 and Table 112: a Type 3 font's
    /// `/Differences` is its complete encoding, so a `/BaseEncoding /WinAnsiEncoding` beside one
    /// does not make it a font that uses the predefined encoding, and a shown glyph named outside
    /// both lists leaves it owing a map — `029016`'s shape (ADR 5885).
    #[test]
    fn a_type3_font_over_a_predefined_base_is_judged_by_the_names_it_shows() {
        for (name, expected) in [("C65", 1), ("A", 0)] {
            let source = page_with(
                "BT /F1 12 Tf (A) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
                     /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /{name} 6 0 R >> \
                     /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /{name}] >> \
                     /FirstChar 65 /LastChar 65 /Widths [750] >>\nendobj\n\
                     6 0 obj\n<< /Length 15 >>\nstream\n750 0 d0 0 0 m\nendstream\nendobj\n"
                ),
            );
            assert_eq!(
                findings(&source, to_unicode_present).len(),
                expected,
                "a Type 3 font showing /{name}"
            );
        }
    }

    /// ISO 19005-2 section 6.2.11.7.2: the `ToUnicode` a font outside the exemptions carries maps
    /// the codes of at least every referenced glyph, so a code the page shows and the map
    /// states nothing about is reported, however much else the map states (ADR 5855).
    #[test]
    fn a_to_unicode_cmap_maps_every_code_the_page_shows() {
        fn composite(ordering: &str, mapped: &str) -> Document {
            let map = format!(
                "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
                 {count} beginbfchar\n{mapped}endbfchar\n",
                count = mapped.lines().count()
            );
            page_with(
                "BT /F1 12 Tf <00410042> Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
                     /DescendantFonts [7 0 R] /ToUnicode 6 0 R >>\nendobj\n\
                     6 0 obj\n<< /Length {} >>\nstream\n{map}\nendstream\nendobj\n\
                     7 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /F /CIDSystemInfo \
                     << /Registry (Adobe) /Ordering ({ordering}) /Supplement 0 >> >>\nendobj\n",
                    map.len()
                ),
            )
        }
        let short = composite("Identity", "<0041> <0041>\n");
        let found = findings(&short, to_unicode_maps_every_shown_code);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("66"), "{found:?}");
        let whole = composite("Identity", "<0041> <0041>\n<0042> <0042>\n");
        assert_eq!(
            findings(&whole, to_unicode_maps_every_shown_code),
            Vec::<String>::new()
        );
        assert_eq!(
            findings(
                &composite("Japan1", "<0041> <0041>\n"),
                to_unicode_maps_every_shown_code
            ),
            Vec::<String>::new(),
            "a font the clause exempts owes no map, so a partial one owes nothing either"
        );
    }

    #[test]
    fn a_cmap_whose_two_write_modes_disagree_is_reported() {
        /// A `CMap` stream whose program states `wmode` and whose dictionary states `stated`.
        fn cmap(stated: i64, wmode: u8) -> Document {
            let program = format!("/CMapName /Test def\n/WMode {wmode} def\n");
            let length = program.len();
            document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /CMap /CMapName /Test /WMode {stated} /Length {length} >>\n\
                 stream\n{program}\nendstream\nendobj\n"
            ))
        }

        assert_eq!(
            findings(&cmap(1, 0), embedded_cmap_states_its_own_write_mode).len(),
            1
        );
        assert_eq!(
            findings(&cmap(0, 1), embedded_cmap_states_its_own_write_mode).len(),
            1
        );
        assert_eq!(
            findings(&cmap(1, 1), embedded_cmap_states_its_own_write_mode),
            [] as [String; 0]
        );

        // ISO 32000-2 §9.7.5.3, Table 118: `/WMode` defaults to 0, so a program that states
        // none states 0 and a dictionary that states none agrees with it.
        let silent = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /CMap /CMapName /Test /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        assert_eq!(
            findings(&silent, embedded_cmap_states_its_own_write_mode),
            [] as [String; 0]
        );
    }

    #[test]
    fn a_glyph_procedures_width_is_the_first_operand_of_its_first_operator() {
        assert_eq!(
            glyph_procedure_width(b"750 0 d0\n"),
            ProcedureWidth::Stated("d0", 750.0)
        );
        assert_eq!(
            glyph_procedure_width(b"1000 0 0 0 750 750 d1\n0 0 750 750 re\nf\n"),
            ProcedureWidth::Stated("d1", 1000.0)
        );
        assert_eq!(
            glyph_procedure_width(b"0 0 750 750 re f"),
            ProcedureWidth::Unstated,
            "Table 110 has the first operator be d0 or d1"
        );
        assert_eq!(
            glyph_procedure_width(b"d0"),
            ProcedureWidth::Unstated,
            "d0 states two operands"
        );
    }

    /// A one-page document drawing `a` and `b` in a Type 3 font whose glyphs are `wide` wide.
    fn type3_page(widths: &str, wide: u32) -> Document {
        type3_page_naming(widths, wide, "/square /triangle")
    }

    /// [`type3_page`] with the encoding naming codes 97 and 98 by `names`.
    fn type3_page_naming(widths: &str, wide: u32, names: &str) -> Document {
        let procedure = format!("{wide} 0 0 0 750 750 d1\n0 0 750 750 re\nf");
        let length = procedure.len();
        let content = "BT /F1 12 Tf (ab) Tj ET";
        let content_length = content.len();
        document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {content_length} >>\nstream\n{content}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 6 0 R /Encoding 7 0 R \
             /FirstChar 97 /LastChar 98 /Widths {widths} >>\nendobj\n\
             6 0 obj\n<< /square 8 0 R /triangle 8 0 R >>\nendobj\n\
             7 0 obj\n<< /Type /Encoding /Differences [97 {names}] >>\nendobj\n\
             8 0 obj\n<< /Length {length} >>\nstream\n{procedure}\nendstream\nendobj\n"
        ))
    }

    #[test]
    fn a_type3_code_its_encoding_names_notdef_is_a_notdef_reference() {
        // ISO 19005-2 section 6.2.11.8 forbids a text-showing operator referencing the .notdef
        // glyph. A Type 3 font reaches its glyphs by name (ISO 32000-2 §9.6.4), so the page's
        // `b` — named `/triangle` above — is one once the encoding names it `/.notdef` instead.
        assert!(
            findings(&type3_page("[1000 1000]", 1000), no_notdef_glyph_shown).is_empty(),
            "the control: neither code is named .notdef"
        );
        let found = findings(
            &type3_page_naming("[1000 1000]", 1000, "/square /.notdef"),
            no_notdef_glyph_shown,
        );
        assert_eq!(found.len(), 1, "code 98 alone: {found:?}");
    }

    #[test]
    fn a_type3_code_its_font_describes_no_glyph_for_is_a_glyph_the_font_does_not_define() {
        use super::embedded_programs_define_every_glyph_shown;
        // ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 require an embedded
        // font to define every glyph referenced for rendering; a Type 3 font's definitions are
        // its `/CharProcs` streams, reached by the encoding's names (ISO 32000-2 §9.6.4). The page
        // shows codes 97 and 98.
        assert!(
            findings(
                &type3_page("[1000 1000]", 1000),
                embedded_programs_define_every_glyph_shown
            )
            .is_empty(),
            "the control: both codes are named and described"
        );
        // Code 98 named by no `/Differences` entry, and no `/BaseEncoding` names it either.
        let found = findings(
            &type3_page_naming("[1000 1000]", 1000, "/square"),
            embedded_programs_define_every_glyph_shown,
        );
        assert_eq!(found.len(), 1, "code 98 alone: {found:?}");
        assert!(found[0].contains("code 98"), "{found:?}");
        assert!(found[0].contains("names no glyph"), "{found:?}");
        // Code 98 named `/circle`, which `/CharProcs` holds no key for: step b) paints nothing.
        let found = findings(
            &type3_page_naming("[1000 1000]", 1000, "/square /circle"),
            embedded_programs_define_every_glyph_shown,
        );
        assert_eq!(found.len(), 1, "code 98 alone: {found:?}");
        assert!(found[0].contains("/circle"), "{found:?}");
    }

    /// ISO 32000-2 §9.6.4's step a) looks a code up in the font's Encoding entry "as described in
    /// 9.6.5", and Table 112's `/BaseEncoding` names the encoding a dictionary's `/Differences`
    /// amend; pdf.js's `issue19532` is this font, an empty array over `/WinAnsiEncoding`. A named
    /// encoding is §9.6.5.1's other form. Without either, a Type 3 font has no base at all.
    #[test]
    fn a_type3_code_its_base_encoding_names_reaches_that_glyph() {
        use super::embedded_programs_define_every_glyph_shown;
        let page = |encoding: &str| {
            let procedure = "1000 0 0 0 750 750 d1\n0 0 750 750 re\nf";
            let length = procedure.len();
            let content = "BT /F1 12 Tf (ab) Tj ET";
            let content_length = content.len();
            document(&format!(
                "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                 3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
                 /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
                 4 0 obj\n<< /Length {content_length} >>\nstream\n{content}\nendstream\nendobj\n\
                 5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
                 /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 6 0 R /b 6 0 R >> \
                 /Encoding {encoding} /FirstChar 97 /LastChar 98 /Widths [1000 1000] >>\nendobj\n\
                 6 0 obj\n<< /Length {length} >>\nstream\n{procedure}\nendstream\nendobj\n"
            ))
        };
        for encoding in [
            "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [] >>",
            "<< /Type /Encoding /BaseEncoding /MacRomanEncoding >>",
            "/WinAnsiEncoding",
        ] {
            let found = findings(&page(encoding), embedded_programs_define_every_glyph_shown);
            assert!(found.is_empty(), "{encoding}: {found:?}");
        }
        // The control: no base, so the empty array names neither code.
        let found = findings(
            &page("<< /Type /Encoding /Differences [] >>"),
            embedded_programs_define_every_glyph_shown,
        );
        assert_eq!(found.len(), 2, "{found:?}");
        // A difference still replaces what the base names at its code.
        let found = findings(
            &page("<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [98 /c] >>"),
            embedded_programs_define_every_glyph_shown,
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("/c,"), "{found:?}");
    }

    /// A one-page document showing the CIDs `shown` in an `Identity-H` font over a
    /// `CIDFontType2` whose program is Liberation Sans and whose `/CIDToGIDMap` stream sends CID
    /// 0 to glyph `cid_zero_glyph`, CID 36 to glyph 36 (`A`), and CIDs 1 to 35 to glyph 0. The
    /// stream ends at CID 36, so a CID past it has no glyph of its own.
    fn cid_page(shown: &[u16], cid_zero_glyph: u16) -> Document {
        cid_page_sending_36_to(shown, cid_zero_glyph, 36)
    }

    /// [`cid_page`] with CID 36 mapped to `cid_36_glyph` rather than to glyph 36, A.
    fn cid_page_sending_36_to(shown: &[u16], cid_zero_glyph: u16, cid_36_glyph: u16) -> Document {
        numbered_from_one(&cid_objects(shown, cid_zero_glyph, cid_36_glyph))
    }

    /// [`cid_page_sending_36_to`]'s objects, its font descriptor being object 8.
    fn cid_objects(shown: &[u16], cid_zero_glyph: u16, cid_36_glyph: u16) -> Vec<Vec<u8>> {
        const LIBERATION_SANS: &[u8] =
            include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");
        let codes = shown.iter().fold(String::new(), |mut codes, cid| {
            let _ = write!(codes, "{cid:04X}");
            codes
        });
        let content = format!("BT /F1 12 Tf 10 100 Td <{codes}> Tj ET");
        let map: Vec<u8> = (0..=36_u16)
            .flat_map(|cid| {
                match cid {
                    0 => cid_zero_glyph,
                    36 => cid_36_glyph,
                    _ => 0,
                }
                .to_be_bytes()
            })
            .collect();
        vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
              /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            [
                format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                content.as_bytes(),
                b"\nendstream",
            ]
            .concat(),
            b"<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
              /DescendantFonts [6 0 R] >>"
                .to_vec(),
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo \
              << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
              /DW 1000 /CIDToGIDMap 7 0 R >>"
                .to_vec(),
            [
                format!("<< /Length {} >>\nstream\n", map.len()).as_bytes(),
                &map,
                b"\nendstream",
            ]
            .concat(),
            b"<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox [-543 -303 \
              1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
              /FontFile2 9 0 R >>"
                .to_vec(),
            [
                format!("<< /Length {} >>\nstream\n", LIBERATION_SANS.len()).as_bytes(),
                LIBERATION_SANS,
                b"\nendstream",
            ]
            .concat(),
        ]
    }

    /// [`cid_page_sending_36_to`] showing CID 36, its descriptor stating a `/CIDSet` that marks
    /// the CIDs `marked` (Table 124: bits indexed by CID, the high-order bit of the first byte
    /// being CID 0).
    fn cid_page_marking(cid_36_glyph: u16, marked: impl IntoIterator<Item = u16>) -> Document {
        let mut bits = [0u8; 5];
        for cid in marked {
            let at = usize::from(cid / 8);
            if let Some(byte) = bits.get_mut(at) {
                *byte |= 0x80 >> (cid % 8);
            }
        }
        let mut objects = cid_objects(&[36], 1, cid_36_glyph);
        if let Some(descriptor) = objects.get_mut(7) {
            *descriptor = b"<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox \
              [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
              /StemV 80 /FontFile2 9 0 R /CIDSet 10 0 R >>"
                .to_vec();
        }
        objects.push(
            [
                b"<< /Length 5 >>\nstream\n".as_slice(),
                &bits,
                b"\nendstream",
            ]
            .concat(),
        );
        numbered_from_one(&objects)
    }

    /// Section 6.2.11.4.2's `/CIDSet` judged under a `/CIDToGIDMap` stream (`doc/adr/3255`).
    ///
    /// [`cid_page`]'s stream gives each of CIDs 0 to 36 a glyph index the program holds — 1,
    /// glyph 0 thirty-five times, and 36 — so all thirty-seven are present, glyph 0 included:
    /// Table 115 sets no index apart, and §9.7.6.3's one absence under a stream is a CID the
    /// stream does not reach. A CID the stream sends past the program's last glyph is absent.
    #[test]
    fn a_cidset_under_a_map_stream_marks_every_cid_the_stream_gives_a_glyph() {
        use super::cidset_lists_every_cid_in_the_program;
        use pdf_font::shown::present_under_a_map_stream;
        let rule = cidset_lists_every_cid_in_the_program;
        assert_eq!(
            findings(&cid_page_marking(36, 0..=36), rule),
            Vec::<String>::new()
        );
        let found = findings(&cid_page_marking(36, [0, 36]), rule);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("leaves 35 of the font program's CIDs unmarked, including CID 1"),
            "{found:?}"
        );
        // `maxp` states 681 glyphs, so glyph 60 000 is no glyph and CID 36 is not present.
        assert_eq!(
            findings(&cid_page_marking(60_000, 0..=35), rule),
            Vec::<String>::new()
        );
        let found = findings(&cid_page_marking(36, 0..=35), rule);
        assert!(found[0].contains("including CID 36"), "{found:?}");

        // A last odd byte holds no whole index.
        assert_eq!(
            present_under_a_map_stream(&[0, 1, 0, 9, 0], &[0, 1, 2]),
            vec![0]
        );
    }

    /// Section 6.2.11.4.2's other direction: a set *identifies* the CIDs present, so a bit for a
    /// CID the program does not hold fails it (`doc/adr/3265`). [`cid_page`]'s stream reaches
    /// CIDs 0 to 36 and no further, so CIDs 37 to 39 are absent; and where CID 36 is sent to
    /// glyph 60 000, which `maxp`'s 681 glyphs do not reach, CID 36 is absent too.
    #[test]
    fn a_cidset_marking_a_cid_the_program_does_not_hold_fails() {
        use super::cidset_lists_every_cid_in_the_program;
        use pdf_font::shown::marked_but_absent;
        let rule = cidset_lists_every_cid_in_the_program;
        let found = findings(&cid_page_marking(60_000, 0..=36), rule);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("marks 1 CIDs the font program does not hold, including CID 36"),
            "{found:?}"
        );
        let found = findings(&cid_page_marking(36, 0..=39), rule);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("marks 3 CIDs the font program does not hold, including CID 37"),
            "{found:?}"
        );
        // Both directions at once are two findings at the one site.
        assert_eq!(findings(&cid_page_marking(60_000, [0, 37]), rule).len(), 2);

        // High-order bit first (Table 124); a bit past CID 65 535 is not read.
        assert_eq!(marked_but_absent(&[0b1010_0000], &[0]), vec![2]);
        let mut wide = vec![0_u8; 8_193];
        wide[8_192] = 0x80;
        assert_eq!(marked_but_absent(&wide, &[]), Vec::<u16>::new());
    }

    /// A file holding `objects` as objects 1, 2, …, with object 1 its catalog.
    fn numbered_from_one(objects: &[Vec<u8>]) -> Document {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(object);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_at = out.len();
        let size = offsets.len().saturating_add(1);
        let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(table, "{offset:010} 00000 n ");
        }
        let _ = write!(
            table,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        out.extend_from_slice(table.as_bytes());
        Document::open(out).expect("the fixture is a valid PDF")
    }

    /// `AIAA-2005-6173-712`'s shape after conversion: two nonsymbolic TrueType fonts share one
    /// embedded Liberation Sans, one under `/WinAnsiEncoding` and one whose `/Differences` sends
    /// code 45 to `/minus`. ISO 32000-2 §9.6.5.4 maps each font's code through its own encoding,
    /// the Adobe Glyph List and the (3, 1) subtable, so code 45 is `hyphen` (682 units of 2048,
    /// 333) in the first and `minus` (1196 units, 584) in the second, and each dictionary states
    /// its own. Both agree with the program; a dictionary stating the other font's width does not
    /// (`doc/adr/2683`).
    #[test]
    fn one_program_under_two_encodings_is_judged_by_each_fonts_own_encoding() {
        use super::widths_agree_with_the_program;
        const LIBERATION_SANS: &[u8] =
            include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");
        let judged = |hyphen: u32, minus: u32| {
            let content = b"BT /F1 12 Tf 10 100 Td (-) Tj /F2 12 Tf (-) Tj ET";
            let font = |encoding: &str, width: u32| {
                format!(
                    "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 45 \
                     /LastChar 45 /Widths [{width}] /Encoding {encoding} /FontDescriptor 7 0 R >>"
                )
                .into_bytes()
            };
            let objects: Vec<Vec<u8>> = vec![
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
                  /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 4 0 R >>"
                    .to_vec(),
                [
                    format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                    content,
                    b"\nendstream",
                ]
                .concat(),
                font("/WinAnsiEncoding", hyphen),
                font(
                    "<< /BaseEncoding /WinAnsiEncoding /Differences [45 /minus] >>",
                    minus,
                ),
                b"<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 /FontBBox [-203 -303 \
                  1050 910] /ItalicAngle 0 /Ascent 740 /Descent -212 /CapHeight 688 /StemV 80 \
                  /FontFile2 8 0 R >>"
                    .to_vec(),
                [
                    format!("<< /Length {} >>\nstream\n", LIBERATION_SANS.len()).as_bytes(),
                    LIBERATION_SANS,
                    b"\nendstream",
                ]
                .concat(),
            ];
            findings(&numbered_from_one(&objects), widths_agree_with_the_program)
        };
        assert_eq!(
            judged(333, 584),
            Vec::<String>::new(),
            "each by its own encoding"
        );
        let crossed = judged(584, 333);
        assert_eq!(crossed.len(), 2, "{crossed:?}");
    }

    /// ISO 19005-2 section 6.2.11.5 holds a dictionary's width to the program's, and a Type 2
    /// charstring that omits its width states one: the Private DICT's `defaultWidthX`, 0 by
    /// Technical Note #5176's Table 23 where the DICT is silent (Technical Note #5177 section 3.1;
    /// ADR 3185). The program is a bare CFF of two glyphs, each `endchar` alone, under a Private
    /// DICT stating only `nominalWidthX` 100; code 65 reaches `space`, glyph 1 of the predefined
    /// `ISOAdobe` charset. `/Widths [0]` agrees with it; `/Widths [278]` is named, where reading the
    /// omitted width as no width had passed both.
    #[test]
    fn a_charstring_omitting_its_width_states_the_default_width() {
        use super::widths_agree_with_the_program;
        /// Header; Name INDEX `F`; a Top DICT of `CharStrings` 36 and `Private` 6 at 44; empty
        /// String and Global Subr INDEXes; `CharStrings` `[endchar] [endchar]`; Private DICT
        /// `100 nominalWidthX`.
        const OMITTING: &[u8] = &[
            0x01, 0x00, 0x04, 0x04, 0x00, 0x01, 0x01, 0x01, 0x02, 0x46, 0x00, 0x01, 0x01, 0x01,
            0x12, 0x1d, 0x00, 0x00, 0x00, 0x24, 0x11, 0x1d, 0x00, 0x00, 0x00, 0x06, 0x1d, 0x00,
            0x00, 0x00, 0x2c, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x01, 0x01, 0x02, 0x03,
            0x0e, 0x0e, 0x1d, 0x00, 0x00, 0x00, 0x64, 0x15,
        ];
        fn judged(width: u32) -> Vec<String> {
            let content = b"BT /F1 12 Tf 10 100 Td (A) Tj ET";
            let objects: Vec<Vec<u8>> = vec![
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
                  /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                    .to_vec(),
                [
                    format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                    content,
                    b"\nendstream",
                ]
                .concat(),
                format!(
                    "<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+F /FirstChar 65 \
                     /LastChar 65 /Widths [{width}] /Encoding << /Differences [65 /space] >> \
                     /FontDescriptor 6 0 R >>"
                )
                .into_bytes(),
                b"<< /Type /FontDescriptor /FontName /ABCDEF+F /Flags 32 /FontBBox [0 0 0 0] \
                  /ItalicAngle 0 /Ascent 0 /Descent 0 /CapHeight 0 /StemV 80 /FontFile3 7 0 R >>"
                    .to_vec(),
                [
                    format!(
                        "<< /Subtype /Type1C /Length {} >>\nstream\n",
                        OMITTING.len()
                    )
                    .as_bytes(),
                    OMITTING,
                    b"\nendstream",
                ]
                .concat(),
            ];
            findings(&numbered_from_one(&objects), widths_agree_with_the_program)
        }
        assert_eq!(judged(0), Vec::<String>::new(), "the program's own 0");
        let named = judged(278);
        assert_eq!(named.len(), 1, "{named:?}");
    }

    #[test]
    fn a_cid_mapped_past_the_programs_last_glyph_names_no_glyph_the_program_defines() {
        // ISO 19005-2 section 6.2.11.4.1 requires embedded fonts to define every glyph referenced
        // for rendering, and a glyph index is a position in the program: Liberation Sans's
        // `maxp` states 681 glyphs, so a `/CIDToGIDMap` sending CID 36 to glyph 60 000 names
        // none (ISO 32000-2 §9.7.4.2), however a reader draws it.
        use super::{embedded_programs_define_every_glyph_shown, widths_agree_with_the_program};
        assert!(
            findings(
                &cid_page(&[36], 1),
                embedded_programs_define_every_glyph_shown
            )
            .is_empty(),
            "the control: CID 36 reaches A, glyph 36"
        );
        let past = findings(
            &cid_page_sending_36_to(&[36], 1, 60_000),
            embedded_programs_define_every_glyph_shown,
        );
        assert_eq!(past.len(), 1, "{past:?}");
        assert!(past[0].contains("defines no glyph"), "{past:?}");
        // §9.7.6.3 gives the code CID 0's glyph, which is what section 6.2.11.8 calls a reference
        // to `.notdef`; section 6.2.11.5 has no width of the program's to compare.
        let past = cid_page_sending_36_to(&[36], 1, 60_000);
        let notdef = findings(&past, no_notdef_glyph_shown);
        assert_eq!(notdef.len(), 1, "{notdef:?}");
        assert!(notdef[0].contains("selects CID 0"), "{notdef:?}");
        assert_eq!(
            findings(&past, widths_agree_with_the_program),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_shown_cid_0_is_a_notdef_reference_whatever_glyph_the_map_sends_it_to() {
        // ISO 32000-2 §9.7.4.2 makes CID 0 the CIDFont's analogue of `.notdef`, so ISO 19005-2
        // section 6.2.11.8 fails a page that shows it even where the map sends it to glyph 1 —
        // the shape of a copy of glyph 0 given to CID 0 (ADR 2557, ADR 2582).
        assert!(
            findings(&cid_page(&[36], 1), no_notdef_glyph_shown).is_empty(),
            "the control: CID 36 reaches A"
        );
        let found = findings(&cid_page(&[0, 36], 1), no_notdef_glyph_shown);
        assert_eq!(found.len(), 1, "code 0 alone: {found:?}");
        assert!(found[0].contains("selects CID 0"), "{found:?}");
        // On glyph 0 as well, the code is one reference and one finding.
        assert_eq!(
            findings(&cid_page(&[0, 36], 0), no_notdef_glyph_shown).len(),
            1
        );
        // A CID on glyph 0 that is not CID 0 is still a reference, by its glyph.
        let by_glyph = findings(&cid_page(&[1, 36], 1), no_notdef_glyph_shown);
        assert_eq!(by_glyph.len(), 1, "{by_glyph:?}");
        assert!(by_glyph[0].contains(".notdef glyph"), "{by_glyph:?}");
        // §9.7.6.3: CID 40 has no glyph in a map that ends at 36, and Identity-H states no notdef
        // mapping, so the glyph for CID 0 is substituted: CID 0 is what the code selects.
        let fallback = findings(&cid_page(&[40], 1), no_notdef_glyph_shown);
        assert_eq!(fallback.len(), 1, "{fallback:?}");
        assert!(fallback[0].contains("selects CID 0"), "{fallback:?}");
    }

    /// ISO 19005-2 section 5.1: ISO 32000-1's Table 113 binds a part 2 file, so the Type 3 width
    /// row is held at part 2 as at part 4 (ADR 5856). The witness is `6-3-6-t01-fail-a`, whose
    /// `/Widths [0 0]` disagree with its procedures' `1000` and `800`.
    #[test]
    fn the_type3_width_row_binds_both_parts() {
        let row = REQUIREMENTS
            .iter()
            .find(|row| row.id == "fonts/type3-glyph-procedures-state-their-width")
            .expect("the row is in the table");
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            assert!(row.binds(target), "{target:?}");
        }
    }

    #[test]
    fn a_type3_glyphs_two_stated_widths_are_compared_in_text_space() {
        assert_eq!(
            findings(
                &type3_page("[1000 1000]", 1000),
                type3_glyph_procedures_state_their_width
            ),
            [] as [String; 0]
        );

        let found = findings(
            &type3_page("[0 0]", 1000),
            type3_glyph_procedures_state_their_width,
        );
        assert_eq!(found.len(), 2, "both glyphs disagree: {found:?}");

        // The FontMatrix maps glyph space to text space, and the tolerance is a thousandth of a
        // text-space unit — so with the usual 0.001 matrix a difference of one glyph unit is
        // exactly at the limit and is not a failure.
        assert_eq!(
            findings(
                &type3_page("[1000 1000]", 1001),
                type3_glyph_procedures_state_their_width
            ),
            [] as [String; 0]
        );
    }

    #[test]
    fn a_differences_name_outside_the_adobe_glyph_list_is_reported() {
        /// A non-symbolic `TrueType` font whose `/Differences` names one glyph.
        fn with(name: &str) -> Document {
            document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /Font /Subtype /TrueType /FontDescriptor 3 0 R \
                 /Encoding << /BaseEncoding /WinAnsiEncoding \
                 /Differences [96 /{name}] >> >>\nendobj\n\
                 3 0 obj\n<< /Type /FontDescriptor /Flags 32 >>\nendobj\n"
            ))
        }

        assert_eq!(
            findings(
                &with("grav"),
                non_symbolic_truetype_differences_are_listed_names
            )
            .len(),
            1
        );
        assert_eq!(
            findings(
                &with("grave"),
                non_symbolic_truetype_differences_are_listed_names
            ),
            [] as [String; 0]
        );
        // The clause asks for a row of the 2002 list, and the list's specification derives a
        // value for these without listing them (`doc/adr/2540`): `issue6961`'s fonts write the
        // first shape.
        for derived in ["uni0042", "u1F600", "f_f_i", "grave.sc"] {
            assert_eq!(
                findings(
                    &with(derived),
                    non_symbolic_truetype_differences_are_listed_names
                )
                .len(),
                1,
                "/{derived} is no row of the list"
            );
        }
        assert!(
            findings(
                &with("dalethatafpatah"),
                non_symbolic_truetype_differences_are_listed_names
            )
            .is_empty(),
            "a row standing for two characters is a row"
        );

        let symbolic = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /TrueType /FontDescriptor 3 0 R \
             /Encoding << /Differences [96 /grav] >> >>\nendobj\n\
             3 0 obj\n<< /Type /FontDescriptor /Flags 4 >>\nendobj\n",
        );
        assert!(
            findings(
                &symbolic,
                non_symbolic_truetype_differences_are_listed_names
            )
            .is_empty(),
            "the clause's subject is the non-symbolic fonts"
        );
    }

    #[test]
    fn the_three_placeholder_unicode_values_are_reported_and_others_are_not() {
        /// A font whose `/ToUnicode` maps code 65 to `value`, written as UTF-16BE hex.
        fn mapping(value: &str) -> Document {
            let program = format!("1 beginbfchar\n<41> <{value}>\nendbfchar\n");
            let length = program.len();
            document(&format!(
                "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
                 2 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Test \
                 /ToUnicode 3 0 R >>\nendobj\n\
                 3 0 obj\n<< /Length {length} >>\nstream\n{program}\nendstream\nendobj\n"
            ))
        }

        for placeholder in ["0000", "feff", "fffe"] {
            assert_eq!(
                findings(&mapping(placeholder), to_unicode_values_are_usable).len(),
                1,
                "U+{placeholder} is one of the three the clause names"
            );
        }
        assert_eq!(
            findings(&mapping("0041"), to_unicode_values_are_usable),
            [] as [String; 0]
        );
    }

    /// A `bfrange` states its values by arithmetic, so the rule is judged by arithmetic: the
    /// span below runs U+FEFD, U+FEFE, U+FEFF, and only the third is one the clause forbids.
    #[test]
    fn a_span_that_runs_over_a_forbidden_value_is_reported_at_the_code_that_reaches_it() {
        let program = "1 beginbfrange\n<10> <20> <fefd>\nendbfrange\n";
        let length = program.len();
        let subject = document(&format!(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Test /ToUnicode 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Length {length} >>\nstream\n{program}\nendstream\nendobj\n"
        ));
        let found = findings(&subject, to_unicode_values_are_usable);
        assert_eq!(found.len(), 1, "one statement, one fault");
        assert!(
            found[0].contains("code 18"),
            "and it names the code that reaches U+FEFF, which is 0x10 plus two: {}",
            found[0]
        );
    }

    /// ISO 32000-2 §9.7.6.2 lets a character code be up to four bytes. Reading the statements
    /// covers those; sweeping a guessed code space, which is what this rule used to do, did not.
    #[test]
    fn a_forbidden_value_stated_for_a_four_byte_code_is_reported() {
        let program = "1 beginbfchar\n<00A10001> <0000>\nendbfchar\n";
        let length = program.len();
        let subject = document(&format!(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Test /ToUnicode 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Length {length} >>\nstream\n{program}\nendstream\nendobj\n"
        ));
        assert_eq!(findings(&subject, to_unicode_values_are_usable).len(), 1);
    }

    /// §9.8.1's Table 122 makes a `/CharSet` string PDF name syntax rather than a delimited
    /// list, so it is lexed: `#` escapes resolve, and a string nothing could be read out of is
    /// no claim at all rather than a claim that the font has no glyphs.
    #[test]
    fn a_charset_string_is_read_as_names_and_an_unreadable_one_is_not_an_empty_set() {
        let names = charset_names(b"/slash/C/S/e").expect("four names");
        assert_eq!(names.len(), 4);
        assert!(names.contains("slash") && names.contains("C"));
        assert_eq!(
            charset_names(b"/a#20b").map(|it| it.into_iter().collect::<Vec<_>>()),
            Some(vec!["a b".to_owned()]),
            "the lexer resolves the escape the table's syntax allows"
        );
        assert!(charset_names(b"").is_none());
        assert!(
            charset_names(b"slash C S").is_none(),
            "no slashes, no names"
        );
    }

    /// The shown codes a `CMap` sends into the Private Use Area, which is what ISO 19005-2 section
    /// 6.2.11.7.3 is about: each code of a span that lands there, because the clause asks about
    /// each character.
    #[test]
    fn the_private_use_codes_are_read_off_the_statements() {
        let held = |map: &[u8]| -> Vec<(u32, u32)> {
            private_use_codes(&ToUnicode::parse(map), (0..=0xFF).collect())
                .into_iter()
                .collect()
        };
        assert_eq!(held(b"1 beginbfchar\n<41> <0041>\nendbfchar\n"), []);
        assert_eq!(
            held(b"1 beginbfchar\n<01> <e020>\nendbfchar\n"),
            [(1, 0xE020)]
        );

        // A surrogate pair, which is how a `CMap` states a value outside the basic plane:
        // U+10016D is in Supplementary Private Use Area-B.
        assert_eq!(
            held(b"1 beginbfchar\n<03> <DBC0DD6D>\nendbfchar\n"),
            [(3, 0x10_016D)]
        );

        // Its destination's last byte may not pass 255 (ISO 32000-2 section 9.10.3), so the
        // span's defined codes are 0x10 to 0x1F, not 0x10 to 0x20.
        let span = b"1 beginbfrange\n<10> <20> <E0F0>\nendbfrange\n";
        let expected: Vec<(u32, u32)> = (0..16).map(|at| (0x10 + at, 0xE0F0 + at)).collect();
        assert_eq!(held(span), expected);
        assert_eq!(
            private_use_codes(&ToUnicode::parse(span), [0x0F, 0x15, 0x20].into())
                .into_iter()
                .collect::<Vec<_>>(),
            [(0x15, 0xE0F5)],
            "only the codes shown"
        );

        // A span from U+EFFF8 would reach Supplementary Private Use Area-A at U+F0000 only by
        // carrying out of its last byte, which the clause leaves undefined and the parser does
        // not map (ADR 8799), so it states nothing about the area.
        assert_eq!(
            held(b"1 beginbfrange\n<10> <20> <DB7FDFF8>\nendbfrange\n"),
            []
        );
        assert_eq!(held(b"1 beginbfrange\n<10> <20> <0041>\nendbfrange\n"), []);
    }

    #[test]
    fn a_placeholder_inside_a_bfrange_is_reported_once_rather_than_per_code() {
        // A range of sixteen codes onto U+FFF8 upwards, so U+FFFE falls inside it. The producer
        // wrote one range, so the finding is one.
        let program = "1 beginbfrange\n<10> <1f> <fff8>\nendbfrange\n";
        let length = program.len();
        let document = document(&format!(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Test /ToUnicode 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Length {length} >>\nstream\n{program}\nendstream\nendobj\n"
        ));
        assert_eq!(findings(&document, to_unicode_values_are_usable).len(), 1);
    }

    #[test]
    fn a_private_use_character_inside_actual_text_is_reported() {
        // UTF-16BE with the byte-order mark ISO 32000-2 §7.9.2.2 requires, holding U+E000.
        let offending = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /StructElem /ActualText <FEFFE000> >>\nendobj\n",
        );
        assert_eq!(
            findings(&offending, actual_text_states_no_private_use).len(),
            1
        );

        let plain = document(
            "1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /Type /StructElem /ActualText (ff) >>\nendobj\n",
        );
        assert_eq!(
            findings(&plain, actual_text_states_no_private_use),
            [] as [String; 0]
        );
    }

    /// A one-page tagged document that shows code 0x41, which its `/ToUnicode` maps into the
    /// Private Use Area, inside whatever marked content `content` writes around it.
    ///
    /// `element` is the body of the one structure element the page's parent tree names, so a
    /// test can put §14.9.4's entry on it or leave it off.
    fn showing_a_private_use_code(content: &str, element: &str) -> Document {
        let program = "1 beginbfchar\n<41> <e020>\nendbfchar\n";
        let stream = format!("BT /F1 12 Tf {content} ET");
        document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 \
             /Resources << /Font << /F1 5 0 R >> /Properties << /P0 << /MCID 0 >> >> >> \
             /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {length} >>\nstream\n{stream}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /ToUnicode 7 0 R >>\nendobj\n\
             6 0 obj\n<< /Type /StructTreeRoot /K [8 0 R] /ParentTree 9 0 R >>\nendobj\n\
             7 0 obj\n<< /Length {mapped} >>\nstream\n{program}\nendstream\nendobj\n\
             8 0 obj\n<< /Type /StructElem /S /Span /P 6 0 R /Pg 3 0 R {element} >>\nendobj\n\
             9 0 obj\n<< /Nums [0 [8 0 R]] >>\nendobj\n",
            length = stream.len(),
            mapped = program.len(),
        ))
    }

    /// ISO 19005-2 section 6.2.11.7.3, against ISO 32000-2 §14.9.4's two places for the entry.
    #[test]
    fn a_private_use_character_is_covered_from_the_property_list_or_from_the_structure() {
        let inline = showing_a_private_use_code("/Span << /ActualText (ab) >> BDC (A) Tj EMC", "");
        assert!(
            findings(&inline, actual_text_covers_private_use_characters).is_empty(),
            "the sequence enclosing the string states the entry in its own property list"
        );

        let structural =
            showing_a_private_use_code("/Span << /MCID 0 >> BDC (A) Tj EMC", "/ActualText (ab)");
        assert!(
            findings(&structural, actual_text_covers_private_use_characters).is_empty(),
            "the entry is on the structure element the identifier reaches, which §14.9.4 names \
             first of the two"
        );

        let named = showing_a_private_use_code("/Span /P0 BDC (A) Tj EMC", "/ActualText (ab)");
        assert!(
            findings(&named, actual_text_covers_private_use_characters).is_empty(),
            "§14.6.2 lets the property list be named through the resources rather than written \
             into the operands"
        );

        let uncovered = showing_a_private_use_code("/Span << /MCID 0 >> BDC (A) Tj EMC", "");
        assert_eq!(
            findings(&uncovered, actual_text_covers_private_use_characters).len(),
            1,
            "the sequence states no entry and neither does the element it belongs to"
        );

        let unknown = showing_a_private_use_code("/Span /Absent BDC (A) Tj EMC", "");
        assert!(
            findings(&unknown, actual_text_covers_private_use_characters).is_empty(),
            "a property list this crate cannot read is not a file it may report against"
        );
    }

    /// ISO 19005-2 section 6.2.11.7.3 asks about every character: the same string shown twice,
    /// once inside an element stating the entry and once inside one stating none, is reported
    /// for the second showing. The witness is `102924` at 2a, whose code 131 is shown under
    /// thirty sequences, none of whose elements states an entry (ADR 5858).
    #[test]
    fn each_showing_of_a_private_use_character_is_judged_on_its_own() {
        let program = "1 beginbfchar\n<41> <e020>\nendbfchar\n";
        let stream = "BT /F1 12 Tf /Span << /MCID 0 >> BDC (A) Tj EMC \
                      /Span << /MCID 1 >> BDC (A) Tj EMC ET";
        let file = document(&format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 \
             /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {length} >>\nstream\n{stream}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /ToUnicode 7 0 R >>\nendobj\n\
             6 0 obj\n<< /Type /StructTreeRoot /K [8 0 R 10 0 R] /ParentTree 9 0 R >>\nendobj\n\
             7 0 obj\n<< /Length {mapped} >>\nstream\n{program}\nendstream\nendobj\n\
             8 0 obj\n<< /Type /StructElem /S /Span /P 6 0 R /Pg 3 0 R /ActualText (ab) >>\n\
             endobj\n\
             9 0 obj\n<< /Nums [0 [8 0 R 10 0 R]] >>\nendobj\n\
             10 0 obj\n<< /Type /StructElem /S /Span /P 6 0 R /Pg 3 0 R >>\nendobj\n",
            length = stream.len(),
            mapped = program.len(),
        ));
        assert_eq!(
            findings(&file, actual_text_covers_private_use_characters).len(),
            1,
            "the second showing is covered by nothing"
        );
    }

    /// The showing that no marked-content sequence encloses, which §14.7.5.4's object content
    /// items can still have an entry for — so the document-wide test stands in front of it.
    #[test]
    fn an_unenclosed_private_use_character_is_reported_only_where_the_file_states_no_entry() {
        let alone = showing_a_private_use_code("(A) Tj", "");
        assert_eq!(
            findings(&alone, actual_text_covers_private_use_characters).len(),
            1,
            "nothing encloses the string and the file states no entry anywhere"
        );

        let elsewhere = showing_a_private_use_code("(A) Tj", "/ActualText (ab)");
        assert!(
            findings(&elsewhere, actual_text_covers_private_use_characters).is_empty(),
            "the file states an entry this walk cannot tie to the string, and a validator that \
             reported it would be inventing a failure"
        );
    }

    #[test]
    fn the_private_use_areas_are_the_three_the_standard_defines() {
        assert!(is_private_use('\u{E000}'));
        assert!(is_private_use('\u{F8FF}'));
        assert!(is_private_use('\u{F0000}'));
        assert!(is_private_use('\u{10FFFD}'));
        assert!(!is_private_use('A'));
        assert!(!is_private_use('\u{F900}'));
        assert!(!is_private_use('\u{EFFFF}'));
    }

    /// An `OpenType` program with PostScript outlines around the shipped serif CFF, its `hmtx`
    /// stating every charstring's width plus `skew` units, at a thousand units per em.
    fn opentype_serif(skew: u16) -> Vec<u8> {
        let (cff, _) = pdf_font::standard::face(pdf_font::substitute::Request {
            family: pdf_font::substitute::Family::Serif,
            bold: false,
            italic: false,
            standard: true,
        });
        let probe: Vec<u16> = (0..2000).collect();
        let widths = pdf_font::cff::advances(cff, &probe).expect("the shipped face reads");
        let glyphs: Vec<f32> = widths.iter().map_while(|width| *width).collect();
        let count = u16::try_from(glyphs.len()).expect("a u16 glyph count");
        let mut hmtx = Vec::new();
        for width in &glyphs {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the shipped face's widths are whole, non-negative and small"
            )]
            let advance = (width.round() as u16).saturating_add(skew);
            hmtx.extend_from_slice(&advance.to_be_bytes());
            hmtx.extend_from_slice(&[0, 0]);
        }
        let mut head = vec![0u8; 54];
        head[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        head[12..16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes());
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0u8; 36];
        hhea[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        hhea[34..36].copy_from_slice(&count.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp[0..4].copy_from_slice(&0x0000_5000u32.to_be_bytes());
        maxp[4..6].copy_from_slice(&count.to_be_bytes());
        let tables: [(&[u8; 4], Vec<u8>); 5] = [
            (b"CFF ", cff.to_vec()),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"maxp", maxp),
        ];
        let mut out = b"OTTO".to_vec();
        out.extend_from_slice(&5u16.to_be_bytes());
        out.extend_from_slice(&[0, 64, 0, 2, 0, 16]);
        // Twelve bytes of header and a sixteen-byte record for each of the five tables.
        let directory = 92usize;
        let mut at = directory;
        let mut body = Vec::new();
        for (tag, bytes) in &tables {
            out.extend_from_slice(*tag);
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&u32::try_from(at).expect("small").to_be_bytes());
            out.extend_from_slice(&u32::try_from(bytes.len()).expect("small").to_be_bytes());
            body.extend_from_slice(bytes);
            while body.len() % 4 != 0 {
                body.push(0);
            }
            at = directory.checked_add(body.len()).expect("a small fixture");
        }
        out.extend_from_slice(&body);
        out
    }

    /// ISO 19005-2 section 6.2.11.5 asks the font *program* to agree with the dictionary, and an
    /// `OpenType` program with PostScript outlines states each advance in `hmtx` and again as its
    /// `CFF ` table's charstring width: a glyph is named whichever of the two disagrees. The
    /// shipped serif face states `h` 500 and `i` 278 wide, its Times metrics.
    #[test]
    fn an_opentype_programs_cff_widths_are_judged_beside_its_hmtx() {
        use super::widths_agree_with_the_program;
        let judged = |skew: u16, widths: &str| {
            let program: String =
                opentype_serif(skew)
                    .iter()
                    .fold(String::new(), |mut hex, byte| {
                        let _ = write!(hex, "{byte:02X}");
                        hex
                    });
            let data = format!("{program}>");
            let document = page_with(
                "BT /F1 12 Tf (hi) Tj ET",
                &format!(
                    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /FirstChar 104 \
                     /LastChar 105 /Encoding /WinAnsiEncoding /Widths [{widths}] \
                     /FontDescriptor 6 0 R >>\nendobj\n6 0 obj\n<< /Type /FontDescriptor \
                     /FontName /F /Flags 32 /FontBBox [0 0 1 1] /ItalicAngle 0 /Ascent 1 \
                     /Descent 0 /CapHeight 1 /StemV 1 /FontFile3 7 0 R >>\nendobj\n7 0 obj\n\
                     << /Subtype /OpenType /Filter /ASCIIHexDecode /Length {} >>\nstream\n\
                     {data}\nendstream\nendobj\n",
                    data.len()
                ),
            );
            findings(&document, widths_agree_with_the_program)
        };
        assert_eq!(
            judged(0, "500 278"),
            Vec::<String>::new(),
            "both statements agree"
        );
        let charstrings = judged(37, "537 315");
        assert_eq!(charstrings.len(), 2, "{charstrings:?}");
        assert!(
            charstrings
                .iter()
                .all(|found| found.contains("CFF table 0.5") || found.contains("CFF table 0.278")),
            "hmtx agrees and the charstrings do not: {charstrings:?}"
        );
        let hmtx = judged(37, "500 278");
        assert_eq!(hmtx.len(), 2, "{hmtx:?}");
        assert!(
            hmtx.iter()
                .all(|found| found.contains("embedded program 0.5")
                    || found.contains("embedded program 0.315")),
            "{hmtx:?}"
        );
    }
}
