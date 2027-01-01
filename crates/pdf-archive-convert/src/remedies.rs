//! The two configured remedies that reach a conversion: `derive` and `supply`.
//!
//! # What this file is
//!
//! [`super::config`] reads a configuration; [`super::decision`] answers requirements the converter
//! knows how to answer on its own. This file is the third thing: **an answer the *operator* gave**,
//! carried out over one document. Two kinds reach a conversion here, and they are the two the
//! owner's answers of 2026-09-12 opened:
//!
//! | kind | the owner's answer | what happens |
//! |---|---|---|
//! | `derive` | `A54` and `A55` | a declared program makes a new representation from content the document has |
//! | `supply` | `doc/pdf-a-mitigations.md` section 0.2 | the operator states a fact the document does not |
//!
//! # `derive` never runs anything here
//!
//! `A54`: [`pdf_transform::apply`] returns a [`ToolRequest`] and the **caller** runs it. So this file
//! builds requests out of the document and reads results the caller recorded; it opens no path,
//! reads no clock and starts no process. A pass with no recorded result for a request puts the
//! request in [`pdf_transform::Report::requested`] and leaves the requirement refused with
//! [`super::Because::AwaitingTool`] — which is not a failure, it is the first half of a two-pass
//! conversion the command-line program does in one command.
//!
//! # `derive` is impossible to get by accident
//!
//! `A55`, and the guardrails are in three places so that no one of them is the only one:
//!
//! - it is **never a default** — a site absent from the configuration is `stop`, and a site
//!   present without a `remedy` word is `stop`;
//! - it is **unreachable without the configuration naming the site *and* the tool** —
//!   [`super::ConfigError::DeriveWithoutTool`] refuses a site that names one and not the other, and
//!   [`super::Derivation`] cannot be constructed without a [`Tool`];
//! - what it produced is **reported per document in the words *this is derived, not original***
//!   ([`DERIVED_NOT_ORIGINAL`]) and **recorded in the file's own `xmpMM:History`**
//!   ([`derived_history`]).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{Outcome, Target};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;

use pdf_transform::tool::{Tool, ToolOutcome, ToolOutputs, ToolRequest, ToolResult};

use super::config::{
    Derivation, Placement, Resolution, Supplied, Supply, Winner, WriteModeSource,
    specification_name,
};
use super::configuration_names::{self, ConfigurationNames, configuration_names};
use super::decisions::Decisions;
use super::external::{ExternalData, external_stream_data};
use super::inks;
use super::report::{ConvertedTo, Derived, DerivedOutcome, Resolved, SuppliedFact};
use super::rewrite::Rewrite;
use super::sites::{SeparationUse, separation_uses};

/// The sentence `doc/questions/A55` requires a derived document's report to carry.
///
/// The owner's answer asks for it *in those words*: a derived artefact is "reported per document in
/// the words 'this is derived, not original'". A PDF/A file whose attachment has become a rendering
/// of itself is a *different document* from the one that went in; the converter may produce it, and
/// it may not pretend otherwise.
pub const DERIVED_NOT_ORIGINAL: &str = "this is derived, not original";

/// The sentence a `supply` remedy's report carries.
///
/// `doc/rfc/0007` section 5b.1's obligation, which is `supply`'s alone: nothing was lost, nothing
/// moved and nothing was computed — a person put their own knowledge into the file, and the report
/// and the file's own provenance both have to say so, because it is the one remedy *the converter*
/// cannot get wrong and *the operator* can.
pub const SUPPLIED_BY_THE_OPERATOR: &str = "this value is the operator's, not the document's";

/// [`SUPPLIED_BY_THE_OPERATOR`] where the fact supplied is which of the document's definitions of
/// an ink wins: the one supply that repaints marks, which ISO 32000-2 §8.6.6.4 makes certain on a
/// screen (ADR 9555).
pub(super) const RECOLOURED_BY_THE_OPERATOR: &str = "this value is the operator's, not the \
     document's: every mark painted through another definition of the colourant changes colour on \
     a screen, and on a press without that ink, to the chosen definition's";

/// Why a requirement whose tool has not been run yet is refused for this pass.
pub(super) const AWAITING_TOOL: &str = "a remedy in this configuration answers this requirement \
     with a program, and that program has not been run yet. `apply` returns the invocation as data \
     rather than starting a process (doc/questions/A54); the caller runs it through the shared \
     executor and applies again, which is what `quorra-transform archive` does in one command";

/// A derived PDF this converter converted to the outer target, whose pages are to be appended.
pub(super) struct AppendedFile {
    /// The requirement the derivation answers.
    pub(super) site: &'static str,
    /// The inner conversion's file.
    pub(super) bytes: Vec<u8>,
    /// The device colour families the file's own output intent licenses, which the archive's
    /// intent then has to license in its place.
    pub(super) families: Vec<pdf_archive::survey::DeviceFamily>,
    /// The losses the inner conversion took, which the outer report names (`doc/adr/3517`).
    pub(super) lost: super::Losses,
}

/// An embedded file a `preserve` row draws on appended pages (`super::drawn`).
pub(super) struct DrawnFile {
    /// The requirement the row answers.
    pub(super) site: &'static str,
    /// What is drawn.
    pub(super) drawn: Drawn,
    /// The device colour families its pages paint in, which the archive's intent licenses.
    pub(super) families: Vec<pdf_archive::survey::DeviceFamily>,
    /// The losses a PDF's conversion took, which the outer report names (`doc/adr/3517`); empty
    /// for an image, which is drawn rather than converted.
    pub(super) lost: super::Losses,
}

/// The two things a drawn attachment can be.
pub(super) enum Drawn {
    /// A PDF, converted by this converter to the outer target, whose pages are imported.
    Pdf(Vec<u8>),
    /// An image, drawn on one page of its own size.
    Image(super::drawn::Image),
}

