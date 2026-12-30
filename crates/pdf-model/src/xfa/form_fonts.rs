//! The host's text measurement for XFA's layout (A1607, ADR 4293): the typeface a template names,
//! found among the fonts the PDF carries for it, and measured with the face the page draws.
//!
//! XFA 3.3 page 21 says where a shell PDF's fonts are: the "fonts and images needed for the
//! rendering" are placed in the interactive form's resource dictionary, `/AcroForm /DR`. It does not
//! say which entry stands for which typeface, and ISO 32000-2 states the link from the other side:
//! Table 120's `/FontFamily` is "the preferred font family name" and `/FontWeight` the weight, of
//! which "400 shall indicate a normal weight; 700 shall indicate bold". So a template's
//! `typeface`, `weight` and `posture` (XFA 3.3 page 741) are matched against each `/DR` font's
//! descriptor, and against its `/BaseFont` where the descriptor states no family — the reading of
//! `Supplied::read`, each step a choice written down there.
//!
//! **A typeface `/DR` does not supply is said by name.** Page 58
//! permits what is done in its place — "When the XFA processor is unable to supply the requested
//! font it substitutes whatever font is available that it considers the best match" — and the
//! face that stands in is the one this program draws an unembedded font of that name from
//! ([`pdf_font::LoadedFont::standard`]), so the layout measures with the face the page shows. The
//! substitution is never silent: the generated page names each typeface its text was set in that
//! `/DR` did not supply (`generated::Generated::unsupplied`, trap 5).
//!
//! The static half resolves a widget's `/DA` font in the same `/DR` by its resource *name*
//! (`crate::variable_text`, §12.7.4.3); a template names a *typeface*, so the lookup here is by
//! what the font says of itself, and the load is the same one: [`pdf_font::LoadedFont::load`],
//! and its substitute where the program will not read (ADR 3097).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use pdf_font::LoadedFont;
use pdf_font::pairs::{Adjusted, Adjustment, Language, NoPairs, Pairs};
use pdf_syntax::{Dictionary, Document, Object};
use xfa_form::layout::{LineMetrics, Neighbours, TextMetrics};
use xfa_form::template::{Font, LetterSpacing};

/// Table 120's weight nearer bold than normal: 600 and above, of the nine values the table allows.
const BOLD_WEIGHT: f64 = 600.0;

/// Table 123's `Italic` flag, bit 7: "Glyphs have dominant vertical strokes that are slanted."
const ITALIC_FLAG: i64 = 1 << 6;

/// One font `/AcroForm /DR` carries, and what it says of itself.
#[derive(Debug, Clone)]
struct Supplied {
    /// Its key in `/DR`'s `/Font`, which a report names it by.
    resource: String,
    /// The font dictionary.
    dict: Dictionary,
    /// Its family, spaces removed and in lower case, so that `Myriad Pro` and `MyriadPro` meet.
    family: String,
    /// Whether it is bold.
    bold: bool,
    /// Whether it is italic.
    italic: bool,
}

impl Supplied {
    /// What the font dictionary `dict` says of its family, weight and posture.
    ///
    /// The descriptor first, because Table 120 is where ISO 32000-2 states each: `/FontFamily`,
    /// bold where `/FontWeight` is 600 or more (nearer Table 120's 700 than its 400), italic
    /// where Table 123's `Italic` flag is set or `/ItalicAngle` is negative ("as almost all
    /// italic fonts do"). A composite font's descriptor is its descendant's (§9.7.4).
    ///
    /// **Where the descriptor states no family**, which the standard fourteen stated by name
    /// alone never carry, the `/BaseFont` is read as a PostScript name: a subset tag (§9.9.2's six
    /// letters and a plus) removed, the family the part before the first `-` or `,`, and the style
    /// the rest — bold where it says `Bold`, italic where it says `Italic` or `Oblique`. That is a
    /// convention of font naming rather than a clause, and it is used only where Table 120 is
    /// silent.
    fn read(document: &Document, resource: &str, dict: Dictionary) -> Self {
        // not a repair: a font with no readable `/BaseFont` names no family by it, and is matched
        //   by its descriptor alone.
        let base = document
            .get_key(&dict, "BaseFont")
            .as_name()
            .and_then(|name| name.as_str().map(str::to_owned))
            .unwrap_or_default();
        let base = match base.split_once('+') {
            Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase()) => {
                rest.to_owned()
            }
            _ => base,
        };
        let (base_family, style) = base
            .split_once(['-', ','])
            .map_or((base.as_str(), ""), |(family, style)| (family, style));
        let style = style.to_ascii_lowercase();
        let descriptor = descriptor(document, &dict);
        let entry = |key: &str| descriptor.as_ref().map(|d| document.get_key(d, key));
        // not a repair: Table 120 makes `/FontFamily` optional, and the `/BaseFont`'s family is the
        //   reading this function's comment chooses where it is absent.
        let family = entry("FontFamily")
            .and_then(|family| family.as_string().map(pdf_syntax::text_string))
            .filter(|family| !family.trim().is_empty())
            .unwrap_or_else(|| base_family.to_owned());
        let bold = entry("FontWeight")
            .and_then(|weight| weight.as_number())
            .map_or_else(|| style.contains("bold"), |weight| weight >= BOLD_WEIGHT);
        let flagged = entry("Flags")
            .and_then(|flags| flags.as_integer())
            .is_some_and(|flags| flags & ITALIC_FLAG != 0);
        let sloped = entry("ItalicAngle")
            .and_then(|angle| angle.as_number())
            .is_some_and(|angle| angle < 0.0);
        let italic = if descriptor.is_some() {
            flagged || sloped
        } else {
            style.contains("italic") || style.contains("oblique")
        };
        Self {
            resource: resource.to_owned(),
            dict,
            family: folded(&family),
            bold,
            italic,
        }
    }
}

/// The font descriptor of `dict`: its own, or its first descendant's where it is composite.
fn descriptor(document: &Document, dict: &Dictionary) -> Option<Dictionary> {
    let own = document.get_key(dict, "FontDescriptor");
    if let Some(own) = own.as_dict() {
        return Some(own.clone());
    }
    let descendants = document.get_key(dict, "DescendantFonts");
    let descendant = descendants.as_array()?.first()?;
    let descendant = document.resolve(descendant);
    let descendant = descendant.as_dict()?;
    document
        .get_key(descendant, "FontDescriptor")
        .as_dict()
        .cloned()
}

