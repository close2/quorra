//! The form's calculations and the values they read and write, as the host of a script
//! interpreter sees them — RFC 0011 section 5's step 6 (ADR 2482).
//!
//! This module reads no script language. It lists the `calculate` scripts of the template in
//! document order with their language (XFA 3.3 page 412), and answers the questions an
//! interpreter asks of the form it runs in: which containers a name reaches from the script's
//! container (the search page 114 orders, with the index page 115 infers), what value a
//! container holds, and what a script assigned. The interpreter lives in `pdf-formcalc`, which
//! this crate does not depend on; the two meet in a host the program that runs scripts writes
//! (ADR 2482).
//!
//! Values are typed as chapter 4 types them, by the element the container's `value` holds: the
//! numeric ones are numbers, the rest text, an empty value null.
//!
//! The order scripts run in, and the cascade that re-runs a calculation when a value it reads
//! changes, are [`activate`]'s (XFA 3.3 pages 379–380 and 404–407; ADR 2506).

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::Resource;
use xfa_form::datasets::Change;
use xfa_form::template::{
    Class, Container, Language, Names, Override, Template, Unresolved, terms,
};

pub use activate::{
    Activation, Ended, FormLanguage, FormSubmit, Invalid, Level, Limits, MAX_SUBMITS, Overridden,
    Ran, Runner, Stimulus,
};
pub use event::{Event, Exited, Replaced, Typing};
pub use refused::{EventError, FormError, PathError};
pub use validity::{Test, Validity};

mod activate;
mod event;
mod refused;
mod validity;

/// A value a script reads from a container or assigns to one.
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    /// No value.
    Null,
    /// The value of a numeric container (`integer`, `decimal`, `float`).
    Number(f64),
    /// Any other value.
    Text(String),
}

/// Which occurrence of a name a step of a SOM expression selects (XFA 3.3 pages 94 and 115).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occurrence {
    /// No index stated.
    Same,
    /// `[*]`: every occurrence.
    Every,
    /// `[n]`, counted from 0.
    At(i64),
    /// `[+n]` or `[-n]`, from the script container's own index.
    Relative(i64),
}

/// One step of a SOM expression: a name and the occurrence of it wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The container's name, or `$` for the script's own container.
    pub name: String,
    /// Which occurrence.
    pub occurrence: Occurrence,
}

impl Step {
    /// The most steps a SOM expression in a string may have, as a `FormCalc` path may (ADR 2524).
    pub const MAX_STEPS: usize = 64;
    /// The most bytes one name of such an expression may have.
    pub const MAX_NAME_BYTES: usize = 4096;

    /// A SOM expression in a string, as the steps [`Form::resolve`] takes: names joined by `.`,
    /// each with an optional `[n]`, `[*]`, `[+n]` or `[-n]`, a period or a dash of a name escaped
    /// (page 105), a leading `$` for the script's own container (XFA 3.3 pages 94–96 and 114–115). A JavaScript script hands one to the host as a
    /// string, and an event's `ref` states one (page 706).
    ///
    /// # Errors
    ///
    /// The [`PathError`] naming the part of SOM this reader does not take in a string: the
    /// descendant separator `..` (page 104), the class separator `.#` (page 96), a predicate (page
    /// 105) and `.*` (page 100), each refused by name, and an expression past the bounds.
    pub fn path(text: &str) -> Result<Vec<Self>, PathError> {
        if text.contains("..") {
            return Err(PathError::DescendantSeparator);
        }
        if text.contains(".#") || text.starts_with('#') {
            return Err(PathError::ClassSeparator);
        }
        if text.contains(".[") || text.contains(".(") {
            return Err(PathError::Predicate);
        }
        let mut steps = Vec::new();
        for part in terms(text).map_err(|_| PathError::EscapedCharacter)? {
            if steps.len() >= Self::MAX_STEPS {
                return Err(PathError::TooManyNames);
            }
            let (name, occurrence) = match part.split_once('[') {
                None => (part.as_ref(), Occurrence::Same),
                Some((name, index)) => {
                    let index =
                        index
                            .strip_suffix(']')
                            .ok_or_else(|| PathError::UnclosedIndex {
                                name: name.to_owned(),
                            })?;
                    (name, Occurrence::of(index.trim())?)
                }
            };
            let name = name.trim();
            if name.is_empty() {
                return Err(PathError::EmptyName);
            }
            if name == "*" {
                return Err(PathError::EveryChild);
            }
            if name.len() > Self::MAX_NAME_BYTES {
                return Err(PathError::NameTooLong);
            }
            steps.push(Self {
                name: name.to_owned(),
                occurrence,
            });
        }
        Ok(steps)
    }
}

