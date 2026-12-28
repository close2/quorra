//! ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4: one ink's name, one definition.
//!
//! A file whose `Separation` arrays give one colourant two alternate spaces or two tint transforms fails
//! that subclause, and ISO 32000-2 §8.6.6.4 makes the difference visible: a device without the ink paints
//! each array through its own alternate space and tint transform. Settling on one definition repaints every
//! mark painted through the others. Here each definition is kept, and every one after the first is given
//! an ink's name of its own, so each mark keeps the colour the window drew it in
//! ([`Loss::InkRenamed`], ADR 10630).
//!
//! Two names are apart. For `All`, every colourant of the device, and `None`, which paints nothing, §8.6.6.4
//! has a processor ignore both parameters, so their arrays are given the first one's and nothing is lost.

use super::ArchivePlan;
use super::decision::{Because, Loss};
use super::sites::{SeparationUse, separation_colourant, separation_uses};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The row this answers.
pub(super) const ROW: &str = "graphics/separations-of-one-name-agree";

/// The most definitions of one ink told apart, which bounds the comparisons one hostile file can ask for:
/// each array is compared with every definition found before it.
const MOST_DEFINITIONS: usize = 256;

/// The most comparisons of two definitions one file is given. Uses that state the same objects are asked once
/// ([`Stated`]), so an honest file comes nowhere near it.
const MOST_COMPARISONS: usize = 1 << 17;

/// How deep a colour space written inside another object is looked for.
const MOST_DEPTH: usize = 64;

/// The longest name written here, ISO 19005-2 section 6.1.13's bound.
const LONGEST: usize = super::limits::LONGEST_NAME;

/// Why an ink of too many definitions is left.
pub(super) const TOO_MANY: &str = "one ink's name is given more than 256 different definitions, or states \
     them in more than 131072 places that have to be compared, which is more than this converter compares. That is a bound of this program, not a property of the file";

/// §8.6.6.4's two names whose alternate space and tint transform every processor ignores.
const SPECIAL: [&[u8]; 2] = [b"All", b"None"];

/// Why the names cannot be written anew without a word in the archive.
pub(super) const NO_PLACE_TO_RECORD: &str = "an ink defined two ways would be given a second name, and the \
     metadata packet has no place to record it, so the archive would state a name its producer did not \
     write and say nothing of it";

/// One definition of an ink.
#[derive(Debug, Clone)]
struct Definition {
    /// The first array that states it.
    first: SeparationUse,
    /// How many arrays state it.
    arrays: usize,
    /// The ink's name for it, where that is not the file's own.
    name: Option<Vec<u8>>,
}

/// What a use states, written out: two uses that state the same bytes state the same definition, whatever
/// the objects they name hold.
type Stated = (Vec<u8>, Vec<u8>);

/// Which of its ink's definitions each use states, by the ink's name.
type Known = BTreeMap<Vec<u8>, BTreeMap<Stated, Option<usize>>>;

/// [`Stated`] of the alternate space and the tint transform `use_` states; `None` for a value that cannot be
/// written, which is then compared like any other.
fn stated(use_: &SeparationUse) -> Option<Stated> {
    let written = |value| {
        let mut out = Vec::new();
        pdf_syntax::write::object(value, &mut out)
            .ok()
            .map(|()| out)
    };
    Some((written(&use_.alternate)?, written(&use_.transform)?))
}

/// Every ink the file defines in more ways than one.
#[derive(Debug, Default)]
pub(super) struct Inks {
    /// The definitions of each, by the name the file gives it, the first of the file first.
    several: BTreeMap<Vec<u8>, Vec<Definition>>,
    /// Whether the plan accepts [`Loss::InkRenamed`] at the row.
    accepted: bool,
    /// Which of its ink's definitions each use met so far states, so that an array written is not compared
    /// again.
    known: RefCell<Known>,
}

