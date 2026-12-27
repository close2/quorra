//! The `/ToUnicode` `CMap` a font's own encoding derives, for the fonts a Level U file needs it on.
//!
//! # What may be derived, and what may not
//!
//! ISO 19005-2 section 6.2.11.7.2 requires a `/ToUnicode` `CMap` on every font a Level A or Level U
//! file uses, with four exemptions, and requires the values it states to be usable ones.
//! `doc/pdf-a-conversion-limits.md` section 4.3 draws the line this file is built on: what can be
//! *derived* is a `CMap` written from a font's own encoding where the glyph names are the standard
//! ones; what cannot is a guess, and a code whose meaning is not derivable is a refusal rather
//! than an invention. `doc/questions/A48`'s line governs — state an interpretation the standard
//! defines, never fill in an absence.
//!
//! So the derivation is exactly **§9.10.2's second method**, applied to the codes a content stream
//! actually showed:
//!
//! > If the font is a simple font and the glyph selection algorithm (see 9.6.5, "Character
//! > encoding") uses a glyph name, that name can be looked up in the Adobe Glyph List and Adobe
//! > Glyph List for New Fonts to obtain the corresponding Unicode value.
//!
//! The name comes from `pdf_font`'s own reading of that mapping, which is the same table the
//! renderer selected the glyph with less the names that renderer had to assume (ADR 10001), and it is turned into characters by the Adobe Glyph List
//! Specification's algorithm — so a ligature name and a variant suffix resolve, and a private
//! name resolves to nothing at all. A code nothing in the file answers for is left to
//! [`unknown`]: at a loss the profile accepts it reads as U+FFFD, and without that the font is refused.
//! A table that merely left it out would say that the code means nothing, which is worse than the
//! absent entry the clause is complaining about.
//!
//! # A composite font, and every code no name answers for
//!
//! §9.10.2's second method turns on a *glyph name*, and only a simple font selects its glyph by
//! one. A Type 0 font's codes reach a CID, which §9.7.4.2 makes an index into the glyphs of the
//! font that defined it and which therefore says nothing about any character; the clause's third
//! method is for the registered collections, and ISO 19005-2 section 6.2.11.7.2 exempts four of
//! those outright. What such a font can still state is its own `/ToUnicode` and the Unicode `cmap` of
//! the program it embeds, and [`unknown::map_of_every_code`] reads both before it says that a code is
//! unknown.
//!
//! **Which source answers first is stated in one place**, `pdf_font::LoadedFont::stated_text`
//! (ADR 10098), and what the archive may say of a code by it is decided in one place, [`said`], which
//! every route here asks (ADR 10302). The derivation by names is taken where the map and the names,
//! the first two sources, answer for every shown code; a Type 3 font has only those two.
//!
//! **The font's kind is what decides which way it goes, rather than how wide a code came out.** The two
//! disagree for a composite font whose text happens to show small CIDs: every code fits in a byte,
//! and a rule written about the byte would send such a font to a refusal about *glyph names* —
//! which is a sentence about a construction the font does not have. So `/Subtype /Type0` is asked
//! first and the width check behind it is defence, not the rule (ADR 1115).
//!
//! # A Type 3 font is a simple font, and its `/CharProcs` names are the ones §9.10.2 asks for
//!
//! §9.6.4 makes a Type 3 glyph a content stream rather than a program, so `pdf_font` refuses to
//! load one at all and there is no encoding table to ask. The names are in the file all the same:
//! the clause requires such a font to state an `/Encoding` dictionary whose `/Differences` array
//! describes its whole encoding, and *that array is the glyph selection* §9.10.2's second method
//! is about. ISO 19005-2 section 6.2.11.7.2's second exemption names Type 3 beside Type 1 for the
//! same reason. `pdf_archive::type3_encoding` is the one reading of that array, shared with the
//! validator that judges the exemption by it.
//!
//! # What the producer already said is kept
//!
//! Where a font's own `/ToUnicode` states a usable value for a code, that value is carried into
//! the derived `CMap` unchanged. It is the producer's statement about their own file and this
//! converter has no better evidence than the person who made the document; what is replaced is
//! only the codes the clause calls placeholders — zero, U+FEFF and U+FFFE — and the codes the
//! table never held. A U+FFFD of the producer's own is no refused value and says that the character
//! is unknown: a glyph name or the program answers before it, and it stays where neither does.
//!
//! The map read is the one the stream states with the map its `/UseCMap` names (§9.10.3), which
//! holds the codes the stream does not repeat.

use core::fmt::Write as _;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::Survey;
use pdf_archive::{Part, Target};
use pdf_font::LoadedFont;
use pdf_font::cmap::Code;
use pdf_font::encoding::{self, SymbolicEncoding};
use pdf_font::stated::{unusable_value_of, unusable_values};
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, serialize::flate_encode};

use super::COMPRESSION_LEVEL;
use super::decision::Because;
use super::prepare::Spare;

mod added;
pub(super) mod beside_encoding;
pub(super) mod by_code;
mod placeholders;
pub(super) mod said;
pub(super) mod unknown;

/// The three values ISO 19005-2 section 6.2.11.7.2 names as placeholders rather than mappings.
///
/// Zero because the clause asks for values greater than it, and the other two because a
/// `/ToUnicode` destination is UTF-16BE (§9.10.3) — so either of them is a producer having
/// written the byte-order mark where the character belonged.
pub(super) const UNUSABLE: [char; 3] = ['\u{0}', '\u{FEFF}', '\u{FFFE}'];