impl Occurrence {
    /// An index of a SOM step, the text between its brackets (page 94).
    fn of(index: &str) -> Result<Self, PathError> {
        if index == "*" {
            return Ok(Self::Every);
        }
        let parsed = |digits: &str| {
            digits.parse::<i64>().map_err(|_| PathError::NotANumber {
                index: index.to_owned(),
            })
        };
        if let Some(by) = index.strip_prefix('+') {
            return Ok(Self::Relative(parsed(by)?));
        }
        if let Some(by) = index.strip_prefix('-') {
            return Ok(Self::Relative(parsed(by)?.saturating_neg()));
        }
        Ok(Self::At(parsed(index)?))
    }
}

/// One `calculate` script of the template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calculation {
    /// The container the script belongs to, as [`Form::resolve`] and [`Form::value`] name it.
    pub node: usize,
    /// The container's PDF field name, where the field list the form was made from names it.
    pub field: Option<String>,
    /// The script's language (page 412).
    pub language: Language,
    /// The script's text.
    pub script: String,
    /// Whether the result replaces the container's value: a field's and an exclusion group's does,
    /// a subform's is only the script's effect (page 379).
    pub sets_value: bool,
    /// What the `calculate` element's `override` lets a person do to the value (page 641).
    pub override_mode: Override,
}

/// The template's containers with the values the form holds in them, and what scripts assigned.
#[derive(Debug, Clone)]
pub struct Form<'a> {
    template: &'a Template,
    /// The template's containers by name, looked up for every path a script asks and bounded over
    /// all of them.
    lookup: RefCell<Names<'a>>,
    values: Vec<Scalar>,
    names: Vec<Option<String>>,
    assigned: Vec<bool>,
    /// The containers a path has resolved to since [`Self::take_resolved`], which is what a
    /// script reads and so what its calculation depends on (page 380).
    resolved: RefCell<BTreeSet<usize>>,
    /// The containers whose value an assignment changed since [`Self::take_changed`].
    changed: BTreeSet<usize>,
    /// How many more bytes of text assignments may store: every assignment is charged its text's
    /// length whether or not it overwrites one, so the form never holds more than it was given
    /// (principle 3). Unlimited until [`Self::limit_text`].
    text_room: u64,
    /// Whether an assignment was refused for want of [`Self::text_room`].
    text_exhausted: bool,
    /// The primary event the scripts now running are under, which `$event` reads (ADR 2646).
    event: Option<Event>,
}

/// The three questions a script's interpreter asks of the form it runs in — which containers a
/// path names, what a container holds, an assignment — as a runner that runs the script away from
/// the form puts them (ADRs 2524, 2545, 5501).
///
/// [`Form`] answers them itself. A host whose form is held in another process answers each by
/// asking that process, so a form's script is run by the same runner whichever side of a boundary
/// its form is on; the answers are [`Form`]'s, and a question that could not be put is an error
/// the script sees.
pub trait FormAnswers {
    /// [`Form::resolve`]: the containers `path` names from the script container `here`.
    ///
    /// # Errors
    ///
    /// [`Form::resolve`]'s, or [`FormError::Unasked`] where the form could not be asked.
    fn resolve(&mut self, here: usize, path: &[Step]) -> Result<Vec<usize>, FormError>;

