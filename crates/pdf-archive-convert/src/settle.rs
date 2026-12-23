//! A conversion's output converted once more, as a source of its own.
//!
//! An appearance this conversion constructs for a widget or an annotation that had none
//! (ISO 19005-2 section 6.3.3, ISO 32000-2 §12.5.5 and §12.7.4.3) is content no pass over the
//! source ever saw: the font it names is not in the survey the font pass embedded from, and the
//! device colour it selects is not in the one the default colour spaces were written for. The
//! output then fails requirements the source *met* (the second verdict's `regressions`,
//! `doc/adr/0947`) or fails, at the appearance's own font, one the source failed elsewhere, and
//! refusing the document over them refuses a file whose every remedy exists.
//!
//! The same is true of two things the first pass writes without having judged them: a face
//! substituted for a font the source did not embed, whose program's `cmap` no row of the source
//! read (ISO 19005-2 section 6.2.11.6), and an object the source's check never enumerated because
//! its cross-reference chain was cut and the reader found it by its own header (ISO 32000-2
//! Table 15's `/Prev`), which the output's fresh table lists. Each shows as a requirement the
//! source met and the output fails, so that is the second condition for the pass
//! (`doc/adr/2795`). Where the source failed the requirement too, at places its check did
//! enumerate, the first pass changes those and the output still fails it at the object the check
//! never reached: a requirement the first pass changed and the output still fails is the third
//! condition (`doc/adr/2803`).
//!
//! The remedy is the one the converter already has: the output, which now holds those
//! appearances as ordinary content, is converted as a source. One extra pass at most (`settling`
//! is cleared for the nested conversion), and it is taken only when the first output would
//! otherwise be refused, so a conversion that stands is not converted twice (`doc/adr/2534`).

use pdf_syntax::Document;

use super::report::Again;
use super::{ArchivePlan, Conversion, Report, hold_the_output_to_the_target, run_pass};
use pdf_transform::Sinks;

/// What the second conversion produced, held to the target against the *source's* verdict.
pub(super) struct Second {
    /// The second conversion's file.
    pub(super) bytes: Vec<u8>,
    /// That file, opened.
    pub(super) output: Document,
    /// The verdict on it, with `regressions` read against the source.
    pub(super) achieved: super::Achieved,
    /// The second conversion's own report, for what it decided and embedded.
    pub(super) conversion: Conversion,
}

/// Converts `first` once more under the same plan, or `None` where it cannot be made to stand.
///
/// `source` is the document the first conversion converted, which `input` judged: the second
/// file's writings are read against it, not against `first` (ADR 5677).
///
/// `None` is not an error: the first conversion's own refusal then stands. A refusal of the
/// nested conversion is dropped for that reason, and nothing is written to `sinks`.
pub(super) fn second_conversion(
    plan: &ArchivePlan,
    source: &Document,
    first: &[u8],
    input: &pdf_archive::Report,
    budget: &pdf_transform::Budget,
) -> Option<Second> {
    let document = Document::open_with_limits(first.to_vec(), budget.limits).ok()?;
    let sinks = pdf_transform::MemorySinks::new();
    let mut report = Report::default();
    let conversion = run_pass(
        plan,
        0,
        std::slice::from_ref(&document),
        &sinks as &dyn Sinks,
        &mut report,
        false,
        budget,
    )
    .ok()?;
    let (_, bytes) = sinks.into_outputs().pop()?;
    let (output, achieved) =
        hold_the_output_to_the_target(source, &bytes, input, plan.target).ok()?;
    Some(Second {
        bytes,
        output,
        achieved,
        conversion,
    })
}