/// The `/ToUnicode` `CMaps` this conversion is in a position to write.
pub(super) struct DerivedMaps {
    /// The stream each font's `/ToUnicode` is to name, keyed by the font object.
    pub(super) at: BTreeMap<ObjectId, ObjectId>,
    /// The streams themselves, in the source's numbering, for the walk to add.
    pub(super) written: BTreeMap<ObjectId, Object>,
    /// The fonts whose map holds a placeholder or a character this reader counted on to, or at part 4
    /// leaves out a code this reader read a character for, by the font object ([`unknown`]).
    pub(super) unknown: BTreeMap<ObjectId, unknown::UnknownCharacters>,
    /// The fonts whose map is the producer's own without its placeholders: the others' hold only what
    /// this reader read.
    pub(super) the_producers: BTreeSet<ObjectId>,
    /// One line for each font whose own map was based on a map this reader did not read, where the
    /// map written stands in its place without that base ([`base_left_out`]).
    pub(super) bases_left_out: Vec<String>,
}

/// How many fonts the history's entry names before it says there are more, so that a document of a
/// thousand fonts does not fill its packet with them.
const MOST_NAMED: usize = 20;

impl DerivedMaps {
    /// Puts the map `beside` in the place of the one written for the font `id`, with what it loses:
    /// `false` where none was written for that font.
    ///
    /// Both hold what the file states of every code shown. That one also answers for the codes the
    /// first leaves out, which the encoding written beside it would name ([`beside_encoding`]).
    pub(super) fn replaced_by(
        &mut self,
        id: ObjectId,
        beside: Object,
        lost: Option<unknown::UnknownCharacters>,
    ) -> bool {
        let Some(at) = self.at.get(&id) else {
            return false;
        };
        self.written.insert(*at, beside);
        self.unknown.remove(&id);
        self.unknown.extend(lost.map(|lost| (id, lost)));
        true
    }

    /// What the file's own `xmpMM:History` says of these maps ([`history_of`]).
    pub(super) fn history(&self) -> Option<String> {
        history_of(&self.unknown.values())
    }
}

