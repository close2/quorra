//! The `/Name` an optional content configuration is given, where it states none or repeats one.
//!
//! ISO 19005-2 section 6.9 and ISO 19005-4 section 6.10 require every optional content
//! configuration to state a `/Name` no other configuration of the file states. ISO 32000-2
//! §8.11.4.3 makes the entry a label for a user interface, so no page changes with it. Three
//! things can be wrong, and each has its answer here:
//!
//! - **no name** (or a value that is no string): the operator's `name-template` (ADR 1952);
//! - **a name an earlier configuration states**: the operator's `repeated-name-template`, which
//!   keeps the producer's words and adds the number that tells the two apart (ADR 11580). The
//!   first configuration keeps its name as it is, `/D` before `/Configs`;
//! - **one configuration listed twice**, `/D` among `/Configs` or an entry named again: the later
//!   listing goes. It is the same dictionary, so nothing it says is lost.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::sites::configs_of_its_own;

/// Why a configuration is given a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Because {
    /// It states none.
    None,
    /// It states this one, which an earlier configuration states.
    Repeated(String),
}

/// A name written, and what it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Given {
    /// Whether the configuration is `/D`.
    pub(super) default: bool,
    /// The name.
    pub(super) name: String,
    /// Why the configuration needed one.
    pub(super) because: Because,
}

/// The names written, and where each is.
///
/// A configuration may be an object of its own, or be written directly inside `/OCProperties`,
/// itself an object or inside the catalog. The rewrite edits the dictionary each is in after the
/// `/Order` completion and the `/AS` removal, so the three compose (ADR 1952).
#[derive(Debug, Default)]
pub(super) struct ConfigurationNames {
    /// Each configuration that is an object of its own, and its new name.
    pub(super) at: BTreeMap<ObjectId, String>,
    /// Each configuration written directly inside `/OCProperties`: `None` is `/D`, `Some(i)` the
    /// `i`-th entry of `/Configs`.
    pub(super) direct: BTreeMap<Option<usize>, String>,
    /// The entries of `/Configs` that name a configuration listed before.
    pub(super) again: BTreeSet<usize>,
    /// The `/Configs` array where it is an object of its own.
    pub(super) configs: Option<Object>,
    /// The `/OCProperties` object holding the direct ones, where it is an object.
    pub(super) properties: Option<ObjectId>,
    /// Whether the catalog states that `/OCProperties` directly.
    pub(super) in_catalog: bool,
    /// Every name written, `/D` first and then in the order of `/Configs`.
    pub(super) given: Vec<Given>,
}

/// The names `document`'s configurations need, or `None` where they need none or one of them
/// repeats a name and the operator states no `repeated` wording, which keeps the refusal.
///
/// `template` holds `{n}`, which becomes the first number from 1 that makes a name no
/// configuration states. `repeated` holds `{name}` as well, and its number starts at 2, since the
/// configuration that keeps the name is the first. Names are compared as text, which is how the
/// validator compares them.
pub(super) fn configuration_names(
    document: &Document,
    template: &str,
    repeated: Option<&str>,
) -> Option<ConfigurationNames> {
    let catalog = document.catalog().ok()?;
    let properties = document.get_key(&catalog, "OCProperties");
    let properties = properties.as_dict()?;
    let mut found = ConfigurationNames::default();
    let mut listed: BTreeSet<ObjectId> = BTreeSet::new();
    // Each configuration in the order the requirement meets them, with where it is written.
    let mut configurations: Vec<(Option<ObjectId>, Option<usize>, Dictionary)> = Vec::new();
    let configs = document.get_key(properties, "Configs");
    let entries = configs.as_array().unwrap_or_default().iter().enumerate();
    for (place, entry) in properties
        .get("D")
        .map(|entry| (None, entry))
        .into_iter()
        .chain(entries.map(|(index, entry)| (Some(index), entry)))
    {
        let resolved = document.resolve(entry);
        let Some(configuration) = resolved.as_dict() else {
            continue;
        };
        let at = entry.as_reference();
        if let Some(index) = place
            && at.is_some_and(|at| listed.contains(&at))
        {
            found.again.insert(index);
            continue;
        }
        listed.extend(at);
        configurations.push((at, place, configuration.clone()));
    }
    let stated = |configuration: &Dictionary| {
        document
            .get_key(configuration, "Name")
            .as_string()
            .map(pdf_syntax::text_string)
    };
    // Every name the producer wrote is taken, also by a configuration still to come.
    let mut used: BTreeSet<String> = configurations
        .iter()
        .filter_map(|(_, _, configuration)| stated(configuration))
        .collect();
    let mut kept: BTreeSet<String> = BTreeSet::new();
    let mut unnamed = 0usize;
    // The number each repeated name was last given, so that many repeats cost one pass.
    let mut repeats: BTreeMap<String, usize> = BTreeMap::new();
    for (at, place, configuration) in configurations {
        let (because, name) = match stated(&configuration) {
            Some(name) if kept.insert(name.clone()) => continue,
            Some(name) => {
                let number = repeats.entry(name.clone()).or_insert(1);
                let given = unused(repeated?, &name, number, &used);
                (Because::Repeated(name), given)
            }
            None => (
                Because::None,
                unused(template, "{name}", &mut unnamed, &used),
            ),
        };
        used.insert(name.clone());
        found.given.push(Given {
            default: place.is_none(),
            name: name.clone(),
            because,
        });
        match at {
            Some(id) => {
                found.at.insert(id, name);
            }
            None => {
                found.direct.insert(place, name);
            }
        }
    }
    if found.given.is_empty() && found.again.is_empty() {
        return None;
    }
    if !found.direct.is_empty() || !found.again.is_empty() {
        found.configs = configs_of_its_own(document, properties);
        match catalog.get("OCProperties") {
            Some(Object::Reference(at)) => found.properties = Some(*at),
            Some(Object::Dictionary(_)) => found.in_catalog = true,
            _ => return None,
        }
    }
    Some(found)
}

/// `template` for the first number after `last` that makes a name not in `used`, which `last` becomes.
///
/// The number goes in before `name` does, so a producer's name holding `{n}` stands as it is.
fn unused(template: &str, name: &str, last: &mut usize, used: &BTreeSet<String>) -> String {
    loop {
        *last = last.saturating_add(1);
        let candidate = template
            .replacen("{n}", &last.to_string(), 1)
            .replacen("{name}", name, 1);
        if !used.contains(&candidate) {
            return candidate;
        }
    }
}
