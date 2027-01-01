//! The pages a conversion adds or edits to carry what its target would otherwise lose: the
//! preserved packet and annotation appearances, the statement of what a conversion removed, the
//! attached files laid out as text, and the producer's marks relocated onto the page they were on.
//!
//! These are one family because they are the constructions `CLAUDE.md`'s authoring amendments
//! place on the near side — a page composed solely of content the document already holds, and a
//! producer's own marks written onto a page the producer wrote — and they share what makes those
//! constructions safe: every mark on such a page is read out of the file or is the fixed
//! vocabulary naming a requirement and a loss, and every page laid out is bounded before any is.

use super::super::ArchivePlan;
use super::super::decision::{Because, Cause, Loss, Losses};
use super::super::every_page::EveryPage;
use super::super::fonts::Substitutes;
use super::super::preserve::{self, Composed};
use super::super::report::{Preserved, SetIn};
use super::super::sites;
use super::super::statement;
use super::super::tagged;
use super::super::to_unicode::unknown::UnknownByRow;
use super::{
    ATTACHMENT_REQUIREMENTS, Cleaned, ForbiddenAnnotations, Fresh, NOT_A_PACKET, NOT_ASKED_FOR,
    PACKET_REQUIREMENTS, RemovedAnnotation, SCHEMA_REQUIREMENT, Spare,
};
use pdf_archive::MisusedProperty;
use pdf_archive::Target;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// How many removed properties the `xmpMM:History` entry names before it stops listing them.
///
/// A bound rather than a reading (principle 3): a packet may state hundreds of properties and the
/// provenance entry is prose. The conversion report names every one of them whatever this is.
const MOST_NAMED: usize = 16;