/// What the file's own `xmpMM:History` says of the maps of `fonts` that leave out a character this
/// reader read (ADR 10279), or state one it counted on to (ADR 10626); `None` where none does.
///
/// A map that holds U+FFFD for a code says itself that the character is unknown, and takes no entry (ADR
/// 10021). One that leaves the code out says nothing, and one that states this reader's character says it
/// as though the producer had, so the history tells them.
pub(super) fn history_of<'a>(
    fonts: &(impl Iterator<Item = &'a unknown::UnknownCharacters> + Clone),
) -> Option<String> {
    let of = |what: &str, loss: super::Loss, which: fn(&unknown::UnknownCharacters) -> bool| {
        let mut fonts = fonts.clone().filter(|font| which(font));
        let named: Vec<String> = fonts
            .by_ref()
            .take(MOST_NAMED)
            .map(unknown::UnknownCharacters::describe)
            .collect();
        let more = match fonts.count() {
            0 => String::new(),
            more => format!("; and {more} more font(s)"),
        };
        (!named.is_empty())
            .then(|| format!("{what}; loss {}: {}{more}", loss.word(), named.join("; ")))
    };
    let entries: Vec<String> = [
        of(
            "ToUnicode maps written again leave out characters this converter read",
            super::Loss::UnknownCharacter,
            |font| font.left_out,
        ),
        of(
            "ToUnicode maps written hold characters this converter counted on to",
            super::Loss::CountedCharacter,
            |font| font.written > 0,
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!entries.is_empty()).then(|| entries.join("; "))
}

/// Derives a `/ToUnicode` `CMap` for each of the fonts the validator named, or restates the
/// producer's own without its placeholders where nothing can be derived and `target` admits the
/// codes it leaves unmapped ([`placeholders`], ADR 2294).
///
/// `fonts` is the set of font objects the two Unicode requirements failed at, taken from the
/// validator's own findings — **not** from a walk of this converter's own. The clause has four
/// exemptions and reading them is `pdf_archive`'s job; a converter that decided for itself which
/// fonts need a `CMap` would be re-deriving the reading, and would write one into a font the
/// standard excuses.
///
/// `counting` is what becomes of a code this reader counted on to a character for (ADR 10626).
///
/// `constructed` is the appearance streams the conversion will write, walked with the pages
/// ([`Survey::with_appearances`]).
///
/// # Errors
///
/// The refusal the requirements a `CMap` would have answered take: `NotThisTarget` where the file
/// states no character for a code it shows and Level U is out of reach whatever is built,
/// `NotBuiltYet` where a route this converter lacks, or a resource it ran out of, stopped it
/// (ADR 8485). **All or nothing across the document**: a file whose second font is
/// underivable is refused rather than half-converted, because the requirement is stated of every
/// font and a file meeting it for one of two has not met it.
pub(super) fn derive(
    document: &Document,
    constructed: &BTreeMap<ObjectId, Object>,
    fonts: &[ObjectId],
    (target, counting): (Target, unknown::Counting),
    as_read: bool,
    spare: &mut Spare,
) -> Result<DerivedMaps, Because> {
    if fonts.is_empty() {
        return Err(Because::NotBuiltYet(NO_FONT_NAMED));
    }
    // The appearances the conversion constructs are walked with the pages, because the codes a
    // field's value shows in a `/DR` font are codes the written file shows in it (ADR 6629).
    let survey = Survey::with_appearances(document, constructed);
    // **The survey is walked once and read by object**, whatever the number of fonts: the fonts
    // are the requirements' whole population (`doc/adr/2616`), up to `pdf_archive::MAX_NAMED`,
    // and a search of the survey's fonts for each — or a second walk for each, which the
    // restatement's question used to be — would cost the fonts times the document (trap 305).
    let mut complete: BTreeMap<ObjectId, &pdf_archive::survey::SelectedFont> = BTreeMap::new();
    let mut selected: BTreeSet<ObjectId> = BTreeSet::new();
    for used in survey.fonts() {
        let Some(id) = used.id else {
            continue;
        };
        selected.insert(id);
        if used.shown_complete {
            complete.entry(id).or_insert(used);
        }
    }
    let mut maps = DerivedMaps {
        at: BTreeMap::new(),
        written: BTreeMap::new(),
        unknown: BTreeMap::new(),
        the_producers: BTreeSet::new(),
        bases_left_out: Vec::new(),
    };
    for id in fonts {
        let used = complete.get(id).copied();
        // Either no content stream selected this font — in which case there is no set of
        // referenced codes to write a CMap over — or the survey's own budget stopped before its
        // strings were read, in which case the set is a prefix and a CMap built on it would be
        // silently short.
        let derived = used
            .ok_or(Because::NotBuiltYet(CODES_NOT_KNOWN))
            .and_then(|used| derive_one(document, used, target))
            .map(|mapping| cmap_stream(&mapping));
        let stream = match derived {
            Ok(stream) => stream,
            Err(why) => {
                let unread = selected.contains(id) || survey.content_unread();
                let written =
                    restated_or_read(document, (*id, used), unread, (target, counting), as_read)
                        .ok_or(why)?;
                maps.unknown.extend(written.left.map(|left| (*id, left)));
                if written.the_producers {
                    maps.the_producers.insert(*id);
                }
                written.stream
            }
        };
        maps.bases_left_out
            .extend(base_left_out(document, *id, &stream, as_read));
        let at = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        maps.written.insert(at, stream);
        maps.at.insert(*id, at);
    }
    Ok(maps)
}

/// What the report says of the font `id`, whose own `/ToUnicode` the map `written` replaces, where
/// this reader did not read that map, or one it is based on, and `written` names no base: what the
/// unread map says of a code is then in the archive no more, whether a page shows the code or not
/// (ADR 10224). Which of the two it was is said, since only the second is a base's (ADR 10280).
/// `None` where every map was read, since `written` answers for them, and where the map is also
/// written as read (`as_read`), whose own line says it ([`super::font_maps`]).
fn base_left_out(
    document: &Document,
    id: ObjectId,
    written: &Object,
    as_read: bool,
) -> Option<String> {
    let font = document.get(id);
    let dict = super::sites::dictionary_of(&font)?;
    dict.get("ToUnicode")?;
    let read = pdf_font::to_unicode(document, dict);
    let why = read.unread_map()?;
    let still_named = written
        .as_stream()
        .is_some_and(|map| map.dict.get("UseCMap").is_some());
    if still_named || (read.damaged() && as_read) {
        return None;
    }
    let base_font = document.get_key(dict, "BaseFont");
    let name = base_font.as_name().map_or_else(String::new, |name| {
        format!(" ({})", String::from_utf8_lossy(name.as_bytes()))
    });
    let without = if its_own_data_is_unread(&read) {
        "written again without what was not read of it"
    } else {
        "written again without the map it was based on, which was not read"
    };
    Some(format!(
        "font object {} {}{name}: ToUnicode {without}: {}",
        id.number,
        id.generation,
        why.describe()
    ))
}

/// Whether it is the font's own `/ToUnicode`, read as `read`, that did not decode whole, and not one it
/// is based on: a base that did not is in the chain and says so itself.
pub(super) fn its_own_data_is_unread(read: &ToUnicode) -> bool {
    read.unread_map() == Some(MapUnread::NotDecoded)
        && read.base().is_none_or(|base| base.unread_map().is_none())
}

/// What [`restated_or_read`] writes for one font.
struct RestatedOrRead {
    /// The `/ToUnicode` stream.
    stream: Object,
    /// The codes it holds U+FFFD for, or leaves out though this reader read a character.
    left: Option<unknown::UnknownCharacters>,
    /// Whether it is the producer's own map without its placeholders.
    the_producers: bool,
}

/// The map of a font whose names do not answer for every code shown in it, with what it holds
/// U+FFFD for or leaves without a character this reader read; `None` where there is none to write.
///
/// The producer's own map without its placeholders comes first, because it keeps what the producer
/// said of codes no page shows. It is written where every shown code still has a character by it.
/// Where one has not, the map read from every source ([`unknown::map_of_every_code`]) is written if
/// the file states a character for that code elsewhere; part 4 asks no more, and takes the
/// producer's map without the code where the file states none.
fn restated_or_read(
    document: &Document,
    (id, used): (ObjectId, Option<&pdf_archive::survey::SelectedFont>),
    unread: bool,
    (target, counting): (Target, unknown::Counting),
    as_read: bool,
) -> Option<RestatedOrRead> {
    let four = target.part() == Part::Four;
    let own = restated(document, id, used, unread, target, as_read);
    let own = match own {
        Some(own) if own.left_out.is_empty() => {
            return Some(RestatedOrRead {
                stream: own.stream,
                left: None,
                the_producers: true,
            });
        }
        own => own.filter(|_| four),
    };
    let read = used.and_then(|used| unknown::map_of_every_code(document, used, target, counting));
    let (stream, map, left, the_producers) = match (own, read) {
        (Some(own), Some(read)) if own.left_out.is_disjoint(&read.named) => {
            (own.stream, own.map, None, true)
        }
        (_, Some(read)) => (read.stream, read.map, read.unknown, false),
        (Some(own), None) => (own.stream, own.map, None, true),
        (None, None) => return None,
    };
    let left_without = used
        .filter(|_| four)
        .and_then(|used| unknown::left_without(document, used, target, &map));
    let Some(lost) = left_without else {
        return Some(RestatedOrRead {
            stream,
            left,
            the_producers,
        });
    };
    // Its own statements stay, and the characters this reader counted on to go in beside them.
    let written = lost
        .counted
        .iter()
        .all(|(_, text)| counting.writes(text, true))
        .then(|| added::with_counted(document, &stream, &map, &lost.counted))
        .flatten();
    let (stream, left) = match written {
        Some(with) => (with, lost.font.all_written()),
        None => (stream, lost.font),
    };
    Some(RestatedOrRead {
        stream,
        left: Some(left),
        the_producers,
    })
}

/// The font's own `/ToUnicode` written again.
struct Own {
    /// The stream.
    stream: Object,
    /// What it reads as, with the map it is based on.
    map: ToUnicode,
    /// The codes the pages show that it states no character for.
    left_out: BTreeSet<u32>,
}

/// The font's own `/ToUnicode` `CMap` without its placeholder values, and the codes the pages show
/// that this leaves without a character.
///
/// ISO 19005-4 section 6.2.10.7 states its mapping of every referenced code as a `should`, so a
/// part 4 file may leave any code unmapped. ISO 19005-2 section 6.2.11.7.2 states it as a `shall`
/// of every referenced glyph, so at part 2 a font whose shown codes are not known, because it is
/// not among those read whole, has no restatement. `may_be_shown` is whether such a font may show
/// text at all: some content stream selected it, or was left unread. The codes are read off the
/// font's whole set of shown strings, decoded by the font itself.
///
/// **A map this reader read past entries of is restated from what it read** (ADR 3794): the
/// placeholders are taken out of the program `super::font_maps` writes as read, so the map the
/// font names afterwards is both whole and free of placeholders, and each removal is proved
/// against the reading before it. `as_read` is whether the conversion writes maps as read
/// (`Rewrite::FontMapsAsRead`); where it does not, a damaged map is not restated here, since the
/// map written would still hold what this reader read past.
///
/// The map this one is based on (§9.10.3's `/UseCMap`) is another stream, which another font may
/// name, so what it says of a code cannot be taken out here. Where that matters the two are written
/// as one map first, and it matters in three cases (ADR 10099): the base states a placeholder; a
/// published base gives one to a code the page shows; or the base states a character for a code
/// whose placeholder goes. In the last the map on top had replaced that character (Table 118), and
/// without its statement the base's would be read again.
fn restated(
    document: &Document,
    id: ObjectId,
    used: Option<&pdf_archive::survey::SelectedFont>,
    may_be_shown: bool,
    target: Target,
    as_read: bool,
) -> Option<Own> {
    let Object::Stream(stream) = document.get_key_of(id, "ToUnicode")? else {
        return None;
    };
    let font = document.get(id);
    let read = pdf_font::to_unicode(document, super::sites::dictionary_of(&font)?);
    if read.damaged() && !as_read {
        return None;
    }
    let data = document.decoded_stream_data(&stream)?;
    let mut whole = read.damaged();
    let mut restated = without_placeholders_as_read(&data, &read);
    let shown = used.map(|used| shown_codes(document, used));
    if let Some(base) = read.base()
        && !whole
    {
        // Its own statements may hold no placeholder at all, and then there was nothing to take out
        // of them.
        let own = restated.as_ref().map_or(&*data, |written| &written.data);
        let after = ToUnicode::parse_on(own, Some(base.clone()));
        let a_placeholder_stands = !unusable_values(&after).is_empty()
            || shown
                .iter()
                .flatten()
                .flatten()
                .any(|&code| unusable_value_of(&after, code.into()).is_some());
        let a_replaced_value_returns = restated
            .as_ref()
            .is_ok_and(|written| written.unmapped.iter().any(|&code| base.states(code)));
        if a_placeholder_stands || a_replaced_value_returns {
            let one = super::font_maps::as_one_map(&data, &read)
                .and_then(|program| placeholders::restate(&program));
            // A font whose strings were not read has no other map to fall back on, and a map past the
            // proof's budget is no reason to refuse the document: the base's character then stands.
            if one.is_ok() || a_placeholder_stands || used.is_some() {
                whole = true;
                restated = one;
            }
        }
    }
    let restated = restated.ok()?;
    let map = ToUnicode::parse_on(&restated.data, read.base().filter(|_| !whole).cloned());
    let left_out = match shown {
        Some(Some(shown)) => {
            // A code the producer's map said nothing of has no more of a character by it than one
            // whose placeholder went (ADR 10220).
            // A map past the depth this reader follows is still named, and may state the code (ADR
            // 10174): its silence is not known.
            let a_map_unread = read.unread_map() == Some(MapUnread::PastTheDepth);
            let lacks = |code: &u32| {
                restated.unmapped.contains(code) || !(map.states(*code) || a_map_unread)
            };
            shown.into_iter().filter(lacks).collect()
        }
        // An unshown font references no glyph.
        None if !may_be_shown => BTreeSet::new(),
        _ if target.part() == Part::Four => BTreeSet::new(),
        _ => return None,
    };
    // §9.10.3's Table 118 gives `UseCMap` as the one entry of the stream dictionary that means
    // anything here, so the producer's dictionary is kept but for the entries that describe the
    // encoding of the old bytes rather than the map.
    let mut dict = stream.dict.clone();
    for entry in ["Filter", "DecodeParms", "Length", "DL"] {
        dict.remove(entry);
    }
    if whole {
        // The map written holds what was read of its base, and names what was not.
        dict.remove("UseCMap");
        if let Some(base) = super::font_maps::based_on(document, &stream.dict, &read) {
            dict.insert(Name::new(b"UseCMap".as_slice()), base);
        }
    }
    Some(Own {
        stream: stream_object_with(dict, restated.data),
        map,
        left_out,
    })
}

/// The codes the pages show in `used`; `None` where the font does not load, which leaves its
/// strings undivided.
fn shown_codes(
    document: &Document,
    used: &pdf_archive::survey::SelectedFont,
) -> Option<BTreeSet<u32>> {
    if subtype_is(document, &used.dict, b"Type3") {
        // §9.4.3: each byte of a simple font's string is a code, and §9.6.1 has a Type 3 font be one.
        return Some(
            used.shown
                .keys()
                .flatten()
                .copied()
                .map(u32::from)
                .collect(),
        );
    }
    let font = LoadedFont::load(document, &used.dict, &used.name).ok()?;
    Some(
        used.shown
            .keys()
            .flat_map(|text| font.decode(text))
            .map(Code::value)
            .collect(),
    )
}

/// `data`, a `/ToUnicode` program read as `read`, written as read where it is damaged
/// (`super::font_maps::map_as_read`) and then without its placeholders.
fn without_placeholders_as_read(
    data: &[u8],
    read: &ToUnicode,
) -> Result<placeholders::Restated, &'static str> {
    placeholders::restate(&super::font_maps::map_as_read(data, read)?)
}

