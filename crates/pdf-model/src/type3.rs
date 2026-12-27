//! Fonts whose glyphs are content streams: Type 3, ISO 32000-2 §9.6.4.
//!
//! # Why this is in `pdf-model` and not in `pdf-font`
//!
//! Every other font in PDF names a *program* — `TrueType`, CFF, Type 1 — and `pdf-font`
//! turns a character code into an outline by reading it. A Type 3 font has no program at
//! all. §9.6.4: "In Type 3 fonts, glyphs shall be defined by streams of PDF graphics
//! operators", each associated with a glyph name and stored in the font's `/CharProcs`
//! dictionary. Drawing one therefore means running the content interpreter, which lives
//! here, so `pdf_font::LoadedFont::load` refuses a Type 3 font and this module picks it up.
//!
//! **Errata Collection 3 strikes the last word of that quotation and writes *objects* in its
//! place** (Issue #111, `/State` `Review` `Accepted`). The published wording is kept above
//! because `doc/md/` is what the quotation gate reads; the strike is one word, so
//! `spec-errata check`'s four-word floor cannot see a quotation resting on it. The same
//! erratum inserts a NOTE saying what the substitution is for — *NOTE 2 Type 3 glyphs can use
//! any PDF operator from any operator category (see "Table 50 - Operator categories" and
//! "Figure 9 - Graphics objects") subject to additional restrictions described in this
//! clause.* So a glyph description is a content stream with nothing withheld from it, and the
//! restrictions are §9.6.4's own — Table 111's `d1` colour rule and §8.6.8's, which
//! `crate::content` applies. Nothing about *this* module moves: it was already the whole
//! interpreter that ran a description, which is the reason the module is here at all.
//!
//! # What is different about a Type 3 glyph
//!
//! Three things, and each of them is a defect if it is missed:
//!
//! - **Glyph space is whatever the font says it is.** §9.2.4 gives every other font a glyph
//!   space of one thousandth of a text-space unit; a Type 3 font states its own through
//!   `/FontMatrix`. A font drawing its glyphs on a 1-unit grid — which real documents do —
//!   is a thousand times larger than the usual convention, so assuming the convention draws
//!   one glyph across the whole page.
//! - **The widths are in that space too.** Table 110 says so explicitly, calling out the
//!   contrast with a Type 1 font's thousandths of text space.
//! - **The encoding is the only mapping there is.** §9.6.5.3: a Type 3 font's mapping from
//!   codes to glyph names "shall be entirely defined by its Encoding entry", and its NOTE
//!   adds that "Type 3 fonts do not support the concept of a default glyph name". A code the
//!   encoding does not name reaches no glyph, and a name absent from `/CharProcs` paints
//!   nothing — neither is an error, and both still advance the text position.
//!
//! The glyph names are *procedure* names and mean nothing outside the font. That is why a Type 3
//! font can never be substituted: `french_diacritics.pdf` names its procedures `/a192`, `/a199`,
//! `/a224`, which are also `ZapfDingbats` glyph names, so a substitute would draw dingbats and
//! report nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_font::stated::UNUSABLE_VALUES;
use pdf_render::{Point, Transform};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use crate::narrowing::finite;

/// What is known about a `/CharProcs` dictionary the file states only in part.
///
/// ISO 32000-2 §7.3.7 states no extent for a dictionary beyond its closing `>>`, so the entries
/// read whole before the damage are a **subset of the producer's own entries** rather than the
/// dictionary — ADR 0784's sentence, and the reason
/// [`pdf_syntax::Document::damaged_dictionary`] is a door a caller comes through by name.
///
/// What makes this consumer able to come through it is §9.6.4's step b), which states the
/// outcome for every key the subset does not have:
///
/// > If the name is not present as a key in CharProcs , no glyph shall be painted.
///
/// So the residue is an **omission the clause itself defines**, not a default this reader chose
/// and not a substitute mark; and §9.6.5.3 makes the mapping "entirely defined by its Encoding
/// entry", which is stated outside the damaged stream and is therefore whole either way it is
/// written — Table 110's `/Differences` array, or one of §9.6.5.1's named encodings out of
/// Annex D — so the glyphs that will paint nothing can be named one by one rather than guessed
/// at. ADR 0866 is the argument and [`Self::undescribed`] is the naming.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharProcsDamage {
    /// How many key–value pairs `/CharProcs` states readably before the damage.
    pub entries: usize,
    /// The byte offset in the file at which reading the dictionary stopped.
    pub stopped_at: usize,
    /// What stopped it, in the parser's own words.
    pub reason: String,
    /// The glyph names §9.6.4's step a) can produce that the prefix has no key for.
    ///
    /// Every one of these paints nothing, which is what step b) says an absent key means. Held
    /// as [`Name`] rather than `String` because §7.3.5 makes the lookup a comparison of bytes.
    pub undescribed: Vec<Name>,
    /// How many of the encoding's names *do* have a description here.
    ///
    /// Each of those descriptions is the producer's own, read under an unbroken tokenisation
    /// from the dictionary's `<<` (ADR 0787).
    pub described: usize,
}

impl CharProcsDamage {
    /// The report a page carries for a font drawn from part of its `/CharProcs`.
    ///
    /// Trap 5: what is drawn is the producer's own and what is not drawn is named, so the
    /// sentence has to carry both halves and the clause that decides the second.
    #[must_use]
    pub fn detail(&self, name: &str) -> String {
        format!(
            "font /{name}'s /CharProcs states {} entr(ies) and then stops being readable at byte \
             {} ({}), so the font is drawn from those entries alone; {} of the {} glyph names its \
             /Encoding states have a description here and {} do not and paint nothing, which is \
             §9.6.4 step b)'s own outcome for a name /CharProcs has no key for",
            self.entries,
            self.stopped_at,
            self.reason,
            self.described,
            self.described.saturating_add(self.undescribed.len()),
            self.undescribed.len(),
        )
    }
}