/// One `[tool.…]` invocation this conversion needs, and what came back where anything did.
pub(super) struct Remedies {
    /// Invocations the caller has to perform before the conversion can proceed.
    pub(super) pending: Vec<ToolRequest>,
    /// The replacement bytes for each embedded file stream a tool derived.
    pub(super) derived: BTreeMap<ObjectId, Object>,
    /// The requirements a derivation answered at every place they failed.
    pub(super) derive_sites: BTreeSet<&'static str>,
    /// The file specifications whose derived attachment states `/AFRelationship /Alternative`.
    ///
    /// Part 4 only: ISO 19005-4 section 6.9 requires every embedded file's specification to state
    /// how the file relates to the document, and a file this converter derived from the
    /// producer's attachment is, in ISO 32000-2 §7.11.3's Table 43, an alternative representation
    /// of content the document carries. `A55`'s *derived, not original*, in the file's own words.
    pub(super) alternatives: BTreeSet<ObjectId>,
    /// The bytes the derived files this conversion converted hold, together, of the budget
    /// (`super::derived`, `doc/adr/2539`).
    pub(super) held: usize,
    /// Each derived PDF whose pages are appended (`derive:<tool>:append`), by the file
    /// specification of the attachment it was derived from.
    pub(super) appended: BTreeMap<ObjectId, AppendedFile>,
    /// Each embedded file a `preserve` row draws, by its file specification, or the sentence
    /// saying why it is not drawn (`super::drawn`).
    pub(super) drawn: BTreeMap<ObjectId, Result<DrawnFile, String>>,
    /// The attached PDFs kept as files of the part the target admits (`super::attached_pdfs`).
    pub(super) attached: super::attached_pdfs::AttachedPdfs,
    /// The bytes an operator's tool fetched for each stream that keeps its data outside the file.
    ///
    /// The seam `doc/adr/1199` built, reached from the other side: the embedding does not care
    /// who resolved the bytes, so these are merged with [`super::ArchivePlan::external_data`]
    /// before `super::external::embed` is asked for the rewrite (`doc/adr/1209`).
    pub(super) external: BTreeMap<ObjectId, std::sync::Arc<[u8]>>,
    /// The `/Subtype` the operator supplied for each embedded file stream.
    pub(super) supplied: BTreeMap<ObjectId, String>,
    /// The definition every `Separation` array naming one colourant is to agree on.
    pub(super) separations: BTreeMap<Vec<u8>, (Object, Object)>,
    /// The `/WMode` each embedded `CMap` stream's dictionary is to state, where the operator said
    /// the program's statement stands (`doc/adr/1286`).
    pub(super) stated_write_modes: BTreeMap<ObjectId, i64>,
    /// The whole replacement stream for each embedded `CMap` whose program is to state what its
    /// dictionary does, where the operator said the dictionary's statement stands.
    pub(super) restated_programs: BTreeMap<ObjectId, Object>,
    /// The `/Name` each optional content configuration stating none is given (`doc/adr/1952`).
    pub(super) configuration_names: ConfigurationNames,
    /// The whole replacement stream for each ICC profile given the text tags it lacked
    /// (`doc/adr/1990`).
    pub(super) supplied_profiles: BTreeMap<ObjectId, Object>,
    /// The role map entries the operator's table gives this document's unmapped structure types.
    pub(super) role_entries: Option<super::roles::RoleEntries>,
    /// The language tag the operator gave each of section 6.7.4's two sites (`doc/adr/2066`).
    pub(super) languages: BTreeMap<&'static str, String>,
    /// The operator's sentence for each structure field their `field-descriptions` names, by
    /// `super::prepare::field_key` (`doc/adr/2082`).
    pub(super) field_descriptions: BTreeMap<String, String>,
    /// The requirements a supplied fact answered, each with the rewrite that carries it out.
    pub(super) supply_sites: BTreeMap<&'static str, Rewrite>,
    /// The media-type `supply` sites an attachment outside the operator's table left unanswered,
    /// which its `unlisted` keeps refused (`doc/adr/3357`, `doc/adr/11616`).
    pub(super) unlisted_stopped: BTreeSet<&'static str>,
    /// What was derived, from what, and by which tool — `A55`'s per-document report.
    pub(super) derived_report: Vec<Derived>,
    /// What the operator stated, beside the requirement it answered.
    pub(super) supplied_report: Vec<SuppliedFact>,
    /// What an operator's tool fetched, beside the file specification the document wrote.
    pub(super) resolved_report: Vec<Resolved>,
}

impl Remedies {
    /// Nothing configured, which is every conversion until an operator's file says otherwise.
    pub(super) fn none() -> Self {
        Self {
            pending: Vec::new(),
            derived: BTreeMap::new(),
            derive_sites: BTreeSet::new(),
            alternatives: BTreeSet::new(),
            held: 0,
            appended: BTreeMap::new(),
            drawn: BTreeMap::new(),
            attached: super::attached_pdfs::AttachedPdfs::default(),
            external: BTreeMap::new(),
            supplied: BTreeMap::new(),
            separations: BTreeMap::new(),
            stated_write_modes: BTreeMap::new(),
            restated_programs: BTreeMap::new(),
            configuration_names: ConfigurationNames::default(),
            supplied_profiles: BTreeMap::new(),
            role_entries: None,
            languages: BTreeMap::new(),
            field_descriptions: BTreeMap::new(),
            supply_sites: BTreeMap::new(),
            unlisted_stopped: BTreeSet::new(),
            derived_report: Vec::new(),
            supplied_report: Vec::new(),
            resolved_report: Vec::new(),
        }
    }

