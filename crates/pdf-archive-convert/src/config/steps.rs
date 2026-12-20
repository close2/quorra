//! A site's ordered answer, `try = [...]`: `doc/rfc/0014` section 3, adopted by the owner in `A706`.
//!
//! # What a list is
//!
//! One word per step, of a closed grammar whose kind before the first colon is `doc/rfc/0007`
//! section 2's vocabulary: `stop`, `discard`, `append-statement`, `preserve`, `preserve:attach`,
//! `preserve:append`, `derive`, `derive:<tool>:attach`, `derive:<tool>:append`, `supply` and
//! `depart:<name>`. A bare `preserve` or `derive` reads the site's own keys (`placement`,
//! `tool`) exactly as `remedy` does, so `remedy = "x"` with `on-failure = "y"` is the list
//! `["x", "y"]` and a file written before the list existed reads unchanged.
//!
//! # How it is resolved
//!
//! **Against the target, when the file is read.** Each step is made into the row it would be on
//! its own and asked the questions [`super::check_rows`] asks every row; a step a target refuses
//! by name ([`ConfigError::NotBuiltThatWay`]) is passed over and listed with that sentence, which
//! is what lets one line serve six targets. The steps that remain are the row's answer, in order:
//! the first is its remedy and the second what is done with an object the first could not
//! answer. A list no step of which a target admits is an error at read time, so an answer that
//! could never act is found when the file is read rather than when a document arrives.
//!
//! # What this version carries out
//!
//! **Two steps per object**, which is what the executor holds: a keeping step, then `stop`,
//! `discard` or `append-statement` for each object it could not keep. Where a second step is
//! carried out is the executor's own list — the keeping steps whose outcome is reported per
//! object, [`super::keeps_per_object`]: the embedded-file rows' `preserve:append`
//! (`doc/adr/2536`), the packet rows' `preserve` with `original = "page"` (`doc/adr/2678`) and
//! the document-information rows' `preserve` with `unmapped = "carry"` (`doc/adr/2681`), and
//! `discard` alone after the forbidden-annotation rows' `preserve:append`, whose outcome is one
//! per annotation (ADR 8942) — and a second step anywhere else,
//! or a keeping step in second place, is refused by name rather than read and not done. A step
//! after one that never hands an object on (`stop`, `discard`, `append-statement`, `supply`) is
//! an error, because it would never be taken: `stop` is implicit at the end of every list.

use std::collections::BTreeMap;

use pdf_archive::Target;

use pdf_transform::tool::Tool;

use super::super::toml::Table;
use super::{ConfigError, Kind, Placement, Row, check_rows};

/// The step that takes a site's loss and states it on an appended page (`doc/rfc/0014` section 4).
pub(crate) const APPEND_STATEMENT: &str = "append-statement";

/// Why `append-statement` after a keeping step is built only where that step reports what it
/// could not keep one object at a time.
pub(crate) const STATED_ONLY_PER_OBJECT: &str = "after a step that keeps, the page \
     append-statement appends lists each object the keeping step could not keep, so it is built \
     where that step reports them one object at a time: the two embedded-file rows (ISO 19005-2 \
     section 6.8, ISO 19005-4 section 6.9), the three packet rows after preserve with original = \
     \"page\" (ISO 19005-2 section 6.6.2.1, ISO 19005-4 section 6.7.2.1) and the two \
     document-information rows after preserve with unmapped = \"carry\" (ISO 19005-4 section \
     6.1.3). As a site's first step, append-statement is built at every site whose discard takes \
     a loss the decision table names";

/// Why `append-statement` is passed over where the site's answer takes no loss (A1177).
pub(crate) const A_STATED_REWRITE_IS_NO_LOSS: &str = "this site's answer loses \
     nothing the decision table names: it is a rewrite the report and xmpMM:History state, and \
     the owner's answer A1177 keeps a stated rewrite off the page that lists losses, so the page \
     has nothing to list here and discard carries the rewrite out";

/// Why `append-statement` is passed over where `discard` takes no loss the decision table names.
pub(crate) const NO_LOSS_TO_STATE: &str = "discard at this site takes no loss the \
     decision table names, so the page that lists losses has nothing to list here";

