//! An extension schema container missing a field nothing in the file states, discarded with the
//! properties it described (`doc/pdf-a-mitigations.md`'s
//! `metadata/extension-schema-container-fields` entry).
//!
//! ISO 19005-2 section 6.6.2.3.3's four tables say which fields a container's schema, property,
//! value type and field descriptions state. A field stated with another prefix is respelled
//! without asking anyone; a field the packet does not state at all — a schema's name, a
//! property's description, a value's category — is in no part of the file, so writing one would
//! be this converter inventing metadata about metadata. What is left is the catalogue's `discard`:
//! the container goes, and with it every property it alone described, because section 6.6.2.3.1
//! admits a property only where its schema is predefined or described — which is section 3.9's
//! removal of `doc/pdf-a-conversion-limits.md`, and the same loss, `metadata-property`, named
//! property by property in the report and in `xmpMM:History`.
//!
//! **A property goes only where the cut leaves it undescribed**, by the judge's own reading
//! (`pdf_archive::undescribed_schemas`) of the packet with the descriptions gone. A container
//! may describe a namespace a predefined schema owns — TCPDF describes Adobe's PDF schema with no
//! properties at all — and `pdf:Producer` is admitted by the XMP Specification's schema whether
//! or not any container names it, so removing it would lose a value section 6.6.2.3.1 never
//! asked to go (ADR 9294).
//!
//! **The incomplete description rather than the whole container, where the container can say
//! which it is.** A container holding complete and incomplete schema descriptions loses only the
//! incomplete ones, by `pdf_model::xmp::remove_items`, and with them only the properties of the
//! namespaces no description left behind describes — a complete description's properties are
//! still described, so nothing asks for them to go (`doc/adr/2131`). The whole container goes
//! where every description in it is incomplete, and where the packet does not state exactly one
//! container whose value is a bag: then `pdf_archive::incomplete_schema_descriptions` cannot say
//! which items of which bag are the incomplete ones. The report names every description and
//! every property either cut takes, so the cost is visible where it is paid.

use std::collections::BTreeSet;

use pdf_archive::MisusedProperty;
use pdf_model::xmp::{self, Detail, Name as XmpName};

use super::decision::Because;

/// ISO 19005-2 section 6.6.2.3.2's container property, `pdfaExtension:schemas`.
const CONTAINER: (&str, &str) = ("http://www.aiim.org/pdfa/ns/extension/", "schemas");

/// Section 6.6.2.3.3's Table 2 field naming the namespace a schema description describes.
const NAMESPACE_URI: (&str, &str) = ("http://www.aiim.org/pdfa/ns/schema#", "namespaceURI");

/// Why the container went, in the words a report prints beside it.
const CONTAINER_BECAUSE: &str = "this extension schema container left out a field ISO 19005-2 \
     section 6.6.2.3.3 requires and the file states nowhere, so it was discarded with every \
     property it described";

/// Why one schema description went, in the words a report prints beside it.
const DESCRIPTION_BECAUSE: &str = "this schema description in the extension schema container \
     left out a field ISO 19005-2 section 6.6.2.3.3 requires and the file states nowhere, so it \
     was discarded with every property only it described; the container's other descriptions \
     stay";

/// Why a property only a discarded description described went.
const DESCRIBED_BECAUSE: &str = "the only schema description of this property's namespace left \
     out a field ISO 19005-2 section 6.6.2.3.3 requires and the file states nowhere, so the \
     description was discarded and the properties it described went with it";

/// Why a property the container described went, in the words a report prints beside it.
const BECAUSE: &str = "the extension schema container describing this property's namespace left \
     out a field ISO 19005-2 section 6.6.2.3.3 requires and the file states nowhere, so the \
     container was discarded and every property it described went with it";

/// Why the packet could not be read or cut.
const NOT_CUT: &str = "this packet's extension schema container leaves out a field ISO 19005-2 \
     section 6.6.2.3.3 requires, and the packet could not be read or edited to discard the \
     container and the properties it describes";

/// Why the cut packet still fails.
const STILL_THERE: &str = "the extension schema container was cut from this packet and the \
     packet read back still leaves out a container field ISO 19005-2 section 6.6.2.3.3 requires";

/// Why a container stated as an ordered array could not be restated as the bag its type is.
const NOT_RESTATED: &str = "this packet's extension schema container is an ordered array where \
     ISO 19005-2 section 6.6.2.3.2 gives it the type of a bag, and the packet could not be read or \
     edited to restate it as one";

/// Why a description's list stated as a bag could not be restated as the ordered array it is.
const LIST_NOT_RESTATED: &str = "a schema description in this packet states a list as a bag \
     where ISO 19005-2 section 6.6.2.3.3 gives it an ordered array, and the packet could not be \
     read or edited to restate it as one";

