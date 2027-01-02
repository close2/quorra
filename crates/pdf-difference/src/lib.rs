//! Where two versions of a document differ: which pages, and which places on them.
//!
//! A signature says that a document is another than the one somebody signed. A person asks *where*.
//! This crate answers that from the two documents alone, in the order of what each question costs
//! (ADR 11103):
//!
//! 1. **The objects** say whether anything changed, and [`Plan`] follows the changed ones to the
//!    pages that show them. No changed object ends the work.
//! 2. **The pages** are matched, so that a page added or taken out is one finding, and only a page
//!    a changed object reaches is looked at.
//! 3. **On such a page** [`look()`] compares the marks the interpreter hands to a renderer, the words
//!    with their boxes, and the page as it is drawn, with what lies over it and without. What any
//!    of the three finds is a [`Place`]; places that touch become one, grown to the whole word.
//! 4. **What no page shows** — a script, an attachment, a title, a field's value — is an
//!    [`Elsewhere`], and what no rule here names is [`Elsewhere::Unnamed`]. It is never left out,
//!    because leaving it out would say that nothing changed.
//!
//! [`Baselines`] asks it once for every signature that holds (ADR 11104). [`Plan`] and [`look()`] know
//! nothing of signatures: they take two documents, so that comparing any two files (ADR 10950) is the same
//! comparison. Where a document was written anew and only what is seen counts, as in an archive
//! (ADR 11054), [`beside()`] draws a page of both and holds the drawings against each other by the same rule.
//!
//! [`Survey`] and [`Seen`] are what comes of it as values, which hold no document, and a [`Report`] is
//! filled with them as they come: each [`Change`] with its kind and how loud it is (ADR 11105). [`wire`]
//! writes the two as bytes, for the process that reads the documents is not the one that shows them.
//!
//! **Nothing here is a verdict.** A place says that a page is different there, not that it was
//! forged, and no finding says that nothing changed: [`Page::undrawn`] and [`Plan::complete`] say
//! where this did not look or could not.
//!
//! **A picture stored again with loss is another picture with the same look.** Its place is where the
//! drawn pictures differ by more than such storing does, and where they do so nowhere it is told in
//! [`Page::stored_again`] instead (ADR 11397).
#![forbid(unsafe_code)]

mod baselines;
mod beside;
mod budget;
mod dots;
mod elsewhere;
mod look;
mod marks;
mod pages;
mod place;
mod plan;
mod reach;
mod report;
mod survey;
pub mod wire;
mod words;

pub use baselines::{Baseline, Baselines, Found, NoBaseline, Seen, Since};
pub use beside::{Beside, Drawn, Expected, beside, drawn};
pub use budget::Budget;
pub use elsewhere::{Elsewhere, Property, WhatHappened};
pub use look::{Page, look};
pub use pages::{Gap, Matched, Pair};
pub use place::{FoundBy, On, Place};
pub use plan::{Changed, Plan};
pub use report::{CannotSay, Change, Grade, Kind, Report, Value, What};
pub use survey::{InTheFile, NotCompared, OfTheFile, Survey, Version};
