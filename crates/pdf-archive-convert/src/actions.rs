//! ISO 19005-2 sections 6.4.1, 6.5.1 and 6.5.2, ISO 19005-4 sections 6.4.1, 6.6.1 and 6.6.3:
//! the actions a target does not admit, taken out of the file.
//!
//! # One walk, three rewrites
//!
//! The three acts the parts ask for are different enough to be counted apart and alike enough to
//! be computed once, because they all read ISO 32000-2 §12.6's action trees:
//!
//! | rewrite | what goes |
//! |---|---|
//! | [`Rewrite::ForbiddenActionRemoved`] | an action whose type the part forbids, out of the tree it sits in |
//! | [`Rewrite::AdditionalActionsRemoved`] | an `/AA` entry, or the keys of one the part does not admit |
//! | [`Rewrite::WidgetActionEntryRemoved`] | the `/A` of a widget annotation or field dictionary |
//!
//! # What a removal may not leave behind
//!
//! §12.6.2's Table 196 gives an action a `/Next` —
//!
//! > The next action or sequence of actions that shall be performed after the action represented
//! > by this dictionary.
//!
//! — so an action removed from the middle of a chain would take the permitted actions behind it
//! with it. ADR 0947's second rule forbids that: nothing is changed that no failed requirement
//! asked for, and a `GoTo` behind a `Launch` is failing nothing. So a removed action's `/Next`
//! **takes its place**, which leaves the surviving actions in the order §12.6.2's NOTE 1 states
//! them:
//!
//! > Actions within each Next array are executed in order, each followed in turn by any actions
//! > specified in its Next entry, and so on recursively.
//!
//! Promoting a subtree therefore preserves that order exactly, and the one position that cannot
//! hold what comes back — an entry Table 196 types as a single action dictionary, with two
//! survivors to put in it — takes the first and hands the rest to *its* `/Next`, which is the
//! same sentence read the other way.
//!
//! # The fence
//!
//! Removing a dictionary entry invents no mark: every operator of every content stream crosses
//! this rewrite byte for byte, and what changes is what a reader *does* when a user clicks, which
//! is not something the page shows. `CLAUDE.md`'s fourth amendment makes provenance the test, and
//! nothing here writes a mark of any provenance at all (ADR 1175).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{
    ActionHolder, AdditionalActions, action_admitted, action_entry_admitted, action_sites,
    additional_actions_admitted, annotation_trigger,
};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use pdf_archive::Target;

use super::decision::{Because, Decision};
use super::report::Decided;
use super::rewrite::Rewrite;
use pdf_transform::json::Value;

/// How far a `/Next` chain is followed before it is treated as unbounded.
///
/// The validator's own bound, for its reason: a chain this long describes no document anybody
/// wrote, and following one in a hostile file is the shape of an exhaustion attack.
const MAX_DEPTH: usize = 32;

/// Why an action nothing can name is not removed.
///
/// §12.5.2's Table 166 and §12.7.4.1's Table 228 describe dictionaries a file normally writes as
/// objects, and files exist that write one directly into its parent. This rewrite acts on objects,
/// so there is nothing for it to replace — the same limit `prepare_forbidden_annotations` states.
const REMOVAL_FROM_A_DIRECT_HOLDER: &str = "an action a target does not admit is held by a \
     dictionary written directly into its parent rather than as an object of its own, and the \
     rewrite that removes one acts on objects. Nothing here can reach it";

/// Why a chain too long to follow stops the conversion.
const CHAIN_TOO_LONG: &str = "an action chain in this document is longer than the thirty-two \
     links this converter follows, so what survives the removal cannot be worked out without \
     following it further. ISO 32000-2 \u{a7}12.6.2's NOTE 1 recommends a processor guard against \
     self-referential actions, and this is that guard";

/// How much work the rebuild of every action chain in one document may do: one unit for each
/// action entered and one for each surviving action a removal moves into a tail (`doc/adr/5622`).
///
/// [`Walk::survivors`] enters an action object once per position, so a chain that names one
/// action twice costs it once; what the allowance bounds is the rest. A removed action's survivors
/// take its place in its parent's tail, so a `/Next` array naming one removed action twice holds
/// its survivors twice, and thirty levels of that hold two to the thirtieth — §12.6.2 performs
/// them all, and no rebuild of that sequence is a file anybody could write. Positions are rebuilt
/// one by one, so the allowance is also what bounds many holders naming one long chain. A million
/// units is two for each of half a million holders' actions, past any document this converter has
/// been given; the tails it lets live at once hold at most that many objects.
const REBUILD_ALLOWANCE: usize = 1 << 20;

/// Why a rebuild past [`REBUILD_ALLOWANCE`] stops the conversion.
const REBUILD_PAST_ALLOWANCE: &str = "the action chains in this document name their actions so \
     many times over that the actions left after a removal, performed in ISO 32000-2 \
     \u{a7}12.6.2's order, are more than this converter rebuilds: a Next array that names one \
     removed action twice performs what follows it twice, and the count doubles at every such \
     level. Nothing is written in place of a sequence that cannot be written";

/// Why an action tree that comes back to itself stops the conversion.
const SELF_REFERENTIAL: &str = "an action in this document reaches itself through its own Next \
     chain, so there is no order in which the survivors of a removal would be performed. ISO \
     32000-2 \u{a7}12.6.2's NOTE 1 says self-referential actions ought not be executed more than \
     once, and a converter cannot decide which once";

/// Why one action reached from two chains that need different tails stops the conversion.
const SHARED_ACTION_TWO_TAILS: &str = "one action dictionary is performed from two places whose \
     removals leave different actions to follow it, so its Next entry would have to hold two \
     different sequences at once. Splitting the object would write an action dictionary this \
     document does not contain";

/// One action, or one action-holding entry, that this conversion took out.
///
/// **A list rather than a count**, for the reason [`super::prepare::RemovedAnnotation`] is one: an
/// action that is gone leaves nothing in the output to notice, and an operator who authorised
/// *buttons stop doing things* is owed the list of buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedAction {
    /// The zero-based page the holder was on, where it was on one.
    pub page: Option<usize>,
    /// The kind of dictionary the entry was written in.
    pub holder: &'static str,
    /// The entry it was reached through — `OpenAction`, `A`, `AA /U`, `Names /JavaScript`.
    pub entry: String,
    /// What went: the action's `/S`, or the words for an entry removed whole.
    pub what: String,
    /// Which of the three acts removed it, so that each can be counted apart.
    pub by: Rewrite,
}

impl RemovedAction {
    /// One removed action as JSON.
    pub(super) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("holder".to_owned(), Value::text(self.holder.to_owned())),
            ("entry".to_owned(), Value::text(self.entry.clone())),
            ("removed".to_owned(), Value::text(self.what.clone())),
            ("rewrite".to_owned(), Value::text(self.by.word().to_owned())),
        ];
        if let Some(page) = self.page {
            fields.insert(0, ("page".to_owned(), Value::count(page)));
        }
        Value::Object(fields)
    }

    /// The holder's name, as the report prints it.
    const fn name_of(holder: ActionHolder) -> &'static str {
        match holder {
            ActionHolder::Catalog => "the document catalog",
            ActionHolder::Page => "a page",
            ActionHolder::Widget => "a widget annotation",
            ActionHolder::Field => "a form field",
            ActionHolder::Annotation => "an annotation",
            ActionHolder::OutlineItem => "an outline item",
        }
    }
}

