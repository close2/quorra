//! The custom value type a structure-valued property in an undescribed extension schema is given,
//! named by this converter after the property (`doc/questions/A2332` item 2, ADR 7030).
//!
//! ISO 19005-2 section 6.6.2.3.3 has an extension schema container describe a custom value type by
//! its name, namespace, prefix, description and fields (Table 5), each field by its name, value type
//! and description (Table 6). A packet that states a structure states each field's name and
//! namespace, and each field's own serialisation shows its value type, exactly as ADR 1245 reads a
//! simple property's. What no packet states is the type's **name**, and the descriptions. The
//! owner's answer has the converter name the type after the property — `SwatchGroupsItem` for the
//! items of `xmpTPg:SwatchGroups` — and say in the report and `xmpMM:History` that the name is the
//! converter's. The name labels the producer's shape and says nothing about its meaning.
//!
//! The construction, for every instance of the property in the packet:
//!
//! - a value that is a structure is of the type `<Property>Structure`; an array whose items are all
//!   structures is `Seq`, `Bag` or `Alt` of `<Property>Item`;
//! - the type's fields are the union of every instance's fields, in the order first stated, each
//!   typed by its own serialisation as ADR 1245 types a property (`Text`, `Seq Text`, `Bag Text`,
//!   `Lang Alt`);
//! - a field whose own value is a structure, or an array of them, is described the same way one
//!   level down, named after the field;
//! - a value stated with qualifiers (ISO 16684-1 section 7.8's `rdf:value` beside them) is the value
//!   `rdf:value` holds, read through `pdf_archive::unqualified` as the rows read it (ADR 8806): a
//!   qualified text is `Text`, and its qualifiers are no fields of a type;
//! - a structure whose fields are all fields of a value type the XMP Specification's 2005 edition
//!   defines, in that type's namespace, is of that type and is not described again
//!   (`pdf_archive::predefined_structure_type`): `xmpG:swatchName` and `xmpG:mode` make a
//!   `Colorant`, never a `ColorantsItem`;
//! - and these stay undeterminable, so that the property stays refused or is cut where the operator
//!   answered `undeterminable = "discard"`: fields in more than one namespace, since a type has one;
//!   instances or items that are not all of one form; a field stated with two forms; a type name
//!   that two different shapes would share; and nesting past [`MOST_LEVELS`].

use pdf_model::xmp::{Detail, Property};

/// How many levels of structure one property's description follows before it gives up: past
/// anything a producer's metadata nests, and the bound the validator's own walk keeps.
const MOST_LEVELS: usize = 8;

/// One custom value type this converter named and described.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedType {
    /// `pdfaType:type`, the converter's name for it.
    pub name: String,
    /// `pdfaType:namespaceURI`, the namespace every field of it is stated in.
    pub namespace: String,
    /// `pdfaType:prefix`, the prefix the packet spelled those fields with.
    pub prefix: String,
    /// Each field's local name and the value type its serialisation shows.
    pub fields: Vec<(String, String)>,
}

/// A property's value type, and every custom type that names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Typed {
    /// The property's `pdfaProperty:valueType`.
    pub(super) value_type: String,
    /// The custom types it selects, the outermost first.
    pub(super) types: Vec<NamedType>,
}

/// Why a structure stays undeterminable, as the refusal says it.
pub(super) const FIELDS_IN_MANY_NAMESPACES: &str = "this packet states a property in an extension \
     schema it describes nowhere, and the property's value is a structure whose fields are stated \
     in more than one namespace. ISO 19005-2 section 6.6.2.3.3's Table 5 gives a custom value type \
     one namespace, so no type can describe it (doc/adr/7030); answer the site with \
     `undeterminable = \"discard\"`, which takes the property out of the packet and describes the \
     rest, or correct the source";

/// Why a structure whose instances differ in form stays undeterminable.
pub(super) const FORMS_DIFFER: &str = "this packet states a property in an extension schema it \
     describes nowhere, and its value, or a field of it, is a structure in one place and of another \
     form in another, or an array whose items are not all of one form, so no one value type \
     describes what the packet states (doc/adr/7030); answer the site with `undeterminable = \
     \"discard\"`, which takes the property out of the packet and describes the rest, or correct the \
     source";