/// A family name with its spaces removed, in lower case: page 741 gives a `typeface` no case
/// rule, and the book's own examples spell Helvetica both ways (pages 211 and 214).
fn folded(family: &str) -> String {
    family
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Where the face a typeface is set in came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FaceSource {
    /// The `/DR` font of this key, its own program.
    Supplied {
        /// Its key in `/DR`'s `/Font`.
        resource: String,
    },
    /// The `/DR` font of this key, drawn from the substitute its §9.5 information describes
    /// because its program would not read (ADR 3097).
    Unreadable {
        /// Its key in `/DR`'s `/Font`.
        resource: String,
        /// The program's refusal.
        refusal: String,
    },
    /// No `/DR` font is this typeface in this weight and posture, so the face this program draws
    /// an unembedded font of the name from stands in, as page 58 permits.
    NotSupplied {
        /// The name the stand-in was asked for.
        stand_in: String,
    },
    /// The `/DR` font of this key, whose program — typically a subset — has no glyph for some of
    /// the characters set in it; those characters are set in the stand-in of this name, as page
    /// 58 permits (ADR 8373).
    Supplemented {
        /// Its key in `/DR`'s `/Font`.
        resource: String,
        /// The name the stand-in was asked for.
        stand_in: String,
    },
    /// Some of the characters set in this typeface have a glyph in neither its own face nor its
    /// stand-in, and are set in the face this program carries for another of §9.6.2.2's
    /// fourteen, the first in `LENDERS`' order that draws them, as page 58 permits (ADR 8446).
    Lent {
        /// The name the typeface's own stand-in was asked for.
        stand_in: String,
        /// The name of the face that lent them.
        lender: String,
    },
    /// Some of the characters set in this typeface have a glyph in no face this program carries,
    /// and are set in a face installed on this machine that draws them and that this program may
    /// write into a file, as page 58 permits (ADR 8477).
    Installed {
        /// The name the typeface's own stand-in was asked for.
        stand_in: String,
        /// The PostScript name of the installed face that lent them.
        face: String,
    },
}

/// The faces this program carries for §9.6.2.2's fourteen, in the order they lend a character
/// neither a typeface's own face nor its stand-in draws (ADR 8446), a choice: page 58 leaves the
/// best match to the processor. Helvetica's comes first because it holds the widest repertoire
/// (Latin Extended-A, Greek and Cyrillic beside the standard Latin set), the two other Latin
/// families next, and the two symbolic faces, whose glyph names are their own sets, last. The
/// three Latin families are asked for in the typeface's weight and posture.
const LENDERS: [&str; 5] = ["Helvetica", "Times", "Courier", "Symbol", "ZapfDingbats"];

/// A stand-in's name and a character, and the face that name lends the character from: `None`
/// where it will not load or has no glyph by the character's name.
type Lender = ((String, char), Option<Arc<LoadedFont>>);

/// A stand-in's name and a character, and the installed face that lends it with that face's
/// PostScript name ([`FormFonts::installed`]): `None` where this machine offers none.
type Installed = ((String, char), Option<(String, Arc<LoadedFont>)>);

/// How many characters one form asks this machine's faces for (ADR 8477). Each answer is a face
/// read and loaded for that character alone, so the asking is bounded before it starts, as the
/// layout's other budgets are (principle 3); a character past it stays unset and is said so.
const INSTALLED_CHARACTERS: usize = 32;

/// One glyph as it is drawn: its code in the face that draws it, that face, and the stored
/// character it was reached from.
#[derive(Debug, Clone)]
pub(crate) struct Glyph {
    /// The code in [`Self::face`].
    pub(crate) code: pdf_font::Code,
    /// The stored character.
    pub(crate) character: char,
    /// The face that draws it: the run's own, or the stand-in a character it has no code for is
    /// lent by ([`FormFonts::code`]).
    pub(crate) face: Arc<LoadedFont>,
}

/// One glyph as it is set, in points: what it advances by, the room pair kerning puts after it,
/// and how far right of its place it is drawn ([`FormFonts::set`]).
#[derive(Debug, Clone)]
pub(crate) struct Set {
    /// The glyph.
    pub(crate) glyph: Glyph,
    /// Its width at the font's size, widened by the font's `horizontal_scale`, and the font's
    /// letter spacing after it ([`spacing`]).
    pub(crate) advance: f64,
    /// The pair adjustment between it and the glyph after it in logical order (OpenType's
    /// `XAdvance`): after it as it is displayed, or before it where it reads right to left.
    pub(crate) kern: f64,
    /// How far right of its pen position it is drawn, the glyphs after it unmoved (OpenType's
    /// `XPlacement`).
    pub(crate) shift: f64,
}

/// A face's pair kerning, read once, and the face it is read from.
type Kerning = (Arc<LoadedFont>, Rc<Result<Pairs, NoPairs>>);

/// The declines of a font's pair kerning where the face it is set in gives none to apply
/// ([`TextMetrics::unkerned`], ADR 8445), one for each reason `pdf_font` gives.
const UNKERNED_STAND_IN: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                                 kerning-mode, page 1203) in a face this program chose for a \
                                 font whose stated widths are not the published widths the \
                                 face's pairs were stated against";
const UNKERNED_UNREADABLE: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                                   kerning-mode, page 1203) in a face whose kerning tables could \
                                   not be read";
const UNKERNED_OVER_BUDGET: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                                    kerning-mode, page 1203) in a face whose kerning reaches more \
                                    subtables than are read";
const UNKERNED_UNREAD: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                               kerning-mode, page 1203) in a face whose kerning table holds \
                               minimum or cross-stream values, which this layout does not set";
const UNKERNED_VERTICAL: &str = "kerns its text by its font's pairs (kerningMode, page 742; \
                                 kerning-mode, page 1203), a pair of which moves a glyph up or \
                                 down, which this layout does not set";