    /// [`Form::value`]: the value the container `node` holds.
    ///
    /// # Errors
    ///
    /// [`FormError::Unasked`] where the form could not be asked; [`Form`] itself never refuses.
    fn value(&mut self, node: usize) -> Result<Scalar, FormError>;

    /// [`Form::set`]: assigns `value` to the container `node`.
    ///
    /// # Errors
    ///
    /// [`Form::set`]'s, or [`FormError::Unasked`] where the form could not be asked.
    fn set(&mut self, node: usize, value: Scalar) -> Result<(), FormError>;
}

impl FormAnswers for Form<'_> {
    fn resolve(&mut self, here: usize, path: &[Step]) -> Result<Vec<usize>, FormError> {
        Form::resolve(self, here, path)
    }

    fn value(&mut self, node: usize) -> Result<Scalar, FormError> {
        Ok(Form::value(self, node))
    }

    fn set(&mut self, node: usize, value: Scalar) -> Result<(), FormError> {
        Form::set(self, node, value)
    }
}

impl Resource {
    /// The form's containers holding the values in `fields`, every field of the form by its PDF
    /// name with the value its `/V` carries; a container the list does not name holds null.
    #[must_use]
    pub fn form(&self, fields: &[(String, Change)]) -> Form<'_> {
        Form::new(&self.template, fields)
    }
}

impl<'a> Form<'a> {
    fn new(template: &'a Template, fields: &[(String, Change)]) -> Self {
        let size = template.container_count();
        let mut form = Self {
            template,
            lookup: RefCell::new(template.names()),
            values: vec![Scalar::Null; size],
            names: vec![None; size],
            assigned: vec![false; size],
            resolved: RefCell::new(BTreeSet::new()),
            changed: BTreeSet::new(),
            text_room: u64::MAX,
            text_exhausted: false,
            event: None,
        };
        for (name, change) in fields {
            let Ok(at) = form.lookup.get_mut().resolve(name) else {
                continue;
            };
            let Some(container) = template.get(at) else {
                continue;
            };
            if let (Some(value), Some(named)) = (form.values.get_mut(at), form.names.get_mut(at)) {
                *value = scalar(container, change);
                *named = Some(name.clone());
            }
        }
        form
    }

    /// The `calculate` scripts of the form, in document order.
    #[must_use]
    pub fn calculations(&self) -> Vec<Calculation> {
        self.template
            .calculating()
            .into_iter()
            .filter_map(|node| {
                let container = self.template.get(node)?;
                let script = container.calculation.as_ref()?;
                Some(Calculation {
                    node,
                    field: self.names.get(node).cloned().flatten(),
                    language: script.language.clone(),
                    script: script.text.clone(),
                    sets_value: matches!(container.class, Class::Field | Class::ExclGroup),
                    override_mode: container.calc_override,
                })
            })
            .collect()
    }

    /// The containers `path` names from the script container `here`.
    ///
    /// A path starting `$` is qualified and relative to `here` (page 114), and an omitted index in
    /// it is `[0]` (page 119). Any other starts the search of page 114 at the first name, and an
    /// omitted index among several matches is lent by the node of `here`'s own full name at the
    /// same level (pages 115–119): in Example 3.41 `Distance.Distances.Cell`, asked from
    /// `Times[3].Cell[2]`, is `Distances[3].Cell[2]`. A name below the level of `here` has no such
    /// node, and takes `[0]`. An empty list is a path that names nothing.
    ///
    /// # Errors
    ///
    /// The [`FormError`] naming the part of SOM this form does not follow: a qualified reference
    /// other than `$`, a relative index in a qualified one, the `parent` property, and a property
    /// of `$event` refused; and [`FormError::OutOfNames`] once the form's scripts have spent what
    /// looking names up is bounded to.
    pub fn resolve(&self, here: usize, path: &[Step]) -> Result<Vec<usize>, FormError> {
        let found = self.resolve_path(here, path)?;
        // A property of `$event` is no container, so nothing that reads it depends on it.
        let containers = self.template.container_count();
        self.resolved
            .borrow_mut()
            .extend(found.iter().copied().filter(|&node| node < containers));
        Ok(found)
    }