/// The uses of each ink, by its name.
pub(super) fn by_ink(uses: &[SeparationUse]) -> BTreeMap<&[u8], Vec<&SeparationUse>> {
    let mut out: BTreeMap<&[u8], Vec<&SeparationUse>> = BTreeMap::new();
    for use_ in uses {
        out.entry(&use_.colourant).or_default().push(use_);
    }
    out
}

/// The different definitions `uses` state, each with how many state it, in the order they are met;
/// `None` past [`MOST_DEFINITIONS`] and past [`MOST_COMPARISONS`].
///
/// One pass, comparing each use that states something new with one use of every definition already met.
pub(super) fn definitions<'a>(
    uses: &[&'a SeparationUse],
    mut same: impl FnMut(&SeparationUse, &SeparationUse) -> bool,
) -> Option<Vec<(&'a SeparationUse, usize)>> {
    let mut out: Vec<(&SeparationUse, usize)> = Vec::new();
    let mut known: BTreeMap<Stated, usize> = BTreeMap::new();
    let mut asked = 0_usize;
    for use_ in uses {
        let states = stated(use_);
        let mut at = states
            .as_ref()
            .and_then(|states| known.get(states).copied());
        if at.is_none() {
            for (place, (held, _)) in out.iter().enumerate() {
                asked = asked.saturating_add(1);
                if asked > MOST_COMPARISONS {
                    return None;
                }
                if same(held, use_) {
                    at = Some(place);
                    break;
                }
            }
        }
        let place = at.unwrap_or(out.len());
        if let Some((_, count)) = out.get_mut(place) {
            *count = count.saturating_add(1);
        } else if out.len() < MOST_DEFINITIONS {
            out.push((use_, 1));
        } else {
            return None;
        }
        if let Some(states) = states {
            known.insert(states, place);
        }
    }
    Some(out)
}

/// Whether two uses of one colourant define it the same way, by the requirement's own reading.
pub(super) fn same_definition(
    document: &Document,
    left: &SeparationUse,
    right: &SeparationUse,
) -> bool {
    pdf_archive::same_parameter(document, &left.alternate, &right.alternate)
        && pdf_archive::same_parameter(document, &left.transform, &right.transform)
}

impl Inks {
    /// The inks of `document` defined more than one way, each definition after the first with a name of
    /// its own.
    pub(super) fn of(document: &Document, plan: &ArchivePlan) -> Result<Self, Because> {
        let uses = separation_uses(document);
        let mut taken: BTreeSet<Vec<u8>> = uses.iter().map(|use_| use_.colourant.clone()).collect();
        for number in document.xref().object_numbers() {
            let object = document.get(document.defined_id(number));
            devicen_names(document, &object, 0, &mut taken);
        }
        let mut several = BTreeMap::new();
        for (colourant, uses) in by_ink(&uses) {
            let found = definitions(&uses, |left, right| same_definition(document, left, right))
                .ok_or(Because::NotBuiltYet(TOO_MANY))?;
            if found.len() < 2 {
                continue;
            }
            let mut held = Vec::with_capacity(found.len());
            let mut number = 1_u32;
            for (at, (first, arrays)) in found.into_iter().enumerate() {
                let name = (at > 0 && !SPECIAL.contains(&colourant))
                    .then(|| free_name(colourant, &mut number, &mut taken));
                held.push(Definition {
                    first: first.clone(),
                    arrays,
                    name,
                });
            }
            several.insert(colourant.to_vec(), held);
        }
        Ok(Self {
            several,
            accepted: plan.authorised_at(ROW).grants(Loss::InkRenamed),
            known: RefCell::default(),
        })
    }

    /// Whether some ink is given a name the file does not give it.
    pub(super) fn renames(&self) -> bool {
        self.several
            .values()
            .flatten()
            .any(|definition| definition.name.is_some())
    }

    /// Whether every loss this costs is accepted, so that no page is kept as a picture for it.
    pub(super) fn answers(&self) -> bool {
        self.accepted || !self.renames()
    }