/// What one object restates once the removals are worked out.
#[derive(Debug, Clone)]
pub(super) enum Edit {
    /// One entry restated, or removed where the value is `None`.
    Entry {
        /// The key whose value changes, which is always one this file names.
        key: &'static str,
        /// The new value, or `None` where the key goes.
        value: Option<Object>,
        /// Which rewrite asked for it, so the rewriter applies only what a decision wanted.
        by: Rewrite,
    },
    /// The whole dictionary restated, which is what a filtered `/AA` object becomes.
    ///
    /// An `/AA` whose keys are being filtered is an object whose *remaining* entries are the
    /// producer's and whose removed ones may be spelled with bytes no key literal here names,
    /// so what crosses is the dictionary rather than a list of keys to take out.
    Whole {
        /// The dictionary the object is to hold.
        dict: Dictionary,
        /// Which rewrite asked for it.
        by: Rewrite,
    },
}

impl Edit {
    /// Which rewrite asked for this edit.
    pub(super) const fn by(&self) -> Rewrite {
        match self {
            Self::Entry { by, .. } | Self::Whole { by, .. } => *by,
        }
    }
}

/// Every edit the action clauses ask of this document, worked out once.
#[derive(Debug, Default)]
pub(super) struct Removals {
    /// The entries each object restates, in the order they are applied.
    pub(super) edits: BTreeMap<ObjectId, Vec<Edit>>,
    /// Every action and every entry that went, for the report.
    pub(super) removed: Vec<RemovedAction>,
    /// What only the annotations a subtype row removes perform: those holders, and the action
    /// objects their trees reach that no kept holder's tree reaches too.
    gone: BTreeSet<ObjectId>,
    /// Whether an `/AA` entry the two entry rows took out named a trigger its holder's table
    /// defines, or was a shape the tables do not read ([`fires_at`], ADR 6125).
    took_a_trigger: bool,
}

impl Removals {
    /// How many places one of the three rewrites took something out of.
    pub(super) fn places(&self, rewrite: Rewrite) -> usize {
        self.removed.iter().filter(|row| row.by == rewrite).count()
    }

    /// Whether every place a requirement failed at goes with an annotation a subtype row removes.
    ///
    /// The validator names each failed action by its own object and an entry written into its
    /// holder by the holder's, and its walk visits a shared action once, under whichever holder
    /// came first — so a place is the removal's only where no kept holder's tree reaches it. A
    /// set cut short, a place naming no object, or nothing named at all is the action rows'
    /// own case, answered as before.
    pub(super) fn answered_by_removal(&self, named: &pdf_archive::Named) -> bool {
        !named.cut_short()
            && !named.elsewhere()
            && !named.objects().is_empty()
            && named.objects().is_subset(&self.gone)
    }
}

/// The requirement identifiers the three rewrites answer, so that a rule departed from or met
/// asks for nothing.
///
/// A rule whose requirement is not among the document's failures is **not in force here**: a
/// conversion that removed an `/AA` no requirement had reported would be changing what nothing
/// asked to change, which is ADR 0947's second rule.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per rule, the shape `Authorisations` takes for the same reason: a rule \
              added to the table is then a compile error everywhere it has to be answered rather \
              than a word nobody matched. The lint's remedy \u{2014} a set \u{2014} is what that \
              declines"
)]
struct InForce {
    /// Whether any of the six action-type rows failed.
    types: bool,
    /// Whether ISO 19005-2 section 6.5.2's row failed.
    additional_forbidden: bool,
    /// Whether ISO 19005-4 section 6.6.3's row failed.
    additional_restricted: bool,
    /// Whether both parts' section 6.4.1 row failed.
    entry_on_widget: bool,
}

/// The six rows whose answer is an action of a forbidden type removed.
const TYPE_ROWS: [&str; 6] = [
    "actions/no-launch-multimedia-or-form-actions",
    "actions/no-deprecated-set-state-or-no-op-actions",
    "actions/no-javascript-action",
    "actions/no-optional-content-or-view-action",
    "actions/optional-content-or-view-action-only-in-engineering-files",
    "actions/named-action-is-page-navigation",
];

impl InForce {
    /// Which rules this document's failures put in force.
    fn of(failed: &BTreeSet<&'static str>) -> Self {
        Self {
            types: TYPE_ROWS.iter().any(|id| failed.contains(id)),
            additional_forbidden: failed.contains("actions/no-additional-actions-dictionary"),
            additional_restricted: failed.contains(
                "actions/additional-actions-outside-widgets-hold-only-annotation-triggers",
            ),
            entry_on_widget: failed.contains("forms/no-action-on-widget-or-field"),
        }
    }

    /// Whether anything at all is to be done.
    const fn any(&self) -> bool {
        self.types
            || self.additional_forbidden
            || self.additional_restricted
            || self.entry_on_widget
    }
}

/// The rows whose answer is an `/AA` entry or a widget's `/A` taken out.
const ENTRY_ROWS: [&str; 3] = [
    "actions/no-additional-actions-dictionary",
    "actions/additional-actions-outside-widgets-hold-only-annotation-triggers",
    "forms/no-action-on-widget-or-field",
];

/// The rows whose answer is the removal [`prepare`] reads first: ISO 19005-2 and ISO 19005-4
/// section 6.3.1's subtype rows, and ISO 19005-4's two flavour rows the same removal answers.
const SUBTYPE_ROWS: [&str; 4] = [
    "annotations/subtype-defined-in-iso-32000-1",
    "annotations/subtype-defined-in-iso-32000-2",
    "annotations/three-dimensional-only-in-engineering-files",
    "annotations/file-attachment-only-in-embedded-file-files",
];

/// **An action row met by the annotation removal** (ADR 2568).
///
/// Where every place an action row failed at goes with an annotation a subtype row removes, the
/// output holds no tree for a reader to perform, so the row is met by the removal and its
/// decision is the one the subtype rows took: the same rewrite, the same loss under the same
/// authorisation or `preserve`, and nothing lost twice — ADR 1105's reading of the appearance row
/// taken to the action rows. **Only a removal that happens meets anything**: where a subtype row
/// stops the conversion, or none was decided, the action row keeps its own decision, and the
/// refusal is reported once, at the row it belongs to.
pub(super) fn met_by_the_removal(
    decided: &mut [Decided],
    input: &pdf_archive::Report,
    removals: &Removals,
) {
    let met: Vec<&'static str> = input
        .failures()
        .filter(|judgement| {
            (TYPE_ROWS.contains(&judgement.id) || ENTRY_ROWS.contains(&judgement.id))
                && removals.answered_by_removal(&judgement.named)
        })
        .map(|judgement| judgement.id)
        .collect();
    if met.is_empty() {
        return;
    }
    let removal: Vec<Decision> = decided
        .iter()
        .filter(|row| SUBTYPE_ROWS.contains(&row.requirement))
        .map(|row| row.decision.clone())
        .collect();
    let Some(first) = removal.first().cloned() else {
        return;
    };
    if !removal.iter().all(Decision::proceeds) {
        return;
    }
    for row in decided
        .iter_mut()
        .filter(|row| met.contains(&row.requirement))
    {
        row.decision = first.clone();
    }
}