/// The face a [`Font`] is measured and drawn with, and where it came from.
#[derive(Debug, Clone)]
pub struct Face {
    /// The face.
    pub font: Arc<LoadedFont>,
    /// Where it came from.
    pub source: FaceSource,
}

/// A typeface the document does not supply, with the face that stood in for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Unsupplied {
    /// The template's font.
    pub font: Font,
    /// Why no `/DR` font was taken, and what stood in.
    pub source: FaceSource,
}

/// A character a face has no code for, which is measured as nothing and drawn as nothing; or a
/// letter whose joined form no face reached by character can draw, which is measured and drawn in
/// its nominal form (`FormFonts::glyphs`, ADR 8318).
#[derive(Debug, Clone, PartialEq)]
pub struct Unset {
    /// The template's font.
    pub font: Font,
    /// The character: the presentation form a face had no code for, or a letter the Unicode
    /// Standard gives no presentation form in the position its neighbours put it in.
    pub character: char,
}

/// The fonts of one XFA form: `/AcroForm /DR`'s, read once, and each face loaded on first use.
///
/// Implements [`TextMetrics`], so it is what [`xfa_form::layout::lay_out`] is handed, and the
/// conversion draws with [`Self::face`], the same face the layout measured with. The layout asks
/// for a container's line even where it holds no text, so which faces were *drawn* is the
/// conversion's to say.
pub struct FormFonts<'d> {
    /// The document the fonts are loaded out of.
    document: &'d Document,
    /// `/DR`'s fonts, in key order.
    supplied: Vec<Supplied>,
    /// The faces loaded so far, by the template's font.
    faces: RefCell<Vec<(Font, Face)>>,
    /// The characters a face could not set, each once.
    unset: RefCell<Vec<Unset>>,
    /// The faces that lend a character its run's face has no code for, by stand-in name and
    /// character, each loaded once; `None` where that stand-in will not load or name the
    /// character.
    lenders: RefCell<Vec<Lender>>,
    /// The installed faces asked for a character no carried face draws, each asking once.
    installed: RefCell<Vec<Installed>>,
    /// The `/DR` fonts a stand-in lent characters to, each once.
    supplemented: RefCell<Vec<Unsupplied>>,
    /// Each face's pair kerning, read the first time a run set in it asks for it (ADR 1682).
    kerning: RefCell<Vec<Kerning>>,
}

impl std::fmt::Debug for FormFonts<'_> {
    /// Written out because the document it borrows is not `Debug`: the fonts are what tell one
    /// apart.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormFonts")
            .field("supplied", &self.supplied)
            .field("faces", &self.faces.borrow().len())
            .finish_non_exhaustive()
    }
}

impl<'d> FormFonts<'d> {
    /// The fonts `/AcroForm /DR`'s `/Font` dictionary holds in `document`; none where it holds
    /// none, and every typeface is then a stand-in, said by name.
    #[must_use]
    pub fn new(document: &'d Document) -> Self {
        let supplied = dr_fonts(document)
            .iter()
            .filter_map(|(name, value)| {
                let resource = name.as_str()?.to_owned();
                let value = document.resolve(value);
                let dict = value.as_dict()?.clone();
                Some(Supplied::read(document, &resource, dict))
            })
            .collect();
        Self {
            document,
            supplied,
            faces: RefCell::new(Vec::new()),
            unset: RefCell::new(Vec::new()),
            lenders: RefCell::new(Vec::new()),
            installed: RefCell::new(Vec::new()),
            supplemented: RefCell::new(Vec::new()),
            kerning: RefCell::new(Vec::new()),
        }
    }

    /// The face `font` is set in: the first `/DR` font, in key order, of its family, weight and
    /// posture, else the stand-in page 58 permits.
    ///
    /// # Errors
    ///
    /// The load's own refusal, where neither the program nor any substitute will read.
    pub fn face(&self, font: &Font) -> Result<Face, String> {
        if let Some((_, face)) = self
            .faces
            .borrow()
            .iter()
            .find(|(kept, _)| same_face(kept, font))
        {
            return Ok(face.clone());
        }
        let face = self.load(font)?;
        self.faces.borrow_mut().push((font.clone(), face.clone()));
        Ok(face)
    }

    /// The room, in points, `font`'s letter spacing adds after each grapheme cluster set in
    /// `face` ([`spacing`]): a length as it stands, and a share of a space as page 37's "width
    /// of a space (U+0020) in the current font" — the space's advance at the font's size and
    /// widened by its `horizontal_scale`, a choice: page 57 makes the scale a property of the
    /// font, so the current font's space is the scaled one (ADR 8405). A face with no code for a
    /// space spaces nothing, and the space is recorded among [`Self::unset`].
    pub(crate) fn letter_room(&self, font: &Font, face: &Face) -> f64 {
        match font.letter_spacing {
            LetterSpacing::Points(points) => points,
            LetterSpacing::OfSpace(share) => {
                let space: f64 = self
                    .glyphs(font, face, " ", false, &Neighbours::default())
                    .iter()
                    .map(|glyph| f64::from(glyph.face.advance(glyph.code)))
                    .sum();
                share * space * font.size * font.horizontal_scale
            }
        }
    }

    /// The characters a face had no code for, each once.
    #[must_use]
    pub fn unset(&self) -> Vec<Unset> {
        self.unset.borrow().clone()
    }

    /// The `/DR` fonts some of whose characters were set in a stand-in, each once
    /// ([`FaceSource::Supplemented`]), and the typefaces some of whose characters another
    /// typeface's face lent, each lender once ([`FaceSource::Lent`]).
    #[must_use]
    pub fn supplemented(&self) -> Vec<Unsupplied> {
        self.supplemented.borrow().clone()
    }

