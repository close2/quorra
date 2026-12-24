//! ISO 32000-2 §9.6.5.4: a simple font's character codes through a `TrueType` or `OpenType`
//! program's `cmap`.
//!
//! The subclause's shape is easy to lose and [`truetype_code_table`] carries it: a `cmap` is
//! not indexed by character code, so each of the rules turns the code into whatever the
//! subtable it names *is* indexed by. §9.6.5.2's other half — a code reaching a glyph by
//! *name* — is [`crate::name_keyed`]'s, and the tables the PDF encoding itself supplies are
//! [`crate::glyph_names`]'s.
//!
//! The container these tables sit in is [`crate::sfnt`]'s, and this module's tests cover both:
//! they are written against fonts assembled table by table, and the assembler serves the
//! repairs and the encoding rules alike.

use std::borrow::Cow;
use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Object};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::cmap::{Cmap, CmapIterLimits, CmapSubtable, PlatformId};
use skrifa::{FontRef, GlyphId};

use crate::cff::CodeToGlyph;
use crate::encoding;
use crate::glyph_names::{GlyphNames, encoding_names, no_names};
use crate::loading::{CodeSet, CodeTable, FontError, NOTDEF_GLYPH};
use crate::name_keyed::NameKeyed;
use crate::post::PostNames;
use crate::tounicode::ToUnicode;

/// The three `cmap` subtables ISO 32000-2 §9.6.5.4 distinguishes.
///
/// It names them by their platform and encoding IDs, and the whole of its algorithm turns
/// on which of them a font carries — so they are found once, by ID, rather than through a
/// "best subtable" heuristic. `skrifa`'s own `Charmap` picks the most comprehensive
/// *Unicode* subtable, which is the right choice for laying out text and the wrong one
/// here: a (1, 0) Macintosh subtable is not a Unicode mapping, so `Charmap` does not
/// consider it at all, and a font whose only subtable is that one maps nothing.
///
/// That is not a corner case. `issue20504.pdf` embeds four `TrueType` subsets and every one
/// of them carries a single (1, 0) format 6 subtable — which is exactly what §9.6.5.4's
/// third guideline tells a producer to emit.
struct Subtables<'a> {
    /// (3, 0), Microsoft Symbol: codes are looked up as they are written.
    symbol: Option<CmapSubtable<'a>>,
    /// (3, 1), Microsoft Unicode: codes reach it as characters, through glyph names.
    unicode: Option<CmapSubtable<'a>>,
    /// (1, 0), Macintosh Roman: codes reach it as Mac OS Roman codes.
    macintosh: Option<CmapSubtable<'a>>,
    /// The whole table, for the last-resort mapping that asks every subtable in turn.
    ///
    /// A font may carry a subtable §9.6.5.4 names none of — `issue5501.pdf`'s only one is
    /// (0, 0), Unicode 1.0 — and there is nowhere else left to ask by the time that
    /// matters.
    all: Option<Cmap<'a>>,
}

impl<'a> Subtables<'a> {
    fn read(font: &FontRef<'a>) -> Self {
        let mut found = Self {
            symbol: None,
            unicode: None,
            macintosh: None,
            all: None,
        };
        let Ok(cmap) = font.cmap() else {
            return found;
        };
        found.all = Some(cmap.clone());
        for record in cmap.encoding_records() {
            let Ok(subtable) = record.subtable(cmap.offset_data()) else {
                continue;
            };
            // The first subtable of each kind wins; a font listing two is malformed, and
            // taking the earlier one at least makes the choice reproducible.
            let slot = match (record.platform_id(), record.encoding_id()) {
                (PlatformId::Windows, 0) => &mut found.symbol,
                (PlatformId::Windows, 1) => &mut found.unicode,
                (PlatformId::Macintosh, 0) => &mut found.macintosh,
                _ => continue,
            };
            if slot.is_none() {
                *slot = Some(subtable);
            }
        }
        found
    }
}

/// What one route answers for a code: a step of ISO 32000-2 §9.6.5.4's, or a mapping of this
/// processor's choosing.
///
/// **A `cmap` slot holding glyph 0 is no mapping.** Formats 0, 6 and 10 are arrays with a slot for
/// every code in their span, and a format 4 segment's delta may come to 0, so a program states
/// "this code has no glyph" by answering 0: the OpenType specification's `cmap` chapter reserves that
/// value for it. A code in such a slot is therefore one §9.6.5.4 has not mapped, and its next step
/// is owed exactly as where the subtable does not reach the code at all. The two are still told
/// apart, because a code no route maps draws the program's `.notdef` where a slot says so and
/// nothing where none does (ADR 9709).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reached {
    /// The route has no entry for the code.
    Nothing,
    /// A `cmap` slot covers the code and maps it to no glyph.
    EmptySlot,
    /// The route's glyph. Glyph 0 where the program's own names give it, which is a name mapped
    /// as the clause specifies: an encoding naming `.notdef` asks for that glyph.
    Glyph(u16),
}

impl Reached {
    /// A `cmap` lookup's answer.
    fn by_cmap(glyph: Option<GlyphId>) -> Self {
        match glyph {
            Some(GlyphId::NOTDEF) => Self::EmptySlot,
            Some(glyph) => narrow_glyph(glyph).map_or(Self::Nothing, Self::Glyph),
            None => Self::Nothing,
        }
    }

    /// An index stated outright rather than looked up in a `cmap`: a glyph name's, or the code's
    /// own.
    fn stated(glyph: Option<u16>) -> Self {
        glyph.map_or(Self::Nothing, Self::Glyph)
    }

    /// This answer where it is a glyph, and otherwise the next route's, an empty slot being kept
    /// where that has nothing to say.
    fn or(self, next: impl FnOnce() -> Self) -> Self {
        match self {
            Self::Glyph(_) => self,
            Self::Nothing => next(),
            Self::EmptySlot => match next() {
                Self::Nothing => Self::EmptySlot,
                answered => answered,
            },
        }
    }

    /// This answer where the code has one at all, an empty slot included, and otherwise the next
    /// mapping of this processor's choosing.
    ///
    /// The clause's own steps pass an empty slot by; a choice does not. The program has said it has
    /// no glyph for the code, and a reading the standard does not ask for would put another
    /// character's in its place: Liberation Sans keeps its `fi` at U+F001, which is where code 1 is
    /// looked for last (ADR 9709).
    fn or_chosen(self, next: impl FnOnce() -> Self) -> Self {
        match self {
            Self::Nothing => next(),
            Self::EmptySlot | Self::Glyph(_) => self,
        }
    }

    /// What the code draws once every route has been asked.
    fn drawn(self) -> Option<u16> {
        match self {
            Self::Nothing => None,
            Self::EmptySlot => Some(NOTDEF_GLYPH),
            Self::Glyph(glyph) => Some(glyph),
        }
    }
}

/// Every `cmap` subtable an sfnt carries, as the platform and encoding ID pair each states.
///
/// ISO 32000-2 §9.6.5.4 names its subtables that way — "(3, 0) (Windows, Symbol)", "(3, 1)
/// (Windows, Unicode)", "(1, 0) (Macintosh, Roman)" — and so does every requirement written on
/// top of it, so this reports the pairs rather than a verdict about them. [`Subtables`] above
/// keeps the three the subclause's *algorithm* needs and discards the rest; a caller asking
/// what the font contains needs the rest.
///
/// The pairs are in the table's own order, and a record whose platform ID is none of the five
/// the format defines is left out: `read-fonts` maps an unrecognised one to a single `Unknown`
/// variant, so its number cannot be reported and inventing one would be worse than omitting it.
///
/// `None` means the bytes are not an sfnt at all — a bare CFF or Type 1 program has nowhere to
/// put a `cmap`, and that is a different answer from an sfnt that carries none, which is an
/// empty list.
pub(crate) fn cmap_subtables(data: &[u8]) -> Option<Vec<(u16, u16)>> {
    // not a repair: `None` is the documented answer "not an sfnt", which states nothing.
    let font = FontRef::new(data).ok()?;
    let Ok(cmap) = font.cmap() else {
        return Some(Vec::new());
    };
    Some(
        cmap.encoding_records()
            .iter()
            .filter_map(|record| {
                let platform = match record.platform_id() {
                    PlatformId::Unicode => 0,
                    PlatformId::Macintosh => 1,
                    PlatformId::ISO => 2,
                    PlatformId::Windows => 3,
                    PlatformId::Custom => 4,
                    PlatformId::Unknown => return None,
                };
                Some((platform, record.encoding_id()))
            })
            .collect(),
    )
}

/// §9.6.5.4's last step for a nonsymbolic font whose `/Encoding` is a dictionary:
///
/// > Finally, any undefined entries in the table shall be filled using StandardEncoding.
///
/// `encoding_names` already starts from `StandardEncoding` where the dictionary names no
/// `/BaseEncoding`; this is the case it does not reach, a named base that leaves a slot empty —
/// `MacExpertEncoding`'s code 168, say, which Annex D.4 leaves blank and Annex D.2 gives
/// `currency`. A `/Differences` entry only ever defines a slot, so filling after it changes none
/// it wrote. The sentence is the TrueType paragraph's own; a name-keyed program's empty slot
/// names `.notdef` instead (ADR 2956), and a named `/Encoding` is "initialised with the mappings
/// described in Annex D" with no fill (ADR 2971).
fn fill_dictionary_gaps_from_standard(
    document: &Document,
    dict: &Dictionary,
    mut names: GlyphNames,
) -> GlyphNames {
    if document.get_key(dict, "Encoding").as_dict().is_none() {
        return names;
    }
    for (code, slot) in names.iter_mut().enumerate() {
        if slot.is_empty()
            && let Ok(code) = u8::try_from(code)
        {
            *slot = Cow::Borrowed(encoding::BaseEncoding::Standard.glyph_name(code));
        }
    }
    names
}