    /// What the configuration's `derive` and `supply` answers do to this document.
    ///
    /// `input` is stage one's validation, and the population every remedy runs over is **its
    /// findings** rather than a walk of this converter's: which embedded file failed which rule is
    /// `pdf_archive`'s reading, and a second walk here would be a second reading of ISO 19005.
    ///
    /// `budget` is the caller's, and a derived PDF is converted under what is left of it once the
    /// derived files before it are charged (`super::derived`).
    pub(super) fn of(
        document: &Document,
        input: &pdf_archive::Report,
        plan: &super::ArchivePlan,
        (budget, decisions): (&pdf_transform::Budget, Decisions<'_>),
    ) -> Self {
        let mut out = Self::none();
        for derivation in &plan.derivations {
            out.derive(document, input, plan, (budget, decisions), derivation);
        }
        for supply in &plan.supplies {
            out.supply(document, input, plan.target, supply);
        }
        for resolution in &plan.resolutions {
            out.resolve(document, input, plan.target, resolution, &plan.tool_outputs);
        }
        out.keep_attached_pdfs(document, input, plan, (budget, decisions));
        out.draw(document, input, plan, (budget, decisions));
        out
    }

    /// The attached PDFs a row saying `attached-pdf = "convert"` keeps as files. A site a
    /// derivation answered is the derivation's.
    fn keep_attached_pdfs(
        &mut self,
        document: &Document,
        input: &pdf_archive::Report,
        plan: &super::ArchivePlan,
        within: (&pdf_transform::Budget, Decisions<'_>),
    ) {
        for site in super::prepare::ATTACHMENT_REQUIREMENTS {
            let asked = plan
                .preservations
                .iter()
                .any(|row| row.site == site && row.by_page && row.converts_attached_pdfs);
            if asked
                && !self.derive_sites.contains(site)
                && !self.appended.values().any(|file| file.site == site)
                && input.failures().any(|judgement| judgement.id == site)
            {
                let held = &mut self.held;
                let kept = super::attached_pdfs::AttachedPdfs::of(
                    document, input, plan, within, held, site,
                );
                self.attached.files.extend(kept.files);
                self.attached.outcomes.extend(kept.outcomes);
            }
        }
    }

    /// The embedded files a `preserve` row at an embedded-file site draws as pages.
    ///
    /// R15 (`doc/adr/2536`): a PDF is converted by [`super::derived::convert`] under the budget
    /// the derivations share, and an image is read by [`super::drawn::image`]; a text file is
    /// `super::prepare`'s to set. Run here rather than there because the device colour a drawn
    /// file paints in decides the output intent, which is prepared before any page is composed.
    /// A site a derivation answered draws nothing, because its files are the derivation's.
    fn draw(
        &mut self,
        document: &Document,
        input: &pdf_archive::Report,
        plan: &super::ArchivePlan,
        (budget, decisions): (&pdf_transform::Budget, Decisions<'_>),
    ) {
        for site in super::prepare::ATTACHMENT_REQUIREMENTS {
            let asked = plan.preservations.iter().any(|preservation| {
                preservation.site == site && preservation.by_page && preservation.draws_documents
            });
            if !asked
                || self.derive_sites.contains(site)
                || self.appended.values().any(|file| file.site == site)
                || !input.failures().any(|judgement| judgement.id == site)
            {
                continue;
            }
            let Ok((specifications, _)) = super::sites::objects_named(input, &[site]) else {
                continue;
            };
            // The same count bound `super::prepare` lays out under, so that no file is converted
            // that no page could then carry.
            for specification in specifications
                .into_iter()
                .filter(|at| {
                    !document.get(*at).as_dict().is_some_and(|dict| {
                        super::sites::keeps_its_files(document, dict, &self.attached.files)
                    })
                })
                .take(super::prepare::MOST_ATTACHMENTS_AS_PAGES)
            {
                let Some(bytes) = super::prepare::attached_bytes(document, specification) else {
                    continue;
                };
                let Some(shape) = super::drawn::shape_of(&bytes) else {
                    continue;
                };
                // Checked before the conversion it would make useless: a file drawn as appended
                // pages is the shape a tagged document refuses (`super::tagged`).
                let drawn = if super::tagged::describes_its_content(document)
                    && !super::tagged::marks_may_stand_outside(plan.authorised, plan.target)
                {
                    Err(super::tagged::DRAWN_FILE_IN_A_TAGGED_DOCUMENT.to_owned())
                } else if shape == super::drawn::Shape::Pdf {
                    super::derived::convert(
                        plan,
                        (budget, decisions),
                        &mut self.held,
                        &bytes,
                        Placement::Append,
                        "the PDF the embedded file holds",
                    )
                    .map(|converted| DrawnFile {
                        site,
                        families: super::derived::licensed_families(
                            &converted.bytes,
                            budget.limits,
                        ),
                        lost: converted.conversion.losses(),
                        drawn: Drawn::Pdf(converted.bytes),
                    })
                } else {
                    super::drawn::image(&bytes, shape, budget.max_pixels)
                        .map(|image| DrawnFile {
                            site,
                            families: vec![image.family],
                            lost: super::Losses::default(),
                            drawn: Drawn::Image(image),
                        })
                        .map_err(|not_drawn| not_drawn.to_string())
                };
                self.drawn.insert(specification, drawn);
            }
        }
    }

    /// One `preserve`-by-fetch site, over every stream whose data the file keeps outside itself.
    ///
    /// **Nothing is opened here and nothing is started**, which is `doc/questions/A54`'s shape and
    /// the reason this is a request rather than a fetch: the program travels in the request, the
    /// caller's executor runs it, and the bytes come back as data. What is handed to the program
    /// is the *file specification the document wrote*, on standard input — `doc/rfc/0007`
    /// section 4.1 keeps everything document-derived out of `args` — and what a fetcher may
    /// reach is the operator's own rule under the operator's own trust, which is the whole
    /// reason §7.11.5's URL is answered this way rather than by widening this program's
    /// (`doc/adr/1199`, `doc/adr/1209`).
    ///
    /// A stream stating the filter keys and no `/F` needs nothing fetched: §7.3.8.2's Table 5
    /// gives those keys meaning only through `/F`, so [`super::external`] answers it out of the
    /// file's own bytes and no request is made for it.
    fn resolve(
        &mut self,
        document: &Document,
        input: &pdf_archive::Report,
        target: Target,
        resolution: &Resolution,
        recorded: &ToolOutputs,
    ) {
        let Some(judgement) = input
            .failures()
            .find(|judgement| judgement.id == resolution.site)
        else {
            // The requirement is met; nothing in this file keeps its data outside it.
            return;
        };
        for stream in external_stream_data(document, input) {
            let names = match &stream.data {
                ExternalData::Named { shown, .. } => shown.clone(),
                ExternalData::AtUrl(url) => url.clone(),
                // `NoneNamed`: the data is in the file already and the removal alone answers the
                // requirement. `Unreadable`: a `/F` that is neither of §7.11.1's two forms names
                // no file any program could be asked for, so the refusal stands.
                ExternalData::NoneNamed | ExternalData::Unreadable => continue,
            };
            let request = request_for(
                &resolution.tool,
                judgement.id,
                target,
                stream.at,
                &names,
                std::sync::Arc::from(names.as_bytes()),
            );
            let Some(result) = recorded.get(&request.id) else {
                self.pending.push(request);
                continue;
            };
            let mut row = Resolved {
                site: judgement.id,
                names: names.clone(),
                object: format!("{} {}", stream.at.number, stream.at.generation),
                tool: resolution.tool.name.clone(),
                program: result.program.display().to_string(),
                bytes: result.output.len(),
                digest: result.digest.clone(),
                stderr: result.stderr.clone(),
                outcome: DerivedOutcome::Attached,
            };
            match &result.outcome {
                ToolOutcome::Produced => {
                    self.external
                        .insert(stream.at, std::sync::Arc::clone(&result.output));
                }
                ToolOutcome::Declined => row.outcome = DerivedOutcome::Declined,
                ToolOutcome::Failed(sentence) => {
                    row.outcome = DerivedOutcome::Failed(sentence.clone());
                }
            }
            self.resolved_report.push(row);
        }
    }

    /// One `derive` site, over every place its requirement failed.
    fn derive(
        &mut self,
        document: &Document,
        input: &pdf_archive::Report,
        plan: &super::ArchivePlan,
        (budget, decisions): (&pdf_transform::Budget, Decisions<'_>),
        derivation: &Derivation,
    ) {
        let (target, recorded) = (plan.target, &plan.tool_outputs);
        let Some(judgement) = input
            .failures()
            .find(|judgement| judgement.id == derivation.site)
        else {
            // The requirement is met; there is nothing to derive.
            return;
        };
        // A place list that is itself a prefix leaves the site unanswered, so its refusal stands.
        let Ok(streams) = embedded_streams(document, judgement) else {
            return;
        };
        if streams.is_empty() {
            return;
        }
        let mut answered = true;
        for (at, specification, name) in streams {
            let Some(stream) = document.get(at).as_stream().cloned() else {
                answered = false;
                continue;
            };
            let Some(bytes) = document.decoded_stream_data(&stream) else {
                // A stream this reader cannot decode is a fact about this program, and there is
                // nothing to hand a tool. The requirement keeps its own refusal.
                answered = false;
                continue;
            };
            let request = request_for(&derivation.tool, &derivation.site, target, at, &name, bytes);
            let Some(result) = recorded.get(&request.id) else {
                self.pending.push(request);
                answered = false;
                continue;
            };
            answered &= self.place(
                document,
                judgement.id,
                derivation,
                &stream,
                (at, specification),
                &name,
                result,
                (plan, budget, decisions),
            );
        }
        if answered {
            self.derive_sites.insert(judgement.id);
        }
    }

    /// One recorded result, checked and turned into the stream that replaces the attachment.
    ///
    /// Returns whether this place is answered. `doc/rfc/0007` section 4.2 is the whole of the
    /// checking: **what comes back is not trusted**, so the media type the tool declared is held
    /// against what it produced, and whatever survives that still goes through `doc/adr/0947`'s
    /// third stage, which re-opens the assembled output and holds it to the same target.
    ///
    /// A PDF that survives is converted before it is placed (`doc/rfc/0014` section 5's second
    /// stage, [`super::derived`]), and what is attached is that conversion's file. `at` is the
    /// embedded file stream and the file specification holding it, in that order; `nested` is
    /// the plan and the budget the conversion runs under.
    #[expect(
        clippy::too_many_arguments,
        reason = "every one is a different fact about the place this result answers — which \
                  requirement, which derivation, which stream, where it is, what it is called, \
                  and what the derived file is converted under — and a struct bundling them would \
                  be this function's arguments under another name"
    )]
    fn place(
        &mut self,
        document: &Document,
        site: &'static str,
        derivation: &Derivation,
        stream: &Stream,
        at: (ObjectId, ObjectId),
        name: &str,
        result: &ToolResult,
        nested: (&super::ArchivePlan, &pdf_transform::Budget, Decisions<'_>),
    ) -> bool {
        let tool = &derivation.tool;
        let (at, specification) = at;
        let was = document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .and_then(|subtype| subtype.as_str().map(str::to_owned));
        let mut row = Derived {
            site,
            attachment: name.to_owned(),
            was,
            tool: tool.name.clone(),
            program: tool.program.display().to_string(),
            expects: tool.expects.clone(),
            digest: result.digest.clone(),
            bytes: result.output.len(),
            stderr: result.stderr.clone(),
            outcome: DerivedOutcome::Attached,
            converted: None,
        };
        match &result.outcome {
            ToolOutcome::Produced => {}
            ToolOutcome::Declined => {
                row.outcome = DerivedOutcome::Declined;
                self.derived_report.push(row);
                return false;
            }
            ToolOutcome::Failed(sentence) => {
                row.outcome = DerivedOutcome::Failed(sentence.clone());
                self.derived_report.push(row);
                return false;
            }
        }
        if !produced_what_it_promised(&tool.expects, &result.output) {
            row.outcome = DerivedOutcome::NotWhatItPromised;
            self.derived_report.push(row);
            return false;
        }
        // Both sites this remedy answers require the embedded file to conform to a part of
        // ISO 19005, so what is attached is a PDF this converter converted rather than what the
        // tool returned: the tool's word is not the archive's (`doc/rfc/0014` section 5).
        if tool.expects != "application/pdf" {
            self.derived.insert(
                at,
                derived_stream(&stream.dict, &tool.expects, &result.output),
            );
            self.derived_report.push(row);
            return true;
        }
        let (plan, budget, decisions) = nested;
        let converted = match super::derived::convert(
            plan,
            (budget, decisions),
            &mut self.held,
            &result.output,
            derivation.placement,
            "the PDF the tool returned",
        ) {
            Ok(converted) => converted,
            Err(sentence) => {
                row.outcome = DerivedOutcome::NotConverted(sentence);
                self.derived_report.push(row);
                return false;
            }
        };
        row.converted = Some(ConvertedTo {
            target: converted.target.to_string(),
            placement: derivation.placement.word(),
            bytes: converted.bytes.len(),
            decided: converted
                .conversion
                .decided
                .iter()
                .map(|decided| decided.requirement)
                .collect(),
            lost: converted.conversion.losses().iter().collect(),
        });
        match derivation.placement {
            // `derive:<tool>:append`: the attachment goes and the converted file's pages are
            // appended, which `super::prepare` composes from these bytes. A specification naming
            // the one file under two keys is laid out once.
            Placement::Append => {
                self.appended
                    .entry(specification)
                    .or_insert_with(|| AppendedFile {
                        site,
                        families: super::derived::licensed_families(
                            &converted.bytes,
                            budget.limits,
                        ),
                        lost: converted.conversion.losses(),
                        bytes: converted.bytes,
                    });
            }
            Placement::Attach => {
                self.derived.insert(
                    at,
                    derived_stream(&stream.dict, &tool.expects, &converted.bytes),
                );
                if matches!(plan.target, Target::Four(_)) {
                    self.alternatives.insert(specification);
                }
            }
        }
        self.derived_report.push(row);
        true
    }

    /// One `supply` site, over every place its requirement failed.
    fn supply(
        &mut self,
        document: &Document,
        input: &pdf_archive::Report,
        target: Target,
        supply: &Supply,
    ) {
        let Some(judgement) = input
            .failures()
            .find(|judgement| judgement.id == supply.site)
        else {
            return;
        };
        match &supply.fact {
            Supplied::MediaTypes {
                by_extension,
                unlisted_general,
            } => {
                self.supply_media_types(document, judgement, by_extension, *unlisted_general);
            }
            Supplied::SeparationWinner(winner) => {
                self.agree_on_one_definition(document, judgement.id, *winner);
            }
            Supplied::WriteMode(source) => {
                self.agree_on_one_write_mode(document, judgement, *source);
            }
            Supplied::ConfigurationNames { template, repeated } => {
                self.name_configurations(document, judgement.id, (template, repeated.as_deref()));
            }
            Supplied::ProfileText {
                description,
                copyright,
            } => {
                let texts = super::icc::Texts {
                    description: description.as_deref(),
                    copyright: copyright.as_deref(),
                };
                self.supply_profile_text(document, judgement.id, texts);
            }
            Supplied::RoleMap { by_type, preset } => {
                self.supply_role_map(document, judgement.id, target, by_type, *preset);
            }
            Supplied::Language { tag } => {
                self.supply_language(judgement, tag);
            }
            Supplied::FieldDescriptions { by_field } => {
                self.supply_field_descriptions(document, judgement.id, by_field);
            }
        }
    }

    /// `embedded-files/associated-file-media-type`, answered by the operator's table of extensions.
    ///
    /// A file the table does not name is the key `unlisted`'s. `stop` keeps the requirement refused
    /// (`doc/adr/3357`). `discard` writes ISO 32000-2 §14.13.2's value for a type that is not known:
    ///
    /// > If the MIME type is not known, the value " application/octet-stream " shall be used.
    ///
    /// Nothing goes with it. What the stream states instead of a media type is named beside the value, in
    /// the report and in the file's history (`doc/adr/11616`). Where no file is the table's and none states
    /// such a word, the site is left to the decision table, whose answer is that same value.
    fn supply_media_types(
        &mut self,
        document: &Document,
        judgement: &pdf_archive::Judgement,
        by_extension: &[(String, String)],
        unlisted_general: bool,
    ) {
        // A place list that is itself a prefix leaves the site unanswered, so its refusal stands.
        let Ok(streams) = embedded_streams(document, judgement) else {
            return;
        };
        let mut facts: Vec<(ObjectId, SuppliedFact)> = Vec::new();
        let mut owed = false;
        for (at, _, name) in streams {
            let (subject, value) = if let Some(media_type) = for_extension(&name, by_extension) {
                owed = true;
                (name, media_type)
            } else {
                if !unlisted_general {
                    self.unlisted_stopped.insert(judgement.id);
                    return;
                }
                let held = document.get(at);
                let stated = held
                    .as_stream()
                    .map_or(Object::Null, |held| document.get_key(&held.dict, "Subtype"));
                if super::sites::states_a_media_type(&stated) {
                    continue;
                }
                let subject = if stated.is_null() {
                    name
                } else {
                    let Some(word) = word_stated(&stated) else {
                        self.unlisted_stopped.insert(judgement.id);
                        return;
                    };
                    owed = true;
                    format!("{name}, whose Subtype read {word}, which is no media type")
                };
                (subject, GENERAL_MEDIA_TYPE.to_owned())
            };
            facts.push((
                at,
                SuppliedFact {
                    site: judgement.id,
                    subject,
                    value,
                },
            ));
        }
        if !owed {
            return;
        }
        for (at, fact) in facts {
            self.supplied.insert(at, fact.value.clone());
            self.supplied_report.push(fact);
        }
        self.supply_sites
            .insert(judgement.id, Rewrite::SuppliedMediaType);
    }

    /// `graphics/separations-of-one-name-agree`, answered by the operator's choice of definition.
    ///
    /// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4 require every `Separation`
    /// array naming one colourant to state the same alternate space and the same tint transform.
    /// A file that states two has defined one ink twice, and ISO 32000-2 §8.6.6.4 makes the
    /// difference real on a screen: an additive device "never applies a process colourant
    /// directly; it always reverts to the alternate colour space", so the tint the page paints is
    /// whatever the transform in force says it is.
    ///
    /// **Which definition is right is not in the file**, which is why this is a `supply` and never
    /// a default. What the operator states is *which of the document's own definitions* the
    /// archive means; every byte written below is the producer's, and the report says that marks
    /// change colour ([`RECOLOURED_BY_THE_OPERATOR`]).
    fn agree_on_one_definition(&mut self, document: &Document, site: &'static str, winner: Winner) {
        let uses = separation_uses(document);
        let mut agreed: BTreeMap<Vec<u8>, (Object, Object)> = BTreeMap::new();
        for (colourant, of_this_ink) in inks::by_ink(&uses) {
            // One definition, by the reading the requirement is failed on: nothing disagrees, so nothing
            // is written. Past the bound on definitions the requirement keeps its own refusal.
            let Some(held) = inks::definitions(&of_this_ink, |left, right| {
                inks::same_definition(document, left, right)
            }) else {
                return;
            };
            let (Some((first, _)), true) = (held.first(), held.len() > 1) else {
                continue;
            };
            let chosen = match winner {
                Winner::First => first,
                Winner::MostUsed => most_used(&held).unwrap_or(first),
            };
            agreed.insert(
                colourant.to_vec(),
                (chosen.alternate.clone(), chosen.transform.clone()),
            );
            self.supplied_report.push(SuppliedFact {
                site,
                subject: format!(
                    "the colourant {} is defined {} time(s) in this file, in {} different ways",
                    String::from_utf8_lossy(colourant),
                    of_this_ink.len(),
                    held.len(),
                ),
                value: format!(
                    "the {} of them, which every Separation array naming it now states, so the \
                     marks painted through the others take its colour",
                    winner.word()
                ),
            });
        }
        if agreed.is_empty() {
            // Every colourant agrees with itself, so the failure is at something this reading of
            // §8.6.6.4's array shape did not reach — an array inside a stream this program cannot
            // decode, or one past the depth bound. The requirement keeps its own refusal.
            return;
        }
        self.separations = agreed;
        self.supply_sites.insert(site, Rewrite::SeparationAgreed);
    }
}

impl Remedies {
    /// `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires` and its part 4
    /// counterpart, answered by the operator's text for the tags a profile lacks.
    ///
    /// ISO 19005-2 and ISO 19005-4 section 6.2.4.2, each by its own reading of which edition a
    /// profile is held to ([`super::icc::Reading`], `doc/adr/2006`). The population is every `ICCBased` profile the requirement's
    /// own reading finds short, and the site is answered only where every one of them is a profile
    /// this reader draws through that lacks nothing but `desc` and `cprt`, and the operator stated
    /// a text for each tag missing — anything else keeps the refusal [`super::icc`] names. No
    /// colour transform reads either tag, so no colour moves; the report names each profile and
    /// the text it was given, and the file's `xmpMM:History` records them (`doc/adr/1990`).
    fn supply_profile_text(
        &mut self,
        document: &Document,
        site: &'static str,
        texts: super::icc::Texts<'_>,
    ) {
        let Some(reading) = super::icc::Reading::of_site(site) else {
            return;
        };
        let short = super::icc::ShortProfiles::of(document, reading);
        if short.supply_obstacle().is_some() {
            return;
        }
        let mut supplied = BTreeMap::new();
        let mut report = Vec::new();
        for (at, shortfall) in &short.text_only {
            let Object::Stream(stream) = document.get(*at) else {
                return;
            };
            let Some(data) = document.decoded_stream_data(&stream) else {
                return;
            };
            let Some(written) = super::icc::supplied_profile(&stream, &data, shortfall, texts)
            else {
                return;
            };
            supplied.insert(*at, written);
            for (missing, text, tag) in [
                (
                    shortfall.description,
                    texts.description,
                    "description (desc)",
                ),
                (shortfall.copyright, texts.copyright, "copyright (cprt)"),
            ] {
                if let (true, Some(text)) = (missing, text) {
                    report.push(SuppliedFact {
                        site,
                        subject: format!(
                            "the ICC profile in object {} {}, which carries no {tag} tag",
                            at.number, at.generation
                        ),
                        value: format!("the text \"{text}\", from the operator's configuration"),
                    });
                }
            }
        }
        self.supplied_profiles = supplied;
        self.supplied_report.extend(report);
        self.supply_sites.insert(site, Rewrite::ProfileTextSupplied);
    }

    /// `logical-structure/role-map-terminates-at-a-standard-type`, answered by the operator's
    /// `role-map`.
    ///
    /// ISO 19005-2 section 6.7.3.4. Answered only where every unmapped type in the tree is one the
    /// table names and the role map can take its entry; [`super::roles`] says what refuses. The
    /// report names each type and the standard type it was given, and `xmpMM:History` records them.
    /// A type the table does not name is answered by the `role-map-preset` the operator named,
    /// where there is one and it names the type, and the report says the entry is the preset's
    /// (`doc/questions/A2218`, ADR 6199).
    fn supply_role_map(
        &mut self,
        document: &Document,
        site: &'static str,
        target: Target,
        by_type: &[(String, String)],
        preset: Option<crate::RoleMapPreset>,
    ) {
        let part_two = matches!(target, Target::Two(_));
        let Some(entries) = super::roles::entries(document, part_two, by_type, preset) else {
            return;
        };
        for (from, to) in &entries.entries {
            let source = if by_type.iter().any(|(named, _)| named == from) {
                "from the operator's role-map".to_owned()
            } else {
                let word = preset.map_or("", crate::RoleMapPreset::word);
                format!("from the role-map-preset \"{word}\" the operator chose")
            };
            self.supplied_report.push(SuppliedFact {
                site,
                subject: format!("the structure type {from}, which maps to no standard type"),
                value: format!("the standard type {to}, {source}"),
            });
        }
        self.role_entries = Some(entries);
        self.supply_sites.insert(site, Rewrite::RoleMapSupplied);
    }

    /// Either of section 6.7.4's two sites, answered by the operator's language tag.
    ///
    /// ISO 19005-2 section 6.7.4. Which language a malformed `/Lang` meant is not in the file, and
    /// an archive of one producer's documents frequently does know it, so the operator states it
    /// once and every entry at the site that is not an identifier states it instead. The places
    /// are the validator's own findings, so the report names each one the site failed at; what
    /// writes them is the same restatement the loss answer uses, with this tag as its value
    /// (`doc/adr/2066`). A configuration's tag is held to BCP 47 when it is read. An entry that is
    /// the producer's own tag beside bytes with no character keeps that tag, so the operator's is
    /// not reported over it (`doc/adr/9814`).
    fn supply_language(&mut self, judgement: &pdf_archive::Judgement, tag: &str) {
        let site = judgement.id;
        let Some(rewrite) = super::decision::rewrite_for(site) else {
            return;
        };
        if let Outcome::Failed { places, total } = &judgement.outcome {
            for finding in places {
                if finding
                    .place
                    .name
                    .as_deref()
                    .is_some_and(|text| super::languages::tag_beside_undefined(text).is_some())
                {
                    continue;
                }
                self.supplied_report.push(SuppliedFact {
                    site,
                    subject: format!(
                        "the Lang entry {}, which is not a language identifier",
                        finding.place.name.as_deref().unwrap_or("stated")
                    ),
                    value: format!("the language identifier {tag}, from the operator's language"),
                });
            }
            if *total > places.len() {
                self.supplied_report.push(SuppliedFact {
                    site,
                    subject: format!(
                        "{} further Lang entries past the validator's bound",
                        total.saturating_sub(places.len())
                    ),
                    value: format!("the language identifier {tag}, from the operator's language"),
                });
            }
        }
        self.languages.insert(site, tag.to_owned());
        self.supply_sites.insert(site, rewrite);
    }

    /// `metadata/extension-schema-structure-fields-are-described`, answered by the operator's
    /// `field-descriptions`.
    ///
    /// ISO 19005-2 section 6.6.2.3.1, through section 6.6.2.3.3's Table 6. The population is the
    /// fields the producer's packets state and their value types leave out, read as the
    /// requirement's own row reads them; each one the table names is described with the
    /// operator's sentence and named in the report and in `xmpMM:History`. A field the table does
    /// not name keeps the converter's sentence, which is the site's answer without a
    /// configuration, so naming one's own fields never stops a document over somebody else's. A
    /// table naming none of this document's fields has answered nothing here, and the site keeps
    /// the table's statement (`doc/adr/2082`).
    fn supply_field_descriptions(
        &mut self,
        document: &Document,
        site: &'static str,
        by_field: &[(String, String)],
    ) {
        let mut named = BTreeMap::new();
        for field in super::prepare::undescribed_fields_in(document) {
            let key = super::prepare::field_key(&field.type_namespace, &field.local);
            let Some((_, sentence)) = by_field.iter().find(|(named, _)| *named == key) else {
                continue;
            };
            if named.insert(key.clone(), sentence.clone()).is_some() {
                continue;
            }
            self.supplied_report.push(SuppliedFact {
                site,
                subject: format!(
                    "the field {key} of the value type {}, which the type's description leaves out",
                    field.type_name
                ),
                value: format!(
                    "the description \"{sentence}\", from the operator's field-descriptions"
                ),
            });
        }
        if named.is_empty() {
            return;
        }
        self.field_descriptions = named;
        self.supply_sites
            .insert(site, Rewrite::ExtensionFieldDescribed);
    }

    /// `optional-content/configuration-names`, answered by the operator's wording.
    ///
    /// ISO 19005-2 section 6.9 and ISO 19005-4 section 6.10. Every configuration stating no
    /// `/Name` is given one, and the report names each beside the configuration it labels, so the
    /// archive says which labels are the operator's rather than the producer's. One that repeats
    /// an earlier one's name keeps it with a number, where the operator states the wording for
    /// that (`doc/adr/1952`, ADR 11580).
    fn name_configurations(
        &mut self,
        document: &Document,
        site: &'static str,
        (template, repeated): (&str, Option<&str>),
    ) {
        let Some(names) = configuration_names(document, template, repeated) else {
            return;
        };
        for given in &names.given {
            let which = if given.default {
                "the default optional content configuration"
            } else {
                "an optional content configuration in Configs"
            };
            let (states, key) = match &given.because {
                configuration_names::Because::None => {
                    ("states no Name".to_owned(), "name-template")
                }
                configuration_names::Because::Repeated(name) => (
                    format!("states the Name \"{name}\" of an earlier one"),
                    "repeated-name-template",
                ),
            };
            self.supplied_report.push(SuppliedFact {
                site,
                subject: format!("{which}, which {states}"),
                value: format!("the name \"{}\", from the operator's {key}", given.name),
            });
        }
        if !names.again.is_empty() {
            self.supplied_report.push(SuppliedFact {
                site,
                subject: format!(
                    "{} entries of Configs naming a configuration listed before",
                    names.again.len()
                ),
                value: "listed once: the configuration itself stands as it is".to_owned(),
            });
        }
        self.configuration_names = names;
        self.supply_sites.insert(site, Rewrite::ConfigurationNamed);
    }

    /// `fonts/embedded-cmap-states-its-own-write-mode`, answered by the operator's choice of which
    /// of a `CMap`'s two statements stands.
    ///
    /// The population is the requirement's findings: each names the `CMap` stream whose dictionary
    /// and program disagree. The program's value is read the way the requirement reads it,
    /// through `pdf_font`'s `CMap` parser, so the value written is the one the validator compares.
    ///
    /// **`stream` edits the producer's program, and only where it already states its mode.** The
    /// `/WMode … def` entry's digit is replaced by the dictionary's, which is a same-length edit
    /// inside the bytes the producer wrote; a program stating no mode states 0 by §9.7.5.1's
    /// default, and giving it an entry would be writing a line of `CMap` syntax this converter
    /// composed, so that `CMap` is left refused. Every value written is one the file already held.
    fn agree_on_one_write_mode(
        &mut self,
        document: &Document,
        judgement: &pdf_archive::Judgement,
        source: WriteModeSource,
    ) {
        // A place list that is itself a prefix leaves the site unanswered, so its refusal stands.
        let Ok(places) = super::sites::places_failed(judgement) else {
            return;
        };
        let mut answered = true;
        for place in places {
            let Some(at) = place.object else {
                answered = false;
                continue;
            };
            let Object::Stream(stream) = document.get(at) else {
                answered = false;
                continue;
            };
            let Some(program) = document.decoded_stream_data(&stream) else {
                answered = false;
                continue;
            };
            let programs = i64::from(pdf_font::cmap::CMap::parse(&program, None).wmode());
            let stated = document
                .get_key(&stream.dict, "WMode")
                .as_integral()
                .unwrap_or(0);
            let subject = format!(
                "the CMap in object {} {}, whose dictionary states WMode {stated} and whose \
                 program states {programs}",
                at.number, at.generation
            );
            match source {
                WriteModeSource::Program => {
                    self.stated_write_modes.insert(at, programs);
                    self.supplied_report.push(SuppliedFact {
                        site: judgement.id,
                        subject,
                        value: format!("the program's {programs}, which the dictionary now states"),
                    });
                }
                WriteModeSource::Stream => {
                    let Some(restated) = restate_program_write_mode(&program, stated)
                        .and_then(|bytes| restated_stream(&stream.dict, &bytes))
                    else {
                        answered = false;
                        continue;
                    };
                    self.restated_programs.insert(at, restated);
                    self.supplied_report.push(SuppliedFact {
                        site: judgement.id,
                        subject,
                        value: format!("the dictionary's {stated}, which the program now states"),
                    });
                }
            }
        }
        if answered {
            self.supply_sites
                .insert(judgement.id, Rewrite::WriteModeAgreed);
        }
    }
}

/// A `CMap` program with its `/WMode … def` entry's value replaced, where it states exactly one.
///
/// A same-length edit of one digit: Table 118 makes the value 0 or 1, and the program's own entry
/// is the only place it is written. `None` where the program states no entry, or more than one.
fn restate_program_write_mode(program: &[u8], mode: i64) -> Option<Vec<u8>> {
    let digit = match mode {
        0 => b'0',
        1 => b'1',
        _ => return None,
    };
    let key = b"/WMode";
    let mut found = None;
    let mut from = 0;
    while let Some(offset) = program
        .get(from..)?
        .windows(key.len())
        .position(|window| window == key)
    {
        let at = from.checked_add(offset)?;
        if found.is_some() {
            return None;
        }
        found = Some(at);
        from = at.checked_add(key.len())?;
    }
    let after = found?.checked_add(key.len())?;
    let value = after.checked_add(
        program
            .get(after..)?
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())?,
    )?;
    let current = *program.get(value)?;
    let next = program.get(value.checked_add(1)?).copied();
    if !matches!(current, b'0' | b'1') || next.is_some_and(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mut out = program.to_vec();
    *out.get_mut(value)? = digit;
    Some(out)
}

/// The `CMap` stream with its program replaced, re-encoded as one `FlateDecode`.
///
/// The dictionary is the producer's but for the three entries the new data changes together:
/// `/Filter`, `/DecodeParms` and `/Length`.
pub(super) fn restated_stream(dict: &Dictionary, program: &[u8]) -> Option<Object> {
    let encoded = flate_encode(program, super::COMPRESSION_LEVEL)?;
    let mut dict = dict.clone();
    dict.remove("DecodeParms");
    dict.remove("Length");
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// The definition the most `Separation` arrays state, ties going to the first in object order.
///
/// **Counted by definitions written, not by marks painted**, which is what
/// [`Winner::MostUsed`] documents and what an operator has to know: the file says how many times
/// each definition appears and says nothing about how much of any page each one covers.
fn most_used<'a, 'b>(held: &'b [(&'a SeparationUse, usize)]) -> Option<&'b &'a SeparationUse> {
    held.iter()
        .rev()
        .max_by_key(|(_, count)| *count)
        .map(|(use_, _)| use_)
}

/// Why an attachment the operator's media-type table does not name keeps its site refused.
///
/// The table's `unlisted = "stop"` is the operator's word for that attachment, and it outranks the
/// decision table's ISO 32000-2 §14.13.2 value, which would otherwise answer the site beside the
/// types the table supplied (`doc/adr/3357`). Under `discard` it is met where the stream states a value
/// in place of a type that is too long to be named in the file's history.
pub(super) const UNLISTED_STOPS: &str = "the configuration's media-type table names no type for \
     an attachment's extension, and the requirement stays refused for it: unlisted = \"stop\" asks \
     that, and under unlisted = \"discard\", which writes ISO 32000-2 \u{a7}14.13.2's \
     application/octet-stream, the file states a value in place of a type that is more than a history \
     entry holds";

/// ISO 32000-2 §14.13.2's value for a type that is not known.
const GENERAL_MEDIA_TYPE: &str = "application/octet-stream";

/// The longest word a stream states in place of a media type that is named in the file's history.
const LONGEST_WORD: usize = 256;

/// What a stream states in place of a media type, as the file writes it; `None` for a value that is no short
/// text, which a history entry would not keep whole.
fn word_stated(stated: &Object) -> Option<String> {
    let mut out = Vec::new();
    pdf_syntax::write::object(stated, &mut out).ok()?;
    (out.len() <= LONGEST_WORD)
        .then(|| String::from_utf8(out).ok())
        .flatten()
}

/// Every embedded file stream one judgement's findings name, with the file's own name.
///
/// A finding for an embedded file names the **file specification** object and the `/EF` key the
/// stream sits under, which is how `pdf_archive` records both rules this file answers. Resolving
/// the pair here rather than walking the document again is what keeps the population the
/// validator's.
///
/// **The pairs are every distinct place the requirement failed at**,
/// [`super::sites::places_failed`]'s, and not the thirty-two [`Outcome::Failed`] keeps
/// (`doc/adr/2616`). Each stream is taken once, by a set rather than a scan of what is held, so
/// a population of thousands of places is not a quadratic walk (trap 305).
///
/// # Errors
///
/// [`super::sites::PLACES_CUT_SHORT`] where the place list is itself a prefix.
fn embedded_streams(
    document: &Document,
    judgement: &pdf_archive::Judgement,
) -> Result<Vec<(ObjectId, ObjectId, String)>, super::decision::Because> {
    let places = super::sites::places_failed(judgement)?;
    let mut out: Vec<(ObjectId, ObjectId, String)> = Vec::new();
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    for place in places {
        let Some(specification) = place.object else {
            continue;
        };
        let object = document.get(specification);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let files = document.get_key(dict, "EF");
        let Some(files) = files.as_dict() else {
            continue;
        };
        let name = specification_name(document, dict);
        // The finding names the key where it knows it; where it does not, every key Table 43
        // admits is taken, which is the same population the requirement was failed over.
        let keys: Vec<&str> = match place.name.as_deref() {
            Some(named) if files.get(named).is_some() => vec![named],
            _ => vec!["F", "UF", "DOS", "Mac", "Unix"],
        };
        for key in keys {
            let Some(at) = files.get(key).and_then(Object::as_reference) else {
                continue;
            };
            if !seen.insert(at) {
                continue;
            }
            out.push((at, specification, name.clone()));
        }
    }
    Ok(out)
}

/// The media type the operator's table gives a file name, matched on its extension.
///
/// The comparison is on the last full stop onwards and is case-insensitive, because a file name is
/// a producer's string rather than a token: `INVOICE.XML` and `invoice.xml` are the same
/// attachment to everyone but a byte comparison.
fn for_extension(name: &str, table: &[(String, String)]) -> Option<String> {
    let at = name.rfind('.')?;
    let extension = name.get(at..)?.to_ascii_lowercase();
    table
        .iter()
        .find(|(suffix, _)| suffix.to_ascii_lowercase() == extension)
        .map(|(_, media_type)| media_type.clone())
}

/// One invocation, built from the tool's declaration and this attachment's bytes.
///
/// `{site}` and `{target}` are substituted here because both are the configuration's and the
/// caller's own words; `{in}` and `{out}` are left for the executor, which is the only thing with a
/// directory. **Nothing from the document reaches `args`** — `doc/rfc/0007` section 4.1 — and the
/// bytes travel in [`ToolRequest::input`].
fn request_for(
    tool: &Tool,
    site: &str,
    target: Target,
    at: ObjectId,
    name: &str,
    bytes: std::sync::Arc<[u8]>,
) -> ToolRequest {
    let args = tool
        .args
        .iter()
        .map(|argument| {
            argument
                .replace("{site}", site)
                .replace("{target}", &target.to_string())
        })
        .collect();
    ToolRequest {
        id: format!("{site}/{}/{}", at.number, at.generation),
        site: site.to_owned(),
        tool: tool.name.clone(),
        program: tool.program.clone(),
        args,
        input: bytes,
        expects: tool.expects.clone(),
        bounds: tool.bounds,
        delivery: tool.delivery(),
        subject: name.to_owned(),
    }
}

/// Whether what came back is what the tool promised.
///
/// `doc/rfc/0007` section 4.2's rule, and this version can check exactly one media type, which is
/// the only one the built site admits: a derived embedded file has to be a PDF, so `application/pdf`
/// is checked by opening it. Any other declared type is checked no further here — the tool's word
/// is taken for the bytes' *type*, and stage three's re-validation is what the file as a whole is
/// still held to.
fn produced_what_it_promised(expects: &str, bytes: &[u8]) -> bool {
    if expects != "application/pdf" {
        return true;
    }
    Document::open(std::sync::Arc::<[u8]>::from(bytes)).is_ok()
}

/// The embedded file stream a derived artefact replaces the original with.
///
/// Four edits, each for a reason the base standard states:
///
/// - the **data** is the tool's, unfiltered, with `/Filter` and `/DecodeParms` removed: what those
///   described was the producer's encoding of bytes that are no longer there;
/// - **`/Subtype`** becomes the media type the tool declared, which §7.11.4.1's Table 44 makes the entry's
///   value and which is now true of the bytes;
/// - **`/Params` `/Size`** is restated where the specification stated one, because Table 45 makes it
///   "\[t]he size of the uncompressed embedded file, in bytes" and the file's size has changed;
/// - **`/Params` `/CheckSum`** is removed: Table 45 makes it a checksum of the *uncompressed*
///   bytes, and the bytes it was taken over are not in the file any more. Recomputing it would be
///   writing this converter's digest where the producer's stood.
///
/// **The file's `/F` and `/UF` names are left exactly as the producer wrote them**, and that is a
/// choice with a cost. A derived attachment may now be a PDF under a name ending `.docx`, which is
/// misleading; renaming it would be this converter inventing a file name, which `doc/questions/A48`
/// puts on the far side of the line. The report and the file's own `xmpMM:History` say the
/// attachment is derived, which is the honest version of the same information.
pub(super) fn derived_stream(from: &Dictionary, media_type: &str, bytes: &[u8]) -> Object {
    let mut dict = from.clone();
    dict.remove("Filter");
    dict.remove("DecodeParms");
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(media_type.as_bytes())),
    );
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(bytes.len()).unwrap_or(i64::MAX)),
    );
    if let Some(Object::Dictionary(params)) = dict.get("Params") {
        let mut params = params.clone();
        params.remove("CheckSum");
        if params.get("Size").is_some() {
            params.insert(
                Name::new(&b"Size"[..]),
                Object::Integer(i64::try_from(bytes.len()).unwrap_or(i64::MAX)),
            );
        }
        dict.insert(Name::new(&b"Params"[..]), Object::Dictionary(params));
    }
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: bytes.to_vec().into(),
        decryption_failed: false,
    }))
}