/// The pages a configured `preserve` remedy appends, or why none are.
///
/// **Nothing is composed for a conversion that asked for none** — `doc/adr/0947`'s first rule
/// applied to a remedy — so a caller naming no preservation never loads a font or measures a page.
///
/// Two sites reach a page, and they are the two kinds of content `preserve` knows:
///
/// - ISO 19005-2 section 6.6.2.3.1's removal is about to edit a packet, so the packet **as the
///   producer wrote it** is appended: the whole packet rather than the properties alone, because a
///   value cut down to what a report can print is not the value, and because the packet is what
///   `doc/rfc/0007` section 2 names — *instead of losing metadata it could be appended or prefixed
///   as an extra page*;
/// - either section 6.3.1 row's removal is about to take an annotation off a page, so its **normal
///   appearance** is appended: the form `XObject` the producer wrote, invoked where §12.5.5 puts
///   it. `doc/adr/1099` is the argument.
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "each argument is one preparation this composition reads and none of them can be \
              bundled without a struct built at exactly one call site; and the body is one \
              sequence per kind of content a page carries, whose order the comments state"
)]
pub(super) fn the_preserved_pages(
    plan: &ArchivePlan,
    document: &Document,
    input: &pdf_archive::Report,
    failed: &BTreeSet<&'static str>,
    relocated_by_default: bool,
    properties: Result<&Cleaned, &Because>,
    fresh: Result<&Fresh, &Because>,
    forbidden: Result<&ForbiddenAnnotations, &Because>,
    flags: &FlagAnswers<'_>,
    embedded: Result<&sites::EmbeddedFiles, &Because>,
    has_output_intent: bool,
    remedies: &super::super::remedies::Remedies,
    recovery: super::super::recovered::Stated<'_>,
    met_at_no_cost: &BTreeSet<&'static str>,
    substitutes: Option<&Substitutes>,
    as_drawn: Option<&super::super::as_drawn::Drawn>,
    runs: &[super::super::WrittenRun],
    type3_widths: &[super::super::RestatedType3Width],
    rebuilt: Option<&super::super::parent_tree::Rebuilt>,
    information: &[super::RemovedInformation],
    raised: &[(&'static str, usize)],
    decided: (&[(&'static str, Losses)], &UnknownByRow),
    (spare, unplaced): (&mut Spare, &mut Unplaced),
) -> Result<Composed, Because> {
    let appended = &remedies.appended;
    // The files no page carries, and with them the attached PDFs that stay files.
    let all_told = |mut removed: Vec<super::super::report::AttachmentOutcome>| {
        removed.extend(remedies.attached.outcomes.iter().cloned());
        removed
    };
    let asked = |site: &'static str| {
        plan.preservations
            .iter()
            .any(|preservation| preservation.site == site && preservation.by_page)
            && failed.contains(site)
    };
    // ISO 19005-2 section 6.6.2.1's three rows, whose rewrite replaces a packet rather than
    // editing it: the bytes the producer wrote stop being metadata, so `preserve` keeps them as
    // content. One keep per replaced stream, under the first of the three sites the operator
    // answered and this document failed, because one page of bytes cannot be split between rows
    // that all named the same stream.
    let replaced_sites: Vec<&'static str> = PACKET_REQUIREMENTS
        .into_iter()
        .filter(|site| asked(site))
        .collect();
    let replaced_site = replaced_sites.first().copied();
    // **A packet no page can lay out takes the row's second step** (`doc/adr/2678`), the
    // embedded-file rows' mechanism (`doc/adr/2536`): with `discard` or `append-statement` it is
    // removed and named for itself, and every other packet is still laid out.
    let packet_row = replaced_site.and_then(|site| {
        plan.preservations
            .iter()
            .find(|preservation| preservation.site == site)
    });
    let discard_packets = packet_row.is_some_and(|preservation| {
        preservation.no_page_carries == super::super::RemedyKind::Discard
    });
    let mut removed_packets: Vec<super::RemovedPacket> = Vec::new();
    let mut omitted_characters: Vec<super::OmittedCharacter> = Vec::new();
    let replaced = match replaced_site {
        // The replacement is what makes the file conform and the page is what keeps what it
        // replaces, so a document whose packets cannot be replaced gets neither — the property
        // site's own construction, for its reason.
        Some(site) => {
            let fresh = fresh.map_err(Clone::clone)?;
            let mut packets: Vec<(ObjectId, std::sync::Arc<[u8]>)> = Vec::new();
            for at in fresh.packets.keys() {
                let Object::Stream(stream) = document.get(*at) else {
                    return Err(Because::NotBuiltYet(NOT_A_PACKET));
                };
                // The one place a preservation gives up rather than refusing the conversion:
                // there are no bytes to lay out, so there is nothing this page could carry, and
                // the stream is replaced with nothing preserved. Named in the report all the
                // same, because the replacement itself is reported per stream.
                let Some(bytes) = document.decoded_stream_data(&stream) else {
                    continue;
                };
                // The test is the page's own: `preserve` lays a packet out as UTF-8 text and
                // refuses `NOT_TEXT` on anything else, so exactly what it would refuse is handed on.
                if discard_packets && std::str::from_utf8(&bytes).is_err() {
                    removed_packets.push(super::RemovedPacket {
                        site,
                        at: *at,
                        length: stream.data.len(),
                        filters: filters_stated(document, &stream.dict),
                        because: super::metadata::PACKET_NOT_TEXT,
                        stated_on: None,
                    });
                    continue;
                }
                // **The same step, one character at a time** (`doc/adr/2682`, `A778`): a C0
                // control character has no glyph for the page to set, so the step that removes a
                // packet no page can lay out leaves just that character off the page and names it,
                // and the rest of the packet is laid out as the producer wrote it. Without the
                // step the character keeps the face search's refusal, `NO_FACE`.
                if discard_packets && let Ok(text) = std::str::from_utf8(&bytes) {
                    let (kept, omitted) = super::metadata::without_controls(site, *at, text);
                    if !omitted.is_empty() {
                        omitted_characters.extend(omitted);
                        packets.push((*at, kept.into_bytes().into()));
                        continue;
                    }
                }
                packets.push((*at, bytes));
            }
            packets
        }
        None => Vec::new(),
    };
    let packets_stated = packet_row
        .and_then(|preservation| preservation.statement.as_ref())
        .filter(|_| !removed_packets.is_empty())
        .map(|asked| (removed_packets.as_slice(), asked));
    let omitted_stated = packet_row
        .and_then(|preservation| preservation.statement.as_ref())
        .filter(|_| !omitted_characters.is_empty())
        .map(|asked| (omitted_characters.as_slice(), asked));
    // **An information entry the packet has no form for takes its row's second step**
    // (`doc/adr/2681`), the same mechanism again: the information preparation removed it, and the
    // page states it where that step is `append-statement`.
    let information_site = information.first().map(|entry| entry.site);
    let information_stated = information_site
        .and_then(|site| {
            plan.preservations
                .iter()
                .find(|preservation| preservation.site == site)
        })
        .and_then(|preservation| preservation.statement.as_ref())
        .map(|asked| (information, asked));
    let packets = if asked(SCHEMA_REQUIREMENT) {
        // The removal is what makes the file conform; the pages are what keep what it removes. A
        // document whose packet cannot be cut gets neither, and the reason is the cut's own.
        // Where every property is only restated nothing is cut (ADR 4610), so there is nothing for
        // a page to keep.
        let cleaned = properties.map_err(Clone::clone)?;
        let mut packets: Vec<(ObjectId, std::sync::Arc<[u8]>)> = Vec::new();
        for at in cleaned.packets.keys().filter(|_| !cleaned.only_restated()) {
            let Object::Stream(stream) = document.get(*at) else {
                return Err(Because::NotBuiltYet(NOT_A_PACKET));
            };
            let Some(bytes) = document.decoded_stream_data(&stream) else {
                return Err(Because::NotBuiltYet(NOT_A_PACKET));
            };
            packets.push((*at, bytes));
        }
        packets
    } else {
        Vec::new()
    };
    let outside_the_tree = tagged::marks_may_stand_outside(plan.authorised, plan.target);
    let nowhere = BTreeSet::new();
    let along = substitutes.map_or(&nowhere, |substitutes| &substitutes.along);
    let content = ContentKept {
        substitutes,
        as_drawn,
        target: plan.target,
    };
    // ADR 6149: where nobody answered the site and all the removal takes is appearances, the
    // relocation is the default — and only the relocation. Every way the operator's `preserve`
    // would reach an appended page instead (a tagged document, marks with nowhere to land, either
    // of ADR 1123's two refusals) leaves the default untaken and the row's loss standing.
    let by_default = |site: &&'static str| relocated_by_default && failed.contains(site);
    let annotation_site = SUBTYPE_REQUIREMENTS
        .into_iter()
        .find(|site| asked(site) || by_default(site))
        .map(|site| {
            let defaulted = !asked(site);
            // **Before the relocation is planned, not after.** `doc/adr/1163`: marks put back onto
            // the producer's own page are drawn by operators no marked-content sequence brackets,
            // which §14.8.2.2.1 makes an artifact in a tagged document — and the marks are the
            // producer's real content. Naming a structure type for them is what this conversion
            // will not do, so the refusal is the same one an appended page of marks gets — unless
            // the profile took `tagging-of-preserved-marks` at a level that admits it, and then
            // every mark takes an appended page as an artifact: the answer the owner gave is for
            // an appended page, and a producer's own page is the producer's tagging (ADR 3509).
            let tagged = tagged::describes_its_content(document);
            if defaulted {
                if tagged {
                    return Ok(None);
                }
                let removals = forbidden.map_err(Clone::clone)?;
                // A refused relocation leaves the numbers it took unused rather than numbering
                // objects nothing writes.
                let before = spare.next;
                let Ok(MarksFound { marks, drawn, .. }) =
                    marks_of(document, (removals, along), flags, false, spare)
                else {
                    spare.next = before;
                    return Ok(None);
                };
                let mut relocated =
                    relocate_marks(document, site, removals, flags, &marks, content, spare)?;
                relocated.written.extend(drawn);
                if !relocated.fallback.is_empty() {
                    spare.next = before;
                    return Ok(None);
                }
                return Ok(Some((site, relocated, Vec::new(), Vec::new())));
            }
            // **The marks no page can carry take the row's second step** (ADR 8942), the
            // embedded-file rows' mechanism (`doc/adr/2536`): with `discard` each such annotation
            // goes with its marks and is named for itself, and every other annotation's marks are
            // still kept.
            let discard = plan.preservations.iter().any(|preservation| {
                preservation.site == site
                    && preservation.no_page_carries == super::super::RemedyKind::Discard
            });
            // The removal is what makes the file conform and the marks are what a preserve keeps,
            // so a document whose annotations cannot be removed gets neither — the packet site's
            // own construction, for its reason.
            if tagged && !outside_the_tree {
                if !discard {
                    return Err(Because::NotBuiltYet(tagged::MARKS_IN_A_TAGGED_DOCUMENT));
                }
                // No page this level admits carries marks outside the structure tree, so the
                // refusal is every annotation's own reason rather than the conversion's.
                let removals = forbidden.map_err(Clone::clone)?;
                let MarksFound {
                    marks, mut unkept, ..
                } = marks_of(document, (removals, along), flags, true, spare)?;
                unkept.extend(marks.iter().map(|(removed, _)| preserve::UnkeptMarks {
                    at: removed.at,
                    because: tagged::MARKS_IN_A_TAGGED_DOCUMENT,
                    left_out_of_the_picture: None,
                    by_its_flags: false,
                }));
                return Ok(Some((site, all_appended(&[], ""), Vec::new(), unkept)));
            }
            let removals = forbidden.map_err(Clone::clone)?;
            let MarksFound {
                marks,
                unkept,
                drawn,
            } = marks_of(document, (removals, along), flags, discard, spare)?;
            if tagged {
                // Stated only where the profile asked for this loss on the statement page
                // (`doc/adr/3518`); the report and `xmpMM:History` name it either way.
                let stated = if plan.authorised.tagging_of_preserved_marks_stated {
                    marks
                        .iter()
                        .map(|(removed, _)| statement::MarksStated {
                            site,
                            of: statement::MarksOf::Annotation {
                                removed,
                                kept: true,
                            },
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let mut appended = all_appended(&marks, TAGGED_PRODUCER_PAGE);
                appended.written = drawn;
                return Ok(Some((site, appended, stated, unkept)));
            }
            relocate_marks(document, site, removals, flags, &marks, content, spare).map(
                |mut relocated| {
                    relocated.written.extend(drawn);
                    Some((site, relocated, Vec::new(), unkept))
                },
            )
        })
        .transpose()?
        .flatten();
    // A row whose second step took every annotation's marks has nothing to relocate or append:
    // what it did is the list of annotations it named, as an embedded-file row whose every file
    // took `discard` composes nothing.
    let drawn_into_pictures = marks_in_pictures(plan, failed, forbidden.ok(), along);
    let (annotation_site, mut marks_stated, unkept_marks) = match annotation_site {
        Some((_, relocated, stated, unkept))
            if relocated.is_empty() && !(unkept.is_empty() && drawn_into_pictures.is_empty()) =>
        {
            (None, stated, unkept)
        }
        // No appended page can be written, so what one was to carry takes the row's last step.
        Some((site, mut relocated, stated, mut unkept)) if unplaced.because.is_some() => {
            let left_out = match forbidden {
                Ok(removals) if plan.pictures_at(site) => {
                    shown_beside(document, removals, flags).left_out
                }
                _ => BTreeMap::new(),
            };
            unkept.extend(
                relocated
                    .fallback
                    .drain(..)
                    .map(|marks| preserve::UnkeptMarks {
                        at: marks.at,
                        because: unplaced.because.unwrap_or(marks.reason),
                        left_out_of_the_picture: left_out.get(&marks.at).copied(),
                        by_its_flags: false,
                    }),
            );
            let kept = (!relocated.is_empty()).then_some((site, relocated));
            (kept, stated, unkept)
        }
        Some((site, relocated, stated, unkept)) => (Some((site, relocated)), stated, unkept),
        None => (None, Vec::new(), Vec::new()),
    };
    // Where that step is `append-statement`, the page names each annotation the window showed and
    // no page carries (ADR 9871).
    if let Some(site) = unkept_marks_stated_at(plan, failed)
        && let Ok(removals) = forbidden
    {
        let went = unkept_marks.iter().filter(|unkept| !unkept.by_its_flags);
        marks_stated.extend(went.filter_map(|unkept| {
            let removed = removals.removed.iter().find(|row| row.at == unkept.at)?;
            Some(statement::MarksStated {
                site,
                of: statement::MarksOf::Annotation {
                    removed,
                    kept: false,
                },
            })
        }));
    }
    // ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9: the files the removal takes out, each
    // laid out as pages where this reader can lay it out and answered by the row's `on-failure`
    // where it cannot (`doc/adr/2536`).
    // `derive:<tool>:append` reaches the same files by the derivation rather than a `preserve`
    // row: each was converted by `super::super::derived`, and its pages are appended here.
    let attachment_site = ATTACHMENT_REQUIREMENTS.into_iter().find(|site| {
        asked(site) || (failed.contains(site) && appended.values().any(|file| file.site == *site))
    });
    let discard_attachments = attachment_site.is_some_and(|site| {
        plan.preservations.iter().any(|preservation| {
            preservation.site == site
                && preservation.no_page_carries == super::super::RemedyKind::Discard
        })
    });
    let mut attachments = match attachment_site {
        Some(site) => {
            let files = embedded.map_err(Clone::clone)?;
            attachments_to_lay_out(
                document,
                site,
                files,
                discard_attachments,
                (appended, &remedies.drawn),
            )?
        }
        None => AttachmentsToLayOut::default(),
    };
    // **`append-statement`** (`doc/rfc/0014` section 4, `A706`): the loss `discard` takes, then
    // one page listing every object it took. A row whose first step is the statement removes
    // every file, as `discard` does; one whose statement follows `preserve:append` lists the files
    // no page carried.
    let stated = ATTACHMENT_REQUIREMENTS.into_iter().find_map(|site| {
        plan.preservations
            .iter()
            .find(|preservation| preservation.site == site && failed.contains(site))
            .and_then(|preservation| preservation.statement.as_ref())
            .map(|asked| (site, asked))
    });
    if let Some((site, _)) = stated
        && attachment_site != Some(site)
    {
        let files = embedded.map_err(Clone::clone)?;
        if files.each.len() > statement::MOST_STATED_OBJECTS {
            return Err(Because::NotBuiltYet(statement::TOO_MANY_STATED));
        }
        attachments
            .removed
            .extend(
                files
                    .each
                    .iter()
                    .map(|(at, name)| super::super::report::AttachmentOutcome {
                        site,
                        object: *at,
                        name: name.clone(),
                        annotations: Vec::new(),
                        answer: super::super::report::AttachmentAnswer::Removed(
                            super::super::report::DISCARDED_BY_THE_ROW.to_owned(),
                        ),
                        stated_on: None,
                        lost: Vec::new(),
                    }),
            );
    }
    let graphics = stated_graphics(plan, document, input, failed);
    let fonts = stated_fonts(plan, substitutes, recovery.pictured);
    let protection = super::super::SourceProtection::of(document);
    // A row this document meets at no cost took no loss for the page to state (ADR 9553).
    if tagged::describes_its_content(document) && plan.authorised.tagging_of_preserved_marks_stated
    {
        let derived = attachments
            .derived
            .iter()
            .map(|(site, at, name, _)| (site, at, name));
        let drawn = attachments
            .drawn
            .iter()
            .map(|(site, at, name, _)| (site, at, name));
        marks_stated.extend(
            derived
                .chain(drawn)
                .map(|(site, at, name)| statement::MarksStated {
                    site,
                    of: statement::MarksOf::File { at: *at, name },
                }),
        );
    }
    let costing: BTreeSet<&'static str> = failed.difference(met_at_no_cost).copied().collect();
    let requirements = stated_requirements(
        plan,
        input,
        &costing,
        raised,
        decided,
        &flags.removed(),
        protection.as_ref(),
    );
    let statement_text = statement_of(
        document,
        plan.target,
        stated.map(|(_, asked)| (attachments.removed.as_slice(), asked)),
        &graphics,
        packets_stated,
        omitted_stated,
        information_stated,
        fonts.as_ref(),
        runs,
        type3_widths,
        &marks_stated,
        &requirements,
        recovery,
    )?;
    let form_data = failed
        .contains(super::super::form_data::ROW)
        .then(|| super::super::form_data::for_a_page(document, plan))
        .flatten();
    if packets.is_empty()
        && replaced.is_empty()
        && form_data.is_none()
        && annotation_site.is_none()
        && attachments.texts.is_empty()
        && attachments.derived.is_empty()
        && attachments.drawn.is_empty()
        && statement_text.is_none()
    {
        // Every file the row was asked about fell to its `on-failure`: nothing is composed, and
        // the outcome per file is the whole of what the preservation did. And every packet a
        // packet row replaces held no bytes to lay out: the replacement is the remedy, reported
        // per stream, and no page is owed (`doc/adr/2676`).
        // So has one whose every file is a PDF that stays a file (`super::super::attached_pdfs`).
        if !attachments.removed.is_empty()
            || !remedies.attached.outcomes.is_empty()
            || replaced_site.is_some()
            || !unkept_marks.is_empty()
            || !drawn_into_pictures.is_empty()
        {
            let mut composed = Composed {
                written: Vec::new(),
                pages: Vec::new(),
                labels: None,
                carried: drawn_into_pictures,
                relocations: BTreeMap::new(),
                structure: None,
                attachments: all_told(attachments.removed),
                linked_annotations: BTreeMap::new(),
                statement: None,
                removed_packets,
                removed_information: information.to_vec(),
                omitted_characters,
                unkept_marks,
            };
            link_the_annotations(&mut composed, embedded);
            return Ok(composed);
        }
        return Err(Because::NotBuiltYet(NOT_ASKED_FOR));
    }
    let mut keeps: Vec<preserve::Keep<'_>> = packets
        .iter()
        .map(|(at, bytes)| preserve::Keep {
            site: SCHEMA_REQUIREMENT,
            subject: format!(
                "the XMP metadata packet object {} {} holds, as the producer wrote it",
                at.number, at.generation
            ),
            content: preserve::Kept::Text(bytes),
            declined: None,
        })
        .collect();
    if let Some(site) = replaced_site {
        keeps.extend(replaced.iter().map(|(at, bytes)| preserve::Keep {
            site,
            subject: format!(
                "the XMP metadata packet object {} {} held, as the producer wrote it",
                at.number, at.generation
            ),
            content: preserve::Kept::Text(bytes),
            declined: None,
        }));
    }
    keeps.extend(form_data.as_deref().map(|bytes| preserve::Keep {
        site: super::super::form_data::ROW,
        subject: super::super::form_data::PAGE_SUBJECT.to_owned(),
        content: preserve::Kept::Text(bytes),
        declined: None,
    }));
    // **The relocations are decided before the appended pages are composed**, because a mark that
    // could not be relocated onto the producer's own page (`doc/adr/1123`'s two refusals) falls
    // back to the appended page, which is `doc/adr/1099`'s mechanism kept whole. So the fallback
    // marks join the keeps `compose` lays out, carrying the sentence that says why.
    let first_attachment = keeps.len();
    keeps.extend(
        attachments
            .texts
            .iter()
            .map(|(site, at, name, bytes)| preserve::Keep {
                site,
                subject: format!(
                    "the embedded file {name} (file specification object {} {}), its text as the \
                     file holds it",
                    at.number, at.generation
                ),
                content: preserve::Kept::Text(bytes),
                declined: None,
            }),
    );
    // Each derived file's pages, one keep per page, after the texts: a site is answered by a
    // `preserve` row or by a derivation and never both, so at most one of the two lists is full.
    let first_derived = keeps.len();
    if !attachments.derived.is_empty()
        && tagged::describes_its_content(document)
        && !outside_the_tree
    {
        return Err(Because::NotBuiltYet(
            super::super::derived::DERIVED_PAGES_IN_A_TAGGED_DOCUMENT,
        ));
    }
    let mut imported: Vec<(usize, Vec<(ObjectId, Object)>)> = Vec::new();
    for (_, at, name, file) in &attachments.derived {
        let bytes = &file.bytes;
        let pages = super::super::derived::import_pages(
            document,
            bytes,
            document.limits(),
            preserve::MOST_PAGES,
            spare,
        )?;
        let count = pages.pages.len();
        for (index, marks) in pages.pages.into_iter().enumerate() {
            keeps.push(preserve::Keep {
                site: attachments.derived_site(),
                subject: format!(
                    "page {} of the PDF derived from the embedded file {name} (file \
                     specification object {} {}) and converted by this converter",
                    index.saturating_add(1),
                    at.number,
                    at.generation
                ),
                content: preserve::Kept::Marks(marks),
                declined: None,
            });
        }
        imported.push((count, pages.written));
    }
    // Each drawn file's pages after the derived ones (`super::super::drawn`): a PDF's imported as a
    // derived file's are, an image's one page of its own. A file whose pages cannot be written
    // takes the row's `on-failure` like any other file no page carries.
    let first_drawn = keeps.len();
    let mut drawn_laid: Vec<DrawnLaid> = Vec::new();
    for (site, at, name, file) in &attachments.drawn {
        let pages = match &file.drawn {
            super::super::remedies::Drawn::Pdf(bytes) => super::super::derived::import_pages(
                document,
                bytes,
                document.limits(),
                preserve::MOST_PAGES,
                spare,
            ),
            super::super::remedies::Drawn::Image(image) => {
                super::super::drawn::image_page(document, image, plan.target, spare)
            }
        };
        let pages = match pages {
            Ok(pages) => pages,
            Err(because) if discard_attachments => {
                attachments
                    .removed
                    .push(super::super::report::AttachmentOutcome {
                        site,
                        object: *at,
                        name: name.clone(),
                        annotations: Vec::new(),
                        answer: super::super::report::AttachmentAnswer::Removed(format!(
                            "no page carries it, because {}",
                            because.sentence()
                        )),
                        stated_on: None,
                        lost: Vec::new(),
                    });
                continue;
            }
            Err(because) => return Err(because),
        };
        let count = pages.pages.len();
        let image = matches!(file.drawn, super::super::remedies::Drawn::Image(_));
        for (index, marks) in pages.pages.into_iter().enumerate() {
            keeps.push(preserve::Keep {
                site,
                subject: if image {
                    format!(
                        "the image the embedded file {name} (file specification object {} {}) \
                         holds, drawn at one unit per sample",
                        at.number, at.generation
                    )
                } else {
                    format!(
                        "page {} of the PDF the embedded file {name} (file specification object \
                         {} {}) holds, converted by this converter",
                        index.saturating_add(1),
                        at.number,
                        at.generation
                    )
                },
                content: preserve::Kept::Marks(marks),
                declined: None,
            });
        }
        drawn_laid.push((site, *at, name.clone(), count, pages.written, file.lost));
    }
    let drawn_keeps = keeps.len().saturating_sub(first_drawn);
    let marks_site = marks_stated.first().map(|stated| stated.site);
    let relocation = annotation_site.map(|(site, plan)| {
        for Fallback {
            at,
            page,
            marks,
            subject,
            reason: declined,
        } in plan.fallback
        {
            unplaced.marks.insert((at, page), site);
            keeps.push(preserve::Keep {
                site,
                subject,
                content: preserve::Kept::Marks(marks),
                declined: Some(declined),
            });
        }
        (plan.relocations, plan.written, plan.rows)
    });
    // Last, so that its row is the last `compose` writes and the pages it takes are the last.
    let statement_site = stated
        .map(|(site, _)| site)
        .or_else(|| packets_stated.and(replaced_site))
        .or_else(|| omitted_stated.and(replaced_site))
        .or_else(|| information_stated.and(information_site))
        .or_else(|| graphics.first().map(|entry| entry.requirement))
        .or_else(|| fonts.as_ref().map(|_| super::super::config::STATED_FONTS))
        .or_else(|| (!runs.is_empty()).then_some(super::super::config::STATED_RUNS))
        .or_else(|| (!type3_widths.is_empty()).then_some(super::super::config::STATED_TYPE3_WIDTHS))
        .or(marks_site)
        .or_else(|| requirements.first().map(|entry| entry.site))
        .or_else(|| recovery.structure.map(|_| RECOVERED_SITE))
        .or_else(|| recovery.not_held.map(|_| NOT_HELD_SITE))
        .or_else(|| recovery.pictured.map(|_| PICTURED_SITE))
        .or_else(|| (!recovery.unmapped.is_empty()).then_some(UNMAPPED_SITE))
        .or_else(|| (!recovery.redrawn.is_empty()).then_some(super::super::config::STATED_FONTS))
        .or_else(|| {
            (!recovery.signatures.is_empty()).then_some(super::super::config::SIGNATURES_RECORDED)
        });
    if let (Some(site), Some(text)) = (statement_site, statement_text.as_ref()) {
        keeps.push(statement_keep(site, text));
    }
    // Whether the page that was composed is a statement's, the one written again below or the first.
    let mut is_composed = statement_text.is_some();
    let laid_out = attachments.texts.len();
    // The text keeps a fallback composition leaves out, so that the rows after them are found.
    let mut texts_dropped = 0;
    let before = spare.next;
    let mut composed = match preserve::compose(
        document,
        &keeps,
        has_output_intent,
        rebuilt,
        outside_the_tree,
        spare,
    ) {
        Ok(composed) => composed,
        // **A file no page can carry takes `on-failure`, and so does one whose page cannot be
        // composed** (`doc/adr/2536`): with `discard`, the files set as text and the files drawn
        // are removed and named with the composition's own sentence, and the rest of what the
        // plan preserves is composed again without them. The numbers the failed attempt took
        // are given back first; those the drawn files' imports took stay unused.
        Err(because) if discard_attachments && (laid_out > 0 || drawn_keeps > 0) => {
            spare.next = before;
            let stated_keep = statement_text
                .as_ref()
                .map(|_| keeps.len().saturating_sub(1));
            let mut others: Vec<preserve::Keep<'_>> = keeps
                .into_iter()
                .enumerate()
                .filter(|(index, _)| {
                    let text = (first_attachment..first_attachment.saturating_add(laid_out))
                        .contains(index);
                    let drawn =
                        (first_drawn..first_drawn.saturating_add(drawn_keeps)).contains(index);
                    !text && !drawn && Some(*index) != stated_keep
                })
                .map(|(_, keep)| keep)
                .collect();
            let taken = attachments
                .texts
                .iter()
                .map(|(site, at, name, _)| (*site, *at, name.clone()))
                .chain(
                    drawn_laid
                        .drain(..)
                        .map(|(site, at, name, _, _, _)| (site, at, name)),
                );
            for (site, at, name) in taken {
                attachments
                    .removed
                    .push(super::super::report::AttachmentOutcome {
                        site,
                        object: at,
                        name,
                        annotations: Vec::new(),
                        answer: super::super::report::AttachmentAnswer::Removed(format!(
                            "no page carries it, because {}",
                            because.sentence()
                        )),
                        stated_on: None,
                        lost: Vec::new(),
                    });
            }
            // The statement is written again over every file now removed, the ones the failed
            // composition took with them included.
            let restated = statement_of(
                document,
                plan.target,
                stated.map(|(_, asked)| (attachments.removed.as_slice(), asked)),
                &graphics,
                packets_stated,
                omitted_stated,
                information_stated,
                fonts.as_ref(),
                runs,
                type3_widths,
                &marks_stated,
                &requirements,
                recovery,
            )?;
            if let (Some(site), Some(text)) = (statement_site, restated.as_ref()) {
                others.push(statement_keep(site, text));
            }
            is_composed = restated.is_some();
            if others.is_empty() {
                let mut composed = Composed {
                    written: Vec::new(),
                    pages: Vec::new(),
                    labels: None,
                    carried: drawn_into_pictures,
                    relocations: BTreeMap::new(),
                    structure: None,
                    attachments: all_told(attachments.removed),
                    linked_annotations: BTreeMap::new(),
                    statement: None,
                    removed_packets,
                    removed_information: information.to_vec(),
                    omitted_characters,
                    unkept_marks,
                };
                link_the_annotations(&mut composed, embedded);
                return Ok(composed);
            }
            let composed = preserve::compose(
                document,
                &others,
                has_output_intent,
                rebuilt,
                outside_the_tree,
                spare,
            )?;
            attachments.texts.clear();
            texts_dropped = laid_out;
            composed
        }
        Err(because) => return Err(because),
    };
    let mut stated_information = None;
    if statement_site.is_some() && is_composed {
        let files_stated = stated.is_some() && !attachments.removed.is_empty();
        let mut sites: Vec<&'static str> = stated
            .filter(|_| files_stated)
            .map(|(site, _)| site)
            .into_iter()
            .collect();
        if let (true, Some(site)) = (
            packets_stated.is_some() || omitted_stated.is_some(),
            replaced_site,
        ) {
            sites.push(site);
        }
        if let (Some(_), Some(site)) = (information_stated, information_site) {
            sites.push(site);
        }
        for entry in &graphics {
            if !sites.contains(&entry.requirement) {
                sites.push(entry.requirement);
            }
        }
        if fonts.is_some() {
            sites.push(super::super::config::STATED_FONTS);
        }
        if !runs.is_empty() {
            sites.push(super::super::config::STATED_RUNS);
        }
        if !type3_widths.is_empty() {
            sites.push(super::super::config::STATED_TYPE3_WIDTHS);
        }
        for site in marks_stated.iter().map(|stated| stated.site) {
            if !sites.contains(&site) {
                sites.push(site);
            }
        }
        for entry in &requirements {
            sites.push(entry.site);
        }
        if recovery.structure.is_some() {
            sites.push(RECOVERED_SITE);
        }
        if recovery.not_held.is_some() {
            sites.push(NOT_HELD_SITE);
        }
        if recovery.pictured.is_some() {
            sites.push(PICTURED_SITE);
        }
        if !recovery.unmapped.is_empty() {
            sites.push(UNMAPPED_SITE);
        }
        if !recovery.redrawn.is_empty() && !sites.contains(&super::super::config::STATED_FONTS) {
            sites.push(super::super::config::STATED_FONTS);
        }
        if !recovery.signatures.is_empty()
            && !sites.contains(&super::super::config::SIGNATURES_RECORDED)
        {
            sites.push(super::super::config::SIGNATURES_RECORDED);
        }
        let files = if files_stated {
            attachments.removed.len()
        } else {
            0
        };
        let listed = super::super::report::Listed {
            removed_objects: files
                .saturating_add(packets_stated.map_or(0, |(removed, _)| removed.len())),
            omitted_characters: omitted_stated.map_or(0, |(omitted, _)| omitted.len()),
            removed_keys: information_stated.map_or(0, |(removed, _)| removed.len()),
            halftone_entries: graphics.len(),
            font_records: fonts.as_ref().map_or(0, statement::FontsStated::listed),
            run_records: runs.len(),
            type3_width_records: type3_widths.len(),
            recovery_records: recovery.entries(),
            marks_records: marks_stated.len(),
            requirement_records: requirements.len(),
            signature_records: recovery.signatures.len(),
        };
        let page = the_statement_page(&mut composed, sites, listed)?;
        if files_stated {
            for outcome in &mut attachments.removed {
                outcome.stated_on = Some(page);
            }
        }
        if packets_stated.is_some() {
            for packet in &mut removed_packets {
                packet.stated_on = Some(page);
            }
        }
        if omitted_stated.is_some() {
            for omitted in &mut omitted_characters {
                omitted.stated_on = Some(page);
            }
        }
        if information_stated.is_some() {
            stated_information = Some(page);
        }
    }
    composed.removed_packets = removed_packets;
    composed.unkept_marks = unkept_marks;
    composed.omitted_characters = omitted_characters;
    composed.removed_information = information
        .iter()
        .map(|entry| super::RemovedInformation {
            stated_on: stated_information,
            ..entry.clone()
        })
        .collect();
    // Each laid-out file's pages, read off the keep that carried it: `compose` writes one
    // `Preserved` row per keep and in the keeps' order.
    composed.attachments = all_told(attachments.removed);
    for (row, (site, at, name, _)) in composed
        .carried
        .iter()
        .skip(first_attachment)
        .zip(&attachments.texts)
    {
        composed
            .attachments
            .push(super::super::report::AttachmentOutcome {
                site,
                object: *at,
                name: name.clone(),
                annotations: Vec::new(),
                answer: super::super::report::AttachmentAnswer::AppendedAsPages(row.pages.clone()),
                stated_on: None,
                lost: Vec::new(),
            });
    }
    let mut rows = composed
        .carried
        .iter()
        .skip(first_derived.saturating_sub(texts_dropped));
    for ((site, at, name, file), (count, written)) in attachments.derived.iter().zip(imported) {
        let pages: Vec<usize> = rows
            .by_ref()
            .take(count)
            .flat_map(|row| row.pages.iter().copied())
            .collect();
        composed.written.extend(written);
        composed
            .attachments
            .push(super::super::report::AttachmentOutcome {
                site,
                object: *at,
                name: name.clone(),
                annotations: Vec::new(),
                answer: super::super::report::AttachmentAnswer::AppendedAsPages(pages),
                stated_on: None,
                lost: file.lost.iter().collect(),
            });
    }
    for (site, at, name, count, written, lost) in drawn_laid {
        let pages: Vec<usize> = rows
            .by_ref()
            .take(count)
            .flat_map(|row| row.pages.iter().copied())
            .collect();
        composed.written.extend(written);
        composed
            .attachments
            .push(super::super::report::AttachmentOutcome {
                site,
                object: at,
                name,
                annotations: Vec::new(),
                answer: super::super::report::AttachmentAnswer::AppendedAsPages(pages),
                stated_on: None,
                lost: lost.iter().collect(),
            });
    }
    composed
        .attachments
        .sort_by_key(|outcome| (outcome.object.number, outcome.object.generation));
    link_the_annotations(&mut composed, embedded);
    // **One act answers all three rows, and each of them gets a row saying so.** A stream's
    // packet is laid out once however many of ISO 19005-2 section 6.6.2.1's rules it broke, so
    // the pages are the same pages — and `super::super::configured` asks, per requirement, whether the
    // preservation carried anything for it. A row left out would refuse a requirement this
    // conversion did answer.
    let also: Vec<Preserved> = composed
        .carried
        .iter()
        .filter(|row| Some(row.site) == replaced_site)
        .flat_map(|row| {
            replaced_sites.iter().skip(1).map(|site| Preserved {
                site,
                ..row.clone()
            })
        })
        .collect();
    composed.carried.extend(also);
    if let Some((relocations, written, rows)) = relocation {
        composed.written.extend(written);
        composed.carried.extend(rows);
        composed.relocations = relocations;
    }
    composed.carried.extend(drawn_into_pictures);
    Ok(composed)
}

/// Points each file attachment annotation that named a file at what became of the file.
///
/// §12.5.6.15's annotation stays on its page with the producer's appearance, as a §12.5.6.5 link
/// to the first page its file was laid out on, or to nothing where its file was removed — either
/// way it names no file, which is what the embedded-file requirement asks (`doc/adr/2537`). The
/// appended pages are in page order, so the first page any row carries is the first appended.
fn link_the_annotations(
    composed: &mut Composed,
    embedded: Result<&sites::EmbeddedFiles, &Because>,
) {
    let Ok(files) = embedded else {
        return;
    };
    let first = composed
        .carried
        .iter()
        .flat_map(|row| row.pages.iter().copied())
        .min();
    for (annotation, named) in &files.annotations {
        let Some(outcome) = composed
            .attachments
            .iter_mut()
            .find(|outcome| outcome.object == *named)
        else {
            continue;
        };
        let page = match &outcome.answer {
            super::super::report::AttachmentAnswer::AppendedAsPages(pages) => pages
                .first()
                .zip(first)
                .and_then(|(page, first)| page.checked_sub(first))
                .and_then(|index| composed.pages.get(index))
                .copied(),
            super::super::report::AttachmentAnswer::KeptConverted(_)
            | super::super::report::AttachmentAnswer::Removed(_) => None,
        };
        outcome.annotations.push(*annotation);
        composed.linked_annotations.insert(*annotation, page);
    }
}

/// The statement's text over the files an embedded-file row removed, the entries the halftone
/// rows took, the packets a packet row removed (`doc/adr/2678`), the document information entries
/// an information row removed (`doc/adr/2681`), the pages photographed and faces embedded with a loss under the font row
/// (`doc/adr/2600`), the runs the operator row wrote as numbers (`doc/adr/2638`), the Type 3
/// widths written as their fonts state them (`doc/adr/2917`), the rebuilt structure
/// (`doc/adr/2669`), the pages the source states and the file does not hold, and the structure
/// types a PDF 1.7 reader reads as none (ADR 4942), or `None` where none of the ten lists
/// anything. The structure, the pages not held and the types are the last entries.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per kind of entry the page lists, each a different preparation's \
              record; bundling them would be a struct built at exactly the two call sites"
)]
fn statement_of(
    document: &Document,
    target: Target,
    files: Option<(
        &[super::super::report::AttachmentOutcome],
        &super::super::config::Statement,
    )>,
    graphics: &[statement::GraphicsEntry<'_>],
    packets: Option<(&[super::RemovedPacket], &super::super::config::Statement)>,
    omitted: Option<(&[super::OmittedCharacter], &super::super::config::Statement)>,
    information: Option<(
        &[super::RemovedInformation],
        &super::super::config::Statement,
    )>,
    fonts: Option<&statement::FontsStated<'_>>,
    runs: &[super::super::WrittenRun],
    type3_widths: &[super::super::RestatedType3Width],
    marks: &[statement::MarksStated<'_>],
    requirements: &[statement::RequirementStated<'_>],
    recovery: super::super::recovered::Stated<'_>,
) -> Result<Option<String>, Because> {
    let files = files.filter(|(removed, _)| !removed.is_empty());
    if files.is_none()
        && packets.is_none()
        && omitted.is_none()
        && information.is_none()
        && graphics.is_empty()
        && fonts.is_none()
        && runs.is_empty()
        && type3_widths.is_empty()
        && marks.is_empty()
        && requirements.is_empty()
        && recovery.is_empty()
    {
        return Ok(None);
    }
    let listed: Vec<&super::super::report::AttachmentOutcome> =
        files.map_or_default(|(removed, _)| removed.iter().collect());
    let mut text = statement::text(
        document,
        target,
        files.map(|(_, asked)| (listed.as_slice(), asked)),
        graphics,
    )
    .map_err(Because::NotBuiltYet)?;
    let mut before = listed.len().saturating_add(graphics.len());
    if let Some((removed, asked)) = packets {
        statement::packet_entries(&mut text, target, before, removed, asked)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(removed.len());
    }
    if let Some((omitted, asked)) = omitted {
        statement::omitted_entries(&mut text, target, before, omitted, asked)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(omitted.len());
    }
    if let Some((removed, asked)) = information {
        statement::information_entries(&mut text, target, before, removed, asked)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(removed.len());
    }
    if let Some(fonts) = fonts {
        statement::font_entries(&mut text, target, fonts, before).map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(fonts.listed());
    }
    if !runs.is_empty() {
        statement::runs_entry(&mut text, target, before, runs).map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(runs.len());
    }
    if !type3_widths.is_empty() {
        statement::type3_widths_entry(&mut text, target, before, type3_widths)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(type3_widths.len());
    }
    if !marks.is_empty() {
        statement::marks_entries(&mut text, target, before, marks).map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(marks.len());
    }
    if !requirements.is_empty() {
        statement::requirement_entries(&mut text, target, before, requirements)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(requirements.len());
    }
    if let Some(structure) = recovery.structure {
        statement::recovered_entry(&mut text, before, structure).map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(1);
    }
    if let Some(not_held) = recovery.not_held {
        statement::not_held_entry(&mut text, before, not_held).map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(1);
    }
    if let Some(pictured) = recovery.pictured {
        statement::pictured_entry(&mut text, before, &pictured.note)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(1);
    }
    if !recovery.unmapped.is_empty() {
        statement::unmapped_entries(&mut text, target, before, recovery.unmapped)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(recovery.unmapped.len());
    }
    if !recovery.redrawn.is_empty() {
        statement::redrawn_entries(&mut text, target, before, recovery.redrawn)
            .map_err(Because::NotBuiltYet)?;
        before = before.saturating_add(recovery.redrawn.len());
    }
    if !recovery.signatures.is_empty() {
        statement::signature_entries(
            &mut text,
            before,
            recovery.signatures,
            recovery.signed_original,
        )
        .map_err(Because::NotBuiltYet)?;
    }
    Ok(Some(text))
}

/// The filters a stream's dictionary states, in their written form and in order (ISO 32000-2
/// Table 5's `Filter`, a name or an array of names); an entry that is neither is written as the
/// statement page's fixed words for it rather than read as no filter.
pub(crate) fn filters_stated(document: &Document, dict: &Dictionary) -> Vec<String> {
    let written = |object: &Object| {
        document.resolve(object).as_name().map_or_else(
            || "an entry that is not a name".to_owned(),
            |name| format!("/{}", name.escaped()),
        )
    };
    match dict.get("Filter").map(|filter| document.resolve(filter)) {
        None => Vec::new(),
        Some(Object::Array(filters)) => filters.iter().map(written).collect(),
        Some(filter) => vec![written(&filter)],
    }
}

/// Whether the font row's statement page may be composed: its row names `append-statement`, and
/// the fonts' preparation will run, because the font row failed or a row failed whose own site
/// keeps its page as a picture (`super::super::fenced`).
pub(super) fn fonts_may_be_stated(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> bool {
    asked_of_the_fonts(plan).is_some()
        && (failed.contains(super::super::config::STATED_FONTS)
            || failed.iter().any(|row| {
                super::super::fenced::pictured_by_its_own_step(row) && plan.pictures_at(row)
            }))
}

/// Whether a `preserve` row may lay a metadata packet out on an appended page: a packet row or the
/// property row answered by page and failed by this document, the two sites
/// [`the_preserved_pages`] keeps a packet's bytes for as [`preserve::Kept::Text`]
/// (`doc/adr/2676`). An embedded file's text is not asked about here: its row also derives and
/// draws, and those pages bring their own families through `Remedies`.
pub(super) fn packets_may_be_preserved(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
) -> bool {
    PACKET_REQUIREMENTS
        .into_iter()
        .chain([SCHEMA_REQUIREMENT])
        .any(|site| {
            failed.contains(site)
                && plan
                    .preservations
                    .iter()
                    .any(|preservation| preservation.site == site && preservation.by_page)
        })
}

/// Whether the operator row's statement page may be composed: its row names `append-statement`,
/// the row failed and admits `content-as-drawn`, so the runs are written
/// (`doc/adr/2638`).
pub(super) fn runs_may_be_stated(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> bool {
    plan.preservations.iter().any(|preservation| {
        preservation.site == super::super::config::STATED_RUNS && preservation.statement.is_some()
    }) && failed.contains(super::super::config::STATED_RUNS)
        && plan
            .authorised_at(super::super::config::STATED_RUNS)
            .grants(Loss::ContentAsDrawn)
}

/// Whether one of ISO 19005-2 and ISO 19005-4 section 6.3.1's subtype rows, or section 6.3.2's flags
/// row, may list on the appended page an annotation it could not keep: the row failed and names
/// `append-statement`. Whether it lists anything is known once the marks are composed (ADR 9871).
pub(super) fn annotations_may_be_stated(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
) -> bool {
    plan.preservations.iter().any(|preservation| {
        let site = preservation.site.as_str();
        preservation.statement.is_some()
            && failed.contains(site)
            && (SUBTYPE_REQUIREMENTS.contains(&site)
                || site == super::super::in_place::PRINTABLE_AND_VISIBLE)
    })
}

/// The runs the operator row's statement lists, where [`runs_may_be_stated`] and they were
/// written: each is the report's own record, so the page lists exactly what the report names.
pub(super) fn stated_runs<'a>(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
    drawn: Option<&'a super::super::as_drawn::Drawn>,
) -> &'a [super::super::WrittenRun] {
    match drawn {
        Some(drawn) if runs_may_be_stated(plan, failed) => &drawn.runs,
        _ => &[],
    }
}

/// Whether the Type 3 width row's statement page may be composed: its row names
/// `append-statement`, the row failed and admits `type3-width-as-drawn`, so the
/// widths are written (`doc/adr/2917`).
pub(super) fn type3_widths_may_be_stated(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
) -> bool {
    plan.preservations.iter().any(|preservation| {
        preservation.site == super::super::config::STATED_TYPE3_WIDTHS
            && preservation.statement.is_some()
    }) && failed.contains(super::super::config::STATED_TYPE3_WIDTHS)
        && plan
            .authorised_at(super::super::config::STATED_TYPE3_WIDTHS)
            .grants(Loss::Type3WidthAsDrawn)
}

/// The widths the Type 3 width row's statement lists, where [`type3_widths_may_be_stated`] and
/// they were written: each is the report's own record, so the page lists exactly what the report
/// names.
pub(super) fn stated_type3_widths<'a>(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
    restated: Option<&'a super::super::type3_widths::Restated>,
) -> &'a [super::super::RestatedType3Width] {
    match restated {
        Some(restated) if type3_widths_may_be_stated(plan, failed) => &restated.widths,
        _ => &[],
    }
}

/// What says the pages kept as pictures and the faces embedded are listed: the font row's own
/// `append-statement`, or the profile's at `picture-incomplete`, whose loss is stated in the same
/// entry (ADR 9980).
fn asked_of_the_fonts(plan: &ArchivePlan) -> Option<&super::super::config::Statement> {
    static BY_THE_PROFILE: super::super::config::Statement = super::super::config::Statement {
        before: None,
        skipped: Vec::new(),
    };
    plan.preservations
        .iter()
        .find(|preservation| preservation.site == super::super::config::STATED_FONTS)
        .and_then(|preservation| preservation.statement.as_ref())
        .or_else(|| {
            plan.authorised
                .picture_incomplete_stated
                .then_some(&BY_THE_PROFILE)
        })
}

/// What the font row states, where its row names `append-statement` and the fonts' preparation
/// photographed a page or embedded a face with a loss (`doc/adr/2600`).
///
/// Every record is the report's own — `Substitutes::photographed` and `Substitutes::done` become
/// the report's `photographed` and `substituted` unchanged — so the page lists exactly what the
/// report names. A page another site keeps as a picture is listed too: this list is the one the page
/// has of the pages kept so. A document written as pictures (ADR 11577) has its pages listed the same
/// way: the file they stand in holds no other font and no other picture.
fn stated_fonts<'a>(
    plan: &'a ArchivePlan,
    substitutes: Option<&'a Substitutes>,
    pictured: Option<&'a super::super::as_pictures::Said>,
) -> Option<statement::FontsStated<'a>> {
    let asked = asked_of_the_fonts(plan)?;
    let stated = statement::FontsStated {
        pages: match (pictured, substitutes) {
            (Some(pictured), _) => &pictured.pages,
            (None, Some(substitutes)) => &substitutes.photographed,
            (None, None) => &[],
        },
        faces: substitutes.map_or(&[], |substitutes| &substitutes.done),
        asked,
    };
    (stated.listed() > 0).then_some(stated)
}

/// What the statement page's record names a `page-not-held` entry under: the loss word, because
/// no requirement's row states it (`doc/adr/2596`).
const NOT_HELD_SITE: &str = "page-not-held";

/// What the statement page's record names an `unmapped-structure-type` entry under: the loss word,
/// as the profile's key is, because the loss is the header rewrite's and no row's step (ADR 4942).
const UNMAPPED_SITE: &str = "unmapped-structure-type";

/// What the statement page's record names a `document-as-images` entry under, for the same reason
/// (ADR 11577).
const PICTURED_SITE: &str = "document-as-images";

/// What the statement page's record names a `recovered-structure` entry under, for the same reason
/// (`doc/adr/2669`).
const RECOVERED_SITE: &str = "recovered-structure";

/// Every entry a halftone row whose loss is stated takes, in `STATED_GRAPHICS`'s order and each
/// population's own (`doc/adr/2562`).
///
/// Read from the same `super::super::halftones` population the rewrite acts on, so the page lists
/// exactly the objects the output changes. A population that refuses is the rewrite's refusal at
/// its own site, and nothing is stated for it here.
fn stated_graphics<'a>(
    plan: &'a ArchivePlan,
    document: &Document,
    input: &pdf_archive::Report,
    failed: &BTreeSet<&'static str>,
) -> Vec<statement::GraphicsEntry<'a>> {
    let mut out = Vec::new();
    for site in super::super::config::STATED_GRAPHICS {
        if !failed.contains(site) {
            continue;
        }
        let Some(asked) = plan
            .preservations
            .iter()
            .find(|preservation| preservation.site == site)
            .and_then(|preservation| preservation.statement.as_ref())
        else {
            continue;
        };
        let population = match site {
            "graphics/no-halftone-name" => super::super::halftones::removal(document, input),
            "graphics/halftone-type-is-one-or-five" => {
                super::super::halftones::defaults(document, input)
            }
            "graphics/no-halftone-origin-in-a-graphics-state" => {
                super::super::halftones::origins(document, input)
            }
            super::super::actual_text::SITE => super::super::actual_text::removal(document, input)
                .map(|removed| sites::Sites {
                    at: removed.at.into_keys().collect(),
                    ..sites::Sites::default()
                }),
            _ => continue,
        };
        let Ok(population) = population else {
            continue;
        };
        out.extend(
            population
                .at
                .into_iter()
                .map(|object| statement::GraphicsEntry {
                    site,
                    requirement: site,
                    object,
                    asked,
                }),
        );
    }
    out.extend(lowered_graphics(plan, document));
    out
}

/// Every key the header's lowering to `%PDF-1.7` takes off at a loss a row states, one entry per
/// object stating it, in the lowering's order (ADR 6949).
///
/// The loss is the header's decision's (ADR 6917), and the row stating it is the row granting it
/// (`super::super::lowered_and_stated`), so the entry is that row's: the key in the words of the
/// row whose own entry it is, and what the granting row says was tried before. The requirement it
/// names is the header's, whose rewrite takes the key. The objects are the lowering's own, the ones
/// the output's rewrite acts on.
fn lowered_graphics<'a>(
    plan: &'a ArchivePlan,
    document: &Document,
) -> Vec<statement::GraphicsEntry<'a>> {
    let mut out = Vec::new();
    for (removal, row) in super::super::lowered_and_stated(plan, document) {
        let (Some(site), Some(asked)) = (removal.removed.stated_as(), row.statement.as_ref())
        else {
            continue;
        };
        out.extend(
            removal
                .objects
                .iter()
                .map(|object| statement::GraphicsEntry {
                    site,
                    requirement: super::super::header::SITE,
                    object: *object,
                    asked,
                }),
        );
    }
    out
}

