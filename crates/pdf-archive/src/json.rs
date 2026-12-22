//! The report as JSON, for a program: every judgement, its row, its outcome, and the ecosystem's
//! tolerance of each failed place (ADR 7510).
//!
//! # The schema, `pdf-archive-report/1`
//!
//! One object. Its members, in this order:
//!
//! - `schema`: the string `"pdf-archive-report/1"`. A change that removes or renames a member, or
//!   changes what one means, is a new number; adding a member is not.
//! - `target`: the target as [`crate::Target`] displays it, `"PDF/A-2b"` or `"PDF/A-4f"`.
//! - `verdict`: `"conforms"` or `"does-not-conform"`, [`crate::Report::verdict`]'s. A tolerance
//!   never changes it.
//! - `checked`, `about_the_file`: the two counts the text report's second line states.
//! - `judgements`: every requirement that binds the target, in table order, each an object:
//!   - `id`, `citation`, `asks`: [`crate::Judgement`]'s;
//!   - `outcome`: `"met"`, `"failed"`, `"unchecked"`, `"processor"` or `"outside-validation"`;
//!   - `reason`: the reason an `unchecked`, `processor` or `outside-validation` outcome states,
//!     else `null`;
//!   - `places`: for `failed`, the places kept, each `{ "page", "object", "name", "what",
//!     "tolerated" }` — `page` one-based or `null`, `object` `"n g"` or `null`, `name` or `null`,
//!     and `tolerated` `null` or `{ "is": "evidence about the ecosystem, not a reading of the
//!     standard", "tolerated", "argued_in", "evidence": [{ "kind", "says" }] }`, where `kind` is
//!     [`crate::Evidence::kind`]'s word; an empty array for any other outcome;
//!   - `total`: for `failed`, how many places in all, which exceeds the length of `places` where
//!     the list is a prefix; else `null`;
//!   - `tolerated`: [`crate::Judgement::tolerated`];
//!   - `amended_by`: `null` or `{ "issue", "standard", "change" }`;
//!   - `clarified_by`: `null` or `{ "note", "item", "parts", "change" }`;
//!   - `noted`: `[{ "issue", "says" }]`, `issue` `null` where the note is about no erratum;
//!   - `withdrawn`: [`crate::Judgement::withdrawn`].
//! - `cuts`: where the reading stopped at a bound, each `{ "bound", "at", "spent", "limit",
//!   "not_read" }`.
//!
//! # Why written here rather than by a serialisation crate
//!
//! The argument `pdf-transform`'s `json` module makes, and this module repeats rather than depends
//! on: the shape is fixed, written and never parsed, and what is hard about it is RFC 8259 section
//! 7's escaping, which is a few lines. `pdf-transform` is a crate above this one in its library
//! (`pdf-archive` is its dev-dependency, ADR 5725), so taking its module would turn that arrow
//! round. ADR 7510 prices the copy.

use core::fmt::Write as _;

use crate::finding::Finding;
use crate::report::{Judgement, Outcome, Report, Verdict};
use crate::tolerance::Tolerance;

/// The schema's name and version, the report's first member.
pub const SCHEMA: &str = "pdf-archive-report/1";

/// What a tolerance says it is, in every place it is written.
pub const TOLERANCE_IS: &str = "evidence about the ecosystem, not a reading of the standard";

/// One JSON value, as far as this report needs one.
enum Json {
    Null,
    Bool(bool),
    Count(u64),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
}

impl Json {
    fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// A count, which no report holds past `u64::MAX`; saturating says so rather than wrapping.
    fn count(count: usize) -> Self {
        Self::Count(u64::try_from(count).unwrap_or(u64::MAX))
    }

    fn optional(text: Option<String>) -> Self {
        text.map_or(Self::Null, Self::Text)
    }