/// One font's code-to-text table, or the reason it has none.
fn derive_one(
    document: &Document,
    used: &pdf_archive::survey::SelectedFont,
    target: Target,
) -> Result<BTreeMap<u8, String>, Because> {
    if subtype_is(document, &used.dict, b"Type0") {
        // Asked of the font rather than of its codes: see the module comment's second section.
        return Err(Because::NotThisTarget(NOT_A_SIMPLE_FONT));
    }
    let naming = Naming::of(document, used).map_err(Because::NotBuiltYet)?;
    let stated = producer_map(document, &used.dict);
    let source = naming.source((document, target), used, stated.as_ref());
    let mut out = BTreeMap::new();
    for (text, around) in &used.shown {
        for code in naming.codes(text) {
            let Ok(byte) = u8::try_from(code.value()) else {
                // §9.10.3 writes a simple font's codes as one byte. The kind was asked above, so
                // reaching this is a font that says it is simple and decodes like a composite one.
                return Err(Because::NotThisTarget(NOT_A_SIMPLE_FONT));
            };
            if stated
                .as_ref()
                .is_none_or(|stated| usable(stated, code).is_none())
            {
                let name = naming
                    .name(code)
                    .ok_or(Because::NotThisTarget(NO_GLYPH_NAME))?;
                // A name that spells U+FFFD says that the character is unknown, and the program may
                // know it (ADR 10098).
                let characters = characters_for(document, &used.dict, name)
                    .filter(|text| !text.contains(unknown::UNKNOWN))
                    .ok_or(Because::NotThisTarget(NAME_NOT_LISTED))?;
                if around.unreplaced && unknown::asks_for_a_replacement(target, &characters) {
                    return Err(Because::NotThisTarget(NAME_IN_PRIVATE_USE));
                }
            }
            let said::Said::Stated(characters) = source.says(code, around.unreplaced) else {
                return Err(Because::NotThisTarget(NAME_NOT_LISTED));
            };
            out.insert(byte, characters);
        }
    }
    if out.is_empty() {
        return Err(Because::NotBuiltYet(CODES_NOT_KNOWN));
    }
    Ok(out)
}