/// Why a Type 3 font could not be drawn.
///
/// Each variant is an entry Table 110 marks *required* which the file does not have — in form,
/// or, for [`Type3Error::UninvertibleFontMatrix`], an entry present in form whose matrix leaves
/// no glyph an area, which this crate refuses the same way by choice (ADR 3019). There is
/// deliberately no variant for a code that reaches no glyph: §9.6.4 defines that case as
/// painting nothing, so it is correct behaviour rather than a failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Type3Error {
    /// No `/CharProcs`, so the font carries no glyph descriptions at all.
    ///
    /// Raised where the entry is absent, is not a dictionary, or resolves to §7.3.10's null
    /// over an object this file states no readable prefix of. Where it *does* state one, the
    /// prefix is taken and [`CharProcsDamage`] carries what that cost — ADR 0866.
    #[error("font /{name} is a Type 3 font with no /CharProcs dictionary")]
    NoCharProcs {
        /// The resource name, for diagnosis.
        name: String,
    },
    /// No `/FontMatrix`, which is the only statement of how large a glyph is.
    ///
    /// Guessing the common `[0.001 0 0 0.001 0 0]` is available and is not taken: a font
    /// drawing on a 1-unit grid would then be drawn a thousand times too small, silently.
    #[error("font /{name} is a Type 3 font with no /FontMatrix")]
    NoFontMatrix {
        /// The resource name.
        name: String,
    },
    /// A `/FontMatrix` that is present and has no inverse.
    ///
    /// ISO 32000-2 §9.2.4 says what the entry is *for*, and it says it with a `shall`:
    ///
    /// > for a Type 3 font, the transformation from glyph space to text space shall be defined
    /// > by a font matrix specified in an explicit FontMatrix entry in the font
    ///
    /// A matrix with no inverse is still a transformation: §8.3.4 describes one whose a, b, c and
    /// d are all zero as one under which "all user coordinates map to the same device
    /// coordinates", and warns that painting under it "can result in unpredictable behaviour".
    /// It carries the whole of glyph space onto a line or onto a single point, so not one glyph
    /// the font describes has an area in text space, and §9.6.4's "the current transformation
    /// matrix (CTM) shall be the concatenation of the font matrix … and the text space" makes
    /// that the CTM every glyph description then runs under. No clause requires the font to be
    /// refused; refusing it, by name and for this font alone, is this crate's choice (ADR 3019),
    /// for the reason [`Type3Error::NoFontMatrix`] gives about a guessed scale: the common
    /// `[0.001 0 0 0.001 0 0]` is available and is not taken, because a font drawing on a 1-unit
    /// grid would then be a thousand times too small in silence.
    ///
    /// **Refusing the font is what makes the page's own report true.** Running the glyph
    /// descriptions under such a matrix builds one collapsed mark per glyph — 966 of one
    /// corpus page's 1358 commands — which no backend can draw, because a mark with no area
    /// covers no device pixel. The reader was then told that some matrix on the page had no
    /// inverse (`Unsupported::NoninvertibleMatrix`) and *not* that the page's text is missing.
    /// The font is what is broken, the text is what is lost, and both are now said.
    ///
    /// **The witness is a producer writing the matrix to two decimal places**, which is how a
    /// 2048-unit glyph space becomes `/FontMatrix [0.00 0 0 -0.00 0 0]` — §8.3.4 NOTE 3's own
    /// example ("a matrix contains a, b, c, and d elements that are all zero") arrived at by
    /// rounding rather than by scaling by zero. `doc/todo/03` has the population.
    ///
    /// The condition is *no inverse* rather than *six zeros*, which is wider than the witness
    /// on purpose: a matrix that flattens glyph space onto a line leaves no glyph an area either,
    /// and `Transform::invert` is the same predicate the rest of this tree asks of a transform.
    #[error(
        "font /{name} is a Type 3 font whose /FontMatrix [{matrix}] has no inverse, so it \
         maps every glyph onto a point or a line of text space"
    )]
    UninvertibleFontMatrix {
        /// The resource name.
        name: String,
        /// The six numbers the file states, in order, so that a report names the file's own
        /// matrix rather than only the fact that it was refused.
        matrix: String,
    },
    /// No `/Encoding` that names any glyph, so no code reaches a glyph description.
    #[error("font /{name} is a Type 3 font whose /Encoding names no glyph")]
    NoEncoding {
        /// The resource name.
        name: String,
    },
}

/// A Type 3 font: an encoding, a dictionary of glyph procedures, and the matrix that sizes
/// them.
///
/// Holds the `/CharProcs` dictionary rather than the decoded streams because a page uses a
/// handful of the codes a font defines, and decoding the rest would be work for glyphs that
/// are never shown.
#[derive(Debug, Clone)]
pub struct Type3Font {
    /// `/FontMatrix`, which Table 110 defines as "mapping glyph space to text space".
    font_matrix: Transform,
    /// `/FontBBox`, in glyph space, with its corners put in order (§7.9.5); `None` where the
    /// entry is absent, unreadable, or all four zero. See [`Type3Font::extent`].
    font_bbox: Option<[f32; 4]>,
    /// What each code is named, from `/Encoding` (§9.6.5.3).
    ///
    /// A [`Name`] rather than a `String`, because §9.6.4's step b) looks this up in
    /// `/CharProcs` and §7.3.5 makes that lookup a comparison of bytes.
    encoding: BTreeMap<u8, Name>,
    /// The glyph descriptions, keyed by the names the encoding produces.
    char_procs: Dictionary,
    /// Set where `char_procs` is only the part of `/CharProcs` the file states readably.
    ///
    /// `None` for every font whose `/CharProcs` object parses, which is every font of every
    /// conforming file. Where it is set, each entry in `char_procs` is the producer's own and
    /// every entry written after the damage is missing — which §9.6.4's step b) already
    /// defines as painting nothing, so nothing is substituted and the residue is namable.
    /// ADR 0866.
    char_procs_damage: Option<CharProcsDamage>,
    /// `/Widths`, in glyph space, starting at `/FirstChar` and ending at `/LastChar`.
    widths: Vec<f32>,
    /// `/FirstChar`: the code `widths[0]` describes.
    first_char: i64,
    /// The font's own `/Resources`, if it has any.
    resources: Option<Dictionary>,
    /// `/ToUnicode`, the first of §9.10.2's methods and the producer's own statement.
    ///
    /// A Type 3 glyph name names a procedure *and* a character: §9.6.4's step b) is "\[g]et the
    /// glyph name from the Encoding entry", which is the glyph selection algorithm §9.10.2's
    /// second method asks about, and a producer that calls its procedure `/colon` has said which
    /// character it draws. See [`Type3Font::text`] for the two methods that follow this one.
    to_unicode: pdf_font::tounicode::ToUnicode,
    /// Whether this is [`Self::metrics_only`]'s form of a font [`Self::read`] refused: the widths
    /// and the matrix they are read through, and no glyph description.
    metrics_only: bool,
}

impl Type3Font {
    /// What this font holds, in bytes, estimated from the lengths that make it: itself, its
    /// encoding, its `/CharProcs` and `/Resources` dictionaries' entries, its widths and its
    /// `/ToUnicode` (the project owner's `doc/questions/A1719`, ADR 4487).
    ///
    /// **A Type 3 font is charged what it keeps**, not nothing: a document of a million of them,
    /// each named once, otherwise keeps a million `/CharProcs` copies under a budget that saw
    /// none (review 2492, U06). Each dictionary entry is charged at its own size, which counts a
    /// reference — what `/CharProcs` holds — exactly and a nested direct object at its shell.
    #[must_use]
    pub fn resident_bytes(&self) -> usize {
        let entry = size_of::<(Name, Object)>();
        let dictionaries = self
            .char_procs
            .len()
            .saturating_add(self.resources.as_ref().map_or(0, Dictionary::len));
        size_of::<Self>()
            .saturating_add(self.encoding.len().saturating_mul(size_of::<(u8, Name)>()))
            .saturating_add(dictionaries.saturating_mul(entry))
            .saturating_add(self.widths.len().saturating_mul(size_of::<f32>()))
            .saturating_add(self.to_unicode.resident_bytes())
    }

