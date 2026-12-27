//! What a redaction does to the XFA resource: the value of every field whose widget it removed is
//! taken out of the packets that hold it, or the resource goes whole (ISO 32000-2 §12.5.6.23,
//! §K.2; ADR 3789).
//!
//! A redaction that removes a field's widget removes the field's `/V`, `/RV` and `/DV` with it,
//! because the widget drew the value in the region and the default is what a reset would draw
//! there again (ADR 3725). A hybrid form holds the same value a second time: §K.2 binds the writer
//! of one,
//!
//! > The XFA field values shall be consistent with the corresponding V entries of the PDF field
//! > objects.
//!
//! and §12.5.6.23 binds the processor that applies a redaction to "remove all traces of the
//! specified content". So the value goes from each XFA place that is *this field's*, the three
//! the resource can hold it in:
//!
//! - **the `datasets` packet's data value the field binds**, found by XFA 3.3 chapter 4's binding
//!   (the template's `bind`, and the default `once` binding by name) exactly as the save that keeps
//!   §K.2's rule finds it ([`super::Datasets::keep`]);
//! - **the `form` packet's field**, the Form DOM written out (XFA 3.3 page 77's hierarchy of DOMs;
//!   page 262 says an unbound field's value is saved in it), found by the field's PDF name, which
//!   page 72 makes a SOM expression naming the Form DOM's containers;
//! - **the template's own `value`**, the field's default — the XFA counterpart of the `/DV` the
//!   redaction drops.
//!
//! **A value is emptied, never its node removed.** The binding is by name and by index among
//! same-named siblings, so taking a data value out of its data group would move every later
//! sibling of its name onto another field; an emptied data value is the null value, which is
//! what §K.2's consistency asks of a field whose `/V` is gone. A typed value's element (`text`,
//! `integer`, …) stays and its content goes, so the field keeps its content type.
//!
//! **Where the places cannot be found with certainty, the resource goes whole**, and the reason
//! is answered so the caller can say it: a form regenerated when opened or whose template is
//! dynamic, a packet stated twice, a template that takes elements from prototypes (a default may
//! lie in one other fields share), a template that does not name the field, a binding this module
//! does not follow, a configuration whose mapping rules it does not carry out or that does not
//! read, so that its rules cannot be seen, a data value another field outside the
//! region binds as well (emptying it would break §K.2's rule for that field), and a `form` packet
//! holding a field of the name that its path does not reach. Leaving the value would answer
//! neither clause, so an uncertain splice is never written.
//!
//! **One name, one field.** A field's name counts same-named siblings, so it names one field in
//! two readings only where both hold the same siblings. The resource goes whole where the
//! configuration's views leave part of the template out (XFA 3.3 pages 69–70), which the `form`
//! packet may still hold; where a step of the name matches another number of nodes in the `form`
//! packet than in the template; and where a step counts the instances of a subform that occurs
//! more than once, which the template states once (ADR 9645).
//!
//! **A value the packets restate goes with the resource as well** (2324-D10). A template's
//! `script` — an `initialize` or `calculate` event's `this.rawValue = "…"` — runs when a reader that
//! runs scripts opens the form and writes the value back into the field the splice emptied, and a
//! `caption` or an `assist` (its tool tip, its spoken text) shows it beside the field. Each is
//! read, in the template and the `form` packet, for every removed value — the text of each place
//! emptied and the field's own `/V` and `/DV` — and one that holds a value sends the resource
//! whole, which takes the script with it and says so. A choice list's `items` is not read: it
//! lists the options the field offers, as the `/Opt` the redaction keeps does, and says nothing of
//! which one was chosen.
//!
//! **And so does a value left anywhere else in the resource** (ADR 9646): in the `form` packet's
//! text that the template does not state and that is no kept field's value, a draw filled from the
//! data for one; in data no field shows; in a comment or a processing instruction; and in every
//! packet this module does not splice, an `xfdf` or an `xmpmeta` for two. The `config` and the
//! `localeSet` packets are not read for it: they hold the processor's options and the words of a
//! locale (pages 153–158 and chapter 15), into which no field's value goes.

use std::collections::HashSet;
use std::ops::Range;

use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};

use super::{DatasetsStated, PacketError, Resource, packet, read_template};
use pdf_syntax::SyntaxError;
use xfa_form::datasets::{Bindings, Bound};
use xfa_form::template::{Class, Construct, Container, Located, Names, Template, Unresolved};
use xfa_form::xml;

use sought::Sought;

mod sought;
#[cfg(test)]
mod traces;

/// What a redaction leaves of a document's XFA resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Redacted {
    /// The packets holding a removed field's value, each stream with its new text; empty where
    /// no packet held one.
    Spliced(Vec<Rewritten>),
    /// The resource cannot be cleared with certainty and goes whole, for this reason.
    Whole(Unclearable),
}