/// The fonts and pages of the codes with no character, for an entry that states that loss.
fn unknown_of<'a>(
    (site, losses): (&str, Losses),
    unknown: &'a UnknownByRow,
) -> &'a [super::super::UnknownCharacters] {
    if losses.contains(Loss::UnknownCharacter) || losses.contains(Loss::CountedCharacter) {
        unknown.at(site)
    } else {
        &[]
    }
}

/// Every requirement the source failed whose row states its loss by the places it failed at, in
/// the order the input's verdict names them, then each requirement `raised` names: one the input
/// met and the file this conversion writes would fail, or the encryption a source rebuilt from its
/// decrypted objects stated, each with the count of its places and none listed.
///
/// A row's loss is the decision table's where the table answers it whatever the document holds
/// (`super::super::config::stated_by_requirement`, `doc/adr/3995`), and the loss `decided` names
/// where this document's decision took one at a row whose loss each document decides (ADR 6973):
/// one entry for every requirement either way. `removed` is every annotation taken for its flags.
fn stated_requirements<'a>(
    plan: &'a ArchivePlan,
    input: &'a pdf_archive::Report,
    failed: &BTreeSet<&'static str>,
    raised: &[(&'static str, usize)],
    (decided, unknown): (&[(&'static str, Losses)], &'a UnknownByRow),
    removed: &BTreeSet<ObjectId>,
    protection: Option<&'a super::super::SourceProtection>,
) -> Vec<statement::RequirementStated<'a>> {
    let asked = |site: &str| {
        super::super::stated_by_its_row(plan, site)
            .and_then(|preservation| preservation.statement.as_ref())
    };
    let losses_of = |site: &str| {
        super::super::config::stated_by_requirement(site).or_else(|| {
            decided
                .iter()
                .find(|(decided, _)| *decided == site)
                .map(|(_, losses)| *losses)
        })
    };
    // The encryption's claim goes under its loss only where the row keeping it asked for the page:
    // a statement nobody configured is the plain `append-statement` entry (`doc/adr/9062`). The
    // signatures' row keeps its claim in an entry of its own, listed apart (ADR 9134).
    let claim_of = |site: &str| {
        protection.filter(|_| {
            site == super::super::config::CLAIM_RECORDED
                && plan
                    .preservations
                    .iter()
                    .any(|preservation| preservation.site == site && preservation.keeps_the_claim)
        })
    };
    let press_of = |losses: Losses| {
        losses
            .contains(Loss::PressAssumed)
            .then(|| super::super::supplied_cmyk::assumed_profile(plan))
            .flatten()
            .map(|profile| {
                let named = profile
                    .describes
                    .as_deref()
                    .unwrap_or("a profile stating no name");
                let by = if plan.press.is_some() {
                    "named in the operator's configuration"
                } else {
                    "shipped with this program"
                };
                format!("{named}, {by}")
            })
    };
    let mut out: Vec<statement::RequirementStated<'a>> = input
        .failures()
        .filter(|judgement| failed.contains(judgement.id))
        .filter_map(|judgement| {
            let losses = losses_of(judgement.id)?;
            let pdf_archive::report::Outcome::Failed { places, total } = &judgement.outcome else {
                return None;
            };
            // A shape's `preserve` keeps an annotation beside the ones the row removes, and the page
            // names the removed ones alone (ADR 9872).
            let (places, total) = if judgement.id == super::super::in_place::PRINTABLE_AND_VISIBLE {
                let gone: Vec<pdf_archive::Finding> = places
                    .iter()
                    .filter(|finding| finding.place.object.is_none_or(|at| removed.contains(&at)))
                    .cloned()
                    .collect();
                if gone.is_empty() {
                    return None;
                }
                let total = if places.len() == *total {
                    gone.len()
                } else {
                    *total
                };
                (Cow::Owned(gone), total)
            } else {
                (Cow::Borrowed(places.as_slice()), *total)
            };
            Some(statement::RequirementStated {
                site: judgement.id,
                losses,
                places,
                total,
                asked: asked(judgement.id)?,
                claim: claim_of(judgement.id),
                press: press_of(losses),
                unknown: unknown_of((judgement.id, losses), unknown),
            })
        })
        .collect();
    for (id, total) in raised {
        if out.iter().any(|stated| stated.site == *id) {
            continue;
        }
        let (Some(losses), Some(asked)) = (losses_of(id), asked(id)) else {
            continue;
        };
        out.push(statement::RequirementStated {
            site: id,
            losses,
            places: Cow::Borrowed(&[]),
            total: *total,
            asked,
            claim: claim_of(id),
            press: press_of(losses),
            unknown: unknown_of((id, losses), unknown),
        });
    }
    out
}

/// The keep that lays out a statement's text on ADR 1014's appended page.
fn statement_keep<'a>(site: &'static str, text: &'a str) -> preserve::Keep<'a> {
    preserve::Keep {
        site,
        subject: statement::SUBJECT.to_owned(),
        content: preserve::Kept::Text(text.as_bytes()),
        declined: None,
    }
}

/// Takes the statement's row off what `compose` carried and makes it the statement's page.
///
/// The statement is the last keep, so its row is the last one `compose` wrote; the pages it took
/// are bounded by [`statement::MOST_STATEMENT_PAGES`]. Returns the first of them.
fn the_statement_page(
    composed: &mut Composed,
    sites: Vec<&'static str>,
    listed: super::super::report::Listed,
) -> Result<usize, Because> {
    let row = composed
        .carried
        .pop()
        .filter(|row| row.subject == statement::SUBJECT)
        .ok_or(Because::NotBuiltYet(statement::NOTHING_STATED))?;
    if row.pages.len() > statement::MOST_STATEMENT_PAGES {
        return Err(Because::NotBuiltYet(statement::STATEMENT_TOO_MANY_PAGES));
    }
    let first = row
        .pages
        .first()
        .copied()
        .ok_or(Because::NotBuiltYet(statement::NOTHING_STATED))?;
    composed.statement = Some(super::super::report::StatementPage {
        sites,
        pages: row.pages,
        listed,
        face: row.face,
    });
    Ok(first)
}

/// How many embedded files one conversion lays out as pages before the rest take `on-failure`.
///
/// `CLAUDE.md` principle 3's explicit bound, checked before any file is decoded: the name tree is
/// the producer's, and a document naming ten thousand files costs ten thousand outcomes rather
/// than ten thousand layouts. It equals [`preserve::MOST_PAGES`] because every file laid out spends
/// at least one appended page, so the count refuses no file the page budget would admit, and the
/// page budget bounds what the ones taken can cost (ADR 8902).
pub(crate) const MOST_ATTACHMENTS_AS_PAGES: usize = preserve::MOST_PAGES;

/// The longest file, in decoded bytes, laid out as text.
///
/// A bound checked before the layout, so that a hostile attachment cannot make `wrapped` hold
/// every line of a file whose pages [`preserve`]'s budget would refuse anyway: sixty-four pages
/// of about sixty lines of about eighty characters is some three hundred thousand, and 256 KiB
/// sits under it with every character a byte.
const MOST_BYTES_AS_TEXT: usize = 256 * 1024;

/// Why an embedded file is not laid out because it is not text.
const ATTACHMENT_NOT_TEXT: &str = "its bytes are not UTF-8 text free of control characters, nor \
     a PDF, PNG or JPEG file, and this reader lays out as pages only an attachment it can set as \
     the characters it holds or draw as the pages or the image it holds";

/// Why an embedded file is not laid out because its stream does not decode.
const ATTACHMENT_NOT_DECODED: &str = "its embedded file stream does not decode, so there are no \
     bytes a page could carry";

/// Why an embedded file is not laid out because it is longer than the bound.
const ATTACHMENT_TOO_LONG: &str = "it is longer than the 256 KiB this converter lays out as text \
     pages (MOST_BYTES_AS_TEXT)";

/// Why an embedded file past the count bound is not laid out.
const ATTACHMENT_PAST_THE_COUNT: &str = "the document names more embedded files than the sixty-four \
     this converter lays out as pages in one conversion (MOST_ATTACHMENTS_AS_PAGES)";

/// The refusal each cause gives where the row's `on-failure` is `stop`, one sentence per cause.
///
/// ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 admit an embedded file only where it is
/// itself a conforming PDF/A file, so a file no appended page carries keeps the requirement failed,
/// and `stop` is the profile's word that such a file refuses the conversion rather than being lost
/// (`doc/adr/2536`). The sentence names which of the causes held, so that a person reading a refusal
/// knows whether a bound, the file's bytes or this reader stopped it (ADR 8862).
const NOT_TEXT_STOPS: &str = "an embedded file this target does not admit is neither UTF-8 text \
     free of control characters nor a PDF, PNG or JPEG file, so no page this reader lays out can \
     carry it, and the row's on-failure is stop; on-failure = \"discard\" removes such a file and \
     names it, one answer per file (doc/adr/2536)";

/// The `stop` refusal for a file whose stream does not decode (ADR 8862).
const NOT_DECODED_STOPS: &str = "an embedded file this target does not admit has a stream that \
     does not decode, so there are no bytes a page could carry, and the row's on-failure is stop; \
     on-failure = \"discard\" removes such a file and names it, one answer per file (doc/adr/2536)";

/// The `stop` refusal for a text file past [`MOST_BYTES_AS_TEXT`] (ADR 8862).
const TOO_LONG_STOPS: &str = "an embedded file this target does not admit is text longer than the \
     256 KiB this converter lays out as pages (MOST_BYTES_AS_TEXT), and the row's on-failure is \
     stop; on-failure = \"discard\" removes such a file and names it, one answer per file \
     (doc/adr/2536)";

/// The `stop` refusal for a file past [`MOST_ATTACHMENTS_AS_PAGES`] (ADR 8862).
const PAST_THE_COUNT_STOPS: &str = "the document names more embedded files this target does not \
     admit than the sixty-four this converter lays out as pages in one conversion \
     (MOST_ATTACHMENTS_AS_PAGES), and the row's on-failure is stop; on-failure = \"discard\" removes \
     each file past the sixty-fourth and names it, one answer per file (doc/adr/2536)";

/// The `stop` refusal for a PDF or an image this reader tried to draw and did not; the drawing's
/// own refusal travels as the cause (ADR 8863).
const NOT_DRAWN_STOPS: &str = "an embedded file this target does not admit is a PDF or an image \
     this reader tried to draw as pages and did not, for the reason the drawing gives, and the \
     row's on-failure is stop; on-failure = \"discard\" removes such a file and names it, one \
     answer per file (doc/adr/2536)";

/// Why no appended page carries one embedded file: one cause each, so that `discard`'s removal and
/// `stop`'s refusal both name which held (ADR 8862).
#[derive(Debug, Clone, PartialEq)]
enum NoPage {
    /// The bytes are neither text this reader sets nor a file it draws.
    NotText,
    /// The embedded file stream does not decode.
    NotDecoded,
    /// Text past [`MOST_BYTES_AS_TEXT`].
    TooLong,
    /// Past [`MOST_ATTACHMENTS_AS_PAGES`].
    PastTheCount,
    /// A PDF or an image the drawing refused, with the drawing's own sentence: for a PDF, what
    /// stopped its conversion to the outer target (`doc/adr/3517`), never swallowed (ADR 8863).
    NotDrawn(String),
}

impl NoPage {
    /// The reason a removal under `discard` names, after "no page carries it, because".
    fn because(&self) -> &str {
        match self {
            Self::NotText => ATTACHMENT_NOT_TEXT,
            Self::NotDecoded => ATTACHMENT_NOT_DECODED,
            Self::TooLong => ATTACHMENT_TOO_LONG,
            Self::PastTheCount => ATTACHMENT_PAST_THE_COUNT,
            Self::NotDrawn(sentence) => sentence,
        }
    }

    /// The refusal under `stop`: the cause's own sentence, and a drawing's refusal as its cause.
    fn stops(self) -> Because {
        match self {
            Self::NotText => Because::NotBuiltYet(NOT_TEXT_STOPS),
            Self::NotDecoded => Because::NotBuiltYet(NOT_DECODED_STOPS),
            Self::TooLong => Because::NotBuiltYet(TOO_LONG_STOPS),
            Self::PastTheCount => Because::NotBuiltYet(PAST_THE_COUNT_STOPS),
            Self::NotDrawn(sentence) => Because::NotBuiltYetFrom(
                NOT_DRAWN_STOPS,
                Box::new(Cause::EmbeddedFileNotDrawn(sentence)),
            ),
        }
    }
}

/// One drawn file whose pages were written: its row, its specification, its name, how many
/// pages it brought and the objects they reach.
type DrawnLaid = (
    &'static str,
    ObjectId,
    String,
    usize,
    Vec<(ObjectId, Object)>,
    Losses,
);

/// The files a remedy answered before the layout: each derivation's converted PDF, and each
/// drawn file or the sentence saying why it is not drawn, by file specification.
type AnsweredFiles<'a> = (
    &'a BTreeMap<ObjectId, super::super::remedies::AppendedFile>,
    &'a BTreeMap<ObjectId, Result<super::super::remedies::DrawnFile, String>>,
);

/// The embedded files one conversion lays out, and the ones it removes instead.
#[derive(Default)]
struct AttachmentsToLayOut<'a> {
    /// Each file laid out as text: its row, its specification, its name and its bytes.
    texts: Vec<(&'static str, ObjectId, String, std::sync::Arc<[u8]>)>,
    /// Each file whose derived PDF's pages are appended (`derive:<tool>:append`): its row, its
    /// specification, its name and the converted file.
    derived: Vec<(
        &'static str,
        ObjectId,
        String,
        &'a super::super::remedies::AppendedFile,
    )>,
    /// Each file drawn as pages (`super::super::drawn`): its row, its specification, its name and what
    /// is drawn.
    drawn: Vec<(
        &'static str,
        ObjectId,
        String,
        &'a super::super::remedies::DrawnFile,
    )>,
    /// Each file no page carries, with the sentence saying why.
    removed: Vec<super::super::report::AttachmentOutcome>,
}

/// Sorts the files a removal takes out into those laid out as pages and those removed.
///
/// **One answer per file** (`doc/adr/2536`): the row is the site's, and the outcome is each
/// object's. A file this reader cannot set as text takes the row's `on-failure` — `discard`
/// removes it and names it, and `stop` refuses the conversion with the sentence of the cause that held
/// ([`NoPage::stops`]).
fn attachments_to_lay_out<'a>(
    document: &Document,
    site: &'static str,
    files: &sites::EmbeddedFiles,
    discard: bool,
    (appended, drawn): AnsweredFiles<'a>,
) -> Result<AttachmentsToLayOut<'a>, Because> {
    let mut out = AttachmentsToLayOut::default();
    // A derivation answers every file of its site or none (`super::super::remedies`), so a file it did
    // not convert is a refusal of the site rather than a file for the text layout.
    if appended.values().any(|file| file.site == site) {
        for (at, name) in &files.each {
            let file = appended
                .get(at)
                .ok_or(Because::NotBuiltYet(DERIVED_FILE_NOT_CONVERTED))?;
            out.derived.push((site, *at, name.clone(), file));
        }
        return Ok(out);
    }
    for (index, (at, name)) in files.each.iter().enumerate() {
        let refused = if index >= MOST_ATTACHMENTS_AS_PAGES {
            Some(NoPage::PastTheCount)
        } else if let Some(file) = drawn.get(at) {
            // A PDF or an image, answered before the layout because the colour it paints in
            // decided the output intent (`super::super::remedies`).
            match file {
                Ok(file) => {
                    out.drawn.push((site, *at, name.clone(), file));
                    None
                }
                Err(sentence) => Some(NoPage::NotDrawn(sentence.clone())),
            }
        } else {
            match attached_bytes(document, *at) {
                None => Some(NoPage::NotDecoded),
                Some(bytes) if bytes.len() > MOST_BYTES_AS_TEXT => Some(NoPage::TooLong),
                Some(bytes) if !reads_as_text(&bytes) => Some(NoPage::NotText),
                Some(bytes) => {
                    out.texts.push((site, *at, name.clone(), bytes));
                    None
                }
            }
        };
        if let Some(cause) = refused {
            if !discard {
                return Err(cause.stops());
            }
            out.removed.push(super::super::report::AttachmentOutcome {
                site,
                object: *at,
                name: name.clone(),
                annotations: Vec::new(),
                answer: super::super::report::AttachmentAnswer::Removed(format!(
                    "no page carries it, because {}",
                    cause.because()
                )),
                stated_on: None,
                lost: Vec::new(),
            });
        }
    }
    Ok(out)
}