/// Where a font's referenced codes get the glyph names §9.10.2's second method looks up.
///
/// Two, because a Type 3 font has no font program to load and states its encoding in the file
/// instead; the module comment's fourth section is the argument. Everything after the name is
/// the same for both, which is the point of holding them behind one question.
enum Naming {
    /// A font this reader loaded, answering with the encoding it selected the glyph by.
    ///
    /// Boxed because a `LoadedFont` carries the face's bytes and its tables and is three orders
    /// of magnitude larger than the other variant; one allocation per font, on a path that has
    /// already parsed a font program, buys the size of every `Naming` this module moves.
    Loaded(Box<LoadedFont>),
    /// A Type 3 font's own `/Differences` array, code by code (§9.6.4, §9.6.5.1).
    Differences(BTreeMap<u8, String>),
}

impl Naming {
    /// How this font's names are to be reached, or why they cannot be.
    fn of(
        document: &Document,
        used: &pdf_archive::survey::SelectedFont,
    ) -> Result<Self, &'static str> {
        if subtype_is(document, &used.dict, b"Type3") {
            return Ok(Self::Differences(
                pdf_archive::type3_encoding(document, &used.dict)
                    .into_iter()
                    .filter_map(|(code, name)| Some((u8::try_from(code).ok()?, name)))
                    .collect(),
            ));
        }
        let font = LoadedFont::load(document, &used.dict, &used.name).map_err(|_| FONT_NOT_READ)?;
        if font.is_substituted() {
            // A substituted font answers for the substitute's glyph names rather than for the
            // file's, so what it would derive is a statement about a font this document does not
            // carry — the same guard `pdf_archive` applies when it rules the exemption out.
            return Err(FONT_NOT_READ);
        }
        Ok(Self::Loaded(Box::new(font)))
    }

    /// The font these names are of, asked what its codes mean.
    fn source<'a>(
        &'a self,
        (document, target): (&'a Document, Target),
        used: &'a pdf_archive::survey::SelectedFont,
        producer: Option<&'a ToUnicode>,
    ) -> said::Source<'a> {
        match self {
            Self::Loaded(font) => said::Source::of((document, target), &used.dict, font, producer),
            Self::Differences(_) => {
                said::Source::of_type3((document, target), &used.dict, producer)
            }
        }
    }

    /// The codes one shown byte string holds.
    fn codes(&self, text: &[u8]) -> Vec<Code> {
        match self {
            Self::Loaded(font) => font.decode(text),
            // §9.7.1: "each byte of a string to be shown selects one glyph" in a simple font,
            // and §9.6.4's Type 3 font is one.
            Self::Differences(_) => text.iter().copied().map(Code::single_byte).collect(),
        }
    }

    /// The glyph name this code selects, where the font's encoding gives it one.
    fn name(&self, code: Code) -> Option<&str> {
        match self {
            Self::Loaded(font) => font.stated_glyph_name(code),
            Self::Differences(names) => names
                .get(&u8::try_from(code.value()).ok()?)
                .map(String::as_str),
        }
    }
}

/// Whether a font dictionary states exactly this `/Subtype`.
fn subtype_is(document: &Document, font: &Dictionary, name: &[u8]) -> bool {
    document
        .get_key(font, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == name)
}