/// Why a redaction cannot find every place the XFA resource holds a removed field's value, so the
/// resource goes whole (§12.5.6.23's "remove all traces"; ADR 6566). The `Display` is the sentence
/// a report carries.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unclearable {
    /// Table 29's `/NeedsRendering`: the form is a dynamic one, whose data this program does not
    /// bind.
    #[error(
        "the document asks to be regenerated when opened (Table 29's /NeedsRendering), so its XFA \
         form is a dynamic one whose data this program does not bind"
    )]
    NeedsRendering,
    /// The resource does not read.
    #[error(transparent)]
    Unread(PacketError),
    /// The `/XFA` entry is neither a stream nor an array of packets.
    #[error("the XFA entry is not a resource this program reads")]
    NotAResource,
    /// The template makes the form a dynamic one, for the reason given.
    #[error("its XFA form is a dynamic one: {0}")]
    Dynamic(&'static str),
    /// The template takes elements from prototypes (XFA 3.3 pages 225–232; ADR 4408).
    #[error(
        "its XFA template takes elements from prototypes (XFA 3.3 pages 225-232), so a field's \
         default may lie in an element other fields share"
    )]
    Prototyped,
    /// The `form` packet takes elements from prototypes.
    #[error(
        "its XFA form packet takes elements from prototypes (XFA 3.3 pages 225-232), so a field's \
         value may lie in an element other fields share"
    )]
    FormPrototyped,
    /// The views the configuration lists leave part of the template out of the form (XFA 3.3 pages
    /// 69–70), so a field's name counts other siblings there than in the packets as written.
    #[error(
        "its configuration lists views that leave part of the template out (XFA 3.3 pages 69-70), \
         so a field's name need not name one field in every packet"
    )]
    OutsideViews,
    /// A step of the field's name counts the instances of a subform that occurs more than once.
    #[error(
        "the name of field {field} counts the instances of a subform its template repeats, which \
         the template itself holds once"
    )]
    Repeated {
        /// The removed field's qualified name.
        field: String,
    },
    /// The form names more than the lookup of names is bounded to.
    #[error("its fields' names take more looking up than this program does for one form")]
    TooManyNames,
    /// The configuration states a mapping rule this reader does not follow, in the configuration
    /// reader's own sentence.
    #[error("{0}")]
    ConfigNotFollowed(String),
    /// The catalog does not read.
    #[error(transparent)]
    Catalog(SyntaxError),
    /// A packet stream does not read.
    #[error(transparent)]
    PacketUnread(PacketError),
    /// The `config` packet does not read, so the mapping rules it may state are not seen.
    #[error("{0}, so mapping rules it may state are not seen")]
    ConfigUnread(PacketError),
    /// The resource states no `template` packet.
    #[error("the XFA resource has no template packet")]
    NoTemplate,
    /// The `form` packet holds no `form` element.
    #[error("the XFA form packet holds no form element")]
    NoFormElement,
    /// §K.2's array names a packet twice, and nothing says which one the form reads.
    #[error(
        "the XFA resource states its {packet} packet twice, and a value the second holds could \
         survive a redaction of the first"
    )]
    PacketTwice {
        /// The packet's name.
        packet: String,
    },
    /// The template names no field the removed field's name resolves to.
    #[error("its template names no field {field}")]
    NoSuchField {
        /// The removed field's qualified name.
        field: String,
    },
    /// The data the removed field binds is found by a rule this reader does not follow.
    #[error("the data field {field} binds is not found: {why}")]
    DataUnbound {
        /// The removed field's qualified name.
        field: String,
        /// The construction not followed, as the template reader names it.
        why: &'static str,
    },
    /// The `form` packet holds a field of the name that the field's path does not reach.
    #[error(
        "its form packet holds a field named as {field} is that the field's path does not reach"
    )]
    FormPathMissed {
        /// The removed field's qualified name.
        field: String,
    },
    /// A step of the field's name matches another number of nodes in the `form` packet than in the
    /// template, so the name's index need not name one field in both.
    #[error(
        "its form packet holds other siblings of field {field} than its template does, so the \
         field's name need not name one field in both"
    )]
    FormCountsDiffer {
        /// The removed field's qualified name.
        field: String,
    },
    /// A kept field's name differs from a removed one's in its indexes alone, and the template
    /// holds no field of it.
    #[error(
        "field {other}, which the redaction keeps, is another instance of field {field}, and its \
         template holds the two as one"
    )]
    OtherInstance {
        /// The removed field's qualified name.
        field: String,
        /// The kept field's qualified name.
        other: String,
    },
    /// The `form` packet states the value outside the fields' own values, where the template
    /// states nothing of the kind.
    #[error(
        "an element {element} of its form packet restates the value of field {field}, which its \
         template does not state"
    )]
    FormRestates {
        /// The removed field's qualified name.
        field: String,
        /// The element's local name.
        element: String,
    },
    /// The `datasets` packet states the value in data no field of the form binds.
    #[error(
        "its datasets packet holds the value of field {field} again, in data no field of the form \
         shows"
    )]
    UnboundData {
        /// The removed field's qualified name.
        field: String,
    },
    /// A comment or a processing instruction of a packet restates the value.
    #[error(
        "a comment or processing instruction of its XFA resource restates the value of field {field}"
    )]
    Commented {
        /// The removed field's qualified name.
        field: String,
    },
    /// Another packet of the resource states the value.
    #[error("its {packet} packet holds the value of field {field} as well")]
    OtherPacket {
        /// The removed field's qualified name.
        field: String,
        /// The packet's name.
        packet: String,
    },
    /// Another packet of the resource holds text this program does not read.
    #[error(
        "its {packet} packet holds text this program does not read, which may restate a value the \
         redaction removes"
    )]
    Unsearched {
        /// The packet's name.
        packet: String,
    },
    /// A kept field binds the data value the redaction empties (§K.2; A834).
    #[error("its data value is bound by field {other} as well, which the redaction keeps")]
    SharedData {
        /// The kept field's qualified name.
        other: String,
    },
    /// A script, caption or assist of a packet restates a removed value, so a reader that runs or
    /// shows it would put the value back (2324-D10).
    #[error(
        "an element {element} of its {packet} packet restates the value of field {field}, which a \
         reader running its scripts would write back and a reader showing it would show"
    )]
    Restated {
        /// The removed field's qualified name.
        field: String,
        /// The element's local name: `script`, `variables`, `caption`, `assist` or `message`.
        element: &'static str,
        /// The packet that holds it: `template` or `form`.
        packet: &'static str,
    },
    /// A kept field binds its data by a rule this reader does not follow, so whether it shows the
    /// emptied value cannot be told.
    #[error(
        "field {other}, which the redaction keeps, binds its data by a rule this reader does not \
         follow ({why}), so it may show a value the redaction empties"
    )]
    KeptUnfollowed {
        /// The kept field's qualified name.
        other: String,
        /// The construction not followed, as the template reader names it.
        why: &'static str,
    },
}

/// One packet stream with every value of a removed field emptied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    /// The stream: a packet of the array form, or the whole resource in the stream form.
    pub stream: ObjectId,
    /// Its decoded text, spliced: every byte the redaction did not empty is the producer's.
    pub text: String,
    /// The places emptied, each as a phrase naming the packet and the field, never the value.
    pub places: Vec<String>,
}

/// One packet as read: its stream, its text and its elements, and the packet's own element.
struct Packet {
    stream: ObjectId,
    text: String,
    tree: xml::Tree,
    root: usize,
}

/// The packets the redaction reads beside the `datasets` packet.
struct Packets {
    template: Packet,
    form: Option<Packet>,
    /// The text of every packet the redaction does not splice, by the packet's name, the two that
    /// hold no field's value ([`HOLDS_NO_VALUE`]) left out.
    others: Vec<(String, String)>,
}

/// The packets that hold the processor's options (XFA 3.3 chapter 15) and a locale's words (pages
/// 153–158), and so no field's value.
const HOLDS_NO_VALUE: [&str; 2] = ["config", "localeSet"];

/// The packets the redaction splices.
const SPLICED: [&str; 3] = ["template", "datasets", "form"];

/// A removed field and the values the redaction takes from it, each a line of text, for the
/// search of what restates them.
struct Removed {
    field: String,
    values: Vec<String>,
}

/// Each stream's splices, in the order the streams were first reached.
type ByStream = Vec<(ObjectId, Splices)>;

/// What the search for the values of the removed fields found.
struct Found {
    by_stream: ByStream,
    removed: Vec<Removed>,
    /// What the `datasets` packet states that no field of the form binds, each part on a line.
    unbound: String,
}

/// The ranges of one stream's text to empty, and the phrases naming them.
#[derive(Default)]
struct Splices {
    ranges: Vec<Range<usize>>,
    places: Vec<String>,
}

/// What a redaction that removed the widgets of `fields` — §12.7.4.2's qualified names — leaves
/// of the document's XFA resource; `None` where the document states none.
#[must_use]
pub fn redacted(document: &Document, fields: &[String]) -> Option<Redacted> {
    let stated = super::stated(document).filter(|stated| stated.resource)?;
    if fields.is_empty() {
        return Some(Redacted::Spliced(Vec::new()));
    }
    let whole = |reason: Unclearable| Some(Redacted::Whole(reason));
    if stated.needs_rendering {
        return whole(Unclearable::NeedsRendering);
    }
    let resource = match Resource::read(document) {
        Some(Ok(resource)) => resource,
        Some(Err(error)) => return whole(Unclearable::Unread(error)),
        None => return whole(Unclearable::NotAResource),
    };
    if let Some(why) = resource.template.dynamic() {
        return whole(Unclearable::Dynamic(why));
    }
    // XFA 3.3 pages 229-231: an element that uses a prototype holds what it inherits nowhere in
    // its own text, so a field's default may lie in a prototype other fields share, and emptying
    // it in place would empty it for every one of them (ADR 4408).
    if resource.template.prototyped() {
        return whole(Unclearable::Prototyped);
    }
    if let Some(reason) = resource.config.unfollowed() {
        return whole(Unclearable::ConfigNotFollowed(reason));
    }
    let packets = match other_packets(document, &resource) {
        Ok(packets) => packets,
        Err(reason) => return whole(reason),
    };
    let views = resource.config.views();
    if Template::leaves_out(&packets.template.tree, packets.template.root, views) {
        return whole(Unclearable::OutsideViews);
    }
    let Found {
        by_stream,
        removed,
        unbound,
    } = match splices(document, &resource, &packets, fields) {
        Ok(found) => found,
        Err(reason) => return whole(reason),
    };
    let sought = Sought::new(&removed);
    let spliced = rewritten(&resource, &packets, by_stream);
    match restating(&packets, &sought)
        .and_then(|()| elsewhere(&resource, &packets, &spliced, &unbound, &sought))
    {
        Ok(()) => Some(Redacted::Spliced(spliced)),
        Err(reason) => whole(reason),
    }
}