impl AttachmentsToLayOut<'_> {
    /// The row the derived files answer; every file of one site carries the same one.
    fn derived_site(&self) -> &'static str {
        self.derived
            .first()
            .map_or(ATTACHMENT_REQUIREMENTS[0], |(site, ..)| site)
    }
}

/// Why a derivation's site is refused where one of its files was not converted.
const DERIVED_FILE_NOT_CONVERTED: &str = "an embedded file this requirement failed at has no \
     converted derivation, so the pages derived from the others are not appended alone";

/// The decoded bytes of the file one specification embeds: §7.11.4's `/EF`, `/UF` before `/F`.
///
/// Decoded under the document's own limits, so the filters' budgets bound what this reads.
pub(crate) fn attached_bytes(
    document: &Document,
    specification: ObjectId,
) -> Option<std::sync::Arc<[u8]>> {
    let object = document.get(specification);
    let dict = object.as_dict()?;
    let files = document.get_key(dict, "EF");
    let files = files.as_dict()?;
    ["UF", "F"].into_iter().find_map(|key| {
        let Object::Stream(stream) = document.get_key(files, key) else {
            return None;
        };
        document.decoded_stream_data(&stream)
    })
}

/// Whether bytes are text this reader can set as the characters they hold.
///
/// UTF-8, not empty, and free of every control character but the four a text file lays out by —
/// tab, line feed, form feed and carriage return — so that a binary file whose bytes happen to
/// be valid UTF-8 is not set as a page of invisible characters.
fn reads_as_text(bytes: &[u8]) -> bool {
    !bytes.is_empty()
        && std::str::from_utf8(bytes).is_ok_and(|text| {
            text.chars()
                .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\u{c}' | '\r'))
        })
}

