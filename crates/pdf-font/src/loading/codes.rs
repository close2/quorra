//! A character code and the text it stands for: splitting a string into codes, ISO 32000-2
//! §9.10.2's methods for naming a code, the font's `/ToUnicode`, and the inverse (a character's code).

use super::{CodeMapping, GlyphNameOrigin, LoadedFont, MAX_ADDRESSABLE_CODES, NamingGap};
use crate::cmap::{CMap, Code};
use crate::encoding;
use crate::post::PostNames;
use crate::stated::UNUSABLE_VALUES;
use crate::truetype::invert_charmap;
use skrifa::FontRef;
use skrifa::raw::TableProvider;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Whose answer a code's text may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// The file's, and where it has none a choice of this reader's, as §9.10.2 permits.
    Chosen,
    /// The file's alone, and a character: U+FFFD, which says that the character is unknown, is none.
    Stated,
    /// The file's alone, U+FFFD included: asked once no source has given [`Self::Stated`] anything.
    StatedUnknown,
}

/// The character Unicode defines for one that is unknown. A source holding it for a code has said
/// that it knows none.
const REPLACEMENT_CHARACTER: char = '\u{FFFD}';

impl Answer {
    /// Whether `text`, which one source gave, settles the question, or the next source is asked.
    ///
    /// ISO 32000-2 §9.10.2 has a processor use its methods "in the priority given", and any value a
    /// method gives ends the search for a reader of text. What is written down as the file's
    /// statement is held to ISO 19005-2 section 6.2.11.7.2 as well, which refuses three values and
    /// says why: a map's values are to be "useful values and not simply placeholders". A source
    /// holding a placeholder has therefore stated no character, and the next is asked (ADR 10098).
    #[inline]
    fn is_settled_by(self, text: &str) -> bool {
        match self {
            Self::Chosen => true,
            Self::Stated => !says_nothing(text),
            Self::StatedUnknown => !text.contains(UNUSABLE_VALUES),
        }
    }

    /// [`Self::is_settled_by`] for one character, which most programs state for a glyph, without
    /// the string: the reader's question asks it of nearly every code a page shows.
    #[inline]
    fn is_settled_by_character(self, character: char) -> bool {
        match self {
            Self::Chosen => true,
            Self::Stated => {
                !UNUSABLE_VALUES.contains(&character) && character != REPLACEMENT_CHARACTER
            }
            Self::StatedUnknown => !UNUSABLE_VALUES.contains(&character),
        }
    }

    /// Whether what one of Adobe's published tables gives settles the question.
    ///
    /// The file names the table and does not hold it, so a U+FFFD in it is Adobe's word for a CID
    /// of no character and not a statement of the file's, which [`Self::StatedUnknown`] asks for.
    fn is_settled_by_a_published_table(self, text: &str) -> bool {
        self == Self::Chosen || !says_nothing(text)
    }
}

/// Whether `text` names no character: it holds one of the three values ISO 19005-2 section
/// 6.2.11.7.2 refuses, or U+FFFD.
fn says_nothing(text: &str) -> bool {
    text.contains(UNUSABLE_VALUES) || text.contains(REPLACEMENT_CHARACTER)
}

/// What the embedded program says a glyph is.
///
/// Nearly every glyph of nearly every program is one character, which is held without an
/// allocation of its own; a ligature's name (`f_i`) states several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ProgramText {
    /// One character.
    Character(char),
    /// A name's several.
    Several(Box<str>),
    /// A name that states no character (`uni0000`, `uniFFFD`), and the character the Unicode `cmap`
    /// gives the same glyph.
    Overruled {
        /// What the name spells, which answers a reader of text.
        name: char,
        /// What the `cmap` says, which answers whoever asks for the file's statement.
        character: char,
    },
}

impl ProgramText {
    /// A glyph name's text, by [`encoding::text_for`].
    fn of_name(name: &str) -> Option<Self> {
        let text = encoding::text_for(name)?;
        let mut characters = text.chars();
        match (characters.next(), characters.next()) {
            (Some(only), None) => Some(Self::Character(only)),
            _ => Some(Self::Several(text.into_boxed_str())),
        }
    }

    /// This, a name's text, over what the program's Unicode `cmap` says of the same glyph.
    ///
    /// The name is the first of the two, and one that names no character leaves the other standing.
    fn over(self, of_the_cmap: Option<&Self>) -> Self {
        match (self, of_the_cmap) {
            (Self::Character(name), Some(&Self::Character(character)))
                if UNUSABLE_VALUES.contains(&name) || name == REPLACEMENT_CHARACTER =>
            {
                Self::Overruled { name, character }
            }
            (name, _) => name,
        }
    }
}