/// The template's packet and the `form` packet where the resource holds one, with the text of
/// every other: in the stream form each is an element of the one document the `datasets` packet
/// is read from, and in the array form each is a stream of its own.
fn other_packets(document: &Document, resource: &Resource) -> Result<Packets, Unclearable> {
    let datasets = &resource.datasets;
    // The text of a resource that states no `datasets` packet has an empty one put in, which stands
    // nowhere in the file, so there is no stream of it to splice.
    if resource.datasets_stated != DatasetsStated::Packet {
        return Err(Unclearable::Unread(PacketError::Missing("datasets")));
    }
    document.catalog().map_err(Unclearable::Catalog)?;
    let Some(super::Entry::Packets(packets)) = super::entry(document) else {
        // The stream form: one document, which `Resource::read` parsed as the datasets packet.
        let tree = datasets.tree();
        let children = || {
            tree.get(0)
                .map_or_default(|root| root.children.as_slice())
                .iter()
                .filter_map(|&child| tree.get(child))
        };
        repeated(children().map(|element| element.local.as_str()))?;
        let whole = |root| Packet {
            stream: resource.datasets_stream,
            text: datasets.text().to_owned(),
            tree: tree.clone(),
            root,
        };
        let others = children()
            .filter(|element| {
                let local = element.local.as_str();
                !SPLICED.contains(&local) && !HOLDS_NO_VALUE.contains(&local)
            })
            .map(|element| searched(element.local.as_str(), Some(said_within(tree, element))))
            .collect::<Result<_, _>>()?;
        return Ok(Packets {
            template: whole(super::stream_template(tree).ok_or(Unclearable::NoTemplate)?),
            form: tree.child(0, "form").map(whole),
            others,
        });
    };
    let named = |wanted: &str| super::named_packet(&packets, wanted);
    let read = |id: ObjectId, name: &'static str, missing: Unclearable| {
        let (text, tree) = packet(document, id, name).map_err(Unclearable::PacketUnread)?;
        let root = tree.first(name).ok_or(missing)?;
        Ok(Packet {
            stream: id,
            text,
            tree,
            root,
        })
    };
    let (pairs, odd) = packets.as_chunks::<2>();
    repeated(pairs.iter().filter_map(|pair| match pair {
        [Object::String(name), _] => Some(pdf_syntax::text_string(name)),
        _ => None,
    }))?;
    // A `config` packet that does not read may state mapping rules `config.unfollowed()` would
    // have refused, and `Resource::read` reads such a form with the defaults instead.
    if let Some(id) = named("config") {
        packet(document, id, "config").map_err(Unclearable::ConfigUnread)?;
    }
    let template_id = named("template").ok_or(Unclearable::NoTemplate)?;
    let template = read(template_id, "template", Unclearable::NoTemplate)?;
    let form = named("form")
        .map(|id| read(id, "form", Unclearable::NoFormElement))
        .transpose()?;
    let mut others = Vec::new();
    let odd = odd.iter().map(|stream| (None, stream));
    for (name, stream) in pairs
        .iter()
        .map(|[name, stream]| (Some(name), stream))
        .chain(odd)
    {
        let Object::Reference(id) = stream else {
            continue;
        };
        if *id == template_id
            || *id == resource.datasets_stream
            || form.as_ref().is_some_and(|form| form.stream == *id)
        {
            continue;
        }
        let name = match name.map(|name| document.resolve(name)) {
            Some(Object::String(name)) => pdf_syntax::text_string(&name),
            _ => "unnamed".to_owned(),
        };
        if !HOLDS_NO_VALUE.contains(&name.as_str()) {
            others.push(searched(&name, other_text(document, *id))?);
        }
    }
    Ok(Packets {
        template,
        form,
        others,
    })
}

/// A packet's name and text, refused where it has none this program reads: a `pdf` packet encodes
/// a document of its own (XFA 3.3 page 1039), whose text is not in the packet's.
fn searched(name: &str, text: Option<String>) -> Result<(String, String), Unclearable> {
    text.filter(|_| name != "pdf")
        .map(|text| (name.to_owned(), text))
        .ok_or_else(|| Unclearable::Unsearched {
            packet: name.to_owned(),
        })
}

/// What the packet stream `id` says: the text and the attribute values of its elements, or, for
/// one that is no document of its own — the array form's first and last streams are the start tag
/// and the end tag of the whole (ISO 32000-2 §K.2) — its characters as written. `None` where it
/// does not decode to text.
fn other_text(document: &Document, id: ObjectId) -> Option<String> {
    let object = document.get(id);
    let Some(stream) = object.as_stream() else {
        // No stream, so nothing is stated there.
        return Some(String::new());
    };
    // not a repair: a stream that does not decode, or not to text, is `None`, which refuses the
    //   splice.
    let bytes =
        super::decoded_within_bound(document, stream, super::MAX_PACKET_BYTES, "packet").ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    if let Ok(tree) = xml::parse(&bytes) {
        return tree.get(0).map(|root| said_within(&tree, root));
    }
    let mut expanded = String::new();
    // not a repair: a reference left unexpanded is kept as written, which is what is searched.
    let _ = xml::unescape_noting(text, &mut expanded);
    Some(expanded)
}

/// The character data and the attribute values of `element` and of every element below it, each
/// on a line of its own.
fn said_within(tree: &xml::Tree, element: &xml::Element) -> String {
    let mut out = String::new();
    let mut pending = vec![element];
    while let Some(at) = pending.pop() {
        for said in std::iter::once(at.text.as_str()).chain(at.attribute_values()) {
            out.push_str(said);
            out.push('\n');
        }
        pending.extend(at.children.iter().filter_map(|&child| tree.get(child)));
    }
    out
}

/// Refuses a packet name stated twice: the resource is read by the first of each name, so a value
/// a second `datasets`, `form` or `template` holds would be left by a splice of the first, and
/// nothing in §K.2 says which of two is the form's (review 2489-Z11).
fn repeated<N: AsRef<str>>(names: impl Iterator<Item = N>) -> Result<(), Unclearable> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name.as_ref().to_owned()) {
            return Err(Unclearable::PacketTwice {
                packet: name.as_ref().to_owned(),
            });
        }
    }
    Ok(())
}