/// The report's row for each annotation of `along`: its marks are in the picture of the page it was
/// on.
fn marks_in_pictures(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
    removals: Option<&ForbiddenAnnotations>,
    along: &BTreeSet<ObjectId>,
) -> Vec<Preserved> {
    let Some(site) = SUBTYPE_REQUIREMENTS
        .into_iter()
        .find(|site| failed.contains(site) && plan.pictures_at(site))
    else {
        return Vec::new();
    };
    removals
        .into_iter()
        .flat_map(|removals| &removals.removed)
        .filter(|removed| along.contains(&removed.at))
        .map(|removed| Preserved {
            site,
            subject: format!(
                "what the window drew of the {} annotation object {} {} on page {}",
                removed.subtype,
                removed.at.number,
                removed.at.generation,
                removed.page.saturating_add(1)
            ),
            pages: vec![removed.page],
            placement: preserve::PLACEMENT_IN_A_PICTURE,
            face: SetIn::NoText,
            declined: None,
            outside_the_tree: false,
        })
        .collect()
}

/// The marks of one annotation its own page did not take.
struct Fallback {
    /// The annotation.
    at: ObjectId,
    /// The zero-based page it was on.
    page: usize,
    /// What it drew.
    marks: preserve::Marks,
    /// The report's words for it.
    subject: String,
    /// Why the page did not take it.
    reason: &'static str,
}