/// What the producer's `/ToUnicode` `CMap` maps, the map it is based on included (§9.10.3), where
/// the font states one.
fn producer_map(document: &Document, font: &Dictionary) -> Option<ToUnicode> {
    document.get_key(font, "ToUnicode").as_stream()?;
    Some(pdf_font::to_unicode(document, font))
}

/// The character the producer's own `CMap` gives one code, where it gives one.
///
/// `None` for a code the table does not hold, for one it maps to nothing, for one it maps to
/// a value ISO 19005-2 section 6.2.11.7.2 names as a placeholder, and for one it maps to U+FFFD
/// ([`said_unknown`]). Those are the cases the derivation is for; every other value is the
/// producer's and is kept.
fn usable(stated: &ToUnicode, code: Code) -> Option<String> {
    let mut text = String::new();
    (stated.append(code, &mut text)
        && !text.is_empty()
        && !text.contains(UNUSABLE)
        && !text.contains(unknown::UNKNOWN))
    .then_some(text)
}

/// What the producer's own `CMap` gives a code it says is unknown: a value with U+FFFD in it, which
/// the clause does not refuse and which any other source of the file answers before.
fn said_unknown(stated: &ToUnicode, code: Code) -> Option<String> {
    let mut text = String::new();
    (stated.append(code, &mut text)
        && text.contains(unknown::UNKNOWN)
        && !text.contains(UNUSABLE)
        && stated.is_the_files_word(code))
    .then_some(text)
}

/// The characters a glyph name of `font` stands for.
///
/// The Adobe Glyph List first, by its own specification's algorithm — so `f_f_i` and `oacute.sc`
/// resolve — and then, in a `ZapfDingbats` font alone, Annex D.6's set, whose `a1` and `a192` that
/// list does not hold. `Symbol`'s own names are Adobe Glyph List names, which is why only one of the
/// two symbolic sets appears here.
///
/// **The annex names the glyphs of one font**, and in any other `a65` is a label: `dvips` calls every
/// glyph of its Type 3 fonts `a` and the code, and a dingbat written for one would be a character
/// nobody stated (ADR 10151).
///
/// `None` as well for a name that spells one of the three values the clause refuses, as `uni0000`
/// does by that algorithm: whoever asks writes the answer into a map, and no map may hold it.
pub(super) fn characters_for(document: &Document, font: &Dictionary, name: &str) -> Option<String> {
    encoding::text_for(name)
        .or_else(|| {
            SymbolicEncoding::ZapfDingbats
                .character_for(name)
                .filter(|_| pdf_font::substitute::is_a_dingbats_font(document, font))
                .map(|character| character.to_string())
        })
        .filter(|text| !text.is_empty() && !text.contains(UNUSABLE))
}

/// The code-to-text table a simple font's stated encoding gives every code it names, for a font
/// no operator shows; `None` where the font states no encoding of the three ISO 19005-2 section
/// 6.2.11.7.2 names, or where no code it names reaches a usable character.
///
/// **What it is for** (ADR 4917): section 6.2.11.7.2 exempts a font using `WinAnsiEncoding`,
/// `MacRomanEncoding` or `MacExpertEncoding` from carrying a `/ToUnicode`, and section 6.2.11.6
/// forbids that same entry on a symbolic TrueType font. Where nothing shows a code in the font, the
/// map the clause asks for need cover no more than the glyphs the file references, and no glyph is
/// referenced, so any map meets it by its words; this one carries what the removed entry said — the
/// names the encoding gives its codes — into the entry the clause asks for, by §9.10.2's second
/// method, so the removal states nothing new and drops nothing the producer stated. The base table
/// is the one the encoding names (Annex D) and a `/Differences` array overlays it (§9.6.5.1), read
/// by the one reading `pdf_archive` holds of that array.
///
/// A code whose name the Adobe Glyph List does not resolve is left out rather than refusing the
/// font, unlike [`derive()`]'s rule: that rule is about a referenced code, whose omission would say
/// a mark means nothing, and no code here is referenced.
pub(super) fn from_stated_encoding(
    document: &Document,
    font: &Dictionary,
) -> Option<BTreeMap<u8, String>> {
    let base = pdf_font::stated::base_encoding_name(document, font)?;
    if !matches!(
        base.as_str(),
        "WinAnsiEncoding" | "MacRomanEncoding" | "MacExpertEncoding"
    ) {
        return None;
    }
    let table = encoding::BaseEncoding::by_name(base.as_bytes())?;
    let mut names: BTreeMap<u8, String> = (0..=u8::MAX)
        .filter_map(|code| {
            let name = table.glyph_name(code);
            (!name.is_empty()).then(|| (code, name.to_owned()))
        })
        .collect();
    for (code, name) in pdf_archive::type3_encoding(document, font) {
        if let Ok(code) = u8::try_from(code) {
            names.insert(code, name);
        }
    }
    let mapping: BTreeMap<u8, String> = names
        .into_iter()
        .filter_map(|(code, name)| Some((code, characters_for(document, font, &name)?)))
        .collect();
    (!mapping.is_empty()).then_some(mapping)
}

/// Why a font keeps an `/Encoding` an archive does not admit: what the encoding says of its text is not
/// kept beside its own map.
pub(super) const NAMES_NOT_KEPT: &str = "taking this font's Encoding away takes the characters its \
    names stand for, which ISO 32000-2 \u{a7}9.10.2 reads the font's text by, and no ToUnicode CMap \
    could be written that says them beside everything the font's own CMap says of the codes shown";