    /// The containers `resolve` records and returns.
    fn resolve_path(&self, here: usize, path: &[Step]) -> Result<Vec<usize>, FormError> {
        let Some((first, rest)) = path.split_first() else {
            return Ok(Vec::new());
        };
        let qualified = first.name == "$";
        if first.name == "$event" {
            return self.resolve_event(rest);
        }
        if first.name == "xfa"
            && let Some((event, rest)) = rest.split_first()
            && event.name == "event"
        {
            return self.resolve_event(rest);
        }
        if !qualified && (first.name.starts_with(['$', '!']) || first.name == "xfa") {
            return Err(FormError::QualifiedReference {
                name: first.name.clone(),
            });
        }
        if rest.iter().any(|step| step.name == "parent") {
            return Err(FormError::Parent);
        }
        if qualified {
            return self.descend(vec![here], rest);
        }
        let out = |_: Unresolved| FormError::OutOfNames;
        let mut names = self.lookup.borrow_mut();
        let (matches, beside) = names.scope(here, &first.name).map_err(out)?;
        let mut current = Vec::new();
        let level = beside.first().copied();
        take(&mut current, &matches, first.occurrence, || {
            level.map_or(Ok(0), |level| names.own_index(level))
        })
        .map_err(out)?;
        names.spend(current.len()).map_err(out)?;
        for (k, step) in rest.iter().enumerate() {
            // The step after the first is one level further down the container's own name.
            let level = beside.get(k.saturating_add(1)).copied();
            let mut next = Vec::new();
            for &node in &current {
                let matches = names.named(Some(node), &step.name).map_err(out)?;
                take(&mut next, &matches, step.occurrence, || {
                    level.map_or(Ok(0), |level| names.own_index(level))
                })
                .map_err(out)?;
            }
            names.spend(next.len()).map_err(out)?;
            current = next;
        }
        Ok(current)
    }

    /// The containers each step of `steps` names within those before it, in a qualified path: an
    /// omitted index is `[0]` (page 119), and a relative one has none to move (page 120).
    fn descend(&self, mut current: Vec<usize>, steps: &[Step]) -> Result<Vec<usize>, FormError> {
        let out = |_: Unresolved| FormError::OutOfNames;
        let mut names = self.lookup.borrow_mut();
        for step in steps {
            if matches!(step.occurrence, Occurrence::Relative(_)) {
                return Err(FormError::RelativeIndex);
            }
            let mut next = Vec::new();
            for &node in &current {
                let matches = names.named(Some(node), &step.name).map_err(out)?;
                take(&mut next, &matches, step.occurrence, || Ok(0)).map_err(out)?;
            }
            names.spend(next.len()).map_err(out)?;
            current = next;
        }
        Ok(current)
    }

    /// What a path after `$event` or `xfa.event` names (XFA 3.3 pages 398–404): `target` is the
    /// container the event happened on, the rest of the path continuing from it, and any other
    /// property the node it is, which is a value and has nothing within it.
    fn resolve_event(&self, rest: &[Step]) -> Result<Vec<usize>, FormError> {
        let Some((property, rest)) = rest.split_first() else {
            return Err(FormError::EventObject);
        };
        let containers = self.template.container_count();
        match event::property(self.event.as_ref(), containers, &property.name)? {
            event::Named::Target(target) => self.descend(vec![target], rest),
            event::Named::Property(_) if !rest.is_empty() => Err(FormError::EventValue {
                property: property.name.clone(),
                rest: rest
                    .iter()
                    .map(|step| step.name.as_str())
                    .collect::<Vec<_>>()
                    .join("."),
            }),
            event::Named::Property(node) => Ok(vec![node]),
        }
    }

    /// Makes `event` the primary event the scripts from here on run under, or ends it.
    pub fn set_event(&mut self, event: Option<Event>) {
        self.event = event;
    }

