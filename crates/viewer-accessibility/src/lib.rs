//! ISO 32000-2 §14.7's logical structure, handed to a platform accessibility API.
//!
//! `viewer_core::Query::AccessibilityTree` answers with §14.7's elements, §14.9's spoken form of
//! each and the quadrilaterals they cover (ADR 0134). This crate is the consumer: it maps §14.8.4's
//! forty-one standard structure types onto `accesskit::Role`, builds the tree an assistive
//! technology reads, and — on Linux — puts it on AT-SPI through `accesskit_unix`.
//!
//! # Why it is a crate of its own
//!
//! One responsibility, and one dependency nothing else in this tree may take. `accesskit_unix`
//! reaches D-Bus through `zbus`, which needs an asynchronous executor — and `CLAUDE.md` allows
//! one only where something genuinely requires it. Confining it to a crate that nothing on the
//! render path, the parse path or the launch path depends on is what makes that allowance
//! narrow rather than general. ADR 0214 is the decision, with the launch measured before and
//! after.
//!
//! # The two halves
//!
//! [`role`] and [`tree`] are plain data on every platform: no D-Bus, no threads, no I/O, and
//! tested everywhere. [`Bridge`] is the platform half, and it is Linux's — what the other two
//! platforms do instead is *named* by [`Bridge::shortfall`] rather than silently absent.
//!
//! # And a third part: what a host asks
//!
//! [`reading`] is *what a host asks the viewer* in order to have something to publish, and it is
//! here because all three of this project's windows publish — `viewer-ui` through winit,
//! `viewer-gtk` and `viewer-qt` through their own event loops — and the alternative was three
//! copies of six queries. It names no toolkit and no adapter, so it is the same plain data [`role`]
//! and [`tree`] are. ADR 0623 argues why a native host drives this crate directly rather than
//! publishing through ATK or `QAccessible`.
//!
//! # And a form for a host that has no adapter
//!
//! [`told`] is the same tree as a flat list of elements, for a window on a platform whose adapter this
//! program does not use: the `WinUI` window reads it through the C interface and hands it to UI
//! Automation itself (ADR 11633).

#![forbid(unsafe_code)]

pub mod asked;
mod bridge;
pub mod control_name;
pub mod reading;
pub mod role;
pub mod told;
pub mod tree;

pub use asked::{Asked, Part};
pub use bridge::{Act, Bridge, Requested};
pub use control_name::{NAME_BYTES, control_name};
pub use reading::{Reading, Showing, corners, republishes};
pub use told::Told;
pub use tree::{DocumentView, PageNotes, PageView};