/// The row whose actions include `ResetForm`, the one a reset of no field can leave mechanical.
pub(super) const RESET_ROW: &str = "actions/no-launch-multimedia-or-form-actions";

/// **A reset with nothing to reset, removed at no cost** (ADR 6101).
///
/// ISO 32000-2 §12.7.6.3 says what a reset-form action does:
///
/// > Upon invocation of a reset-form action, an interactive PDF processor shall reset selected
/// > interactive form fields to their default values;
///
/// and Table 241 says which, where the action names none:
///
/// > If this entry is omitted, the Include/ Exclude flag shall be ignored; all fields in the
/// > document's interactive form are reset.
///
/// §12.7.3 makes that form the one defined by the interactive form dictionary the catalog's
/// `/AcroForm` entry references. So where the catalog
/// names no such dictionary and every place the row failed at is a reset naming no `/Fields`, the
/// actions set no value on any reader, their removal takes nothing from anybody, and the row is
/// mechanical rather than [`super::decision::Loss::InteractiveBehaviour`]. The same removal
/// happens either way; what changes is that nobody is asked to give up a behaviour there is none
/// of. **A `/Fields` entry keeps the loss**: Table 241 lets an element be an indirect reference to
/// a field dictionary, and a field outside the form is not one this reading speaks for. So does a
/// place naming no object, a set cut short, and a row some other rule already answered.
///
/// The decision and the page that states losses both read it (ADR 9553).
pub(super) fn resets_nothing(input: &pdf_archive::Report, document: &Document) -> bool {
    let holds_no_form = document
        .catalog()
        .is_ok_and(|catalog| document.get_key(&catalog, "AcroForm").is_null());
    holds_no_form
        && input
            .failures()
            .filter(|judgement| judgement.id == RESET_ROW)
            .all(|judgement| {
                let named = &judgement.named;
                !named.cut_short()
                    && !named.elsewhere()
                    && !named.objects().is_empty()
                    && named.objects().iter().all(|&id| {
                        let action = document.get(id);
                        action.as_dict().is_some_and(|dict| {
                            document.get_key(dict, "S").as_name().map(Name::as_bytes)
                                == Some(&b"ResetForm"[..])
                                && document.get_key(dict, "Fields").is_null()
                        })
                    })
            })
}

/// The reset row met at no cost where [`resets_nothing`] holds.
pub(super) fn met_by_resetting_nothing(
    decided: &mut [Decided],
    input: &pdf_archive::Report,
    document: &Document,
) {
    if !resets_nothing(input, document) {
        return;
    }
    for row in decided
        .iter_mut()
        .filter(|row| row.requirement == RESET_ROW)
    {
        if let Decision::Unauthorised {
            rewrite: Rewrite::ForbiddenActionRemoved,
            ..
        }
        | Decision::Authorised {
            rewrite: Rewrite::ForbiddenActionRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::ForbiddenActionRemoved);
        }
    }
}

/// The two rows whose answer is an `/AA` entry, or some of its keys, taken out.
pub(super) const ADDITIONAL_ACTION_ROWS: [&str; 2] = [ENTRY_ROWS[0], ENTRY_ROWS[1]];

/// Whether a key of an additional-actions dictionary names a trigger event at this holder.
///
/// ISO 32000-2 §12.6.3 introduces the four tables of trigger keys, one per kind of holder:
///
/// > Selected types of annotations, page objects, or (beginning with PDF 1.3) interactive form
/// > fields may include an entry named AA that specifies an additional-actions dictionary ( PDF
/// > 1.2 ) that extends the set of events that can trigger the execution of an action.
///
/// Table 197 gives an annotation `E`, `X`, `D`, `U`, `PO`, `PC`, `PV` and `PI`, and `Fo` and `Bl`
/// "widget annotations only"; Table 198 gives a page `O` and `C`; Table 199 gives a field `K`,
/// `F`, `V` and `C`; Table 200 gives the catalog `WC`, `WS`, `DS`, `WP` and `DP`. §12.3.3's
/// Table 151 gives an outline item no `/AA` at all. A widget is read with Table 199 as well,
/// because §12.7.4.1 may merge a field into it and the holder does not say whether it did.
fn fires_at(holder: ActionHolder, key: &[u8]) -> bool {
    const ANNOTATION: [&[u8]; 8] = [b"E", b"X", b"D", b"U", b"PO", b"PC", b"PV", b"PI"];
    const WIDGET_ONLY: [&[u8]; 2] = [b"Fo", b"Bl"];
    const PAGE: [&[u8]; 2] = [b"O", b"C"];
    const FIELD: [&[u8]; 4] = [b"K", b"F", b"V", b"C"];
    const CATALOG: [&[u8]; 5] = [b"WC", b"WS", b"DS", b"WP", b"DP"];
    match holder {
        ActionHolder::Catalog => CATALOG.contains(&key),
        ActionHolder::Page => PAGE.contains(&key),
        ActionHolder::Annotation => ANNOTATION.contains(&key),
        ActionHolder::Widget => {
            ANNOTATION.contains(&key) || WIDGET_ONLY.contains(&key) || FIELD.contains(&key)
        }
        ActionHolder::Field => FIELD.contains(&key),
        ActionHolder::OutlineItem => false,
    }
}

/// **An additional action no reader can perform, removed at no cost** (ADR 6125).
///
/// Where every `/AA` key the two entry rows take out is one its holder's table in ISO 32000-2
/// §12.6.3 does not define ([`fires_at`]), the entry names no event, so no conforming reader ever
/// performs what it holds, and the rows are mechanical rather than
/// [`super::decision::Loss::InteractiveBehaviour`]. The removal is the same either way, and the
/// report still names each entry. **One key that names a trigger keeps the loss**, and so does an
/// `/AA` that is not a dictionary, a shape this reading does not speak for. What is read is the
/// walk's own record of what it took, because the walk visits every holder the validator does
/// (`pdf_archive::action_sites`) and a catalog's place names the file rather than an object.
///
/// The decision and the page that states losses both read it (ADR 9553).
pub(super) fn never_fired(removals: &Removals) -> bool {
    !removals.took_a_trigger && removals.places(Rewrite::AdditionalActionsRemoved) != 0
}

/// The two additional-action rows met at no cost where [`never_fired`] holds.
pub(super) fn met_by_triggers_that_never_fire(decided: &mut [Decided], removals: &Removals) {
    if !never_fired(removals) {
        return;
    }
    for row in decided
        .iter_mut()
        .filter(|row| ADDITIONAL_ACTION_ROWS.contains(&row.requirement))
    {
        if let Decision::Unauthorised {
            rewrite: Rewrite::AdditionalActionsRemoved,
            ..
        }
        | Decision::Authorised {
            rewrite: Rewrite::AdditionalActionsRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::AdditionalActionsRemoved);
        }
    }
}