/// Every range to empty, by stream, for the values of `fields` in the three places, each field
/// with the values it loses, and the data no field binds.
fn splices(
    document: &Document,
    resource: &Resource,
    packets: &Packets,
    fields: &[String],
) -> Result<Found, Unclearable> {
    let template = &resource.template;
    let datasets = &resource.datasets;
    let template_packet = &packets.template;
    // The merge's bindings, made once: a field an ancestor or a sibling match binds (XFA 3.3
    // pages 185–187), or an attribute binds (page 202), lies where the template's own path does
    // not lead, and emptying the node that path names would leave the field's data in place and
    // empty another's.
    let bindings = datasets.bindings(template, &resource.config);
    let form_template = packets
        .form
        .as_ref()
        .map(|packet| read_template(document, packet.stream, &packet.tree, packet.root, &[]));
    if form_template.as_ref().is_some_and(Template::prototyped) {
        return Err(Unclearable::FormPrototyped);
    }
    let mut names = template.names();
    let mut form = packets
        .form
        .as_ref()
        .zip(form_template.as_ref())
        .map(|(packet, form)| (packet, form, form.names()));
    let mut by_stream: ByStream = Vec::new();
    let mut emptied_data: Vec<Bound> = Vec::new();
    let mut targets: HashSet<usize> = HashSet::new();
    let table = crate::view::widgets_by_field_name(document);
    let mut removed: Vec<Removed> = Vec::new();
    for field in fields {
        let located = located(&mut names, field)?;
        let target = located.at;
        targets.insert(target);
        let mut values = table
            .get(field)
            .map_or_default(|widgets| stated_values(document, widgets));

        let ranges = value_ranges(&template_packet.tree, template, target);
        values.extend(ranges_text(&template_packet.text, &ranges));
        if !ranges.is_empty() {
            let splices = splices_of(&mut by_stream, template_packet.stream);
            splices.ranges.extend(ranges);
            splices
                .places
                .push(format!("the template's default value of field {field}"));
        }

        let bound = bindings
            .bound(target)
            .map_err(|why| Unclearable::DataUnbound {
                field: field.clone(),
                why,
            })?;
        let range = match bound {
            Some(Bound::Element(element)) => datasets.tree().get(element).and_then(content),
            Some(Bound::Attribute { element, at }) => datasets
                .attribute_value(element, at)
                .filter(|range| !range.is_empty()),
            None => None,
        };
        if let (Some(bound), Some(range)) = (bound, range) {
            emptied_data.push(bound);
            values.extend(ranges_text(datasets.text(), std::slice::from_ref(&range)));
            let splices = splices_of(&mut by_stream, resource.datasets_stream);
            splices.ranges.push(range);
            splices
                .places
                .push(format!("the datasets packet's data value of field {field}"));
        }

        if let Some((packet, form, form_names)) = &mut form {
            let ranges = form_ranges((packet, form, form_names), template, field, &located)?;
            values.extend(ranges_text(&packet.text, &ranges));
            if !ranges.is_empty() {
                let splices = splices_of(&mut by_stream, packet.stream);
                splices.ranges.extend(ranges);
                splices
                    .places
                    .push(format!("the form packet's value of field {field}"));
            }
        }
        values.sort();
        values.dedup();
        removed.push(Removed {
            field: field.clone(),
            values,
        });
    }
    let emptied = Emptied::new(datasets.tree(), &emptied_data);
    kept_widgets(
        document,
        (template, &mut names),
        &bindings,
        fields,
        &targets,
        &emptied,
    )?;
    let shown = kept_bindings(template, &bindings, &targets, &emptied)?;
    Ok(Found {
        by_stream,
        removed,
        unbound: unbound(resource, &emptied, &shown),
    })
}

/// The one container of the template `field` names, whichever instance of it is meant.
fn located(names: &mut Names<'_>, field: &str) -> Result<Located, Unclearable> {
    let located = names.locate(field).map_err(|why| match why {
        Unresolved::Declined(Construct::Bound) => Unclearable::TooManyNames,
        _ => Unclearable::NoSuchField {
            field: field.to_owned(),
        },
    })?;
    if located.once {
        Ok(located)
    } else {
        Err(Unclearable::Repeated {
            field: field.to_owned(),
        })
    }
}

/// What to empty in the `form` packet for `field`, which `template` holds at `located`: the
/// values of the field its name reaches there, where every step of the name matches as many nodes
/// as in the template, or nothing where the packet holds no such field.
fn form_ranges(
    (packet, form, names): (&Packet, &Template, &mut Names<'_>),
    template: &Template,
    field: &str,
    located: &Located,
) -> Result<Vec<Range<usize>>, Unclearable> {
    match names.locate(field) {
        Ok(found) if found.trail != located.trail => Err(Unclearable::FormCountsDiffer {
            field: field.to_owned(),
        }),
        Ok(found) => Ok(value_ranges(&packet.tree, form, found.at)),
        Err(Unresolved::Declined(Construct::Bound)) => Err(Unclearable::TooManyNames),
        Err(_)
            if template
                .get(located.at)
                .is_none_or(|named| holds_one_named_as(&packet.tree, named)) =>
        {
            Err(Unclearable::FormPathMissed {
                field: field.to_owned(),
            })
        }
        Err(_) => Ok(Vec::new()),
    }
}

/// The text strings a field states as its value and its default (Table 226's `/V` and `/DV`), on
/// each widget and each field above it, a line each.
///
/// A name — a button's state — is not taken: it names an appearance state every kept widget's
/// `/AP` names as well, so a script naming it restates nothing the file does not keep.
fn stated_values(document: &Document, widgets: &[ObjectId]) -> Vec<String> {
    let mut out = Vec::new();
    for &widget in widgets {
        let mut at = Some(widget);
        let mut depth = 0usize;
        while let Some(id) = at
            && depth < crate::forms_data::MAX_FIELD_DEPTH
        {
            depth = depth.saturating_add(1);
            let Some(dict) = document.get(id).as_dict().cloned() else {
                break;
            };
            for key in ["V", "DV"] {
                match document.get_key(&dict, key) {
                    Object::String(bytes) => out.extend(lines(&pdf_syntax::text_string(&bytes))),
                    Object::Array(items) => {
                        for item in items.iter() {
                            if let Object::String(bytes) = document.resolve(item) {
                                out.extend(lines(&pdf_syntax::text_string(&bytes)));
                            }
                        }
                    }
                    _ => {}
                }
            }
            at = dict.get("Parent").and_then(Object::as_reference);
        }
    }
    out
}

/// The text of each of `ranges` of `text`, XML's references expanded, a line each.
fn ranges_text(text: &str, ranges: &[Range<usize>]) -> Vec<String> {
    let mut out = Vec::new();
    for range in ranges {
        let mut expanded = String::new();
        // not a repair: the range is the parser's own, on character boundaries of `text`; a
        // reference left unexpanded is kept as written, which is what is searched for.
        let _ = xml::unescape_noting(text.get(range.clone()).unwrap_or_default(), &mut expanded);
        out.extend(lines(&expanded));
    }
    out
}

/// Each line of `text`, trimmed, that holds a letter or a digit: a value of spaces or punctuation
/// alone would be found in every script.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.chars().any(char::is_alphanumeric))
        .map(str::to_owned)
        .collect()
}

/// The elements read for a restated value: XFA 3.3's `script`, which an event or a calculation
/// runs, the `variables` a script reads (page 374), and the `caption`, `assist` and `message` that
/// show text beside a field.
const RESTATING: [&str; 5] = ["script", "variables", "caption", "assist", "message"];

/// Refuses a splice that leaves a removed value in a script, a caption or another element of
/// [`RESTATING`] of the template or the `form` packet (2324-D10): a reader running the script
/// writes the value back into the field the splice emptied, and one showing the caption shows it.
fn restating(packets: &Packets, sought: &Sought<'_>) -> Result<(), Unclearable> {
    let trees = std::iter::once(("template", &packets.template.tree))
        .chain(packets.form.iter().map(|packet| ("form", &packet.tree)));
    for (packet, tree) in trees {
        for element in &tree.elements {
            let Some(&name) = RESTATING
                .iter()
                .find(|name| element.local.as_str() == **name)
            else {
                continue;
            };
            if let Some(field) = sought.held(&subtree_text(tree, element)) {
                return Err(Unclearable::Restated {
                    field: field.to_owned(),
                    element: name,
                    packet,
                });
            }
        }
    }
    Ok(())
}

