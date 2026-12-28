//! The job's report as one JSON object: RFC 0017 section 4.2's `--report json`, whose schema is
//! ADR 4711's.
//!
//! The text report is a person's; this is a program's, so every fact the text says in a sentence
//! is here as a field with a type — the printer, the route, the resolution, the pages, the bytes
//! predicted and sent against the budget, every loss, restriction and page note, and every
//! fallback region with its page, rectangle, construct and cost — and the text's lines come last,
//! whole, so that nothing the text says is missing from the object.

use serde_json::{Value, json};

use super::{PrintJob, Stage, Treatment};
use crate::confined::policy::state_bytes;

/// The schema's name and version: the first field of every object, changed whenever a field
/// changes meaning or goes (ADR 4711 point 4).
pub const REPORT_SCHEMA: &str = "quorra-print-report/1";

impl PrintJob {
    /// The job's report as one JSON object of ADR 4711's schema, as far as the job has got.
    #[must_use]
    pub fn report_json(&self) -> Value {
        // A job held in a confined worker reports what the worker's job wrote (ADR 5254), and what
        // became of the job as this process holds it (ADR 10687).
        if let Some(carried) = &self.carried
            && let Some(report) = carried.report.as_object()
        {
            let mut report = report.clone();
            for (field, held) in [
                ("status", json!(self.status().code())),
                ("stage", json!(stage_name(self.stage))),
                (
                    "stopped",
                    json!(self.stop.as_ref().map(|stop| stop.why.as_str())),
                ),
                ("lines", json!(self.record.lines)),
            ] {
                report.insert(field.to_owned(), held);
            }
            let handed = match carried.worker.sent() {
                Some(sent) => {
                    report.insert("printer".to_owned(), json!(sent.printer));
                    Some(sent.bytes)
                }
                None => carried.package.as_ref().map(Vec::len),
            };
            state_bytes(
                &mut report,
                handed.filter(|_| self.stage == Stage::Delivered),
            );
            return Value::Object(report);
        }
        let record = &self.record;
        let sent = (self.stage == Stage::Delivered)
            .then_some(record.package_bytes)
            .flatten();
        let mut report = json!({
            "schema": REPORT_SCHEMA,
            "status": self.status().code(),
            "stage": stage_name(self.stage),
            "stopped": self.stop.as_ref().map(|stop| stop.why.as_str()),
            "printer": record.printer,
            "route": self.settings.route.word(),
            "dpi": record.dpi.map(|(value, from)| json!({ "value": value, "from": from })),
            "pages": record.pages.map(|(selected, of)| json!({ "selected": selected, "of": of })),
            "bytes": {
                "predicted": record.package_bytes,
                "sent": sent,
                "max_spool": self.settings.max_spool().get(),
            },
            "losses": record.losses.iter().map(|loss| json!({
                "page": loss.page.saturating_add(1),
                "sentence": loss.sentence,
            })).collect::<Vec<_>>(),
            "restrictions": record.restrictions.iter().map(|restriction| json!({
                "note": restriction.note,
                "treatment": treatment_name(restriction.treatment),
            })).collect::<Vec<_>>(),
            "notes": record.notes.iter().map(|(page, sentence)| json!({
                "page": page.saturating_add(1),
                "sentence": sentence,
            })).collect::<Vec<_>>(),
            "fallbacks": record.fallbacks.iter().map(|fallback| json!({
                "page": fallback.page.saturating_add(1),
                "whole_page": fallback.whole_page,
                "rect": [
                    fallback.rect.min.x,
                    fallback.rect.min.y,
                    fallback.rect.max.x,
                    fallback.rect.max.y,
                ],
                "construct": construct_name(fallback.construct),
                "row": fallback.construct.row(),
                "pixels": fallback.pixels,
                "bytes": fallback.bytes,
                "bands": fallback.bands,
            })).collect::<Vec<_>>(),
            "lines": record.lines,
        });
        if let Some(why) = &record.incomplete
            && let Some(object) = report.as_object_mut()
        {
            // Why the empty lists above are not "none": the job's worker did not report them.
            object.insert("incomplete".to_owned(), json!(why));
        }
        report
    }
}

/// A stage by the name the schema gives it.
fn stage_name(stage: Stage) -> &'static str {
    match stage {
        Stage::Opened => "opened",
        Stage::Chosen => "chosen",
        Stage::Asking => "asking",
        Stage::Ready => "ready",
        Stage::Delivered => "delivered",
        Stage::Stopped => "stopped",
    }
}

/// A treatment by the name the schema gives it.
fn treatment_name(treatment: Treatment) -> &'static str {
    match treatment {
        Treatment::Warned => "warned",
        Treatment::Asked => "asked",
        Treatment::Refused => "refused",
    }
}

/// A construct's stable name: its variant's, in snake case (`BlendMode` is `blend_mode`). The
/// enum is `print-job`'s and `#[non_exhaustive]`, so a match here would need a wildcard that names
/// a new row wrongly without a word; its `Debug` name is the one spelling that follows every row as
/// it is added (ADR 4711 point 3). The row's sentence is beside it as `row`.
fn construct_name(construct: print_job::xps::Construct) -> String {
    let mut name = String::new();
    for character in format!("{construct:?}").chars() {
        if character.is_ascii_uppercase() {
            if !name.is_empty() {
                name.push('_');
            }
            name.push(character.to_ascii_lowercase());
        } else {
            name.push(character);
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::construct_name;
    use print_job::xps::Construct;

    #[test]
    fn a_constructs_name_is_its_variant_in_snake_case() {
        assert_eq!(construct_name(Construct::BlendMode), "blend_mode");
        assert_eq!(construct_name(Construct::Shading), "shading");
        assert_eq!(
            construct_name(Construct::AlphaIsShapeClipped),
            "alpha_is_shape_clipped"
        );
    }
}
