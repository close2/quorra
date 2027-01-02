//! Document and page-tree model built over parsed PDF objects.
//!
//! Gives meaning to the object graph from `pdf-syntax`: the catalogue, the page tree with
//! attribute inheritance, and the content streams that describe what a page looks like.
//!
//! # What this crate holds
//!
//! The page: the page tree, the content interpreter ([`content`]), annotations and their
//! appearances, optional content, Type 3 glyphs and image decoding ([`image`]). And the readings
//! a host asks of a *document* rather than of a page, each built over the interpreter's answers:
//! the interactive form and its viewer state ([`view`]), §12.7.6.2's submission
//! ([`submission`]), the PDF half of an XFA form over `xfa-form` ([`xfa`]), clause 13's media
//! objects as far as a still page and a hand-off need them ([`media`]), ISO 14289's
//! identification and checks ([`pdfua`]) and §12.10's geospatial measure ([`geospatial`]). The
//! interpreter is a minority of the crate's lines; `doc/crate-map.md`'s row names every subtree,
//! and ADR 8839 prices moving the largest of them out.
//!
//! # What this crate decides
//!
//! Page access is lazy. Time-to-first-page is the metric a user perceives, and eagerly
//! walking a page tree of several thousand nodes to open a document is the most common
//! reason viewers feel slow to start, so nothing here requires a full-document traversal to
//! render page one.
//!
//! Content interpretation happens once, here, producing the resolved display list that
//! `pdf-render` defines. Backends therefore contain no PDF semantics — which is what allows
//! the CPU backend to validate the GPU one on byte-identical input.
//!
//! # Incomplete pages are visible
//!
//! [`content::Interpretation`] reports what it could not draw rather than silently omitting it,
//! because a page that looks plausible and is wrong is the worst failure a viewer can have — and
//! it would make the comparison harness report a pass on a page missing half its content.

#![forbid(unsafe_code)]

pub mod accessibility;
pub mod action;
pub mod aform;
mod annotation;
pub mod annotation_state;
pub mod appearance;
pub mod article;
pub mod attachment;
pub(crate) use pdf_colour::black_generation;
pub mod case;
mod cloud;
pub mod collection;
pub use pdf_colour::colour;
pub mod colourants;
pub mod content;
pub mod destination;
pub mod displayed_text;
pub mod document_part;
pub mod file_spec;
pub mod form;
pub mod forms_data;
pub mod fragment;
pub mod geospatial;
pub mod guidelines;
mod holders;
pub use pdf_colour::function;
pub use pdf_colour::icc;
mod icon;
pub mod image;
mod inheritance;
pub mod inline_image;
mod integer_entry;
pub mod jpeg2000;
pub mod link;
mod markup;
pub mod measurement;
pub mod media;
pub use pdf_colour::mesh;
pub use pdf_colour::refusal;
pub mod metadata;
pub mod named_page;
mod narrowing;
pub use pdf_colour::print_conversion;
pub mod navigation;
pub mod on_the_page;
pub mod optional_content;
pub mod outline;
pub mod output_intent;
pub mod own_threads;
pub mod page;
pub mod page_label;
pub mod page_order;
pub mod page_tree_edit;
pub mod pdfua;
pub mod popup;
pub mod printed;
pub mod progress;
pub mod quoting;
pub mod reference;
pub mod repair;
pub mod requirements;
mod resource_walk;
pub mod restriction;
pub mod retrieval;
mod rich_text;
pub use pdf_colour::shading;
pub use rich_text::span;
pub mod shown_value;
mod soft_mask;
pub mod structure;
pub mod submission;
pub mod tab_order;
pub mod thumbnail;
pub(crate) use pdf_colour::transfer;
pub mod tolerance;
pub mod type3;
pub mod uri;
mod variable_text;
pub mod view;
pub mod viewer_preferences;
pub mod xfa;
pub mod xfdf;
pub mod xmp;

/// A page's `/Annots` as every reader of a page's annotations reads it (ADR 3750), for the readers
/// outside this crate.
pub use annotation::{page_annots, shown_appearance, shown_state};
pub use content::{
    FONT_BUDGET, FontCache, FontCacheReport, FormEntryRefusal, Interpretation, MAX_LIST_BYTES,
    RESIDENT_BYTES, RESIDENT_HEADROOM, ResidentLines, Unsupported, interpret,
};
pub use page::{MediaBoxSubstitution, Page, Pages};
pub use variable_text::{DEFAULT_ASCENT, DEFAULT_DESCENT};