/// What the action clauses ask of this document, read off the sites the validator walks.
///
/// `removed` is the annotations the section 6.3.1 subtype rows take off their pages. Their
/// holders are not walked: an action tree the output does not hold performs nothing, so nothing
/// is taken out of it and its loss is the annotation's (ADR 2568).
pub(super) fn prepare(
    document: &Document,
    target: Target,
    failed: &BTreeSet<&'static str>,
    removed: &BTreeSet<ObjectId>,
) -> Result<Removals, Because> {
    let force = InForce::of(failed);
    if !force.any() {
        return Ok(Removals::default());
    }
    let mut walk = Walk::new(document, target, force);
    let mut kept = Reach::default();
    let mut gone = Reach::default();
    for site in action_sites(document, target) {
        if site.holder == ActionHolder::Annotation
            && site.at.is_some_and(|at| removed.contains(&at))
        {
            gone.site(document, &site);
            continue;
        }
        kept.site(document, &site);
        walk.site(&site)?;
    }
    let mut out = walk.out;
    // A chain cut at the bound may reach past it from one holder and not from the other, so
    // neither set is then the whole of what it names.
    if !kept.overlong && !gone.overlong {
        out.gone = gone.objects.difference(&kept.objects).copied().collect();
    }
    Ok(out)
}

/// Every object a set of holders performs actions from or through.
///
/// The roots are the validator's (`pdf_archive::action_sites`' holders, each with its `/A`, the
/// entries of its `/AA`, and the catalog's `/OpenAction` and §7.7.4's `/JavaScript` tree), and
/// each object is entered once, so the walk is bounded by the file's objects and by
/// [`MAX_DEPTH`] links of §12.6.2's `/Next` below a root.
#[derive(Default)]
struct Reach {
    /// The holders and the action objects reached.
    objects: BTreeSet<ObjectId>,
    /// Whether a chain was cut at [`MAX_DEPTH`], or the `/JavaScript` tree at the walk's bound.
    overlong: bool,
}

impl Reach {
    /// One holder's roots, walked.
    fn site(&mut self, document: &Document, site: &pdf_archive::ActionSite) {
        if let Some(at) = site.at {
            self.objects.insert(at);
        }
        let mut roots: Vec<Object> = site.dict.get("A").into_iter().cloned().collect();
        if let Some(additional) = document.get_key(&site.dict, "AA").as_dict() {
            roots.extend(additional.iter().map(|(_, entry)| entry.clone()));
        }
        if site.holder == ActionHolder::Catalog {
            roots.extend(site.dict.get("OpenAction").cloned());
            let names = document.get_key(&site.dict, "Names");
            if let Some(scripts) = names
                .as_dict()
                .and_then(|names| document.get_key(names, "JavaScript").as_dict().cloned())
            {
                let resolve = |object: &Object| document.resolve(object);
                let collected = pdf_syntax::tree::name_entries_within(
                    &scripts,
                    &resolve,
                    pdf_syntax::tree::MAX_TREE_PAIRS,
                );
                // A tree past the walk's bound is recorded and read as a chain cut, so the
                // scripts past the cut are never taken for objects nothing performs (ADR 5689,
                // review 2497's D05).
                if let Some(cut) = collected.cut {
                    document.record_cut(cut);
                    self.overlong = true;
                }
                roots.extend(collected.pairs.into_iter().map(|(_, entry)| entry));
            }
        }
        let mut stack: Vec<(Object, usize)> = roots.into_iter().map(|root| (root, 0)).collect();
        while let Some((entry, depth)) = stack.pop() {
            if depth >= MAX_DEPTH {
                self.overlong = true;
                continue;
            }
            if let Some(id) = entry.as_reference()
                && !self.objects.insert(id)
            {
                continue;
            }
            let resolved = document.resolve(&entry);
            let Some(action) = resolved.as_dict() else {
                continue;
            };
            stack.extend(
                flatten(document, action.get("Next"))
                    .into_iter()
                    .map(|next| (next, depth.saturating_add(1))),
            );
        }
    }
}

/// The removal, in progress over one document.
struct Walk<'a> {
    /// The document being converted.
    document: &'a Document,
    /// The target, which every predicate turns on.
    target: Target,
    /// Which of the rules this document's failures put in force.
    force: InForce,
    /// What has been decided so far.
    out: Removals,
    /// The actions each action object is followed by wherever it is performed, as the positions
    /// seen so far have it, so that two chains cannot demand two sequences of one object.
    tails: BTreeMap<ObjectId, Vec<Object>>,
    /// What the current position has each action object it performs followed by.
    demanded: BTreeMap<ObjectId, Demand>,
    /// The action objects whose `/Next` is edited.
    restated: BTreeSet<ObjectId>,
    /// What each action object entered at the current position became, so that an object two
    /// `/Next` entries name is rebuilt once there (`doc/adr/5622`).
    rebuilt: BTreeMap<ObjectId, Survived>,
    /// The work charged against [`REBUILD_ALLOWANCE`] so far.
    charged: usize,
}

impl<'a> Walk<'a> {
    /// A walk that has done nothing yet.
    fn new(document: &'a Document, target: Target, force: InForce) -> Self {
        Self {
            document,
            target,
            force,
            out: Removals::default(),
            tails: BTreeMap::new(),
            demanded: BTreeMap::new(),
            restated: BTreeSet::new(),
            rebuilt: BTreeMap::new(),
            charged: 0,
        }
    }

    /// Charges `units` of work against [`REBUILD_ALLOWANCE`], refusing past it.
    fn charge(&mut self, units: usize) -> Result<(), Because> {
        self.charged = self.charged.saturating_add(units);
        if self.charged > REBUILD_ALLOWANCE {
            return Err(Because::NotBuiltYet(REBUILD_PAST_ALLOWANCE));
        }
        Ok(())
    }

    /// One holder: its `/A`, its `/AA`, and the two entries only the catalog has.
    fn site(&mut self, site: &pdf_archive::ActionSite) -> Result<(), Because> {
        self.action_entry(site)?;
        self.additional_actions(site)?;
        if site.holder == ActionHolder::Catalog {
            self.open_action(site)?;
            self.document_scripts(site)?;
        }
        Ok(())
    }

    /// A holder's `/A`: removed where the part forbids the entry, filtered where it does not.
    fn action_entry(&mut self, site: &pdf_archive::ActionSite) -> Result<(), Because> {
        let Some(entry) = stated(self.document, &site.dict, "A") else {
            return Ok(());
        };
        if action_entry_admitted(site.holder) {
            if !self.force.types {
                return Ok(());
            }
            let replacement = self.position(entry, site, "A")?;
            return self.restate(site, "A", replacement, Rewrite::ForbiddenActionRemoved);
        }
        if !self.force.entry_on_widget {
            return Ok(());
        }
        // Both parts' section 6.4.1 forbid the entry itself, so what goes is the whole chain
        // behind it rather than the actions of a type the type rows name: nothing of it may stay.
        let at = site
            .at
            .ok_or(Because::NotBuiltYet(REMOVAL_FROM_A_DIRECT_HOLDER))?;
        self.out.removed.push(RemovedAction {
            page: site.page,
            holder: RemovedAction::name_of(site.holder),
            entry: "A".to_owned(),
            what: self
                .kind_of(entry)
                .unwrap_or_else(|| "an action stating no type".to_owned()),
            by: Rewrite::WidgetActionEntryRemoved,
        });
        self.edit(at, "A", None, Rewrite::WidgetActionEntryRemoved);
        Ok(())
    }