    /// Reads a Type 3 font dictionary.
    ///
    /// # Errors
    ///
    /// See [`Type3Error`]: one variant per required entry of Table 110 whose absence leaves
    /// nothing to draw.
    pub fn read(document: &Document, dict: &Dictionary, name: &str) -> Result<Self, Type3Error> {
        let font_matrix = matrix(document, dict).ok_or_else(|| Type3Error::NoFontMatrix {
            name: name.to_owned(),
        })?;
        // ISO 32000-2 §9.2.4 makes this entry the transformation from glyph space to text
        // space; a matrix with no inverse is not one. See
        // [`Type3Error::UninvertibleFontMatrix`] for why that is the *font's* refusal rather
        // than a per-mark report downstream.
        if font_matrix.invert().is_none() {
            return Err(Type3Error::UninvertibleFontMatrix {
                name: name.to_owned(),
                matrix: format!(
                    "{} {} {} {} {} {}",
                    font_matrix.a,
                    font_matrix.b,
                    font_matrix.c,
                    font_matrix.d,
                    font_matrix.e,
                    font_matrix.f
                ),
            });
        }

        let (char_procs, damaged) =
            char_procs(document, dict).ok_or_else(|| Type3Error::NoCharProcs {
                name: name.to_owned(),
            })?;

        let encoding = encoding(document, dict);
        if encoding.is_empty() {
            return Err(Type3Error::NoEncoding {
                name: name.to_owned(),
            });
        }

        // What the prefix cost, in the only terms §9.6.4 states an outcome in: the glyph names
        // step a) can produce. The encoding is read out of the font dictionary, which is whole,
        // so this is a list rather than an estimate.
        let char_procs_damage = damaged.map(|(stopped_at, reason)| {
            let mut described = 0_usize;
            let mut undescribed = Vec::new();
            let mut seen: Vec<&Name> = Vec::new();
            for glyph in encoding.values() {
                if seen.contains(&glyph) {
                    continue;
                }
                seen.push(glyph);
                if document
                    .get_key_by_name(&char_procs, glyph)
                    .as_stream()
                    .is_some()
                {
                    described = described.saturating_add(1);
                } else {
                    undescribed.push(glyph.clone());
                }
            }
            CharProcsDamage {
                entries: char_procs.len(),
                stopped_at,
                reason,
                undescribed,
                described,
            }
        });

        let (first_char, widths) = widths(document, dict);

        Ok(Self {
            font_matrix,
            font_bbox: font_bbox(document, dict),
            encoding,
            char_procs,
            char_procs_damage,
            widths,
            first_char,
            resources: resources(document, dict),
            to_unicode: pdf_font::to_unicode(document, dict),
            metrics_only: false,
        })
    }

    /// The metrics of a Type 3 font [`Self::read`] refused for want of glyph descriptions or of
    /// an encoding ([`Type3Error::NoCharProcs`], [`Type3Error::NoEncoding`]): its widths through
    /// its `/FontMatrix`, and no glyph to draw.
    ///
    /// ISO 32000-2 §9.4.4:
    ///
    /// > After the glyph is painted, the text matrix shall be updated according to the glyph
    /// > displacement and any spacing parameters that apply.
    ///
    /// and Table 110's `/Widths` state that displacement for every code the font shows: "These
    /// widths shall be interpreted in glyph space as specified by `FontMatrix`". Neither needs a
    /// glyph description or a code-to-name mapping, so a font refused for lacking those still states where the next glyph goes, and
    /// the line after it stays where its producer put it — as an outline font whose program this
    /// reader refused does (`pdf_font::LoadedFont::metrics_only`, ADR 1094; ADR 8064).
    ///
    /// `None` where `/FontMatrix` is absent or has no inverse: then no glyph space is stated for
    /// the widths to be read in, and guessing the common one is what [`Type3Error::NoFontMatrix`]
    /// declines.
    #[must_use]
    pub fn metrics_only(document: &Document, dict: &Dictionary) -> Option<Self> {
        let font_matrix = matrix(document, dict)?;
        font_matrix.invert()?;
        let (first_char, widths) = widths(document, dict);
        Some(Self {
            font_matrix,
            font_bbox: font_bbox(document, dict),
            encoding: BTreeMap::new(),
            char_procs: Dictionary::new(),
            char_procs_damage: None,
            widths,
            first_char,
            resources: None,
            // §9.10.2's first method is a statement of the dictionary about a code, and it is the
            // one route to the code's text a refused font keeps (ADR 8709).
            to_unicode: pdf_font::to_unicode(document, dict),
            metrics_only: true,
        })
    }

    /// Whether this is [`Self::metrics_only`]'s form: a refused font that advances and draws
    /// nothing.
    #[must_use]
    pub fn is_metrics_only(&self) -> bool {
        self.metrics_only
    }

    /// What was lost where this font's `/CharProcs` is only the part the file states readably.
    ///
    /// `None` for every font whose `/CharProcs` object parses. The caller owes the page a report
    /// where it is `Some`, which is trap 5 and which [`CharProcsDamage::detail`] words.
    #[must_use]
    pub fn char_procs_damage(&self) -> Option<&CharProcsDamage> {
        self.char_procs_damage.as_ref()
    }