/// Folds what the second conversion did into the first one's report.
///
/// Whatever the second conversion wrote, took away or restated is in the file as surely as what
/// the first did, so every record of it joins the first's (ADR 9595). **Its report is destructured
/// without `..`**, so a record added to [`Conversion`] does not compile until this says what
/// becomes of it.
///
/// The requirements it decided that the first did not are added to `decided`, so the report names
/// each clause that changed something under it, and one both decided counts both passes' places
/// and keeps both decisions; the id of every requirement it decided is kept in
/// [`Conversion::settled`], a row the first pass also held included, so a reader can tell that a
/// second pass ran and what it answered.
///
/// The second conversion runs the first's plan, so a loss it takes under a row naming
/// `append-statement` — a page it photographed for a face only its constructed appearances show —
/// is stated on a page it appends after the first's; [`fold_statement`] makes the report's one
/// statement name both, and the sites the second handed on are the report's `unstated` with the
/// first's.
#[expect(
    clippy::too_many_lines,
    reason = "one line per record of the report, taken apart and joined; the pattern that proves \
              the list whole is one pattern"
)]
pub(super) fn fold(conversion: &mut Conversion, second: Conversion) {
    let Conversion {
        // What was asked, and the source's own verdict and assertions: the first's, which read the
        // source. The output the caller keeps is held to the target by the caller.
        source: _,
        target: _,
        configuration: _,
        fallback: _,
        conformed: _,
        not_checked: _,
        cuts: _,
        achieved: _,
        protection: _,
        past_iso_32000_1: _,
        // One extra pass at most, so the second settled nothing of its own.
        settled: _,
        decided,
        profile,
        recorded,
        statement,
        signatures,
        recovered_structure,
        press_assumed,
        rejected_destination,
        absent_from_the_history,
        removed,
        restated_properties,
        replaced_packets,
        restated_languages,
        described_schemas,
        described_fields,
        moved_information,
        attached,
        kept_attachments,
        appearances,
        unconstructed,
        unmapped_types,
        removed_files,
        removed_unreferenced_resources,
        attachments,
        removed_annotations,
        external_data,
        removed_actions,
        removed_boundaries,
        restated_pages,
        removed_actual_texts,
        runs_written_as_drawn,
        restated_type3_widths,
        undecodable_streams,
        ascii_data_restated,
        damaged_data_restated,
        unshown_programs_removed,
        removed_transfer_functions,
        pages_drawn_twice,
        restated_font_maps,
        shown_annotations,
        proxied_references,
        transcoded_images,
        embedded_cmaps,
        substituted,
        photographed,
        restated,
        departures,
        derived,
        resolved,
        supplied,
        preserved,
        unstated,
    } = second;
    fold_decided(&mut conversion.decided, &mut conversion.settled, decided);
    fold_statement(&mut conversion.statement, statement);
    conversion.recorded = match (conversion.recorded.take(), recorded) {
        (Some(first), Some(second)) => Some(format!("{first}; {second}")),
        (first, second) => first.or(second),
    };
    or_the_second(&mut conversion.profile, profile);
    or_the_second(&mut conversion.signatures, signatures);
    or_the_second(&mut conversion.recovered_structure, recovered_structure);
    or_the_second(&mut conversion.press_assumed, press_assumed);
    or_the_second(&mut conversion.rejected_destination, rejected_destination);

    conversion
        .absent_from_the_history
        .extend(absent_from_the_history);
    conversion.removed.extend(removed);
    conversion.restated_properties.extend(restated_properties);
    conversion.replaced_packets.extend(replaced_packets);
    conversion.restated_languages.extend(restated_languages);
    conversion.described_schemas.extend(described_schemas);
    conversion.described_fields.extend(described_fields);
    conversion.moved_information.extend(moved_information);
    conversion.attached.extend(attached);
    conversion.kept_attachments.extend(kept_attachments);
    conversion.appearances.extend(appearances);
    conversion.removed_files.extend(removed_files);
    conversion
        .removed_unreferenced_resources
        .extend(removed_unreferenced_resources);
    conversion.removed_annotations.extend(removed_annotations);
    conversion.removed_actions.extend(removed_actions);
    conversion.removed_boundaries.extend(removed_boundaries);
    conversion.restated_pages.extend(restated_pages);
    conversion.removed_actual_texts.extend(removed_actual_texts);
    conversion
        .runs_written_as_drawn
        .extend(runs_written_as_drawn);
    conversion
        .restated_type3_widths
        .extend(restated_type3_widths);
    conversion.undecodable_streams.extend(undecodable_streams);
    conversion.ascii_data_restated.extend(ascii_data_restated);
    conversion
        .damaged_data_restated
        .extend(damaged_data_restated);
    conversion
        .unshown_programs_removed
        .extend(unshown_programs_removed);
    conversion
        .removed_transfer_functions
        .extend(removed_transfer_functions);
    conversion.pages_drawn_twice.extend(pages_drawn_twice);
    conversion.restated_font_maps.extend(restated_font_maps);
    conversion.shown_annotations.extend(shown_annotations);
    conversion.proxied_references.extend(proxied_references);
    conversion.transcoded_images.extend(transcoded_images);
    conversion.embedded_cmaps.extend(embedded_cmaps);
    conversion.substituted.extend(substituted);
    conversion.photographed.extend(photographed);
    conversion.restated.extend(restated);
    conversion.derived.extend(derived);
    conversion.resolved.extend(resolved);
    conversion.supplied.extend(supplied);
    conversion.preserved.extend(preserved);
    conversion.unstated.extend(unstated);

    // What a pass finds standing rather than what it did: the second finds what the first left,
    // so only a row the first does not hold is news.
    with_the_news(&mut conversion.unconstructed, unconstructed);
    with_the_news(&mut conversion.unmapped_types, unmapped_types);
    with_the_news(&mut conversion.attachments, attachments);
    with_the_news(&mut conversion.external_data, external_data);
    with_the_news(&mut conversion.departures, departures);
}

