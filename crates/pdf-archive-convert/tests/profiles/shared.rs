//! The fixtures the library's tests and `quorra-transform`'s tests that start the program both
//! build from, held once (ADR 5829).

#![expect(
    clippy::panic,
    reason = "test fixtures: a fixture that cannot be built must fail loudly"
)]

use std::path::Path;

use pdf_archive::{Flavour, Level, Target};

pub(crate) const TARGETS: [Target; 6] = [
    Target::Two(Level::B),
    Target::Two(Level::U),
    Target::Two(Level::A),
    Target::Four(Flavour::Plain),
    Target::Four(Flavour::F),
    Target::Four(Flavour::E),
];

pub(crate) const PROFILES: [&str; 8] = [
    "refuse-any-loss",
    "at-least-a-scan",
    // The owner's proposal beside it: the same yardstick asked of the window (ADR 1942).
    "as-shown",
    "only-metadata-loss",
    "keep-everything",
    // `doc/rfc/0007` section 3's own example, made real by the round that built `derive` and
    // `supply` — and the one shipped file that declares a `[tool.…]` block a site references, so
    // it is where the format's guardrails are exercised by something an operator would actually
    // install.
    "derive-attachments",
    // `doc/rfc/0014` section 7, `doc/questions/A706` items 3 and 4: information kept, else stop;
    // presentation discarded and stated — and the second, every loss stated.
    "no-data-loss",
    "state-every-loss",
];

pub(crate) fn profile(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/profiles")
        .join(format!("{name}.toml"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// An operator's file whose packet site keeps the producer's own packet as a file: what the target
/// PDF/A-2b admits through its own qualified row, and what PDF/A-2u, the next target in
/// [`Target::ALL`]'s order, does not (`ATTACHING_NEEDS_A_FLAVOUR`, ISO 19005-2 section 6.8).
pub(crate) const FAILS_AT_TWO_U: &str = "[profile]
name = \"an-operator's-own\"

[site.\"metadata/xmp-packets-well-formed\"]
remedy = \"preserve\"
fresh-packet = true
original = \"attach\"

[site.\"metadata/xmp-packets-well-formed\".target.\"2b\"]
remedy = \"preserve\"
fresh-packet = true
original = \"page\"
";