/// Resolves a simple font's character codes to glyphs in a `TrueType` or `OpenType` program.
///
/// This is ISO 32000-2 §9.6.5.4, whose shape is easy to lose: a `cmap` is *not* indexed by
/// character code. Each of its subtables is indexed by something else — a Unicode
/// character, a Mac OS Roman code, a two-byte symbol code — and the subclause is a set of
/// rules for turning a PDF character code into whichever of those the font happens to
/// carry. Handing the code straight to the font's Unicode subtable is right only by
/// coincidence, for ASCII, in a font that has one.
///
/// The rules, in the order the subclause gives them:
///
/// - **The font's own codes.** When the font descriptor sets the symbolic flag, or the
///   dictionary has no `/Encoding` at all, the PDF encoding says nothing: a (3, 0) subtable
///   is addressed by the code with the high byte of its range prepended, and failing that a
///   (1, 0) subtable is addressed by the single byte.
/// - **Through a glyph name.** Otherwise the code selects a glyph *name* — from the base
///   encoding, updated by `/Differences`, with anything still undefined filled from
///   `StandardEncoding` — and the name is carried to a (3, 1) subtable through the Adobe
///   Glyph List, or to a (1, 0) subtable through Mac OS Roman.
/// - **The `post` table.** "In any of these cases, if the glyph name cannot be mapped as
///   specified, the glyph name shall be looked up in the font program's `post` table."
///   This is what reaches a subsetter's `/gid2436`, which no encoding and no character set
///   knows but the font itself may name.
///
/// # The three tiers below the specification's own, and why they are last
///
/// §9.6.5.4 closes with "if a character cannot be mapped in any of the ways described
/// previously, a PDF processor may supply a mapping of its choosing". Three are supplied, and
/// each is narrower than the code it replaced.
///
/// The first is for a font whose codes select glyph *names* — non-symbolic, with an
/// `/Encoding` — and it asks the (3, 1) subtable for the character the file's own `/ToUnicode`
/// states the code stands for (§9.10.3). The code is a position in the named encoding there, so
/// offering it to a subtable as a character of that subtable's own would be reading one
/// encoding through another; the `/ToUnicode` is the producer's statement of which character
/// the code is, and the (3, 1) subtable the program's statement of which glyph draws that
/// character. The witness is a `WinAnsiEncoding` font naming code 240 (octal) `space`, §D.2's
/// duplicate that Code Page 1252 makes a no-break space, in a subset carrying no glyph for U+0020:
/// its `/ToUnicode` says U+00A0 and its (3, 1) subtable has a glyph for that, where the code offered
/// to the (1, 0) subtable as a Mac OS Roman code reached a superscript two (ADR 1943).
///
/// The second offers the code to every subtable the font has, in the font's own order. It
/// earns its place twice over: a symbolic font carrying only a (3, 1) subtable — common,
/// and contrary to the guidelines — reaches no rule above and its codes really are ASCII;
/// and `issue5501.pdf`'s subset carries its byte-to-glyph map in a (0, 0) subtable, which
/// §9.6.5.4 does not mention at all and which is nonetheless the only correct answer for
/// that font.
///
/// Below it, and for a **symbolic** font only, the glyph name the ignored `/Encoding` gives
/// the code is carried through the (3, 1) subtable, the (1, 0) subtable or `post` as the
/// clause's second route carries a nonsymbolic font's. §9.6.5.4 ignores the entry, so this is
/// no step of the clause; it is this processor's choice, taken only where the code as a
/// character reached nothing, so that a font the producer flagged symbolic and named glyphs
/// for anyway is not drawn blank. Its codes are recorded with the other tiers', and the
/// names it used are the only ones a symbolic font keeps for §9.10.2's second method.
///
/// The third treats the code as a glyph index, and applies **only to a font with no
/// readable `cmap` at all**. That restriction is the point: a route taken per *code* would
/// draw glyph number `code` for a font with a perfectly good `cmap` that simply did not cover a
/// code — a wrong glyph, confidently, in place of nothing. A
/// document using a simple font is required to embed a `cmap` (§9.9.1), so a program
/// without one is malformed, and a subset really is often ordered by code.
pub(crate) fn truetype_code_table(
    document: &Document,
    dict: &Dictionary,
    descriptor: Option<&Dictionary>,
    data: &[u8],
    stated: &ToUnicode,
    name: &str,
) -> Result<(CodeTable, GlyphNames, CodeSet), FontError> {
    let font = FontRef::new(data).map_err(|e| FontError::Malformed {
        name: name.to_owned(),
        detail: e.to_string(),
    })?;
    let subtables = Subtables::read(&font);
    // §9.6.5.4's last resort is "the font program's `post` table (if one is present)" — and a
    // CFF-based OpenType keeps its glyph names somewhere else. `issue215.pdf` embeds an `OTTO`
    // whose `post` is version 3.0, which by definition holds no names at all, while its `CFF `
    // charset names every one of them; §9.6.2.1's NOTE 1 is the sentence that makes those the
    // same structure, so the charset is read here as what the clause asks for. Built once per
    // font rather than per code, because it inverts the whole charset.
    // not a repair: a `CFF ` table that does not read as a charset gives §9.6.5.4's last step
    // no names, as a face without one; the outlines are the program reader's to judge.
    let charset = font
        .table_data(skrifa::Tag::new(b"CFF "))
        .and_then(|table| CodeToGlyph::read(table.as_bytes()).ok())
        .and_then(|read| match read {
            CodeToGlyph::Named(named) => Some(named),
            CodeToGlyph::Keyed { .. } => None,
        });
    let symbolic = descriptor.is_some_and(|d| is_symbolic(document, d));
    // §9.6.5.4: when the symbolic flag is set "the Encoding entry is ignored", so a symbolic
    // font takes no glyph name from it in any of the clause's own steps. The names are read
    // for it all the same, as `ignored_names`, for one recovery of this processor's choosing
    // below the other two (see the note above); the clause's steps see none of them.
    //
    // A name the entry states that is not a base encoding at all — `issue5701.pdf` writes
    // `/Encoding /Identity-H` on a simple `TrueType` font — is no base encoding, which
    // `base_encoding` already answers, so the one error `encoding_names` can return is a
    // permitted name without a table, and every permitted name has one. For a nonsymbolic font
    // that error is the font's; for a symbolic one it only takes the recovery away.
    let (mut names, ignored_names) = if symbolic {
        (
            no_names(),
            ignored_encoding_names(document, dict, descriptor, name),
        )
    } else {
        // §9.6.5.4 fills undefined entries from StandardEncoding, which `encoding_names` does
        // by starting there and `fill_dictionary_gaps_from_standard` finishes.
        let names = encoding_names(document, dict, name, None, true)?;
        (
            fill_dictionary_gaps_from_standard(document, dict, names),
            None,
        )
    };
    // The `post` names are inverted once for the whole table, and only if some code's name
    // reaches them (ADR 1584).
    let post = PostNames::new(&font);
    let mut reached = [Reached::Nothing; 256];

    // "When the font has no Encoding entry, or the font descriptor's Symbolic flag is set
    // (in which case the Encoding entry is ignored)".
    let unencoded = matches!(document.get_key(dict, "Encoding"), Object::Null);
    if symbolic || unencoded {
        for (code, slot) in reached.iter_mut().enumerate() {
            let Ok(code) = u32::try_from(code) else {
                continue;
            };
            *slot = symbol_glyph(&subtables, code);
        }
    }

    for (slot, glyph_name) in reached.iter_mut().zip(names.iter()) {
        if !glyph_name.is_empty() {
            *slot = slot.or(|| named_glyph(&post, &subtables, charset.as_ref(), glyph_name));
        }
    }

    // The tiers the specification leaves to the processor; see the note above. Which codes they
    // answered is recorded rather than forgotten: ISO 19005-2 section 6.2.11.6 and ISO 19005-4
    // Section 6.2.10.6 forbid a conforming file from needing them, and the fact is knowable here
    // and nowhere afterwards — the table that comes out cannot say how a slot was filled.
    let mut reader_chosen = CodeSet::default();
    if !symbolic && !unencoded {
        for (code, slot) in reached.iter_mut().enumerate() {
            let Ok(code) = u32::try_from(code) else {
                continue;
            };
            let chosen = slot.or_chosen(|| stated_character(&subtables, stated, code));
            if chosen != *slot {
                *slot = chosen;
                reader_chosen.insert(code);
            }
        }
    }
    for (index, slot) in reached.iter_mut().enumerate() {
        let Ok(code) = u32::try_from(index) else {
            continue;
        };
        let ignored_name = ignored_names
            .as_ref()
            .and_then(|ignored| ignored.get(index))
            .filter(|name| !name.is_empty());
        let chosen = slot
            .or_chosen(|| as_character(&subtables, code))
            .or_chosen(|| {
                let Some(glyph_name) = ignored_name else {
                    return Reached::Nothing;
                };
                let answer = named_glyph(&post, &subtables, charset.as_ref(), glyph_name);
                // The ignored `/Encoding`'s name, for a symbolic font only, and recorded in
                // `names` where it selected a glyph, because §9.10.2's second method applies
                // where "the glyph selection algorithm (see 9.6.5) uses a glyph name" — which
                // here it now has.
                if matches!(answer, Reached::Glyph(_))
                    && let Some(selected) = names.get_mut(index)
                {
                    selected.clone_from(glyph_name);
                }
                answer
            })
            .or_chosen(|| code_as_index(&subtables, code));
        if chosen != *slot {
            *slot = chosen;
            reader_chosen.insert(code);
        }
    }
    let table: CodeTable = reached.map(Reached::drawn);

    if table.iter().all(Option::is_none) {
        // The font loaded and the encoding resolved, and between them they addressed not
        // one glyph. Reporting beats rendering an entirely blank page in silence.
        return Err(FontError::Malformed {
            name: name.to_owned(),
            detail: crate::loading::NO_CODE_REACHES_A_GLYPH.to_owned(),
        });
    }

    Ok((table, names, reader_chosen))
}

/// The glyph names a symbolic font's `/Encoding` gives its codes, which §9.6.5.4 ignores.
///
/// `None` for a font that is not symbolic, whose entry the clause reads rather than ignores. For
/// a symbolic one these names serve two choices the standard leaves to the processor and no step
/// of either clause: [`truetype_code_table`]'s recovery below the code as a character (ADR
/// 3429), and the character a code reads back as where §9.10.2's methods named none (ADR 4263).
pub(crate) fn ignored_encoding_names(
    document: &Document,
    dict: &Dictionary,
    descriptor: Option<&Dictionary>,
    name: &str,
) -> Option<GlyphNames> {
    if !descriptor.is_some_and(|d| is_symbolic(document, d)) {
        return None;
    }
    // not a repair: the one error is a permitted name without a table, which no name has (see
    // `truetype_code_table`); `None` only takes this processor's two choices away.
    encoding_names(document, dict, name, None, false).ok()
}

/// Every glyph a font's Unicode subtable names, keyed by glyph.
///
/// The first character wins where several map to one glyph, which happens in every subset that
/// unifies a letter with its presentation form. Deterministic because the subtable is walked in
/// code order.
///
/// **A (3, 0) subtable is no Unicode subtable, and is not read here.** ISO 32000-2 §9.6.5.4
/// describes what such a subtable's keys are: it "should map from character codes in the range
/// 0xF000 to 0xF0FF by prepending the single-byte codes in the (1, 0) subtable with 0xF0" — a
/// code with a high byte prepended, not a character — and reading its keys as characters hands a
/// font's text to the Private Use Area (ADR 4263). The Unicode subtable is therefore chosen by
/// [`unicode_subtable`] and not by `skrifa`'s `Charmap`, which takes the (3, 0) one before any
/// other a font carries.
///
/// A program with both may restate the first in the second, key for key. Such a key is still the
/// prefixed code, so it names no character: a choice of this processor's, since the standard says
/// nothing of a (3, 1) subtable written so.
pub(crate) fn invert_charmap(font: &FontRef<'_>) -> BTreeMap<u16, char> {
    let mut out = BTreeMap::new();
    let Some(subtable) = unicode_subtable(font) else {
        return out;
    };
    let symbol = Subtables::read(font).symbol;
    let prefixed = |code: u32, glyph: GlyphId| {
        (0xF000..=0xF0FF).contains(&code)
            && symbol
                .as_ref()
                .is_some_and(|symbol| symbol.map_codepoint(code) == Some(glyph))
    };
    for (code, glyph) in subtable.iter_with_limits(CmapIterLimits::default_for_font(font)) {
        // A slot holding glyph 0 maps nothing, as [`Reached`] says.
        if glyph == GlyphId::NOTDEF || prefixed(code, glyph) {
            continue;
        }
        let (Some(character), Ok(glyph)) = (char::from_u32(code), u16::try_from(glyph.to_u32()))
        else {
            continue;
        };
        out.entry(glyph).or_insert(character);
    }
    out
}

