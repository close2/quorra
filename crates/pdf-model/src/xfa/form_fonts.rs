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
use std::sync::Arc;

use pdf_font::LoadedFont;
use pdf_syntax::{Dictionary, Document, Object};
use xfa_form::layout::{LineMetrics, Neighbours, TextMetrics};
use xfa_form::template::Font;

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
}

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

    /// The characters a face had no code for, each once.
    #[must_use]
    pub fn unset(&self) -> Vec<Unset> {
        self.unset.borrow().clone()
    }

    /// The code `character` is set with in `face`, or `None`, recorded, where the face has none.
    ///
    /// A no-break space the face has no code of its own for is set with the face's space: the
    /// Unicode Standard (chapter 6.2, its space characters) gives U+00A0 the width of U+0020 and
    /// differs only in forbidding a line break beside it, which the layout has already honoured
    /// (UAX #14's class `GL`). ISO 32000-2 Annex D says the same of a font's codes from the other
    /// side: `WinAnsiEncoding`'s code 240 (octal) is `space`, and Windows Code Page 1252
    /// "associates this character code with the non-breaking space (U+00A0) character" (Table
    /// D.2, note 6). ADR 8350.
    pub(crate) fn code(&self, font: &Font, face: &Face, character: char) -> Option<pdf_font::Code> {
        let code = face.font.code_for(character).or_else(|| {
            (character == NO_BREAK_SPACE)
                .then(|| face.font.code_for(' '))
                .flatten()
        });
        if code.is_none() {
            self.record(font, character);
        }
        code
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
    ) -> Vec<(pdf_font::Code, char)> {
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
                if let Some(code) = self.code(font, face, mirrored(character)) {
                    glyphs.push((code, character));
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
                // A joined form or a ligature: the face's own code for it where it has one.
                if let Some(code) = face.font.code_for(drawn) {
                    glyphs.push((code, stored));
                    continue;
                }
                self.record(font, drawn);
                let second = shaped
                    .joined_with
                    .and_then(|index| letters.get(index.checked_sub(offset)?).copied());
                for letter in std::iter::once(stored).chain(second) {
                    if let Some(code) = self.code(font, face, letter) {
                        glyphs.push((code, letter));
                    }
                }
                continue;
            }
            if let Some(code) = self.code(font, face, drawn) {
                glyphs.push((code, stored));
            }
        }
        glyphs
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
    /// No kerning: page 743's `kerningMode` defaults to `none`, and the template reading does not
    /// yet read the attribute.
    fn advance(&self, font: &Font, text: &str) -> f64 {
        self.advance_between(font, text, &Neighbours::default())
    }

    /// As [`Self::advance`], the run's letters at its ends joined across to `neighbours` as they
    /// are drawn (ADR 8351).
    fn advance_between(&self, font: &Font, text: &str, neighbours: &Neighbours) -> f64 {
        let Ok(face) = self.face(font) else {
            return 0.0;
        };
        let ems: f64 = self
            .glyphs(font, &face, text, false, neighbours)
            .into_iter()
            .map(|(code, _)| f64::from(face.font.advance(code)))
            .sum();
        ems * font.size
    }

    /// Table 120's `/Ascent` and `/Descent` at the font's size, as `pdf_font` reads them for a
    /// selection's line ([`LoadedFont::extent`]): the em box above the baseline where the font
    /// states neither, §9.2.2's nominal line.
    fn line(&self, font: &Font) -> LineMetrics {
        let Ok(face) = self.face(font) else {
            return LineMetrics::default();
        };
        let (ascent, descent) = face.font.extent();
        LineMetrics {
            ascent: f64::from(ascent) * font.size,
            descent: -f64::from(descent) * font.size,
        }
    }
}

#[cfg(test)]
mod tests;