    /// A holder's `/AA`, under whichever of the three answers the part gives here.
    fn additional_actions(&mut self, site: &pdf_archive::ActionSite) -> Result<(), Because> {
        let Some(stated) = stated(self.document, &site.dict, "AA") else {
            return Ok(());
        };
        let admits = additional_actions_admitted(site.holder, self.target);
        if admits == AdditionalActions::Forbidden {
            if !self.force.additional_forbidden {
                return Ok(());
            }
            let at = site
                .at
                .ok_or(Because::NotBuiltYet(REMOVAL_FROM_A_DIRECT_HOLDER))?;
            let names_a_trigger = self.document.resolve(stated).as_dict().is_none_or(|dict| {
                dict.iter()
                    .any(|(key, _)| fires_at(site.holder, key.as_bytes()))
            });
            self.out.took_a_trigger |= names_a_trigger;
            self.out.removed.push(RemovedAction {
                page: site.page,
                holder: RemovedAction::name_of(site.holder),
                entry: "AA".to_owned(),
                what: "the whole additional-actions dictionary".to_owned(),
                by: Rewrite::AdditionalActionsRemoved,
            });
            self.edit(at, "AA", None, Rewrite::AdditionalActionsRemoved);
            return Ok(());
        }
        let resolved = self.document.resolve(stated);
        let Some(dict) = resolved.as_dict() else {
            return Ok(());
        };
        let restrict =
            admits == AdditionalActions::OnlyAnnotationTriggers && self.force.additional_restricted;
        let mut out = Dictionary::new();
        let mut changed = false;
        let mut trimmed = false;
        for (key, value) in dict.iter() {
            let name = String::from_utf8_lossy(key.as_bytes()).into_owned();
            if restrict && !annotation_trigger(&name) {
                self.out.took_a_trigger |= fires_at(site.holder, key.as_bytes());
                self.out.removed.push(RemovedAction {
                    page: site.page,
                    holder: RemovedAction::name_of(site.holder),
                    entry: format!("AA /{name}"),
                    what: "a trigger the part does not admit outside a widget".to_owned(),
                    by: Rewrite::AdditionalActionsRemoved,
                });
                changed = true;
                trimmed = true;
                continue;
            }
            if self.force.types {
                let entry = format!("AA /{name}");
                let replacement = self.position(value, site, &entry)?;
                match replacement {
                    Replacement::Unchanged => {
                        out.insert(key.clone(), value.clone());
                    }
                    Replacement::Gone => changed = true,
                    Replacement::Value(new) => {
                        out.insert(key.clone(), new);
                        changed = true;
                    }
                }
                continue;
            }
            out.insert(key.clone(), value.clone());
        }
        if !changed {
            return Ok(());
        }
        // The edit is the rewrite's whose rule changed the dictionary, because the rewriter
        // applies only an edit whose rewrite a decision wanted: an `/AA` the part admits whole —
        // a widget's, at part 4 — changes only by the type rows, and tagging that edit with the
        // `/AA` rule nobody failed would leave the forbidden action in the output. Where both
        // rules took something out, the dictionary is the restriction's: without it the output
        // fails that rule's row whatever else is applied.
        let by = if trimmed {
            Rewrite::AdditionalActionsRemoved
        } else {
            Rewrite::ForbiddenActionRemoved
        };
        // An `/AA` with nothing left in it states no trigger event at all, so the key goes with
        // its last entry rather than staying as an empty dictionary the part would still see.
        let value = if out.is_empty() {
            None
        } else {
            Some(Object::Dictionary(out))
        };
        // Where the file wrote the dictionary as an object of its own, the edit belongs to that
        // object; where it wrote it directly, the edit is the holder's own entry.
        match (stated.as_reference(), value) {
            (Some(id), Some(Object::Dictionary(kept))) => {
                self.out
                    .edits
                    .entry(id)
                    .or_default()
                    .push(Edit::Whole { dict: kept, by });
            }
            // Nothing left in it, or a shape no dictionary came out of: the holder's own key goes.
            (_, value) => {
                let at = site
                    .at
                    .ok_or(Because::NotBuiltYet(REMOVAL_FROM_A_DIRECT_HOLDER))?;
                let value = value.filter(|_| stated.as_reference().is_none());
                self.edit(at, "AA", value, by);
            }
        }
        Ok(())
    }

    /// The catalog's `/OpenAction`, where it names an action rather than a destination.
    ///
    /// §7.7.2's Table 29 types the entry "array or dictionary" and says why: an array is a
    /// destination, which carries no behaviour and is none of these rules' business.
    fn open_action(&mut self, site: &pdf_archive::ActionSite) -> Result<(), Because> {
        if !self.force.types {
            return Ok(());
        }
        let Some(entry) = site.dict.get("OpenAction") else {
            return Ok(());
        };
        if self.document.resolve(entry).as_dict().is_none() {
            return Ok(());
        }
        let replacement = self.position(entry, site, "OpenAction")?;
        self.restate(
            site,
            "OpenAction",
            replacement,
            Rewrite::ForbiddenActionRemoved,
        )
    }

    /// The name dictionary's `/JavaScript`, where the target's part admits no such action.
    ///
    /// §7.7.4's Table 32 says what the tree is — a name tree mapping name strings to
    /// document-level ECMAScript actions — so removing the key removes exactly the actions ISO
    /// 19005-2 section 6.5.1 forbids and nothing else. The tree's own shape is never edited:
    /// there is no entry of it a conforming part 2 file may keep.
    fn document_scripts(&mut self, site: &pdf_archive::ActionSite) -> Result<(), Because> {
        if !self.force.types || action_admitted(Some("JavaScript"), None, self.target) {
            return Ok(());
        }
        let Some(names) = site.dict.get("Names") else {
            return Ok(());
        };
        let resolved = self.document.resolve(names);
        let Some(dict) = resolved.as_dict() else {
            return Ok(());
        };
        if dict.get("JavaScript").is_none() {
            return Ok(());
        }
        self.out.removed.push(RemovedAction {
            page: None,
            holder: RemovedAction::name_of(ActionHolder::Catalog),
            entry: "Names /JavaScript".to_owned(),
            what: "the document-level ECMAScript name tree".to_owned(),
            by: Rewrite::ForbiddenActionRemoved,
        });
        if let Some(id) = names.as_reference() {
            self.edit(id, "JavaScript", None, Rewrite::ForbiddenActionRemoved);
        } else {
            let at = site
                .at
                .ok_or(Because::NotBuiltYet(REMOVAL_FROM_A_DIRECT_HOLDER))?;
            let mut kept = dict.clone();
            kept.remove("JavaScript");
            self.edit(
                at,
                "Names",
                Some(Object::Dictionary(kept)),
                Rewrite::ForbiddenActionRemoved,
            );
        }
        Ok(())
    }