    /// The glyph description a character code selects, if it reaches one.
    ///
    /// §9.6.4's steps a) and b): look the code up in `/Encoding` to obtain a glyph name,
    /// then look that name up in `/CharProcs`. "If the name is not present as a key in
    /// `CharProcs`, no glyph shall be painted" — which is this returning `None`.
    #[must_use]
    pub fn glyph(&self, document: &Document, code: u32) -> Option<Arc<Stream>> {
        // not a repair: a character code beyond one byte names no glyph, so the lookup answers
        // None.
        let code = u8::try_from(code).ok()?;
        let name = self.encoding.get(&code)?;
        // §7.3.5: two names denote one object only when "the resulting sequences of bytes are
        // … an exact binary match", so the probe carries the encoding's own bytes. A trip
        // through `str` would lose a name a producer wrote with a byte no UTF-8 sequence
        // begins, and would make two such names one (ADR 0438, ADR 0439).
        let entry = document.get_key_by_name(&self.char_procs, name);
        if let Some(glyph) = entry.as_stream() {
            return Some(Arc::clone(glyph));
        }
        // Table 110: each `/CharProcs` value "shall be a content stream". §9.6.4 b) defines the
        // outcome for a name "not present as a key", and §7.3.10 makes a null value that; a
        // value of another type is a damaged description, drawn as that outcome and said.
        if !matches!(entry, Object::Null) {
            noted(
                document,
                &crate::repair::TYPE3_GLYPH_NOT_A_STREAM,
                self.char_procs
                    .get_by_name(name)
                    .and_then(Object::as_reference)
                    .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object),
            );
        }
        None
    }

    /// The object a character code's glyph description is, where `/CharProcs` names it by
    /// reference — which §7.3.8.1 requires of a stream, so this is `None` only for a code that
    /// reaches no description or a `/CharProcs` that is not what Table 110 says.
    ///
    /// The identity rather than the stream: [`Self::glyph`] resolves, and a caller that has to
    /// say *which* stream ran — the content ledger — needs the reference that resolving loses.
    #[must_use]
    pub fn glyph_reference(&self, document: &Document, code: u32) -> Option<ObjectId> {
        // not a repair: a character code beyond one byte names no glyph, so the lookup answers
        // None.
        let code = u8::try_from(code).ok()?;
        let name = self.encoding.get(&code)?;
        // The `/CharProcs` dictionary itself may be a reference this font holds resolved, so
        // the entry is read out of the dictionary in hand and left unresolved.
        let _ = document;
        self.char_procs.get_by_name(name)?.as_reference()
    }

    /// The glyph name §9.6.4 step a) maps a code to, which is what step b) then looks up.
    ///
    /// Separate from [`Self::glyph`] because a report about a glyph description names the
    /// *glyph* rather than the code that reached it: `/CharProcs` is keyed by name, and two
    /// codes may reach one description.
    #[must_use]
    pub fn glyph_name(&self, code: u32) -> Option<&Name> {
        // not a repair: a character code beyond one byte names no glyph, so the lookup answers
        // None.
        let code = u8::try_from(code).ok()?;
        self.encoding.get(&code)
    }

    /// A code's advance width, in text-space units where one em is 1.0.
    ///
    /// Table 110 on `/Widths`: the values "shall be interpreted in glyph space as specified
    /// by `FontMatrix` (unlike the widths of a Type 1 font, which are in thousandths of a unit
    /// of text space)", and "if `FontMatrix` specifies a rotation, only the horizontal
    /// component of the transformed width shall be used". A width is a displacement rather
    /// than a point, so only the matrix's linear part applies to it, and taking the
    /// horizontal component of that leaves the `a` coefficient alone.
    #[must_use]
    pub fn advance(&self, code: u32) -> f32 {
        // "For character codes outside the range FirstChar to LastChar, the width shall be
        // 0" — Table 110, which is why nothing here consults `/MissingWidth`. The array was
        // cut at `/LastChar` when it was read, so both sides of the range end it here.
        // not a repair: a code below `/FirstChar` has no index, and is outside the range.
        let index = i64::from(code)
            .checked_sub(self.first_char)
            .and_then(|index| usize::try_from(index).ok());
        // not a repair: ISO 32000-2 Table 110 gives a code outside FirstChar to LastChar the
        // width 0, and an array short of the range was logged when `widths` read it.
        let width = index
            .and_then(|index| self.widths.get(index))
            .copied()
            .unwrap_or(0.0);
        self.font_matrix.a * width
    }

    /// The matrix mapping this font's glyph space to text space.
    #[must_use]
    pub fn font_matrix(&self) -> Transform {
        self.font_matrix
    }

    /// How far this font's glyphs reach above and below the baseline, in text space at unit
    /// size: `(ascent, descent)`, the reach a glyph's box in the text layer is given.
    ///
    /// ISO 32000-2 §9.6.4 Table 110 requires `/FontBBox` of a Type 3 font, "expressed in the
    /// glyph coordinate system", and it is the font's own statement of where its marks fall;
    /// `/FontMatrix` carries it into text space. Table 120's `/Ascent` and `/Descent` are not
    /// required of a Type 3 font, so the box is the one statement of reach the file is bound
    /// to make. The four corners are carried, and the highest and lowest taken, so a matrix
    /// that shears or turns glyph space still yields the box's reach.
    ///
    /// The same row:
    ///
    /// > If all four elements of the rectangle are zero, a PDF processor shall make no
    /// > assumptions about glyph sizes based on the font bounding box.
    ///
    /// So a box of four zeros, like an absent or unreadable one, gives the em box, one em above
    /// the baseline and nothing below — a documented choice, since the file then states no
    /// reach at all.
    #[must_use]
    pub fn extent(&self) -> (f32, f32) {
        let Some([left, bottom, right, top]) = self.font_bbox else {
            return (1.0, 0.0);
        };
        let heights = [(left, bottom), (right, bottom), (right, top), (left, top)]
            .map(|(x, y)| self.font_matrix.apply(Point::new(x, y)).y);
        let ascent = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let descent = heights.iter().copied().fold(f32::INFINITY, f32::min);
        if ascent.is_finite() && descent.is_finite() && ascent > descent {
            (ascent, descent)
        } else {
            (1.0, 0.0)
        }
    }

    /// The resources a glyph description's operators name, in the order §7.8.3 searches.
    ///
    /// **Errata Collection 3 rewrote this rule and added a step in front of it** — Issue #128,
    /// `/State` `Review` `Completed`, on §7.8.3 and on §9.6.4 together, and invisible to
    /// `doc/md/` because the sponsored copy records EC3 as review markup that the conversion
    /// dropped (ADR 0252, ADR 0253). §9.6.4's step d) used to read "shall be looked up in the
    /// Resources entry of the Type 3 font dictionary. If any glyph descriptions refer to named
    /// resources but this dictionary is absent, the names shall be looked up in the resource
    /// dictionary of the page on which the font is used", and it now points at §7.8.3, which
    /// states a four-step search: the glyph description content **stream's own dictionary**
    /// first, then the Type 3 font dictionary that held the `/CharProcs` entry, and only if
    /// neither states one, the page and what the page inherits (§7.7.3.4).
    ///
    /// So `glyph` is the first step and it is the one this tree did not have — a glyph
    /// description that carried its own `/Resources` was read against the font's or the page's,
    /// which is a different dictionary whenever the two disagree. The last two steps arrive
    /// together in `page`, because the caller's resource dictionary is already the inherited
    /// one.
    #[must_use]
    pub fn resources<'a>(
        &'a self,
        glyph: Option<&'a Dictionary>,
        page: &'a Dictionary,
    ) -> &'a Dictionary {
        // not a repair: the page's own resources stand where the glyph and the font state none, not
        // a value the file states.
        glyph.or(self.resources.as_ref()).unwrap_or(page)
    }

    /// Appends what a character code means, reporting whether anything was found.
    ///
    /// §9.10.2's methods in their order: `/ToUnicode`, then the glyph name the encoding selects,
    /// looked up in the Adobe Glyph List.
    pub fn text(&self, code: u32, out: &mut String) -> bool {
        if self.to_unicode.append(code, out) {
            return true;
        }
        // A refused font selected no glyph procedure, so the second method's condition — a glyph
        // selection that "uses a glyph name" — is not met, and the closing permission is declined
        // for a code no mark stands for: `/ToUnicode` is all such a font reads back (ADR 8709).
        if self.metrics_only {
            return false;
        }
        // §9.10.2's **second** method, which applies here: "[i]f the font is a simple font and the
        // glyph selection algorithm (see 9.6.5, "Character encoding") uses a glyph name, that name
        // can be looked up in the Adobe Glyph List … to obtain the corresponding Unicode value". A
        // Type 3 font is a simple font, and §9.6.4's own step b) is a name: "[g]et the glyph name
        // from the Encoding entry"; §9.6.5.3 makes `/Differences` "the complete character encoding
        // for this font". So a name *is* used, and where it is a name the Adobe Glyph List knows,
        // the clause says what it means.
        //
        // The name is the procedure's and the character's at once: a producer that calls its
        // procedure `/colon` has said which character it draws, in the same table the clause
        // sends every other simple font to. `pr4922.pdf`'s Type 3 font names its twenty glyphs
        // `/P`, `/a`, `/colon`, `/five`, `/hyphen`, `/slash` and so on, and nothing in it is
        // invented.
        if let Some(text) = self.text_of_the_name(code) {
            out.push_str(&text);
            return true;
        }
        // The clause's methods have failed, and what follows is this reader's choice: the count a
        // `/ToUnicode` range began for the code (ADR 10218), then the code itself.
        self.to_unicode.append_carried(code, out) || Self::text_from_the_code(code, out)
    }

    /// Appends the characters the *file* states for a character code, reporting whether it states
    /// any: [`Self::text`] without the guess that ends it, as `pdf_font::LoadedFont::stated_text`
    /// is for a font with a program (ADR 10152).
    ///
    /// The `/ToUnicode` map is asked and then the glyph's name, in §9.10.2's order. A source that
    /// answers with a placeholder has stated no character and the next is asked; a U+FFFD the file
    /// itself writes is its word for a character it does not know, and stands where neither source
    /// names one (ADR 10098). A code read as the character it would be in `StandardEncoding` is this
    /// reader's assumption and never an answer here.
    pub fn stated_text(&self, code: u32, out: &mut String) -> bool {
        let mut mapped = String::new();
        let mapped = self
            .to_unicode
            .append(code, &mut mapped)
            .then_some(mapped)
            .filter(|text| !text.contains(UNUSABLE_VALUES))
            .filter(|text| {
                // One of Adobe's tables, which the map is based on, is not the file's word.
                !text.contains(char::REPLACEMENT_CHARACTER)
                    || self.to_unicode.is_the_files_word(code)
            });
        // The name says nothing for a refused font, as in [`Self::text`].
        let named = (!self.metrics_only)
            .then(|| self.text_of_the_name(code))
            .flatten()
            .filter(|text| !text.contains(UNUSABLE_VALUES));
        let sources = [mapped, named];
        let stated = sources
            .iter()
            .flatten()
            .find(|text| !text.contains(char::REPLACEMENT_CHARACTER))
            .or_else(|| sources.iter().flatten().next());
        stated.is_some_and(|text| {
            out.push_str(text);
            true
        })
    }

    /// Whether [`Self::text`] reads `code` by counting on past the last code §9.10.3 defines of a range,
    /// as `pdf_font::LoadedFont::counted_text` has it for a font with a program (ADR 10626).
    #[must_use]
    pub fn counts_on_to(&self, code: u32) -> bool {
        let (mut counted, mut read) = (String::new(), String::new());
        self.to_unicode.append_carried(code, &mut counted)
            && self.text(code, &mut read)
            && counted == read
    }

    /// What the Adobe Glyph List says the name `/Encoding` gives `code` stands for.
    fn text_of_the_name(&self, code: u32) -> Option<String> {
        // not a repair: a character code beyond one byte names no glyph (§9.6.4), so it has no
        // name to look up.
        let name = self.encoding.get(&u8::try_from(code).ok()?)?;
        pdf_font::encoding::text_for(name.as_str()?)
    }

    /// Which of §9.10.2's methods could have named a code and did not, or `None` where one did.
    ///
    /// The Type 3 half of [`pdf_font::LoadedFont::naming_gap`], whose documentation states the
    /// rule both follow: the answer is the highest-priority method the clause states that this
    /// font could have answered with, because the clause ranks them itself. Only two of them
    /// can apply here — a Type 3 font is a simple font, so the composite route is out by the
    /// clause's own first sentence, and §9.6.5.3 leaves its `/Encoding` as the whole of its
    /// glyph selection.
    #[must_use]
    pub fn naming_gap(&self, code: u32) -> Option<pdf_font::NamingGap> {
        let mut discarded = String::new();
        if self.text(code, &mut discarded) {
            return discarded
                .is_empty()
                .then_some(pdf_font::NamingGap::EmptyMapping);
        }
        if !self.to_unicode.is_empty() {
            return Some(pdf_font::NamingGap::IncompleteToUnicode);
        }
        // not a repair: a character code beyond one byte names no glyph, so the lookup answers
        // None.
        match u8::try_from(code)
            .ok()
            .and_then(|code| self.encoding.get(&code))
        {
            // The gap is a *report*, which is §7.3.5's own "occasionally the need arises to
            // treat a name object as text" and the one place the lossy spelling belongs.
            Some(name) => Some(pdf_font::NamingGap::UnlistedName(
                String::from_utf8_lossy(name.as_bytes()).into_owned(),
            )),
            // §9.6.5.3 makes `/Differences` "the complete character encoding for this font" and
            // its NOTE adds that "Type 3 fonts do not support the concept of a default glyph
            // name", so a code the encoding does not name has no name anywhere — and no glyph
            // either.
            None => Some(pdf_font::NamingGap::UnnamedGlyph),
        }
    }

    /// §9.10.2's last resort, where the name is one the Adobe Glyph List does not know.
    ///
    /// **A choice and not a reading**, and the clause states the licence in the same sentence
    /// that states the outcome:
    ///
    /// > If these methods fail to produce a Unicode value, there is no way to determine what the
    /// > character code represents in which case a PDF processor may choose a character code of
    /// > their choosing.
    ///
    /// The choice is the **code itself**, and only where it is a printable ASCII byte. What
    /// makes it worth taking is a population the corpus names: `dvips` writes a Type 3 font
    /// whose `/Differences` calls every glyph `aNN` after its own code — a name the Adobe Glyph
    /// List cannot resolve — so a whole page of English read back as nothing at all.
    /// `issue918.pdf` is 193 words of it.
    ///
    /// **The bound is what keeps this from being the fallback-that-fills-the-page this project
    /// forbids.** 0x21 to 0x7E is the range in which a byte and a Unicode code point mean the same
    /// character under every encoding §9.6.5 states — `Standard`, `WinAnsi`, `MacRoman` and
    /// `PDFDoc` agree there and differ everywhere else — so a code outside it is one this declines
    /// rather than guesses at. Space is excluded because a readback of whitespace is what
    /// `Interpretation` uses to tell a missing mark from a blank one.
    fn text_from_the_code(code: u32, out: &mut String) -> bool {
        let Ok(byte) = u8::try_from(code) else {
            return false;
        };
        if !(0x21..=0x7E).contains(&byte) {
            return false;
        }
        out.push(char::from(byte));
        true
    }
}

