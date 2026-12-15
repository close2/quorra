//! XFA 3.3's rich text (chapter 27, the Rich Text Reference): the XHTML subset and the CSS2
//! properties a processor supports, read into paragraphs of styled runs.
//!
//! One reader serves every place the grammar appears. A template's `exData` of `text/html` (page
//! 708) and rich text in a form's data (chapter 5, pages 217–220) are XFA's own, laid out by
//! [`crate::layout`]; a PDF field's `/RV` and `/DS` and an annotation's `/RC` name the same
//! chapter, and the host that reads PDF lays those out from what this module returns (ADR 7797).
//! The modules read strings and hold no document: what a reading reads past is returned
//! ([`markup::ReadPast`]) for the caller that holds the file to record.
//!
//! - [`style`]: the CSS2 declarations a style attribute states, and what each computes to.
//! - [`markup`]: the XHTML subset, walked into paragraphs of styled runs.

pub mod markup;
pub mod style;
