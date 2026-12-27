//! The standard 14 font programs, compiled into the binary.
//!
//! ISO 32000-2 §9.6.2.2 names fourteen fonts a document may use without carrying them, and
//! Table 109 is where that permission binds: `/FirstChar`, `/LastChar`, `/Widths` and
//! `/FontDescriptor` are "(Required; optional in PDF 1.0-1.7 for the standard 14 fonts)". A file
//! may therefore state a Type 1 font by name alone, and a processor with no metrics of its own
//! cannot lay one line of it out.
//!
//! **The clause used to say so in a `shall` and no longer does.** Errata Collection 3 (Issue #47
//! and #48, `/State` `Review` `Completed`) strikes §9.6.2.2's "These fonts, or their font
//! metrics and suitable substitution fonts, shall be available to the PDF processor." outright,
//! turns the paragraph above it into an informative NOTE, and softens that paragraph's own
//! "shall have" to "are required to have"; §9.6.2.1's "For compatibility reasons PDF processors
//! shall provide glyph widths and font descriptor data for those standard fonts" goes the same
//! way, replaced by a cross-reference. `doc/md/` carries none of that, because the sponsored
//! copy records EC3 as review markup and the conversion dropped it (ADR 0252, ADR 0253).
//!
//! So what this module answers to is now §6.3.2.2's requirement on a rendering processor — the
//! page contents "as defined in this document" — by way of a Table 109 permission that has not
//! moved. That is a *better* justification than the one it replaced, because it does not depend
//! on a sentence about what a processor happens to have.
//!
//! [`crate::standard_metrics`] is the "font metrics" half. This is the other half — the programs
//! themselves (ADR 0133) — so a "suitable substitution font" is not whatever happens to be
//! installed, which would make a rendered page a property of the machine.
//!
//! # Why these fourteen and nothing else
//!
//! They are the only faces a *document* names without supplying, so they are the only ones where
//! the file's intent is known and a substitute is not a guess. A document naming `/Garamond`
//! without embedding it is asking for something this program cannot have; a document naming
//! `/Helvetica` is asking for something the standard says a processor has.
//!
//! So [`crate::substitute::find`] consults this set *first* for a request whose `/BaseFont` is
//! one of the fourteen and *last* otherwise — see [`crate::substitute::Request::standard`]. The
//! machine's own fonts keep serving everything else, where their broader coverage is worth more
//! than reproducibility.
//!
//! **And "first" is not "only"**, which a 65 944-document survey shows (ADR 0270). Ten of these
//! fourteen are bare CFF programs whose charsets hold the standard Latin character set and nothing
//! else, so a document naming one of the fourteen and then stating an `/Encoding` whose
//! `/Differences` name Cyrillic or Greek asks for characters the compiled-in face has never had —
//! and would lose them in silence, because the Latin codes of the same font draw and the "this font
//! drew nothing" report would never fire. `pdf_font::substitute_face` is the answer and it keeps
//! this module's trade intact: the compiled-in face is replaced only by one of the same family
//! whose code table over the codes the document declares is a **strict superset**, so a page that
//! this set can draw is still drawn from the binary and identically on every machine. ADR 0270.
//!
//! # What is here, and what it costs
//!
//! Ten bare CFF programs from `PDFium`'s Foxit set (BSD-3-Clause) and four Liberation Sans faces
//! (SIL OFL 1.1), 804 KB in total, `include_bytes!`d as `static` data. That is zero parse time at
//! launch, which is the rule `CLAUDE.md` states for compiled-in data and the same rule
//! `pdf-spec`'s Arlington tables follow. `data/standard-fonts/PROVENANCE.md` records where each
//! byte came from and `/NOTICE` carries the attribution both licences require.

use crate::substitute::{Family, Format, Request};