impl LoadedFont {
    /// Splits a PDF string into character codes.
    ///
    /// One byte per code for a simple font (§9.7.1: "each byte of a string to be shown selects
    /// one glyph"); for a composite font, whatever its `CMap`'s codespace ranges say, which
    /// may be one to four bytes and may differ from code to code within one string. Getting
    /// this wrong does not merely shift text, it reads entirely different glyphs.
    #[must_use]
    pub fn decode(&self, bytes: &[u8]) -> Vec<Code> {
        let Some(cmap) = self.cmap() else {
            return bytes.iter().copied().map(Code::single_byte).collect();
        };
        let mut codes = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let code = cmap.next_code(rest);
            // not a repair: a byte count clamped to the string's length, this reader's bound that
            // keeps the walk finite.
            // `next_code` never reports fewer than one byte, so this terminates.
            let taken = usize::from(code.length()).clamp(1, rest.len());
            rest = rest.get(taken..).unwrap_or_default();
            codes.push(code);
        }
        codes
    }

    /// The `CMap` this font splits its codes with, where it has one.
    ///
    /// `None` for every simple font, whose codes are single bytes (§9.6.1); `Some` for every
    /// composite one, whatever became of its program — which is why this is asked of the
    /// mapping rather than of the subtype.
    pub(super) fn cmap(&self) -> Option<&CMap> {
        match &self.mapping {
            CodeMapping::Composite { cmap, .. } | CodeMapping::Substituted { cmap, .. } => {
                Some(cmap)
            }
            CodeMapping::MetricsOnly { cmap } => cmap.as_deref(),
            CodeMapping::Named(_) => None,
        }
    }

    /// Appends the text a character code represents, reporting whether any was found.
    ///
    /// §9.10.2's three methods, then the choice the clause permits where they fail.
    /// `/ToUnicode` is the producer's own statement of what a code means and is preferred.
    /// Failing that, a composite font's registered collection says what its CID means, and a
    /// simple font's glyph name identifies a character through the Adobe Glyph List — which
    /// describes what was actually drawn, and so stays right even when a producer's
    /// `/ToUnicode` is not. The last is not a method of the clause but the choice it explicitly
    /// permits where its methods fail; see `Self::text_from_program`.
    ///
    /// Takes the destination by reference because extraction calls this once per character
    /// on the page, and returning a `String` would allocate for every one.
    pub fn text(&self, code: Code, out: &mut String) -> bool {
        self.text_by(Answer::Chosen, code, out)
    }

    /// Appends the text the *file* states for a character code, reporting whether it states any.
    ///
    /// [`Self::text`] without this reader's own choices, for a caller that writes the answer down
    /// as the file's: a `/ToUnicode` holding a guess reads as the producer's statement to
    /// everybody after it (ADR 10001).
    ///
    /// # The order of the sources
    ///
    /// The one place it is stated (ADR 10098), and the first that gives a character answers:
    ///
    /// 1. the font's `/ToUnicode`, with the map it is based on;
    /// 2. the glyph name the code selects, where the file or a clause gives the code that name
    ///    ([`Self::stated_glyph_name`]), or the registered collection its CID belongs to;
    /// 3. what the program the file embeds says of the glyph the code reached, its name and then
    ///    its Unicode `cmap` — never a stand-in's, which speaks of the glyph this reader picked by
    ///    the character it assumed;
    /// 4. the name a symbolic `TrueType` font's `/Encoding` writes for the code. §9.6.5.4 has it
    ///    select no glyph, and the producer named the character all the same.
    ///
    /// The first two are §9.10.2's methods in its own priority. The clause leaves what follows
    /// them to the processor, and these are what the file itself still says. The code read as a
    /// character is none of them, since nobody states it.
    ///
    /// U+0000, U+FEFF and U+FFFE are no character wherever they stand, a glyph called `uni0000` and
    /// a collection's published table included, and the source that gives one is passed over. So is
    /// one that gives U+FFFD, which says that the character is unknown. Where nothing else names it,
    /// that is the answer if the file itself says it; a published table's U+FFFD never is, since
    /// it is Adobe's word for a CID of no character and the file holds none of it.
    ///
    /// An `/ActualText` is not asked here. §14.9.4 has it replace what a sequence of the content
    /// shows, so it speaks of a place on a page, and this is asked about a code wherever it stands.
    pub fn stated_text(&self, code: Code, out: &mut String) -> bool {
        self.text_by(Answer::Stated, code, out) || self.text_by(Answer::StatedUnknown, code, out)
    }

    /// The characters [`Self::text`] reads for `code` by counting on past the last code ISO 32000-2
    /// §9.10.3 defines of a range of the `/ToUnicode` (ADR 10218), appended to `out`; `false` where what
    /// it reads for the code is not that count.
    ///
    /// They are this reader's choice and none of [`Self::stated_text`]'s. An archive that writes them
    /// names them as that (ADR 10626).
    pub fn counted_text(&self, code: Code, out: &mut String) -> bool {
        let start = out.len();
        let mut read = String::new();
        let counted = self.to_unicode.append_carried(code, out)
            && self.text(code, &mut read)
            && out.get(start..) == Some(read.as_str());
        if !counted {
            out.truncate(start);
        }
        counted
    }

    /// Whether `text`, which the `/ToUnicode` gave for `code`, settles `answer`.
    ///
    /// A U+FFFD that the map has from one of Adobe's tables is no more the file's word than one the
    /// font's collection has from it.
    #[cold]
    fn the_map_settles(&self, answer: Answer, code: Code, text: &str) -> bool {
        answer.is_settled_by_a_published_table(text)
            || (answer.is_settled_by(text) && self.to_unicode.is_the_files_word(code))
    }

    /// [`Self::text`] and [`Self::stated_text`]: one route, so that the two cannot disagree about a
    /// code a source of the file does state. The first source whose text settles `answer` gives it.
    ///
    /// A page's every shown code is asked this for [`Answer::Chosen`]. So the `/ToUnicode` is looked
    /// up here and nowhere else in the route, and a character is written by one `push` in each
    /// step: a second call of either kept the compiler from inlining it, and cost 88 000
    /// instructions on page 101 of ISO 32000-2 and 45 000 on `issue19802.pdf` (`turn_path`).
    fn text_by(&self, answer: Answer, code: Code, out: &mut String) -> bool {
        let from = out.len();
        if self.to_unicode.append(code, out) {
            // not a repair: `append` only lengthens `out`, so `from` is always inside it.
            if answer == Answer::Chosen
                || self.the_map_settles(answer, code, out.get(from..).unwrap_or_default())
            {
                return true;
            }
            out.truncate(from);
        }
        // §9.10.2's third method, read here before its second: the second is a simple font's
        // glyph name and the third a composite font's registered collection, and a font is one
        // or the other — `load_simple` leaves `collection` empty and `load_composite` leaves
        // `glyph_names` empty — so no code reaches both and the order between them decides
        // nothing. Both come after `/ToUnicode` and before the permission the clause grants
        // where its methods fail. The collection applies to an *embedded* composite font as
        // much as to a substituted one: it says what a CID means whether or not the program
        // that defines the CID is present.
        if let Some(table) = self.collection.as_ref()
            && let Some(cid) = self.cmap().and_then(|cmap| cmap.cid(code))
        {
            let from = out.len();
            // not a repair: `append` only lengthens `out`, so `from` is always inside it.
            if table.append(cid, out)
                && answer.is_settled_by_a_published_table(out.get(from..).unwrap_or_default())
            {
                return true;
            }
            out.truncate(from);
        }
        let encoding = self
            .glyph_names
            .as_ref()
            .filter(|_| answer == Answer::Chosen || !self.assumes_the_name_of(code));
        let Some(names) = encoding.map(|selected| &selected.names) else {
            return self.text_from_program(answer, code, out);
        };
        let cells = self
            .agl_by_code
            .get_or_init(|| Box::new(std::array::from_fn(|_| OnceLock::new())));
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let Some((slot, name)) = usize::try_from(code.value())
            .ok()
            .and_then(|index| cells.get(index).zip(names.get(index)))
        else {
            return self.text_from_program(answer, code, out);
        };
        let resolved = slot.get_or_init(|| {
            Some(Cow::as_ref(name))
                .filter(|name| !name.is_empty())
                .and_then(|name| {
                    // The clause's own second method first, and Annex D's character set
                    // where that list does not hold the name — which for `ZapfDingbats` is
                    // every name it has. See `SymbolicEncoding::character_for`, and ADR 0318
                    // for why the annex is a route to a character and not a convention.
                    encoding::text_for(name).or_else(|| {
                        self.symbolic_set
                            .and_then(|set| set.character_for(name))
                            .map(String::from)
                    })
                })
        });
        if let Some(text) = resolved
            && answer.is_settled_by(text)
        {
            out.push_str(text);
            return true;
        }
        // The annex names the glyphs of an embedded ZapfDingbats font too. Asked only for what is
        // written down as the file's: a reader of text goes on to the program (ADR 10151).
        if answer != Answer::Chosen && resolved.is_none() && self.text_of_a_dingbat(name, out) {
            return true;
        }
        self.text_from_program(answer, code, out)
    }

    /// The character Annex D.6 gives a glyph name, in a font that is a `ZapfDingbats` one by its name.
    #[cold]
    fn text_of_a_dingbat(&self, name: &str, out: &mut String) -> bool {
        let character = self
            .dingbats_by_name
            .then(|| encoding::SymbolicEncoding::ZapfDingbats.character_for(name))
            .flatten();
        out.extend(character);
        character.is_some()
    }

    /// Which of §9.10.2's methods could have named a code and did not, or `None` where
    /// [`Self::text`] gave characters for it.
    ///
    /// **`None` does not say the file named the code**: `text` ends in this reader's own choices,
    /// and a code answered by one of them has no gap to a reader of text. Whether the file states
    /// the character is [`Self::stated_text`]'s question.
    ///
    /// [`Self::text`] answers *whether* the clause named a code; this answers **why not**, and
    /// it exists because the refusal is a population rather than a case: ADR 0311 counted the
    /// codes a corpus page shows that no method can name, and the count on its own cannot say
    /// whether a reader lost them to a question the standard leaves unanswerable or to a route
    /// this program does not walk. Those two have different consequences, which is
    /// `CLAUDE.md` principle 5's distinction between misreading a clause and a clause defining
    /// nothing.
    ///
    /// The answer is **the highest-priority method the clause states that this font could have
    /// answered with**, because the clause itself ranks them: "\[a] PDF processor can use these
    /// methods, in the priority given". A font carrying a `/ToUnicode` that omits the code has
    /// failed at the first method whatever its glyph names say, and reporting the last thing
    /// tried would describe every gap the same way — every route ends at the same declined
    /// permission.
    ///
    /// Asked by [`Self::text`]'s own route rather than by a copy of it, so the census cannot come
    /// to describe an extraction the code no longer does. The readback it produces is thrown
    /// away, and its `String` allocates only where a method answered — which is the branch that
    /// returns `None` and counts nothing.
    #[must_use]
    pub fn naming_gap(&self, code: Code) -> Option<NamingGap> {
        let mut discarded = String::new();
        if self.text(code, &mut discarded) {
            // A method answered, and a caller reading text back has characters only if the
            // answer had any: §9.10.3's destination may be a sequence, and a producer may write
            // an empty one.
            return discarded.is_empty().then_some(NamingGap::EmptyMapping);
        }
        // The clause's first method, and a font that carries the table has taken it: the
        // producer stated what its codes mean and left this one out. Distinguished from a font
        // with no table at all because they are different facts about the file — one is a
        // producer's incomplete statement, the other is no statement.
        if !self.to_unicode.is_empty() {
            return Some(NamingGap::IncompleteToUnicode);
        }
        // The clause's second method: "[i]f the font is a simple font and the glyph selection
        // algorithm … uses a glyph name, that name can be looked up in the Adobe Glyph List and
        // Adobe Glyph List for New Fonts". A name was used and neither list holds it.
        if let Some(name) = self.selected_glyph_name(code) {
            return Some(NamingGap::UnlistedName(name.to_owned()));
        }
        match &self.mapping {
            // The clause's third method, whose own first sentence says which composite fonts it
            // is for — the predefined `CMap`s "(except Identity -H and Identity -V )" and the
            // registered collections. `self.collection` is exactly that test, resolved when the
            // font was loaded.
            CodeMapping::Composite { .. } | CodeMapping::Substituted { .. } => {
                Some(if self.collection.is_some() {
                    NamingGap::UnnamedCid
                } else {
                    NamingGap::UnaddressableCid
                })
            }
            // A simple font that used no name at all: a symbolic `TrueType` selecting by code
            // through a `cmap` subtable (§9.6.5.4), whose program then named nothing either.
            CodeMapping::Named(_) => Some(NamingGap::UnnamedGlyph),
            // No method of the clause's was tried, because the font draws nothing and this
            // reader states no character for a mark the page does not carry. A code here has
            // a displacement and no meaning; see [`Self::metrics_only`].
            CodeMapping::MetricsOnly { cmap } => Some(if cmap.is_some() {
                NamingGap::UnaddressableCid
            } else {
                NamingGap::UnnamedGlyph
            }),
        }
    }

    /// The glyph name a simple font's encoding selects for a code, where it selects one.
    ///
    /// §9.6.5's glyph selection for a simple font is by name, and this is the name that was
    /// used — the same table [`Self::text`] takes §9.10.2's second method from, so the two
    /// cannot disagree about whether a name existed.
    ///
    /// **Public because *which name was used* is a different question from *what the code
    /// means*, and only the first one some callers are asking.** [`Self::text`] and
    /// [`Self::naming_gap`] both answer the second: a code whose name neither Adobe list holds
    /// still gets an answer out of them, because §9.10.2 ends by permitting a processor to
    /// choose one where its three methods fail, and `Self::text_from_program` takes that
    /// permission. A caller asking whether the *name* is a listed one therefore cannot read the
    /// answer off either — the permission has already hidden it — and this is what it needs.
    ///
    /// `None` for a composite font, which selects by CID rather than by name (§9.7.4.2), and
    /// for a code the encoding in force leaves unnamed.
    #[must_use]
    pub fn selected_glyph_name(&self, code: Code) -> Option<&str> {
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        self.glyph_names
            .as_ref()?
            .names
            .get(usize::try_from(code.value()).ok()?)
            .map(Cow::as_ref)
            .filter(|name| !name.is_empty())
    }

    /// [`Self::selected_glyph_name`] where the file, or a clause on the file's behalf, gives the
    /// code that name; `None` where this reader assumed it
    /// (`crate::glyph_names::assumed_names`).
    ///
    /// The one a caller asks who writes the name, or the character it stands for, as the file's.
    #[must_use]
    pub fn stated_glyph_name(&self, code: Code) -> Option<&str> {
        self.selected_glyph_name(code)
            .filter(|_| !self.assumes_the_name_of(code))
    }

    /// Whether a code's glyph name is this reader's assumption.
    fn assumes_the_name_of(&self, code: Code) -> bool {
        self.glyph_names
            .as_ref()
            .is_some_and(|selected| selected.assumed.contains(code.value()))
    }

    /// Which encoding gave [`Self::selected_glyph_name`] its name for a code, where it names one.
    ///
    /// The program's only where a name-keyed program's built-in encoding was the base and the
    /// document's `/Encoding` left the code to it; every other name is the document's (ADR 7109).
    pub(super) fn glyph_name_origin(&self, code: Code) -> Option<GlyphNameOrigin> {
        self.selected_glyph_name(code)?;
        let selected = self.glyph_names.as_ref()?;
        Some(if selected.program_named.contains(code.value()) {
            GlyphNameOrigin::Program
        } else {
            GlyphNameOrigin::Document
        })
    }

    /// §9.10.2's last resort: the name the *font program* gives the glyph that was drawn.
    ///
    /// The clause's three methods are tried first and in its order. Where all three fail it
    /// states an outcome and a permission in one sentence:
    ///
    /// > If these methods fail to produce a Unicode value, there is no way to determine what
    /// > the character code represents in which case a PDF processor may choose a character
    /// > code of their choosing.
    ///
    /// This is that choice, and it is a choice rather than a fourth method — the second method
    /// asks for "the glyph name the glyph selection algorithm uses", and a symbolic `TrueType`
    /// selects its glyph by *code* through a `cmap` subtable, so no name was used. What is
    /// available instead is the program's own `post` table, which states what the glyph it drew
    /// is called, and the Adobe Glyph List, which states what that name means. Neither is a
    /// guess: both are read from data the file itself carries, which is the same instrument
    /// §9.6.5.4's own last resort uses for the *forward* direction.
    ///
    /// `issue15910.pdf` is the case. Its `/F10` is a symbolic `TrueType` Arial subset with no
    /// `/Encoding` and no `/ToUnicode`, drawing `(Allgäu)` and `(Käferhofen 10)`; both methods
    /// above return nothing and the page read back as though those two lines were not there.
    ///
    /// It cannot invent text where a font does not name its glyphs: a `post` table of version
    /// 3.0 holds no names at all, and a name outside the Adobe Glyph List answers `None`. That
    /// is what keeps it from being the fallback-that-fills-the-page this project forbids —
    /// measured over the pdf.js corpus rather than assumed (ADR 0067).
    ///
    /// **Two statements the program makes, in that order.** The `post` table names the glyph,
    /// which the Adobe Glyph List turns into a character — the same step §9.10.2's own second
    /// method takes, from a name the file supplies rather than one the encoding chose. Failing
    /// that, the program's Unicode `cmap` subtable is inverted: an entry mapping U+00E4 to
    /// glyph 74 is the font saying that glyph 74 is `ä`, whichever direction it is read in.
    /// `issue15910.pdf` needs the second, because its `post` is version 2.0 with every name an
    /// empty string — a table that satisfies the format and states nothing.
    ///
    /// **A composite font reaches this too** (ADR 0259). §9.10.2's third method does not apply
    /// to every composite font, and the clause says so in its own first line:
    ///
    /// > If the font is a composite font that uses one of the predefined CMaps listed in
    /// > "Table 116 -Predefined CJK CMap names" (except Identity -H and Identity -V ) or whose
    /// > descendant CIDFont uses the Adobe-GB1, Adobe-CNS1, Adobe-Japan1, Adobe-Korea1
    /// > (deprecated in PDF 2.0 (2020)) or Adobe-KR (added in PDF 2.0 (2020)) character
    /// > collection
    ///
    /// An `Identity-H` font whose descendant is `Adobe-Identity` is excluded by name from the
    /// third method and cannot use the second, so a `/ToUnicode` that answers nothing leaves
    /// *every* method failed — which is the precondition of the permission quoted above, and a
    /// refusal would decline it. Three documents in `doc/corpora/pdfbox` are that shape, and a
    /// refusal reads all three back short or blank while reporting nothing:
    /// `PDFBOX-4322-Empty-ToUnicode-reduced.pdf` (a `/ToUnicode` that is a copy of the `Identity-H`
    /// CID `CMap`, so it holds no `bfchar` or `bfrange` at all and §9.10.3 requires those),
    /// `PDFBOX-5838-0024320-reduced.pdf` (a `/ToUnicode` covering 8 of its 15 codes, reading
    /// `H Reeach Pec` for `Honors Research Project`) and `sample_fonts_solidconvertor.pdf` (two
    /// fonts whose `/ToUnicode` is the *name* `/Identity-H`, two whole lines of the page read back
    /// as nothing).
    ///
    /// The route is the same data in the same order, one step longer: the `CMap` gives a CID,
    /// §9.7.4.2's `/CIDToGIDMap` gives the glyph, and the program then names it. Nothing here is
    /// a guess about a code — it is the program's statement about a glyph the file's own tables
    /// selected.
    ///
    /// Under every answer but [`Answer::Chosen`] a stand-in's program is not asked and the code is
    /// not read as its character: [`Self::stated_text`] says why.
    fn text_from_program(&self, answer: Answer, code: Code, out: &mut String) -> bool {
        if answer != Answer::Chosen && self.substituted {
            return false;
        }
        let glyph = match &self.mapping {
            CodeMapping::Named(_) => self.glyph_for_selector(code.value()),
            // §9.7.6.3's notdef fallbacks are deliberately not taken here, which is why this
            // is not `glyph_for`: a code that reached CID 0 drew a substitute, and naming
            // what the substitute is called would put a character on a page that shows none.
            CodeMapping::Composite { cmap, .. } => {
                cmap.cid(code).and_then(|cid| self.glyph_for_selector(cid))
            }
            // A substitute is reached through what a code *means*, so there is no glyph of
            // the document's own to ask about.
            CodeMapping::Substituted { .. } | CodeMapping::MetricsOnly { .. } => None,
        };
        let said = glyph.and_then(|glyph| self.program_characters().get(&glyph));
        let character = match said {
            Some(&ProgramText::Character(character)) => Some(character),
            Some(&ProgramText::Overruled { name, character }) => Some(match answer {
                Answer::Chosen => name,
                Answer::Stated | Answer::StatedUnknown => character,
            }),
            Some(ProgramText::Several(_)) | None => None,
        };
        if let Some(character) = character
            && answer.is_settled_by_character(character)
        {
            out.push(character);
            return true;
        }
        match said {
            Some(ProgramText::Several(text)) if answer.is_settled_by(text) => {
                out.push_str(text);
                true
            }
            // §9.10.2's closing permission — "a PDF processor may choose a character code of
            // their choosing" — is a *reader's* choice, and this reader declines it for a font
            // whose glyphs are not on the page: a choice made for a code no mark stands for is
            // text the file never stated. See [`Self::metrics_only`] and ADR 8709.
            _ if self.is_metrics_only() => false,
            // The choices, the nearest to the file first: the name the producer wrote beside the
            // code, the count a `/ToUnicode` range began for it (ADR 10218), the code itself.
            _ => {
                self.text_from_an_unselected_name(answer, code, out)
                    || (answer == Answer::Chosen
                        && (self.to_unicode.append_carried(code, out)
                            || Self::text_from_the_code(code, out)))
            }
        }
    }

    /// The same permission's next choice, for a symbolic `TrueType` font: the name its ignored
    /// `/Encoding` writes for the code, through the Adobe Glyph List.
    ///
    /// §9.6.5.4 ignores that entry, so no glyph was selected by the name and §9.10.2's second
    /// method — "if the font is a simple font and the glyph selection algorithm (see 9.6.5) uses
    /// a glyph name" — does not apply (ADR 3429). But the clause ends where its methods fail:
    ///
    /// > If these methods fail to produce a Unicode value, there is no way to determine what the
    /// > character code represents in which case a PDF processor may choose a character code of
    /// > their choosing.
    ///
    /// and this reader's choice is the character the producer named for the code, ahead of the
    /// code itself and below anything the program says of the glyph it drew. `canvas.pdf`,
    /// `issue8229.pdf` and `issue14497.pdf` in the pdf.js corpus are subsets flagged symbolic
    /// whose (3, 0) subtable is the only `cmap` and whose `/Differences` names every code; the
    /// code itself is a control character in all three (ADR 4263).
    fn text_from_an_unselected_name(&self, answer: Answer, code: Code, out: &mut String) -> bool {
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let Some(text) = usize::try_from(code.value())
            .ok()
            .zip(self.unselected_names.as_ref())
            .and_then(|(index, names)| names.get(index))
            .filter(|name| !name.is_empty())
            .and_then(|name| encoding::text_for(name))
            .filter(|text| answer.is_settled_by(text))
        else {
            return false;
        };
        out.push_str(&text);
        true
    }

    /// What the embedded program calls each glyph it defines, built once.
    ///
    /// [`LoadedFont::text_from_program`] states the two sources and their order; this is where
    /// they are read. The `post` table is applied second so that it overwrites the inverted
    /// `cmap`, which is that order; a name that states no character leaves the `cmap`'s entry
    /// beside it ([`ProgramText::Overruled`]).
    ///
    /// **Both are read at once, rather than inverting the `cmap` only for a glyph the `post`
    /// table left unanswered.** A subset embedded for a composite font is normally `post`
    /// version 3.0, which holds no names at all, so the second source is needed for essentially
    /// every glyph and deferring it would buy a branch rather than a table walk. The walk
    /// is one pass over the mappings the font states, once per font, and only for a font that
    /// got this far.
    ///
    /// A `post` name is read by [`encoding::text_for`], as every other glyph name is, so a
    /// ligature's gives back the characters it joins.
    fn program_characters(&self) -> &BTreeMap<u16, ProgramText> {
        self.program_by_glyph.get_or_init(|| {
            let Ok(font) = FontRef::new(&self.data) else {
                return BTreeMap::new();
            };
            let mut by_glyph: BTreeMap<u16, ProgramText> = invert_charmap(&font)
                .into_iter()
                .map(|(glyph, character)| (glyph, ProgramText::Character(character)))
                .collect();
            // Resolved once for the face: asking `read-fonts` glyph by glyph would step over
            // every earlier name for each one (ADR 1584).
            let post = PostNames::new(&font);
            let glyphs = font.maxp().map_or(0, |maxp| maxp.num_glyphs());
            for glyph in 0..glyphs {
                if let Some(text) = post
                    .name(glyph)
                    .filter(|name| !name.is_empty())
                    .and_then(ProgramText::of_name)
                {
                    let text = text.over(by_glyph.get(&glyph));
                    by_glyph.insert(glyph, text);
                }
            }
            by_glyph
        })
    }

    /// §9.10.2's last resort, once the program has been asked and has said nothing.
    ///
    /// The clause states the outcome and the licence in one sentence — see
    /// [`LoadedFont::text_from_program`], which quotes it — and this is the second thing that
    /// sentence permits: the **code itself**, where it is a printable ASCII byte.
    ///
    /// 0x21 to 0x7E is the range in which a byte and a Unicode code point mean the same character
    /// under every encoding §9.6.5 states, so a code outside it is one this declines rather than
    /// guesses at. Space is excluded because a readback of whitespace is what `Interpretation` uses
    /// to tell a missing mark from a blank one.
    ///
    /// `issue2017r.pdf` is the witness: a symbolic `TrueType` subset with no `/Encoding` at all,
    /// whose `post` table names nothing and whose `cmap` is a (3, 0) symbolic subtable — inverting
    /// that gives *codes* rather than Unicode, so every method above correctly declines and a page
    /// reading `ABCDEFGHIJKLMNOPQRSTUVWYZ` read back as nothing.
    ///
    /// **A code of more than one byte is declined**, and the guard is written down because the
    /// argument above is entirely about bytes: §9.6.5's encodings are one byte per code, so a
    /// two-byte code whose *value* happens to be 0x004A is not "the letter J spelled as a byte",
    /// it is a `CMap`'s two-byte code that no encoding of the standard's has anything to say
    /// about. Only a simple font could reach here until composite fonts joined
    /// [`LoadedFont::text_from_program`], which is why this costs nothing today and would have
    /// been wrong tomorrow — `PDFBOX-4322-Empty-ToUnicode-reduced.pdf` shows `<004a0075…>` and
    /// would read back `Justin` from the arithmetic rather than from its font.
    fn text_from_the_code(code: Code, out: &mut String) -> bool {
        if code.length() != 1 {
            return false;
        }
        let Ok(byte) = u8::try_from(code.value()) else {
            return false;
        };
        if !(0x21..=0x7E).contains(&byte) {
            return false;
        }
        out.push(char::from(byte));
        true
    }

    /// The one character the font's own `/ToUnicode` states this code stands for (§9.10.3).
    ///
    /// `None` for a font carrying no `/ToUnicode`, for a code it does not map, and for one it
    /// maps to more than one character. Only the producer's statement answers here, never
    /// [`Self::text`]'s later methods: a caller asking which character the *file* says a code is
    /// must not be handed this reader's inference (ADR 1942).
    #[must_use]
    pub fn stated_character(&self, code: Code) -> Option<char> {
        self.to_unicode.char_for(code)
    }

    /// Whether [`Self::code_for`] can answer for this font at all.
    ///
    /// The distinction is public so a caller can report *which* of the two refusals it hit —
    /// "this font lacks that character" and "this font cannot be addressed by character" are not
    /// the same statement.
    ///
    /// **A composite font answers too** (ADR 0337): a `CMap`'s codespace ranges decide a code's
    /// length (§9.7.6.2), and [`crate::cmap::CMap::each_addressable_code`] inverts them, and the
    /// one case left is a `CMap` stating more codes than that walk will visit.
    #[must_use]
    pub fn addresses_characters(&self) -> bool {
        self.codes_by_meaning().is_some()
    }

    /// The code that draws a character, for a font this crate can address that way.
    ///
    /// The inverse of [`Self::text`], and deliberately built *by running it*: every code the
    /// font defines is asked what it means, and a character is answered with the first of the
    /// codes meaning it that reaches a glyph. That construction is what makes the answer
    /// trustworthy — a code this returns is a code that draws the character asked for, because
    /// the two directions traverse the same tables.
    ///
    /// **Only the character asked for is asked which glyph it reaches** (ADR 7901). For a
    /// substituted font that question may search this machine's fonts once per character the
    /// stand-in face does not draw (ADR 3067), so asking it of every code a `CMap` states — up to
    /// `MAX_ADDRESSABLE_CODES` — made the cost of encoding a field's few characters the
    /// codespace's size times the machine's catalogue. The answer is the same either way: the
    /// meanings are kept in the walk's order, and the first that draws is the one returned.
    ///
    /// Needed by ISO 32000-2 §12.7.4.3, where a processor writes the content stream itself: a
    /// field's value arrives as a §7.9.2.2 text string and has to leave as bytes in the
    /// font's own encoding. Every other route through this crate starts from a code the
    /// document already wrote.
    #[must_use]
    pub fn code_for(&self, character: char) -> Option<Code> {
        self.codes_by_meaning()?
            .get(&character)?
            .iter()
            .copied()
            .find(|&code| self.glyph_for(code).is_some())
    }

    /// The codes this font can be addressed by, keyed by the one character each means, in the
    /// order the walk met them; which of them reaches a glyph is [`Self::code_for`]'s question.
    ///
    /// Two populations, and which one a font has is the whole of the difference between a
    /// simple font and a composite one. A simple font's codes are the 256 §9.7.1 gives it —
    /// "each byte of a string to be shown selects one glyph" — and the whole set can be walked.
    /// A composite font's are whatever its `CMap` states and its codespace admits, which is
    /// [`crate::cmap::CMap::each_addressable_code`].
    ///
    /// `None` where the walk declined, which is one case: a `CMap` stating more codes than
    /// [`MAX_ADDRESSABLE_CODES`]. Nothing is answered from a table that stopped early, because a
    /// caller cannot tell "no code for this character" from "the search gave up" and would
    /// report the first while the second is true.
    pub(super) fn codes_by_meaning(&self) -> Option<&BTreeMap<char, Vec<Code>>> {
        self.codes_by_character
            .get_or_init(|| self.build_codes_by_meaning())
            .as_ref()
    }

    /// Builds the table [`Self::codes_by_meaning`] hands out, once.
    fn build_codes_by_meaning(&self) -> Option<BTreeMap<char, Vec<Code>>> {
        let mut map: BTreeMap<char, Vec<Code>> = BTreeMap::new();
        let mut meaning = String::new();
        let mut consider = |code: Code| {
            meaning.clear();
            if !self.text(code, &mut meaning) {
                return;
            }
            let mut characters = meaning.chars();
            // A code standing for more than one character — an `ffi` ligature's `/ToUnicode`
            // entry — cannot answer "which code draws this character", because using it would
            // draw the other characters too.
            let (Some(single), None) = (characters.next(), characters.next()) else {
                return;
            };
            map.entry(single).or_default().push(code);
        };
        match self.cmap() {
            None => {
                for byte in 0..=u8::MAX {
                    consider(Code::single_byte(byte));
                }
            }
            Some(cmap) => {
                if !cmap.each_addressable_code(MAX_ADDRESSABLE_CODES, &mut consider) {
                    return None;
                }
            }
        }
        Some(map)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use crate::cmap::Code;
    use crate::loading::LoadedFont;
    use crate::truetype::truetype_encoding_tests::{post, sfnt};

    /// A `cmap` of format 4 subtables, each a Windows encoding ID and the first of two consecutive
    /// keys, which it maps to glyphs 1 and 2.
    fn cmap_of(subtables: &[(u16, u16)]) -> Vec<u8> {
        /// A subtable's length in bytes: the sixteen words below.
        const LENGTH: u16 = 32;

        let count = u16::try_from(subtables.len()).expect("a few subtables");
        let mut table = Vec::new();
        for word in [0, count] {
            table.extend_from_slice(&word.to_be_bytes());
        }
        let mut offset = u32::from(count).saturating_mul(8).saturating_add(4);
        for (encoding, _) in subtables {
            table.extend_from_slice(&3_u16.to_be_bytes());
            table.extend_from_slice(&encoding.to_be_bytes());
            table.extend_from_slice(&offset.to_be_bytes());
            offset = offset.saturating_add(u32::from(LENGTH));
        }
        for (_, first) in subtables {
            let words: [u16; 16] = [
                4,
                LENGTH,
                0,                       // language
                4,                       // segCountX2
                4,                       // searchRange
                1,                       // entrySelector
                0,                       // rangeShift
                first.saturating_add(1), // endCode
                0xFFFF,
                0,      // reservedPad
                *first, // startCode
                0xFFFF,
                1_u16.wrapping_sub(*first), // idDelta: the first key wraps to glyph 1
                1,                          // and 0xFFFF to glyph 0
                0,                          // idRangeOffset
                0,
            ];
            table.extend(words.iter().flat_map(|word| word.to_be_bytes()));
        }
        table
    }

    /// A shipped face with its `cmap` and its `post` replaced, or its `post` dropped.
    fn program(cmap: Vec<u8>, post: Option<Vec<u8>>) -> Vec<u8> {
        let face = include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");
        let tables = crate::sfnt::sfnt_tables(face).expect("the face has a table directory");
        let mut kept: Vec<([u8; 4], Vec<u8>)> = tables
            .iter()
            .filter(|(tag, _)| tag.as_slice() != b"cmap" && tag.as_slice() != b"post")
            .map(|(tag, (offset, length))| {
                let tag: [u8; 4] = tag.as_slice().try_into().expect("a four-byte tag");
                let end = offset.saturating_add(*length);
                (tag, face[*offset..end].to_vec())
            })
            .collect();
        kept.push((*b"cmap", cmap));
        kept.extend(post.map(|post| (*b"post", post)));
        kept.sort_by_key(|(tag, _)| *tag);
        sfnt(&kept)
    }

    /// A symbolic `TrueType` font of codes 1 and 2 with `encoding` in its dictionary and `program`
    /// embedded.
    fn symbolic_font(encoding: &str, program: &[u8]) -> LoadedFont {
        let entries = format!("/FirstChar 1 /LastChar 2 /Widths [500 500] {encoding}");
        truetype_font(&entries, "/Flags 4 /FontFile2 2 0 R", program)
    }

    /// A `TrueType` font with `entries` in its dictionary and `descriptor` in its descriptor,
    /// beside `program` as object 2, an `ASCIIHexDecode` stream.
    fn truetype_font(entries: &str, descriptor: &str, program: &[u8]) -> LoadedFont {
        let mut hex = String::new();
        for byte in program {
            let _ = write!(hex, "{byte:02X}");
        }
        let objects = [
            format!(
                "1 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /Fixture {entries} \
                 /FontDescriptor << {descriptor} >> >>\nendobj\n"
            ),
            format!(
                "2 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream\n\
                 endobj\n",
                hex.len().saturating_add(1)
            ),
        ];
        loaded(&objects)
    }

    /// The font whose dictionary is the first of `objects`, which are numbered from 1.
    fn loaded(objects: &[String]) -> LoadedFont {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in objects {
            offsets.push(out.len());
            out.push_str(object);
        }
        let xref_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let document = pdf_syntax::Document::open(out.into_bytes()).expect("a valid PDF");
        let dict = document
            .get(pdf_syntax::ObjectId {
                number: 1,
                generation: 0,
            })
            .as_dict()
            .expect("object 1 is the font dictionary")
            .clone();
        LoadedFont::load(&document, &dict, "F1").expect("the fixture loads")
    }

    /// ISO 32000-2 §9.10.2's methods name neither code: no `/ToUnicode`, and §9.6.5.4 ignores a
    /// symbolic font's `/Encoding`, so no glyph was selected by a name. The clause's closing
    /// permission is this reader's, which takes the name the producer wrote for the code — and
    /// never the (3, 0) subtable's key, which §9.6.5.4 makes a prefixed code rather than a
    /// character (ADR 4263).
    #[test]
    fn a_symbolic_fonts_unselected_name_is_the_character_chosen_where_every_method_fails() {
        let font = symbolic_font(
            "/Encoding << /Differences [1 /h /i] >>",
            &program(cmap_of(&[(0, 0xF001)]), None),
        );
        for (code, wanted) in [(1, "h"), (2, "i")] {
            let mut text = String::new();
            assert!(font.text(Code::single_byte(code), &mut text));
            assert_eq!(text, wanted, "code {code}");
        }
    }

    /// The text `font` gives for `code`, or `None` where it gives none.
    fn text(font: &LoadedFont, code: u8) -> Option<String> {
        let mut text = String::new();
        font.text(Code::single_byte(code), &mut text)
            .then_some(text)
    }

    /// A program with a (3, 0) and a (3, 1) subtable draws by the first (ISO 32000-2 §9.6.5.4) and
    /// says what its glyphs are by the second, whose keys are characters: no `/ToUnicode`, no
    /// `/Encoding` and no `post` name says anything before it.
    #[test]
    fn a_program_with_both_subtables_is_read_back_through_its_unicode_one() {
        let both = program(cmap_of(&[(0, 0xF001), (1, 0x0416)]), None);
        let font = symbolic_font("", &both);
        assert_eq!(font.glyph_index(Code::single_byte(1)), Some(1));
        assert_eq!(text(&font, 1).as_deref(), Some("\u{416}"));
        assert_eq!(text(&font, 2).as_deref(), Some("\u{417}"));

        let restated = program(cmap_of(&[(0, 0xF001), (1, 0xF001)]), None);
        assert_eq!(
            text(&symbolic_font("", &restated), 1),
            None,
            "a (3, 0) subtable's prefixed code is no character wherever it is repeated"
        );
    }

    /// A ligature's `post` name gives back the characters it joins, by the Adobe Glyph List
    /// Specification's reading of an underscore, as the same name in an `/Encoding` does.
    #[test]
    fn a_ligatures_post_name_is_every_character_it_joins() {
        let named = program(cmap_of(&[(0, 0xF001)]), Some(post(2, "f_i")));
        assert_eq!(text(&symbolic_font("", &named), 2).as_deref(), Some("fi"));
    }

    /// What `font` states for `code`: its text, and the glyph name of the code.
    fn stated(font: &LoadedFont, code: u8) -> (Option<String>, Option<&str>) {
        let code = Code::single_byte(code);
        let mut text = String::new();
        let states = font.stated_text(code, &mut text);
        (states.then_some(text), font.stated_glyph_name(code))
    }

    /// ISO 32000-2 §9.6.5.1's Table 112 makes a symbolic font's base encoding its program's own,
    /// and an embedded program's too, so a font without an `/Encoding` whose program maps codes
    /// and says no character states none: neither `StandardEncoding`'s name for 0x21 nor the
    /// code read as its character is the file's, though a reader of text is given both.
    #[test]
    fn a_character_this_reader_assumed_is_text_and_no_statement() {
        let subset = program(cmap_of(&[(0, 0xF021)]), None);
        for flags in [4, 32] {
            let descriptor = format!("/Flags {flags} /FontFile2 2 0 R");
            let font = truetype_font(
                "/FirstChar 33 /LastChar 34 /Widths [500 500]",
                &descriptor,
                &subset,
            );
            assert_eq!(text(&font, 0x21).as_deref(), Some("!"), "/Flags {flags}");
            assert_eq!(stated(&font, 0x21), (None, None), "/Flags {flags}");
        }
    }

    /// The name a producer wrote is a statement wherever the clause has it select no glyph, and
    /// so is the program's own Unicode subtable.
    #[test]
    fn a_name_the_file_writes_and_the_programs_unicode_subtable_are_statements() {
        let named = symbolic_font(
            "/Encoding << /Differences [1 /h] >>",
            &program(cmap_of(&[(0, 0xF001)]), None),
        );
        assert_eq!(stated(&named, 1).0.as_deref(), Some("h"));
        assert_eq!(stated(&named, 2).0, None, "the file names code 1 alone");

        let both = symbolic_font("", &program(cmap_of(&[(0, 0xF001), (1, 0x0416)]), None));
        assert_eq!(stated(&both, 1).0.as_deref(), Some("\u{416}"));
    }

    /// Of a font whose program is not embedded, Table 112 makes `StandardEncoding` a nonsymbolic
    /// one's base encoding, which states the character, and a symbolic one's its program's own,
    /// which nobody has: the face standing in for it speaks of the character this reader assumed.
    #[test]
    fn standard_encoding_is_a_statement_of_an_unembedded_nonsymbolic_font_alone() {
        let entries = "/FirstChar 65 /LastChar 65 /Widths [667]";
        let nonsymbolic = truetype_font(entries, "/Flags 32", &[]);
        assert_eq!(
            stated(&nonsymbolic, b'A'),
            (Some("A".to_owned()), Some("A"))
        );

        let symbolic = truetype_font(entries, "/Flags 4", &[]);
        assert_eq!(text(&symbolic, b'A').as_deref(), Some("A"));
        assert_eq!(stated(&symbolic, b'A'), (None, None));
    }

    /// `font`'s `/ToUnicode` maps codes 1 and 2 to `map`, over a program that says U+0416 and
    /// U+0417 of them by its Unicode subtable, or over one that says nothing.
    fn mapped_font(map: &str, says: bool) -> LoadedFont {
        let subtables: &[(u16, u16)] = if says {
            &[(0, 0xF001), (1, 0x0416)]
        } else {
            &[(0, 0xF001)]
        };
        let map = format!("2 beginbfchar <01> <{map}> <02> <{map}> endbfchar");
        let mut font = symbolic_font("", &program(cmap_of(subtables), None));
        font.to_unicode = crate::tounicode::ToUnicode::parse(map.as_bytes());
        font
    }

    /// ISO 32000-2 §9.10.2 puts the `/ToUnicode` first, and a reader of text takes whatever it
    /// gives. ISO 19005-2 section 6.2.11.7.2 refuses three values as placeholders, so for a caller
    /// that writes the file's statement down the next source is asked (ADR 10098); U+FFFD, which it
    /// does not refuse and which says that the character is unknown, stays where no other names it.
    #[test]
    fn a_placeholder_is_text_to_a_reader_and_no_statement_of_the_files() {
        for (map, value) in [("0000", "\0"), ("FEFF", "\u{FEFF}"), ("FFFE", "\u{FFFE}")] {
            let font = mapped_font(map, true);
            assert_eq!(text(&font, 1).as_deref(), Some(value), "what search meets");
            assert_eq!(stated(&font, 1).0.as_deref(), Some("\u{416}"), "{map}");
            assert_eq!(stated(&mapped_font(map, false), 1).0, None, "{map}");
        }
        let font = mapped_font("FFFD", true);
        assert_eq!(text(&font, 1).as_deref(), Some("\u{FFFD}"));
        assert_eq!(stated(&font, 1).0.as_deref(), Some("\u{416}"));
        assert_eq!(
            stated(&mapped_font("FFFD", false), 1).0.as_deref(),
            Some("\u{FFFD}")
        );
        // A character the map does state is the answer, whatever the program says.
        let font = mapped_font("0041", true);
        assert_eq!(stated(&font, 1).0.as_deref(), Some("A"));
    }

    /// By the Adobe Glyph List Specification `uni0000` spells U+0000, so the name of a code states
    /// no character, and what the program says of the glyph is next.
    #[test]
    fn a_name_that_spells_a_placeholder_is_no_statement() {
        let encoding = "/Encoding << /Differences [1 /uni0000] >>";
        let silent = symbolic_font(encoding, &program(cmap_of(&[(0, 0xF001)]), None));
        assert_eq!(text(&silent, 1).as_deref(), Some("\0"));
        assert_eq!(stated(&silent, 1).0, None);
    }

    /// The program's name for a glyph is asked before its Unicode `cmap`, and a name that spells no
    /// character, or the one for an unknown character, does not hide what the `cmap` says of the
    /// same glyph. A reader of text is answered by the name, as by any name (ADR 10098).
    #[test]
    fn a_programs_name_that_states_nothing_does_not_hide_its_unicode_subtable() {
        for (name, read) in [
            ("uni0000", "\0"),
            ("uniFEFF", "\u{FEFF}"),
            ("uniFFFD", "\u{FFFD}"),
        ] {
            let named = program(cmap_of(&[(0, 0xF001), (1, 0x0416)]), Some(post(1, name)));
            let font = symbolic_font("", &named);
            assert_eq!(text(&font, 1).as_deref(), Some(read), "{name}");
            assert_eq!(stated(&font, 1).0.as_deref(), Some("\u{416}"), "{name}");
        }
        // A name that does state a character is still the first asked.
        let named = program(cmap_of(&[(0, 0xF001), (1, 0x0416)]), Some(post(1, "A")));
        assert_eq!(
            stated(&symbolic_font("", &named), 1).0.as_deref(),
            Some("A")
        );
    }

    /// A composite font of Adobe's collection `ordering` whose CID `cid` is glyph 1 of a program
    /// that says U+0416 of it, or nothing.
    fn font_of_a_collection(ordering: &str, cid: u16, says: bool) -> LoadedFont {
        let subtable = if says { (1, 0x0416) } else { (0, 0xF001) };
        let hex = |bytes: &[u8]| {
            bytes.iter().fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02X}");
                hex
            })
        };
        let stream = |number: usize, data: &str| {
            format!(
                "{number} 0 obj\n<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}>\n\
                 endstream\nendobj\n",
                data.len().saturating_add(1)
            )
        };
        let glyphs = format!("{}0001", "0000".repeat(usize::from(cid)));
        loaded(&[
            format!(
                "1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Fixture /Encoding /Identity-H \
                 /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Fixture \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering ({ordering}) /Supplement 0 >> \
                 /DW 500 /CIDToGIDMap 3 0 R /FontDescriptor << /Flags 4 /FontFile2 2 0 R >> >>] \
                 >>\nendobj\n"
            ),
            stream(2, &hex(&program(cmap_of(&[subtable]), None))),
            stream(3, &glyphs),
        ])
    }

    /// The registered collection is asked the question every source is (ADR 10098). Adobe's
    /// published tables hold U+FFFD for a CID of no character (`Adobe-CNS1-UCS2`'s 0x7C) and
    /// `Adobe-KR-UCS2` U+0000 (0x2DB8): each names none, and the program is asked next.
    #[test]
    fn a_collections_table_that_names_no_character_is_passed_over() {
        for (ordering, cid, read) in [("CNS1", 0x007C, "\u{FFFD}"), ("KR", 0x2DB8, "\0")] {
            for says in [true, false] {
                let font = font_of_a_collection(ordering, cid, says);
                let codes = font.decode(&cid.to_be_bytes());
                let &[code] = codes.as_slice() else {
                    panic!("one code of two bytes: {codes:?}");
                };
                let mut stated = String::new();
                let answers = font.stated_text(code, &mut stated);
                let wanted = if says { "\u{416}" } else { "" };
                assert_eq!((answers, stated.as_str()), (says, wanted), "{ordering}");
                // What a reader of text is given is the clause's third method's, as before.
                let mut text = String::new();
                assert!(font.text(code, &mut text));
                assert_eq!(text, read, "{ordering}");
            }
        }
    }
    /// A `/ToUnicode` that is only a base of the file's own, whose U+FFFD is the file's word, and one
    /// that is only a published base, whose U+FFFD is Adobe's: `Adobe-CNS1-UCS2` holds it for a CID
    /// of no character, and the file names the table and does not hold it.
    #[test]
    fn an_unknown_character_of_a_published_base_is_not_the_files_statement() {
        let unknown = b"1 beginbfchar <01> <FFFD> endbfchar";
        for (published, wanted) in [(false, Some("\u{FFFD}")), (true, None)] {
            let mut font = symbolic_font("", &program(cmap_of(&[(0, 0xF001)]), None));
            let mut base = crate::tounicode::ToUnicode::parse(unknown);
            if published {
                base = base.into_published();
            }
            font.to_unicode = crate::tounicode::ToUnicode::parse_on(b"", Some(base));
            assert_eq!(stated(&font, 1).0.as_deref(), wanted, "{published}");
        }
    }
}