/// Why a structure whose converter-named type would collide stays undeterminable.
pub(super) const NAME_TAKEN: &str = "this packet states a property in an extension schema it \
     describes nowhere, and its value is a structure whose type, named after the property or the \
     field as doc/adr/7030 names one, would share its name with another type of another shape in \
     the same schema; answer the site with `undeterminable = \"discard\"`, which takes the property \
     out of the packet and describes the rest, or correct the source";

/// Why a structure nested deeper than [`MOST_LEVELS`], or naming no field prefix, stays
/// undeterminable.
pub(super) const TOO_DEEP: &str = "this packet states a property in an extension schema it \
     describes nowhere, and its value is a structure nested deeper than this converter describes, \
     or one whose fields the packet spells with no prefix (doc/adr/7030); answer the site with \
     `undeterminable = \"discard\"`, which takes the property out of the packet and describes the \
     rest, or correct the source";

/// The value type of the property `namespace`/`local` over every instance `properties` states, and
/// the custom types it names; or why none can be described.
pub(super) fn of(
    properties: &[Property],
    namespace: &str,
    local: &str,
) -> Result<Typed, &'static str> {
    let values: Vec<&Detail> = properties
        .iter()
        .filter(|property| property.name.namespace == namespace && property.name.local == local)
        .map(|property| &property.value)
        .collect();
    let mut types = Vec::new();
    let value_type = form(&values, local, 0, &mut types)?;
    Ok(Typed { value_type, types })
}

/// The value type every one of `values` shares, `base` naming a custom type it needs, which is
/// added to `types`.
fn form(
    values: &[&Detail],
    base: &str,
    level: usize,
    types: &mut Vec<NamedType>,
) -> Result<String, &'static str> {
    if level >= MOST_LEVELS {
        return Err(TOO_DEEP);
    }
    // ISO 16684-1 section 6.4: a qualifier leaves the form of the value it qualifies as it was, so
    // a value is typed by what its `rdf:value` holds, as the rows judge it (ADR 8806).
    let values: Vec<&Detail> = values
        .iter()
        .map(|value| pdf_archive::unqualified(value))
        .collect();
    let values = values.as_slice();
    let Some(first) = values.first() else {
        return Err(FORMS_DIFFER);
    };
    let alike = |shape: fn(&Detail) -> bool| values.iter().all(|value| shape(value));
    if alike(|value| matches!(value, Detail::Text(_))) {
        return Ok("Text".to_owned());
    }
    if alike(|value| matches!(value, Detail::Structure(_))) {
        let instances: Vec<&[Property]> =
            values.iter().filter_map(|value| value.fields()).collect();
        return structure(
            &instances,
            format!("{}Structure", capitalised(base)),
            level,
            types,
        );
    }
    let container = match first {
        Detail::Seq(_) => "Seq",
        Detail::Bag(_) => "Bag",
        Detail::Alt(_) => "Alt",
        Detail::Text(_) | Detail::Structure(_) => return Err(FORMS_DIFFER),
    };
    let mut items: Vec<&Detail> = Vec::new();
    for value in values {
        match (container, value) {
            ("Seq", Detail::Seq(list)) | ("Bag", Detail::Bag(list)) => {
                items.extend(list.iter().map(pdf_archive::unqualified));
            }
            ("Alt", Detail::Alt(list)) => {
                items.extend(list.iter().map(|(_, item)| pdf_archive::unqualified(item)));
            }
            _ => return Err(FORMS_DIFFER),
        }
    }
    let text = items.iter().all(|item| matches!(item, Detail::Text(_)));
    if text {
        // ADR 1245's reading: an alternative of text is the edition's `Lang Alt`.
        return Ok(if container == "Alt" {
            "Lang Alt".to_owned()
        } else {
            format!("{container} Text")
        });
    }
    if !items
        .iter()
        .all(|item| matches!(item, Detail::Structure(_)))
    {
        return Err(FORMS_DIFFER);
    }
    let instances: Vec<&[Property]> = items.iter().filter_map(|item| item.fields()).collect();
    let name = structure(
        &instances,
        format!("{}Item", capitalised(base)),
        level,
        types,
    )?;
    Ok(format!("{container} {name}"))
}

