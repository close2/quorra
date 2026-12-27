//! XFA 3.3's form without PDF: the XDP packets read, the template merged with its data into the
//! Form DOM, and the form laid out into a neutral tree of pages.
//!
//! # Why this crate exists
//!
//! ISO 32000-2 §K.2 names XFA 3.3 as the format of an interactive form's XFA resource, and the
//! owner's `doc/questions/A1607` decided how the dynamic half — the pages a template lays out from
//! its data — is built: XFA 3.3's data binding (chapters 4 and 9) and layout processor (chapter 8)
//! in a crate of their own that names no PDF type. What comes in is the packets' XML — the
//! `template`, the `datasets`, the `config`, the `localeSet` — and what goes out is a Form DOM and a
//! layout tree of pages, content areas, positioned containers, text runs and paint commands. Where
//! those packets came from (a PDF stream, an array of them, an `.xdp` file) and what draws the
//! tree are the host's: in this program `pdf_model::xfa` takes the packets out of the document,
//! records what their reading noted at the stream it read, and converts the tree. ADR 4277 has the
//! argument, and `tools/conformance/tests/xfa_form_boundary.rs` holds the boundary.
//!
//! **Text is the host's.** Measuring a run of text and choosing the face a typeface names is an
//! interface the caller implements ([`layout::TextMetrics`]); this crate holds no font program and
//! looks up no system font.
//!
//! # Stability
//!
//! **The API is unstable** (A1607): every public item may change shape between two commits, and
//! the crate stays below version 1.0 while it is. It ends when the layout covers chapter 8 and
//! the conversion is measured on the launch path, by an ADR that says so, sets the version to 1.0
//! and starts the C ABI the owner asked for (ADR 4277).
//!
//! # The modules, in the order a form is processed
//!
//! - [`xml`]: one packet as a tree of elements, each carrying the byte ranges it occupies.
//! - [`template`]: the template's containers and draws, its prototypes followed, as far as
//!   binding, writing data and the layout need.
//! - [`config`] and [`locale`]: the `config` packet's options and the `localeSet`'s locales.
//! - [`canonical`] and [`picture`]: chapter 26's picture clauses and the canonical forms they read.
//! - [`datasets`]: the `datasets` packet read and written back by splicing.
//! - [`merge`]: the template and the data merged into the Form DOM (ADR 3917).
//! - [`rich_text`]: chapter 27's XHTML subset and its styles, which [`layout`] lays out.
//! - [`layout`]: the Form DOM laid out into pages (ADR 4278).
//!
//! XFA 3.3 is cited by page and paraphrased, never quoted: its notice grants no right to reproduce
//! its prose (ADR 2877).

#![forbid(unsafe_code)]

pub mod canonical;
pub mod config;
pub mod datasets;
pub mod layout;

pub mod locale;
pub mod merge;
mod packet;
pub mod picture;
pub mod rich_text;
pub mod template;
pub mod xml;

pub use packet::{MAX_PACKET_BYTES, PacketError, encloses};