/// Refuses a splice that leaves a removed value anywhere else in the resource: text of the `form`
/// packet the template does not state, data no field binds, a comment or processing instruction,
/// or another packet.
fn elsewhere(
    resource: &Resource,
    packets: &Packets,
    spliced: &[Rewritten],
    unbound: &str,
    sought: &Sought<'_>,
) -> Result<(), Unclearable> {
    if let Some(form) = &packets.form
        && let Some((element, field)) = form_restates(&packets.template, form, sought)
    {
        return Err(Unclearable::FormRestates {
            field: field.to_owned(),
            element,
        });
    }
    if let Some(field) = sought.held(unbound) {
        return Err(Unclearable::UnboundData {
            field: field.to_owned(),
        });
    }
    let own = [
        (resource.datasets_stream, resource.datasets.text()),
        (packets.template.stream, packets.template.text.as_str()),
    ];
    let form = packets
        .form
        .iter()
        .map(|form| (form.stream, form.text.as_str()));
    for (stream, as_read) in own.into_iter().chain(form) {
        let text = spliced
            .iter()
            .find(|rewritten| rewritten.stream == stream)
            .map_or(as_read, |rewritten| rewritten.text.as_str());
        if let Some(field) = sought.held(&remarks(text)) {
            return Err(Unclearable::Commented {
                field: field.to_owned(),
            });
        }
    }
    for (packet, text) in &packets.others {
        if let Some(field) = sought.held(text) {
            return Err(Unclearable::OtherPacket {
                field: field.to_owned(),
                packet: packet.clone(),
            });
        }
    }
    Ok(())
}

/// The first element of the `form` packet that states a removed value where neither the template
/// states the same text nor a field holds it as its own value or among its options, with the field
/// the value was removed from.
fn form_restates<'s>(
    template: &Packet,
    form: &Packet,
    sought: &Sought<'s>,
) -> Option<(String, &'s str)> {
    let stated: HashSet<&str> = within(&template.tree, template.root)
        .map(|element| element.text.trim())
        .collect();
    let mut pending = vec![form.root];
    while let Some(element) = pending.pop().and_then(|at| form.tree.get(at)) {
        let text = element.text.trim();
        if !stated.contains(text)
            && let Some(field) = sought.held(text)
        {
            return Some((element.local.as_str().to_owned(), field));
        }
        let holds_a_value = matches!(element.local.as_str(), "field" | "exclGroup");
        pending.extend(element.children.iter().copied().filter(|&child| {
            form.tree.get(child).is_some_and(|child| {
                !(holds_a_value && matches!(child.local.as_str(), "value" | "items"))
            })
        }));
    }
    None
}

/// The element at `root` and every element below it.
fn within(tree: &xml::Tree, root: usize) -> impl Iterator<Item = &xml::Element> {
    let mut pending = vec![root];
    std::iter::from_fn(move || {
        let element = tree.get(pending.pop()?)?;
        pending.extend(element.children.iter().copied());
        Some(element)
    })
}

/// The text of every comment and processing instruction of `text`, each on a line of its own. What
/// a CDATA section holds between the same marks is given too, which can only refuse a splice.
fn remarks(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('<') {
        let (body, close) = if let Some(body) = after.strip_prefix("!--") {
            (body, "-->")
        } else if let Some(body) = after.strip_prefix('?') {
            (body, "?>")
        } else {
            rest = after;
            continue;
        };
        let Some((said, after)) = body.split_once(close) else {
            break;
        };
        out.push_str(said);
        out.push('\n');
        rest = after;
    }
    out
}

/// What the `datasets` packet states that no field shows: the text and the attribute values of its
/// data outside what `emptied` and `shown` hold, and the text of whatever stands beside the data.
fn unbound(resource: &Resource, emptied: &Emptied, shown: &Emptied) -> String {
    let tree = resource.datasets.tree();
    let data = resource.datasets.data().and_then(|data| tree.get(data));
    let mut out = String::new();
    let mut say = |said: &str| {
        out.push_str(said);
        out.push('\n');
    };
    // not a repair: a packet of another root is read whole from its first element.
    let root = tree.first("datasets").unwrap_or(0);
    let mut pending = vec![root];
    while let Some(at) = pending.pop() {
        let Some(element) = tree.get(at) else {
            continue;
        };
        pending.extend(element.children.iter().copied());
        let is_data =
            data.is_some_and(|data| data.start <= element.start && element.end <= data.end);
        if is_data {
            for (position, value) in element.attribute_values().enumerate() {
                let bound = Bound::Attribute {
                    element: at,
                    at: position,
                };
                if !emptied.holds(tree, bound) && !shown.holds(tree, bound) {
                    say(value);
                }
            }
        }
        let bound = Bound::Element(at);
        if !emptied.holds(tree, bound) && !shown.holds(tree, bound) {
            say(&element.text);
        }
    }
    out
}

/// The character data of `element` and of every element below it, each part on a line of its
/// own.
fn subtree_text(tree: &xml::Tree, element: &xml::Element) -> String {
    let mut out = String::new();
    let mut pending = vec![element];
    while let Some(at) = pending.pop() {
        out.push_str(&at.text);
        out.push('\n');
        pending.extend(at.children.iter().filter_map(|&child| tree.get(child)));
    }
    out
}

/// The splices of `stream`, added where it has none yet.
fn splices_of(by_stream: &mut Vec<(ObjectId, Splices)>, stream: ObjectId) -> &mut Splices {
    let index = if let Some(index) = by_stream.iter().position(|(id, _)| *id == stream) {
        index
    } else {
        by_stream.push((stream, Splices::default()));
        by_stream.len().saturating_sub(1)
    };
    // `index` is a position the vector holds: found by `position`, or the element just pushed.
    &mut by_stream[index].1
}

/// Data nodes the form binds, asked whether another node is one of them, inside one or around one.
struct Emptied {
    nodes: HashSet<Bound>,
    /// The spans of the elements among them, the outermost alone, by where they start: spans of
    /// one document nest or are apart, so these are apart.
    outermost: Vec<Range<usize>>,
    /// Where each node's element starts, in order.
    starts: Vec<usize>,
}

impl Emptied {
    fn new(tree: &xml::Tree, bounds: &[Bound]) -> Self {
        let mut spans: Vec<Range<usize>> = Vec::new();
        let mut starts = Vec::with_capacity(bounds.len());
        for bound in bounds {
            let Some(element) = tree.get(element_of(*bound)) else {
                continue;
            };
            starts.push(element.start);
            if matches!(bound, Bound::Element(_)) {
                spans.push(element.start..element.end);
            }
        }
        starts.sort_unstable();
        spans.sort_unstable_by_key(|span| (span.start, std::cmp::Reverse(span.end)));
        let mut outermost: Vec<Range<usize>> = Vec::new();
        for span in spans {
            if outermost.last().is_none_or(|last| last.end <= span.start) {
                outermost.push(span);
            }
        }
        Self {
            nodes: bounds.iter().copied().collect(),
            outermost,
            starts,
        }
    }

    /// Whether `bound` is one of the nodes or lies in the content of one. An attribute is not in
    /// the content of the element that states it.
    fn holds(&self, tree: &xml::Tree, bound: Bound) -> bool {
        if self.nodes.contains(&bound) {
            return true;
        }
        let Some(element) = tree.get(element_of(bound)) else {
            return false;
        };
        let before = self
            .outermost
            .partition_point(|span| span.start < element.start);
        before
            .checked_sub(1)
            .and_then(|last| self.outermost.get(last))
            .is_some_and(|span| element.end <= span.end)
    }