/// The type every one of `instances` is: the edition's own where its fields are a predefined
/// type's, or else `name`, described into `types`.
fn structure(
    instances: &[&[Property]],
    name: String,
    level: usize,
    types: &mut Vec<NamedType>,
) -> Result<String, &'static str> {
    let mut order: Vec<&Property> = Vec::new();
    for field in instances.iter().flat_map(|fields| fields.iter()) {
        if !order.iter().any(|seen| seen.name == field.name) {
            order.push(field);
        }
    }
    let Some(first) = order.first() else {
        // A structure stating no field fixes no form, and a type with no field is one Table 5
        // admits; but nothing in the packet then says what the type is a structure of.
        return Err(FORMS_DIFFER);
    };
    let namespace = first.name.namespace.clone();
    if order.iter().any(|field| field.name.namespace != namespace) {
        return Err(FIELDS_IN_MANY_NAMESPACES);
    }
    if let Some((predefined, defined)) = pdf_archive::predefined_structure_type(&namespace)
        && order
            .iter()
            .all(|field| defined.contains(&field.name.local.as_str()))
    {
        return Ok(predefined.to_owned());
    }
    if first.prefix.is_empty() {
        return Err(TOO_DEEP);
    }
    let prefix = first.prefix.clone();
    // Reserved before the fields are read, so that a field naming its own type is a collision
    // rather than a second description.
    if types.iter().any(|named| named.name == name) {
        return Err(NAME_TAKEN);
    }
    let at = types.len();
    types.push(NamedType {
        name,
        namespace,
        prefix,
        fields: Vec::new(),
    });
    let mut fields = Vec::with_capacity(order.len());
    for field in &order {
        let values: Vec<&Detail> = instances
            .iter()
            .flat_map(|fields| fields.iter())
            .filter(|stated| stated.name == field.name)
            .map(|stated| &stated.value)
            .collect();
        let value_type = form(&values, &field.name.local, level.saturating_add(1), types)?;
        fields.push((field.name.local.clone(), value_type));
    }
    let name = types.get_mut(at).map_or_else(String::new, |named| {
        named.fields = fields;
        named.name.clone()
    });
    Ok(name)
}