impl Fallback {
    /// `removed`'s `marks`, declined by its page for `reason`.
    fn of(removed: &RemovedAnnotation, marks: preserve::Marks, reason: &'static str) -> Self {
        Self {
            at: removed.at,
            page: removed.page,
            subject: appended_subject(removed, &marks),
            marks,
            reason,
        }
    }
}

/// Whether the last step at a subtype row this document failed takes the marks no page holds.
pub(super) fn marks_may_go(plan: &ArchivePlan, failed: &BTreeSet<&'static str>) -> bool {
    plan.preservations.iter().any(|row| {
        SUBTYPE_REQUIREMENTS.contains(&row.site.as_str())
            && failed.contains(row.site.as_str())
            && row.no_page_carries == super::super::RemedyKind::Discard
    })
}

/// The marks an appended page was to carry and none could be written for.
#[derive(Debug, Default)]
pub(in super::super) struct Unplaced {
    /// Each such annotation with each zero-based page it was on, and the row that asked.
    pub(in super::super) marks: BTreeMap<(ObjectId, usize), &'static str>,
    /// Why no appended page could be written, where the row's last step now takes the marks.
    pub(super) because: Option<&'static str>,
}

/// What relocating a page's forbidden-annotation marks decided: the on-page edits and the fallbacks.
///
/// `doc/adr/1123`. The marks that could be put back where §12.5.5 had them are in [`Self::rows`]
/// and drive [`Self::relocations`] and [`Self::written`]; the marks a refusal sent to an appended
/// page instead are in [`Self::fallback`], each with the sentence naming its refusal.
struct RelocationPlan {
    /// The producer pages the rewrite edits, keyed by page object.
    relocations: BTreeMap<ObjectId, preserve::RelocatedPage>,
    /// The `q`-prepend and closing content streams the walk adds, and the appearances this viewer
    /// drew for annotations whose file states none ([`drawn_here`]), in the source's numbering.
    written: Vec<(ObjectId, Object)>,
    /// The report rows for marks relocated onto the producer's own page.
    rows: Vec<Preserved>,
    /// The marks a refusal sent to an appended page: the marks, the report subject, the reason.
    fallback: Vec<Fallback>,
}

impl RelocationPlan {
    /// Whether the plan keeps no marks at all, on the producer's page or on an appended one.
    fn is_empty(&self) -> bool {
        self.relocations.is_empty() && self.rows.is_empty() && self.fallback.is_empty()
    }
}

/// Every mark on an appended page, each declining the producer's page for one reason.
fn all_appended(
    marks: &[(&RemovedAnnotation, preserve::Marks)],
    reason: &'static str,
) -> RelocationPlan {
    RelocationPlan {
        relocations: BTreeMap::new(),
        written: Vec::new(),
        rows: Vec::new(),
        fallback: marks
            .iter()
            .map(|(removed, marks)| Fallback::of(removed, marks.clone(), reason))
            .collect(),
    }
}

/// One removed annotation's report subject, named as the report names it.
///
/// Marks an `/OC` decides about say so, because a reader of the page may not be shown them.
fn annotation_subject(removed: &RemovedAnnotation, marks: &preserve::Marks) -> String {
    let under = if marks.painted.optional_content.is_some() {
        ", under the optional content its OC entry names, which shows or hides it as before"
    } else {
        ""
    };
    let by = if marks.painted.by_this_viewer {
        "as this viewer draws it, the file stating no appearance"
    } else {
        "as the producer wrote it"
    };
    format!(
        "the normal appearance of the {} annotation object {} {} held on page {}, {by}{under}",
        removed.subtype,
        removed.at.number,
        removed.at.generation,
        removed.page.saturating_add(1)
    )
}

/// [`annotation_subject`] for marks on an appended page, which has no page content for the
/// annotation's blend mode to blend with: the mode is not written there, and the row says so.
fn appended_subject(removed: &RemovedAnnotation, marks: &preserve::Marks) -> String {
    let subject = annotation_subject(removed, marks);
    match &marks.painted.blend {
        Some(mode) => format!(
            "{subject}, without the annotation's {} blend mode, since nothing is under it there",
            String::from_utf8_lossy(mode.as_bytes())
        ),
        None => subject,
    }
}

/// What the configuration's answer at `annotations/printable-and-visible` does to the annotations
/// whose flags ISO 19005 section 6.3.2 forbids.
///
/// An annotation of a subtype section 6.3.1 does not admit fails that row as well where its flags
/// kept it off a device, and the answer there is what the operator said about such an annotation:
/// one it removes takes its marks with it, whatever the subtype's row keeps (ADR 9551).
pub(super) struct FlagAnswers<'a> {
    /// The population, where the row failed and could be prepared.
    hidden: Option<&'a super::HiddenAnnotations>,
    /// Whether the site-wide answer shows each annotation rather than removing it.
    shown: bool,
    /// The annotations the answer keeps on their pages, written with flags that show them.
    written: BTreeSet<ObjectId>,
}

impl<'a> FlagAnswers<'a> {
    /// The answers `plan` gives the population `hidden`.
    pub(super) fn of(plan: &ArchivePlan, hidden: Option<&'a super::HiddenAnnotations>) -> Self {
        let shown = plan.preservations.iter().any(|preservation| {
            preservation.site == super::super::in_place::PRINTABLE_AND_VISIBLE
                && preservation.statement.is_none()
        });
        Self {
            hidden,
            shown,
            written: hidden.map_or_else(BTreeSet::new, |hidden| {
                hidden.written(shown).map(|row| row.at).collect()
            }),
        }
    }

    /// Whether the answer takes the annotation off its page.
    fn removes(&self, at: ObjectId) -> bool {
        self.hidden
            .is_some_and(|hidden| (hidden.kept.is_some() || !self.shown) && hidden.at.contains(&at))
    }

    /// Every annotation the answer takes off its page.
    pub(super) fn removed(&self) -> BTreeSet<ObjectId> {
        self.hidden.map_or_else(BTreeSet::new, |hidden| {
            hidden
                .at
                .iter()
                .copied()
                .filter(|at| self.removes(*at))
                .collect()
        })
    }

    /// Whether the answer keeps the annotation on its page, written with flags that show it.
    fn shows(&self, at: ObjectId) -> bool {
        self.written.contains(&at)
    }
}

/// Whether §12.5.3's Table 167 has an annotation drawn at rest on the screen or on paper.
///
/// `Hidden` keeps it from both; `NoView` from the screen, whatever `ToggleNoView` shows under a
/// pointer; a clear `Print` from paper, the annotation asked about being one with an appearance
/// stream; and `Invisible` from both on a subtype no reader has a handler for.
fn drawn_somewhere(document: &Document, annotation: &Dictionary) -> bool {
    const INVISIBLE: i64 = 1;
    const PRINT: i64 = 1 << 2;
    let flags = document
        .get_key(annotation, "F")
        .as_integral()
        .unwrap_or_default();
    let unknown = || {
        document
            .get_key(annotation, "Subtype")
            .as_name()
            .is_none_or(|subtype| {
                !super::super::relocated_by_default::TABLE_171
                    .iter()
                    .any(|known| known.as_bytes() == subtype.as_bytes())
            })
    };
    let hidden = flags & HIDDEN != 0 || (flags & INVISIBLE != 0 && unknown());
    !hidden && (flags & NO_VIEW == 0 || flags & PRINT != 0)
}

/// Why the marks of an annotation the flag row removes go with it.
const TAKEN_BY_THE_FLAG_ROW: &str = "its flags kept it from the screen, from paper or from both \
     (ISO 32000-2 \u{a7}12.5.3's Table 167), and the configuration's answer at \
     annotations/printable-and-visible removes such an annotation, so painting its marks on a page \
     would show what the producer hid";

/// Why a kept mark no device drew is refused rather than painted.
///
/// Only a configuration that shows the hidden annotations it can reaches this: one that removes them
/// has [`TAKEN_BY_THE_FLAG_ROW`]'s answer.
const DRAWN_ON_NO_DEVICE: &str = "an annotation to be removed states flags under which ISO 32000-2 \
     \u{a7}12.5.3's Table 167 draws it on neither the screen nor paper. Putting its marks in the \
     page's content would show everybody what its producer showed nobody, so they are not kept, \
     and this configuration does not accept losing them";

/// What the pages draw once the edits of their own content are made, which is what marks relocated
/// onto one go over.
#[derive(Clone, Copy)]
struct ContentKept<'a> {
    /// The pages photographed, whose content and resources are the photograph's.
    substitutes: Option<&'a Substitutes>,
    /// The content streams written as this reader drew them.
    as_drawn: Option<&'a super::super::as_drawn::Drawn>,
    /// The part the file is held to, whose limits marks put into a page's content must keep.
    target: Target,
}

impl<'a> ContentKept<'a> {
    /// How many graphics states `page`'s content leaves open, and the resources its names are in.
    ///
    /// # Errors
    ///
    /// [`Because::NotBuiltYet`] with the sentence that sends the page's marks to an appended page.
    fn kept_by(
        self,
        document: &Document,
        page: &'a pdf_model::Page,
        id: ObjectId,
    ) -> Result<(usize, &'a Dictionary), Because> {
        if let Some(photograph) = self
            .substitutes
            .and_then(|substitutes| substitutes.photographs.get(&id))
        {
            return Ok((0, &photograph.resources));
        }
        // The `q`/`Q` count must be taken over *all* of the page's content, so a part that
        // does not decode — an `LZWDecode` stream the reader does not implement, a damaged one —
        // would leave the count short and the closing stream unbalanced. That page's marks take an
        // appended page rather than a miscounted relocation (trap 5: an unsupported input stays
        // loud). §7.8.2 concatenates the parts into the one sequence §8.4.2 is about.
        let content = preserve::content_as_written(document, page, self.as_drawn)
            .ok_or(Because::NotBuiltYet(CONTENT_DID_NOT_DECODE))?;
        let depth =
            preserve::producer_open_depth(document, &content, &page.resources, self.target)?;
        if page
            .dict
            .get("Contents")
            .is_some_and(|stated| !preserve::contents_are_references(document, stated))
        {
            return Err(Because::NotBuiltYet(preserve::CONTENTS_NOT_REFERENCED));
        }
        Ok((depth, &page.resources))
    }
}

/// Decides, per page, which forbidden-annotation marks relocate onto the producer's page.
///
/// **The construction `doc/adr/1123` builds.** Marks are grouped by the page they were on, because
/// the `q`-prepend, the closing stream and the `/Contents` array are one edit per page however many
/// appearances land on it. A page whose producer content is unbalanced or too deeply nested, or
/// whose `/Contents` this cannot wrap, sends all of its marks to an appended page; a single
/// appearance an annotation the output shows would sit over sends only itself.
fn relocate_marks(
    document: &Document,
    site: &'static str,
    removals: &ForbiddenAnnotations,
    flags: &FlagAnswers<'_>,
    marks: &[(&RemovedAnnotation, preserve::Marks)],
    content: ContentKept<'_>,
    spare: &mut Spare,
) -> Result<RelocationPlan, Because> {
    let every = EveryPage::of(document);
    let mut plan = RelocationPlan {
        relocations: BTreeMap::new(),
        written: Vec::new(),
        rows: Vec::new(),
        fallback: Vec::new(),
    };
    // The marks in the order `marks_of` produced them — page order — grouped by page index so that
    // one page's edit is decided once. `BTreeMap` keeps the groups in page order for the report.
    let mut by_page: BTreeMap<usize, Vec<&(&RemovedAnnotation, preserve::Marks)>> = BTreeMap::new();
    for entry in marks {
        by_page.entry(entry.0.page).or_default().push(entry);
    }
    let mut left = MOST_OVERLAP_TESTS;
    for (page_index, group) in by_page {
        let fall_back = |plan: &mut RelocationPlan, reason: &'static str| {
            for (removed, marks) in group.iter().map(|entry| (entry.0, entry.1.clone())) {
                plan.fallback.push(Fallback::of(removed, marks, reason));
            }
        };
        // A page the model cannot resolve to an object of its own cannot be the one this edits, so
        // its marks take the appended page. This is `doc/adr/1099`'s mechanism, unchanged.
        let Some(page) = every.get(page_index) else {
            fall_back(&mut plan, PAGE_NOT_RESOLVED);
            continue;
        };
        let Some(page_id) = page.id else {
            fall_back(&mut plan, PAGE_NOT_RESOLVED);
            continue;
        };
        let (depth, resources) = match content.kept_by(document, page, page_id) {
            Ok(kept) => kept,
            Err(Because::NotBuiltYet(reason)) => {
                fall_back(&mut plan, reason);
                continue;
            }
            Err(other) => return Err(other),
        };
        let staying = Staying::on(document, page, &removals.at, flags);
        let mut on_page: Vec<preserve::OnPage> = Vec::new();
        let mut relocated_rows: Vec<Preserved> = Vec::new();
        let mut taken: BTreeSet<Vec<u8>> = BTreeSet::new();
        for (removed, marks) in group.iter().map(|entry| (entry.0, entry.1.clone())) {
            let Some(rect) = annotation_rect(document, removed.at) else {
                // §12.5.5 fits the appearance to the /Rect, so a mark whose landing rectangle
                // cannot be read is one whose overlap this cannot judge — it takes the appended page.
                plan.fallback
                    .push(Fallback::of(removed, marks, NO_RECTANGLE_TO_JUDGE));
                continue;
            };
            let rect = preserve::normalise_rect(rect);
            // One painted after these marks is over them in the page's content too; one painted
            // before them would come to lie over what it was under.
            if let Err(reason) = staying.lets_into_the_page(removed.at, rect, &mut left) {
                plan.fallback.push(Fallback::of(removed, marks, reason));
                continue;
            }
            on_page.push(preserve::OnPage::of(
                document, resources, &marks, rect, &mut taken,
            ));
            relocated_rows.push(Preserved {
                site,
                subject: annotation_subject(removed, &marks),
                pages: vec![page_index],
                placement: preserve::PLACEMENT_ON_PAGE,
                face: SetIn::NoText,
                declined: None,
                outside_the_tree: false,
            });
        }
        if on_page.is_empty() {
            continue;
        }
        let (relocated, written) = preserve::relocate_a_page(document, depth, on_page, spare)?;
        plan.relocations.insert(page_id, relocated);
        plan.written.extend(written);
        plan.rows.extend(relocated_rows);
    }
    Ok(plan)
}