/// The `xmpMM:History` parameters recording every derived artefact, where anything was derived.
///
/// `doc/questions/A55`: the fact that part of an archive is derived rather than original belongs in
/// the *file*, not only in a report somebody may not have kept. The sentence is
/// [`DERIVED_NOT_ORIGINAL`] verbatim, followed by what was derived, from what, and by which tool.
pub(super) fn derived_history(rows: &[Derived]) -> Option<String> {
    use std::fmt::Write as _;
    let mut attached = rows
        .iter()
        .filter(|row| row.outcome == DerivedOutcome::Attached)
        .peekable();
    attached.peek()?;
    let mut out = format!("{DERIVED_NOT_ORIGINAL}: ");
    for (index, row) in attached.enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let appended = row
            .converted
            .as_ref()
            .is_some_and(|converted| converted.placement == Placement::Append.word());
        let _ = write!(
            out,
            "the embedded file {} was {} {} derived from it by the tool {} ({}), SHA-256 {}",
            row.attachment,
            if appended {
                "removed, and its pages appended from"
            } else {
                "replaced by"
            },
            row.expects,
            row.tool,
            row.program,
            row.digest
        );
        if let Some(converted) = &row.converted {
            let _ = write!(
                out,
                ", which this converter converted to {}{} and placed by {}",
                converted.target,
                super::report::losing_clause(&converted.lost),
                converted.placement
            );
        }
    }
    Some(out)
}