/// One compiled-in face: its bytes and which reader parses them.
type Face = (&'static [u8], Format);

/// Liberation Sans, which is metric-compatible with Helvetica.
const SANS: [Face; 4] = [
    (
        include_bytes!("../../../data/standard-fonts/LiberationSans-Regular.ttf"),
        Format::Sfnt,
    ),
    (
        include_bytes!("../../../data/standard-fonts/LiberationSans-Bold.ttf"),
        Format::Sfnt,
    ),
    (
        include_bytes!("../../../data/standard-fonts/LiberationSans-Italic.ttf"),
        Format::Sfnt,
    ),
    (
        include_bytes!("../../../data/standard-fonts/LiberationSans-BoldItalic.ttf"),
        Format::Sfnt,
    ),
];

/// Foxit's Times-metric serif faces, which are CFF programs under a `.pfb` name.
const SERIF: [Face; 4] = [
    (
        include_bytes!("../../../data/standard-fonts/FoxitSerif.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitSerifBold.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitSerifItalic.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitSerifBoldItalic.pfb"),
        Format::BareCff,
    ),
];

/// Foxit's Courier-metric fixed-pitch faces.
const FIXED: [Face; 4] = [
    (
        include_bytes!("../../../data/standard-fonts/FoxitFixed.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitFixedBold.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitFixedItalic.pfb"),
        Format::BareCff,
    ),
    (
        include_bytes!("../../../data/standard-fonts/FoxitFixedBoldItalic.pfb"),
        Format::BareCff,
    ),
];

/// Symbol, whose character set is its own (§9.6.2.2, Annex D.5).
const SYMBOL: Face = (
    include_bytes!("../../../data/standard-fonts/FoxitSymbol.pfb"),
    Format::BareCff,
);

/// `ZapfDingbats`, likewise (Annex D.6).
const DINGBATS: Face = (
    include_bytes!("../../../data/standard-fonts/FoxitDingbats.pfb"),
    Format::BareCff,
);

/// The compiled-in face answering a request, which exists for every request.
///
/// Never `None`: every [`Family`] has a face here, which is what makes a page render the same on
/// a machine with no fonts installed at all as on one with a thousand.
#[must_use]
pub fn face(request: Request) -> Face {
    // Bold and italic index a four-element table in the order regular, bold, italic, bold-italic,
    // which is the order the four files are listed in above.
    let style = usize::from(request.bold) | (usize::from(request.italic) << 1);
    match request.family {
        Family::SansSerif => SANS[style & 3],
        Family::Serif => SERIF[style & 3],
        Family::Monospace => FIXED[style & 3],
        Family::Symbol => SYMBOL,
        Family::ZapfDingbats => DINGBATS,
    }
}

/// A face this program ships, chosen for a simple font the document did not embed.
///
/// **The archival counterpart of [`crate::substitute::find`], and the difference is the whole
/// reason it exists.** That function consults the machine's own fonts first for a `/BaseFont`
/// outside §9.6.2.2's fourteen, because for *rendering* a wider repertoire is worth more than
/// reproducibility. A converter embedding a face into a file cannot make that trade twice over:
/// the program it writes has to be the same on every machine, and — ISO 19005-2 section
/// 6.2.11.4.1 — it has to be one that may lawfully be embedded for unlimited universal
/// rendering, which a face installed on somebody's machine generally may not be. So this answers
/// from [`face`] and nowhere else.
#[derive(Debug, Clone, Copy)]
pub struct ShippedFace {
    /// The face's bytes, compiled into this binary.
    pub program: &'static [u8],
    /// Which reader parses them, which ISO 32000-2 §9.9's Table 124 turns into the `/FontFile`
    /// key a font descriptor may carry them under.
    pub format: Format,
    /// What the document asked for, derived from the font dictionary alone.
    pub request: Request,
    /// The glyph each of the 256 codes selects in this face, by §9.6.5's own route.
    glyphs: [Option<u16>; 256],
}

impl ShippedFace {
    /// The glyph a code selects in this face, where it selects one.
    ///
    /// `None` is a code the document's encoding names a glyph for that this face does not have,
    /// or names nothing at all — which is the answer a converter must refuse on rather than fill
    /// in, because §9.6.5.2 sends such a code to `.notdef` and both parts' `.notdef` clause
    /// forbids showing it.
    #[must_use]
    pub fn glyph(&self, code: u8) -> Option<u16> {
        self.glyphs.get(usize::from(code)).copied().flatten()
    }

    /// The face's own name, for a report that has to say which face was embedded.
    #[must_use]
    pub fn describe(&self) -> &'static str {
        describe(self.request)
    }
}