    /// The code `character` is set with, and the face that sets it; `None`, recorded among
    /// [`FormFonts::unset`], where no face reached has a code for it.
    ///
    /// A no-break space the face has no code of its own for is set with the face's space: the
    /// Unicode Standard (chapter 6.2, its space characters) gives U+00A0 the width of U+0020 and
    /// differs only in forbidding a line break beside it, which the layout has already honoured
    /// (UAX #14's class `GL`). ISO 32000-2 Annex D says the same of a font's codes from the other
    /// side: `WinAnsiEncoding`'s code 240 (octal) is `space`, and Windows Code Page 1252
    /// "associates this character code with the non-breaking space (U+00A0) character" (Table
    /// D.2, note 6). ADR 8350.
    ///
    /// **A character the face has no code for is lent by the typeface's stand-in** (ADR 8373).
    /// Page 58: "When the XFA processor is unable to supply the requested font it substitutes
    /// whatever font is available that it considers the best match." A `/DR` font that is a
    /// subset supplies the requested font for the characters its producer set and not for the
    /// others, and a stand-in is a simple font whose 256 codes its encoding has already given out;
    /// either way the font is not supplied for that character, so the character is set in the
    /// face that stands in for the typeface where `/DR` holds none, loaded with an encoding that
    /// gives the character a code ([`lending_face`]). Substituting character by character rather
    /// than the whole run is a choice: the characters the document's own face draws stay in it.
    ///
    /// **Where the stand-in has no glyph for it either**, the faces this program carries for the
    /// fourteen are asked in [`LENDERS`]' order, by the same page: a face that draws the
    /// character is a better match than none, and a glyph drawn as nothing — or as a `.notdef`
    /// box — is no match at all. The character is measured and drawn in the lender's metrics,
    /// so the line is as wide as it is drawn, and the lender is said
    /// ([`FaceSource::Lent`], ADR 8446). **Where no face carried draws it**, a face installed on
    /// this machine that does, and that this program may write, lends it the same way and is said
    /// ([`FaceSource::Installed`], ADR 8477). A character none of them draws stays recorded.
    pub(crate) fn code(&self, font: &Font, face: &Face, character: char) -> Option<Glyph> {
        let glyph = self.coded(font, face, character);
        if glyph.is_none() {
            self.record(font, character);
        }
        glyph
    }

    /// As [`Self::code`], with nothing recorded.
    fn coded(&self, font: &Font, face: &Face, character: char) -> Option<Glyph> {
        let own = face.font.code_for(character).or_else(|| {
            (character == NO_BREAK_SPACE)
                .then(|| face.font.code_for(' '))
                .flatten()
        });
        if let Some(code) = own {
            return Some(Glyph {
                code,
                character,
                face: Arc::clone(&face.font),
            });
        }
        let stand_in = stand_in_name(font);
        let further = LENDERS.iter().map(|family| match *family {
            "Symbol" | "ZapfDingbats" => (*family).to_owned(),
            family => stand_in_name(&Font {
                typeface: family.to_owned(),
                ..font.clone()
            }),
        });
        let carried = std::iter::once(stand_in.clone())
            .chain(further)
            .find_map(|name| {
                let lender = self.lender(&name, character)?;
                let code = lender.code_for(character)?;
                Some((name, lender, code))
            });
        let Some((name, lender, code)) = carried else {
            let (face, lender) = self.installed(&stand_in, character)?;
            let code = lender.code_for(character)?;
            self.said(
                font,
                FaceSource::Installed {
                    stand_in: stand_in.clone(),
                    face,
                },
            );
            return Some(Glyph {
                code,
                character,
                face: lender,
            });
        };
        let source = if name != stand_in {
            Some(FaceSource::Lent {
                stand_in,
                lender: name,
            })
        } else if let FaceSource::Supplied { resource } | FaceSource::Unreadable { resource, .. } =
            &face.source
        {
            Some(FaceSource::Supplemented {
                resource: resource.clone(),
                stand_in,
            })
        } else {
            None
        };
        if let Some(source) = source {
            self.said(font, source);
        }
        Some(Glyph {
            code,
            character,
            face: lender,
        })
    }

    /// `source` recorded once for `font` among [`FormFonts::supplemented`].
    fn said(&self, font: &Font, source: FaceSource) {
        let mut supplemented = self.supplemented.borrow_mut();
        if !supplemented
            .iter()
            .any(|kept| same_face(&kept.font, font) && kept.source == source)
        {
            supplemented.push(Unsupplied {
                font: font.clone(),
                source,
            });
        }
    }

    /// The face installed on this machine that lends `character` to the typeface whose stand-in
    /// is named `stand_in`, with its PostScript name, where no face this program carries draws it
    /// (ADR 8477): asked once, and at most [`INSTALLED_CHARACTERS`] characters a form.
    ///
    /// The face is the one a field's value is set in where its own font cannot draw it
    /// ([`crate::variable_text::machine_faces_for`]'s question): the best installed face covering
    /// the character in the family, weight and posture the stand-in's name implies, of those this
    /// program may write into a file (ADR 2548), held in the composite font
    /// [`crate::variable_text::machine_font`] builds around it. The catalogue is read only here,
    /// on the first character no carried face draws, which is the deferral the startup rule asks
    /// for; a confined process is answered through the broker's port, and a process with neither
    /// gets nothing, the character then staying unset by name.
    fn installed(&self, stand_in: &str, character: char) -> Option<(String, Arc<LoadedFont>)> {
        if let Some((_, kept)) = self
            .installed
            .borrow()
            .iter()
            .find(|((name, kept), _)| *kept == character && name == stand_in)
        {
            return kept.clone();
        }
        if self.installed.borrow().len() >= INSTALLED_CHARACTERS {
            return None;
        }
        let stood_in = crate::variable_text::substituted_font(&pdf_syntax::Name::new(
            stand_in.as_bytes().to_vec(),
        ));
        let mut asked = pdf_font::substitute::Request::derive(self.document, &stood_in, None);
        // The machine is asked because the carried faces cannot answer, so the question is no
        // longer a standard font's.
        asked.standard = false;
        let lent = pdf_font::substitute::installed_covering_embeddable(asked, &[character])
            .and_then(|program| {
                let glyphs = std::iter::once((character, character.to_string())).collect();
                let (dict, _) = crate::variable_text::machine_font(&program, &glyphs)?;
                // not a repair: the dictionary is this program's own, built around an installed
                //   face; one that will not load lends nothing, and the character is then
                //   recorded among `unset` by the caller.
                let font = LoadedFont::load(self.document, &dict, stand_in).ok()?;
                Some((pdf_font::embed::postscript_name(&program), Arc::new(font)))
            });
        self.installed
            .borrow_mut()
            .push(((stand_in.to_owned(), character), lent.clone()));
        lent
    }