/// The annotations a picture of their page may be drawn with ([`super::super::fenced::TakenAlong`]):
/// each one `removals` takes whose marks the window shows and no annotation that stays lies under.
///
/// One the flag row hides or shows for the first time is not here: the window did not show it. Nor
/// is one whose picture is in a movie file, which no page of this reader's draws.
pub(in super::super) fn shown_and_removed(
    document: &Document,
    plan: &ArchivePlan,
    removals: &ForbiddenAnnotations,
    hidden: Option<&super::HiddenAnnotations>,
) -> BTreeMap<usize, BTreeSet<ObjectId>> {
    shown_beside(document, removals, &FlagAnswers::of(plan, hidden)).shown
}

/// The annotations the window shows of those a target forbids, by whether a picture of their page
/// may be drawn with them.
#[derive(Default)]
struct ShownBeside {
    /// Each page's (zero-based) annotations it may.
    shown: BTreeMap<usize, BTreeSet<ObjectId>>,
    /// The others, each with the reason: an annotation that stays was painted under it, or it was
    /// not compared with those that stay.
    left_out: BTreeMap<ObjectId, &'static str>,
}

/// [`shown_and_removed`], the flag row's answers read.
fn shown_beside(
    document: &Document,
    removals: &ForbiddenAnnotations,
    flags: &FlagAnswers<'_>,
) -> ShownBeside {
    let every = EveryPage::of(document);
    let mut found = ShownBeside::default();
    let mut staying: BTreeMap<usize, Staying> = BTreeMap::new();
    let mut left = MOST_OVERLAP_TESTS;
    for removed in &removals.removed {
        let annotation = document.get(removed.at);
        let (Some(page), Some(dict)) = (every.get(removed.page), annotation.as_dict()) else {
            continue;
        };
        let stated = document.get_key(dict, "F").as_integral().unwrap_or(0);
        if drew_nothing(document, removed)
            || stated & (HIDDEN | NO_VIEW) != 0
            || poster_from_the_movie(document, dict)
        {
            continue;
        }
        let Some(rect) = annotation_rect(document, removed.at) else {
            continue;
        };
        let staying = staying
            .entry(removed.page)
            .or_insert_with(|| Staying::on(document, page, &removals.at, flags));
        match staying.lets_into_the_page(removed.at, preserve::normalise_rect(rect), &mut left) {
            Ok(()) => {
                found
                    .shown
                    .entry(removed.page)
                    .or_default()
                    .insert(removed.at);
            }
            Err(reason) => {
                found.left_out.insert(removed.at, reason);
            }
        }
    }
    found
}

/// How many pairs of a removed annotation and one that stays are compared for one document.
///
/// Each removed annotation is compared with those that stay and were painted before it, so a page
/// that lists tens of thousands of each asks for their product. A bound rather than a reading
/// (`CLAUDE.md` principle 3): it is met by some eleven thousand of each on one page, and what is not
/// compared is kept on an appended page.
const MOST_OVERLAP_TESTS: usize = 1 << 26;

/// The annotations a conversion leaves on one page, for the question whether marks put into the
/// page's content would come to lie under one of them.
struct Staying {
    /// Where each annotation the page names is first in its list.
    places: BTreeMap<ObjectId, usize>,
    /// [`remaining_unhidden_rects`], in the list's order.
    remaining: Vec<(usize, [f32; 4])>,
}

impl Staying {
    /// What stays on `page` once `removed` and what the flag row takes are gone.
    fn on(
        document: &Document,
        page: &pdf_model::Page,
        removed: &BTreeSet<ObjectId>,
        flags: &FlagAnswers<'_>,
    ) -> Self {
        let listed = listed_annotations(document, page);
        let mut places = BTreeMap::new();
        for (place, id) in listed.iter().enumerate() {
            places.entry(*id).or_insert(place);
        }
        Self {
            places,
            remaining: remaining_unhidden_rects(document, &listed, removed, flags),
        }
    }

    /// Whether the marks of the annotation `own`, at `rect`, may go into the page's content, with
    /// `left` comparisons to spend.
    ///
    /// # Errors
    ///
    /// The sentence that sends them to an appended page: they were painted over an annotation the
    /// output keeps and would come to lie under it, or there are too many pairs to compare.
    fn lets_into_the_page(
        &self,
        own: ObjectId,
        rect: [f32; 4],
        left: &mut usize,
    ) -> Result<(), &'static str> {
        let before = match self.places.get(&own) {
            Some(own) => self.remaining.partition_point(|(place, _)| place < own),
            None => self.remaining.len(),
        };
        *left = left
            .checked_sub(before)
            .ok_or(preserve::TOO_MANY_ANNOTATIONS_TO_COMPARE)?;
        let mut painted_before = self.remaining.iter().take(before);
        if painted_before.any(|(_, other)| preserve::overlaps(rect, *other)) {
            return Err(preserve::REMAINING_ANNOTATION_OVER_THE_MARKS);
        }
        Ok(())
    }
}

/// The annotation objects a page's `/Annots` names, in the order this viewer paints them.
fn listed_annotations(document: &Document, page: &pdf_model::Page) -> Vec<ObjectId> {
    pdf_model::page_annots(document, &page.dict)
        .as_array()
        .map_or_default(|listed| listed.iter().filter_map(Object::as_reference).collect())
}

/// The normalised rectangles of the annotations that remain on a page and draw a mark there, each
/// with its place in the page's list.
///
/// The population `doc/adr/1120` section 4 fixes: every annotation the removal leaves behind
/// (`removed` is [`ForbiddenAnnotations::at`], and the flag row's own removal is `flags`'), that
/// §12.5.3's flags do not hide — clear of both `Hidden` (bit 2) and `NoView` (bit 6), as the output
/// states them, so one this conversion shows counts — with a rectangle to read. The standard states no
/// painting order among annotations; this viewer paints them in the order the page lists them, over
/// the page's content, and what the screen shows is what the archive keeps, so that order decides
/// which of them would come to lie over marks moved into the content (ADR 9871).
fn remaining_unhidden_rects(
    document: &Document,
    listed: &[ObjectId],
    removed: &BTreeSet<ObjectId>,
    flags: &FlagAnswers<'_>,
) -> Vec<(usize, [f32; 4])> {
    let mut out = Vec::new();
    for (place, id) in listed.iter().copied().enumerate() {
        #[cfg(test)]
        tests::READ.with(|read| read.set(read.get().saturating_add(1)));
        if removed.contains(&id) || flags.removes(id) {
            continue;
        }
        let Some(dict) = document.get(id).as_dict().cloned() else {
            continue;
        };
        // §12.5.3's Table 167: bit 2 is `Hidden` and bit 6 is `NoView`. An annotation set to
        // either draws nothing a reader sees, so it is not a mark the relocated appearance can go
        // under. An absent or non-integer `/F` states no flags and is neither.
        let stated = document.get_key(&dict, "F").as_integral().unwrap_or(0);
        if (stated & HIDDEN != 0 || stated & NO_VIEW != 0) && !flags.shows(id) {
            continue;
        }
        if let Some(rect) = annotation_rect(document, id) {
            out.push((place, preserve::normalise_rect(rect)));
        }
    }
    out
}

/// The `/Rect` of the annotation object `id`, or `None` where it states none this can read.
fn annotation_rect(document: &Document, id: ObjectId) -> Option<[f32; 4]> {
    stated_rect(document, document.get(id).as_dict()?)
}

/// One annotation's `/Rect` as four finite numbers, or `None` where it states none this can read.
pub(in super::super) fn stated_rect(
    document: &Document,
    annotation: &Dictionary,
) -> Option<[f32; 4]> {
    let rect = document.get_key(annotation, "Rect");
    let values = rect.as_array()?;
    if values.len() != 4 {
        return None;
    }
    let mut out = [0.0_f32; 4];
    for (slot, value) in out.iter_mut().zip(values) {
        let number = document.resolve(value).as_number()?;
        if !number.is_finite() {
            return None;
        }
        // A `/Rect` is device-independent points; the cast to the geometry the overlap test uses
        // loses no coordinate any page states at the scale annotations are placed.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a rectangle coordinate in points, compared at a rectangle's own scale"
        )]
        let number = number as f32;
        *slot = number;
    }
    Some(out)
}

/// §12.5.3's Table 167 `Hidden` flag: bit 2, counting from 1.
const HIDDEN: i64 = 1 << 1;

/// §12.5.3's Table 167 `NoView` flag: bit 6, counting from 1.
const NO_VIEW: i64 = 1 << 5;

/// Why a tagged document's marks take an appended page rather than the producer's own.
///
/// Relocated onto the producer's page, the marks would be content of a page the producer tagged
/// that no element of its tree describes; the owner's answer places them outside the tree on a page
/// this conversion appended, where nothing the producer described is beside them
/// (`doc/questions/A1011`, `doc/adr/3509`).
const TAGGED_PRODUCER_PAGE: &str = "this document describes its content in a structure tree, and \
     marks no structure element describes stand outside it as an artifact only on a page this \
     conversion appended, never among the producer's own tagged content";

/// Why a page with no object identity of its own takes the appended page for its marks.
const PAGE_NOT_RESOLVED: &str = "the page the annotation was on could not be resolved to an object \
     this conversion can add content to, so its marks take an appended page";

/// Why a mark whose landing rectangle cannot be read takes the appended page.
const NO_RECTANGLE_TO_JUDGE: &str = "the annotation states no rectangle ISO 32000-2 \u{a7}12.5.5 \
     could fit its appearance to, so whether a remaining annotation would sit over the relocated \
     marks cannot be judged, and they take an appended page";

/// Why a page whose own content does not fully decode takes the appended page for its marks.
const CONTENT_DID_NOT_DECODE: &str = "part of the producer's own page content does not decode — a \
     filter this reader does not implement, or a damaged stream — so the q/Q balance ISO 32000-2 \
     \u{a7}8.4.2 requires cannot be counted over all of it, and the marks take an appended page \
     rather than a relocation whose closing stream might be unbalanced";

/// The three requirements whose refusal a page of preserved marks answers: one removal takes the
/// annotations all three report (`doc/adr/2051` section 4).
pub(crate) const SUBTYPE_REQUIREMENTS: [&str; 4] = [
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
    "annotations/three-dimensional-only-in-engineering-files",
    "annotations/file-attachment-only-in-embedded-file-files",
];

/// Why a mark the window drew from something the converter does not decode is refused rather than
/// dropped quietly.
///
/// The one annotation this names is a movie whose Table 306 `/Poster` is `true`: a window that
/// shows video draws the movie's first picture over `/Rect` (`doc/adr/3609`), and neither a page's
/// content nor a picture of the page as this converter draws it holds that picture. Every other
/// annotation stating no appearance is drawn by [`drawn_here`] or draws nothing
/// ([`drew_nothing`]). So the annotation is named, and the row's second step decides.
const NO_APPEARANCE_TO_PRESERVE: &str = "this configuration answers an annotation ISO 19005 does \
     not admit by keeping its normal appearance on an appended page, and one of the annotations to \
     be removed states no normal appearance stream: what a window shows there is a picture taken \
     from the movie the annotation plays, which this converter does not decode. The report names \
     it. on-failure = \"discard\" at this site removes that annotation alone and keeps every \
     other's marks";

/// Why an appearance whose placement §12.5.5 cannot compute is refused.
const NO_PLACEMENT: &str = "an annotation to be removed states a normal appearance and neither it \
     nor the stream states a rectangle ISO 32000-2 \u{a7}12.5.5's algorithm can map onto, so there \
     is nowhere on a page to put the marks that is the producer's choice rather than this \
     program's";

/// Why an appearance on a page this converter cannot read is refused.
const NO_PAGE_FOR_THE_MARKS: &str = "an annotation to be removed sits on a page this converter \
     cannot read, so there is no page size to put its marks on";

/// Whether a removed annotation is one the window draws nothing for: it states no normal
/// appearance, and either no `/Subtype` (`doc/adr/3359`) or a subtype for which this reader's own
/// construction puts no mark on the page (`doc/adr/8470`).
///
/// ISO 32000-2 Table 166 makes `/Subtype` required, so an annotation stating none belongs to none
/// of Table 171's types and no reader has a handler for it; Table 167's `Invisible` flag then says
/// what a reader does with it — render it "using an appearance stream specified by its appearance
/// dictionary, if any" — and it specifies none.
///
/// An annotation with a subtype and no `/AP` is drawn by the window from
/// [`pdf_model::appearance::for_annotation`]'s construction, so that is what is asked, and an empty
/// stream is the construction for an annotation that draws nothing — a `Screen`, whose §12.5.6.18
/// and Table 190 state no artwork; `3D` and `RichMedia` at rest, whose artwork is clause 13's; a
/// `Movie` whose Table 306 movie dictionary states no `/Poster`. A `Sound`'s §12.5.6.16 icon is a
/// mark, and is kept ([`drawn_here`]). One construction is not asked: Table 306's `/Poster`
/// `true`, whose poster the page renderer leaves undrawn and a window that shows video draws from
/// the movie's first picture over `/Rect` (`doc/adr/3609`), so the window did draw something.
///
/// An appearance §12.5.5's algorithm has no rectangle to map onto is drawn nowhere either.
///
/// In every case the window drew nothing, so a `preserve` that keeps what the window drew keeps
/// nothing for it, and owes no page.
pub(super) fn drew_nothing(document: &Document, removed: &RemovedAnnotation) -> bool {
    let annotation = document.get(removed.at);
    let Some(annotation) = annotation.as_dict() else {
        return false;
    };
    if let Some(appearance) = removed.appearance {
        return document.get(appearance).as_stream().is_some_and(|stream| {
            pdf_model::appearance::placement(document, annotation, &stream.dict).is_none()
        });
    }
    if document.get_key(annotation, "Subtype").is_null() {
        return true;
    }
    !poster_from_the_movie(document, annotation)
        && pdf_model::appearance::for_annotation(document, annotation).is_some_and(|written| {
            written
                .stream
                .as_stream()
                .is_some_and(|stream| stream.data.is_empty())
        })
}