/// The face this program ships for a simple font the document did not embed, and its code table.
///
/// The request is derived from the font dictionary and its descriptor exactly as
/// [`crate::substitute::Request::derive`] derives it for rendering, so a converter embeds the
/// face a reader would have drawn from — which is what makes the embedded file look like the
/// file the reader was already showing.
///
/// # Errors
///
/// [`crate::FontError`] where the document's `/Encoding` cannot be read, where the face cannot be
/// parsed, or where the face draws none of the codes the document declares — the last being
/// [`crate::FontError::NoSubstitute`], which is a document asking for a repertoire this program
/// does not ship and is the case `doc/questions/A47` says to refuse rather than guess at.
pub fn shipped_face(
    document: &pdf_syntax::Document,
    dict: &pdf_syntax::Dictionary,
    name: &str,
) -> Result<ShippedFace, crate::FontError> {
    let descriptor = document.get_key(dict, "FontDescriptor").as_dict().cloned();
    let request = Request::derive(document, dict, descriptor.as_ref());
    let (program, format) = face(request);
    let names = crate::substituted::substitute_encoding_names(document, dict, request, name)?;
    let (glyphs, _) = crate::substituted::substitute_code_table(
        document,
        dict,
        request,
        names,
        program,
        crate::program::Program::from(format),
        name,
    )?;
    Ok(ShippedFace {
        program,
        format,
        request,
        glyphs,
    })
}

/// The face this program ships for a simple font, whether or not it draws anything the document
/// declares: [`shipped_face`], and where that is [`crate::FontError::NoSubstitute`] the same face with
/// no glyph for any code.
///
/// For a caller that holds another face the font was drawn from and asks of this one only what it
/// is: the family and style the request was answered by, and that it is not the other.
///
/// # Errors
///
/// [`shipped_face`]'s others.
pub fn stood_in_for(
    document: &pdf_syntax::Document,
    dict: &pdf_syntax::Dictionary,
    name: &str,
) -> Result<ShippedFace, crate::FontError> {
    match shipped_face(document, dict, name) {
        Err(crate::FontError::NoSubstitute { .. }) => {
            let descriptor = document.get_key(dict, "FontDescriptor").as_dict().cloned();
            let request = Request::derive(document, dict, descriptor.as_ref());
            let (program, format) = face(request);
            Ok(ShippedFace {
                program,
                format,
                request,
                glyphs: [None; 256],
            })
        }
        answered => answered,
    }
}

/// A font program an **operator** supplied, with the glyph each of the 256 codes selects in it.
///
/// **The other half of [`ShippedFace`]'s argument, and it turns on one sentence of ISO 32000-2
/// §9.9.1:**
///
/// > One of the conditions may be that the font program cannot be embedded, in which case it
/// > should not be incorporated into a PDF file.
///
/// Whether a particular program may be embedded is therefore a fact about a *licence*, and
/// nothing in a PDF file states it. ISO 19005-2 section 6.2.11.4.1 admits only a program that
/// may lawfully be embedded for unlimited universal rendering, so a converter that went looking
/// for a face on the machine it happens to be running on would be asserting something only the
/// operator can know — which is why this takes the bytes from a caller and finds nothing itself.
///
/// The code table is built exactly as [`shipped_face`]'s is, from the document's own
/// `/Encoding` through §9.6.5's route, so a supplied face and a compiled-in one are addressed
/// the same way and a converter needs one path rather than two.
#[derive(Debug, Clone)]
pub struct SuppliedFace {
    /// The program's bytes, as the caller handed them over.
    pub program: std::sync::Arc<[u8]>,
    /// Which reader parses them, which §9.9's Table 124 turns into the `/FontFile` key a font
    /// descriptor may carry them under.
    pub format: Format,
    /// What the document asked for, derived from the font dictionary alone.
    pub request: Request,
    /// The glyph each of the 256 codes selects in this face, by §9.6.5's own route.
    glyphs: [Option<u16>; 256],
}

impl SuppliedFace {
    /// The glyph a code selects in this face, where it selects one.
    ///
    /// `None` is a code the document's encoding names a glyph for that this face does not have,
    /// or names nothing at all — the same answer [`ShippedFace::glyph`] gives and for the same
    /// reason: §9.6.5.2 sends such a code to `.notdef`, and both parts' `.notdef` clause forbids
    /// showing it.
    #[must_use]
    pub fn glyph(&self, code: u8) -> Option<u16> {
        self.glyphs.get(usize::from(code)).copied().flatten()
    }
}