    /// The face `stand_in` lends `character` from, loaded on first use and kept.
    fn lender(&self, stand_in: &str, character: char) -> Option<Arc<LoadedFont>> {
        if let Some((_, kept)) = self
            .lenders
            .borrow()
            .iter()
            .find(|((name, kept), _)| *kept == character && name == stand_in)
        {
            return kept.clone();
        }
        // not a repair: a stand-in that will not load lends nothing, and the character is then
        //   recorded among `unset` by the caller, so the page is not shown as complete.
        let lender = lending_face(stand_in, character).ok().map(Arc::new);
        self.lenders
            .borrow_mut()
            .push(((stand_in.to_owned(), character), lender.clone()));
        lender
    }

    /// `character` recorded once for `font`'s face among [`FormFonts::unset`].
    fn record(&self, font: &Font, character: char) {
        let mut unset = self.unset.borrow_mut();
        if !unset
            .iter()
            .any(|kept| kept.character == character && same_face(&kept.font, font))
        {
            unset.push(Unset {
                font: font.clone(),
                character,
            });
        }
    }

    /// The codes `text` is drawn with in `face`, in stored order, each with the stored character
    /// it was reached from; mirrored where the text is a run the layout marked `right_to_left`.
    ///
    /// Unicode text is stored in nominal forms, and a cursive script is not drawn by setting its
    /// letters one after another (XFA 3.3 page 1242 names Arabic among the complex scripts a text
    /// engine supports). The text is shaped first by `pdf_font::shaping::shape`, the Unicode
    /// Standard's cursive joining (its section 9.2, rules R1 to R7 and the lam-alef ligature) over
    /// `ArabicShaping.txt`, each joined form reached as the Arabic Presentation Forms code point
    /// `UnicodeData.txt` decomposes to it, as a field's value is (ADR 1414); a character at an odd
    /// level is then drawn by its mirror image, UAX #9's rule L4. A face's own `GSUB` is not read
    /// (ADR 8318). Where the face has no code for a joined form, or the Unicode Standard gives
    /// the letter none in its position, the letter is drawn in its nominal form and recorded
    /// among [`FormFonts::unset`], so the page is not shown as complete. For text with no cursive
    /// letter every one of these is the identity.
    ///
    /// `neighbours` is the run's line on either side of it, and the letters at the run's ends
    /// join across it: a word whose letters a style change puts in two runs is drawn as the word
    /// is, whether or not the two runs are set in one face, the forms being the characters' and
    /// each run drawing its own in its own face (ADR 8351). A lam-alef ligature is one glyph of
    /// one run, so a lam and an alef in two runs are drawn as the two joined letters, which is how
    /// a style without the ligature draws them.
    pub(crate) fn glyphs(
        &self,
        font: &Font,
        face: &Face,
        text: &str,
        right_to_left: bool,
        neighbours: &Neighbours,
    ) -> Vec<Glyph> {
        let mirrored = |character: char| {
            if right_to_left {
                // not a repair: a character `BidiMirroring.txt` names no mirror for is its own
                //   glyph in either direction (rule L4).
                pdf_font::shaping::mirrored(character).unwrap_or(character)
            } else {
                character
            }
        };
        let letters: Vec<char> = text.chars().collect();
        let mut glyphs = Vec::with_capacity(letters.len());
        // No ASCII character joins, so the text is its own shape.
        if text.is_ascii() {
            for character in letters {
                if let Some(glyph) = self.code(font, face, mirrored(character)) {
                    glyphs.push(Glyph { character, ..glyph });
                }
            }
            return glyphs;
        }
        let (before, after) = (
            joining_neighbour(neighbours.before.chars().rev()),
            joining_neighbour(neighbours.after.chars()),
        );
        let offset = usize::from(before.is_some());
        let context: Vec<char> = before
            .into_iter()
            .chain(letters.iter().copied())
            .chain(after)
            .collect();
        for shaped in pdf_font::shaping::shape(&context) {
            // The neighbours' own letters are their runs' to draw.
            let Some(source) = shaped.source.checked_sub(offset) else {
                continue;
            };
            let Some(&stored) = letters.get(source) else {
                continue;
            };
            let drawn = mirrored(shaped.character);
            if shaped.unformed {
                self.record(font, stored);
            } else if drawn != mirrored(stored) {
                // A joined form or a ligature: the face's own code for it where it has one. Never a
                // stand-in's: a word's joined letters drawn in two faces would not meet.
                if let Some(code) = face.font.code_for(drawn) {
                    glyphs.push(Glyph {
                        code,
                        character: stored,
                        face: Arc::clone(&face.font),
                    });
                    continue;
                }
                self.record(font, drawn);
                let second = shaped
                    .joined_with
                    .and_then(|index| letters.get(index.checked_sub(offset)?).copied());
                for letter in std::iter::once(stored).chain(second) {
                    if let Some(glyph) = self.code(font, face, letter) {
                        glyphs.push(glyph);
                    }
                }
                continue;
            }
            if let Some(glyph) = self.code(font, face, drawn) {
                glyphs.push(Glyph {
                    character: stored,
                    ..glyph
                });
            }
        }
        glyphs
    }

    /// `text` set in `font` as it is measured and drawn, glyph by glyph in logical order: its
    /// glyphs as [`Self::glyphs`] shapes them, each advancing by its width at the font's size,
    /// widened by its `horizontal_scale`, and followed by its letter spacing (pages 741–742, 1202
    /// and 1204; ADRs 8375 and 8405), and kerned by the face's pairs where the font's
    /// `kerningMode` is `pair` ([`Self::kerned`]). The measure sums it and the draw places it, so
    /// the two are one computation.
    pub(crate) fn set(
        &self,
        font: &Font,
        face: &Face,
        text: &str,
        right_to_left: bool,
        neighbours: &Neighbours,
    ) -> Vec<Set> {
        let room = self.letter_room(font, face);
        let glyphs = self.glyphs(font, face, text, right_to_left, neighbours);
        let kerned = self.kerned(font, face, &glyphs, right_to_left);
        let scale = font.size * font.horizontal_scale;
        glyphs
            .into_iter()
            .zip(kerned.glyphs)
            .map(|(glyph, adjustment)| Set {
                advance: f64::from(glyph.face.advance(glyph.code))
                    .mul_add(scale, spacing(room, glyph.character)),
                kern: f64::from(adjustment.advance) * scale,
                shift: f64::from(adjustment.placement) * scale,
                glyph,
            })
            .collect()
    }

