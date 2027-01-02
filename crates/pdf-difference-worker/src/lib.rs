//! Compares a signed file with every version somebody signed, in a locked process of its own, the
//! pages in view first (ADRs 11435, 11436), and two documents as they look.
//!
//! [`pdf_difference`] says what is another than what was signed. It reads the file twice over, follows
//! every changed object and draws pages, so it is long work over a stranger's bytes, and none of it
//! is needed to show page one. This crate is where it runs and how a window reaches it:
//!
//! - **The window's half** is a [`Comparison`]: started once the first page is shown and the file is
//!   known to be signed, told which pages are in view, and looked at now and then for what has come. It
//!   holds a [`pdf_difference::Report`], which is always the whole answer so far.
//! - **The worker's half** ([`serve`]) locks its own process up with the profile that pages are drawn
//!   under before it reads a byte, and then answers: first what the objects say, and after that one
//!   page at a time, as asked.
//!
//! **A worker that dies, runs out of time or is not there never says that nothing changed.** The page
//! it was at is one of which it cannot be said, and the report says so ([`pdf_difference::CannotSay`]).
//!
//! **Two documents are compared by the same program** (ADR 11693): [`Two`] holds a file against the one that
//! was made of it, such as an archive, page by page as they look, and draws any page of both for a person.
//!
//! [`wire`] is what crosses between them.
#![forbid(unsafe_code)]

mod asking;
mod client;
mod two;
pub mod wire;
mod worker;

pub use client::{Asked, Bounds, Comparison};
pub use pdf_difference::{Beside, Drawn, Expected};
pub use two::{Announced, AskedOfTwo, LookedAt, One, Two};
pub use worker::serve;

/// What crosses the pipe is this build's.
pub(crate) const IDENTITY: confined_transport::greeting::Identity =
    confined_transport::greeting::Identity::new(b"PDFDIF01", env!("CONFINED_BUILD"));

/// The program the comparison runs in.
pub const WORKER_PROGRAM: &str = "pdf-difference-worker";

/// Names the program where it does not stand beside this one.
pub const WORKER_PATH_VARIABLE: &str = "PDF_DIFFERENCE_WORKER";