/// The face an operator named for a font the document did not embed, and its code table.
///
/// `program` is the caller's bytes; which reader they belong to is read off the bytes
/// themselves by [`program_format`], because a file name's extension is a convention rather
/// than a declaration.
///
/// # Errors
///
/// [`crate::FontError::UnsupportedEncoding`] where the bytes are in neither of the two formats
/// §9.9's Table 124 admits for a simple font, and otherwise the same three [`shipped_face`]
/// answers: an `/Encoding` that cannot be read, a program that cannot be parsed, and a face that
/// draws none of the codes the document declares.
pub fn supplied_face(
    document: &pdf_syntax::Document,
    dict: &pdf_syntax::Dictionary,
    name: &str,
    program: std::sync::Arc<[u8]>,
) -> Result<SuppliedFace, crate::FontError> {
    let format = supplied_format(&program, name)?;
    let descriptor = document.get_key(dict, "FontDescriptor").as_dict().cloned();
    let request = Request::derive(document, dict, descriptor.as_ref());
    let names = crate::substituted::substitute_encoding_names(document, dict, request, name)?;
    let (glyphs, _) = crate::substituted::substitute_code_table(
        document,
        dict,
        request,
        names,
        &program,
        crate::program::Program::from(format),
        name,
    )?;
    Ok(SuppliedFace {
        program,
        format,
        request,
        glyphs,
    })
}

/// [`program_format`], or the refusal of a program in neither format.
///
/// # Errors
///
/// [`crate::FontError::UnsupportedEncoding`], naming the font.
pub(crate) fn supplied_format(program: &[u8], name: &str) -> Result<Format, crate::FontError> {
    program_format(program).ok_or_else(|| crate::FontError::UnsupportedEncoding {
        name: name.to_owned(),
        encoding: "a supplied font program in neither the sfnt nor the bare CFF format".to_owned(),
    })
}

/// Which reader a supplied font program's bytes belong to, read off the bytes.
///
/// The two formats §9.9's Table 124 admits under a simple font dictionary, each identified by
/// what its own specification puts at offset zero: an sfnt by the version tag ISO/IEC 14496-22
/// gives it — `00 01 00 00` for a `glyf`-based one, `OTTO` for a CFF-based one, `true` for the
/// Apple spelling and `ttcf` for a collection — and a bare CFF by Adobe Technical Note #5176's
/// header, whose first two bytes are the major and minor version of the format.
///
/// A `ttcf` collection answers `None` rather than being passed to a reader that would take its
/// first face. §9.9.1 requires an embedded CFF font file to consist of exactly one font, and a
/// caller naming a collection has not said which of its faces a descriptor is to carry — which
/// is the operator's to settle by naming a single face.
#[must_use]
pub fn program_format(program: &[u8]) -> Option<Format> {
    match program.get(..4)? {
        b"\x00\x01\x00\x00" | b"true" | b"OTTO" => Some(Format::Sfnt),
        // Adobe Technical Note #5176: major 1, then the minor version — which section 6 makes
        // a compatible change, so it is not asked — the header size and the offset size.
        [1, _, header, offsets] if *header >= 4 && (1..=4).contains(offsets) => {
            Some(Format::BareCff)
        }
        _ => None,
    }
}

/// A compiled-in face's own name, which a report names as the face that was used.
///
/// The names are the files' own, recorded in `data/standard-fonts/PROVENANCE.md`: four Liberation
/// Sans faces under the SIL Open Font License and ten of `PDFium`'s Foxit set under BSD-3-Clause.
/// A report that said only "the sans-serif face" would leave a reader unable to check the licence
/// of what is now in their file.
const fn describe(request: Request) -> &'static str {
    match (request.family, request.bold, request.italic) {
        (Family::SansSerif, false, false) => "Liberation Sans Regular",
        (Family::SansSerif, true, false) => "Liberation Sans Bold",
        (Family::SansSerif, false, true) => "Liberation Sans Italic",
        (Family::SansSerif, true, true) => "Liberation Sans Bold Italic",
        (Family::Serif, false, false) => "Foxit Serif",
        (Family::Serif, true, false) => "Foxit Serif Bold",
        (Family::Serif, false, true) => "Foxit Serif Italic",
        (Family::Serif, true, true) => "Foxit Serif Bold Italic",
        (Family::Monospace, false, false) => "Foxit Fixed",
        (Family::Monospace, true, false) => "Foxit Fixed Bold",
        (Family::Monospace, false, true) => "Foxit Fixed Italic",
        (Family::Monospace, true, true) => "Foxit Fixed Bold Italic",
        (Family::Symbol, _, _) => "Foxit Symbol",
        (Family::ZapfDingbats, _, _) => "Foxit Dingbats",
    }
}