    /// What one entry that holds a single action dictionary becomes.
    fn position(
        &mut self,
        entry: &Object,
        site: &pdf_archive::ActionSite,
        named: &str,
    ) -> Result<Replacement, Because> {
        let mut path = BTreeSet::new();
        // A removal is reported per holder and entry, so what an object became is remembered for
        // this position only.
        self.rebuilt.clear();
        self.demanded.clear();
        let survived = self.survivors(entry, 0, &mut path, site, named)?;
        let replacement = self.replacement(survived)?;
        self.settle_tails()?;
        Ok(replacement)
    }

    /// What stands in the place of a position's entry, of which `survived` is left.
    fn replacement(&mut self, survived: Survived) -> Result<Replacement, Because> {
        if !survived.changed {
            return Ok(Replacement::Unchanged);
        }
        let mut kept = survived.kept.into_iter();
        let Some(first) = kept.next() else {
            return Ok(Replacement::Gone);
        };
        let rest: Vec<Object> = kept.collect();
        if rest.is_empty() {
            return Ok(Replacement::Value(first));
        }
        // Table 196 types this entry as one action dictionary, and the removal left several to
        // perform. The first takes the position and the rest go behind it, which is the order
        // NOTE 1 already states for them.
        Ok(Replacement::Value(self.append_tail(first, rest)?))
    }

    /// Writes what one position became, where it became anything.
    fn restate(
        &mut self,
        site: &pdf_archive::ActionSite,
        key: &'static str,
        replacement: Replacement,
        by: Rewrite,
    ) -> Result<(), Because> {
        let value = match replacement {
            Replacement::Unchanged => return Ok(()),
            Replacement::Gone => None,
            Replacement::Value(value) => Some(value),
        };
        let at = site
            .at
            .ok_or(Because::NotBuiltYet(REMOVAL_FROM_A_DIRECT_HOLDER))?;
        self.edit(at, key, value, by);
        Ok(())
    }

    /// The actions that survive at one position, in the order §12.6.2 performs them.
    fn survivors(
        &mut self,
        value: &Object,
        depth: usize,
        path: &mut BTreeSet<ObjectId>,
        site: &pdf_archive::ActionSite,
        entry: &str,
    ) -> Result<Survived, Because> {
        if depth >= MAX_DEPTH {
            return Err(Because::NotBuiltYet(CHAIN_TOO_LONG));
        }
        self.charge(1)?;
        let id = value.as_reference();
        // An object rebuilt already at this position is complete, so nothing below it comes back
        // to the path; only the bound can still differ, since it was entered at another depth.
        if let Some(done) = id.and_then(|id| self.rebuilt.get(&id)) {
            if depth.saturating_add(done.height) >= MAX_DEPTH {
                return Err(Because::NotBuiltYet(CHAIN_TOO_LONG));
            }
            return Ok(done.clone());
        }
        if let Some(id) = id
            && !path.insert(id)
        {
            return Err(Because::NotBuiltYet(SELF_REFERENTIAL));
        }
        let survived = self.survivors_of(value, depth, path, site, entry)?;
        if let Some(id) = id {
            path.remove(&id);
            self.rebuilt.insert(id, survived.clone());
        }
        Ok(survived)
    }

    /// [`Self::survivors`] of one node not rebuilt before at this position.
    fn survivors_of(
        &mut self,
        value: &Object,
        depth: usize,
        path: &mut BTreeSet<ObjectId>,
        site: &pdf_archive::ActionSite,
        entry: &str,
    ) -> Result<Survived, Because> {
        let resolved = self.document.resolve(value);
        let Some(dict) = resolved.as_dict() else {
            // Not an action dictionary at all, so no prohibition reaches it and it stays as the
            // producer wrote it.
            return Ok(Survived::kept(value.clone()));
        };
        let dict = dict.clone();
        let mut tail: Vec<Object> = Vec::new();
        let mut changed = false;
        let mut height = 0_usize;
        if let Some(next) = dict.get("Next") {
            // Table 196 types `/Next` as "either a single action dictionary or an array of
            // action dictionaries that shall be performed in order", so both shapes become the
            // same list.
            let each = match self.document.resolve(next) {
                Object::Array(items) => items.to_vec(),
                _ => vec![next.clone()],
            };
            for item in &each {
                let below = self.survivors(item, depth.saturating_add(1), path, site, entry)?;
                self.charge(below.kept.len())?;
                changed |= below.changed;
                height = height.max(below.height.saturating_add(1));
                tail.extend(below.kept);
            }
        }
        let kind = self.name_at(&dict, "S");
        let named = self.name_at(&dict, "N");
        if action_admitted(kind.as_deref(), named.as_deref(), self.target) {
            if !changed {
                // Kept as it stands, which is a demand too: another position that performs the
                // same object may not give it another tail.
                if let Some(id) = value.as_reference() {
                    self.demanded.insert(
                        id,
                        Demand {
                            tail: flatten(self.document, dict.get("Next")),
                            restated: false,
                        },
                    );
                }
                return Ok(Survived {
                    height,
                    ..Survived::kept(value.clone())
                });
            }
            let value = self.with_tail(value, &dict, tail);
            return Ok(Survived {
                kept: vec![value],
                changed: true,
                height,
            });
        }
        self.out.removed.push(RemovedAction {
            page: site.page,
            holder: RemovedAction::name_of(site.holder),
            entry: entry.to_owned(),
            what: describe(kind.as_deref(), named.as_deref()),
            by: Rewrite::ForbiddenActionRemoved,
        });
        Ok(Survived {
            kept: tail,
            changed: true,
            height,
        })
    }

    /// One kept action, restated with the `/Next` its subtree's removals left.
    fn with_tail(&mut self, value: &Object, dict: &Dictionary, tail: Vec<Object>) -> Object {
        if let Some(id) = value.as_reference() {
            let restated = true;
            self.demanded.insert(id, Demand { tail, restated });
            return value.clone();
        }
        let mut out = dict.clone();
        state_next(&mut out, shape(tail));
        Object::Dictionary(out)
    }

    /// Puts `rest` behind `first`, which is where §12.6.2 performs them.
    ///
    /// An object `rest` performs again has two tails at this one position, the longer of them
    /// ending in itself, so it is refused as one two positions share is.
    fn append_tail(&mut self, first: Object, rest: Vec<Object>) -> Result<Object, Because> {
        let resolved = self.document.resolve(&first);
        let Some(dict) = resolved.as_dict() else {
            return Ok(first);
        };
        let Some(id) = first.as_reference() else {
            let mut out = dict.clone();
            let mut tail = flatten(self.document, dict.get("Next"));
            tail.extend(rest);
            state_next(&mut out, shape(tail));
            return Ok(Object::Dictionary(out));
        };
        if self.performed_in(&rest, id)? {
            return Err(Because::NotBuiltYet(SHARED_ACTION_TWO_TAILS));
        }
        let mut tail = self.tail_of(id, dict);
        tail.extend(rest);
        let restated = true;
        self.demanded.insert(id, Demand { tail, restated });
        Ok(first)
    }

