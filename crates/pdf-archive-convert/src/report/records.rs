//! What the report names object by object: where each rewrite was written, and every list of
//! what went, was restated or was described.
//!
//! The sentence a decision carries says the report names these, and what is gone leaves nothing in
//! the output to find it by, so the page a person reads carries them as `--json` does (ADR 9594).

use std::fmt::Write as _;

use pdf_syntax::object::ObjectId;
use pdf_transform::json::Value;

use super::{Conversion, Decided};
use crate::external::ExternalData;

/// How many object numbers one line of the printed report holds; the JSON holds every one.
const NUMBERS_SAID: usize = 32;

/// How many characters of a value the file states one line of the printed report holds; the JSON
/// holds the whole of it.
const CHARACTERS_SAID: usize = 240;

/// The objects as JSON, each `number generation`.
pub(super) fn objects_json(objects: &[ObjectId]) -> Value {
    Value::Array(objects.iter().map(|id| Value::text(spelled(*id))).collect())
}

/// An object as the report writes one.
fn spelled(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

/// The objects as one clause, [`NUMBERS_SAID`] of them at most and the rest counted.
fn listed(objects: &[ObjectId]) -> String {
    let said: Vec<String> = objects
        .iter()
        .take(NUMBERS_SAID)
        .map(|id| spelled(*id))
        .collect();
    let mut clause = format!("in object(s) {}", said.join(", "));
    if let Some(more) = objects
        .len()
        .checked_sub(NUMBERS_SAID)
        .filter(|more| *more > 0)
    {
        let _ = write!(clause, " and {more} more, which the JSON report names");
    }
    clause
}

/// A value the file states, [`CHARACTERS_SAID`] of its characters at most.
fn short(value: &str) -> String {
    match value.char_indices().nth(CHARACTERS_SAID) {
        Some((end, _)) => format!(
            "{}\u{2026} ({} characters, whole in the JSON report)",
            value.get(..end).unwrap_or(value),
            value.chars().count()
        ),
        None => value.to_owned(),
    }
}

/// A rectangle as a file writes one.
fn rectangle<T: std::fmt::Display>(sides: &[T; 4]) -> String {
    let [left, bottom, right, top] = sides;
    format!("[{left} {bottom} {right} {top}]")
}

/// The heading and the rows of one list, where it holds any.
fn list<T>(out: &mut String, rows: &[T], heading: &str, row: impl Fn(&T) -> String) {
    if rows.is_empty() {
        return;
    }
    let _ = writeln!(out, "  {} {heading}:", rows.len());
    for each in rows {
        let _ = writeln!(out, "      {}", row(each));
    }
}

/// Each name with its value type, as one clause.
fn typed(names: &[(String, String)]) -> String {
    names
        .iter()
        .map(|(name, kind)| format!("{name} ({kind})"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Decided {
    /// The objects the rewrite was written in, and what the second conversion decided where one
    /// answered this requirement again.
    pub(super) fn render_where(&self, out: &mut String) {
        if !self.objects.is_empty() {
            let _ = writeln!(out, "      {}", listed(&self.objects));
        }
        let Some(again) = &self.again else {
            return;
        };
        if again.decision != self.decision {
            let _ = writeln!(
                out,
                "      and in the second conversion: {}",
                super::describe(&again.decision, again.changed, false)
            );
        }
        if !again.objects.is_empty() {
            let _ = writeln!(
                out,
                "      the second conversion, {} of the output it read",
                listed(&again.objects)
            );
        }
    }
}

impl Conversion {
    /// Every list the rest of the page a person reads does not carry.
    ///
    /// **Destructured without `..`**, so a list added to [`Conversion`] does not compile until it
    /// is printed here or named among the ones printed elsewhere (ADR 9594).
    #[expect(
        clippy::too_many_lines,
        reason = "one block per list, each with its own sentence; the report is a list a reader \
                  goes down, and the pattern that proves it whole is one pattern"
    )]
    pub(super) fn render_records(&self, out: &mut String) {
        let Self {
            restated_properties,
            replaced_packets,
            restated_languages,
            described_schemas,
            described_fields,
            moved_information,
            attached,
            kept_attachments,
            external_data,
            removed_actions,
            removed_boundaries,
            restated_pages,
            removed_actual_texts,
            removed_transfer_functions,
            pages_drawn_twice,
            restated_font_maps,
            resolved,
            // Printed by `render`.
            target: _,
            fallback: _,
            conformed: _,
            decided: _,
            not_checked: _,
            cuts: _,
            achieved: _,
            profile: _,
            recorded: _,
            past_iso_32000_1: _,
            signatures: _,
            protection: _,
            recovered_structure: _,
            document_as_pictures: _,
            redrawn: _,
            press_assumed: _,
            rejected_destination: _,
            absent_from_the_history: _,
            settled: _,
            // Printed by `render_what_was_written`.
            removed: _,
            appearances: _,
            unconstructed: _,
            unmapped_types: _,
            removed_files: _,
            removed_unreferenced_resources: _,
            undecodable_profiles: _,
            attachments: _,
            collection: _,
            carried_transfers: _,
            form_data: _,
            removed_annotations: _,
            runs_written_as_drawn: _,
            restated_type3_widths: _,
            undecodable_streams: _,
            ascii_data_restated: _,
            within_the_limits: _,
            inks_renamed: _,
            damaged_data_restated: _,
            text_strings_restated: _,
            unshown_programs_removed: _,
            shown_annotations: _,
            proxied_references: _,
            transcoded_images: _,
            embedded_cmaps: _,
            substituted: _,
            unknown_characters: _,
            enveloped: _,
            opened_by_line: _,
            photographed: _,
            restated: _,
            // Printed by `render_departures` and `render_configured`.
            departures: _,
            derived: _,
            supplied: _,
            preserved: _,
            statement: _,
            unstated: _,
            tried: _,
            pictures_not_weighed: _,
            // What finding the answer cost, and nothing the archive holds.
            decisions: _,
            drawings: _,
            // The face that ran the conversion says both itself: which source it was given, and
            // which configuration it read.
            source: _,
            configuration: _,
        } = self;
        list(
            out,
            removed_actions,
            "action(s) or action entries removed",
            |it| {
                let page = it.page.map_or_else(String::new, |page| {
                    format!(" on page {}", page.saturating_add(1))
                });
                format!(
                    "{}, which {}{page} named under {}",
                    it.what, it.holder, it.entry
                )
            },
        );
        list(
            out,
            removed_boundaries,
            "page boundary entries removed, or computed anew because the one they default to went",
            |it| {
                format!(
                    "page {}: {} {}, {} before and {} after",
                    it.page,
                    it.entry,
                    if it.removed { "removed" } else { "defaulted" },
                    rectangle(&it.was),
                    rectangle(&it.now)
                )
            },
        );
        list(
            out,
            restated_pages,
            "page(s) restated in larger units",
            |it| {
                let boxes: Vec<String> = it
                    .boxes
                    .iter()
                    .map(|(entry, was, now)| {
                        format!("{entry} {} is {}", rectangle(was), rectangle(now))
                    })
                    .collect();
                format!(
                    "page {}: UserUnit {} is {}, every length divided by {}; {}",
                    it.page,
                    it.user_unit_was,
                    it.user_unit_now,
                    it.factor,
                    boxes.join(", ")
                )
            },
        );
        list(
            out,
            removed_actual_texts,
            "ActualText entries holding a Private Use character removed",
            |it| {
                format!(
                    "in object {} {}, which held {}",
                    it.object,
                    it.generation,
                    short(&it.value)
                )
            },
        );
        list(
            out,
            removed_transfer_functions,
            "transfer function(s) other than the identity removed",
            |it| format!("in object {}: {}", spelled(it.state), short(&it.statement)),
        );
        list(
            out,
            pages_drawn_twice,
            "page(s) drawn with a removed transfer function and without it",
            crate::PageDrawnTwice::sentence,
        );
        list(
            out,
            restated_font_maps,
            "font map entries restated as this viewer read them",
            Clone::clone,
        );
        list(
            out,
            restated_languages,
            "Lang entries that were no language identifier restated",
            |it| {
                let now = if it.now.is_empty() {
                    "the empty identifier, an unknown language"
                } else {
                    it.now.as_str()
                };
                let kept = if it.undefined_bytes > 0 {
                    format!(
                        ", the producer's own tag without {} byte(s) ISO 32000-2 Table D.3 leaves \
                         undefined",
                        it.undefined_bytes
                    )
                } else {
                    String::new()
                };
                format!("{}: {:?} is now {now}{kept}", it.place, it.stated)
            },
        );
        list(
            out,
            restated_properties,
            "metadata propert(ies) restated, nothing of any lost",
            |it| {
                format!(
                    "{} in {} held {} \u{2014} {}",
                    it.spelled, it.name.namespace, it.stated, it.because
                )
            },
        );
        list(
            out,
            replaced_packets,
            "metadata packet(s) replaced by one this conversion composed",
            |it| {
                format!(
                    "the metadata stream in object {}{}, because {}",
                    spelled(it.at),
                    if it.catalogs {
                        ", the document's own"
                    } else {
                        ""
                    },
                    it.because
                )
            },
        );
        list(
            out,
            moved_information,
            "document information entries, each with where it went",
            |it| {
                let property = it
                    .property
                    .as_ref()
                    .map_or_else(String::new, |property| format!(", as {property}"));
                format!("{}: {}{property}", it.key, it.fate)
            },
        );
        list(
            out,
            described_schemas,
            "extension schema(s) described by this conversion",
            |it| {
                let mut row = format!(
                    "{} (prefix {}), its properties {}",
                    it.namespace,
                    it.prefix,
                    typed(&it.properties)
                );
                for named in &it.types {
                    let _ = write!(
                        row,
                        "; the value type {} in {}, its fields {}",
                        named.name,
                        named.namespace,
                        typed(&named.fields)
                    );
                }
                row
            },
        );
        list(
            out,
            described_fields,
            "structure field(s) described by this conversion",
            |it| {
                format!(
                    "{} ({}) of the value type {} in {}, described {} as {:?}",
                    it.name,
                    it.value_type,
                    it.type_name,
                    it.namespace,
                    if it.supplied {
                        "in the operator's words"
                    } else {
                        "by one fixed sentence"
                    },
                    it.description
                )
            },
        );
        list(out, attached, "file(s) attached by this conversion", |it| {
            let dated = it
                .date_note
                .as_ref()
                .map_or_else(String::new, |note| format!(", {note}"));
            format!(
                "{}: {}, {} byte(s) of {}, relationship {}, answering {}{dated}",
                it.name, it.description, it.size, it.media_type, it.relationship, it.site
            )
        });
        list(
            out,
            kept_attachments,
            "file(s) filed in the document's EmbeddedFiles tree, the annotation naming each gone",
            |it| {
                format!(
                    "{}, which {} named, answering {}",
                    it.name, it.annotation, it.site
                )
            },
        );
        list(
            out,
            external_data,
            "stream(s) of the source keep their data outside the file",
            |it| {
                let names = match &it.data {
                    ExternalData::Named { shown, .. } => format!("names the file {shown}"),
                    ExternalData::AtUrl(url) => format!("names {url}"),
                    ExternalData::NoneNamed => "names no file".to_owned(),
                    ExternalData::Unreadable => {
                        "states a file specification of neither form".to_owned()
                    }
                };
                format!("object {} {names}", spelled(it.at))
            },
        );
        list(
            out,
            resolved,
            "stream(s) whose data a configured tool was asked for",
            |it| {
                let mut row = format!(
                    "object {}, whose data the document says is {}: {} by the tool {:?} ({}), {} \
                     byte(s), SHA-256 {}, answering {}",
                    it.object,
                    it.names,
                    it.outcome.word(),
                    it.tool,
                    it.program,
                    it.bytes,
                    it.digest,
                    it.site
                );
                if !it.stderr.is_empty() {
                    let _ = write!(row, "\n          the tool said: {}", it.stderr.trim_end());
                }
                row
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Conversion, DerivedOutcome, Resolved};
    use crate::Rewrite;
    use pdf_archive::{Level, MisusedProperty, Target};
    use pdf_syntax::object::ObjectId;

    /// A report on a PDF/A-2b conversion that did nothing but what `with` writes into it.
    fn having(with: impl FnOnce(&mut Conversion)) -> Conversion {
        let mut conversion = Conversion::over(0, Target::Two(Level::B));
        with(&mut conversion);
        conversion
    }

    fn at(number: u32) -> ObjectId {
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// Each list, the conversion holding one row in it, and what a person has to be able to read.
    #[expect(
        clippy::too_many_lines,
        reason = "one entry per list the report carries"
    )]
    fn table() -> Vec<(&'static str, Conversion, Vec<&'static str>)> {
        vec![
            (
                "removed_actions",
                having(|it| {
                    it.removed_actions.push(crate::RemovedAction {
                        page: Some(2),
                        holder: "an annotation",
                        entry: "AA /U".to_owned(),
                        what: "a Launch action".to_owned(),
                        by: Rewrite::ForbiddenActionRemoved,
                    });
                }),
                vec!["a Launch action", "AA /U", "an annotation", "page 3"],
            ),
            (
                "removed_boundaries",
                having(|it| {
                    it.removed_boundaries.push(crate::RemovedBoundary {
                        page: 4,
                        entry: "CropBox",
                        removed: true,
                        was: [0.0, 0.0, 2.0, 2.0],
                        now: [0.0, 0.0, 612.0, 792.0],
                    });
                }),
                vec!["page 4", "CropBox", "[0 0 2 2]", "[0 0 612 792]"],
            ),
            (
                "restated_pages",
                having(|it| {
                    it.restated_pages.push(crate::RestatedPage {
                        page: 5,
                        factor: 2.0,
                        user_unit_was: 1.0,
                        user_unit_now: 2.5,
                        boxes: vec![(
                            "MediaBox",
                            [0.0, 0.0, 20000.0, 9.0],
                            [0.0, 0.0, 10000.0, 4.5],
                        )],
                    });
                }),
                vec![
                    "page 5",
                    "2.5",
                    "MediaBox",
                    "[0 0 20000 9]",
                    "[0 0 10000 4.5]",
                ],
            ),
            (
                "removed_actual_texts",
                having(|it| {
                    it.removed_actual_texts.push(crate::RemovedActualText {
                        object: 61,
                        generation: 0,
                        value: "U+F0B7".to_owned(),
                    });
                }),
                vec!["61 0", "U+F0B7"],
            ),
            (
                "removed_transfer_functions",
                having(|it| {
                    it.removed_transfer_functions
                        .push(crate::RemovedTransferFunction {
                            requirement: "graphics/no-transfer-functions",
                            state: at(62),
                            statement: "/TR 8 0 R".to_owned(),
                        });
                }),
                vec!["62 0", "/TR 8 0 R"],
            ),
            (
                "pages_drawn_twice",
                having(|it| {
                    it.pages_drawn_twice.push(crate::PageDrawnTwice {
                        page: 7,
                        found: crate::WithoutTheFunction::Changed {
                            pixels: 3600,
                            of: 40_000,
                        },
                    });
                }),
                vec!["page 7 changes in 3600 of 40000 pixels"],
            ),
            (
                "restated_languages",
                having(|it| {
                    it.restated_languages
                        .push(crate::languages::RestatedLanguage {
                            place: "the catalog".to_owned(),
                            stated: "x_y".to_owned(),
                            now: String::new(),
                            undefined_bytes: 0,
                            class: crate::languages::Class::Catalog,
                            stream: None,
                        });
                }),
                vec!["the catalog", "x_y", "unknown"],
            ),
            (
                "restated_font_maps",
                having(|it| it.restated_font_maps.push("F1, code 65 dropped".to_owned())),
                vec!["F1, code 65 dropped"],
            ),
            (
                "described_schemas",
                having(|it| {
                    it.described_schemas.push(crate::prepare::DescribedSchema {
                        namespace: "http://example.org/ns/".to_owned(),
                        prefix: "ex".to_owned(),
                        properties: vec![("Shelf".to_owned(), "Text".to_owned())],
                        types: Vec::new(),
                    });
                }),
                vec!["http://example.org/ns/", "ex", "Shelf"],
            ),
            (
                "described_fields",
                having(|it| {
                    it.described_fields.push(crate::prepare::DescribedField {
                        type_name: "Crate".to_owned(),
                        namespace: "http://example.org/crate/".to_owned(),
                        name: "weight".to_owned(),
                        value_type: "Real".to_owned(),
                        description: "how heavy it is".to_owned(),
                        supplied: true,
                    });
                }),
                vec![
                    "Crate",
                    "http://example.org/crate/",
                    "weight",
                    "how heavy it is",
                ],
            ),
            (
                "attached",
                having(|it| {
                    it.attached.push(crate::AttachedFile {
                        site: "file-structure/not-encrypted",
                        name: "original.pdf".to_owned(),
                        description: "the signed original".to_owned(),
                        size: 4321,
                        media_type: "application/pdf",
                        relationship: "Source",
                        dated_by_the_file_system: Some("2026-01-02T03:04:05Z".to_owned()),
                        date_note: Some("dated 2026-01-02T03:04:05Z, so and so".to_owned()),
                    });
                }),
                vec![
                    "original.pdf",
                    "the signed original",
                    "4321",
                    "Source",
                    "dated 2026-01-02T03:04:05Z, so and so",
                ],
            ),
            (
                "kept_attachments",
                having(|it| {
                    it.kept_attachments.push(crate::KeptAttachment {
                        site: "annotations/subtype",
                        name: "ledger.csv".to_owned(),
                        annotation: "a FileAttachment annotation on page 7".to_owned(),
                    });
                }),
                vec!["ledger.csv", "a FileAttachment annotation on page 7"],
            ),
            (
                "resolved",
                having(|it| {
                    it.resolved.push(Resolved {
                        site: "file-structure/no-external-stream-data",
                        names: "scan.jpg".to_owned(),
                        object: "9 0".to_owned(),
                        tool: "fetch".to_owned(),
                        program: "/usr/bin/fetch".to_owned(),
                        bytes: 77,
                        digest: "ab12".to_owned(),
                        stderr: String::new(),
                        outcome: DerivedOutcome::Attached,
                    });
                }),
                vec!["scan.jpg", "9 0", "fetch", "/usr/bin/fetch", "77", "ab12"],
            ),
            (
                "restated_properties",
                having(|it| {
                    it.restated_properties.push(MisusedProperty {
                        name: pdf_model::xmp::Name {
                            namespace: "http://purl.org/dc/elements/1.1/".to_owned(),
                            local: "creator".to_owned(),
                        },
                        spelled: "dc:creator".to_owned(),
                        stated: "Bag of one".to_owned(),
                        because: "it is a Seq".to_owned(),
                    });
                }),
                vec!["dc:creator", "Bag of one", "it is a Seq"],
            ),
            (
                "replaced_packets",
                having(|it| {
                    it.replaced_packets.push(crate::prepare::ReplacedPacket {
                        at: at(63),
                        catalogs: true,
                        because: "two rdf:RDF elements".to_owned(),
                        removed: None,
                        omitted: Vec::new(),
                    });
                }),
                vec!["63 0", "two rdf:RDF elements"],
            ),
            (
                "moved_information",
                having(|it| {
                    it.moved_information.push(crate::prepare::MovedEntry {
                        key: "Keywords".to_owned(),
                        property: Some("pdf:Keywords".to_owned()),
                        fate: "written into the packet",
                        removed: None,
                        left_off: None,
                    });
                }),
                vec!["Keywords", "pdf:Keywords", "written into the packet"],
            ),
            (
                "external_data",
                having(|it| {
                    it.external_data.push(crate::ExternalStream {
                        at: at(64),
                        data: crate::ExternalData::AtUrl("http://example.org/a.jpg".to_owned()),
                    });
                }),
                vec!["64 0", "http://example.org/a.jpg"],
            ),
        ]
    }

    /// Every list of what went or was restated is named on the page a person reads, not only in
    /// the JSON (ADR 9594).
    #[test]
    fn every_list_the_report_carries_is_printed() {
        let mut unsaid = Vec::new();
        for (list, conversion, wanted) in table() {
            let text = conversion.render();
            for words in wanted {
                if !text.contains(words) {
                    unsaid.push(format!("{list}: {words}"));
                }
            }
        }
        assert!(unsaid.is_empty(), "never printed: {unsaid:#?}");
    }
}