    /// The pairs `face`'s program states, read the first time a run set in it asks; for a
    /// stand-in, which page 58 makes the font the text is set in, the pairs published with the
    /// standard face its request resembles, where every advance a pair stands beside is that
    /// face's published one, whether the document states it or not (`LoadedFont::stand_in_pairs`,
    /// ADRs 8550 and 8597).
    fn pairs(&self, face: &Arc<LoadedFont>) -> Rc<Result<Pairs, NoPairs>> {
        if let Some((_, pairs)) = self
            .kerning
            .borrow()
            .iter()
            .find(|(kept, _)| Arc::ptr_eq(kept, face))
        {
            return Rc::clone(pairs);
        }
        let pairs = Rc::new(face.pairs().or_else(|refusal| match refusal {
            NoPairs::NotTheDocuments => face.stand_in_pairs().ok_or(refusal),
            other => Err(other),
        }));
        self.kerning
            .borrow_mut()
            .push((Arc::clone(face), Rc::clone(&pairs)));
        pairs
    }

    /// Each of `glyphs`' adjustments, in ems, where `font` asks for pair kerning: page 742's
    /// `kerningMode` "pair" — "Pair kerning is applied" — and the version 2.8 change list's
    /// kerning by the two adjacent glyphs alone, by the pairs the face states, which `pdf_font`
    /// reads (`pdf_font::pairs`; ADRs 1682, 1696 and 1916) and which are the face's own: the
    /// document's program, or for §9.6.2.2's fourteen the pairs Adobe published for them.
    ///
    /// The glyphs are in logical order, as OpenType's pairs are stated, and read right to left
    /// where `right_to_left` (page 57's direction, UAX #9's odd level): a `kern` table's pair is
    /// a left-hand and a right-hand glyph, so the run's direction decides which pair two glyphs
    /// are, and the measure is handed it as the draw is (ADR 8445). A pair is two adjacent glyphs
    /// of the run's own face, so a glyph a stand-in lends (ADR 8373) pairs with nothing on either
    /// side. Each glyph's script selects the program's script table; the language system is the
    /// default one, a choice: the measure is handed a font and its text, not the container's
    /// locale (ADR 8445). A face that gives no pairs adjusts nothing, and
    /// [`TextMetrics::unkerned`] says why where the reason is not that its program states none.
    fn kerned(&self, font: &Font, face: &Face, glyphs: &[Glyph], right_to_left: bool) -> Adjusted {
        let mut out = Adjusted {
            glyphs: vec![Adjustment::default(); glyphs.len()],
            vertical: false,
        };
        if !font.pair_kerning {
            return out;
        }
        let pairs = self.pairs(&face.font);
        let Ok(pairs) = pairs.as_ref() else {
            return out;
        };
        let mut start: usize = 0;
        for run in glyphs.chunk_by(|one, other| Arc::ptr_eq(&one.face, &other.face)) {
            let from = start;
            start = start.saturating_add(run.len());
            if !run
                .first()
                .is_some_and(|first| Arc::ptr_eq(&first.face, &face.font))
            {
                continue;
            }
            let codes: Vec<pdf_font::Code> = run.iter().map(|glyph| glyph.code).collect();
            let characters: Vec<char> = run.iter().map(|glyph| glyph.character).collect();
            let adjusted = face.font.pair_adjustments(
                pairs,
                &codes,
                &pdf_font::pairs::scripts(&characters),
                Language::default(),
                &vec![right_to_left; run.len()],
            );
            out.vertical |= adjusted.vertical;
            for (slot, adjustment) in out.glyphs.iter_mut().skip(from).zip(adjusted.glyphs) {
                *slot = adjustment;
            }
        }
        out
    }

    fn load(&self, font: &Font) -> Result<Face, String> {
        let wanted = folded(&font.typeface);
        let found = self
            .supplied
            .iter()
            .find(|s| s.family == wanted && s.bold == font.bold && s.italic == font.italic);
        if let Some(supplied) = found {
            let label = supplied.resource.as_str();
            return match LoadedFont::load(self.document, &supplied.dict, label) {
                Ok(loaded) => Ok(Face {
                    font: Arc::new(loaded),
                    source: FaceSource::Supplied {
                        resource: supplied.resource.clone(),
                    },
                }),
                Err(refusal) => LoadedFont::substitute_for_unreadable(
                    self.document,
                    &supplied.dict,
                    label,
                    &refusal,
                )
                .map(|loaded| Face {
                    font: Arc::new(loaded),
                    source: FaceSource::Unreadable {
                        resource: supplied.resource.clone(),
                        refusal: refusal.to_string(),
                    },
                })
                .ok_or_else(|| refusal.to_string()),
            };
        }
        let stand_in = stand_in_name(font);
        stand_in_face(&stand_in)
            .map(|loaded| Face {
                font: Arc::new(loaded),
                source: FaceSource::NotSupplied { stand_in },
            })
            .map_err(|refusal| refusal.to_string())
    }
}

/// The character a run's letter at one end joins with, from `toward`, the run's neighbouring
/// text read away from it: its nearest character that is not transparent (rule R1 skips those),
/// standing in by its joining type alone — a dual-joining one as beh, a right-joining one as dal —
/// so that a lam and an alef in two runs form no ligature, which would be one glyph drawn for
/// two runs (ADR 8351). `None` where the line holds nothing that way.
fn joining_neighbour(mut toward: impl Iterator<Item = char>) -> Option<char> {
    use pdf_font::shaping::{JoiningType, joining_type};
    let character =
        toward.find(|character| joining_type(*character) != JoiningType::Transparent)?;
    Some(match joining_type(character) {
        JoiningType::Dual => '\u{628}',
        JoiningType::Right => '\u{62F}',
        _ => character,
    })
}