/// Reads `/CharProcs`, taking the part of it the file states where the object will not parse.
///
/// Table 110 requires the entry, and the ordinary answer is the first line: the reference
/// resolves to a dictionary and there is nothing more to say.
///
/// # The second answer, and why this consumer may have it
///
/// Where the reference resolves to §7.3.10's null because the object's dictionary stops
/// part-way, [`Document::damaged_dictionary`] offers the entries that were whole — a **subset of
/// the producer's own entries**, never "the dictionary", because §7.3.7 makes the entries
/// "unordered even though an arbitrary order may be imposed upon them when written in a file"
/// (ADR 0784). ADR 0784 built that door for `Pages`' recovery and left it shut for everything
/// else; this is the second consumer through it, on a test ADR 0866 states and this entry meets
/// in three parts:
///
/// - **The clause states the outcome for an absent key, and states it as an omission.** §9.6.4
///   step b): "If the name is not present as a key in `CharProcs`, no glyph shall be painted."
///   So no entry the damage took becomes a default this reader chose, and none becomes a
///   substitute mark — which is what ADR 0836 refuses a damaged *font program* for, since there
///   §9.6.5.4's closing permission puts marks on the page in place of the producer's. The
///   residue here is the clause's own answer.
/// - **The advances do not move.** Table 110's `/Widths` is an array in the font dictionary,
///   which is whole, so a glyph that paints nothing still advances by what the producer stated
///   and the rest of the line stays where it was put.
/// - **What is lost can be named.** Table 110's `/Encoding` cell and §9.6.5.3 make
///   `/Differences` "the complete character encoding for this font", also in the whole font
///   dictionary, so the glyph names with no description are a list rather than a number.
///
/// `Document::get` is asked first and has to have answered null, which is the identity condition
/// ADR 0784 section 3 states: the prefix is taken for an object the file's own reference names and
/// that nothing readable in the file bears.
///
/// Returns `None` where Table 110's entry is genuinely absent — no entry, a direct value that is
/// not a dictionary, a reference to an object that resolves to something else, or one this file
/// states no readable prefix of — which is [`Type3Error::NoCharProcs`].
fn char_procs(
    document: &Document,
    dict: &Dictionary,
) -> Option<(Dictionary, Option<(usize, String)>)> {
    if let Some(whole) = document.get_key(dict, "CharProcs").as_dict() {
        return Some((whole.clone(), None));
    }
    let id: ObjectId = dict.get("CharProcs")?.as_reference()?;
    // The prefix is a second answer to a caller *already refused*, so the refusal has to have
    // happened: an object number bearing something readable is not this population.
    if !matches!(document.get(id), Object::Null) {
        return None;
    }
    let damaged = document.damaged_dictionary(id)?;
    Some((
        damaged.entries,
        Some((damaged.stopped_at, damaged.error.to_string())),
    ))
}