    /// The primary event the scripts run under, as they have left it.
    #[must_use]
    pub fn event(&self) -> Option<&Event> {
        self.event.as_ref()
    }

    /// The value the container `node` holds; null for one that holds none.
    #[must_use]
    pub fn value(&self, node: usize) -> Scalar {
        let containers = self.template.container_count();
        if event::is_property(containers, node) {
            // not a repair: the value this reader holds for a node, null where nothing has been
            // assigned, not a file value.
            return event::value(self.event.as_ref(), containers, node).unwrap_or(Scalar::Null);
        }
        self.values.get(node).cloned().unwrap_or(Scalar::Null)
    }

    /// Sets the value of the container `node`.
    ///
    /// # Errors
    ///
    /// The [`FormError`] naming why the container takes no value: it is not a field or an
    /// exclusion group, no container has the number, the activation's text is spent, or a property
    /// of `$event` refused the assignment.
    pub fn set(&mut self, node: usize, value: Scalar) -> Result<(), FormError> {
        let containers = self.template.container_count();
        if event::is_property(containers, node) {
            if let Scalar::Text(text) = &value
                // not a repair: a length of this reader's own text against its own budget, not a
                // value the file states.
                && u64::try_from(text.len()).unwrap_or(u64::MAX) > self.text_room
            {
                self.text_exhausted = true;
                return Err(FormError::OutOfText);
            }
            let cost = event::assign(self.event.as_mut(), containers, node, value)?;
            self.text_room = self.text_room.saturating_sub(cost);
            return Ok(());
        }
        let class = self
            .template
            .get(node)
            .map(|container| container.class)
            .ok_or(FormError::NoSuchContainer)?;
        if !matches!(class, Class::Field | Class::ExclGroup) {
            return Err(FormError::HoldsNoValue { class });
        }
        if let Scalar::Text(text) = &value {
            // not a repair: a length of this reader's own text against its own budget, not a value
            // the file states.
            let cost = u64::try_from(text.len()).unwrap_or(u64::MAX);
            if cost > self.text_room {
                self.text_exhausted = true;
                return Err(FormError::OutOfText);
            }
            self.text_room = self.text_room.saturating_sub(cost);
        }
        if let (Some(slot), Some(flag)) = (self.values.get_mut(node), self.assigned.get_mut(node)) {
            if *slot != value {
                self.changed.insert(node);
            }
            *slot = value;
            *flag = true;
        }
        Ok(())
    }

    /// Limits the text assignments store from here on to `bytes` in all; an assignment past it is
    /// refused with an error the script sees, and [`Self::take_text_exhausted`] says so.
    pub fn limit_text(&mut self, bytes: u64) {
        self.text_room = bytes;
    }

    /// How many bytes of text assignments may still be stored.
    #[must_use]
    pub fn text_room(&self) -> u64 {
        self.text_room
    }

    /// Whether an assignment was refused for want of room since the last call.
    pub fn take_text_exhausted(&mut self) -> bool {
        std::mem::take(&mut self.text_exhausted)
    }

    /// The containers [`Self::resolve`] has returned since the last call, which are the ones a
    /// script named and so the ones its result depends on.
    pub fn take_resolved(&self) -> BTreeSet<usize> {
        std::mem::take(&mut *self.resolved.borrow_mut())
    }

    /// The containers whose value a [`Self::set`] changed since the last call.
    pub fn take_changed(&mut self) -> BTreeSet<usize> {
        std::mem::take(&mut self.changed)
    }

    /// The container the PDF field `name` is, where the field list the form was made from named it.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .position(|named| named.as_deref() == Some(name))
    }

    /// What scripts assigned: the PDF name of each container that has one, with its value, in
    /// document order.
    #[must_use]
    pub fn edits(&self) -> Vec<(String, Scalar)> {
        self.assigned
            .iter()
            .enumerate()
            .filter(|(_, assigned)| **assigned)
            .filter_map(|(node, _)| {
                Some((self.names.get(node).cloned().flatten()?, self.value(node)))
            })
            .collect()
    }
}

