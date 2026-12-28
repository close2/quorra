//! A print job as Windows' print system takes it: the print display list written as a native XPS
//! package, read back, and checked against the oracle (RFC 0017, phase 2).
//!
//! **One responsibility: the display list into XPS and back.** The list is the one
//! `Query::PrintPage` answers under the print intent (ADR 4339 point 1), so every decision the
//! screen makes for paper — Table 167's flags, the fields' current values, optional content — is
//! already made when this crate sees it, and it reads no document. What it writes is RFC 0017
//! §3.5's exact rows as ECMA-388 markup, with every other construct the oracle's raster of that
//! region, named ([`xps::Fallback`], ADR 4427). What it reads is what it wrote ([`xps::read()`]), so
//! that [`check::read_back`] can hold the package to the oracle on any machine (ADR 4428).
//!
//! ```text
//!   print display list ──► xps::write ──► package bytes ──► (print-windows, later)
//!          │                                   │
//!          │                               xps::read
//!          ▼                                   ▼
//!   render-cpu (oracle) ◄── check::read_back ──► render-cpu (read-back)
//! ```
//!
//! No byte of the document is in the package unless a person asks: images are PNG of decoded
//! samples (`image`'s writer), colours the oracle's sRGB ([`xps`]'s one colour writer, ADR 4426),
//! and text is glyph runs over fonts this crate rebuilds from the outlines the oracle fills, never
//! the document's font programs (ADR 4422). The owner's answer to `Q1835` adds one opt-in exception,
//! [`xps::Options::jpeg_passthrough`]: a `DCTDecode` codestream whose markers say what this writer
//! can state, and which `pdf-sandbox` has decoded once to exactly the oracle's samples, is written
//! as itself ([`xps::passthrough`], ADR 4493).
#![forbid(unsafe_code)]

pub mod capabilities;
pub mod check;
pub mod gdi;
mod image;
pub mod job;
mod jpeg;
pub mod reach;
pub mod sheet;
pub mod ticket;
pub mod xgc;
pub mod xps;