/// Whether a movie annotation's Table 306 `/Poster` is `true`: "the poster image shall be
/// retrieved from the movie file", which a window that shows video draws (`doc/adr/3609`).
fn poster_from_the_movie(document: &Document, annotation: &Dictionary) -> bool {
    let movie = document.get_key(annotation, "Movie");
    movie
        .as_dict()
        .is_some_and(|movie| matches!(document.get_key(movie, "Poster"), Object::Boolean(true)))
}

/// Each removed annotation's normal appearance, with §12.5.5's matrix and its page's geometry.
///
/// Where `discard` holds — the row's `on-failure = "discard"` (ADR 8942) — an annotation whose
/// marks no page can carry is handed to that step with the sentence naming why, and the others'
/// marks are still returned; otherwise the first such annotation refuses the conversion with it.
///
/// **An annotation the flag row removes has no marks to keep** (ADR 9551): §12.5.3's Table 167 kept
/// it off a device and the configuration's answer to that is its removal, so it is named with that
/// reason under either step. One drawn on no device under a row that shows it is a loss the step
/// decides.
fn marks_of<'a>(
    document: &Document,
    (removals, along): (&'a ForbiddenAnnotations, &BTreeSet<ObjectId>),
    flags: &FlagAnswers<'_>,
    discard: bool,
    spare: &mut Spare,
) -> Result<MarksFound<'a>, Because> {
    let tree = pdf_model::Pages::new(document);
    let mut out = Vec::new();
    let mut unkept = Vec::new();
    let mut drawn = Vec::new();
    for removed in &removals.removed {
        // What the window drew of one is already in its page's picture.
        if along.contains(&removed.at) || drew_nothing(document, removed) {
            continue;
        }
        if flags.removes(removed.at) {
            unkept.push(preserve::UnkeptMarks {
                at: removed.at,
                because: TAKEN_BY_THE_FLAG_ROW,
                left_out_of_the_picture: None,
                by_its_flags: true,
            });
            continue;
        }
        match marks_of_one(document, &tree, removed, spare, &mut drawn) {
            Ok(marks) => out.push((removed, marks)),
            Err(Because::NotBuiltYet(because)) if discard => {
                unkept.push(preserve::UnkeptMarks {
                    at: removed.at,
                    because,
                    left_out_of_the_picture: None,
                    by_its_flags: because == DRAWN_ON_NO_DEVICE,
                });
            }
            Err(because) => return Err(because),
        }
    }
    Ok(MarksFound {
        marks: out,
        unkept,
        drawn,
    })
}

/// What [`marks_of`] answers.
struct MarksFound<'a> {
    /// The marks a page will carry.
    marks: Vec<(&'a RemovedAnnotation, preserve::Marks)>,
    /// The annotations whose marks the row's second step took.
    unkept: Vec<preserve::UnkeptMarks>,
    /// The appearances this viewer drew for annotations whose file states none ([`drawn_here`]).
    drawn: Vec<(ObjectId, Object)>,
}

/// The subtype row this document failed whose second step names each annotation whose marks no page
/// carries on the statement page, where one does.
fn unkept_marks_stated_at(
    plan: &ArchivePlan,
    failed: &BTreeSet<&'static str>,
) -> Option<&'static str> {
    SUBTYPE_REQUIREMENTS.into_iter().find(|site| {
        failed.contains(site)
            && plan
                .preservations
                .iter()
                .any(|row| row.site == *site && row.statement.is_some())
    })
}

/// What this viewer draws for an annotation whose file states no normal appearance, as a form of
/// its own, or `None` where it draws nothing.
///
/// The window showed the icon or the picture, so the archive shows it, and the report says whose
/// drawing it is (`preserve::Painted::by_this_viewer`, ADR 9871). It is the construction the
/// appearance row writes for an annotation ISO 19005 admits
/// ([`pdf_model::appearance::for_annotation`]), whose `/BBox` is the annotation's own `/Rect`.
fn drawn_here(
    document: &Document,
    annotation: &Dictionary,
    spare: &mut Spare,
    written: &mut Vec<(ObjectId, Object)>,
) -> Result<Option<(ObjectId, Dictionary)>, Because> {
    let Some(built) = pdf_model::appearance::for_annotation(document, annotation) else {
        return Ok(None);
    };
    if !built.drawn {
        return Ok(None);
    }
    let form = super::annotations_and_attachments::streams_numbered(
        document,
        spare,
        written,
        built.stream,
    )?;
    let Some(dict) = form.as_stream().map(|stream| stream.dict.clone()) else {
        return Ok(None);
    };
    let id = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(preserve::NO_SPARE_OBJECT))?;
    written.push((id, form));
    Ok(Some((id, dict)))
}

/// One removed annotation's normal appearance, or the sentence naming why no page can carry it.
fn marks_of_one(
    document: &Document,
    tree: &pdf_model::Pages<'_>,
    removed: &RemovedAnnotation,
    spare: &mut Spare,
    drawn: &mut Vec<(ObjectId, Object)>,
) -> Result<preserve::Marks, Because> {
    let annotation = document
        .get(removed.at)
        .as_dict()
        .cloned()
        .ok_or(Because::NotBuiltYet(NO_APPEARANCE_TO_PRESERVE))?;
    if !drawn_somewhere(document, &annotation) {
        return Err(Because::NotBuiltYet(DRAWN_ON_NO_DEVICE));
    }
    let stated = removed.appearance.and_then(|appearance| {
        let stream = document.get(appearance);
        stream
            .as_stream()
            .map(|stream| (appearance, stream.dict.clone()))
    });
    let by_this_viewer = stated.is_none();
    let (appearance, stream) = match stated {
        Some(stated) => stated,
        None => drawn_here(document, &annotation, spare, drawn)?
            .ok_or(Because::NotBuiltYet(NO_APPEARANCE_TO_PRESERVE))?,
    };
    let placement = pdf_model::appearance::placement(document, &annotation, &stream)
        .ok_or(Because::NotBuiltYet(NO_PLACEMENT))?;
    let page = tree
        .get(removed.page)
        .ok_or(Because::NotBuiltYet(NO_PAGE_FOR_THE_MARKS))?;
    // A page stating no box this viewer can read is shown on the box it stands in with, and an
    // appended page states that one: the size the screen showed the marks at (ADR 9871).
    Ok(preserve::Marks {
        appearance,
        placement: [
            placement.a,
            placement.b,
            placement.c,
            placement.d,
            placement.e,
            placement.f,
        ],
        media_box: page.media_box,
        crop_box: page.crop_box,
        rotate: i64::from(page.rotate),
        painted: preserve::Painted {
            by_this_viewer,
            ..preserve::Painted::by(document, &annotation)
        },
    })
}

/// The `parameters` field of the removal's recorded action: what went, by name.
///
/// Empty where nothing was removed, which is what keeps a document needing no removal from
/// carrying an entry saying so.
pub(super) fn names_removed(removed: &[MisusedProperty]) -> String {
    if removed.is_empty() {
        return String::new();
    }
    let named: Vec<&str> = removed
        .iter()
        .take(MOST_NAMED)
        .map(|property| property.spelled.as_str())
        .collect();
    let rest = removed.len().saturating_sub(named.len());
    let tail = if rest == 0 {
        String::new()
    } else {
        format!(", and {rest} more")
    };
    format!(
        "these properties were removed because the predefined schema each names does not define \
         the value it held, which ISO 19005-2 clause 6.6.2.3.1 requires: {}{tail}. The conversion \
         report names each one, its namespace and the value that was there",
        named.join(", ")
    )
}

/// The parameters a discarded container's recorded action states, naming what went with it.
pub(super) fn names_discarded(removed: &[MisusedProperty]) -> String {
    if removed.is_empty() {
        return String::new();
    }
    let named: Vec<&str> = removed
        .iter()
        .take(MOST_NAMED)
        .map(|property| property.spelled.as_str())
        .collect();
    let rest = removed.len().saturating_sub(named.len());
    let tail = if rest == 0 {
        String::new()
    } else {
        format!(", and {rest} more")
    };
    format!(
        "an extension schema container that left out a field ISO 19005-2 clause 6.6.2.3.3 \
         requires, and that the file states nowhere, was discarded with every property it \
         described: {}{tail}. The conversion report names each one, its namespace and the value \
         that was there",
        named.join(", ")
    )
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the counts, object numbers and coordinates are of a page of four thousand annotations"
)]
mod tests {
    use super::{
        FlagAnswers, ForbiddenAnnotations, RemovedAnnotation, Staying, preserve, shown_beside,
    };
    use pdf_syntax::Document;
    use pdf_syntax::object::ObjectId;
    use std::cell::Cell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt::Write as _;

    thread_local! {
        /// How many entries of an `/Annots` array were read to say what stays on its page.
        pub(super) static READ: Cell<usize> = const { Cell::new(0) };
    }

    /// The first object number of an annotation in [`a_page_of`]'s document.
    const FIRST: u32 = 5;

    /// One page whose list has `forbidden` sounds first and `kept` squares after them, each sound
    /// with an appearance, none over another, and what the removal of the sounds takes.
    fn a_page_of(forbidden: u32, kept: u32) -> (Document, ForbiddenAnnotations) {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        let listed: String = (0..forbidden + kept).fold(String::new(), |mut listed, index| {
            let _ = write!(listed, "{} 0 R ", FIRST + index);
            listed
        });
        let mut object = |out: &mut String, body: &str| {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", offsets.len());
        };
        object(&mut out, "<< /Type /Catalog /Pages 2 0 R >>");
        object(&mut out, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
        object(
            &mut out,
            &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9000 200] /Annots [{listed}] >>"),
        );
        object(
            &mut out,
            "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Length 10 >>\nstream\n\
             0 0 1 1 re\nendstream",
        );
        for index in 0..forbidden + kept {
            let (subtype, bottom) = if index < forbidden {
                ("Sound", 10)
            } else {
                ("Square", 100)
            };
            let left = 2 * index;
            object(
                &mut out,
                &format!(
                    "<< /Type /Annot /Subtype /{subtype} /F 4 /AP << /N 4 0 R >> \
                     /Rect [{left} {bottom} {} {}] >>",
                    left + 1,
                    bottom + 1
                ),
            );
        }
        let start = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
            offsets.len() + 1
        );
        let at: BTreeSet<ObjectId> = (0..forbidden)
            .map(|index| ObjectId::new(FIRST + index, 0))
            .collect();
        let removed = at
            .iter()
            .map(|at| RemovedAnnotation {
                at: *at,
                page: 0,
                subtype: "Sound".to_owned(),
                appearance: Some(ObjectId::new(4, 0)),
                flags: None,
                marks_not_kept: None,
            })
            .collect();
        let removals = ForbiddenAnnotations {
            at,
            removed,
            drew_nothing: false,
        };
        (
            Document::open(out.into_bytes()).expect("the fixture opens"),
            removals,
        )
    }

    /// The flag row's answers for a document no annotation of which fails that row.
    fn nothing_hidden() -> FlagAnswers<'static> {
        FlagAnswers {
            hidden: None,
            shown: false,
            written: BTreeSet::new(),
        }
    }

    /// **A page's list is read once, however many of its annotations go** (`CLAUDE.md` principle 3).
    /// Read again for each of them, a file of some hundred kilobytes that lists forty thousand
    /// annotations takes hours.
    #[test]
    fn a_pages_list_is_read_once_however_many_annotations_leave_it() {
        let (document, removals) = a_page_of(2_000, 2_000);
        READ.with(|read| read.set(0));
        let shown = shown_beside(&document, &removals, &nothing_hidden());
        assert_eq!(shown.shown.get(&0).map(BTreeSet::len), Some(2_000));
        assert_eq!(READ.with(Cell::get), 4_000, "each entry of the list, once");
    }

    /// Marks past the comparisons one document may have take the appended page with a reason of
    /// their own, and one painted before everything that stays needs no comparison at all. Where no
    /// page can be appended, the picture leaves them out for that reason and the report says both.
    #[test]
    fn marks_past_the_comparisons_are_kept_on_an_appended_page() {
        let staying = Staying {
            places: BTreeMap::from([(ObjectId::new(1, 0), 0), (ObjectId::new(2, 0), 3)]),
            remaining: vec![(1, [0.0, 0.0, 1.0, 1.0]), (2, [5.0, 0.0, 6.0, 1.0])],
        };
        let (first, last) = (ObjectId::new(1, 0), ObjectId::new(2, 0));
        let mut left = 3;
        let beside = [2.0, 0.0, 3.0, 1.0];
        assert_eq!(staying.lets_into_the_page(last, beside, &mut left), Ok(()));
        assert_eq!(left, 1, "the two painted before it");
        assert_eq!(
            staying.lets_into_the_page(first, [0.0, 0.0, 9.0, 1.0], &mut left),
            Ok(())
        );
        assert_eq!(
            staying.lets_into_the_page(last, beside, &mut left),
            Err(preserve::TOO_MANY_ANNOTATIONS_TO_COMPARE)
        );
        assert_eq!(
            staying.lets_into_the_page(last, [0.0, 0.0, 2.0, 1.0], &mut 2),
            Err(preserve::REMAINING_ANNOTATION_OVER_THE_MARKS)
        );
        let unkept = preserve::UnkeptMarks {
            at: last,
            because: "no page can be appended",
            left_out_of_the_picture: Some(preserve::TOO_MANY_ANNOTATIONS_TO_COMPARE),
            by_its_flags: false,
        };
        assert_eq!(
            unkept.why(),
            format!(
                "no page can be appended; nor does a picture of the page take them, because {}",
                preserve::TOO_MANY_ANNOTATIONS_TO_COMPARE
            )
        );
    }
}