    /// Whether `bound` shares a value with one of the nodes: [`Self::holds`] it, or is an element
    /// around one. A data group an exclusion group binds in its long format holds the values its
    /// buttons bind (XFA 3.3 pages 196–197), which a field may bind by a reference of its own.
    fn shares(&self, tree: &xml::Tree, bound: Bound) -> bool {
        self.holds(tree, bound)
            || matches!(bound, Bound::Element(at) if tree.get(at).is_some_and(|element| {
                let inside = self.starts.partition_point(|&start| start <= element.start);
                self.starts.get(inside).is_some_and(|&start| start < element.end)
            }))
    }
}

/// The element a binding names, or whose start tag states the attribute it names.
fn element_of(bound: Bound) -> usize {
    match bound {
        Bound::Element(element) | Bound::Attribute { element, .. } => element,
    }
}

/// Refuses a splice that would empty a value a field outside the redaction holds too: §K.2 would
/// then be broken for that field, whose `/V` the redaction keeps.
///
/// A kept field whose binding [`Bindings::bound`] does not follow is refused as well: what
/// it binds cannot be told, so neither can whether it shares a value the splice empties, and the
/// answer that cannot leave a kept field showing removed data is the one that sends the resource
/// whole (ADR 6400). A name that resolves to a node displaying no data value — one that is no
/// field or exclusion group, or one of the page background that states no data reference (XFA 3.3
/// page 271) — shares none, and is passed over as `bound` itself says. So is a name the template
/// holds nothing of, a field added beside the form, unless it is a removed field's but for its
/// indexes: that one is an instance of the same template node.
fn kept_widgets(
    document: &Document,
    (template, names): (&Template, &mut Names<'_>),
    bindings: &Bindings<'_>,
    fields: &[String],
    targets: &HashSet<usize>,
    emptied: &Emptied,
) -> Result<(), Unclearable> {
    let tree = bindings.tree();
    let redacted: HashSet<&str> = fields.iter().map(String::as_str).collect();
    let unindexed: std::collections::HashMap<String, &String> = fields
        .iter()
        .map(|field| (without_indexes(field), field))
        .collect();
    for other in crate::view::widgets_by_field_name(document).keys() {
        // The template resolves a name given as text.
        let other = other.to_string();
        if redacted.contains(other.as_str()) {
            continue;
        }
        let target = match names.resolve(&other) {
            Ok(target) => target,
            Err(Unresolved::Declined(Construct::Bound)) => return Err(Unclearable::TooManyNames),
            Err(_) => match unindexed.get(&without_indexes(&other)) {
                Some(field) => {
                    return Err(Unclearable::OtherInstance {
                        field: (*field).clone(),
                        other,
                    });
                }
                None => continue,
            },
        };
        if targets.contains(&target) {
            return Err(Unclearable::SharedData { other });
        }
        if emptied.nodes.is_empty() || !template.displays_data(target) {
            continue;
        }
        match bindings.bound(target) {
            Ok(Some(bound)) if emptied.shares(tree, bound) => {
                return Err(Unclearable::SharedData { other });
            }
            Ok(_) => {}
            Err(why) => {
                return Err(Unclearable::KeptUnfollowed { other, why });
            }
        }
    }
    Ok(())
}

/// Refuses a splice that would empty a data value a field of the template outside the redaction
/// binds, a widget of its own or not — the `form` packet holds that field's value all the same —
/// and answers what those fields bind.
fn kept_bindings(
    template: &Template,
    bindings: &Bindings<'_>,
    targets: &HashSet<usize>,
    emptied: &Emptied,
) -> Result<Emptied, Unclearable> {
    let tree = bindings.tree();
    let mut kept: Vec<(usize, Bound)> = bindings.merged().collect();
    if kept.is_empty() {
        // The merge does not answer, and the template's direct path does.
        kept.extend((0..template.container_count()).filter_map(|at| {
            // not a repair: a container that path is not followed for is one a widget names,
            //   refused before this, or binds nothing.
            let bound = template
                .displays_data(at)
                .then(|| bindings.bound(at).ok().flatten());
            Some((at, bound.flatten()?))
        }));
    }
    kept.retain(|&(at, _)| {
        template
            .get(at)
            .is_some_and(|held| matches!(held.class, Class::Field | Class::ExclGroup))
            && !in_one_of(template, at, targets)
    });
    if let Some(&(at, _)) = kept.iter().find(|&&(_, bound)| emptied.shares(tree, bound)) {
        return Err(Unclearable::SharedData {
            other: path_of(template, at),
        });
    }
    let bounds: Vec<Bound> = kept.into_iter().map(|(_, bound)| bound).collect();
    Ok(Emptied::new(tree, &bounds))
}

/// Whether the container `at` is one of `targets` or inside one: a button of a redacted exclusion
/// group.
fn in_one_of(template: &Template, at: usize, targets: &HashSet<usize>) -> bool {
    let mut level = Some(at);
    while let Some(here) = level {
        if targets.contains(&here) {
            return true;
        }
        level = template.get(here).and_then(|container| container.parent);
    }
    false
}

/// The names of the container `at` and of those above it, joined as a field's name joins them.
fn path_of(template: &Template, at: usize) -> String {
    let mut names = Vec::new();
    let mut level = Some(at);
    while let Some(container) = level.and_then(|here| template.get(here)) {
        names.extend(container.name.as_deref());
        level = container.parent;
    }
    names.reverse();
    names.join(".")
}

/// A field's name without the indexes of its steps.
fn without_indexes(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut inside = false;
    for character in name.chars() {
        match character {
            '[' => inside = true,
            ']' => inside = false,
            _ if inside => {}
            _ => out.push(character),
        }
    }
    out
}

/// Whether the packet holds a field or exclusion group named as `container` is, or, for a nameless
/// one, which a field's name reaches by its class (XFA 3.3 page 96), any element of its class.
fn holds_one_named_as(tree: &xml::Tree, container: &Container) -> bool {
    tree.elements
        .iter()
        .any(|element| match container.name.as_deref() {
            Some(name) => {
                matches!(element.local.as_str(), "field" | "exclGroup")
                    && element.attribute("name") == Some(name)
            }
            None => element.local.as_str() == container.class.name(),
        })
}

/// The content of an element, where it has any.
fn content(element: &xml::Element) -> Option<Range<usize>> {
    element.content.clone().filter(|range| !range.is_empty())
}

/// The ranges that hold the value of container `target` of `template`, read from `tree`: the
/// content of each element its `value` holds — the typed element kept, its content emptied — and
/// for an exclusion group the same of each of its fields.
fn value_ranges(tree: &xml::Tree, template: &Template, target: usize) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut pending = vec![target];
    while let Some(at) = pending.pop() {
        let Some(container) = template.get(at) else {
            continue;
        };
        match container.class {
            Class::ExclGroup => pending.extend(container.children.iter().copied()),
            Class::Field => {}
            _ => continue,
        }
        // Every `value`, though the schema allows one: a second would keep what it holds.
        let values = tree
            .get(container.element)
            .map_or_default(|element| element.children.as_slice())
            .iter()
            .filter_map(|&child| tree.get(child))
            .filter(|child| child.local.as_str() == "value");
        for value in values {
            if !value.text.trim().is_empty() {
                out.extend(content(value));
                continue;
            }
            out.extend(
                value
                    .children
                    .iter()
                    .filter_map(|&child| tree.get(child).and_then(content)),
            );
        }
    }
    out
}