/// The `/ToUnicode` that says what the simple font `dict`, loaded as `font`, says by the `/Encoding` a
/// conversion takes from it; `None` where its own map says all of that.
///
/// **What it is for**: §9.10.2's second method reads a font's text by the names of its encoding, so a
/// route that removes one — the symbolic font's removal (ADR 4854), the restatement that makes a font
/// symbolic (ADR 2520), the face made symbolic (ADR 2753) — takes the characters with it at every part
/// and level. The map keeps them (ADR 10302). At Levels U and A ISO 19005-2 section 6.2.11.7.2 asks
/// for it as well, because the encoding was the font's exemption (ADR 5038).
///
/// **What the font says of a code comes before what the names say** ([`said`]): §9.6.5.4 has a symbolic
/// font's glyphs selected without its encoding, so the program's word for the glyph drawn is read
/// before the name beside the code. A code neither says anything of is left out, and the output's own
/// check asks for it where the target does.
///
/// **A map this reader did not read whole is no reason to say nothing** (ADR 10390). An entry of it that
/// could not be read costs the loss its own row asks for, `fonts/font-maps-read-as-written`, and the
/// map written holds what was read. Where the producer's map holds entries past a bound of this
/// reader's, it stays and the names go in beside them ([`added`]), as they do where a count this reader
/// goes on with for a shown code can be written no other way.
///
/// # Errors
///
/// [`NAMES_NOT_KEPT`] where neither map says all of it.
pub(super) fn for_a_removed_encoding(
    (document, target): (&Document, Option<Target>),
    dict: &Dictionary,
    font: &LoadedFont,
    shown: &BTreeSet<u8>,
) -> Result<Option<Object>, Because> {
    let producer = producer_map(document, dict);
    let producer = producer.as_ref();
    let said = said::before_the_encoding_goes((document, target), dict, font, producer, shown);
    let says_more = said.iter().any(|(code, said)| {
        said.stated().is_some()
            && producer.is_none_or(|map| {
                usable(map, *code)
                    .or_else(|| said_unknown(map, *code))
                    .is_none()
            })
    });
    if !says_more {
        return Ok(None);
    }
    let holds_more = producer.is_some_and(|map| {
        map.truncated().is_some() || map.unread_map() == Some(MapUnread::PastTheDepth)
    });
    let is_shown = |code: u32| u8::try_from(code).is_ok_and(|code| shown.contains(&code));
    let gathered = (!holds_more)
        .then(|| by_code::gathered(producer, &said, (|_| false, false), |_, _| false))
        .flatten()
        .filter(|written| !written.lost.iter().any(|(_, code)| is_shown(*code)))
        .and_then(|written| written.program)
        .map(stream_object);
    gathered
        .or_else(|| added::beside_the_producers(document, dict, producer?, &said))
        .map(Some)
        .ok_or(Because::NotBuiltYet(NAMES_NOT_KEPT))
}

/// One `/ToUnicode` `CMap` stream, in the shape §9.10.3 requires of one.
///
/// The clause states three differences from an ordinary `CMap` and this writes all three: a
/// codespace range consistent with the font's encoding, which for a simple font "shall be one
/// byte long"; `beginbfchar`/`endbfchar` mappings "to Unicode character sequences expressed in
/// UTF-16BE encoding"; and nothing in the stream dictionary but what §9.7.5's Table 118 admits.
/// The surrounding `/CIDInit` procedure, the `/CMapType 2` and the `Adobe-Identity-UCS` system
/// information are the shape §9.10.3's own EXAMPLE 2 prints.
///
/// Written uncompressed only where it is small enough that a reader with a text editor can see
/// what was asserted about their file; the same judgement §14.3.2's metadata packet gets, and for
/// the same reason.
pub(super) fn cmap_stream(mapping: &BTreeMap<u8, String>) -> Object {
    let table = mapping
        .iter()
        .collect::<Vec<_>>()
        .chunks(BFCHAR_LIMIT)
        .fold(String::new(), |mut table, chunk| {
            let entries = chunk
                .iter()
                .fold(String::new(), |mut entries, (code, text)| {
                    appended(
                        &mut entries,
                        format_args!("<{code:02X}> <{}>\n", utf16be(text)),
                    );
                    entries
                });
            appended(
                &mut table,
                format_args!("{} beginbfchar\n{entries}endbfchar\n", chunk.len()),
            );
            table
        });
    let body = format!(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         {table}\
         endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\nend\n"
    );
    stream_object(body.into_bytes())
}

/// How many mappings go between one `beginbfchar` and its `endbfchar`.
///
/// Adobe Technical Note #5014, which §9.10.3 sends the `CMap` syntax to, limits the operator to a
/// hundred at a time. This tree does not hold that note (`CLAUDE.md` principle 5), so the number
/// is not read from it: it is the smallest chunking that no reader has been observed to refuse,
/// and writing 256 codes in three runs costs nothing.
pub(super) const BFCHAR_LIMIT: usize = 100;

/// The stream object a `CMap` goes in, compressed where that is worth doing.
pub(super) fn stream_object(data: Vec<u8>) -> Object {
    stream_object_with(Dictionary::new(), data)
}