/// The sentence a fetched stream's report and `xmpMM:History` carry.
///
/// `doc/rfc/0007` section 5b.1's obligation, in the shape this remedy needs it: what was written
/// into the stream is not the document's own bytes but what a program the operator declared
/// returned when it was handed the file specification the document wrote. A reader of the
/// archive has to be able to see that, because nothing in the file itself says it afterwards —
/// the whole point of the rewrite is that the bytes are now indistinguishable from any other
/// stream's (`doc/adr/1209`).
pub const FETCHED_BY_THE_OPERATORS_TOOL: &str =
    "this stream's data was fetched from outside the document, by the operator's own tool";

/// The `xmpMM:History` parameters recording every stream an operator's tool resolved.
pub(super) fn resolved_history(rows: &[Resolved]) -> Option<String> {
    use std::fmt::Write as _;
    let mut fetched = rows
        .iter()
        .filter(|row| row.outcome == DerivedOutcome::Attached)
        .peekable();
    fetched.peek()?;
    let mut out = format!("{FETCHED_BY_THE_OPERATORS_TOOL}: ");
    for (index, row) in fetched.enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let _ = write!(
            out,
            "the stream {} stated its data at {}, and {} byte(s) were fetched from there by the \
             tool {} ({}), SHA-256 {}",
            row.object, row.names, row.bytes, row.tool, row.program, row.digest
        );
    }
    Some(out)
}