/// §9.6.2.2's fourteen names, as the clause spells them, and one alias.
///
/// > The PostScript language names of 14 Type 1 fonts, known as the standard 14 fonts, are as
/// > follows: Times-Roman, Helvetica, Courier, Symbol, Times-Bold, Helvetica-Bold, Courier-Bold,
/// > `ZapfDingbats`, Times-Italic, Helvetica-Oblique, Courier-Oblique, Times-BoldItalic,
/// > Helvetica-BoldOblique, `Courier-BoldOblique`.
///
/// **This is a different question from [`crate::substitute`]'s**, and the difference is what
/// makes the narrowness necessary. That module asks whether a `/BaseFont` — a *typeface's* name,
/// written by whoever made the font — is one of the fourteen, so it folds case, matches on the
/// family and accepts the metric-compatible clones a producer means by `Arial`. This asks
/// whether a **resource name** is one of the fourteen, and a resource name is arbitrary: a file
/// may call its resource `/Arial` and mean anything at all. Only the clause's own fourteen
/// strings are a name whose meaning the standard states rather than a producer's.
///
/// The fourteenth name is `Courier-BoldOblique`. The published clause sets it broken across a
/// line after the hyphen, `doc/md/`'s conversion drops a hyphen where it joins a broken word —
/// which is how the quotation above reads `CourierBoldOblique` — and Issue #384 of the errata
/// spells it with the hyphen (`doc/errata-read.md`, §9.6.2.2). The unhyphenated spelling stays
/// accepted as an alias: it names no other font, and a file that copied the conversion's spelling
/// meant this one.
const STANDARD_NAMES: [&str; 15] = [
    "Times-Roman",
    "Times-Bold",
    "Times-Italic",
    "Times-BoldItalic",
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-Oblique",
    "Helvetica-BoldOblique",
    "Courier",
    "Courier-Bold",
    "Courier-Oblique",
    "CourierBoldOblique",
    "Courier-BoldOblique",
    "Symbol",
    "ZapfDingbats",
];