    /// One sentence for each ink, for the report and the history.
    pub(super) fn said(&self) -> Vec<String> {
        self.several
            .iter()
            .map(|(colourant, held)| {
                let ink = String::from_utf8_lossy(colourant);
                let names: Vec<String> = held
                    .iter()
                    .filter_map(|definition| {
                        let name = String::from_utf8_lossy(definition.name.as_ref()?).into_owned();
                        Some(format!("{name} ({} colour space(s))", definition.arrays))
                    })
                    .collect();
                if names.is_empty() {
                    format!(
                        "the colourant {ink}, whose definition no processor reads, is defined {} ways and is \
                         given the first of them everywhere",
                        held.len()
                    )
                } else {
                    format!(
                        "the ink {ink} is defined {} ways: the first keeps the name, and the others are \
                         named {}, each with its own alternate colours",
                        held.len(),
                        names.join(", ")
                    )
                }
            })
            .collect()
    }

    /// The history's sentence, where an ink was written anew.
    pub(super) fn history(&self) -> Option<String> {
        let said = self.said();
        (!said.is_empty()).then(|| {
            format!(
                "inks of more than one definition, which ISO 19005 section 6.2.4.4 forbids, told apart: {}",
                said.join("; ")
            )
        })
    }

    /// `value` with every array of a renamed definition under its new name, wherever the object states
    /// the ink; `None` where nothing changes.
    pub(super) fn written(&self, document: &Document, value: &Object) -> Option<Object> {
        self.value(document, value, 0)
    }

    /// The definition an array states, where its ink has several.
    fn definition(
        &self,
        document: &Document,
        items: &[Object],
    ) -> Option<(&[Definition], &Definition)> {
        let colourant = separation_colourant(document, items)?;
        let held = self.several.get(&colourant)?;
        let use_ = SeparationUse {
            colourant,
            alternate: items.get(2)?.clone(),
            transform: items.get(3)?.clone(),
        };
        let among = || {
            held.iter()
                .position(|definition| same_definition(document, &definition.first, &use_))
        };
        let at = match stated(&use_) {
            Some(states) => *self
                .known
                .borrow_mut()
                .entry(use_.colourant.clone())
                .or_default()
                .entry(states)
                .or_insert_with(among),
            None => among(),
        };
        Some((held, held.get(at?)?))
    }

    /// The names a §8.6.6.5 `Colorants` dictionary's inks are given, by the names it states.
    fn renames_among(
        &self,
        document: &Document,
        attributes: &Dictionary,
    ) -> BTreeMap<Vec<u8>, Vec<u8>> {
        let Some(colorants) = attributes
            .get("Colorants")
            .map(|held| document.resolve(held))
        else {
            return BTreeMap::new();
        };
        let Some(colorants) = colorants.as_dict() else {
            return BTreeMap::new();
        };
        colorants
            .iter()
            .filter_map(|(key, value)| {
                let space = document.resolve(value);
                let items = space.as_array()?;
                let (_, definition) = self.definition(document, items)?;
                (definition.first.colourant == key.as_bytes())
                    .then(|| Some((key.as_bytes().to_vec(), definition.name.clone()?)))
                    .flatten()
            })
            .collect()
    }

    /// The names a colour space array gives inks by: a `Separation`'s one, or those a `DeviceN`'s
    /// attributes define.
    fn renames_in_space(
        &self,
        document: &Document,
        items: &[Object],
    ) -> BTreeMap<Vec<u8>, Vec<u8>> {
        if let Some((_, definition)) = self.definition(document, items) {
            return definition
                .name
                .iter()
                .map(|name| (definition.first.colourant.clone(), name.clone()))
                .collect();
        }
        if !is_devicen(document, items) {
            return BTreeMap::new();
        }
        items
            .get(4)
            .map(|held| document.resolve(held))
            .and_then(|held| {
                held.as_dict()
                    .map(|held| self.renames_among(document, held))
            })
            .unwrap_or_default()
    }