/// U+00A0 NO-BREAK SPACE.
const NO_BREAK_SPACE: char = '\u{a0}';

/// The twelve glyphs of Annex D's standard Latin character set that `WinAnsiEncoding` gives no
/// code (Table D.2): the stand-in's `/Differences` places them at codes 1 to 12, which no base
/// encoding of Annex D uses.
const LATIN_BEYOND_WIN_ANSI: [&str; 12] = [
    "Lslash",
    "lslash",
    "dotlessi",
    "fi",
    "fl",
    "fraction",
    "breve",
    "caron",
    "dotaccent",
    "hungarumlaut",
    "ogonek",
    "ring",
];

/// The face that stands in for a typeface `/DR` does not supply, loaded by `stand_in`'s name as
/// [`LoadedFont::standard`] loads it.
///
/// Where the name is one of §9.6.2.2's twelve Latin faces (Courier, Helvetica and Times in their
/// four styles), the font dictionary assembled for it also states an `/Encoding`: no document
/// states one, the stand-in being this program's own, and §9.6.5.2's default for a Type 1 font
/// that states none is its built-in encoding, `StandardEncoding` for these twelve, which gives
/// `é`, `ñ`, `ü` and every other accented letter of Annex D's standard Latin character set no
/// code — a text in French or Spanish could not be set in a face whose program draws every one
/// of them. The encoding stated is `WinAnsiEncoding` with `/Differences` placing the twelve
/// glyphs of that set it lacks at codes 1 to 12, so every character of the set has a code. A
/// choice, stated as one (ADR 8350): Table D.2 gives no encoding the whole set. `Symbol`,
/// `ZapfDingbats` and every other name keep their own encodings.
fn stand_in_face(stand_in: &str) -> Result<LoadedFont, pdf_font::FontError> {
    let latin = ["Courier", "Helvetica", "Times-"]
        .iter()
        .any(|family| stand_in.starts_with(family));
    if !latin {
        return LoadedFont::standard(stand_in);
    }
    let name = |value: &str| Object::Name(pdf_syntax::Name::new(value.as_bytes().to_vec()));
    let mut differences = vec![Object::Integer(1)];
    differences.extend(LATIN_BEYOND_WIN_ANSI.iter().map(|glyph| name(glyph)));
    let mut encoding = Dictionary::new();
    encoding.insert(
        pdf_syntax::Name::new(b"BaseEncoding".to_vec()),
        name("WinAnsiEncoding"),
    );
    encoding.insert(
        pdf_syntax::Name::new(b"Differences".to_vec()),
        Object::Array(differences.into()),
    );
    let mut dict = Dictionary::new();
    for (key, value) in [
        ("Type", "Font"),
        ("Subtype", "Type1"),
        ("BaseFont", stand_in),
    ] {
        dict.insert(pdf_syntax::Name::new(key.as_bytes().to_vec()), name(value));
    }
    dict.insert(
        pdf_syntax::Name::new(b"Encoding".to_vec()),
        Object::Dictionary(encoding),
    );
    LoadedFont::load(&Document::empty(), &dict, stand_in)
}

/// The face `stand_in` lends `character` from (ADR 8373): the font dictionary
/// [`LoadedFont::standard`] assembles for the name, its `/Encoding` stating only `/Differences`
/// placing the character's glyph name (the Adobe Glyph List's, [`pdf_font::encoding::glyph_name`])
/// at code 1, which no base encoding of Annex D uses. §9.6.5.1 makes a `/Differences` entry a
/// glyph name, so this is the route by which a simple font reaches a glyph its base encoding gives
/// no code; whether the face has that glyph is [`LoadedFont::code_for`]'s question.
fn lending_face(stand_in: &str, character: char) -> Result<LoadedFont, pdf_font::FontError> {
    let name = |value: &str| Object::Name(pdf_syntax::Name::new(value.as_bytes().to_vec()));
    let mut dict = Dictionary::new();
    for (key, value) in [
        ("Type", "Font"),
        ("Subtype", "Type1"),
        ("BaseFont", stand_in),
    ] {
        dict.insert(pdf_syntax::Name::new(key.as_bytes().to_vec()), name(value));
    }
    if let Some(glyph) = pdf_font::encoding::glyph_name(character) {
        let mut encoding = Dictionary::new();
        encoding.insert(
            pdf_syntax::Name::new(b"Differences".to_vec()),
            Object::Array(vec![Object::Integer(1), name(&glyph)].into()),
        );
        dict.insert(
            pdf_syntax::Name::new(b"Encoding".to_vec()),
            Object::Dictionary(encoding),
        );
    }
    LoadedFont::load(&Document::empty(), &dict, stand_in)
}

/// The room `room` — a font's letter spacing, from [`FormFonts::letter_room`] — adds after the
/// glyph of `character`: page 1204 adjusts "the normal spacing between successive grapheme
/// clusters", and a character the Unicode Standard makes transparent to joining
/// (`ArabicShaping.txt`'s type `T`: nonspacing and enclosing marks and format characters) extends
/// the cluster before it rather than beginning one, so it adds nothing. The room follows every
/// cluster, the run's last one too, a choice: neither page 742 nor page 1204 says whether a line's
/// last cluster has a successor across a run or a line end (ADR 8375).
pub(crate) fn spacing(room: f64, character: char) -> f64 {
    if pdf_font::shaping::joining_type(character) == pdf_font::shaping::JoiningType::Transparent {
        0.0
    } else {
        room
    }
}

/// Whether two template fonts are set in one face: the size and the colour do not choose it.
pub(crate) fn same_face(a: &Font, b: &Font) -> bool {
    a.typeface == b.typeface && a.bold == b.bold && a.italic == b.italic
}

/// `/AcroForm /DR /Font`, or an empty dictionary.
fn dr_fonts(document: &Document) -> Dictionary {
    // not a repair: a document with no readable catalog, form, `/DR` or `/Font` supplies no
    //   font, and every typeface is then a stand-in the generated page names.
    let Ok(catalog) = document.catalog() else {
        return Dictionary::new();
    };
    let form = document.get_key(&catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return Dictionary::new();
    };
    let resources = document.get_key(form, "DR");
    let Some(resources) = resources.as_dict() else {
        return Dictionary::new();
    };
    match document.get_key(resources, "Font") {
        Object::Dictionary(fonts) => fonts,
        _ => Dictionary::new(),
    }
}