/// The subtable whose keys are Unicode characters: one of the full repertoire where the program
/// has one, and otherwise one of the Basic Multilingual Plane; the last listed of several.
///
/// Which platform and encoding IDs those are is the OpenType specification's `cmap` chapter's to
/// say. Only a format that lists its mappings is taken, which leaves out format 14's variation
/// sequences under the Unicode platform's own encoding 5.
fn unicode_subtable<'a>(font: &FontRef<'a>) -> Option<CmapSubtable<'a>> {
    // not a repair: a program without a readable `cmap` states no characters.
    let cmap = font.cmap().ok()?;
    let mut best: Option<(bool, CmapSubtable<'a>)> = None;
    for record in cmap.encoding_records().iter().rev() {
        let full = match (record.platform_id(), record.encoding_id()) {
            (PlatformId::Windows, 10) | (PlatformId::Unicode, 4) => true,
            (PlatformId::Windows, 1) | (PlatformId::Unicode | PlatformId::ISO, _) => false,
            _ => continue,
        };
        let Ok(subtable) = record.subtable(cmap.offset_data()) else {
            continue;
        };
        if !matches!(
            subtable,
            CmapSubtable::Format4(_)
                | CmapSubtable::Format6(_)
                | CmapSubtable::Format10(_)
                | CmapSubtable::Format12(_)
                | CmapSubtable::Format13(_)
        ) {
            continue;
        }
        if best.as_ref().is_none_or(|(held, _)| full && !*held) {
            best = Some((full, subtable));
        }
    }
    best.map(|(_, subtable)| subtable)
}

/// A code's glyph through the font's own codes: the (3, 0) subtable, then the (1, 0) one.
///
/// §9.6.5.4 says a (3, 0) subtable's codes lie in one of four ranges — `0x0000`, `0xF000`,
/// `0xF100` or `0xF200` — and that each byte from the string is prepended with the high
/// byte of *the* range the font uses. Which range that is is not recorded anywhere in the
/// font, so the four are tried in the order the subclause lists them. A subtable holding
/// two of them at once would be malformed; one holding none maps nothing, which is the
/// answer either way. A slot holding glyph 0 is no evidence that its range is the font's, so
/// the ranges after it are still asked.
fn symbol_glyph(subtables: &Subtables<'_>, code: u32) -> Reached {
    if let Some(symbol) = subtables.symbol.as_ref() {
        return [0x0000, 0xF000, 0xF100, 0xF200].into_iter().fold(
            Reached::Nothing,
            |reached, high: u32| {
                reached.or(|| Reached::by_cmap(symbol.map_codepoint(high.saturating_add(code))))
            },
        );
    }
    Reached::by_cmap(
        subtables
            .macintosh
            .as_ref()
            .and_then(|macintosh| macintosh.map_codepoint(code)),
    )
}

/// A glyph name's glyph: through the (3, 1) subtable, the (1, 0) subtable, or `post`.
fn named_glyph(
    post: &PostNames<'_>,
    subtables: &Subtables<'_>,
    charset: Option<&NameKeyed>,
    glyph_name: &str,
) -> Reached {
    // The (3, 1) route's character, reached through `encoding::listed_character` for a listed
    // name so the lookup that decides membership also answers the character.
    let by_character = |character: Option<char>| {
        character.and_then(|character| subtables.unicode.as_ref()?.map_codepoint(character))
    };
    let through_character = |name: &str, listed_character: Option<char>| {
        if subtables.unicode.is_some() {
            by_character(listed_character.or_else(|| read_fonts::ps::agl::name_to_char(name)))
        } else if let Some(macintosh) = subtables.macintosh.as_ref() {
            encoding::mac_os_roman_code(name)
                .and_then(|code| macintosh.map_codepoint(u32::from(code)))
        } else {
            None
        }
    };

    // §9.6.5.4 sends the glyph name "to a Unicode value by consulting the Adobe Glyph List
    // and Adobe Glyph List for New Fonts", and then:
    //
    // > In any of these cases, if the glyph name cannot be mapped as specified, the glyph
    // > name shall be looked up in the font program's "post" table (if one is present) and
    // > the associated glyph description shall be used.
    //
    // Those are two *lists*. A name that is not a row of them is one "the glyph name cannot be
    // mapped as specified", and the sentence above is what applies to it: `post` first. What
    // `read_fonts::ps::agl::name_to_char` implements is the wider *Adobe Glyph List
    // Specification*, which also derives a character from an unlisted name — the `uniXXXX` and
    // `uXXXX[XX]` forms, and a name with a period stripped to what precedes it (`o.sc` → `o`).
    // No derivation is a list entry, so each waits below `post` with every other unlisted
    // name. A row is a name [`encoding::listed_character`] answers: it sets the derived shapes
    // aside, and it leaves out the list's rows of several characters, which no subtable keyed by
    // one character could answer on either side of `post` (ADR 8886).
    //
    // `issue215.pdf` is the witness for the period: its `/Differences` name eleven small-capital
    // variants, `o.sc` through `n.sc`; its `post` table names all eleven; its `/ToUnicode` maps
    // them to U+F76F and neighbours, the private-use block Adobe assigns to small capitals — so
    // the *producer* says small capitals, which only the `post` route draws.
    // One lookup answers both questions: `is_listed` in front of a second `name_to_char` cost
    // `named_glyph` about 1 890 instructions a name, this about 910, and ISO 32000-2 pages 101
    // to 110 interpret in 2.6 % fewer instructions for it (callgrind, ADR 8886).
    let listed_character = encoding::listed_character(glyph_name);
    let listed = listed_character.is_some();
    let listed_route = listed
        .then(|| through_character(glyph_name, listed_character))
        .flatten();

    Reached::by_cmap(listed_route)
        .or(|| Reached::stated(post.glyph(glyph_name)))
        .or(|| {
            Reached::stated(charset.and_then(|charset| charset.by_name.get(glyph_name).copied()))
        })
        // Last, and only for a name the lists do not hold: the specification's algorithmic
        // forms. A font with no `post` entry for `o.sc` or `uni0041` states nothing better than
        // the character the name derives, and drawing it beats drawing nothing — but it is a
        // recovery rather than the clause's route, which is why it sits below `post`.
        .or(|| {
            Reached::by_cmap(
                (!listed)
                    .then(|| through_character(glyph_name, None))
                    .flatten(),
            )
        })
}

/// A code's glyph through the character the font's `/ToUnicode` states for it, in the (3, 1)
/// subtable.
///
/// The first mapping of this processor's choosing for a font whose codes select glyph names; see
/// [`truetype_code_table`]. Only a code the `CMap` maps to exactly one character is answered,
/// because a subtable is keyed by one character and a ligature's text names no single glyph.
fn stated_character(subtables: &Subtables<'_>, stated: &ToUnicode, code: u32) -> Reached {
    Reached::by_cmap(
        stated
            .char_for(code)
            .zip(subtables.unicode.as_ref())
            .and_then(|(character, unicode)| unicode.map_codepoint(character)),
    )
}

/// A code's glyph by treating the code itself as a character, in any subtable the font has.
///
/// The mapping of this processor's choosing, for a font that reaches none of §9.6.5.4's
/// rules. `Cmap::map_codepoint` asks every subtable in the order the font lists them, which
/// is what reaches the ones the subclause does not name. The private-use variant is where
/// symbolic `TrueType` fonts conventionally put their glyphs.
fn as_character(subtables: &Subtables<'_>, code: u32) -> Reached {
    Reached::by_cmap(subtables.all.as_ref().and_then(|cmap| in_turn(cmap, code)))
}

/// A code's glyph by treating the code as a glyph index, for a font with no readable `cmap` at
/// all; [`truetype_code_table`] says why for no other.
fn code_as_index(subtables: &Subtables<'_>, code: u32) -> Reached {
    if subtables.all.is_some() {
        return Reached::Nothing;
    }
    // not a repair: a width conversion that declines where the value does not fit; nothing is
    // substituted.
    Reached::stated(u16::try_from(code).ok())
}

/// [`as_character`]'s reading of `cmap`: `code` as a character, then 0xF000 more, each asked of
/// every subtable in the order the records list them. The first subtable with a slot for the code
/// answers, a slot holding glyph 0 included.
///
/// The one reading in this tree that takes the records' order as meaning, so
/// `sfnt_conformance::with_format_followed` asks it too before sorting them (ADR 7622).
pub(crate) fn in_turn(cmap: &Cmap<'_>, code: u32) -> Option<GlyphId> {
    cmap.map_codepoint(code)
        .or_else(|| cmap.map_codepoint(0xF000_u32.saturating_add(code)))
}

/// Narrows a glyph identifier to the `u16` a simple font's tables hold.
///
/// A glyph index beyond `u16` cannot appear in a `TrueType` font — `maxp` states the count
/// as a `u16` — so this discards nothing a well-formed font can produce.
fn narrow_glyph(glyph: GlyphId) -> Option<u16> {
    // not a repair: a width conversion that declines where the value does not fit; nothing is
    // substituted.
    u16::try_from(glyph.to_u32()).ok()
}

/// Returns whether a font descriptor sets the symbolic flag.
///
/// Bit 3 of `/Flags`, counting from one. A symbolic font's character set is outside the
/// standard Latin set, so the encoding built into the font program describes it and a
/// Latin base encoding does not. Read through [`crate::metrics::flag`], which is what makes a
/// word §9.8.2 excludes mean the same thing here as it does to the substitution's five bits.
pub(crate) fn is_symbolic(document: &Document, descriptor: &Dictionary) -> bool {
    /// Bit 3, counting from one as the specification does.
    const SYMBOLIC: u32 = 1 << 2;

    crate::metrics::flag(document, descriptor, SYMBOLIC)
}

#[cfg(test)]
pub(crate) mod truetype_encoding_tests {
    use super::{PostNames, Subtables, ToUnicode, truetype_code_table};
    use crate::fixture::font_dictionary;
    use crate::sfnt::{Directory, be32, glyph_length, sfnt_tables};
    use skrifa::{FontRef, MetadataProvider};

    /// What [`super::symbol_glyph`]'s answer draws.
    fn symbol_glyph(subtables: &Subtables<'_>, code: u32) -> Option<u16> {
        super::symbol_glyph(subtables, code).drawn()
    }

