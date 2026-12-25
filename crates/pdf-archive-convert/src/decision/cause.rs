//! The error a refusal was caused by: what the font, syntax, XMP or PNG reader said when the step
//! that owed a fix stopped on this document.
//!
//! A refusal's sentence says which fix was not carried out and why that kind of fix can fail; the
//! cause says which program failed on this file and how — the glyph whose width a program cannot
//! state, the byte the writer stopped at. CLAUDE.md principle 1 asks that an error be typed and
//! propagated to somewhere deliberate, and the report is that place, so the source error travels
//! whole inside [`super::Because::NotBuiltYetFrom`] rather than being turned into a constant at the
//! site (ADR 6653).

use std::sync::Arc;

/// The error a step of the conversion stopped on, kept as the source crate typed it.
///
/// Three sources define no equality of their own — skrifa's `DrawError`, `pdf_syntax`'s
/// `SerializeError` and `png`'s `DecodingError`, the last two not even `Clone` — and those are held
/// behind an [`Arc`] and compared by identity: a refusal equals its own clone, and no two
/// independent failures are claimed equal on this crate's say-so. The rest compare as their
/// crates define. `RestateError` holds an `f32`, so no source here is `Eq` and neither is this.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Cause {
    /// A CFF program's reader refused the program (ISO 32000-2 §9.9's `FontFile3`).
    #[error("the CFF program: {0}")]
    Cff(pdf_font::cff::CffError),
    /// A CFF program departs from Adobe Technical Note #5176's layout where no restatement
    /// that changes nothing drawn repairs it; the departure names the place and the section.
    #[error("the CFF program's layout: {0}")]
    CffLayout(pdf_font::cff::NotFollowed),
    /// A CFF program's Type 2 charstrings depart from Adobe Technical Note #5177 where no
    /// restatement that changes nothing drawn repairs them; the departure names the glyph, the
    /// byte and the section (ADR 7726).
    #[error("the CFF program's charstrings: {0}")]
    CffCharstrings(pdf_font::cff::CharstringsNotFollowed),
    /// A Type 1 program departs from Adobe Type 1 Font Format's structure or charstring commands
    /// where no restatement that moves no outline repairs it; the departure names the place and
    /// the section.
    #[error("the Type 1 program's format: {0}")]
    Type1Format(pdf_font::type1::NotFollowed),
    /// A TrueType or OpenType program departs from the sfnt format the TrueType Reference Manual
    /// and the OpenType specification give it where laying its directory out again does not repair
    /// it; the departure names the place and the page.
    #[error("the sfnt program's format: {0}")]
    SfntFormat(pdf_font::sfnt_conformance::NotFollowed),
    /// An OpenType program's tables could not be read.
    #[error("the OpenType program: {0}")]
    OpenType(skrifa::raw::ReadError),
    /// A glyph's outline would not draw.
    #[error("a glyph's outline: {0}")]
    Outline(Arc<skrifa::outline::DrawError>),
    /// A program's advances could not be restated; the error names the glyph and the units.
    #[error("restating the program's advances: {0}")]
    Restate(pdf_font::restate::RestateError),
    /// The program could not be fitted to the widths the dictionary states.
    #[error("fitting the program: {0}")]
    Fitted(pdf_font::fitted::NotFitted),
    /// The program could not be subset, or its glyphs emptied, for embedding.
    #[error("subsetting the program: {0}")]
    Embed(pdf_font::embed::Refusal),
    /// The font, read back from the file the step wrote, would not load.
    #[error("the font as written: {0}")]
    Font(pdf_font::FontError),
    /// The file the step wrote would not reopen.
    #[error("the file as written: {0}")]
    Syntax(pdf_syntax::SyntaxError),
    /// An object could not be given its place in the step's assembly.
    #[error("laying the file out: {0}")]
    Assembly(Arc<pdf_syntax::serialize::AssemblyError>),
    /// The step's assembly could not be written.
    #[error("writing the file: {0}")]
    Serialize(Arc<pdf_syntax::serialize::SerializeError>),
    /// The XMP packet would not parse.
    #[error("the XMP packet: {0}")]
    XmpRead(pdf_model::xmp::XmpError),
    /// The XMP packet would not take the edit.
    #[error("editing the XMP packet: {0}")]
    XmpWrite(pdf_model::xmp::WriteError),
    /// A PNG image would not decode.
    #[error("the PNG image: {0}")]
    Png(Arc<png::DecodingError>),
    /// An embedded file this converter tried to draw as appended pages was not drawn, and this is
    /// the drawing's own refusal: for a PDF, what stopped its conversion to the outer target, each
    /// inner refusal with its sentence (`doc/adr/3517`); for an image, the decoder's. Held as the
    /// sentence the drawing composed, because the inner conversion's refusals are already a report
    /// rather than one error (ADR 8863).
    #[error("{0}")]
    EmbeddedFileNotDrawn(String),
    /// A step the refused one rested on was itself refused, for the reason it gives.
    #[error("{}", step_refused(.0))]
    Step(Box<super::Because>),
}

