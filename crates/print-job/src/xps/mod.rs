//! ECMA-388's XPS: the package [`write()`] makes from print display lists, and [`read()`] takes back.

pub mod classify;
mod figures;
mod font;
mod gradient;
pub(crate) mod markup;
mod mesh;
mod names;
pub mod native;
mod near;
pub mod passthrough;
pub mod read;
pub mod runs;
mod tiles;
pub mod write;
mod zip;

pub use classify::Construct;
pub use font::FontError;
pub use markup::SyntaxError;
pub use names::ticket_states_a_setting;
pub use native::{ColourAsSrgb, ColoursSent};
pub use passthrough::{ImageAsPng, ImagesPassed, MarkersRefused};
pub use read::{Limits, ReadError, ReadGlyph, ReadPage, read, read_pages};
pub use runs::{GlyphAsPath, GlyphsAsPaths};
pub use write::{
    Fallback, Options, PageToWrite, PlacedPage, SheetToWrite, WriteError, Written, write,
    write_sheets,
};
pub use zip::ZipError;