/// The first pass's, or the second's where the first had none.
fn or_the_second<T>(first: &mut Option<T>, second: Option<T>) {
    if first.is_none() {
        *first = second;
    }
}

/// `rows` joined to `held`, each row `held` states already left out.
fn with_the_news<T: PartialEq>(held: &mut Vec<T>, rows: Vec<T>) {
    for row in rows {
        if !held.contains(&row) {
            held.push(row);
        }
    }
}

/// The second conversion's statement joined to the first's, so the report's one statement names
/// every page a loss of either pass is stated on (`doc/rfc/0014` section 4, `doc/adr/2640`).
///
/// The second conversion's source is the first's output, which already ends in the first's
/// statement pages, and it appends its own after every page it was given; so the two are one
/// run of pages, the first's entries then the second's. The face stays the first's: the second
/// sets its text in the document's own face only because the first embedded the face it names.
fn fold_statement(
    statement: &mut Option<super::report::StatementPage>,
    second: Option<super::report::StatementPage>,
) {
    let Some(second) = second else {
        return;
    };
    let Some(first) = statement else {
        *statement = Some(second);
        return;
    };
    for site in second.sites {
        if !first.sites.contains(&site) {
            first.sites.push(site);
        }
    }
    first.pages.extend(second.pages);
    first.listed = first.listed.plus(second.listed);
}