/// Each stream's text with its ranges emptied, the packets read once more by stream.
fn rewritten(resource: &Resource, packets: &Packets, by_stream: ByStream) -> Vec<Rewritten> {
    let text_of = |stream: ObjectId| -> &str {
        if stream == resource.datasets_stream {
            resource.datasets.text()
        } else if stream == packets.template.stream {
            &packets.template.text
        } else {
            packets
                .form
                .as_ref()
                .map_or("", |packet| packet.text.as_str())
        }
    };
    by_stream
        .into_iter()
        .map(|(stream, splices)| Rewritten {
            stream,
            text: emptied(text_of(stream), splices.ranges),
            places: splices.places,
        })
        .collect()
}

/// `text` with every range emptied; a range inside another is the other's.
fn emptied(text: &str, mut ranges: Vec<Range<usize>>) -> String {
    ranges.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for range in ranges {
        if range.start < from {
            continue;
        }
        // not a repair: the ranges are the parser's own, on character boundaries of `text`.
        out.push_str(text.get(from..range.start).unwrap_or_default());
        from = range.end;
    }
    // not a repair: as above, the end of the last range this parser handed out.
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

#[cfg(test)]
mod tests {
    use super::{Redacted, emptied, redacted};
    use pdf_syntax::Document;

    /// A one-page document whose `AcroForm` holds the text field `form1[0].F[0]` and whose
    /// `/XFA` is the array `xfa`, written with `packets` as objects 5 onwards.
    fn hybrid(xfa: &str, packets: &[&str]) -> Document {
        hybrid_with_widgets(xfa, packets, &[])
    }

    /// [`hybrid`], its field `form1[0]` the parent of one text field widget for each name of
    /// `kids`, written after the packets.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a fixture of a few objects of a few hundred bytes: no length or number is near \
                  usize's bound"
    )]
    pub(super) fn hybrid_with_widgets(xfa: &str, packets: &[&str], kids: &[&str]) -> Document {
        use std::fmt::Write as _;
        let first_kid = 5 + packets.len();
        let references: Vec<String> = (first_kid..first_kid + kids.len())
            .map(|number| format!("{number} 0 R"))
            .collect();
        let mut objects = vec![
            format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /XFA {xfa} >> >>"),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [{}] >>",
                references.join(" ")
            ),
            format!(
                "<< /FT /Tx /T (form1[0]) /Kids [{}] >>",
                references.join(" ")
            ),
        ];
        for packet in packets {
            objects.push(format!(
                "<< /Length {} >>\nstream\n{packet}\nendstream",
                packet.len() + 1
            ));
        }
        for kid in kids {
            objects.push(format!(
                "<< /FT /Tx /T ({kid}) /Parent 4 0 R /Type /Annot /Subtype /Widget \
                 /Rect [0 0 10 10] /P 3 0 R >>"
            ));
        }
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
        }
        let xref_at = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len() + 1
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    const TEMPLATE: &str = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
        <subform name=\"form1\"><field name=\"F\"><ui><textEdit/></ui></field></subform>\
        </template>";

    fn datasets(value: &str) -> String {
        format!(
            "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
             <form1><F>{value}</F></form1></xfa:data></xfa:datasets>"
        )
    }

    fn redacting_f(document: &Document) -> Option<Redacted> {
        redacted(document, &["form1[0].F[0]".to_owned()])
    }

    /// The fixture itself splices: one `datasets` packet, the field's data value emptied.
    /// The template of [`TEMPLATE`] with `inside` written into field `F`.
    fn template_with(inside: &str) -> String {
        format!(
            "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
             <subform name=\"form1\"><field name=\"F\"><ui><textEdit/></ui>{inside}</field>\
             </subform></template>"
        )
    }

    /// An initialize event that assigns the removed value writes it back into the field the
    /// splice emptied when a reader that runs scripts opens the form, so the resource goes whole
    /// and the script with it (2324-D10).
    #[test]
    fn a_script_restating_the_value_sends_the_resource_whole() {
        let template = template_with(
            "<event activity=\"initialize\"><script contentType=\"application/x-javascript\">\
             this.rawValue = \"SECRETX\";</script></event>",
        );
        let data = datasets("SECRETX");
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[&template, &data]);
        let answer = redacting_f(&document);
        assert!(
            matches!(
                &answer,
                Some(Redacted::Whole(super::Unclearable::Restated {
                    element: "script",
                    packet: "template",
                    ..
                }))
            ),
            "{answer:?}"
        );
    }

    /// A caption that spells the removed value shows it beside the field (2324-D10); letter case
    /// does not hide it.
    #[test]
    fn a_caption_restating_the_value_sends_the_resource_whole() {
        let template =
            template_with("<caption><value><text>Code: secretx</text></value></caption>");
        let data = datasets("SECRETX");
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[&template, &data]);
        assert!(matches!(
            redacting_f(&document),
            Some(Redacted::Whole(super::Unclearable::Restated {
                element: "caption",
                ..
            }))
        ));
    }

    /// A script that does not spell the value, or spells it only inside a longer word, restates
    /// nothing, and the splice stands.
    #[test]
    fn a_script_not_restating_the_value_leaves_the_splice() {
        let template = template_with(
            "<calculate><script>this.rawValue = SECRETXY.rawValue;</script></calculate>",
        );
        let data = datasets("SECRETX");
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[&template, &data]);
        assert!(matches!(
            redacting_f(&document),
            Some(Redacted::Spliced(streams)) if !streams.is_empty()
        ));
    }

    #[test]
    fn one_datasets_packet_is_spliced() {
        let first = datasets("secret");
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[TEMPLATE, &first]);
        assert!(
            matches!(redacting_f(&document), Some(Redacted::Spliced(_))),
            "{:?}",
            redacting_f(&document)
        );
    }

    /// §K.2's array names each packet, and nothing in it says which of two `datasets` entries is
    /// the form's data, so a value the second holds could survive a splice of the first: the
    /// resource goes whole (§12.5.6.23's "remove all traces"; review 2489-Z11).
    #[test]
    fn a_second_datasets_packet_sends_the_resource_whole() {
        let (first, second) = (datasets("-"), datasets("secret"));
        let document = hybrid(
            "[(template) 5 0 R (datasets) 6 0 R (datasets) 7 0 R]",
            &[TEMPLATE, &first, &second],
        );
        let Some(Redacted::Whole(reason)) = redacting_f(&document) else {
            panic!("a second datasets packet sends the resource whole");
        };
        assert_eq!(
            reason,
            super::Unclearable::PacketTwice {
                packet: "datasets".to_owned()
            }
        );
        assert_eq!(
            reason.to_string(),
            "the XFA resource states its datasets packet twice, and a value the second holds \
             could survive a redaction of the first"
        );
    }

    /// A stated `config` packet that does not read may hold mapping rules the redaction cannot
    /// see, so certainty is lost and the resource goes whole, the packet named (2489-Z11).
    #[test]
    fn an_unreadable_config_sends_the_resource_whole() {
        let first = datasets("secret");
        let document = hybrid(
            "[(template) 5 0 R (datasets) 6 0 R (config) 7 0 R]",
            &[TEMPLATE, &first, "<config><broken></config>"],
        );
        let outcome = redacting_f(&document);
        assert!(
            matches!(&outcome, Some(Redacted::Whole(reason @ super::Unclearable::ConfigUnread(error)))
                if reason.to_string()
                    == format!("{error}, so mapping rules it may state are not seen")),
            "{outcome:?}"
        );
        // Reading the form sets the packet aside under the defaults, and says so at its stream.
        assert!(super::Resource::read(&document).is_some_and(|read| read.is_ok()));
        assert!(
            document.repairs().iter().any(|repair| {
                repair.class.name == crate::repair::XFA_CONFIG_UNREADABLE.name
                    && repair.at == pdf_syntax::Site::Object(pdf_syntax::ObjectId::new(7, 0))
            }),
            "{:?}",
            document.repairs()
        );
    }

    /// XFA 3.3 page 230, Example 6.11: a field that uses a prototype field inherits its `value`,
    /// the default the redaction empties, from an element other fields may use too, so the
    /// resource goes whole rather than empty it for each (ADR 4408).
    #[test]
    fn a_template_with_prototypes_sends_the_resource_whole() {
        const PROTOTYPED: &str = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
            <subform name=\"form1\"><proto><field id=\"P\"><value><text>secret</text></value>\
            </field></proto><field name=\"F\" use=\"#P\"><ui><textEdit/></ui></field></subform>\
            </template>";
        let first = datasets("secret");
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[PROTOTYPED, &first]);
        let outcome = redacting_f(&document);
        assert_eq!(
            outcome,
            Some(Redacted::Whole(super::Unclearable::Prototyped)),
            "{outcome:?}"
        );
    }

    #[test]
    fn a_range_inside_another_is_the_other_s() {
        assert_eq!(emptied("<a><b>x</b>y</a>", vec![6..7, 3..12]), "<a></a>");
    }

    /// The datasets packet's text the redaction of `F` leaves, where it splices.
    fn spliced_datasets(document: &Document) -> String {
        match redacting_f(document) {
            Some(Redacted::Spliced(streams)) => streams
                .iter()
                .find(|stream| stream.text.contains("xfa:data"))
                .map(|stream| stream.text.clone())
                .expect("the datasets packet is spliced"),
            other => panic!("not spliced: {other:?}"),
        }
    }

    /// XFA 3.3 page 200: a node a match bound is not bound again. The ancestor match of the
    /// field `F` inside the subform `g`, which the data holds no group for (page 185), takes the
    /// record's first `F` before the root's own `F` is reached, so `form1.F` binds the second —
    /// where the template's direct path names the first. The redaction empties the value the
    /// merge bound and leaves the other field's.
    #[test]
    fn the_value_emptied_is_the_one_the_merge_bound() {
        let template = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
             <subform name=\"form1\"><subform name=\"g\"><field name=\"F\"/></subform>\
             <field name=\"F\"><ui><textEdit/></ui></field></subform></template>";
        let data = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
             <xfa:data><form1><F>shown</F><F>SECRETX</F></form1></xfa:data></xfa:datasets>";
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[template, data]);
        let text = spliced_datasets(&document);
        assert!(
            text.contains("<form1><F>shown</F><F></F></form1>"),
            "{text}"
        );
    }

    /// XFA 3.3 page 202: a field no element of the data matches binds an attribute of a data
    /// value of its name, and the redaction empties the attribute's value, which the template's
    /// direct path never reached.
    #[test]
    fn a_value_bound_to_an_attribute_is_emptied() {
        let template = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
             <subform name=\"form1\"><field name=\"street\"/>\
             <field name=\"F\"><ui><textEdit/></ui></field></subform></template>";
        let data = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
             <xfa:data><form1><street F=\"SECRETX\">99</street></form1></xfa:data>\
             </xfa:datasets>";
        let document = hybrid("[(template) 5 0 R (datasets) 6 0 R]", &[template, data]);
        let text = spliced_datasets(&document);
        assert!(text.contains("<street F=\"\">99</street>"), "{text}");
    }

    #[test]
    fn every_byte_outside_the_ranges_is_kept() {
        assert_eq!(
            emptied("<v>1</v><w>2</w>", vec![11..12, 3..4]),
            "<v></v><w></w>"
        );
    }

    /// XFA 3.3 page 271: a page background's field displays the data an explicit reference names, so
    /// one that names the emptied value would show what was removed, and one that names none shows
    /// no data and leaves the splice as it is.
    #[test]
    fn a_kept_page_background_field_shares_the_value_its_reference_names() {
        let redacting_f_under = |binding: &str| {
            let template = format!(
                "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
                 <subform name=\"form1\"><pageSet name=\"S\"><pageArea name=\"P\">\
                 <field name=\"G\"><ui><textEdit/></ui>{binding}</field></pageArea></pageSet>\
                 <field name=\"F\"><ui><textEdit/></ui></field></subform></template>"
            );
            let data = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                        <xfa:data><form1><F>secret</F></form1></xfa:data></xfa:datasets>";
            let document = hybrid_with_widgets(
                "[(template) 5 0 R (datasets) 6 0 R]",
                &[&template, data],
                &["F[0]", "S[0].P[0].G[0]"],
            );
            redacting_f(&document)
        };
        let shared = redacting_f_under("<bind match=\"dataRef\" ref=\"$record.F\"/>");
        assert!(
            matches!(&shared, Some(Redacted::Whole(super::Unclearable::SharedData { other }))
                if other == "form1[0].S[0].P[0].G[0]"),
            "{shared:?}"
        );
        let named_alike = redacting_f_under("");
        assert!(
            matches!(&named_alike, Some(Redacted::Spliced(rewritten)) if !rewritten.is_empty()),
            "{named_alike:?}"
        );
    }

    /// The redaction empties `F`'s data value, so a kept field that displays the same value would
    /// show what was removed (§K.2, A834): where `G` binds that value the resource goes whole, and
    /// where `G`'s binding is one `Bindings::bound` does not follow — a `[*]` step — whether it
    /// does cannot be told, so it goes whole as well, naming `G`. A `G` bound elsewhere is spliced.
    #[test]
    fn a_kept_field_whose_binding_is_not_followed_sends_the_resource_whole() {
        let redacting_f_beside = |binding: &str| {
            let template = format!(
                "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
                 <subform name=\"form1\"><field name=\"F\"><ui><textEdit/></ui></field>\
                 <field name=\"G\"><ui><textEdit/></ui>{binding}</field></subform></template>"
            );
            let data = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                        <xfa:data><form1><F>secret</F><H>kept</H></form1></xfa:data>\
                        </xfa:datasets>";
            let document = hybrid_with_widgets(
                "[(template) 5 0 R (datasets) 6 0 R]",
                &[&template, data],
                &["F[0]", "G[0]"],
            );
            redacting_f(&document)
        };
        let unfollowed = redacting_f_beside("<bind match=\"dataRef\" ref=\"$record.F[*]\"/>");
        assert!(
            matches!(&unfollowed, Some(Redacted::Whole(super::Unclearable::KeptUnfollowed {
                other, ..
            })) if other == "form1[0].G[0]"),
            "{unfollowed:?}"
        );
        let shared = redacting_f_beside("<bind match=\"dataRef\" ref=\"$record.F\"/>");
        let Some(Redacted::Whole(reason)) = shared else {
            panic!("a kept field binding the emptied value sends the resource whole");
        };
        assert_eq!(
            reason,
            super::Unclearable::SharedData {
                other: "form1[0].G[0]".to_owned()
            }
        );
        assert_eq!(
            reason.to_string(),
            "its data value is bound by field form1[0].G[0] as well, which the redaction keeps"
        );
        let elsewhere = redacting_f_beside("<bind match=\"dataRef\" ref=\"$record.H\"/>");
        assert!(
            matches!(&elsewhere, Some(Redacted::Spliced(rewritten)) if !rewritten.is_empty()),
            "{elsewhere:?}"
        );
    }
}