    /// The actions the current position has behind the action object `id`, whose dictionary in the
    /// file is `dict`.
    fn tail_of(&self, id: ObjectId, dict: &Dictionary) -> Vec<Object> {
        self.demanded.get(&id).map_or_else(
            || flatten(self.document, dict.get("Next")),
            |demand| demand.tail.clone(),
        )
    }

    /// Whether performing `actions` at the current position performs the action object `sought`.
    fn performed_in(&mut self, actions: &[Object], sought: ObjectId) -> Result<bool, Because> {
        let mut pending = actions.to_vec();
        let mut seen = BTreeSet::new();
        while let Some(action) = pending.pop() {
            self.charge(1)?;
            let id = action.as_reference();
            if id == Some(sought) {
                return Ok(true);
            }
            if id.is_some_and(|id| !seen.insert(id)) {
                continue;
            }
            let resolved = self.document.resolve(&action);
            let Some(dict) = resolved.as_dict() else {
                continue;
            };
            pending.extend(match id {
                Some(id) => self.tail_of(id, dict),
                None => flatten(self.document, dict.get("Next")),
            });
        }
        Ok(false)
    }

    /// Holds what the current position has each action object followed by to what every position
    /// before it had, and writes the `/Next` of each a removal changed.
    ///
    /// Asked once the position is whole, because the first survivor of a removal gains its tail
    /// after everything below the removal was visited. An action object is one dictionary wherever
    /// it is performed, so a `/Next` written for one holder is performed by all of them: a
    /// position that performs the object with another tail, changed or as the file states it,
    /// stops the conversion whichever of the two came first.
    fn settle_tails(&mut self) -> Result<(), Because> {
        for (id, demand) in std::mem::take(&mut self.demanded) {
            let Demand { tail, restated } = demand;
            if restated && self.restated.insert(id) {
                self.edit(
                    id,
                    "Next",
                    shape(tail.clone()),
                    Rewrite::ForbiddenActionRemoved,
                );
            }
            if self.tails.get(&id).is_some_and(|held| *held != tail) {
                return Err(Because::NotBuiltYet(SHARED_ACTION_TWO_TAILS));
            }
            self.tails.insert(id, tail);
        }
        Ok(())
    }

    /// Records one entry's new value.
    fn edit(&mut self, at: ObjectId, key: &'static str, value: Option<Object>, by: Rewrite) {
        self.out
            .edits
            .entry(at)
            .or_default()
            .push(Edit::Entry { key, value, by });
    }

    /// A name entry read as a string.
    fn name_at(&self, dict: &Dictionary, key: &str) -> Option<String> {
        self.document
            .get_key(dict, key)
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    }

    /// The `/S` of the action one entry names, where it names one.
    fn kind_of(&self, entry: &Object) -> Option<String> {
        let resolved = self.document.resolve(entry);
        let dict = resolved.as_dict()?;
        self.name_at(dict, "S")
    }
}

/// What one position's entry becomes.
enum Replacement {
    /// Nothing about it changed, so nothing is written.
    Unchanged,
    /// Nothing survived, so the key goes.
    Gone,
    /// What stands in its place.
    Value(Object),
}

/// The actions one position has an action object followed by.
struct Demand {
    /// The actions, in the order §12.6.2 performs them.
    tail: Vec<Object>,
    /// Whether a removal made them another list than the file's own `/Next`.
    restated: bool,
}

/// What survived at one node of an action tree.
#[derive(Clone)]
struct Survived {
    /// The actions that take this node's place, in order.
    kept: Vec<Object>,
    /// Whether anything below or at this node was removed.
    changed: bool,
    /// How many `/Next` links lie below this node on its longest chain.
    height: usize,
}

impl Survived {
    /// One node kept exactly as the producer wrote it.
    fn kept(value: Object) -> Self {
        Self {
            kept: vec![value],
            changed: false,
            height: 0,
        }
    }
}

/// The entry a holder states for `key`, or `None` where it states the null object.
///
/// The validator reads a forbidden entry through `pdf_archive`'s `states`: an entry whose value
/// is a reference to an object the file does not hold is the null object (ISO 32000-2 §7.3.10),
/// and a null entry is an absent one (§7.3.7). A remedy that removed such an entry would list a
/// removal of something the file never stated, so it reads the entry the same way.
fn stated<'a>(document: &Document, dict: &'a Dictionary, key: &str) -> Option<&'a Object> {
    dict.get(key)
        .filter(|entry| !matches!(document.resolve(entry), Object::Null))
}

/// Writes one action dictionary's `/Next`, or removes the key where nothing follows it.
fn state_next(dict: &mut Dictionary, tail: Option<Object>) {
    match tail {
        None => {
            dict.remove("Next");
        }
        Some(next) => {
            dict.insert(Name::new(&b"Next"[..]), next);
        }
    }
}

/// A `/Next` value read as the list of actions it names.
fn flatten(document: &Document, next: Option<&Object>) -> Vec<Object> {
    let Some(next) = next else {
        return Vec::new();
    };
    match document.resolve(next) {
        Object::Array(items) => items.to_vec(),
        _ => vec![next.clone()],
    }
}

/// A list of actions written as Table 196 types a `/Next`: absent, one dictionary, or an array.
fn shape(mut actions: Vec<Object>) -> Option<Object> {
    match actions.len() {
        0 => None,
        1 => actions.pop(),
        _ => Some(Object::Array(actions.into())),
    }
}