/// The font's `/Resources`, where it states a dictionary.
///
/// §9.6.4 defines what a glyph is read against when the entry is absent — the page's resources —
/// and Table 110 gives the entry no other type than a dictionary. A value of another type is a
/// damaged entry rather than a deliberate omission, so it is read as absent with
/// `model/type3-resources-not-a-dictionary` recorded; §7.3.10's null is absent.
fn resources(document: &Document, dict: &Dictionary) -> Option<Dictionary> {
    let entry = document.get_key(dict, "Resources");
    if let Some(resources) = entry.as_dict() {
        return Some(resources.clone());
    }
    if !matches!(entry, Object::Null) {
        noted(
            document,
            &crate::repair::TYPE3_RESOURCES_NOT_A_DICTIONARY,
            entry_site(dict, "Resources"),
        );
    }
    None
}

/// `/FontBBox` read as §7.9.5's rectangle: "any two diagonally opposite corners", put in the
/// order lower-left, upper-right. `None` where the entry is not four numbers, or where all
/// four are zero, which Table 110 says states nothing about glyph sizes.
fn font_bbox(document: &Document, dict: &Dictionary) -> Option<[f32; 4]> {
    let entry = document.get_key(dict, "FontBBox");
    let values: Vec<f32> = entry
        .as_array()?
        .iter()
        .map(|item| document.resolve(item))
        // Each value's meaning is its place, so nothing is read past one that is no number.
        .map_while(|item| item.as_number())
        .map(narrow)
        .collect();
    // not a repair: nothing is drawn from the box. It bounds the text layer's quadrilaterals only,
    // and where it is not four numbers that extent is the em box, this reader's documented choice
    // for a font that states none (ADR 8758).
    let [x0, y0, x1, y1] = <[f32; 4]>::try_from(values).ok()?;
    if [x0, y0, x1, y1].iter().all(|value| *value == 0.0) {
        return None;
    }
    Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

/// Reads `/FontMatrix`, which Table 110 requires and this does not invent.
///
/// Table 110 states the entry's shape: "An array of six numbers specifying the font matrix".
/// The six coefficients are positional, so an array whose first six elements are not all numbers
/// states no matrix and is refused as an absent one is — dropping the odd element would move every
/// coefficient after it one place and read a glyph space the file never wrote. An array of six
/// numbers followed by more has stated the matrix whole, and is read from its first six with
/// `model/type3-font-matrix-long` recorded.
fn matrix(document: &Document, dict: &Dictionary) -> Option<Transform> {
    let entry = document.get_key(dict, "FontMatrix");
    let items = entry.as_array()?;
    let mut values = [0.0_f32; 6];
    if items.len() < values.len() {
        return None;
    }
    for (value, item) in values.iter_mut().zip(items.iter()) {
        *value = finite(document.resolve(item).as_number()?)?;
    }
    if items.len() > values.len() {
        noted(
            document,
            &crate::repair::TYPE3_FONT_MATRIX_LONG,
            entry_site(dict, "FontMatrix"),
        );
    }
    let [scale_x, skew_y, skew_x, scale_y, shift_x, shift_y] = values;
    Some(Transform::new(
        scale_x, skew_y, skew_x, scale_y, shift_x, shift_y,
    ))
}

/// Builds the code-to-glyph-name table from the font's `/Encoding` entry.
///
/// §9.6.5.3 makes the entry the whole mapping, and Table 110 says its `/Differences` array
/// "shall specify the complete character encoding for this font". `/BaseEncoding` is read
/// underneath it because Table 112 defines that entry for any encoding dictionary and a
/// handful of producers use it here — but there is no *default* base: §9.6.5.1 excepts Type
/// 3 fonts from having a built-in encoding at all, so a code neither `/BaseEncoding` nor
/// `/Differences` names reaches nothing.
///
/// # The entry may be a name, and reading only the dictionary lost whole pages
///
/// Table 110's `/Encoding` cell is a requirement on the **file** — "\[a]n encoding dictionary
/// whose Differences array shall specify the complete character encoding for this font" — and
/// this function used to treat it as the shape of the *lookup* too, returning an empty table
/// for anything that is not a dictionary. §9.6.4's step a) says otherwise, and it is the step
/// a processor runs:
///
/// > a) Look up the character code in the font's Encoding entry, as described in 9.6.5,
/// > "Character encoding" to obtain a glyph name.
///
/// §9.6.5 is where the entry's permitted values are, in its General subclause, which governs
/// every simple font including this one:
///
/// > The value of the Encoding entry shall be either a named encoding (the name of one of the
/// > predefined encodings MacRomanEncoding , MacExpertEncoding , or WinAnsiEncoding ) or an
/// > encoding dictionary.
///
/// So a Type 3 font whose `/Encoding` is `/WinAnsiEncoding` still has its mapping "entirely
/// defined by its Encoding entry" (§9.6.5.3) — Annex D's table defines it — and step b) then
/// looks each name up in `/CharProcs` like any other. The standard encoding is not among
/// them, and ISO 32000-2 §D.1's Table D.1 says of its name:
///
/// > PDF processors shall not have a predefined encoding named StandardEncoding.
///
/// so a Type 3 font naming it, as its `/Encoding` or its `/BaseEncoding`, has named no table,
/// read and noted as every simple font's is (`pdf_font`'s `PERMITTED_ENCODING_NAMES`, ADR 3753).
fn encoding(document: &Document, dict: &Dictionary) -> BTreeMap<u8, Name> {
    let mut table = BTreeMap::new();
    let entry = document.get_key(dict, "Encoding");

    if let Some(name) = entry.as_name() {
        if let Some(base) = predefined(document, dict, name) {
            fill_from(&mut table, base);
        }
        return table;
    }

    let Some(encoding) = entry.as_dict() else {
        return table;
    };

    if let Some(name) = document.get_key(encoding, "BaseEncoding").as_name()
        && let Some(base) = predefined(document, dict, name)
    {
        fill_from(&mut table, base);
    }

    // §9.6.5.1: "Each code shall be the first index in a sequence of character codes to be
    // changed. The first character name after the code becomes the name corresponding to
    // that code. Subsequent names replace consecutive code indices until the next code
    // appears in the array or the array ends."
    let differences = document.get_key(encoding, "Differences");
    let Some(items) = differences.as_array() else {
        // Table 112 makes `/Differences` optional; one of another type is read as absent.
        if !matches!(differences, Object::Null) {
            noted(
                document,
                &pdf_font::repair::DIFFERENCES_MALFORMED,
                entry_site(dict, "Encoding"),
            );
        }
        return table;
    };
    // A code outside one byte, a name before any code and an element of neither type are each
    // read past and logged as `DIFFERENCES_MALFORMED`, as `pdf_font` reads every other simple
    // font's array.
    let mut code: Option<u8> = None;
    let mut malformed = false;
    for item in items {
        match document.read_as_integer(document.resolve(item), entry_site(dict, "Encoding")) {
            Object::Integer(value) => {
                code = u8::try_from(value).ok();
                malformed |= code.is_none();
            }
            Object::Name(glyph) => {
                let Some(at) = code else {
                    malformed = true;
                    continue;
                };
                table.insert(at, glyph.clone());
                code = at.checked_add(1);
            }
            _ => malformed = true,
        }
    }
    if malformed {
        noted(
            document,
            &pdf_font::repair::DIFFERENCES_MALFORMED,
            entry_site(dict, "Encoding"),
        );
    }
    table
}

/// Table 110's `/FirstChar` and `/Widths`, the array cut at `/LastChar`.
///
/// ISO 32000-2 §9.6.4's Table 110 makes all three required, and `/Widths`
///
/// > An array of ( LastChar - FirstChar + 1) numbers, each element being the glyph width for
/// > the character code that equals FirstChar plus the array index.
///
/// Where the font states less, the reading is `pdf_font`'s for every other simple font, and
/// it is logged as `font/widths-malformed` once: a `/FirstChar` that is no integer reads 0, an
/// absent `/LastChar` lets the array end the range, an element that is no number and a code the
/// array falls short of are given Table 110's width outside the range, 0.
fn widths(document: &Document, dict: &Dictionary) -> (i64, Vec<f32>) {
    let stated_first = document.integer_key(dict, "FirstChar");
    let stated_last = document.integer_key(dict, "LastChar");
    let array = document.get_key(dict, "Widths");
    let mut malformed = stated_first.is_none() || stated_last.is_none();
    // not a repair: a `/FirstChar` that is no integer is logged just above, and read from code 0
    // as `pdf_font::metrics` reads a simple font's.
    let first_char = stated_first.unwrap_or(0);
    // Table 110 bounds `/Widths` on both sides — "[f]or character codes outside the range
    // FirstChar to LastChar, the width shall be 0" — so an array longer than the range states
    // nothing for the codes past `/LastChar`, and it is cut there once rather than asked again
    // at every code. A `/LastChar` before `/FirstChar` states an empty range.
    let range = stated_last.map(|last_char| {
        // not a repair: a range that ends before it starts holds no code, and the subtraction's
        // only failure is that.
        usize::try_from(last_char.saturating_sub(first_char).saturating_add(1)).unwrap_or(0)
    });
    let widths: Vec<f32> = if let Some(items) = array.as_array() {
        items
            .iter()
            // not a repair: an absent `/LastChar` is logged above, and the array then ends the
            // range, as `pdf_font::metrics` reads a simple font that never stated the endpoint.
            .take(range.unwrap_or(usize::MAX))
            .map(|item| {
                let width = document.resolve(item).as_number();
                malformed |= width.is_none();
                width.map_or(0.0, narrow)
            })
            .collect()
    } else {
        malformed = true;
        Vec::new()
    };
    if range.is_some_and(|range| widths.len() < range) {
        malformed = true;
    }
    if malformed {
        noted(
            document,
            &pdf_font::repair::WIDTHS_MALFORMED,
            entry_site(dict, "Widths"),
        );
    }
    (first_char, widths)
}

/// Records a repair of `class` at `at` on the document read from (ADR 3477).
///
/// Cold: a font that states what Table 110 requires never reaches it.
#[cold]
fn noted(document: &Document, class: &'static pdf_syntax::RepairClass, at: pdf_syntax::Site) {
    document.record_repair(class, at);
}

/// Where a repair of the entry `key` of a Type 3 font dictionary is placed: the entry itself
/// where the file writes it as an indirect object, else the whole file — the reader is handed
/// the dictionary and not its object, as `pdf_font`'s readers are.
fn entry_site(dict: &Dictionary, key: &str) -> pdf_syntax::Site {
    dict.get(key)
        .and_then(Object::as_reference)
        .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object)
}