    /// What [`super::as_character`]'s answer draws.
    fn as_character(subtables: &Subtables<'_>, code: u32) -> Option<u16> {
        super::as_character(subtables, code).drawn()
    }

    /// What [`super::named_glyph`]'s answer draws, for a program with no CFF charset.
    fn named_glyph(
        post: &PostNames<'_>,
        subtables: &Subtables<'_>,
        glyph_name: &str,
    ) -> Option<u16> {
        super::named_glyph(post, subtables, None, glyph_name).drawn()
    }

    /// `repair` of a program under the directory it states.
    fn repaired(
        data: &[u8],
        repair: impl FnOnce(&[u8], &Directory) -> Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        repair(data, &sfnt_tables(data)?)
    }

    fn repaired_loca_extent(data: &[u8]) -> Option<Vec<u8>> {
        repaired(data, crate::sfnt::repaired_loca_extent)
    }

    fn repaired_loca_floor(data: &[u8]) -> Option<Vec<u8>> {
        repaired(data, crate::sfnt::repaired_loca_floor)
    }

    fn repaired_loca_format(data: &[u8]) -> Option<Vec<u8>> {
        repaired(data, crate::sfnt::repaired_loca_format)
    }

    fn repaired_loca_order(data: &[u8]) -> Option<Vec<u8>> {
        repaired(data, crate::sfnt::repaired_loca_order)
    }

    /// [`crate::sfnt::repaired_cmap_order`] within the whole of one program's bound.
    fn order(data: &[u8]) -> Option<Vec<u8>> {
        repaired(data, |data, tables| {
            crate::sfnt::repaired_cmap_order(data, tables, &mut crate::cmap_search::Work::new())
                .expect("a fixture is far inside the bound")
        })
    }

    /// The glyph index every fixture below maps its one covered code to.
    ///
    /// Deliberately not equal to any code used here: a route that quietly fell back to
    /// treating the code as a glyph index would otherwise pass.
    pub(crate) const GLYPH: u16 = 7;

    /// Assembles an sfnt file from tables, which is all `FontRef` needs to read one.
    pub(crate) fn sfnt(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
        let count = u16::try_from(tables.len()).expect("a handful of tables");
        out.extend_from_slice(&count.to_be_bytes());
        // Binary-search hints, which nothing here reads and a well-formed file still has.
        out.extend_from_slice(&0_u16.to_be_bytes());
        out.extend_from_slice(&0_u16.to_be_bytes());
        out.extend_from_slice(&0_u16.to_be_bytes());

        let directory = 12_usize.saturating_add(16_usize.saturating_mul(tables.len()));
        let mut offset = directory;
        let mut body = Vec::new();
        for (tag, data) in tables {
            out.extend_from_slice(tag);
            out.extend_from_slice(&0_u32.to_be_bytes());
            out.extend_from_slice(&u32::try_from(offset).expect("small file").to_be_bytes());
            out.extend_from_slice(
                &u32::try_from(data.len())
                    .expect("small table")
                    .to_be_bytes(),
            );
            body.extend_from_slice(data);
            // Every table starts on a four-byte boundary.
            while body.len() % 4 != 0 {
                body.push(0);
            }
            offset = directory.saturating_add(body.len());
        }
        out.extend_from_slice(&body);
        out
    }

    /// A `head`, a `maxp`, a `loca` and a `glyf`, enough for `repaired_loca_format`.
    ///
    /// `stated` is what the `head` table claims `indexToLocFormat` is; the tables themselves
    /// are always built in the *long* form, so a fixture is well-formed exactly when it
    /// states 1.
    fn loca_fixture(stated: u16, glyphs: u16) -> Vec<([u8; 4], Vec<u8>)> {
        let entries = usize::from(glyphs).saturating_add(1);
        // Two bytes of glyph data apiece, so the last offset is a number nothing else is.
        let glyf = vec![0u8; entries.saturating_sub(1).saturating_mul(2)];
        let mut loca = Vec::new();
        for index in 0..entries {
            let at = u32::try_from(index.saturating_mul(2)).expect("small");
            loca.extend_from_slice(&at.to_be_bytes());
        }
        let mut head = vec![0u8; 54];
        head.splice(50..52, stated.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, glyphs.to_be_bytes());
        vec![
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ]
    }

    /// A byte-swapped `indexToLocFormat` is repaired from the file's own two statements.
    ///
    /// `issue2537r.pdf` states 0x0100, which is 1 in the wrong byte order and is neither of
    /// the two values ISO/IEC 14496-22 defines. What decides the repair is not another
    /// reader's behaviour but the file: `loca`'s last entry is `glyf`'s length under one
    /// reading and not the other, and `loca`'s own length is `4 × (n + 1)` rather than
    /// `2 × (n + 1)`. Both agree, so the answer is derived twice over.
    #[test]
    fn a_byte_swapped_loca_format_is_repaired_from_the_fonts_own_lengths() {
        let broken = sfnt(&loca_fixture(0x0100, 8));
        let repaired = repaired_loca_format(&broken).expect("the file says which format it is");

        let head = 12 + 16 * 4;
        assert_eq!(&repaired[head + 50..head + 52], &1_u16.to_be_bytes());
        assert_eq!(
            repaired.len(),
            broken.len(),
            "two bytes change, nothing else"
        );
    }

    /// A `loca` whose offsets descend is rebuilt from the glyphs' own bytes.
    ///
    /// Three glyphs, laid out in `glyf` in the order 2, 0, 1, with a `loca` that names each
    /// where it actually is. Two of the three pairs then descend, which is `issue11131_reduced`'s
    /// shape: `read-fonts` reads a negative length and refuses the glyph. After the repair the
    /// offsets ascend, every glyph's bytes are still its own, and the order in `glyf` is the
    /// glyph order.
    ///
    /// The glyphs are simple ones with no contours — a ten-byte header apiece — because what is
    /// under test is the ordering, and `a_composite_glyphs_length_is_its_component_loop` covers
    /// the reading of an entry that is not the simplest possible.
    #[test]
    fn a_loca_whose_offsets_descend_is_rebuilt_in_glyph_order() {
        // Three ten-byte simple glyphs, each with `numberOfContours` 0 and a distinguishing
        // bounding box, laid out in `glyf` as glyph 2, then 0, then 1.
        let glyph = |mark: u8| {
            let mut bytes = vec![0u8; 10];
            bytes[3] = mark;
            bytes
        };
        let mut glyf = Vec::new();
        glyf.extend_from_slice(&glyph(2));
        glyf.extend_from_slice(&glyph(0));
        glyf.extend_from_slice(&glyph(1));
        // Where each glyph *is*, in glyph order: 10, 20, 0 — and then the table's length.
        let mut loca = Vec::new();
        for at in [10u32, 20, 0, 30] {
            loca.extend_from_slice(&at.to_be_bytes());
        }
        let mut head = vec![0u8; 54];
        head.splice(50..52, 1_u16.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, 3_u16.to_be_bytes());
        let broken = sfnt(&[
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ]);

        let repaired = repaired_loca_order(&broken).expect("the offsets descend");
        let tables = sfnt_tables(&repaired).expect("a directory");
        let (loca_at, _) = tables[b"loca".as_slice()];
        let (glyf_at, _) = tables[b"glyf".as_slice()];
        let offsets: Vec<u32> = (0..4)
            .map(|index| be32(&repaired, loca_at + index * 4).expect("in range"))
            .collect();
        assert_eq!(offsets, vec![0, 10, 20, 30], "ascending, in glyph order");
        for (index, mark) in [0u8, 1, 2].into_iter().enumerate() {
            let at = glyf_at + index * 10 + 3;
            assert_eq!(repaired[at], mark, "glyph {index} keeps its own bytes");
        }
    }

    /// Review 2492's U11, in the loader's repair: a `loca` of 2^9 glyphs alternating between the
    /// start of a `glyf` holding one 4 KiB entry and the table's end, so every even glyph repeats
    /// that entry's start and every odd one descends. Without the bound the rebuild copied the entry
    /// 2^8 times, 1 MiB from a program of about 6 KiB; it now declines once its `glyf` would pass
    /// the program's length, having copied at most that length (ADR 8744).
    #[test]
    fn a_loca_repeating_one_large_entry_is_not_rebuilt_past_the_programs_length() {
        const GLYPHS: usize = 1 << 9;
        const INSTRUCTIONS: u16 = 4060;
        // One contour of three on-curve points, padded by its instructions.
        let mut glyf = vec![0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 2];
        glyf.extend_from_slice(&INSTRUCTIONS.to_be_bytes());
        glyf.resize(glyf.len() + usize::from(INSTRUCTIONS), 0);
        glyf.extend_from_slice(&[0x01, 0x01, 0x01, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(
            glyph_length(&glyf, 0),
            Some(glyf.len()),
            "the entry measures itself"
        );
        let end = u32::try_from(glyf.len()).expect("small");
        let mut loca = Vec::new();
        for index in 0..=GLYPHS {
            let at = if index % 2 == 0 { 0 } else { end };
            loca.extend_from_slice(&at.to_be_bytes());
        }
        let mut head = vec![0u8; 54];
        head.splice(50..52, 1_u16.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, u16::try_from(GLYPHS).expect("small").to_be_bytes());
        let broken = sfnt(&[
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ]);
        let copied_before = crate::sfnt::LOCA_ORDER_COPIED.with(std::cell::Cell::get);
        let repaired = repaired_loca_order(&broken);
        let copied = crate::sfnt::LOCA_ORDER_COPIED.with(std::cell::Cell::get) - copied_before;
        assert!(repaired.is_none(), "the rebuild declines");
        assert!(
            copied <= broken.len(),
            "{copied} bytes copied for a program of {}",
            broken.len()
        );
    }

    /// A packed `glyf` under a short `loca`, as `pdfkit-814-0.pdf` and `prawn-972-1.pdf` write
    /// one: glyphs end to end, some starting at odd offsets, each offset halved and rounded down.
    ///
    /// Glyph 0 and glyph 3 are one-point simple glyphs of 17 bytes — a ten-byte header, one
    /// `endPtsOfContours`, an `instructionLength` of 0, one flag and a one-byte x and y — and
    /// glyph 1 a ten-byte glyph of no contours, so glyph 1 begins at 17 and glyph 3 at 27;
    /// glyph 2 is empty. `padded` puts a pad byte after each odd-length glyph instead, which is
    /// the well-formed table.
    fn packed_loca_fixture(padded: bool) -> Vec<u8> {
        let point = |mark: u8| {
            let mut bytes = vec![0, 1, 0, 0, 0, mark, 0, 0, 0, 0];
            // One contour ending at point 0, no instructions, one on-curve flag with one-byte
            // positive x and y, and the two coordinates.
            bytes.extend_from_slice(&[0, 0, 0, 0, 0x37, 1, 1]);
            bytes
        };
        let empty = |mark: u8| vec![0, 0, 0, 0, 0, mark, 0, 0, 0, 0];
        let mut glyf = Vec::new();
        let mut starts = Vec::new();
        for glyph in [point(10), empty(11), Vec::new(), point(13)] {
            starts.push(glyf.len());
            glyf.extend_from_slice(&glyph);
            if padded && glyf.len() % 2 == 1 {
                glyf.push(0);
            }
        }
        starts.push(glyf.len());
        let mut loca = Vec::new();
        for at in starts {
            loca.extend_from_slice(&u16::try_from(at / 2).expect("small").to_be_bytes());
        }
        let head = vec![0u8; 54];
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, 4_u16.to_be_bytes());
        sfnt(&[
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ])
    }

    #[test]
    fn halved_odd_glyph_offsets_are_restored_where_each_glyph_ends() {
        let broken = packed_loca_fixture(false);
        let repaired = repaired_loca_floor(&broken).expect("glyphs 1 and 3 start at odd offsets");
        let tables = sfnt_tables(&repaired).expect("a directory");
        let (head, _) = tables[b"head".as_slice()];
        let (loca_at, _) = tables[b"loca".as_slice()];
        let (glyf_at, _) = tables[b"glyf".as_slice()];
        assert_eq!(&repaired[head + 50..head + 52], &1_u16.to_be_bytes());
        let offsets: Vec<u32> = (0..5)
            .map(|index| be32(&repaired, loca_at + index * 4).expect("in range"))
            .collect();
        assert_eq!(offsets, vec![0, 17, 27, 27, 44]);
        for (glyph, mark) in [(0usize, 10u8), (1, 11), (3, 13)] {
            let at = glyf_at + usize::try_from(offsets[glyph]).expect("small") + 5;
            assert_eq!(repaired[at], mark, "glyph {glyph} starts at its own header");
        }
        let made: Vec<&str> = crate::sfnt::repaired_font_program_noting(&broken)
            .made
            .iter()
            .map(|class| class.name)
            .collect();
        assert_eq!(made, [crate::repair::SFNT_LOCA_FLOOR.name]);
    }

    #[test]
    fn a_short_loca_padded_to_even_starts_is_left_as_written() {
        assert_eq!(repaired_loca_floor(&packed_loca_fixture(true)), None);
    }

    /// One segment of a format 4 subtable: its codes, its `idDelta`, and the `glyphIdArray`
    /// entries it indexes, or none where it maps by the delta alone.
    type Segment<'a> = (u16, u16, i16, Option<&'a [u16]>);

