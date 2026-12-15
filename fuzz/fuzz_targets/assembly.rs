//! Fuzzes the assembly suite: `pdf_transform`'s verbs that write a whole PDF file — split (a page
//! range extracted, each page its own file, and at §12.3.3's outline), merge, the page edits
//! (reorder, rotate, delete, insert), optimise (object streams, pruning, Annex F's linearised
//! layout), redaction and §7.5.6's incremental update — over a document opened from untrusted
//! bytes (review 2366, Z08).
//!
//! A file somebody asks to split or merge is exactly as hostile as one they ask to see, and the
//! writer has a second obligation the viewer does not: what it writes is somebody else's input.
//! So the property is two-sided:
//!
//! - **Every verb terminates and never panics**, whatever the file says. A refusal is an answer.
//! - **Every file a verb reports writing re-opens** under the limits it was read with, and has a
//!   catalog (§7.7.2) — the one thing every reader needs first — wherever its source had one. A
//!   verb that answers `Ok` and hands on a file no reader can enter has failed its caller
//!   silently, which is worse than refusing. A source with no catalog is not one a writer can be
//!   asked to give one: §7.5.6's update keeps the source's bytes and its `/Root` as they are.
//!
//! Every verb runs on every input, rather than one chosen by a selector byte, so that the seeds are
//! whole documents (the `document` target's shapes) and a crasher replays as the file it is. The
//! plans are the ones a person most often asks for; the verbs' parameters are their own targets'
//! concern, and their unit tests'.
//!
//! The document is opened under `Limits::DEFAULT` (`Budget::default`), the limits a window opens
//! with, rather than the lowered ones the syntax targets use — review 2366's Z05 names that
//! difference as a defect of theirs. `OptimizePlan::images` stays `None`: recompression hands
//! images to the codec worker, which a fuzz process does not start.

#![no_main]
#![expect(
    clippy::panic,
    reason = "a fuzz target states its properties by failing: `panic!` is how a violated one \
              reaches libFuzzer, and each message names the property rather than the call"
)]

use libfuzzer_sys::fuzz_target;
use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_syntax::{Document, Limits};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::pages::{Angle, Edit, PagesPlan};
use pdf_transform::range::Selection;
use pdf_transform::redact::RedactPlan;
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::{self, InfoEntry, UpdatePlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};

/// A selection or name pattern this file writes as a constant; failing to parse one is this
/// target's defect, not the input's.
fn parsed<T: std::str::FromStr>(text: &str) -> T {
    text.parse()
        .unwrap_or_else(|_| panic!("{text:?} is a constant this target states"))
}

/// The whole-file plans every input is put through. Source 0 is the fuzzed document; where a verb reads a
/// second document (merge, an insertion, a replacement) source 1 is the same bytes again, so the
/// second document is as hostile as the first.
fn rewrites() -> Vec<Plan> {
    let every: Selection = parsed("1-end");
    vec![
        Plan::Split(SplitPlan {
            source: 0,
            pages: parsed("2-3"),
            pieces: Pieces::Groups,
            names: parsed("extract-%d.pdf"),
        }),
        Plan::Split(SplitPlan {
            source: 0,
            pages: every.clone(),
            pieces: Pieces::EachPage,
            names: parsed("piece-%d.pdf"),
        }),
        Plan::Split(SplitPlan {
            source: 0,
            pages: every.clone(),
            pieces: Pieces::AtBookmarks(1),
            names: parsed("chapter-%d.pdf"),
        }),
        Plan::Merge(MergePlan {
            inputs: vec![
                Input {
                    source: 0,
                    pages: every.clone(),
                },
                Input {
                    source: 1,
                    pages: parsed("r1-1"),
                },
            ],
            collate: true,
            information: Vec::new(),
            names: parsed("merged.pdf"),
        }),
        Plan::Pages(PagesPlan {
            source: 0,
            edits: vec![
                Edit::Rotate {
                    angle: Angle::Relative(90),
                    pages: parsed("1-end:odd"),
                },
                Edit::Move {
                    pages: parsed("r1"),
                    to: 1,
                },
                Edit::Insert {
                    pages: parsed("1"),
                    at: 2,
                },
                Edit::Delete(parsed("r1")),
            ],
            names: parsed("edited.pdf"),
        }),
        Plan::Optimize(OptimizePlan {
            source: 0,
            names: parsed("optimized.pdf"),
            prune: true,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::DEFAULT,
            linearize: false,
            images: None,
        }),
        Plan::Optimize(OptimizePlan {
            source: 0,
            names: parsed("linearized.pdf"),
            prune: true,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::DEFAULT,
            linearize: true,
            images: None,
        }),
        Plan::Redact(RedactPlan {
            source: 0,
            names: parsed("redacted.pdf"),
            image_samples: None,
            on_refusal: pdf_transform::redact::OnRefusal::WritePartial,
        }),
    ]
}

/// §7.5.6's incremental updates: the same document, edited in place by an appended section.
fn updates() -> Vec<Plan> {
    vec![
        Plan::Update(UpdatePlan {
            source: 0,
            edit: update::Edit::InsertPages { from: 1, at: 2 },
            names: parsed("inserted.pdf"),
        }),
        Plan::Update(UpdatePlan {
            source: 0,
            edit: update::Edit::ReplacePage { from: 1, page: 1 },
            names: parsed("replaced.pdf"),
        }),
        Plan::Update(UpdatePlan {
            source: 0,
            edit: update::Edit::DeletePage { page: 1 },
            names: parsed("deleted.pdf"),
        }),
        Plan::Update(UpdatePlan {
            source: 0,
            edit: update::Edit::SetInformation {
                entries: vec![InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("assembly (\u{e9}) )\\".to_owned()),
                }],
            },
            names: parsed("information.pdf"),
        }),
    ]
}

fuzz_target!(|data: &[u8]| {
    // Opened once here to skip what no verb could read, and to ask whether the source has a
    // catalog: every verb opens its sources itself.
    let Ok(source) = Document::open_with_limits(data.to_vec(), Limits::DEFAULT) else {
        return;
    };
    let catalogued = source.catalog().is_ok();
    let sources = [Source::new(data.to_vec()), Source::new(data.to_vec())];
    let budget = Budget::default();

    for plan in rewrites().into_iter().chain(updates()) {
        let sinks = MemorySinks::new();
        let Ok(report) = apply(&plan, &sources, &sinks, &Policy::default(), &budget) else {
            continue;
        };
        let outputs = sinks.into_outputs();
        assert!(
            report.outputs.len() <= outputs.len(),
            "{plan:?} reports {} outputs and wrote {}",
            report.outputs.len(),
            outputs.len()
        );
        for (name, bytes) in outputs {
            let reopened =
                Document::open_with_limits(bytes, budget.limits).unwrap_or_else(|error| {
                    panic!("{name}, written by {plan:?}, does not re-open: {error}")
                });
            if let Err(error) = reopened.catalog()
                && catalogued
            {
                panic!("{name}, written by {plan:?}, re-opens without a catalog: {error}");
            }
        }
    }
});