/// The name a stand-in is asked for: one of §9.6.2.2's fourteen where the typeface is one of
/// their three families, else the typeface's PostScript-style name with its style after a comma,
/// the form §9.6.3 gives a TrueType font's style.
fn stand_in_name(font: &Font) -> String {
    let style = match (font.bold, font.italic) {
        (false, false) => "",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "BoldItalic",
    };
    let family = folded(&font.typeface);
    let standard = match (family.as_str(), font.bold, font.italic) {
        ("courier" | "helvetica", ..) => {
            let base = if family == "courier" {
                "Courier"
            } else {
                "Helvetica"
            };
            let style = style.replace("Italic", "Oblique");
            if style.is_empty() {
                Some(base.to_owned())
            } else {
                Some(format!("{base}-{style}"))
            }
        }
        ("times", false, false) => Some("Times-Roman".to_owned()),
        ("times", ..) => Some(format!("Times-{style}")),
        _ => None,
    };
    // not a repair: a typeface outside the three families is asked for by its own name, which is
    //   page 58's substitution and is named where the page reports it.
    standard.unwrap_or_else(|| {
        let name: String = font
            .typeface
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if style.is_empty() {
            name
        } else {
            format!("{name},{style}")
        }
    })
}

impl TextMetrics for FormFonts<'_> {
    /// The sum of each glyph's width (§9.2.4) at the font's size, the text shaped as it is drawn
    /// (`FormFonts::glyphs`). A character the face has no code for advances nothing and is
    /// recorded ([`FormFonts::unset`]); a face that will not load
    /// at all measures nothing, and the conversion says so where it draws.
    ///
    /// The font's `horizontal_scale` widens every glyph (pages 742 and 1202), its
    /// `letter_spacing` is added after each grapheme cluster (pages 742 and 1204), and its
    /// `kerningMode` kerns the glyphs by the face's pairs (page 742), as they are drawn
    /// (`FormFonts::set`).
    fn advance(&self, font: &Font, text: &str) -> f64 {
        self.advance_between(font, text, &Neighbours::default(), false)
    }

    /// As [`Self::advance`], the run's letters at its ends joined across to `neighbours` as they
    /// are drawn (ADR 8351), and its glyphs mirrored and paired in the run's direction (ADR 8445).
    fn advance_between(
        &self,
        font: &Font,
        text: &str,
        neighbours: &Neighbours,
        right_to_left: bool,
    ) -> f64 {
        let Ok(face) = self.face(font) else {
            return 0.0;
        };
        self.set(font, &face, text, right_to_left, neighbours)
            .iter()
            .map(|set| set.advance + set.kern)
            .sum()
    }

    /// Why the face `font` is set in gives `text` no pairs to kern by, where the reason is not
    /// that its program states none: a face whose program states no pairs is kerned by none, its
    /// own metrics carried out (ADR 1916), and a face that does not load at all is said where its
    /// runs are not drawn. A face this program chose for a typeface the document does not supply
    /// (page 58) is not kerned by its own pairs, which are another typeface's numbers (ADRs 1682
    /// and 1916), but by the pairs published with the standard face it resembles, where every
    /// advance they stand beside is that face's published one (ADRs 8550 and 8597), and is said
    /// where a width the document states departs from it; a vertical adjustment, which a line's
    /// horizontal pen cannot carry, is said rather than dropped (ADR 8445).
    fn unkerned(&self, font: &Font, text: &str) -> Option<&'static str> {
        if !font.pair_kerning {
            return None;
        }
        // not a repair: a face that will not load is said where its runs are not drawn
        //   (`generated::Undrawn`), and nothing of it is kerned.
        let face = self.face(font).ok()?;
        let pairs = self.pairs(&face.font);
        match pairs.as_ref() {
            Err(NoPairs::NoPairData) => None,
            Err(NoPairs::NotTheDocuments) => Some(UNKERNED_STAND_IN),
            Err(NoPairs::OverBudget) => Some(UNKERNED_OVER_BUDGET),
            Err(NoPairs::Unreadable | NoPairs::Table(_)) => Some(UNKERNED_UNREADABLE),
            Ok(pairs) if pairs.unread().is_some() => Some(UNKERNED_UNREAD),
            Ok(_) => {
                let glyphs = self.glyphs(font, &face, text, false, &Neighbours::default());
                self.kerned(font, &face, &glyphs, false)
                    .vertical
                    .then_some(UNKERNED_VERTICAL)
            }
        }
    }

    /// Table 120's `/Ascent` and `/Descent` at the font's size, where the font states
    /// a pair to believe ([`LoadedFont::stated_extent`]), and the em box above the baseline where it
    /// does not, §9.2.2's nominal line.
    ///
    /// The font's `vertical_scale` heightens the line with its glyphs, a choice: page 742 scales
    /// "all glyphs" and page 57 gives the size "before any horizontal or vertical scaling", and
    /// neither says whether the line the glyphs stand on grows with them; it does here, as it
    /// does for chapter 27's own vertical scale in an annotation's rich text
    /// (`pdf_model::rich_text`'s layout), so that a taller glyph does not reach into the line above
    /// (ADR 8405). The `baseline_shift` moves the glyphs off the baseline and not the line: page
    /// 741 shifts the font "up from the baseline", the baseline staying where the font puts it.
    fn line(&self, font: &Font) -> LineMetrics {
        let Ok(face) = self.face(font) else {
            return LineMetrics::default();
        };
        // not a repair: §9.2.2's nominal line where the file states no pair, as this function's words say.
        let (ascent, descent) = face.font.stated_extent().unwrap_or((1.0, 0.0));
        let size = font.size * font.vertical_scale;
        LineMetrics {
            ascent: f64::from(ascent) * size,
            descent: -f64::from(descent) * size,
        }
    }
}

#[cfg(test)]
mod tests;
