//! Font loading and glyph outline extraction.
//!
//! Maps a PDF font dictionary plus a character code to a glyph outline, applying the
//! encoding the document specifies.
//!
//! Outline extraction is delegated to `skrifa`, a memory-safe replacement for `FreeType` —
//! historically a steady source of vulnerabilities in every viewer that used it.
//!
//! # Text shaping is deliberately absent
//!
//! A PDF content stream carries glyphs the producer already positioned. Re-shaping them
//! would move glyphs away from the coordinates the document specifies, and would do so most
//! visibly on the complex-script documents where shaping seems most helpful. See
//! `doc/stack.md` on `rustybuzz`.
//!
//! # What is implemented, and what says so
//!
//! Embedded `TrueType` and CFF outlines, for simple fonts and for composite (Type0) fonts
//! under the Identity encoding or an embedded `CMap` (§9.7.5.3) — which between them cover
//! the overwhelming majority of modern documents. A font this crate cannot load returns an
//! error naming why, so the caller reports the text as undrawn rather than silently omitting
//! it. Table 116's predefined `CMap`s are carried as data (see [`predefined`], ADR 0140) rather
//! than refused.

#![forbid(unsafe_code)]

pub mod as_read;
pub mod cff;
mod charstring_points;
pub mod cmap;
mod cmap_search;
pub mod collection;
mod composite;
#[cfg(test)]
mod cost;
pub mod drawn_program;
pub mod embed;
pub mod embedding;
pub mod encoding;
pub mod fitted;
#[cfg(test)]
mod fixture;
mod glyph_class;
mod glyph_names;
#[cfg(test)]
mod hostile_cost_tests;
mod loading;
mod metrics;
pub mod modified_name;
pub mod name_keyed;
pub mod pairs;
pub mod panose;
mod post;
pub mod predefined;
mod program;
pub mod provider;
pub mod repair;
pub mod restate;
mod runs;
mod sfnt;
pub mod sfnt_conformance;
pub mod shaping;
pub mod shipped_program;
pub mod shown;
pub mod standard;
pub mod standard_metrics;
pub mod stated;
pub mod stretch;
pub mod subset_tag;
pub mod substitute;
mod substituted;
pub mod tounicode;
mod truetype;
pub mod type1;
mod upstream_defect;
mod vertical;

pub use crate::cmap::Code;
pub use crate::composite::composite_cmap;
pub use crate::glyph_names::PERMITTED_ENCODING_NAMES;
pub use crate::loading::{
    CharacterGlyph, FontError, InstructionsFailed, LoadedFont, MAX_OUTLINE_BYTES, NOTDEF_GLYPH,
    NamingGap, OutlineRefused, OutlinesPast, UnreachedCode, to_unicode, without_program,
};
pub use crate::metrics::{
    SuppliedWidths, VerticalDisplacements, descriptor_flags, measured_extent,
};
pub use crate::sfnt::{composite_cycle, repaired_font_program};