    fn write(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Self::Count(value) => {
                let _ = write!(out, "{value}");
            }
            Self::Text(text) => string(out, text),
            Self::Array(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Self::Object(members) => {
                out.push('{');
                for (index, (name, value)) in members.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    string(out, name);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// RFC 8259 section 7: a string between quotation marks, with the quotation mark, the reverse
/// solidus and every control character below U+0020 escaped. A finding's sentence can carry a
/// document's own text, so any of them may arrive.
fn string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

impl Report {
    /// The report as JSON in schema [`SCHEMA`], for a program; [`Report::render`] is the same
    /// report for a person, and a test holds the two to agreeing.
    #[must_use]
    pub fn to_json(&self) -> String {
        let verdict = match self.verdict() {
            Verdict::Conforms => "conforms",
            Verdict::Fails => "does-not-conform",
        };
        let report = Json::Object(vec![
            ("schema", Json::text(SCHEMA)),
            ("target", Json::text(self.target.to_string())),
            ("verdict", Json::text(verdict)),
            ("checked", Json::count(self.checked())),
            ("about_the_file", Json::count(self.about_the_file())),
            (
                "judgements",
                Json::Array(self.judgements.iter().map(judgement).collect()),
            ),
            ("cuts", Json::Array(self.cuts.iter().map(cut).collect())),
        ]);
        let mut out = String::new();
        report.write(&mut out);
        out
    }
}

fn judgement(judgement: &Judgement) -> Json {
    let (outcome, reason, places, total) = match &judgement.outcome {
        Outcome::Met => ("met", None, Vec::new(), Json::Null),
        Outcome::Failed { places, total } => (
            "failed",
            None,
            places.iter().map(place).collect(),
            Json::count(*total),
        ),
        Outcome::Unchecked(why) => ("unchecked", Some(*why), Vec::new(), Json::Null),
        Outcome::Processor(why) => ("processor", Some(*why), Vec::new(), Json::Null),
        Outcome::OutsideValidation(why) => {
            ("outside-validation", Some(*why), Vec::new(), Json::Null)
        }
    };
    let amended_by = judgement.amended_by.map_or(Json::Null, |erratum| {
        Json::Object(vec![
            ("issue", Json::Count(u64::from(erratum.issue))),
            ("standard", Json::text(erratum.standard)),
            ("change", Json::text(erratum.change)),
        ])
    });
    let clarified_by = judgement.clarified_by.map_or(Json::Null, |clarification| {
        Json::Object(vec![
            ("note", Json::text(clarification.note)),
            ("item", Json::text(clarification.item)),
            ("parts", Json::text(clarification.parts)),
            ("change", Json::text(clarification.change)),
        ])
    });
    let noted = judgement
        .noted
        .iter()
        .map(|note| {
            Json::Object(vec![
                (
                    "issue",
                    note.issue
                        .map_or(Json::Null, |issue| Json::Count(u64::from(issue))),
                ),
                ("says", Json::text(note.says)),
            ])
        })
        .collect();
    Json::Object(vec![
        ("id", Json::text(judgement.id)),
        ("citation", Json::text(judgement.citation.clone())),
        ("asks", Json::text(judgement.asks)),
        ("outcome", Json::text(outcome)),
        ("reason", Json::optional(reason.map(str::to_owned))),
        ("places", Json::Array(places)),
        ("total", total),
        ("tolerated", Json::Bool(judgement.tolerated())),
        ("amended_by", amended_by),
        ("clarified_by", clarified_by),
        ("noted", Json::Array(noted)),
        ("withdrawn", Json::count(judgement.withdrawn)),
    ])
}

fn place(finding: &Finding) -> Json {
    // One-based, as the text report counts pages, because both are read beside a viewer.
    let page = finding
        .place
        .page
        .map_or(Json::Null, |page| Json::count(page.saturating_add(1)));
    let object = Json::optional(
        finding
            .place
            .object
            .map(|object| format!("{} {}", object.number, object.generation)),
    );
    Json::Object(vec![
        ("page", page),
        ("object", object),
        ("name", Json::optional(finding.place.name.clone())),
        ("what", Json::text(finding.what.clone())),
        (
            "tolerated",
            finding.tolerated.as_ref().map_or(Json::Null, tolerance),
        ),
    ])
}

fn tolerance(tolerance: &Tolerance) -> Json {
    let evidence = tolerance
        .evidence
        .iter()
        .map(|evidence| {
            Json::Object(vec![
                ("kind", Json::text(evidence.kind())),
                ("says", Json::text(evidence.says())),
            ])
        })
        .collect();
    Json::Object(vec![
        ("is", Json::text(TOLERANCE_IS)),
        ("tolerated", Json::text(tolerance.tolerated)),
        ("argued_in", Json::text(tolerance.argued_in)),
        ("evidence", Json::Array(evidence)),
    ])
}

fn cut(cut: &pdf_syntax::Cut) -> Json {
    Json::Object(vec![
        ("bound", Json::text(cut.bound.name)),
        ("at", Json::text(crate::report::cut_site(cut))),
        ("spent", Json::Count(cut.spent)),
        ("limit", Json::Count(cut.limit)),
        ("not_read", Json::text(cut.bound.not_read)),
    ])
}