/// Adds to `out` the ones of `matches` that `occurrence` selects, `inferred` giving the index page
/// 115 infers where it states none and there are several, and the one page 120 moves a relative
/// index from.
fn take(
    out: &mut Vec<usize>,
    matches: &[usize],
    occurrence: Occurrence,
    inferred: impl FnOnce() -> Result<usize, Unresolved>,
) -> Result<(), Unresolved> {
    let index = match occurrence {
        Occurrence::Every => {
            out.extend_from_slice(matches);
            return Ok(());
        }
        Occurrence::At(index) => index,
        // Page 116: "that single occurrence is always found".
        Occurrence::Same if matches.len() <= 1 => 0,
        // not a repair: a count of this reader's own nodes widened for the script's arithmetic,
        // not a file value.
        Occurrence::Same => i64::try_from(inferred()?).unwrap_or(i64::MAX),
        Occurrence::Relative(by) => {
            // not a repair: the same count, widened.
            let unadorned = i64::try_from(inferred()?).unwrap_or(i64::MAX);
            unadorned.saturating_add(by)
        }
    };
    // not a repair: an index outside the matches it addresses selects nothing; not a file value.
    out.extend(
        usize::try_from(index)
            .ok()
            .and_then(|index| matches.get(index).copied()),
    );
    Ok(())
}

/// Whether the container's `value` holds a numeric element.
fn numeric(container: &Container) -> bool {
    matches!(
        container.value_type.as_deref(),
        Some("integer" | "decimal" | "float")
    )
}

/// The value a `/V` carries, typed by the container it belongs to.
fn scalar(container: &Container, change: &Change) -> Scalar {
    let text = match change {
        Change::Text(text) | Change::On(text) => text.as_str(),
        Change::Choices(values) => values.first().map_or("", String::as_str),
        Change::Off | Change::Cleared => "",
    };
    if text.is_empty() {
        return Scalar::Null;
    }
    if numeric(container)
        && let Ok(number) = text.trim().parse::<f64>()
        && number.is_finite()
    {
        return Scalar::Number(number);
    }
    Scalar::Text(text.to_owned())
}

#[cfg(test)]
mod tests {
    //! Each expected answer is XFA 3.3 chapter 3's, under its page.

    use xfa_form::template::Template;
    use xfa_form::xml::parse;

    use super::{Form, FormError, PathError, Step};

    fn template(text: &str) -> Template {
        let tree = parse(text.as_bytes()).expect("well formed");
        Template::read(&tree, 0)
    }

    /// The containers `path` names from the one named `here`, both from the root by index.
    fn named(form: &Form<'_>, here: &str, path: &str) -> Result<Vec<usize>, FormError> {
        let here = form.template.resolve(here).expect(here);
        form.resolve(here, &Step::path(path).expect(path))
    }

    /// Page 117's Example 3.41: two tables of five rows of five cells.
    fn tables() -> Template {
        let row = |name: &str| {
            format!(
                "<subform name=\"{name}\">{}</subform>",
                "<field name=\"Cell\"/>".repeat(5)
            )
        };
        template(&format!(
            "<template><subform name=\"Trip\"><field name=\"Speed\"/>\
             <subform name=\"Distance\">{}</subform><subform name=\"Time\">{}</subform>\
             </subform></template>",
            row("Distances").repeat(5),
            row("Times").repeat(5)
        ))
    }

    /// Page 118's steps 4 and 5: from `Times[3].Cell[2]` the row takes the row's index and the
    /// cell the cell's; step 7: `Speed`, the only one, needs none.
    #[test]
    fn example_3_41_lends_each_step_the_index_of_its_own_level() {
        let t = tables();
        let form = Form::new(&t, &[]);
        let one = |path: &str| vec![t.resolve(path).expect(path)];
        let from = |path| named(&form, "Trip.Time.Times[3].Cell[2]", path);
        assert_eq!(
            from("Distance.Distances.Cell"),
            Ok(one("Trip.Distance.Distances[3].Cell[2]"))
        );
        assert_eq!(from("Speed"), Ok(one("Trip.Speed")));
        // Page 120: a relative index moves the one the step would have had.
        assert_eq!(
            from("Distance.Distances[-1].Cell[+1]"),
            Ok(one("Trip.Distance.Distances[2].Cell[3]"))
        );
    }