/// The sites whose loss `append-statement` states one object losing one entry at a time: the
/// three halftone rows, one graphics state or halftone at a time (`doc/adr/2562`), and the
/// `ActualText` row, one structure element or property list at a time (`doc/adr/2892`).
///
/// Each removal is a `super::super::halftones` or `super::super::actual_text` population: every
/// object in it loses one entry, so the page states the object, the entry and the value the source
/// gave it. A page that cannot
/// be composed hands the objects to the step after it, `doc/rfc/0014` section 3's rule for a step
/// that fails, so `try = ["append-statement", "discard"]` takes the loss unstated rather than
/// refusing, and says so in the report.
pub(crate) const STATED_GRAPHICS: [&str; 4] = [
    "graphics/no-halftone-name",
    "graphics/halftone-type-is-one-or-five",
    "graphics/no-halftone-origin-in-a-graphics-state",
    "fonts/actual-text-states-no-private-use",
];

/// The font site whose loss `append-statement` states, one photographed page or one embedded face
/// at a time (`doc/adr/2600`).
///
/// The one `discard` this row resolves to carries the font bundle (`super::super::fonts`): each
/// photographed page and each face embedded with a loss is a record of its own in the report, so
/// the page lists those records, and a page that cannot be composed hands them to `discard` as
/// [`STATED_GRAPHICS`]' page does.
pub(crate) const STATED_FONTS: &str = "fonts/font-programs-embedded";

/// The content-stream site whose loss `append-statement` states, one run written as the number
/// this reader draws at a time (`doc/adr/2638`).
///
/// The `discard` this row resolves to writes the runs (`super::super::as_drawn`), each a record of
/// its own in the report with its pages, its stream, its bytes and its number, so the page lists
/// those records, and a page that cannot be composed hands them to `discard` as
/// [`STATED_GRAPHICS`]' page does.
pub(crate) const STATED_RUNS: &str = "graphics/only-operators-the-base-standard-defines";

/// The Type 3 width site whose loss `append-statement` states, one glyph procedure's width written
/// as its font's `/Widths` states it at a time (`doc/adr/2907`, `doc/adr/2917`).
///
/// The `discard` this row resolves to writes the widths (`super::super::type3_widths`), each a
/// record of its own in the report with its font, its glyph, its procedure, the operand the
/// producer wrote and the width written, so the page lists those records, and a page that cannot
/// be composed hands them to `discard` as [`STATED_RUNS`]' page does.
pub(crate) const STATED_TYPE3_WIDTHS: &str = "fonts/type3-glyph-procedures-state-their-width";

/// Whether `append-statement` at `site` states a loss reported per object by a record of the
/// site's own: [`STATED_GRAPHICS`], [`STATED_FONTS`], [`STATED_RUNS`] and [`STATED_TYPE3_WIDTHS`].
pub(crate) fn stated_by_its_records(site: &str) -> bool {
    STATED_GRAPHICS.contains(&site)
        || site == STATED_FONTS
        || site == STATED_RUNS
        || site == STATED_TYPE3_WIDTHS
}

/// Whether `append-statement` at `site` hands every object its page could not list to the step
/// after it: the sites [`stated_by_its_records`], every site whose loss the page states by the
/// places the validator found the requirement failed at (`super::stated_by_requirement`,
/// `doc/adr/3995`), and every site whose loss this document's decision there takes
/// (`super::stated_by_its_decision`, ADR 6973).
pub(crate) fn statement_hands_on(site: &str) -> bool {
    stated_by_its_records(site)
        || super::stated_by_requirement(site).is_some()
        || super::stated_by_its_decision(site).is_some()
}

/// Whether a step hands an object it could not answer to the next one, at this site.
///
/// [`Step::hands_on`], and `append-statement` where [`statement_hands_on`], whose page is one per
/// document and whose failure leaves every object it would have listed to the next step.
fn hands_on_at(step: Step<'_>, site: &str) -> bool {
    step.hands_on() || (step == Step::AppendStatement && statement_hands_on(site))
}

/// Why `depart:<name>` is passed over as a step.
const DEPARTURE_IS_ITS_OWN_TABLE: &str = "a departure is stated in its own [depart.\"…\"] table, \
     whose predicate decides which objects it covers, and this version reads no departure as a \
     step of a site's list";