    /// [`Self::written`] at `depth`.
    fn value(&self, document: &Document, value: &Object, depth: usize) -> Option<Object> {
        if depth >= MOST_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => {
                let mut out = items.to_vec();
                let mut changed = false;
                if let Some((held, definition)) = self.definition(document, items) {
                    if let (Some(name), Some(slot)) = (&definition.name, out.get_mut(1)) {
                        *slot = Object::Name(Name::new(name.clone()));
                        changed = true;
                    } else if let (true, Some(first)) = (
                        SPECIAL.contains(&definition.first.colourant.as_slice()),
                        held.first(),
                    ) && let Some(slots) = out.get_mut(2..4)
                    {
                        slots.clone_from_slice(&[
                            first.first.alternate.clone(),
                            first.first.transform.clone(),
                        ]);
                        changed = true;
                    }
                } else if is_devicen(document, items) {
                    let renames = self.renames_in_space(document, items);
                    if let (false, Some(slot)) = (renames.is_empty(), out.get_mut(1)) {
                        *slot = renamed_names(document, slot, &renames);
                        changed = true;
                    }
                }
                for item in &mut out {
                    if let Some(new) = self.value(document, item, deeper) {
                        *item = new;
                        changed = true;
                    }
                }
                changed.then(|| Object::Array(out.into()))
            }
            Object::Dictionary(dict) => {
                self.entries(document, dict, deeper).map(Object::Dictionary)
            }
            Object::Stream(stream) => self.entries(document, &stream.dict, deeper).map(|dict| {
                Object::Stream(Arc::new(Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }))
            }),
            _ => None,
        }
    }

    /// The entries of one dictionary.
    ///
    /// Two dictionaries name inks by keys or values of their own, and each follows the names of the
    /// colour spaces beside it: Table 70's attributes of a `DeviceN` space, whose `Colorants` and
    /// `MixingHints` are written into it because each may be an object other spaces share, and Table 400's
    /// `SeparationInfo`, whose `DeviceColorant` names the plate its `ColorSpace` describes.
    fn entries(&self, document: &Document, dict: &Dictionary, depth: usize) -> Option<Dictionary> {
        let mut out = dict.clone();
        let mut changed = false;
        let renames = self.renames_among(document, dict);
        if !renames.is_empty() {
            for key in ["Colorants", "MixingHints"] {
                let Some(held) = dict.get(key).map(|held| document.resolve(held)) else {
                    continue;
                };
                let Some(held) = held.as_dict() else { continue };
                let new = if key == "Colorants" {
                    renamed_keys(held, &renames)
                } else {
                    renamed_hints(document, held, &renames)
                };
                out.insert(Name::new(key.as_bytes()), Object::Dictionary(new));
            }
            changed = true;
        }
        if let Some(plate) = dict
            .get("DeviceColorant")
            .map(|held| document.resolve(held))
            && let Some(space) = dict.get("ColorSpace").map(|held| document.resolve(held))
            && let Some(items) = space.as_array()
        {
            let renames = self.renames_in_space(document, items);
            let new = match &plate {
                Object::Name(name) => renames
                    .get(name.as_bytes())
                    .map(|new| Object::Name(Name::new(new.clone()))),
                Object::String(bytes) => renames
                    .get(bytes.as_ref())
                    .map(|new| Object::String(new.clone().into())),
                _ => None,
            };
            if let Some(new) = new {
                out.insert(Name::new(&b"DeviceColorant"[..]), new);
                changed = true;
            }
        }
        let inside: Vec<(Name, Object)> = out
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), self.value(document, value, depth)?)))
            .collect();
        changed |= !inside.is_empty();
        for (key, value) in inside {
            out.insert(key, value);
        }
        changed.then_some(out)
    }
}

/// Whether a colour space array is §8.6.6.5's `DeviceN`.
fn is_devicen(document: &Document, items: &[Object]) -> bool {
    items.first().is_some_and(|family| {
        document
            .resolve(family)
            .as_name()
            .is_some_and(|family| family.as_bytes() == b"DeviceN")
    })
}