/// The second pass's decisions joined to the first's, each requirement once.
///
/// A requirement both passes decided was met at the first pass's places and at the second's, which
/// are places in the first output the source did not have, so its one row counts both. Its two
/// decisions are both kept: either may cost a loss the other does not (ADR 9595).
fn fold_decided(
    decided: &mut Vec<super::Decided>,
    settled: &mut Vec<&'static str>,
    second: Vec<super::Decided>,
) {
    for row in second {
        settled.push(row.requirement);
        if let Some(held) = decided
            .iter_mut()
            .find(|held| held.requirement == row.requirement)
        {
            held.places = held.places.saturating_add(row.places);
            held.changed = held.changed.saturating_add(row.changed);
            held.in_this_file = held.in_this_file.or(row.in_this_file);
            held.again = Some(Again {
                decision: row.decision,
                changed: row.changed,
                objects: row.objects,
            });
            held.tolerated = super::report::Tolerated::fold(held.tolerated.take(), row.tolerated);
            for note in row.noted {
                if !held.noted.contains(&note) {
                    held.noted.push(note);
                }
            }
            continue;
        }
        // Its objects are the first output's, which is the document the second pass read, so they
        // are kept as the second conversion's and not as the source's.
        let again = Again {
            decision: row.decision.clone(),
            changed: row.changed,
            objects: row.objects,
        };
        decided.push(super::Decided {
            objects: Vec::new(),
            again: Some(again),
            ..row
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::Decided;
    use super::super::report::StatementPage;
    use super::*;

    fn decided(places: usize, changed: usize) -> Decided {
        Decided {
            requirement: "fonts/font-programs-embedded",
            citation: String::new(),
            asks: "",
            places,
            decision: super::super::Decision::Refused(super::super::Because::NotBuiltYet("")),
            changed,
            objects: Vec::new(),
            again: None,
            noted: Vec::new(),
            in_this_file: None,
            tolerated: None,
        }
    }

    #[test]
    fn a_requirement_both_passes_decided_counts_both_passes_places() {
        let mut first = vec![decided(1, 1)];
        let mut settled = Vec::new();
        fold_decided(&mut first, &mut settled, vec![decided(2, 2)]);
        assert_eq!(first.len(), 1, "one row for the requirement");
        assert_eq!((first[0].places, first[0].changed), (3, 3));
        assert_eq!(settled, vec!["fonts/font-programs-embedded"]);
    }

    /// ADR 7789: a requirement the second pass fails again carries both passes' tolerances, and
    /// is tolerated wholly only where both passes' places were.
    #[test]
    fn a_requirement_both_passes_decided_folds_both_tolerances() {
        use super::super::report::Tolerated;
        use pdf_archive::tolerance::{DSA_SIGNER, ECDSA_SIGNER};
        let tolerated = |each| Tolerated {
            wholly: true,
            places: 1,
            each: vec![each],
        };
        let mut first = vec![Decided {
            tolerated: Some(tolerated(ECDSA_SIGNER)),
            ..decided(1, 1)
        }];
        let second = Decided {
            tolerated: Some(tolerated(DSA_SIGNER)),
            ..decided(1, 1)
        };
        fold_decided(&mut first, &mut Vec::new(), vec![second]);
        assert_eq!(
            first[0].tolerated,
            Some(Tolerated {
                wholly: true,
                places: 2,
                each: vec![ECDSA_SIGNER, DSA_SIGNER],
            })
        );
        fold_decided(&mut first, &mut Vec::new(), vec![decided(1, 1)]);
        assert_eq!(
            first[0]
                .tolerated
                .as_ref()
                .map(|held| (held.wholly, held.places)),
            Some((false, 2)),
            "a pass whose place carried none leaves the failure tolerated in part"
        );
    }

    /// A report on a PDF/A-2b conversion that decided `rows` and removed `actions` actions.
    fn conversion(rows: Vec<Decided>, actions: usize) -> Conversion {
        let action = super::super::RemovedAction {
            page: None,
            holder: "the document catalog",
            entry: "OpenAction".to_owned(),
            what: "a Launch action".to_owned(),
            by: super::super::Rewrite::ForbiddenActionRemoved,
        };
        Conversion {
            decided: rows,
            removed_actions: vec![action; actions],
            ..Conversion::over(0, pdf_archive::Target::Two(pdf_archive::Level::B))
        }
    }

    /// ADR 9595: a loss the second pass took under a requirement the first answered at no loss is
    /// a loss of this conversion, on the page a person reads and in the JSON.
    #[test]
    fn a_loss_only_the_second_pass_took_is_named() {
        use super::super::{Decision, Loss, Losses, Rewrite};
        let free = Decision::Stated {
            rewrite: Rewrite::RenderingIntent,
            reinterprets: "an entry is restated",
        };
        let costly = Decision::Authorised {
            losses: Losses::one(Loss::TransferFunction),
            rewrite: Rewrite::TransferFunctionRemoved,
        };
        let row = |decision| Decided {
            decision,
            ..decided(1, 1)
        };
        for (one, other) in [(&free, &costly), (&costly, &free)] {
            let mut first = conversion(vec![row(one.clone())], 0);
            fold(&mut first, conversion(vec![row(other.clone())], 0));
            assert_eq!(first.decided.len(), 1, "one row for the requirement");
            assert!(first.losses().contains(Loss::TransferFunction));
            let sentence = Loss::TransferFunction.describe();
            assert!(first.render().contains(sentence), "{}", first.render());
            assert!(first.to_json().render().contains("transfer-function"));
            assert!(first.render().contains("an entry is restated"));
        }
    }

    /// ADR 9595: what the second pass removed is on the first's lists.
    #[test]
    fn what_the_second_pass_removed_is_listed_with_what_the_first_did() {
        let mut first = conversion(Vec::new(), 1);
        fold(&mut first, conversion(Vec::new(), 2));
        assert_eq!(first.removed_actions.len(), 3);
    }

    fn stated(pages: Vec<usize>, face: super::super::report::SetIn) -> StatementPage {
        StatementPage {
            sites: vec!["fonts/font-programs-embedded"],
            pages,
            listed: super::super::report::Listed {
                font_records: 1,
                ..Default::default()
            },
            face,
        }
    }

    #[test]
    fn a_page_the_second_pass_states_is_on_the_one_statement_the_report_names() {
        let ships = super::super::report::SetIn::AFaceThisProgramShips("serif".to_owned());
        let mut first = Some(stated(vec![1], ships.clone()));
        let second = stated(vec![2], super::super::report::SetIn::TheDocumentsOwnFace);
        fold_statement(&mut first, Some(second.clone()));
        assert_eq!(
            first,
            Some(StatementPage {
                pages: vec![1, 2],
                listed: super::super::report::Listed {
                    font_records: 2,
                    ..Default::default()
                },
                ..stated(vec![], ships)
            })
        );
        let mut none = None;
        fold_statement(&mut none, Some(second.clone()));
        assert_eq!(
            none,
            Some(second),
            "the second's statement where the first composed none"
        );
    }
}