    /// A `cmap` holding one (3, 1) format 4 subtable whose segments are in the order given.
    ///
    /// Written as the TrueType Reference Manual lays the format out — four parallel arrays and a
    /// `reservedPad`, then `glyphIdArray` — with each non-zero `idRangeOffset` measured from its
    /// own word, so a fixture whose segments are out of order states exactly the mapping the
    /// same segments state in order.
    fn format_4(segments: &[Segment<'_>]) -> Vec<u8> {
        let count = segments.len();
        let mut array: Vec<u16> = Vec::new();
        let mut offsets = Vec::new();
        for (index, (_, _, _, glyphs)) in segments.iter().enumerate() {
            offsets.push(glyphs.map_or(0, |_| {
                // From this segment's `idRangeOffset` word to the end of the array, then into
                // `glyphIdArray`.
                let words = count.saturating_sub(index).saturating_add(array.len());
                u16::try_from(words.saturating_mul(2)).expect("small")
            }));
            if let Some(glyphs) = glyphs {
                array.extend_from_slice(glyphs);
            }
        }
        let doubled = u16::try_from(count.saturating_mul(2)).expect("few segments");
        let length = 16_usize
            .saturating_add(count.saturating_mul(8))
            .saturating_add(array.len().saturating_mul(2));
        let length = u16::try_from(length).expect("small");
        let mut subtable = Vec::new();
        for word in [4, length, 0, doubled, 0, 0, 0] {
            subtable.extend_from_slice(&word.to_be_bytes());
        }
        let words = |pick: fn(&Segment<'_>) -> u16| -> Vec<u8> {
            segments
                .iter()
                .flat_map(|s| pick(s).to_be_bytes())
                .collect()
        };
        subtable.extend(words(|s| s.1));
        subtable.extend_from_slice(&0_u16.to_be_bytes());
        subtable.extend(words(|s| s.0));
        subtable.extend(words(|s| s.2.cast_unsigned()));
        for offset in offsets {
            subtable.extend_from_slice(&offset.to_be_bytes());
        }
        for glyph in array {
            subtable.extend_from_slice(&glyph.to_be_bytes());
        }

        let mut table = Vec::new();
        for word in [0_u16, 1, 3, 1] {
            table.extend_from_slice(&word.to_be_bytes());
        }
        table.extend_from_slice(&12_u32.to_be_bytes());
        table.extend_from_slice(&subtable);
        table
    }

    /// A format 4 subtable whose segments are out of order is read with them in order.
    ///
    /// `androidpdfviewer-12-0.pdf`'s shape: a `0000` segment written after the one ending at
    /// `00FF`. The expected glyphs are what each segment states — `A` (0x41) by its delta to
    /// 0x41 − 59 = 6, `l` (0x6C) through `glyphIdArray`'s third entry, 35, and code 0 by its
    /// delta to 0 — and before the repair the search misses `l`, which is the defect asserted
    /// rather than assumed.
    #[test]
    fn a_cmap_whose_segments_are_out_of_order_is_read_in_order() {
        let tail: [u16; 4] = [33, 34, 35, 36];
        let data = sfnt(&[(
            *b"cmap",
            format_4(&[
                (0x41, 0x49, -59, None),
                (0x6A, 0x6D, 0, Some(&tail)),
                (0x00, 0x00, 0, None),
                (0xFFFF, 0xFFFF, 1, None),
            ]),
        )]);
        let unicode = |bytes: &[u8], code: u32| {
            let font = FontRef::new(bytes).expect("readable");
            Subtables::read(&font)
                .unicode
                .and_then(|subtable| subtable.map_codepoint(code))
                .map(skrifa::GlyphId::to_u32)
        };
        assert_eq!(
            unicode(&data, 0x6C),
            None,
            "the search misses it as written"
        );

        let repaired = order(&data).expect("the segments are out of order");
        assert_eq!(unicode(&repaired, 0x41), Some(6));
        assert_eq!(unicode(&repaired, 0x6C), Some(35));
        assert_eq!(unicode(&repaired, 0x6A), Some(33));
        assert_eq!(unicode(&repaired, 0x00), Some(0));
        assert_eq!(unicode(&repaired, 0x6E), None, "no segment states 0x6E");
        assert_eq!(order(&repaired), None, "once is enough");
        let made: Vec<&str> = crate::sfnt::repaired_font_program_noting(&data)
            .made
            .iter()
            .map(|class| class.name)
            .collect();
        assert_eq!(made, [crate::repair::SFNT_CMAP_ORDER.name]);
    }

    /// Segments that overlap are two statements about one code, and their order is the only
    /// thing that would choose between them — so they are left as written.
    #[test]
    fn a_cmap_whose_segments_overlap_is_left_as_written() {
        let data = sfnt(&[(
            *b"cmap",
            format_4(&[
                (0x41, 0x6D, 0, None),
                (0x00, 0x00, 0, None),
                (0x60, 0x70, 5, None),
                (0xFFFF, 0xFFFF, 1, None),
            ]),
        )]);
        assert_eq!(order(&data), None);
    }

    /// An empty glyph stays empty, even where the table around it is scrambled.
    ///
    /// The glyph table's own standard writes a glyph with no outline by giving it and its
    /// successor the same offset, and that statement is self-consistent whatever the rest of
    /// the table does — unlike a *descending* pair, which is what the repair exists to overrule.
    /// Reading such a glyph's length from its own bytes hands it whichever entry happens to
    /// begin there, which is a real glyph and was a real defect: `issue7074_reduced.pdf` drew
    /// `Our|2015|Graduates`, a narrow mark where each space belongs, because its `loca` runs
    /// 0, 108, 0, 108, 108, … and the entry at 108 is glyph 4.
    #[test]
    fn a_glyph_whose_offset_repeats_is_empty_and_stays_empty() {
        let glyph = |mark: u8| {
            let mut bytes = vec![0u8; 10];
            bytes[3] = mark;
            bytes
        };
        let mut glyf = Vec::new();
        glyf.extend_from_slice(&glyph(1));
        glyf.extend_from_slice(&glyph(0));
        // Glyph 0 is at 10; glyph 1 is *empty*, stated by repeating glyph 2's offset; glyph 2 is
        // at 0. The pair (10, 0) is what makes the table descend and the repair run at all.
        let mut loca = Vec::new();
        for at in [10u32, 0, 0, 20] {
            loca.extend_from_slice(&at.to_be_bytes());
        }
        let mut head = vec![0u8; 54];
        head.splice(50..52, 1_u16.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, 3_u16.to_be_bytes());
        let repaired = repaired_loca_order(&sfnt(&[
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ]))
        .expect("the offsets descend");

        let tables = sfnt_tables(&repaired).expect("a directory");
        let (loca_at, _) = tables[b"loca".as_slice()];
        let (glyf_at, _) = tables[b"glyf".as_slice()];
        let offsets: Vec<u32> = (0..4)
            .map(|index| be32(&repaired, loca_at + index * 4).expect("in range"))
            .collect();
        assert_eq!(
            offsets,
            vec![0, 10, 10, 20],
            "glyph 1 keeps a length of zero rather than taking the entry at its offset"
        );
        assert_eq!(repaired[glyf_at + 3], 0, "glyph 0 keeps its own bytes");
        assert_eq!(repaired[glyf_at + 10 + 3], 1, "and so does glyph 2");
    }

    /// A font whose directory overlaps itself is refused rather than repaired.
    ///
    /// Both crashers `fuzz/fuzz_targets/sfnt.rs` produced in its first minute, as the smallest
    /// fonts that reach them. A table directory is bytes a document supplied and both repairs
    /// *write* at offsets computed from it, so the two structural rules they rely on have to be
    /// checked rather than assumed: no table begins inside the directory, and no tag is named
    /// twice.
    ///
    /// The first: a `head` pointing at the directory turned "correct `indexToLocFormat`" into
    /// two bytes written over another table's *tag*. The second: with a tag repeated,
    /// `sfnt_tables` keeps the last entry and `rewritten_sfnt` patches the first, so the repair
    /// wrote one and read the other — and `repaired_font_program` found work to do on its own
    /// output, without end.
    #[test]
    fn a_directory_that_overlaps_or_repeats_itself_is_refused() {
        let sound = || {
            let mut head = vec![0u8; 54];
            head.splice(50..52, 1_u16.to_be_bytes());
            let mut maxp = vec![0u8; 6];
            maxp.splice(4..6, 2_u16.to_be_bytes());
            let mut loca = Vec::new();
            for at in [10u32, 0, 20] {
                loca.extend_from_slice(&at.to_be_bytes());
            }
            let glyf = vec![0u8; 20];
            vec![
                (*b"head", head),
                (*b"maxp", maxp),
                (*b"loca", loca),
                (*b"glyf", glyf),
            ]
        };
        // The fixture as built is repairable, which is what makes the two refusals below mean
        // something rather than pass for want of a repair to make.
        assert!(repaired_loca_order(&sfnt(&sound())).is_some());

        // `head` moved on top of the directory: 12 + 4 x 16 = 76 bytes of it, and 8 is inside.
        let mut overlapping = sfnt(&sound());
        let entry = (0..4)
            .map(|index| 12 + index * 16)
            .find(|at| &overlapping[*at..*at + 4] == b"head")
            .expect("the fixture names head");
        overlapping[entry + 8..entry + 12].copy_from_slice(&8_u32.to_be_bytes());
        assert_eq!(
            repaired_loca_order(&overlapping),
            None,
            "a table inside the directory is a font this cannot reason about"
        );

        // A second `glyf` entry, which is the shape that made the repair non-idempotent.
        let mut repeated = sound();
        repeated.push((*b"glyf", vec![0u8; 20]));
        assert_eq!(
            repaired_loca_order(&sfnt(&repeated)),
            None,
            "one tag names one table"
        );
    }

    /// A composite glyph's length is its component loop, not a fixed size.
    ///
    /// One component with `ARG_1_AND_2_ARE_WORDS` and `WE_HAVE_A_TWO_BY_TWO` set and
    /// `MORE_COMPONENTS` clear: 10 bytes of header, 2 of flags, 2 of glyph index, 4 of
    /// arguments and 8 of transform.
    #[test]
    fn a_composite_glyphs_length_is_its_component_loop() {
        let mut glyf = vec![0xFF, 0xFF]; // numberOfContours = -1
        glyf.extend_from_slice(&[0u8; 8]); // the rest of the header
        glyf.extend_from_slice(&0x0081_u16.to_be_bytes()); // words, two-by-two, no more
        glyf.extend_from_slice(&0_u16.to_be_bytes()); // the component's glyph index
        glyf.extend_from_slice(&[0u8; 4]); // two word arguments
        glyf.extend_from_slice(&[0u8; 8]); // the 2x2 transform
        assert_eq!(glyph_length(&glyf, 0), Some(26));
    }

    /// A font whose stated format is the one its `loca` and `glyf` agree on is left alone; one
    /// stating the other of the two legal values is corrected as a byte-swapped one is, because
    /// the two lengths decide the format whatever the field says (ADR 3565).
    #[test]
    fn a_font_stating_a_legal_loca_format_is_not_touched() {
        assert_eq!(repaired_loca_format(&sfnt(&loca_fixture(1, 8))), None);
        let contradicted = sfnt(&loca_fixture(0, 8));
        let repaired = repaired_loca_format(&contradicted).expect("the lengths say long");
        let head = 12 + 16 * 4;
        assert_eq!(&repaired[head + 50..head + 52], &1_u16.to_be_bytes());
        // And a font whose offsets ascend leaves `repaired_loca_order` on its first pass, which
        // is every well-formed font and is what makes the repair cost nothing on the common path.
        assert_eq!(repaired_loca_order(&sfnt(&loca_fixture(1, 8))), None);
    }

    /// Overwrites one table record's stated `length`, leaving the table's bytes where they are.
    ///
    /// The fixture builder writes a record that agrees with its data, which is the one thing
    /// [`repaired_loca_extent`]'s subject does not: `3867363.pdf`'s `loca` record understates
    /// its own table.
    fn understate(font: &mut [u8], tag: [u8; 4], length: u32) {
        let count = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let at = (0..count)
            .map(|index| 12_usize.saturating_add(index.saturating_mul(16)))
            .find(|at| font.get(*at..at.saturating_add(4)) == Some(tag.as_slice()))
            .expect("the fixture has this table");
        let field = at.saturating_add(12);
        font[field..field.saturating_add(4)].copy_from_slice(&length.to_be_bytes());
    }

    /// A `loca` record too short for `numGlyphs + 1` entries is corrected from the table itself.
    ///
    /// `3867363.pdf`'s 3254-glyph subset states 6510 bytes of `loca` where 3255 long offsets
    /// need 13 020, and the bytes there are a whole table — ascending, ending exactly at
    /// `glyf`'s length. `skrifa` reads the record, finds it too short for `numGlyphs`, and
    /// produces no outline for any glyph at all, so the page draws blank. The fixture is that
    /// shape at fixture scale: nine long entries, a record claiming four of them.
    #[test]
    fn a_loca_record_short_of_its_own_entries_is_corrected() {
        let mut broken = sfnt(&loca_fixture(1, 8));
        understate(&mut broken, *b"loca", 18);
        let repaired =
            repaired_loca_extent(&broken).expect("the table is whole; the number is not");

        let record = 12 + 16 * 2 + 12;
        assert_eq!(&repaired[record..record + 4], &36_u32.to_be_bytes());
        assert_eq!(
            repaired.len(),
            broken.len(),
            "four bytes change, nothing else"
        );
    }

    /// The two twins that keep the correction from being a guess.
    ///
    /// A record that already holds its entries is left alone — every well-formed font — and a
    /// short record whose extended read is *not* a `loca` is refused rather than believed. The
    /// second is the whole safety of reading past a stated length: what is accepted has to
    /// ascend and has to end at `glyf`'s length, which arbitrary bytes do not.
    #[test]
    fn a_loca_extent_is_corrected_only_where_the_table_proves_itself() {
        assert_eq!(repaired_loca_extent(&sfnt(&loca_fixture(1, 8))), None);

        let mut tables = loca_fixture(1, 8);
        // The terminator no longer names `glyf`'s length, so these bytes are not that table.
        let last = tables[2].1.len() - 4;
        tables[2].1[last..].copy_from_slice(&99_u32.to_be_bytes());
        let mut broken = sfnt(&tables);
        understate(&mut broken, *b"loca", 18);
        assert_eq!(repaired_loca_extent(&broken), None);
    }

    /// A font whose lengths agree with *neither* reading keeps its own answer.
    ///
    /// The point of the two tests is that this repair can fail: a `loca` that is neither
    /// `2 × (n + 1)` nor `4 × (n + 1)` bytes long is broken in a way this cannot name, and
    /// inventing a format for it would be exactly the guess the derivation exists to avoid.
    #[test]
    fn a_font_neither_reading_explains_is_left_to_skrifa() {
        let mut tables = loca_fixture(0x0100, 8);
        // One byte short of either form.
        tables[2].1.pop();
        assert_eq!(repaired_loca_format(&sfnt(&tables)), None);
    }

    /// A `cmap` with one subtable, in format 6, under the platform and encoding IDs given.
    ///
    /// Format 6 throughout, for every platform, so that what differs between the fixtures
    /// is only the identity §9.6.5.4 selects on. A subtable format is a storage detail and
    /// `read-fonts` reads all the common ones; the platform and encoding IDs are the
    /// subclause's whole subject.
    pub(crate) fn cmap(platform: u16, encoding: u16, first_code: u16, glyphs: &[u16]) -> Vec<u8> {
        let mut subtable = Vec::new();
        subtable.extend_from_slice(&6_u16.to_be_bytes());
        let length = 10_usize.saturating_add(2_usize.saturating_mul(glyphs.len()));
        subtable.extend_from_slice(&u16::try_from(length).expect("short").to_be_bytes());
        subtable.extend_from_slice(&0_u16.to_be_bytes());
        subtable.extend_from_slice(&first_code.to_be_bytes());
        subtable.extend_from_slice(&u16::try_from(glyphs.len()).expect("few").to_be_bytes());
        for glyph in glyphs {
            subtable.extend_from_slice(&glyph.to_be_bytes());
        }

        let mut table = Vec::new();
        table.extend_from_slice(&0_u16.to_be_bytes());
        table.extend_from_slice(&1_u16.to_be_bytes());
        table.extend_from_slice(&platform.to_be_bytes());
        table.extend_from_slice(&encoding.to_be_bytes());
        table.extend_from_slice(&12_u32.to_be_bytes());
        table.extend_from_slice(&subtable);
        table
    }

    /// A version 2.0 `post` table naming one glyph, and leaving every other `.notdef`.
    pub(crate) fn post(glyph: u16, name: &str) -> Vec<u8> {
        /// How many names the format reserves before a font's own begin.
        const MACINTOSH_NAMES: u16 = 258;

        let count = glyph.saturating_add(1);
        let mut table = vec![0_u8; 32];
        table.splice(0..4, 0x0002_0000_u32.to_be_bytes());
        table.extend_from_slice(&count.to_be_bytes());
        for index in 0..count {
            let entry = if index == glyph { MACINTOSH_NAMES } else { 0 };
            table.extend_from_slice(&entry.to_be_bytes());
        }
        table.push(u8::try_from(name.len()).expect("a short name"));
        table.extend_from_slice(name.as_bytes());
        table
    }

    /// The premise of the whole algorithm, asserted rather than assumed.
    ///
    /// `skrifa`'s `Charmap` selects the best *Unicode* subtable, and a (1, 0) Macintosh one
    /// is not a Unicode mapping, so it selects nothing. Handing it a character code —
    /// which is what this crate used to do for every `TrueType` font — therefore reaches no
    /// glyph at all in a font shaped the way §9.6.5.4's own guidelines ask for. If this
    /// test ever fails, `skrifa` has changed and the reasoning in `Subtables` needs
    /// re-reading, not the code.
    #[test]
    fn a_unicode_charmap_cannot_see_a_macintosh_subtable() {
        let data = sfnt(&[(*b"cmap", cmap(1, 0, 33, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("the fixture is a readable sfnt");

        assert_eq!(font.charmap().map(33_u32), None);
        assert_eq!(symbol_glyph(&Subtables::read(&font), 33), Some(GLYPH));
    }

    /// "Otherwise, if the font contains a (1, 0) subtable, single bytes from the string
    /// shall be used to look up the associated glyph descriptions from the subtable."
    #[test]
    fn a_macintosh_subtable_is_addressed_by_the_byte_itself() {
        let data = sfnt(&[(*b"cmap", cmap(1, 0, 33, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(symbol_glyph(&subtables, 33), Some(GLYPH));
        assert_eq!(symbol_glyph(&subtables, 34), None);
    }

    /// "If the font contains a (3, 0) subtable, the range of character codes shall be one
    /// of these: 0x0000 - 0x00FF, 0xF000 - 0xF0FF, 0xF100 - 0xF1FF, or 0xF200 - 0xF2FF.
    /// Depending on the range of codes, each byte from the string shall be prepended with
    /// the high byte of the range."
    #[test]
    fn a_symbol_subtable_is_addressed_through_the_high_byte_of_its_range() {
        for high in [0x0000_u16, 0xF000, 0xF100, 0xF200] {
            let data = sfnt(&[(*b"cmap", cmap(3, 0, high | 0x41, &[GLYPH]))]);
            let font = FontRef::new(&data).expect("readable");

            assert_eq!(
                symbol_glyph(&Subtables::read(&font), 0x41),
                Some(GLYPH),
                "a (3, 0) subtable in the {high:#06x} range was not found"
            );
        }
    }

    /// "A character code shall be first mapped to a glyph name … the glyph name shall then
    /// be mapped to a Unicode value by consulting the Adobe Glyph List … finally, the
    /// Unicode value shall be mapped to a glyph description according to the (3, 1)
    /// subtable."
    #[test]
    fn a_unicode_subtable_is_reached_through_the_adobe_glyph_list() {
        // U+00E9, which the Adobe Glyph List spells `eacute`.
        let data = sfnt(&[(*b"cmap", cmap(3, 1, 0x00E9, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "eacute"),
            Some(GLYPH)
        );
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "egrave"),
            None
        );
    }

    /// "The glyph name shall then be mapped back to a character code according to the
    /// standard Roman encoding used on Mac OS."
    ///
    /// The name and the code are chosen where Mac OS Roman and every other encoding
    /// disagree: `eacute` is code 142 there and 233 in `WinAnsiEncoding`. A route reaching
    /// this subtable with the wrong encoding's code finds nothing, rather than finding a
    /// plausible wrong glyph — which is why the fixture covers only the one code.
    #[test]
    fn a_macintosh_subtable_is_reached_through_mac_os_roman() {
        let data = sfnt(&[(*b"cmap", cmap(1, 0, 142, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "eacute"),
            Some(GLYPH)
        );
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "adieresis"),
            None
        );
    }

    /// "In any of these cases, if the glyph name cannot be mapped as specified, the glyph
    /// name shall be looked up in the font program's `post` table."
    ///
    /// `gid2436` is the shape that motivated keeping unrecognised `/Differences` names at
    /// all: a subsetter's convention for naming a glyph by index, which no encoding and no
    /// character set knows, and which the font itself may nonetheless carry.
    #[test]
    fn a_name_no_encoding_knows_is_found_in_the_post_table() {
        let data = sfnt(&[
            (*b"cmap", cmap(3, 1, 0x00E9, &[1])),
            (*b"post", post(GLYPH, "gid2436")),
        ]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(PostNames::new(&font).glyph("gid2436"), Some(GLYPH));
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "gid2436"),
            Some(GLYPH)
        );
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "gid9999"),
            None
        );
    }

    /// A suffixed name is not one the Adobe Glyph List holds, so the `post` table decides.
    ///
    /// §9.6.5.4 sends a glyph name "to a Unicode value by consulting the Adobe Glyph List and
    /// Adobe Glyph List for New Fonts", and then to the `post` table "if the glyph name cannot
    /// be mapped as specified". Those are two *lists*, and neither holds an entry containing a
    /// FULL STOP — but the wider Adobe Glyph List *Specification* carries an algorithm for
    /// unlisted names that strips everything after the first period, which `read_fonts`
    /// implements and which answers `o` for `o.sc`. That answer is a real letter, so it hid
    /// the clause's own next step behind it and `issue215.pdf` drew `openmagazin` in lower
    /// case where four references draw small capitals — which the file itself confirms, by
    /// mapping those codes to U+F76F and its neighbours, the private-use block Adobe assigns
    /// to small capitals.
    ///
    /// The fixture puts both glyphs in reach so that a wrong order is a wrong answer rather
    /// than a missing one: the (3, 1) subtable holds `o` at glyph 1 and the `post` table names
    /// glyph 7 `o.sc`.
    #[test]
    fn a_suffixed_glyph_name_reaches_the_program_rather_than_its_base_letter() {
        let data = sfnt(&[
            (*b"cmap", cmap(3, 1, 0x006F, &[1])),
            (*b"post", post(GLYPH, "o.sc")),
        ]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "o.sc"),
            Some(GLYPH)
        );
        // And the unsuffixed name still takes the clause's first route.
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "o"),
            Some(1)
        );
        // A suffixed name the program does not carry falls back to the base letter, which
        // is a recovery rather than the clause's route — better than drawing nothing, and
        // last precisely because it is not what the subclause says.
        assert_eq!(
            named_glyph(&PostNames::new(&font), &subtables, "o.alt"),
            Some(1)
        );
    }

    /// A name the Adobe Glyph List Specification *derives* a character from, rather than lists,
    /// is one the lists cannot map, so the `post` table decides before the derivation.
    ///
    /// §9.6.5.4 names two lists and then sends a name they cannot map to `post`. `uni0041` is
    /// in neither list: the specification's algorithm derives U+0041 from its shape. The fixture
    /// puts both answers in reach — the (3, 1) subtable holds U+0041 at glyph 5 and the `post`
    /// table names glyph 7 `uni0041` — so the clause's order is glyph 7. The `u` form is the same
    /// rule, and the derivation still answers a name the program does not carry.
    #[test]
    fn a_derived_glyph_name_reaches_the_post_table_before_its_derived_character() {
        let data = sfnt(&[
            (*b"cmap", cmap(3, 1, 0x0041, &[5])),
            (*b"post", post(GLYPH, "uni0041")),
        ]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);
        let names = PostNames::new(&font);

        assert_eq!(named_glyph(&names, &subtables, "uni0041"), Some(GLYPH));
        // A listed name still takes the clause's first route.
        assert_eq!(named_glyph(&names, &subtables, "A"), Some(5));
        // A derived name the program does not carry falls back to the derivation.
        assert_eq!(named_glyph(&names, &subtables, "u0041"), Some(5));
    }

    /// The mapping of this processor's choosing reaches a subtable §9.6.5.4 never names.
    ///
    /// `issue5501.pdf` carries its whole byte-to-glyph mapping in a (0, 0) subtable, which
    /// the subclause does not mention and which is the only correct answer for that font.
    #[test]
    fn the_last_resort_asks_every_subtable_including_unnamed_ones() {
        let data = sfnt(&[(*b"cmap", cmap(0, 0, 4, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("readable");
        let subtables = Subtables::read(&font);

        assert_eq!(symbol_glyph(&subtables, 4), None, "not a (3, 0) or (1, 0)");
        assert_eq!(as_character(&subtables, 4), Some(GLYPH));
    }

    /// A symbolic font's private-use convention, which predates this algorithm here.
    #[test]
    fn the_last_resort_also_tries_the_private_use_area() {
        let data = sfnt(&[(*b"cmap", cmap(3, 1, 0xF041, &[GLYPH]))]);
        let font = FontRef::new(&data).expect("readable");

        assert_eq!(as_character(&Subtables::read(&font), 0x41), Some(GLYPH));
    }

    /// The two tiers below §9.6.5.4's own are recorded, and only they are.
    ///
    /// ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 forbid a conforming file from
    /// needing them, so which codes took them has to survive the building of the table. The fixture
    /// is the corpus's `6-2-11-8-t01-fail-b` in miniature: a nonsymbolic font with
    /// `WinAnsiEncoding`, whose code 0x41 reaches a glyph through the subclause's own steps — the
    /// encoding names it `A`, the Adobe Glyph List makes that U+0041, the (3, 1) subtable maps it —
    /// and whose code 0x00 the encoding names nothing at all, so only the processor's choice of
    /// offering the code as a character reaches anything.
    #[test]
    fn only_the_reader_chosen_tiers_are_recorded() {
        let mut glyphs = vec![0_u16; 0x42];
        glyphs[0x00] = 5;
        glyphs[0x41] = GLYPH;
        let data = sfnt(&[(*b"cmap", cmap(3, 1, 0, &glyphs))]);
        let (document, dict) = font_dictionary("/Encoding /WinAnsiEncoding");

        let (table, _, chosen) =
            truetype_code_table(&document, &dict, None, &data, &ToUnicode::default(), "F0")
                .expect("the fixture loads");

        assert_eq!(table[0x41], Some(GLYPH));
        assert!(
            !chosen.contains(0x41),
            "the encoding, the Adobe Glyph List and the (3, 1) subtable are the clause's own \
             steps"
        );
        assert_eq!(table[0x00], Some(5));
        assert!(
            chosen.contains(0x00),
            "WinAnsiEncoding names no glyph for code 0, so only the last resort reached one"
        );
    }

    /// §9.6.5.4 ignores a symbolic font's `/Encoding`, so its names reach a glyph only through
    /// the recovery below the code-as-character tier: never for a code that tier answers, and
    /// recorded as reader-chosen where they do answer. The names kept for §9.10.2 are the ones
    /// a glyph was selected by.
    #[test]
    fn a_symbolic_fonts_ignored_encoding_is_a_recorded_recovery_only() {
        // (3, 1) from U+0041: `A` is glyph 1, `B` glyph 2.
        let data = sfnt(&[(*b"cmap", cmap(3, 1, 0x41, &[1, 2]))]);
        let body = b"1 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /Fixture \
             /Encoding << /Differences [1 /B 65 /B] >> /FontDescriptor << /Flags 4 >> >>\nendobj\n";
        let (document, dict) = crate::fixture::document_of(&[body.as_slice()]);
        let descriptor = document.get_key(&dict, "FontDescriptor");
        let (table, names, chosen) = truetype_code_table(
            &document,
            &dict,
            descriptor.as_dict(),
            &data,
            &ToUnicode::default(),
            "F1",
        )
        .expect("the fixture loads");

        assert_eq!(
            table[0x41],
            Some(1),
            "code 65 as U+0041, whatever /Differences says"
        );
        assert!(chosen.contains(0x41));
        assert_eq!(names[0x41], "", "no name selected code 65's glyph");
        assert_eq!(
            table[1],
            Some(2),
            "code 1 is no character, so the ignored name answers"
        );
        assert!(chosen.contains(1), "and the answer is the reader's choice");
        assert_eq!(
            names[1], "B",
            "the name that selected the glyph is kept for §9.10.2"
        );
    }

    /// A `cmap` table of several format 6 subtables, each `(platform, encoding, first code,
    /// glyphs)`, listed in the order given.
    fn cmap_of(subtables: &[(u16, u16, u16, &[u16])]) -> Vec<u8> {
        let bodies: Vec<Vec<u8>> = subtables
            .iter()
            .map(|&(platform, encoding, first, glyphs)| {
                cmap(platform, encoding, first, glyphs)
                    .get(12..)
                    .expect("one record")
                    .to_vec()
            })
            .collect();
        let mut table = Vec::new();
        table.extend_from_slice(&0_u16.to_be_bytes());
        table.extend_from_slice(&u16::try_from(subtables.len()).expect("few").to_be_bytes());
        let mut offset = 4_usize.saturating_add(8_usize.saturating_mul(subtables.len()));
        for (&(platform, encoding, _, _), body) in subtables.iter().zip(&bodies) {
            table.extend_from_slice(&platform.to_be_bytes());
            table.extend_from_slice(&encoding.to_be_bytes());
            table.extend_from_slice(&u32::try_from(offset).expect("small").to_be_bytes());
            offset = offset.saturating_add(body.len());
        }
        for body in bodies {
            table.extend_from_slice(&body);
        }
        table
    }

    /// A named-route code no step of §9.6.5.4 reaches is drawn through the character its
    /// `/ToUnicode` states, and not as a code of a subtable listed earlier.
    ///
    /// The shape of the witness in ADR 1943: `WinAnsiEncoding` names code 0xA0 `space`, the
    /// subset holds no glyph for U+0020, and its (1, 0) subtable — listed first, as the table's
    /// order requires — maps byte 0xA0 to a visible glyph. The `/ToUnicode` says U+00A0 and the
    /// (3, 1) subtable has the glyph for that, which is the one drawn; the code is still recorded
    /// as reached by a mapping of this processor's choosing, because it is one.
    #[test]
    fn a_named_code_is_drawn_through_the_character_its_to_unicode_states() {
        /// The visible glyph the (1, 0) subtable maps byte 0xA0 to.
        const SUPERSCRIPT: u16 = 9;
        let mac = [SUPERSCRIPT];
        let unicode = [GLYPH];
        let data = sfnt(&[(
            *b"cmap",
            cmap_of(&[(1, 0, 0xA0, &mac), (3, 1, 0xA0, &unicode)]),
        )]);
        let (document, dict) = font_dictionary("/Encoding /WinAnsiEncoding");
        let stated = ToUnicode::parse(
            b"1 begincodespacerange <00> <ff> endcodespacerange \
              1 beginbfchar <a0> <00a0> endbfchar",
        );

        let (table, _, chosen) = truetype_code_table(&document, &dict, None, &data, &stated, "F0")
            .expect("the fixture loads");
        assert_eq!(
            table[0xA0],
            Some(GLYPH),
            "the character the file states, not byte 0xA0"
        );
        assert!(
            chosen.contains(0xA0),
            "still a mapping of this processor's choosing"
        );

        let (table, _, chosen) =
            truetype_code_table(&document, &dict, None, &data, &ToUnicode::default(), "F0")
                .expect("the fixture loads");
        assert_eq!(
            table[0xA0],
            Some(SUPERSCRIPT),
            "without a statement the code is offered to every subtable, as before"
        );
        assert!(chosen.contains(0xA0));
    }

    /// ISO 32000-2 §9.6.5.4, for a font whose descriptor sets the Nonsymbolic flag:
    ///
    /// > In any of these cases, if the glyph name cannot be mapped as specified, the glyph name
    /// > shall be looked up in the font program's "post" table (if one is present) and the
    /// > associated glyph description shall be used.
    ///
    /// The (1, 0) subtable is a whole array of 256 slots and every one holds glyph 0, which is how
    /// that format says it maps nothing; `post` names glyph 7 `A`. A code neither maps keeps the
    /// `.notdef` its slot states.
    #[test]
    fn a_cmap_slot_holding_glyph_0_sends_the_name_to_the_post_table() {
        let empty = [0_u16; 256];
        for (platform, encoding) in [(1, 0), (3, 1)] {
            let data = sfnt(&[
                (*b"cmap", cmap(platform, encoding, 0, &empty)),
                (*b"post", post(GLYPH, "A")),
            ]);
            let (document, dict) = font_dictionary("/Encoding /MacRomanEncoding");
            let (table, _, chosen) =
                truetype_code_table(&document, &dict, None, &data, &ToUnicode::default(), "F0")
                    .expect("the fixture loads");
            assert_eq!(table[0x41], Some(GLYPH), "({platform}, {encoding})");
            assert!(!chosen.contains(0x41), "`post` is the clause's own step");
            assert_eq!(
                table[0x42],
                Some(0),
                "nothing maps `B`, and its slot says so"
            );
            assert!(!chosen.contains(0x42), "no reader's choice drew it");
        }
    }

    /// The clause's four ranges of a (3, 0) subtable, where the subtable spans two of them and
    /// holds glyph 0 throughout the first: the code's glyph is the one the second maps.
    #[test]
    fn an_empty_slot_in_one_symbol_range_does_not_hide_the_next() {
        // 0x0041 to glyph 0 and 0xF041 to the glyph, each by its segment's delta.
        let delta = GLYPH.wrapping_sub(0xF041).cast_signed();
        let data = sfnt(&[(
            *b"cmap",
            under(
                (3, 0),
                format_4(&[
                    (0x41, 0x41, -0x41, None),
                    (0xF041, 0xF041, delta, None),
                    (0xFFFF, 0xFFFF, 1, None),
                ]),
            ),
        )]);
        let font = FontRef::new(&data).expect("readable");
        assert_eq!(symbol_glyph(&Subtables::read(&font), 0x41), Some(GLYPH));
    }

    /// `table`, a `cmap` of one subtable, with its record's platform and encoding IDs replaced.
    fn under((platform, encoding): (u16, u16), mut table: Vec<u8>) -> Vec<u8> {
        table[4..6].copy_from_slice(&platform.to_be_bytes());
        table[6..8].copy_from_slice(&encoding.to_be_bytes());
        table
    }

    /// A name nothing maps leaves its code on the `.notdef` the code's own slot states: the reading
    /// this processor chooses, the code as a character of the private-use range, is not asked for a
    /// code the program says it has no glyph for.
    #[test]
    fn a_code_whose_slot_is_empty_is_given_no_glyph_of_a_readers_choosing() {
        let empty = [0_u16; 256];
        let data = sfnt(&[(
            *b"cmap",
            cmap_of(&[(1, 0, 0, &empty), (3, 1, 0xF001, &[GLYPH])]),
        )]);
        let (document, dict) = font_dictionary(
            "/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [1 /uni4E00] >>",
        );
        let (table, _, _) =
            truetype_code_table(&document, &dict, None, &data, &ToUnicode::default(), "F0")
                .expect("the fixture loads");
        assert_eq!(table[1], Some(0));
    }

    /// A font with no `cmap` at all is the only one whose codes may be glyph indices.
    #[test]
    fn only_a_font_without_a_cmap_has_no_subtables_to_ask() {
        let with = sfnt(&[(*b"cmap", cmap(1, 0, 33, &[GLYPH]))]);
        let without = sfnt(&[(*b"post", post(GLYPH, "gid2436"))]);

        let font = FontRef::new(&with).expect("readable");
        assert!(Subtables::read(&font).all.is_some());
        let font = FontRef::new(&without).expect("readable");
        assert!(Subtables::read(&font).all.is_none());
    }

    /// A `glyf` program whose glyph `i` is a composite of the glyphs `components(i)` names, and
    /// empty where that names none.
    ///
    /// Each component has byte arguments and no scale, the smallest the TrueType Reference
    /// Manual's `glyf` table describes: ten bytes of header and six a component, so a chain of
    /// every glyph index a `u16` holds is about a megabyte.
    fn composite_fixture(glyphs: u16, components: impl Fn(u16) -> Vec<u16>) -> Vec<u8> {
        /// The flag that says another component follows this one.
        const MORE_COMPONENTS: u16 = 0x0020;
        let mut glyf = Vec::new();
        let mut loca = Vec::new();
        for glyph in 0..glyphs {
            loca.extend_from_slice(&u32::try_from(glyf.len()).expect("small").to_be_bytes());
            let parts = components(glyph);
            if parts.is_empty() {
                continue;
            }
            glyf.extend_from_slice(&(-1_i16).to_be_bytes());
            glyf.extend_from_slice(&[0; 8]);
            for (at, part) in parts.iter().enumerate() {
                let flags = if at.saturating_add(1) < parts.len() {
                    MORE_COMPONENTS
                } else {
                    0
                };
                glyf.extend_from_slice(&flags.to_be_bytes());
                glyf.extend_from_slice(&part.to_be_bytes());
                glyf.extend_from_slice(&[0, 0]);
            }
        }
        loca.extend_from_slice(&u32::try_from(glyf.len()).expect("small").to_be_bytes());
        let mut head = vec![0u8; 54];
        head.splice(50..52, 1_u16.to_be_bytes());
        let mut maxp = vec![0u8; 6];
        maxp.splice(4..6, glyphs.to_be_bytes());
        sfnt(&[
            (*b"head", head),
            (*b"maxp", maxp),
            (*b"loca", loca),
            (*b"glyf", glyf),
        ])
    }

    /// A composite that reaches itself is found, at the glyph that closes the circle (ADR 1411).
    #[test]
    fn a_composite_that_includes_itself_is_named_at_the_glyph_that_closes_the_cycle() {
        // 0 -> 1 -> 2 -> 1
        let font = composite_fixture(3, |glyph| vec![if glyph == 2 { 1 } else { glyph + 1 }]);
        assert_eq!(crate::sfnt::composite_cycle(&font, 0), Some(1));
        // A chain that ends in an empty glyph has a depth, and so no cycle.
        let font = composite_fixture(3, |glyph| if glyph < 2 { vec![glyph + 1] } else { vec![] });
        assert_eq!(crate::sfnt::composite_cycle(&font, 0), None);
        // A glyph reached twice by two routes is a diamond, not a cycle.
        let font = composite_fixture(4, |glyph| match glyph {
            0 => vec![1, 2],
            1 | 2 => vec![3],
            _ => vec![],
        });
        assert_eq!(crate::sfnt::composite_cycle(&font, 0), None);
    }

    /// The walk is linear in the component references it meets, over the deepest chain a `u16`
    /// can number.
    ///
    /// Principle 3's time budget, `doc/todo/10`'s class: a program is a document's stream, so the
    /// depth and breadth of its component graph are the file's to choose, and the question is
    /// asked for every code a page shows that reached no outline. Every glyph here is on one
    /// chain of 65 534 and also names the empty last glyph fifteen times, so a walk that scanned
    /// the path for each reference would make about thirty-two billion comparisons for one code
    /// out of a program of six megabytes — tens of seconds in this build. A lookup per reference
    /// is well inside the bound, which is loose for a loaded machine.
    #[test]
    fn the_deepest_composite_chain_is_walked_in_linear_time() {
        let last = u16::MAX - 1;
        let wide = |next: u16| {
            let mut parts = vec![next];
            parts.extend(std::iter::repeat_n(last, 15));
            parts
        };
        let font = composite_fixture(u16::MAX, |glyph| {
            if glyph < last - 1 {
                wide(glyph + 1)
            } else {
                vec![]
            }
        });
        let started = std::time::Instant::now();
        assert_eq!(crate::sfnt::composite_cycle(&font, 0), None);
        // And closing the chain on its first glyph is a cycle found at the far end of the path.
        let font = composite_fixture(u16::MAX, |glyph| match glyph.cmp(&(last - 1)) {
            std::cmp::Ordering::Less => wide(glyph + 1),
            std::cmp::Ordering::Equal => vec![0],
            std::cmp::Ordering::Greater => vec![],
        });
        assert_eq!(crate::sfnt::composite_cycle(&font, 0), Some(0));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "two walks of 65 534 glyphs took {:?}",
            started.elapsed()
        );
    }
    include!("truetype_flags_audit.rs");
}