    /// Page 119: a reference that reaches below the script's container takes `[0]` there, and so
    /// does every step of a qualified one, in which page 120 allows no relative index.
    #[test]
    fn a_step_with_no_level_to_borrow_from_takes_the_first() {
        let t = tables();
        let form = Form::new(&t, &[]);
        let one = |path: &str| Ok(vec![t.resolve(path).expect(path)]);
        assert_eq!(
            named(&form, "Trip.Time.Times[2]", "Distance.Distances.Cell"),
            one("Trip.Distance.Distances[2].Cell[0]")
        );
        assert_eq!(
            named(&form, "Trip.Time.Times[2]", "Cell"),
            one("Trip.Time.Times[2].Cell[0]")
        );
        assert_eq!(
            named(&form, "Trip.Time.Times[2]", "$.Cell"),
            one("Trip.Time.Times[2].Cell[0]")
        );
        assert_eq!(
            named(&form, "Trip.Time.Times[2]", "$.Cell[+1]"),
            Err(FormError::RelativeIndex)
        );
    }

    /// Page 95: "It is as though the nameless subform was removed and its children adopted by the
    /// nameless subform's parent", so the fields of three nameless rows count together, and a
    /// `Total` of the third row lends `Units` the index 2.
    #[test]
    fn a_nameless_subforms_fields_are_its_parents() {
        let t = template(&format!(
            "<template><subform name=\"Receipt\">{}</subform></template>",
            "<subform><field name=\"Units\"/><field name=\"Units\"/><field name=\"Total\"/></subform>"
                .repeat(3)
        ));
        let form = Form::new(&t, &[]);
        assert_eq!(
            named(&form, "Receipt.Total[2]", "Units"),
            Ok(vec![t.resolve("Receipt.Units[2]").expect("a third")])
        );
    }

    /// Pages 100 and 105: `.*` is refused by name rather than read as a container so named, and an
    /// escaped period is of the name it stands in.
    #[test]
    fn every_child_is_refused_and_an_escaped_period_is_read() {
        assert_eq!(Step::path("Receipt.*"), Err(PathError::EveryChild));
        assert_eq!(Step::path(r"Toys.a\b"), Err(PathError::EscapedCharacter));
        let t = template(
            "<template><subform name=\"Toys\"><field name=\"My.childs-toy\"/></subform></template>",
        );
        let form = Form::new(&t, &[]);
        assert_eq!(
            named(&form, "Toys", r"My\.childs-toy"),
            Ok(vec![t.resolve(r"Toys.My\.childs-toy").expect("the toy")])
        );
    }

    /// The names a form's scripts ask for are looked up under one bound, however many questions
    /// there are: ten thousand questions over ten thousand nameless subforms list them once, and
    /// a form that has spent its bound refuses the next by name.
    #[test]
    fn a_forms_questions_are_bounded_together() {
        let t = template(&format!(
            "<template><subform name=\"top\"><field name=\"here\"/>{}</subform></template>",
            "<subform><field name=\"row\"/></subform>".repeat(10_000)
        ));
        let form = Form::new(&t, &[]);
        form.lookup.replace(t.names().bounded(200_000));
        let here = t.resolve("top.here").expect("the field");
        let ask = |path: &str| form.resolve(here, &Step::path(path).expect(path));
        for _ in 0..10_000 {
            assert_eq!(ask("absent"), Ok(Vec::new()));
        }
        let mut ended = Ok(Vec::new());
        for _ in 0..200 {
            ended = ask("row[*]");
        }
        assert_eq!(ended, Err(FormError::OutOfNames));
    }
}