/// Whether `name` is one of §9.6.2.2's fourteen, spelled as the clause spells it or as the one
/// alias `STANDARD_NAMES` gives.
///
/// Case-sensitive and whole-string, for the reason `STANDARD_NAMES` gives: this is asked of a
/// *resource* name, where anything looser would start claiming that a file's `/helvetica` or
/// `/Helvetica2` resource means the standard font.
#[must_use]
pub fn is_standard_name(name: &str) -> bool {
    STANDARD_NAMES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::{DINGBATS, FIXED, SANS, SERIF, SYMBOL, face, is_standard_name};

    /// The fourteen are matched exactly, and nothing near them is.
    ///
    /// The negative half is the point: `/Arial` is a resource name a file may use for anything,
    /// and §9.6.2.2 does not name it. `crate::substitute` *does* accept it, one question over,
    /// because there it is a typeface's own name rather than a label in a resource dictionary.
    #[test]
    fn only_the_clauses_own_fourteen_names_are_standard() {
        for name in [
            "Helvetica",
            "Helvetica-BoldOblique",
            "Times-Roman",
            "Courier",
            "Courier-BoldOblique",
            "CourierBoldOblique",
            "Symbol",
            "ZapfDingbats",
        ] {
            assert!(is_standard_name(name), "{name} is one of the fourteen");
        }
        for name in [
            "helvetica",
            "HELVETICA",
            "Arial",
            "Helvetica2",
            "F1",
            "Helv",
            "TimesNewRoman",
            "",
        ] {
            assert!(!is_standard_name(name), "{name} is not one of the fourteen");
        }
    }

    use crate::substitute::{Family, Format, Request};

    /// Every compiled-in face is present, non-empty and in the format claimed for it.
    ///
    /// The point is not the byte count. It is that `include_bytes!` of a missing file is a
    /// compile error while `include_bytes!` of a *truncated* one is not, and a font this
    /// program cannot parse would be reported per document rather than once, here.
    #[test]
    fn every_compiled_in_face_parses() {
        let mut checked = 0;
        for (bytes, format) in SANS
            .iter()
            .chain(SERIF.iter())
            .chain(FIXED.iter())
            .chain([&SYMBOL, &DINGBATS])
        {
            assert!(bytes.len() > 4096, "a face of {} bytes", bytes.len());
            match format {
                Format::Sfnt => {
                    skrifa::raw::FontRef::new(bytes).expect("a compiled-in sfnt face parses");
                }
                Format::BareCff => {
                    crate::cff::units_per_em(bytes).expect("a compiled-in CFF face parses");
                }
            }
            // **And no reader but the one claimed for it can have them.** ADR 0971's habit
            // asks of a carried datum which parsers read it, and this one was said to have
            // three — `sfnt`, `cff` and `type1`. It has two: the ten `.pfb` files are bare
            // CFF programs under a Type 1 file *extension*, which is Foxit's naming rather
            // than their format, so [`crate::type1`] never sees them. A file swapped for a
            // real Type 1 program while its [`Format`] stayed `BareCff` would be handed to
            // the wrong parser, and this is what says so. The refusal is not vacuous:
            // `crates/pdf-model/tests/type1.rs` parses the corpus's embedded programs
            // through the same entry point.
            assert!(
                crate::type1::Program::parse(bytes).is_err(),
                "a compiled-in face parses as a bare Type 1 program, so its Format is wrong"
            );
            checked += 1;
        }
        assert_eq!(checked, 14, "§9.6.2.2's fourteen");
    }

    /// The fourteen compiled-in faces agree about which way a contour runs.
    ///
    /// **This is the property `OverlappingGlyphClipping.pdf` needs and it is checkable with no
    /// reference at all.** §9.3.6 combines a text object's glyph outlines into one path under
    /// the non-zero winding number rule and its NOTE 2 says that "the direction of the paths
    /// comprising each glyph can cause different output for overlapping glyphs", so a document
    /// that draws two of §9.6.2.2's fourteen into one clip sees the difference: where two
    /// glyphs wound opposite ways overlap, the overlap cancels instead of uniting. §9.6.2.2
    /// calls the fourteen one set of Type 1 fonts, so the set standing in for them may not
    /// disagree with itself.
    ///
    /// Ten of these faces are Foxit's bare CFF and four are Liberation Sans `sfnt`s, and the two
    /// formats carry **opposite** conventions — measured at −0.186 against +0.165 for a capital `B`
    /// in the em square (ADR 0396). [`crate::substituted::wound_counter_clockwise`] is what makes
    /// this pass, so deleting it fails here rather than on a page nobody looks at.
    #[test]
    fn every_compiled_in_face_winds_its_contours_the_same_way() {
        // A letter every one of the fourteen draws, including the two symbolic faces, whose
        // encodings answer this code with something of their own (Annex D.5, D.6).
        let code = crate::Code::single_byte(b'B');
        let mut checked = 0;
        for name in [
            "Helvetica",
            "Helvetica-Bold",
            "Helvetica-Oblique",
            "Helvetica-BoldOblique",
            "Times-Roman",
            "Times-Bold",
            "Times-Italic",
            "Times-BoldItalic",
            "Courier",
            "Courier-Bold",
            "Courier-Oblique",
            "Courier-BoldOblique",
            "Symbol",
            "ZapfDingbats",
        ] {
            let font = crate::LoadedFont::standard(name).expect("one of the fourteen");
            let outline = font.outline(code).expect("a glyph with contours");
            assert!(
                outline.signed_area() > 0.0,
                "{name} draws {:+} where every other face draws counter-clockwise",
                outline.signed_area()
            );
            checked += 1;
        }
        assert_eq!(checked, 14, "§9.6.2.2's fourteen");
    }

    /// Every request this crate can derive has a face, and the styles are not transposed.
    #[test]
    fn every_family_and_style_answers() {
        for family in [
            Family::SansSerif,
            Family::Serif,
            Family::Monospace,
            Family::Symbol,
            Family::ZapfDingbats,
        ] {
            let mut seen = Vec::new();
            for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
                let (bytes, _) = face(Request {
                    family,
                    bold,
                    italic,
                    standard: true,
                });
                seen.push(bytes.as_ptr());
            }
            if family.is_symbolic() {
                // Symbol and ZapfDingbats have one face each, and the standard names no bold or
                // italic variant of either (§9.6.2.2's list).
                assert!(seen.windows(2).all(|pair| pair[0] == pair[1]), "{family:?}");
            } else {
                // Four distinct programs, so a table written in the wrong order shows up as a
                // repeat rather than as a subtly wrong weight on a page nobody looks at.
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen.len(), 4, "{family:?}");
            }
        }
    }

    /// Every name Annex D.5 and D.6 state has a glyph in the face this binary carries for it.
    ///
    /// **The census row for `data/standard-fonts/` that ADR 0971 measured and did not assert**,
    /// and it is the one place where a carried *table* and a carried *face* have to agree. The
    /// two symbolic faces are reached by glyph name and by nothing else —
    /// [`crate::substituted`]'s bare-CFF route looks the encoding's name up in the program's
    /// charset, because Table D.6's `a1` and `a192` are in no Unicode mapping worth trusting —
    /// so a name the table states and the face does not hold is a code that draws nothing, with
    /// the page reporting it one code at a time rather than as a face that cannot answer.
    ///
    /// Measured: Table D.5 names 189 of the 256 codes and `FoxitSymbol` holds every one of them,
    /// Table D.6 names 188 and `FoxitDingbats` holds every one. The faces hold one and fourteen
    /// glyphs besides `.notdef` that the tables do not name, which is the direction that costs
    /// nothing.
    ///
    /// **The second half is what makes it a gate rather than a formality**: a name is followed
    /// through to an outline with contours in it, so a charset read as all-zero glyph indices —
    /// which `by_name` would still answer for every name — fails here.
    #[test]
    fn every_name_annex_d_states_has_a_glyph_in_the_face_carried_for_it() {
        use crate::cff::CodeToGlyph;
        use crate::encoding::SymbolicEncoding;

        for (family, table, stated) in [
            (Family::Symbol, SymbolicEncoding::Symbol, 189),
            (Family::ZapfDingbats, SymbolicEncoding::ZapfDingbats, 188),
        ] {
            let (bytes, format) = face(Request {
                family,
                bold: false,
                italic: false,
                standard: true,
            });
            assert_eq!(format, Format::BareCff, "{family:?} is a bare CFF program");
            let CodeToGlyph::Named(keyed) =
                CodeToGlyph::read(bytes).expect("a compiled-in CFF face parses")
            else {
                panic!("no compiled-in face is CID-keyed");
            };
            let named: Vec<&str> = (0..=255_u8)
                .map(|code| table.glyph_name(code))
                .filter(|name| !name.is_empty())
                .collect();
            assert_eq!(
                named.len(),
                stated,
                "how many codes {family:?}'s annex assigns"
            );
            let missing: Vec<&str> = named
                .iter()
                .copied()
                .filter(|name| !keyed.by_name.contains_key(*name))
                .collect();
            assert!(
                missing.is_empty(),
                "{family:?}: the carried face has no glyph for {missing:?}"
            );
        }

        // Followed through to an outline, one name from each annex: `universal` is Table D.5's
        // \u{2200} and `a1` is Table D.6's \u{2701}, and neither is a code either face could
        // answer by accident.
        for (name, code) in [("Symbol", 0o042_u8), ("ZapfDingbats", 0o041)] {
            let font = crate::LoadedFont::standard(name).expect("one of the fourteen");
            let outline = font
                .outline(crate::Code::single_byte(code))
                .unwrap_or_else(|| panic!("{name} draws the glyph its annex puts at {code:o}"));
            assert!(
                outline.signed_area().abs() > 0.0,
                "{name}: the glyph at {code:o} has no contours"
            );
        }
    }
}