/// An array of colourant names with `renames` applied; anything else in it stays.
fn renamed_names(
    document: &Document,
    names: &Object,
    renames: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> Object {
    let held = document.resolve(names);
    let Some(items) = held.as_array() else {
        return names.clone();
    };
    let new: Vec<Object> = items
        .iter()
        .map(|item| {
            document
                .resolve(item)
                .as_name()
                .and_then(|name| renames.get(name.as_bytes()))
                .map_or_else(|| item.clone(), |new| Object::Name(Name::new(new.clone())))
        })
        .collect();
    Object::Array(new.into())
}

/// A dictionary keyed by colourants with `renames` applied to its keys.
fn renamed_keys(dict: &Dictionary, renames: &BTreeMap<Vec<u8>, Vec<u8>>) -> Dictionary {
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        let key = renames
            .get(key.as_bytes())
            .map_or_else(|| key.clone(), |new| Name::new(new.clone()));
        out.insert(key, value.clone());
    }
    out
}

/// Table 72's mixing hints: two dictionaries keyed by colourants, and one array of them.
fn renamed_hints(
    document: &Document,
    hints: &Dictionary,
    renames: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> Dictionary {
    let mut out = hints.clone();
    for key in ["Solidities", "DotGain"] {
        if let Some(held) = hints.get(key).map(|held| document.resolve(held))
            && let Some(held) = held.as_dict()
        {
            out.insert(
                Name::new(key.as_bytes()),
                Object::Dictionary(renamed_keys(held, renames)),
            );
        }
    }
    if let Some(order) = hints.get("PrintingOrder") {
        out.insert(
            Name::new(&b"PrintingOrder"[..]),
            renamed_names(document, order, renames),
        );
    }
    out
}

/// Every name a `DeviceN` space of `object` gives a colourant.
fn devicen_names(document: &Document, object: &Object, depth: usize, out: &mut BTreeSet<Vec<u8>>) {
    if depth >= MOST_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let entries = |dict: &Dictionary, out: &mut BTreeSet<Vec<u8>>| {
        for (_, value) in dict.iter() {
            devicen_names(document, value, deeper, out);
        }
    };
    match object {
        Object::Array(items) => {
            if is_devicen(document, items)
                && let Some(names) = items.get(1).map(|held| document.resolve(held))
                && let Some(names) = names.as_array()
            {
                out.extend(names.iter().filter_map(|name| {
                    document
                        .resolve(name)
                        .as_name()
                        .map(|name| name.as_bytes().to_vec())
                }));
            }
            for item in items.iter() {
                devicen_names(document, item, deeper, out);
            }
        }
        Object::Dictionary(dict) => entries(dict, out),
        Object::Stream(stream) => entries(&stream.dict, out),
        _ => {}
    }
}

/// `colourant` with the next number after it that no ink of the file has, within [`LONGEST`] bytes of
/// UTF-8, and taken from now on.
///
/// A name that is no UTF-8 is read as Latin-1, as [`super::limits`] writes one, so that both agree on the
/// characters. The number stands in brackets, a mark that module never makes, so its names are never these.
fn free_name(colourant: &[u8], number: &mut u32, taken: &mut BTreeSet<Vec<u8>>) -> Vec<u8> {
    let text = std::str::from_utf8(colourant).map_or_else(
        |_| colourant.iter().map(|byte| char::from(*byte)).collect(),
        str::to_owned,
    );
    loop {
        *number = number.saturating_add(1);
        let mark = format!(" ({number})");
        let mut end = LONGEST.saturating_sub(mark.len()).min(text.len());
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        let new = format!("{}{mark}", text.get(..end).unwrap_or_default()).into_bytes();
        // Every number is another name, so this ends before the file's names do.
        if taken.insert(new.clone()) {
            return new;
        }
    }
}

#[cfg(test)]
#[path = "inks_tests.rs"]
mod tests;