/// `local` with its first character upper-cased, as a type's name begins (`SwatchGroups` stays,
/// `slug` becomes `Slug`).
fn capitalised(local: &str) -> String {
    let mut characters = local.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_model::xmp::Xmp;

    /// A packet stating `xmpTPg:SwatchGroups` as its producers write it: a sequence of structures
    /// in `xmpG`, each holding a sequence of colorant structures.
    const SWATCHES: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
        <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
        <rdf:Description rdf:about=\"\" xmlns:xmpTPg=\"http://ns.adobe.com/xap/1.0/t/pg/\" \
        xmlns:xmpG=\"http://ns.adobe.com/xap/1.0/g/\">\
        <xmpTPg:SwatchGroups><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
        <xmpG:groupName>Default</xmpG:groupName><xmpG:groupType>0</xmpG:groupType>\
        <xmpG:Colorants><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
        <xmpG:swatchName>White</xmpG:swatchName><xmpG:mode>RGB</xmpG:mode>\
        </rdf:li></rdf:Seq></xmpG:Colorants>\
        </rdf:li></rdf:Seq></xmpTPg:SwatchGroups>\
        </rdf:Description></rdf:RDF></x:xmpmeta>";

    #[test]
    fn swatch_groups_are_named_after_the_property_and_their_colorants_are_the_editions_type() {
        let properties = Xmp::parse_detail(SWATCHES.as_bytes()).expect("the packet parses");
        let typed = of(
            &properties,
            "http://ns.adobe.com/xap/1.0/t/pg/",
            "SwatchGroups",
        )
        .expect("every field is in one namespace");
        assert_eq!(typed.value_type, "Seq SwatchGroupsItem");
        let names: Vec<&str> = typed
            .types
            .iter()
            .map(|named| named.name.as_str())
            .collect();
        assert_eq!(names, ["SwatchGroupsItem"]);
        let outer = typed.types.first().expect("the outer type");
        assert_eq!(outer.prefix, "xmpG");
        assert_eq!(
            outer.fields,
            [
                ("groupName".to_owned(), "Text".to_owned()),
                ("groupType".to_owned(), "Text".to_owned()),
                ("Colorants".to_owned(), "Seq Colorant".to_owned()),
            ]
        );
    }

    /// `xmpMM:Ingredients` as later producers write it: a `ResourceRef`'s `documentID` beside
    /// `filePath`, which the 2005 edition's `ResourceRef` does not define, is the converter's type;
    /// `documentID` alone is the edition's.
    #[test]
    fn a_structure_is_the_editions_type_only_where_every_field_is_that_types() {
        let packet = |fields: &str| {
            format!(
                "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                 <rdf:Description rdf:about=\"\" xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" \
                 xmlns:stRef=\"http://ns.adobe.com/xap/1.0/sType/ResourceRef#\">\
                 <xmpMM:Ingredients><rdf:Bag><rdf:li rdf:parseType=\"Resource\">{fields}\
                 </rdf:li></rdf:Bag></xmpMM:Ingredients>\
                 </rdf:Description></rdf:RDF></x:xmpmeta>"
            )
        };
        let mixed =
            packet("<stRef:filePath>a.png</stRef:filePath><stRef:documentID>0</stRef:documentID>");
        let properties = Xmp::parse_detail(mixed.as_bytes()).expect("the packet parses");
        let typed = of(
            &properties,
            "http://ns.adobe.com/xap/1.0/mm/",
            "Ingredients",
        )
        .expect("one namespace, one form");
        assert_eq!(typed.value_type, "Bag IngredientsItem");
        let whole = packet("<stRef:documentID>0</stRef:documentID>");
        let properties = Xmp::parse_detail(whole.as_bytes()).expect("the packet parses");
        let typed = of(
            &properties,
            "http://ns.adobe.com/xap/1.0/mm/",
            "Ingredients",
        )
        .expect("every field is a ResourceRef's");
        assert_eq!(typed.value_type, "Bag ResourceRef");
        assert_eq!(typed.types, Vec::<NamedType>::new());
    }

    /// `desc:version` as Adobe `LiveCycle` Designer writes it: a text qualified by `desc:ref`, which
    /// ISO 16684-1 section 7.8 serialises as `rdf:value` beside the qualifier. It is `Text`, not a
    /// structure of fields in two namespaces; an array of such texts is an array of text (ADR 8806).
    #[test]
    fn a_qualified_text_is_text() {
        let packet = |value: &str| {
            format!(
                "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                 <rdf:Description rdf:about=\"\" \
                 xmlns:desc=\"http://ns.adobe.com/xfa/promoted-desc/\">\
                 <desc:version{value}</desc:version>\
                 </rdf:Description></rdf:RDF></x:xmpmeta>"
            )
        };
        let qualified = "<rdf:value>9.0</rdf:value><desc:ref>/template/subform[1]</desc:ref>";
        let namespace = "http://ns.adobe.com/xfa/promoted-desc/";
        let single = packet(&format!(" rdf:parseType=\"Resource\">{qualified}"));
        let properties = Xmp::parse_detail(single.as_bytes()).expect("the packet parses");
        let typed = of(&properties, namespace, "version").expect("a qualified text");
        assert_eq!(typed.value_type, "Text");
        assert_eq!(typed.types, Vec::<NamedType>::new());
        let listed = packet(&format!(
            "><rdf:Seq><rdf:li rdf:parseType=\"Resource\">{qualified}</rdf:li>\
             <rdf:li>9.1</rdf:li></rdf:Seq>"
        ));
        let properties = Xmp::parse_detail(listed.as_bytes()).expect("the packet parses");
        let typed = of(&properties, namespace, "version").expect("an array of texts");
        assert_eq!(typed.value_type, "Seq Text");
        let alternatives = packet(&format!(
            "><rdf:Alt><rdf:li rdf:parseType=\"Resource\">{qualified}</rdf:li>\
             <rdf:li xml:lang=\"x-default\">9.1</rdf:li></rdf:Alt>"
        ));
        let properties = Xmp::parse_detail(alternatives.as_bytes()).expect("the packet parses");
        let typed = of(&properties, namespace, "version").expect("alternatives of text");
        assert_eq!(typed.value_type, "Lang Alt");
    }

    #[test]
    fn fields_in_two_namespaces_stay_undeterminable() {
        let packet = SWATCHES.replace(
            "<xmpG:groupType>0</xmpG:groupType>",
            "<xmpTPg:groupType>0</xmpTPg:groupType>",
        );
        let properties = Xmp::parse_detail(packet.as_bytes()).expect("the packet parses");
        assert_eq!(
            of(
                &properties,
                "http://ns.adobe.com/xap/1.0/t/pg/",
                "SwatchGroups"
            ),
            Err(FIELDS_IN_MANY_NAMESPACES)
        );
    }
}