/// [`stream_object`] over a dictionary the caller already holds entries of.
fn stream_object_with(mut dict: Dictionary, data: Vec<u8>) -> Object {
    let data = match flate_encode(&data, COMPRESSION_LEVEL) {
        Some(encoded) if encoded.len() < data.len() => {
            dict.insert(
                Name::new(&b"Filter"[..]),
                Object::Name(Name::new(&b"FlateDecode"[..])),
            );
            encoded
        }
        _ => data,
    };
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// One string of characters as §9.10.3's destination value: UTF-16BE, in hexadecimal.
pub(super) fn utf16be(text: &str) -> String {
    text.encode_utf16().fold(String::new(), |mut out, unit| {
        appended(&mut out, format_args!("{unit:04X}"));
        out
    })
}

/// Appends one formatted piece to a string, discarding a `Result` that cannot be an error.
///
/// `core::fmt::Write for String` returns `Ok` on every call — it grows the buffer, or the
/// allocator aborts the process — so there is nothing to propagate. Discarding it here, once,
/// keeps every call site above free of a `Result` that says nothing (`CLAUDE.md` principle 1's
/// provably-infallible case, named where it is taken).
fn appended(out: &mut String, piece: core::fmt::Arguments<'_>) {
    let _ = out.write_fmt(piece);
}

/// Why no `CMap` was derived because the validator named no font.
///
/// Unreachable through [`super::prepare::Prepared`], which asks for a derivation only where one
/// of the two Unicode requirements failed and every such failure names a font object. It says so
/// rather than borrowing a reason that is not the actual one.
const NO_FONT_NAMED: &str = "no font this document failed a Unicode requirement at could be \
     named, so there is nothing to derive a ToUnicode CMap for";

/// Why a font's referenced codes are not known well enough to write a `CMap` over.
const CODES_NOT_KNOWN: &str = "ISO 19005-2 section 6.2.11.7.2 asks for a CMap over the codes a \
     font's glyphs are referenced by, and this document's content streams did not yield that set \
     for one of its fonts — either nothing selected the font, or reading its strings ran into \
     this program's own budget. A CMap written over a prefix of the codes would say that the \
     rest mean nothing";

/// Why a font this reader cannot load derives nothing.
const FONT_NOT_READ: &str = "deriving a ToUnicode CMap means reading the encoding the font \
     itself selects glyphs by, and this font is one this program could not load or had to \
     substitute for — in which case the names would be the substitute's rather than this file's";

/// Why a composite font derives nothing.
///
/// One reason with two detections: the font's `/Subtype` says `Type0`, or — behind that, and
/// unreachable while the kind is legible — its codes came out wider than the single byte
/// §9.10.3 gives a simple font. Both are the same fact about the font, so both say it.
const NOT_A_SIMPLE_FONT: &str = "this font is a composite one, so its codes select a CID rather \
     than a glyph name — and ISO 32000-2 \u{a7}9.7.4.2 makes a CID an index into the glyphs of \
     the font that defined it, which says nothing about any character. ISO 19005-2 section \
     6.2.11.7.2 exempts the four registered collections outright; outside them there is no \
     evidence in the file to derive from. PDF/A-2b asks nothing of text extraction and PDF/A-4 \
     states the same rule as a recommendation";

/// Why a code with no glyph name derives nothing.
const NO_GLYPH_NAME: &str = "ISO 32000-2 \u{a7}9.10.2's second method maps a code to a glyph name \
     and the name to a Unicode value, and one of this font's referenced codes selects its glyph \
     without a name — a symbolic TrueType font reaching its cmap by code is the usual shape, and \
     a Type 3 font whose Differences array does not describe the code is the other. What that \
     code means is not stated anywhere in this file, and manufacturing it would manufacture the \
     evidence Level U exists to require. PDF/A-2b asks nothing of text extraction and PDF/A-4 \
     states the same rule as a recommendation";

/// Why a code whose glyph name is nobody's derives nothing.
///
/// The sentence names both producers of such a name because the corpus holds both: a subsetter
/// relabelling the glyphs it kept, and a Type 3 font whose `/Differences` names its `/CharProcs`
/// entries as it likes (§9.6.4) — `/C66` reads as a code to a person and states no character to
/// §9.10.2, which is the whole of the refusal (ADR 5974).
const NAME_NOT_LISTED: &str = "one of this font's referenced codes selects a glyph whose name is \
     in neither the Adobe Glyph List nor Annex D's symbolic sets — a label its producer chose, \
     such as a subsetter's name for a glyph it kept or a Type 3 font's name for one of its glyph \
     procedures. The name says which glyph was drawn and not which character it stands for, so \
     no ToUnicode entry follows from it. PDF/A-2b asks nothing of text extraction and PDF/A-4 \
     states the same rule as a recommendation";

/// Why, at Level A, a glyph name that spells a private-use value derives nothing.
const NAME_IN_PRIVATE_USE: &str = "one of this font's referenced codes selects a glyph whose name \
     spells a value of Unicode's Private Use Area, such as uniE001. PDF/A-2a asks an ActualText \
     beside every showing of such a value, and the page has none, so writing it in a ToUnicode \
     map would put a requirement on the page that nothing answers";

/// Why a document with no free object number gets no `CMap`.
const NO_SPARE_OBJECT: &str = "this document uses every object number a conversion could give to \
     a ToUnicode CMap stream";

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR 3794: a map with an entry this reader reads past (`<D800>`, an unpaired surrogate,
    /// no UTF-16BE text by §9.10.3) and a placeholder (`<0000>`, which ISO 19005-2 section
    /// 6.2.11.7.2 asks no map to state) takes one route: written as read, then without the
    /// placeholder. Taken out of the producer's bytes alone, the placeholder goes and the damage
    /// stays, which the output's own section 5.1 check would refuse.
    #[test]
    fn a_damaged_map_with_a_placeholder_is_written_as_read_and_then_without_it() {
        let source = b"1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
            3 beginbfchar\n<41> <0041>\n<42> <D800>\n<43> <0000>\nendbfchar\n";
        let read = ToUnicode::parse(source);
        assert!(read.damaged());
        let alone = placeholders::restate(source).expect("the placeholder is taken out");
        assert!(ToUnicode::parse(&alone.data).damaged());

        let restated = without_placeholders_as_read(source, &read).expect("the one route holds");
        let after = ToUnicode::parse(&restated.data);
        assert!(!after.damaged());
        assert_eq!(restated.unmapped, BTreeSet::from([0x43]));
        let answer = |code: u32| {
            let mut out = String::new();
            after.append(code, &mut out).then_some(out)
        };
        assert_eq!(answer(0x41).as_deref(), Some("A"));
        assert_eq!(answer(0x42), None);
        assert_eq!(answer(0x43), None);
    }
}