/// The `xmpMM:History` parameters recording every fact the operator supplied.
///
/// `doc/rfc/0007` section 5b.1: `supply` carries an obligation the other four kinds do not, and this
/// is half of it — the file itself records that a human, not the document, is the value's source.
pub(super) fn supplied_history(rows: &[SuppliedFact]) -> Option<String> {
    use std::fmt::Write as _;
    if rows.is_empty() {
        return None;
    }
    let mut out = format!("{SUPPLIED_BY_THE_OPERATOR}: ");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let _ = write!(
            out,
            "the value {} was stated by the converting operator's configuration for {}, \
             answering {}",
            row.value, row.subject, row.site
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_is_matched_without_regard_to_case() {
        let table = vec![(".xml".to_owned(), "application/xml".to_owned())];
        assert_eq!(
            for_extension("INVOICE.XML", &table).as_deref(),
            Some("application/xml")
        );
        assert_eq!(for_extension("invoice.csv", &table), None);
        assert_eq!(for_extension("no-extension", &table), None);
    }

    #[test]
    fn a_tool_that_promised_a_pdf_and_returned_something_else_is_caught() {
        assert!(!produced_what_it_promised("application/pdf", b"not a pdf"));
        // A type this version cannot check is taken on the tool's word, and the output's own
        // verdict is what the file is still held to.
        assert!(produced_what_it_promised("text/csv", b"a,b,c"));
    }
}