/// The table a named encoding stands for, where Table 109's list holds the name. A name outside
/// it names no table and is noted as every simple font's is (`pdf_font`'s `base_encoding`): the
/// standard encoding's as the one Table D.1 says no processor has (ADR 3753), any other as a
/// name §9.6.5.1 does not predefine.
fn predefined(
    document: &Document,
    dict: &Dictionary,
    name: &Name,
) -> Option<pdf_font::encoding::BaseEncoding> {
    if !pdf_font::PERMITTED_ENCODING_NAMES.contains(&name.as_bytes()) {
        let class = if name.as_bytes() == b"StandardEncoding" {
            &pdf_font::repair::ENCODING_NAME_STANDARD
        } else {
            &pdf_font::repair::ENCODING_NAME_UNKNOWN
        };
        noted(document, class, entry_site(dict, "Encoding"));
        return None;
    }
    pdf_font::encoding::BaseEncoding::by_name(name.as_bytes())
}

/// Writes every code a predefined encoding names into the table.
///
/// A code the encoding leaves unencoded is left out rather than written as `.notdef`:
/// §9.6.5.3's NOTE says "Type 3 fonts do not support the concept of a default glyph name",
/// so an unencoded code has to reach nothing rather than reach a name.
fn fill_from(table: &mut BTreeMap<u8, Name>, base: pdf_font::encoding::BaseEncoding) {
    for code in 0..=u8::MAX {
        let name = base.glyph_name(code);
        if !name.is_empty() {
            table.insert(code, Name::new(name.as_bytes()));
        }
    }
}