/// The lists section 6.6.2.3.3's Tables 3 and 5 type as ordered arrays: a schema's properties and
/// value types, and a value type's fields.
const LISTS: [(&str, &str); 3] = [
    ("http://www.aiim.org/pdfa/ns/schema#", "property"),
    ("http://www.aiim.org/pdfa/ns/schema#", "valueType"),
    ("http://www.aiim.org/pdfa/ns/type#", "field"),
];

/// The packet with its container and each list inside its descriptions stated in the array form
/// its type names ([`restated_as_bag`], [`lists_as_sequences`]); `None` where each already is.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the writer refuses the packet.
pub(super) fn restated_arrays(bytes: &[u8]) -> Result<Option<Vec<u8>>, Because> {
    let bagged = restated_as_bag(bytes)?;
    let ordered = lists_as_sequences(bagged.as_deref().unwrap_or(bytes))?;
    Ok(ordered.or(bagged))
}

/// The packet with every list of [`LISTS`] it states as an `rdf:Bag` stated as an `rdf:Seq`;
/// `None` where it states none.
///
/// A restatement for [`restated_as_bag`]'s reason: every item stays, in the order the packet has
/// them in, and no clause gives that order a meaning a reader could take from it (ADR 9654).
fn lists_as_sequences(bytes: &[u8]) -> Result<Option<Vec<u8>>, Because> {
    let mut restated = bytes.to_vec();
    for (namespace, local) in LISTS {
        let list = XmpName {
            namespace: namespace.to_owned(),
            local: local.to_owned(),
        };
        restated = xmp::field_bag_as_seq(&restated, &list)
            .map_err(|_| Because::NotBuiltYet(LIST_NOT_RESTATED))?;
    }
    Ok((restated != bytes).then_some(restated))
}

/// The packet with its container restated as the bag ISO 19005-2 section 6.6.2.3.2's type
/// `Bag Schema` names, where the packet states it as an `rdf:Seq`; `None` where it does not.
///
/// **A restatement rather than a cut** (`doc/adr/5941`). The items are the producer's own schema
/// descriptions and every one of them stays; the one thing an `rdf:Seq` says that a bag does not
/// is that their order means something, and no clause gives an order of schema descriptions a
/// meaning. An `rdf:Alt` is left for the cut: alternatives are a claim about what the items mean.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the writer refuses the packet.
fn restated_as_bag(bytes: &[u8]) -> Result<Option<Vec<u8>>, Because> {
    let container = XmpName {
        namespace: CONTAINER.0.to_owned(),
        local: CONTAINER.1.to_owned(),
    };
    let restated =
        xmp::seq_as_bag(bytes, &container).map_err(|_| Because::NotBuiltYet(NOT_RESTATED))?;
    Ok((restated != bytes).then_some(restated))
}

/// The packet without its container and the properties in the namespaces it described, and those
/// properties named as a report names a removal.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the packet does not parse, the writer refuses the cut, or the
/// packet read back still fails the requirement.
///
/// What is left may still misspell a field of a description it kept; that is the respelling's to
/// answer, and the caller asks it of the packet this returns.
pub(super) fn discarded(bytes: &[u8]) -> Result<Cut, Because> {
    let properties = xmp::Xmp::parse_detail(bytes).map_err(|_| Because::NotBuiltYet(NOT_CUT))?;
    let is = |name: &XmpName, (namespace, local): (&str, &str)| {
        name.namespace == namespace && name.local == local
    };
    if let Some(cut) = narrower(bytes, &properties)? {
        return Ok(cut);
    }
    let described: BTreeSet<String> = properties
        .iter()
        .filter(|property| is(&property.name, CONTAINER))
        .filter_map(|container| container.value.array())
        .flatten()
        .filter_map(|schema| schema.field(NAMESPACE_URI.0, NAMESPACE_URI.1))
        .filter_map(|uri| uri.value.text().map(str::to_owned))
        .collect();
    let container = XmpName {
        namespace: CONTAINER.0.to_owned(),
        local: CONTAINER.1.to_owned(),
    };
    let orphaned = left_undescribed(
        &xmp::remove(bytes, std::slice::from_ref(&container))
            .map_err(|_| Because::NotBuiltYet(NOT_CUT))?,
    );
    let mut names = Vec::new();
    let mut removed = Vec::new();
    // The container is a property too, and the first named: a schema describing no property
    // still loses its description, and that is what the history and the report owe a reader.
    for property in &properties {
        let takes_it = described.contains(&property.name.namespace)
            && orphaned.contains(&(property.name.namespace.clone(), property.name.local.clone()));
        if !is(&property.name, CONTAINER) && !takes_it {
            continue;
        }
        removed.push(MisusedProperty {
            name: property.name.clone(),
            spelled: format!("{}:{}", property.prefix, property.name.local),
            stated: stated(&property.value),
            because: if is(&property.name, CONTAINER) {
                CONTAINER_BECAUSE
            } else {
                BECAUSE
            }
            .to_owned(),
        });
        names.push(property.name.clone());
    }
    let cut = xmp::remove(bytes, &names).map_err(|_| Because::NotBuiltYet(NOT_CUT))?;
    read_back(cut, removed)
}