/// What a removed action was, for the report.
fn describe(kind: Option<&str>, named: Option<&str>) -> String {
    match (kind, named) {
        (Some("Named"), Some(named)) => format!("a Named action performing {named}"),
        (Some("Named"), None) => "a Named action naming nothing to perform".to_owned(),
        (Some(kind), _) => format!("a {kind} action"),
        (None, _) => "an action stating no type".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use pdf_archive::{ActionHolder, Level, Target, action_sites};
    use pdf_syntax::{Document, Limits};

    use super::{InForce, REBUILD_ALLOWANCE, REBUILD_PAST_ALLOWANCE, Reach, Walk};
    use crate::decision::Because;

    /// How many levels of `/Next [k 0 R k 0 R]` the fixtures stack: thirty paths' worth of
    /// doubling, inside [`super::MAX_DEPTH`].
    const LEVELS: usize = 30;

    /// A file whose catalog's `/OpenAction` is a JavaScript action (object 4) whose `/Next` is
    /// object 5, and objects 5 on each an action of subtype `level` naming the next one twice in
    /// its `/Next` array, the last a URI action naming nothing.
    fn doubling(level: &str) -> Document {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
            "<< /S /JavaScript /JS (app.alert\\(1\\)) /Next 5 0 R >>".to_owned(),
        ];
        for at in 5..LEVELS.saturating_add(5) {
            let next = at.saturating_add(1);
            objects.push(format!("<< {level} /Next [{next} 0 R {next} 0 R] >>"));
        }
        objects.push("<< /S /URI /URI (https://example.org) >>".to_owned());
        opened(&objects)
    }

    /// A file of `objects`, numbered from 1, the first its catalog.
    fn opened(objects: &[String]) -> Document {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
    }

    /// The rebuild of every holder's chains in `document` under PDF/A-2b's JavaScript row, with
    /// the work it charged.
    fn rebuilt(document: &Document) -> (Result<usize, Because>, usize) {
        let target = Target::Two(Level::B);
        let failed: BTreeSet<&'static str> = BTreeSet::from(["actions/no-javascript-action"]);
        let mut walk = Walk::new(document, target, InForce::of(&failed));
        let outcome = action_sites(document, target)
            .iter()
            .try_for_each(|site| walk.site(site))
            .map(|()| walk.out.removed.len());
        (outcome, walk.charged)
    }

    /// ISO 32000-2 §12.6.2's Table 196 lets `/Next` name one action twice. Thirty levels of that
    /// are two to the thirtieth paths through thirty-one objects; the rebuild enters each object
    /// once a position, so its work is counted in tens, and the one JavaScript action is removed
    /// once (`doc/adr/5622`).
    #[test]
    fn a_doubling_chain_of_kept_actions_is_rebuilt_once_an_object() {
        let (outcome, charged) = rebuilt(&doubling("/S /URI /URI (https://example.org)"));
        assert_eq!(outcome, Ok(1), "the JavaScript action, removed once");
        assert!(
            charged <= LEVELS.saturating_add(2).saturating_mul(4),
            "the rebuild charged {charged} units for {} objects",
            LEVELS.saturating_add(2)
        );
    }

    /// The same shape with every level a JavaScript action: each removal moves its survivors into
    /// its parent's tail, so the sequence §12.6.2 performs doubles at every level. The rebuild is
    /// refused by name once its work passes the allowance, rather than building that sequence.
    #[test]
    fn a_doubling_chain_of_removed_actions_is_refused_at_the_allowance() {
        let (outcome, charged) = rebuilt(&doubling("/S /JavaScript /JS (1)"));
        assert_eq!(
            outcome,
            Err(Because::NotBuiltYet(REBUILD_PAST_ALLOWANCE)),
            "charged {charged}"
        );
        assert!(
            charged <= REBUILD_ALLOWANCE.saturating_mul(2),
            "charged {charged}"
        );
    }

    /// A catalog's §7.7.4 `/JavaScript` tree whose keys pass the name-tree walk's bound: 1 025
    /// keys naming one 64 KiB string, 64 MiB and a key past `pdf_syntax::tree::MAX_TREE_KEY_BYTES`.
    /// The scripts past the cut are not known to be performed by nothing, so the reach is read as
    /// cut, which leaves the removal's `gone` set empty, and the cut is on the document's channel
    /// (ADR 5689, review 2497's D05).
    #[test]
    fn a_script_tree_past_the_walks_bound_cuts_the_reach() {
        let keys = 1usize << 10;
        let names: String = (0..=keys).map(|_| "5 0 R 4 0 R ").collect();
        let objects = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript << /Names [{names}] >> >> >>"
            ),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
            "<< /S /JavaScript /JS (1) >>".to_owned(),
            format!("({})", "k".repeat(1 << 16)),
        ];
        let document = opened(&objects);
        let target = Target::Two(Level::B);
        let catalog = action_sites(&document, target)
            .into_iter()
            .find(|site| site.holder == ActionHolder::Catalog)
            .expect("the catalog holds actions");
        let mut reach = Reach::default();
        reach.site(&document, &catalog);
        assert!(reach.overlong, "a cut tree is read as a cut reach");
        let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert!(cuts.contains(&"syntax/tree-key-bytes"), "{cuts:?}");
    }

    /// The removals of PDF/A-2b's `Launch` row over a page of two buttons, whose `/A` entries are
    /// `first` and `second`; object 7 is a `Launch` followed by objects 5 and 6, two URI actions.
    fn two_buttons(first: &str, second: &str) -> Result<super::Removals, Because> {
        let button =
            |action: &str| format!("<< /Type /Annot /Subtype /Link /Rect [0 0 9 9] /A {action} >>");
        let document = opened(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [8 0 R 9 0 R] >>".to_owned(),
            "null".to_owned(),
            "<< /S /URI /URI (https://example.org/x) >>".to_owned(),
            "<< /S /URI /URI (https://example.org/y) >>".to_owned(),
            "<< /S /Launch /F (a.exe) /Next [5 0 R 6 0 R] >>".to_owned(),
            button(first),
            button(second),
        ]);
        let target = Target::Two(Level::B);
        let failed: BTreeSet<&'static str> =
            BTreeSet::from(["actions/no-launch-multimedia-or-form-actions"]);
        let mut walk = Walk::new(&document, target, InForce::of(&failed));
        for site in &action_sites(&document, target) {
            walk.site(site)?;
        }
        Ok(walk.out)
    }

    /// Object 5 is performed behind the `Launch` with object 6 after it, and alone by the other
    /// button: with the `Launch` gone it would need two `/Next` entries, whichever button the
    /// walk reads first.
    #[test]
    fn an_action_another_button_performs_alone_gains_no_tail() {
        for (first, second) in [("7 0 R", "5 0 R"), ("5 0 R", "7 0 R")] {
            assert_eq!(
                two_buttons(first, second).map(|out| out.removed.len()),
                Err(Because::NotBuiltYet(super::SHARED_ACTION_TWO_TAILS)),
                "{first} and {second}"
            );
        }
    }

    /// Two buttons that share the one `Launch` leave object 5 followed by object 6 at both, which
    /// is one answer: it is written once.
    #[test]
    fn two_buttons_on_one_removed_action_share_what_followed_it() {
        let out = two_buttons("7 0 R", "7 0 R").expect("one tail answers both");
        assert_eq!(out.removed.len(), 2, "one removal a button");
        let edits = out
            .edits
            .get(&pdf_syntax::object::ObjectId::new(5, 0))
            .expect("the first survivor is given the second");
        assert_eq!(edits.len(), 1, "{edits:?}");
        let super::Edit::Entry { key, value, .. } = &edits[0] else {
            panic!("an entry: {edits:?}");
        };
        assert_eq!(*key, "Next");
        assert_eq!(
            *value,
            Some(pdf_syntax::object::Object::Reference(
                pdf_syntax::object::ObjectId::new(6, 0)
            ))
        );
    }

    /// A removed action naming one survivor twice would leave that survivor followed by itself,
    /// which §12.6.2's NOTE 1 gives no order of performing.
    #[test]
    fn a_survivor_named_twice_is_not_written_behind_itself() {
        let twice = "<< /S /Launch /F (a.exe) /Next [5 0 R 5 0 R] >>";
        assert_eq!(
            two_buttons(twice, "6 0 R").map(|out| out.removed.len()),
            Err(Because::NotBuiltYet(super::SHARED_ACTION_TWO_TAILS))
        );
    }
}