/// A refusal one step down, as a cause: its sentence, and its own cause where it has one.
fn step_refused(because: &super::Because) -> String {
    match because.cause() {
        Some(cause) => format!(
            "the step it rested on: {}; stopped on {cause}",
            because.sentence()
        ),
        None => format!("the step it rested on: {}", because.sentence()),
    }
}

impl PartialEq for Cause {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Cff(a), Self::Cff(b)) => a == b,
            (Self::CffLayout(a), Self::CffLayout(b)) => a == b,
            (Self::CffCharstrings(a), Self::CffCharstrings(b)) => a == b,
            (Self::Type1Format(a), Self::Type1Format(b)) => a == b,
            (Self::SfntFormat(a), Self::SfntFormat(b)) => a == b,
            (Self::OpenType(a), Self::OpenType(b)) => a == b,
            (Self::Outline(a), Self::Outline(b)) => Arc::ptr_eq(a, b),
            (Self::Restate(a), Self::Restate(b)) => a == b,
            (Self::Fitted(a), Self::Fitted(b)) => a == b,
            (Self::Embed(a), Self::Embed(b)) => a == b,
            (Self::Font(a), Self::Font(b)) => a == b,
            (Self::Syntax(a), Self::Syntax(b)) => a == b,
            (Self::Assembly(a), Self::Assembly(b)) => Arc::ptr_eq(a, b),
            (Self::Serialize(a), Self::Serialize(b)) => Arc::ptr_eq(a, b),
            (Self::XmpRead(a), Self::XmpRead(b)) => a == b,
            (Self::XmpWrite(a), Self::XmpWrite(b)) => a == b,
            (Self::Png(a), Self::Png(b)) => Arc::ptr_eq(a, b),
            (Self::EmbeddedFileNotDrawn(a), Self::EmbeddedFileNotDrawn(b)) => a == b,
            (Self::Step(a), Self::Step(b)) => a == b,
            _ => false,
        }
    }
}

impl From<pdf_font::cff::CffError> for Cause {
    fn from(error: pdf_font::cff::CffError) -> Self {
        Self::Cff(error)
    }
}

impl From<skrifa::raw::ReadError> for Cause {
    fn from(error: skrifa::raw::ReadError) -> Self {
        Self::OpenType(error)
    }
}

impl From<skrifa::outline::DrawError> for Cause {
    fn from(error: skrifa::outline::DrawError) -> Self {
        Self::Outline(Arc::new(error))
    }
}

impl From<pdf_font::restate::RestateError> for Cause {
    fn from(error: pdf_font::restate::RestateError) -> Self {
        Self::Restate(error)
    }
}

impl From<pdf_font::fitted::NotFitted> for Cause {
    fn from(error: pdf_font::fitted::NotFitted) -> Self {
        Self::Fitted(error)
    }
}

impl From<pdf_font::embed::Refusal> for Cause {
    fn from(error: pdf_font::embed::Refusal) -> Self {
        Self::Embed(error)
    }
}

impl From<pdf_font::FontError> for Cause {
    fn from(error: pdf_font::FontError) -> Self {
        Self::Font(error)
    }
}

impl From<pdf_syntax::SyntaxError> for Cause {
    fn from(error: pdf_syntax::SyntaxError) -> Self {
        Self::Syntax(error)
    }
}

impl From<pdf_syntax::serialize::AssemblyError> for Cause {
    fn from(error: pdf_syntax::serialize::AssemblyError) -> Self {
        Self::Assembly(Arc::new(error))
    }
}

impl From<pdf_syntax::serialize::SerializeError> for Cause {
    fn from(error: pdf_syntax::serialize::SerializeError) -> Self {
        Self::Serialize(Arc::new(error))
    }
}

impl From<pdf_model::xmp::XmpError> for Cause {
    fn from(error: pdf_model::xmp::XmpError) -> Self {
        Self::XmpRead(error)
    }
}

impl From<pdf_model::xmp::WriteError> for Cause {
    fn from(error: pdf_model::xmp::WriteError) -> Self {
        Self::XmpWrite(error)
    }
}

impl From<png::DecodingError> for Cause {
    fn from(error: png::DecodingError) -> Self {
        Self::Png(Arc::new(error))
    }
}