/// Narrows a PDF number to the precision the display list is in.
fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font matrix or width outside f32's range is not usable as one"
    )]
    {
        value as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `/Widths` are in glyph space, so `/FontMatrix` decides what they mean.
    ///
    /// The case this pins is the one that draws a glyph a thousand times too wide: a font
    /// stating `/FontMatrix [1 0 0 1 0 0]` and `/Widths [1]` advances by one em, and the
    /// same width under the conventional `[0.001 …]` matrix advances by a thousandth.
    #[test]
    fn a_width_is_read_through_the_font_matrix() {
        let unit = Type3Font {
            font_matrix: Transform::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
            font_bbox: None,
            encoding: BTreeMap::new(),
            char_procs: Dictionary::default(),
            char_procs_damage: None,
            widths: vec![1.0],
            first_char: 97,
            resources: None,
            to_unicode: pdf_font::tounicode::ToUnicode::parse(&[]),
            metrics_only: false,
        };
        let thousandths = Type3Font {
            font_matrix: Transform::new(0.001, 0.0, 0.0, 0.001, 0.0, 0.0),
            ..unit.clone()
        };

        assert!((unit.advance(97) - 1.0).abs() < f32::EPSILON);
        assert!((thousandths.advance(97) - 0.001).abs() < f32::EPSILON);
        // Table 110: outside `/FirstChar`..`/LastChar` the width is zero, not the
        // descriptor's `/MissingWidth`.
        assert!((unit.advance(98) - 0.0).abs() < f32::EPSILON);
        assert!((unit.advance(96) - 0.0).abs() < f32::EPSILON);
    }

    /// A code beyond one byte names no glyph (§9.6.4), so it takes no name's text: 256 is not
    /// code 0, whose name here is `/A`.
    #[test]
    fn a_code_beyond_one_byte_takes_no_name() {
        let font = Type3Font {
            font_matrix: Transform::new(0.001, 0.0, 0.0, 0.001, 0.0, 0.0),
            font_bbox: None,
            encoding: BTreeMap::from([(0, Name::new(&b"A"[..]))]),
            char_procs: Dictionary::default(),
            char_procs_damage: None,
            widths: Vec::new(),
            first_char: 0,
            resources: None,
            to_unicode: pdf_font::tounicode::ToUnicode::parse(&[]),
            metrics_only: false,
        };
        let mut zero = String::new();
        assert!(font.text(0, &mut zero));
        assert_eq!(zero, "A");
        let mut beyond = String::new();
        assert!(!font.text(256, &mut beyond));
        assert_eq!(beyond, "");
    }

    /// What the file states is the map's value and then the name's, a placeholder being neither
    /// (ISO 19005-2 section 6.2.11.7.2); a code that only `StandardEncoding` would read is stated by
    /// nothing, though a reader is given a guess at it.
    #[test]
    fn a_code_this_reader_guessed_at_is_not_the_files_statement() {
        let map = b"1 begincodespacerange <00> <FF> endcodespacerange 5 beginbfchar <61> <0416> \
                    <62> <0000> <63> <FFFD> <64> <FFFD> <65> <FEFF> endbfchar";
        let named = |code: u8, name: &'static [u8]| (code, Name::new(name));
        let font = Type3Font {
            font_matrix: Transform::new(0.001, 0.0, 0.0, 0.001, 0.0, 0.0),
            font_bbox: None,
            encoding: BTreeMap::from([
                named(0x61, b"A"),
                named(0x62, b"B"),
                named(0x63, b"C"),
                named(0x64, b"g17"),
                named(0x65, b"g18"),
                named(0x66, b"F"),
                named(0x67, b"g19"),
                named(0x68, b"uni0000"),
            ]),
            char_procs: Dictionary::default(),
            char_procs_damage: None,
            widths: Vec::new(),
            first_char: 0,
            resources: None,
            to_unicode: pdf_font::tounicode::ToUnicode::parse(map),
            metrics_only: false,
        };
        let stated = |font: &Type3Font, code: u32| {
            let mut out = String::new();
            font.stated_text(code, &mut out).then_some(out)
        };
        for (code, expected) in [
            (0x61, Some("\u{416}")),
            (0x62, Some("B")),
            (0x63, Some("C")),
            (0x64, Some("\u{FFFD}")),
            (0x65, None),
            (0x66, Some("F")),
            (0x67, None),
            (0x68, None),
            (0x69, None),
            (0x161, None),
        ] {
            assert_eq!(stated(&font, code).as_deref(), expected, "{code:#x}");
        }
        let mut guessed = String::new();
        assert!(font.text(0x67, &mut guessed), "a reader is given a guess");
        assert_eq!(guessed, "g");

        let refused = Type3Font {
            metrics_only: true,
            ..font
        };
        assert_eq!(stated(&refused, 0x61).as_deref(), Some("\u{416}"));
        assert_eq!(
            stated(&refused, 0x66),
            None,
            "no procedure was selected by name"
        );
    }

    /// A document whose catalog's `/F` is a Type 3 font dictionary holding `entries` beside a
    /// `/CharProcs` that names `/a`, an `/Encoding` that maps code 97 to it, and `/Widths`.
    fn type3_font(entries: &str) -> (Document, Dictionary) {
        let body = format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /F 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /Encoding << /Differences [97 /a] >> /FirstChar 97 /LastChar 97 /Widths [500] \
             {entries} >>\nendobj\ntrailer\n<< /Root 1 0 R /Size 3 >>\n%%EOF\n"
        );
        let document = Document::open(body.into_bytes()).expect("the fixture opens");
        let catalog = document.catalog().expect("the catalog reads");
        let font = document
            .get_key(&catalog, "F")
            .as_dict()
            .cloned()
            .expect("the font is a dictionary");
        (document, font)
    }

    /// Whether a repair of the class named `class` was recorded reading `document`.
    fn recorded(document: &Document, class: &str) -> bool {
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == class)
    }

    /// Table 110's `/FontMatrix` is "\[a]n array of six numbers": six numbers and a seventh
    /// read from the first six, said; a non-number among the first six refuses the font rather
    /// than move the coefficients after it one place.
    #[test]
    fn a_font_matrix_not_of_six_numbers_is_said_or_refused() {
        let (document, dict) =
            type3_font("/FontMatrix [0.001 0 0 0.001 0 0 7] /CharProcs << /a 3 0 R >>");
        let font = Type3Font::read(&document, &dict, "F1").expect("six numbers read");
        assert_eq!(
            font.font_matrix(),
            Transform::new(0.001, 0.0, 0.0, 0.001, 0.0, 0.0)
        );
        assert!(recorded(&document, "model/type3-font-matrix-long"));

        let (document, dict) =
            type3_font("/FontMatrix [0.001 /x 0 0 0.001 0 0] /CharProcs << /a 3 0 R >>");
        assert!(matches!(
            Type3Font::read(&document, &dict, "F1"),
            Err(Type3Error::NoFontMatrix { .. })
        ));

        let (document, dict) =
            type3_font("/FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 3 0 R >>");
        assert!(Type3Font::read(&document, &dict, "F1").is_ok());
        assert!(!recorded(&document, "model/type3-font-matrix-long"));
    }

    /// A `/Resources` that is no dictionary and a `/CharProcs` value that is no content stream
    /// are drawn as their absence is, and each is said; an absent `/Resources` and a null value
    /// are §9.6.4's defined outcomes and say nothing.
    #[test]
    fn a_wrong_typed_resources_or_glyph_is_said() {
        let (document, dict) = type3_font(
            "/FontMatrix [0.001 0 0 0.001 0 0] /Resources [1 2] /CharProcs << /a 5 /b null >>",
        );
        let font = Type3Font::read(&document, &dict, "F1").expect("the font reads");
        assert!(font.resources.is_none());
        assert!(recorded(
            &document,
            "model/type3-resources-not-a-dictionary"
        ));
        assert!(font.glyph(&document, 97).is_none());
        assert!(recorded(&document, "model/type3-glyph-not-a-stream"));

        let (document, dict) = type3_font(
            "/FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a null >> /Resources null",
        );
        let font = Type3Font::read(&document, &dict, "F1").expect("the font reads");
        assert!(font.glyph(&document, 97).is_none());
        assert!(!recorded(
            &document,
            "model/type3-resources-not-a-dictionary"
        ));
        assert!(!recorded(&document, "model/type3-glyph-not-a-stream"));
    }
}