/// Why a second step is refused where the executor carries none out.
const SECOND_STEP_UNBUILT: &str = "this version carries out a second step only after \
     preserve:append at the two embedded-file rows, whose outcome is one per file \
     (doc/adr/2536), and after preserve with original = \"page\" at the three packet rows, \
     whose outcome is one per replaced packet (doc/adr/2678), and after preserve with unmapped = \
     \"carry\" at the two document-information rows, whose outcome is one per entry \
     (doc/adr/2681), and only where that step is stop, \
     discard or append-statement; and after preserve:append at the four forbidden-annotation \
     rows, whose outcome is one per annotation, where that step is discard (ADR 8942); and after \
     append-statement at the three halftone rows (doc/adr/2562); anywhere else the list holds one \
     step and the implicit stop";

/// One step of a site's list this target does not admit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The site.
    pub site: String,
    /// The step, as the file wrote it.
    pub step: String,
    /// Why this target passes it over.
    pub why: &'static str,
}

/// What the page `append-statement` appends says was tried before the loss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// The step taken before `append-statement` for each object, where there was one.
    pub before: Option<String>,
    /// The steps this target passed over, each with its sentence.
    pub skipped: Vec<(String, &'static str)>,
}

/// One word of the grammar, read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step<'a> {
    Stop,
    Discard,
    AppendStatement,
    Preserve(Option<Placement>),
    Derive {
        tool: Option<&'a str>,
        placement: Option<Placement>,
    },
    Supply,
    Depart,
}

impl<'a> Step<'a> {
    /// The step a word names, or `None` for a word outside the grammar.
    fn parse(word: &'a str) -> Option<Self> {
        let mut parts = word.split(':');
        let kind = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        match (kind, rest.as_slice()) {
            ("stop", []) => Some(Self::Stop),
            ("discard", []) => Some(Self::Discard),
            (APPEND_STATEMENT, []) => Some(Self::AppendStatement),
            ("supply", []) => Some(Self::Supply),
            ("preserve", []) => Some(Self::Preserve(None)),
            ("preserve", [placement]) => {
                Placement::parse(placement).map(|p| Self::Preserve(Some(p)))
            }
            ("derive", []) => Some(Self::Derive {
                tool: None,
                placement: None,
            }),
            ("derive", [tool, placement]) if !tool.is_empty() => {
                Placement::parse(placement).map(|placement| Self::Derive {
                    tool: Some(tool),
                    placement: Some(placement),
                })
            }
            ("depart", [name]) if !name.is_empty() => Some(Self::Depart),
            _ => None,
        }
    }

    /// Whether an object this step could not answer is handed to the next one.
    ///
    /// `stop` refuses and `discard` always holds; `supply` writes the operator's fact or refuses
    /// with its own sentence, which this version hands to no later step.
    const fn hands_on(self) -> bool {
        matches!(self, Self::Preserve(_) | Self::Derive { .. })
    }
}

/// Reads `try`, checking it against `remedy` and `on-failure` and against the grammar.
///
/// Empty for a table stating no `try`, which then answers with `remedy` as it always has.
fn listed(tbl: &Table, site: &str) -> Result<Vec<String>, ConfigError> {
    let Some(value) = tbl.get("try") else {
        return Ok(Vec::new());
    };
    for other in ["remedy", "on-failure"] {
        if tbl.get(other).is_some() {
            return Err(ConfigError::TryBesideRemedy {
                line: tbl.line,
                site: site.to_owned(),
                other,
            });
        }
    }
    let Some(words) = value.as_list() else {
        return Err(ConfigError::WrongValue {
            line: tbl.line,
            site: site.to_owned(),
            key: "try".to_owned(),
            wanted: "a list of step words",
            found: value.kind(),
        });
    };
    if let Some(unknown) = words.iter().find(|word| Step::parse(word).is_none()) {
        return Err(ConfigError::UnknownStep {
            line: tbl.line,
            site: site.to_owned(),
            step: (*unknown).to_owned(),
        });
    }
    if words.is_empty() {
        return Err(ConfigError::NoStepAdmitted {
            line: tbl.line,
            site: site.to_owned(),
            target: "of any part".to_owned(),
            skipped: "the list is empty".to_owned(),
        });
    }
    Ok(words.into_iter().map(str::to_owned).collect())
}