/// A cut packet, and every description and property the cut took, as a report names them.
type Cut = (Vec<u8>, Vec<MisusedProperty>);

/// The cut that takes only the incomplete descriptions, where the container is one bag holding
/// complete ones beside them; `None` where the whole container is the cut.
fn narrower(bytes: &[u8], properties: &[xmp::Property]) -> Result<Option<Cut>, Because> {
    let Some(incomplete) = pdf_archive::incomplete_schema_descriptions(bytes) else {
        return Ok(None);
    };
    let Some(container) = properties.iter().find(|property| {
        property.name.namespace == CONTAINER.0 && property.name.local == CONTAINER.1
    }) else {
        return Ok(None);
    };
    let schemas = container.value.array().unwrap_or_default();
    if incomplete.is_empty() || incomplete.len() >= schemas.len() {
        return Ok(None);
    }
    let namespace_of = |schema: &Detail| {
        schema
            .field(NAMESPACE_URI.0, NAMESPACE_URI.1)
            .and_then(|uri| uri.value.text().map(str::to_owned))
    };
    let mut cut_namespaces = BTreeSet::new();
    let mut kept_namespaces = BTreeSet::new();
    let mut removed = Vec::new();
    for (position, schema) in schemas.iter().enumerate() {
        let namespace = namespace_of(schema);
        if !incomplete.contains(&position) {
            kept_namespaces.extend(namespace);
            continue;
        }
        removed.push(MisusedProperty {
            name: container.name.clone(),
            spelled: format!("{}:{}", container.prefix, container.name.local),
            stated: format!(
                "the schema description of {}",
                namespace
                    .as_deref()
                    .unwrap_or("a namespace it does not state")
            ),
            because: DESCRIPTION_BECAUSE.to_owned(),
        });
        cut_namespaces.extend(namespace);
    }
    // A namespace another description in the container still describes keeps its properties:
    // section 6.6.2.3.1 asks for a description, and one is still there.
    let gone: BTreeSet<&String> = cut_namespaces.difference(&kept_namespaces).collect();
    let without = xmp::remove_items(bytes, &container.name, &incomplete)
        .map_err(|_| Because::NotBuiltYet(NOT_CUT))?;
    let orphaned = left_undescribed(&without);
    let mut names = Vec::new();
    for property in properties {
        if !gone.contains(&property.name.namespace)
            || !orphaned.contains(&(property.name.namespace.clone(), property.name.local.clone()))
        {
            continue;
        }
        removed.push(MisusedProperty {
            name: property.name.clone(),
            spelled: format!("{}:{}", property.prefix, property.name.local),
            stated: stated(&property.value),
            because: DESCRIBED_BECAUSE.to_owned(),
        });
        names.push(property.name.clone());
    }
    let cut = xmp::remove(&without, &names).map_err(|_| Because::NotBuiltYet(NOT_CUT))?;
    read_back(cut, removed).map(Some)
}

/// Every property `packet` states that no schema it holds defines, by namespace and local name.
///
/// The judge's own population, asked of the packet once the descriptions a cut takes are gone:
/// section 6.6.2.3.1 admits a property of a predefined schema, or of an extension schema a
/// description lists (ADR 5854), so what this leaves out — `pdf:Producer`, say, under a container
/// that described Adobe's PDF schema too — stays admitted after the cut and stays in the packet.
fn left_undescribed(packet: &[u8]) -> BTreeSet<(String, String)> {
    pdf_archive::undescribed_schemas(packet, None)
        .into_iter()
        .flat_map(|schema| {
            let namespace = schema.namespace;
            schema
                .properties
                .into_iter()
                .map(move |property| (namespace.clone(), property.local))
        })
        .collect()
}

/// The cut packet, where the packet read back leaves out no field — read back rather than
/// trusted, `prepare_properties`'s rule: the writer says what it cut and the packet says what it
/// holds, and only the second is what a validator sees. A misspelling, or a category in other
/// letter case, that a kept description still carries is not this cut's to judge.
fn read_back(cut: Vec<u8>, removed: Vec<MisusedProperty>) -> Result<Cut, Because> {
    if pdf_archive::extension_container_fields(&cut)
        .iter()
        .any(|fault| !fault.corrects_in_place())
    {
        return Err(Because::NotBuiltYet(STILL_THERE));
    }
    Ok((cut, removed))
}

/// What a removed property stated, cut down to something a report can print.
fn stated(value: &Detail) -> String {
    match value.text() {
        Some(text) => text.chars().take(80).collect(),
        None => "a structured value".to_owned(),
    }
}