/// The row one step makes on its own, or the sentence it is passed over with.
fn alone(row: &Row, step: Step<'_>) -> Result<Result<Row, &'static str>, ConfigError> {
    let mut alone = Row {
        on_failure: Kind::Stop,
        states_the_loss: false,
        steps: Vec::new(),
        skipped: Vec::new(),
        ..row.clone()
    };
    match step {
        Step::Stop => alone.remedy = Kind::Stop,
        Step::Discard => alone.remedy = Kind::Discard,
        Step::AppendStatement => {
            alone.remedy = Kind::Discard;
            alone.states_the_loss = true;
        }
        Step::Supply => alone.remedy = Kind::Supply,
        Step::Preserve(placement) => {
            alone.remedy = Kind::Preserve;
            alone.placement = placement.or(row.placement);
        }
        // Both placements are `doc/rfc/0014` section 5's stages: the derived file kept an
        // attachment, or converted and its pages appended (`doc/adr/2539`), each the row a
        // `remedy = "derive"` with that `placement` makes.
        Step::Derive { tool, placement } => {
            alone.remedy = Kind::Derive;
            alone.tool = tool.map(str::to_owned).or_else(|| row.tool.clone());
            alone.placement = placement.or(row.placement);
            // `A55`'s guardrail, for the step as for the remedy: the site and the tool, both.
            if alone.tool.is_none() {
                return Err(ConfigError::DeriveWithoutTool {
                    line: row.line,
                    site: row.site.clone(),
                });
            }
        }
        Step::Depart => return Ok(Err(DEPARTURE_IS_ITS_OWN_TABLE)),
    }
    Ok(Ok(alone))
}

/// The row a `try` list resolves to at one target, with the steps it passed over recorded.
///
/// # Errors
///
/// [`ConfigError::NoStepAdmitted`] where the target admits no step, [`ConfigError::StepNeverReached`]
/// for a step after one that never hands an object on, [`ConfigError::NotBuiltThatWay`] for a
/// second step the executor does not carry out, and any error a step's own row is (an undeclared
/// tool, a `derive` naming none).
fn resolved(row: &Row, tools: &BTreeMap<String, Tool>, target: Target) -> Result<Row, ConfigError> {
    let mut admitted: Vec<(&str, Step<'_>, Row)> = Vec::new();
    let mut skipped: Vec<(String, &'static str)> = Vec::new();
    for word in &row.steps {
        // `listed` parsed every word already; one that does not parse here is still named.
        let Some(step) = Step::parse(word) else {
            return Err(ConfigError::UnknownStep {
                line: row.line,
                site: row.site.clone(),
                step: word.clone(),
            });
        };
        let candidate = match alone(row, step)? {
            Ok(candidate) => candidate,
            Err(why) => {
                skipped.push((word.clone(), why));
                continue;
            }
        };
        match check_rows(std::slice::from_ref(&candidate), tools, target) {
            Ok(()) => admitted.push((word.as_str(), step, candidate)),
            Err(ConfigError::NotBuiltThatWay { why, .. }) => skipped.push((word.clone(), why)),
            Err(other) => return Err(other),
        }
    }
    let Some((first_word, first, mut resolved)) = admitted.first().cloned() else {
        return Err(ConfigError::NoStepAdmitted {
            line: row.line,
            site: row.site.clone(),
            target: target.to_string(),
            skipped: skipped
                .iter()
                .map(|(step, why)| format!("{step}: {why}"))
                .collect::<Vec<_>>()
                .join("; "),
        });
    };
    if let Some((second_word, second, _)) = admitted.get(1) {
        if !hands_on_at(first, &row.site) {
            return Err(ConfigError::StepNeverReached {
                line: row.line,
                site: row.site.clone(),
                step: (*second_word).to_owned(),
                after: first_word.to_owned(),
            });
        }
        let carried = super::keeps_per_object(&resolved)
            || (super::keeps_marks_per_annotation(&resolved) && *second == Step::Discard)
            || (first == Step::AppendStatement && statement_hands_on(&row.site));
        if second.hands_on() || (!carried && *second != Step::Stop) {
            return Err(ConfigError::NotBuiltThatWay {
                line: row.line,
                site: row.site.clone(),
                asked: format!("the step {second_word:?} after {first_word:?}"),
                why: SECOND_STEP_UNBUILT,
            });
        }
        resolved.on_failure = match second {
            Step::Discard | Step::AppendStatement => Kind::Discard,
            _ => Kind::Stop,
        };
        resolved.states_the_loss |= *second == Step::AppendStatement;
        if let Some((third_word, _, _)) = admitted.get(2) {
            return Err(ConfigError::StepNeverReached {
                line: row.line,
                site: row.site.clone(),
                step: (*third_word).to_owned(),
                after: (*second_word).to_owned(),
            });
        }
    }
    resolved.skipped = skipped;
    Ok(resolved)
}

/// What a row's statement page says was tried, where the row's loss is stated.
///
/// The encryption row's `preserve` with `record` naming the page states its loss there as its own
/// first act, so nothing is tried before it (`doc/adr/9062`).
pub(super) fn statement(row: &Row) -> Option<Statement> {
    if super::keeps_the_claim(row) && row.claim_on_page {
        return Some(Statement {
            before: None,
            skipped: row.skipped.clone(),
        });
    }
    row.states_the_loss.then(|| Statement {
        before: (row.remedy != Kind::Discard).then(|| step_word(row)),
        skipped: row.skipped.clone(),
    })
}

/// The step word a row's first step is written as.
fn step_word(row: &Row) -> String {
    match (row.remedy, row.placement, row.tool.as_deref()) {
        (Kind::Preserve, Some(placement), _) => format!("preserve:{}", placement.word()),
        (Kind::Derive, placement, Some(tool)) => format!(
            "derive:{tool}:{}",
            placement.unwrap_or(Placement::Attach).word()
        ),
        (kind, _, _) => kind.word().to_owned(),
    }
}

/// One `[site."…"]` table read into a [`Row`]: its `remedy`, its `try`, and the keys both read.
pub(super) fn site_row(tbl: &Table, site: String) -> Result<Row, ConfigError> {
    let (remedy, states_first) = super::site_remedy(tbl, &site)?;
    let steps = listed(tbl, &site)?;
    let mut row = super::row(tbl, site, remedy)?;
    row.states_the_loss |= states_first;
    row.steps = steps;
    Ok(row)
}

/// Resolves every row stating `try`, in place.
pub(super) fn resolve_all(
    sites: &mut [Row],
    tools: &BTreeMap<String, Tool>,
    target: Target,
) -> Result<(), ConfigError> {
    for row in sites.iter_mut().filter(|row| !row.steps.is_empty()) {
        // A site this target does not bind is never asked, so its list is read for its words
        // and not resolved: a step a part that binds the site would refuse is no error here.
        if super::requirement_binds(&row.site, target) {
            *row = resolved(row, tools, target)?;
        } else {
            row.steps.clear();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pdf_archive::{Flavour, Level, Target};

    use super::super::{ConfigError, Configuration, Kind, Placement};

    const TWO_B: Target = Target::Two(Level::B);
    const SITE: &str = "embedded-files/embedded-file-is-itself-pdfa";

    fn listing(keys: &str) -> String {
        format!("[site.\"{SITE}\"]\n{keys}\n")
    }

    #[test]
    fn a_list_passes_over_the_step_the_target_does_not_admit_and_lists_it() {
        let text = listing(r#"try = ["preserve:attach", "preserve:append", "append-statement"]"#);
        let config = Configuration::read(&text, TWO_B).expect("the list reads");
        let skipped = config.skipped();
        assert_eq!(skipped.len(), 1, "{skipped:?}");
        assert_eq!(skipped[0].step, "preserve:attach");
        let rows = config.preservations(TWO_B);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(
            rows[0].by_page,
            "preserve:append is the first admitted step"
        );
        assert_eq!(rows[0].no_page_carries, Kind::Discard);
        let statement = rows[0].statement.as_ref().expect("the loss is stated");
        assert_eq!(statement.before.as_deref(), Some("preserve:append"));
        assert_eq!(statement.skipped.len(), 1);
    }

    #[test]
    fn remedy_with_on_failure_is_the_two_step_list() {
        let listed = Configuration::read(
            &listing(r#"try = ["preserve:append", "append-statement"]"#),
            TWO_B,
        )
        .expect("the list reads");
        let keyed = Configuration::read(
            &listing(
                "remedy = \"preserve\"\nplacement = \"append\"\non-failure = \"append-statement\"",
            ),
            TWO_B,
        )
        .expect("the keys read");
        assert_eq!(listed.preservations(TWO_B), keyed.preservations(TWO_B));
    }

    #[test]
    fn a_derived_file_appended_as_pages_is_the_row_its_keys_make() {
        // `doc/rfc/0014` section 5's third stage is built (`doc/adr/2539`), so the step is read
        // as `remedy = "derive"` with `placement = "append"` and passed over at no target.
        let tool = "[tool.to-pdf]\nprogram = \"/usr/bin/true\"\nargs = [\"{in}\", \"{out}\"]\n\
                    expects = \"application/pdf\"\ntimeout = \"60s\"\noutput-limit = \"1MiB\"\n";
        let listed = Configuration::read(
            &format!("{}{tool}", listing(r#"try = ["derive:to-pdf:append"]"#)),
            TWO_B,
        )
        .expect("the list reads");
        let keyed = Configuration::read(
            &format!(
                "{}{tool}",
                listing("remedy = \"derive\"\ntool = \"to-pdf\"\nplacement = \"append\"")
            ),
            TWO_B,
        )
        .expect("the keys read");
        assert!(listed.skipped().is_empty(), "{:?}", listed.skipped());
        let derivations = listed.derivations(TWO_B);
        assert_eq!(derivations.len(), 1, "{derivations:?}");
        assert_eq!(derivations[0].placement, Placement::Append);
        assert_eq!(derivations, keyed.derivations(TWO_B));
    }

    #[test]
    fn a_list_beside_a_remedy_is_an_error_naming_the_site() {
        let error =
            Configuration::read(&listing("remedy = \"discard\"\ntry = [\"discard\"]"), TWO_B)
                .expect_err("both forms");
        assert!(
            matches!(error, ConfigError::TryBesideRemedy { ref site, .. } if site == SITE),
            "{error}"
        );
    }

    #[test]
    fn a_word_outside_the_grammar_is_named() {
        let error = Configuration::read(&listing(r#"try = ["keep"]"#), TWO_B).expect_err("unknown");
        assert!(
            matches!(error, ConfigError::UnknownStep { ref step, .. } if step == "keep"),
            "{error}"
        );
    }

    #[test]
    fn an_unknown_on_failure_word_is_named_rather_than_read_as_stop() {
        let error = Configuration::read(
            &listing("remedy = \"preserve\"\nplacement = \"append\"\non-failure = \"drop\""),
            TWO_B,
        )
        .expect_err("unknown");
        assert!(
            matches!(error, ConfigError::UnknownRemedy { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_list_no_step_of_which_the_target_admits_is_an_error_at_read_time() {
        // A stated rewrite, which A1177 keeps off the page, so the one step is passed over
        // (`doc/adr/3995`).
        let text = "[site.\"metadata/xmp-character-data-only-in-simple-values\"]\n\
                    try = [\"append-statement\"]\n";
        let error = Configuration::read(text, TWO_B).expect_err("nothing admitted");
        assert!(
            matches!(error, ConfigError::NoStepAdmitted { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_step_after_one_that_always_holds_is_never_reached() {
        let error =
            Configuration::read(&listing(r#"try = ["discard", "append-statement"]"#), TWO_B)
                .expect_err("unreached");
        assert!(
            matches!(error, ConfigError::StepNeverReached { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_keeping_step_in_second_place_is_refused_by_name() {
        let text = format!(
            "{}[tool.to-pdf]\nprogram = \"/usr/bin/true\"\nargs = [\"{{in}}\", \"{{out}}\"]\n\
             expects = \"application/pdf\"\ntimeout = \"60s\"\noutput-limit = \"1MiB\"\n",
            listing(r#"try = ["preserve:append", "derive:to-pdf:attach"]"#)
        );
        let error = Configuration::read(&text, TWO_B).expect_err("not carried");
        assert!(
            matches!(error, ConfigError::NotBuiltThatWay { .. }),
            "{error}"
        );
    }

    #[test]
    fn a_site_the_target_does_not_bind_reads_its_list_and_asks_nothing() {
        let text = format!(
            "[site.\"{SITE}-in-the-plain-profile\"]\ntry = [\"preserve:attach\", \"preserve:append\"]\n"
        );
        let config = Configuration::read(&text, Target::Four(Flavour::F)).expect("never asked");
        assert_eq!(
            config.preservations(Target::Four(Flavour::F)),
            [] as [crate::config::Preservation; 0]
        );
    }
}
