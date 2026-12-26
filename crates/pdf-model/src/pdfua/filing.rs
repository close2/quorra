//! An annotation this program adds, filed into the document's structure tree in the same §7.5.6
//! update, so that a writer adding one to a PDF/UA document keeps the claim (ADR 4358).
//!
//! ISO 14289-1 section 7.18.1 says "Annotations shall be represented in the structure tree in correct
//! reading order", and ISO 14289-2 section 8.9.2.1 that annotations "shall be included in the
//! structure tree unless explicitly excluded"; section 7.18.3 asks every page with an annotation
//! for "the key Tabs … and its value shall be S". ISO 32000-2 gives the construction:
//!
//! - §14.7.5.3: a whole object that is content — an annotation — is named in its element's `/K`
//!   by an object reference dictionary (Table 358), and Table 359's `/StructParent` on the object
//!   is its key in the parent tree;
//! - §14.7.5.4: the parent tree's value for an object that is a content item in its own right is
//!   "an indirect reference to the object's parent element", and `/ParentTreeNextKey` "shall hold
//!   an integer value greater than any that is currently in use";
//! - Table 368: `Annot` for every annotation but a link (`Link`) and a widget (`Form`).
//!
//! **Where the element goes** is ISO 14289-2 section 8.9.3.2's "as close to the annotated content
//! as possible, as … a child or sibling of the applicable structure element enclosing the real
//! content". This function is not told what the annotation annotates, so it places the element
//! as the next sibling of the last element the page's own marked content belongs to — the end of
//! that page's content in the tree's order, climbed out of any grouping whose children Annex L
//! fixes, or as that element's last child where it is the root's own child (ADR 4888) — and, on
//! a page with no tagged content, as the last child of the structure tree root's only element,
//! or of the root where it has several.
//!
//! **The namespace the element is in** is one of §14.8.6.1's two, because Table 368's types are
//! defined there and nowhere else: the parent's where the parent states one of the two or none,
//! and the PDF 2.0 one otherwise, since a producer's own namespace need not map `Annot` to
//! anything (ADR 9696).
//!
//! **The language of what a person typed** — the annotation's `/Contents` — is stated on the new
//! element as `/Lang` where the writer was told it, and where what the element would otherwise
//! inherit says something else: ISO 32000-2 §14.9.2.2 makes an element's `/Lang` "the natural
//! language for all text in the structure element" and lets an enclosing element or the catalog
//! state it instead, and ISO 14289-1 section 7.2 asks the language of text to be determined (ADR
//! 4603, ADR 4941). The language comes from whoever took the text from the person and from nowhere
//! else; with none, nothing is written.

use std::collections::BTreeMap;

use pdf_syntax::tree::{self, TreeKey};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, place_of};

/// Why an annotation could not be filed; nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unfiled {
    /// The catalog states no `/StructTreeRoot`.
    #[error("the document has no structure tree")]
    NoStructureTree,
    /// An object this filing has to rewrite is not an indirect object, so an update cannot
    /// replace it on its own.
    #[error("the {0} is not an indirect object")]
    Direct(&'static str),
    /// The structure tree root states no `/ParentTree` to add the key to.
    #[error("the structure tree root states no /ParentTree")]
    NoParentTree,
    /// The annotation is not a dictionary.
    #[error("the annotation is not a dictionary")]
    NotAnAnnotation,
}

/// The catalog, and the structure tree root it states: the object that holds the root and the
/// dictionary there (ISO 32000-2 §14.7.2).
fn structure_tree_of(
    document: &Document,
    dict_of: &dyn Fn(ObjectId) -> Option<Dictionary>,
    place: &dyn Fn(ObjectId) -> ObjectId,
) -> Result<(Dictionary, ObjectId, Dictionary), Unfiled> {
    let catalog = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .and_then(dict_of)
        .ok_or(Unfiled::NoStructureTree)?;
    let root_id = match catalog.get("StructTreeRoot") {
        Some(Object::Reference(id)) => place(*id),
        Some(_) => return Err(Unfiled::Direct("structure tree root")),
        None => return Err(Unfiled::NoStructureTree),
    };
    let root = dict_of(root_id).ok_or(Unfiled::NoStructureTree)?;
    Ok((catalog, root_id, root))
}

/// Files `annotation`, on `page`, into the structure tree, writing every object it changes into
/// `replacements`; `next` is the update's next free object number.
///
/// `language` is the person's for the annotation's `/Contents`, where whoever took the text from
/// them said it; the new element states it as `/Lang` unless the nearest language its ancestors or
/// the catalog state is the same tag already (§14.9.2.2, the comparison case-insensitive as BCP 47
/// tags are). The caller holds it to a tag's shape ([`super::is_language_tag`]).
///
/// Reads every object as the update will leave it (`replacements` first), and changes nothing
/// until it knows it can change everything. An annotation that already states a `/StructParent`
/// is already filed, and is left as it is.
///
/// # Errors
///
/// [`Unfiled`], with `replacements` and `next` untouched.
#[expect(
    clippy::too_many_lines,
    reason = "one filing: everything it changes is read first, so that a refusal changes nothing"
)]
pub fn file_annotation(
    document: &Document,
    replacements: &mut BTreeMap<ObjectId, Object>,
    next: &mut u32,
    page: ObjectId,
    annotation: ObjectId,
    language: Option<&str>,
) -> Result<(), Unfiled> {
    // not a repair: §7.5.6's most recent copy — the update's where it has one, else the file's —
    // which is what the written file will state.
    let current = |id: ObjectId| {
        replacements
            .get(&id)
            .cloned()
            .unwrap_or_else(|| document.get(id))
    };
    let resolve = |object: &Object| match object {
        Object::Reference(id) => place_of(*id, current).1,
        other => other.clone(),
    };
    // Each object is changed where its value stands (§7.3.10, ADR 10362), and named as the file
    // names it.
    let place = |id: ObjectId| place_of(id, current).0;
    let dict_of = |id: ObjectId| match place_of(id, current).1 {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    };

    let mut annot = dict_of(annotation).ok_or(Unfiled::NotAnAnnotation)?;
    if annot.get("StructParent").is_some() {
        return Ok(());
    }
    let (catalog, root_id, mut root) = structure_tree_of(document, &dict_of, &place)?;
    let (parent_tree_id, mut parent_tree) = match root.get("ParentTree") {
        Some(Object::Reference(id)) => {
            (Some(place(*id)), dict_of(*id).ok_or(Unfiled::NoParentTree)?)
        }
        Some(Object::Dictionary(dict)) => (None, dict.clone()),
        _ => return Err(Unfiled::NoParentTree),
    };
    let mut page_dict = dict_of(page).ok_or(Unfiled::Direct("page"))?;

    let key = next_key(&root, &parent_tree, &resolve);

    let (parent_id, after) = placement(
        document,
        (&dict_of, &place),
        &resolve,
        (&root, root_id),
        &parent_tree,
        &page_dict,
    );
    let parent_id = place(parent_id);
    let mut parent = if parent_id == root_id {
        root.clone()
    } else {
        dict_of(parent_id).ok_or(Unfiled::Direct("parent structure element"))?
    };

    let language = language.filter(|language| {
        inherited_language(&catalog, &resolve, &dict_of, &parent, parent_id, root_id)
            .is_none_or(|inherited| !inherited.eq_ignore_ascii_case(language.as_bytes()))
    });

    let (annotation_at, page_at) = (place(annotation), place(page));

    // Every read is done: from here on the filing cannot fail.
    let element_id = take(next);
    let leaf_id = parent_tree.get("Kids").map(|_| take(next));
    let namespace = if parent_id == root_id {
        Namespacing::default()
    } else {
        namespace_beside(&parent, &root, &resolve, next)
    };
    let mut element = new_element(&annot, namespace.stated, parent_id, page, annotation);
    if let Some(language) = language {
        element.insert(
            name("Lang"),
            Object::String(language.as_bytes().to_vec().into()),
        );
    }
    adopt(&mut parent, &resolve, after, element_id);
    let leaf = add_entry(&mut parent_tree, &resolve, leaf_id, key, element_id);

    if let Some((leaf_id, leaf)) = leaf {
        replacements.insert(leaf_id, Object::Dictionary(leaf));
    }
    if parent_id == root_id {
        root = parent;
    } else {
        replacements.insert(parent_id, Object::Dictionary(parent));
    }
    if let Some((id, dictionary, namespaces)) = namespace.added {
        replacements.insert(id, Object::Dictionary(dictionary));
        root.insert(name("Namespaces"), Object::Array(namespaces.into()));
    }
    if let Some(id) = parent_tree_id {
        replacements.insert(id, Object::Dictionary(parent_tree));
    } else {
        root.insert(name("ParentTree"), Object::Dictionary(parent_tree));
    }
    root.insert(
        name("ParentTreeNextKey"),
        Object::Integer(key.saturating_add(1)),
    );
    replacements.insert(root_id, Object::Dictionary(root));
    replacements.insert(element_id, Object::Dictionary(element));
    annot.insert(name("StructParent"), Object::Integer(key));
    replacements.insert(annotation_at, Object::Dictionary(annot));
    // ISO 14289-1 section 7.18.3 asks for `/Tabs /S`, and ISO 14289-2 section 8.9.3.3 admits it; a
    // page that states another order keeps the producer's.
    if page_dict.get("Tabs").is_none() {
        page_dict.insert(name("Tabs"), Object::Name(name("S")));
        replacements.insert(page_at, Object::Dictionary(page_dict));
    }
    Ok(())
}

/// What the filing asks of an object it has the number of: the dictionary it leads to, and the object
/// that dictionary stands in ([`place_of`]).
type Objects<'a> = (
    &'a dyn Fn(ObjectId) -> Option<Dictionary>,
    &'a dyn Fn(ObjectId) -> ObjectId,
);

/// Where the element goes, as its parent and the sibling it follows: after the last element this
/// page's marked content belongs to, climbed out of any fixed grouping, and otherwise last under
/// the root's only element or the root itself (this module's comment).
///
/// A sibling of a top-level element would be a second child of the root, which ISO 32000-1:2008,
/// 14.8.4.2 forbids ("shall have only one child in its K (kids) array"), and ISO 14289-2 section
/// 8.9.3.2 admits "a child or sibling", so there the element is the anchor's last child (ADR
/// 4888). With no anchor, the root's only element takes it, whether `/K` names it alone or in an
/// array of one, or the root where it has several.
fn placement(
    document: &Document,
    (dict_of, place): Objects<'_>,
    resolve: &dyn Fn(&Object) -> Object,
    (root, root_id): (&Dictionary, ObjectId),
    parent_tree: &Dictionary,
    page_dict: &Dictionary,
) -> (ObjectId, Option<ObjectId>) {
    let anchor = page_dict
        .get("StructParents")
        .and_then(|value| resolve(value).as_integer())
        .and_then(|own| tree::lookup(parent_tree, &TreeKey::Number(own), resolve))
        .and_then(|elements| match elements {
            Object::Array(items) => items.iter().rev().find_map(Object::as_reference),
            _ => None,
        })
        .and_then(|element| {
            let parent = place(dict_of(element)?.get("P").and_then(Object::as_reference)?);
            Some(out_of_fixed_groupings(
                document,
                (dict_of, place),
                root_id,
                element,
                parent,
            ))
        });
    match anchor {
        Some((element, parent)) if parent == root_id => (element, None),
        Some((element, parent)) => (parent, Some(element)),
        None => match root.get("K") {
            Some(Object::Reference(only)) if dict_of(*only).is_some() => (*only, None),
            Some(Object::Array(kids)) => match &kids[..] {
                [Object::Reference(only)] if dict_of(*only).is_some() => (*only, None),
                _ => (root_id, None),
            },
            _ => (root_id, None),
        },
    }
}

/// How many ancestors [`out_of_fixed_groupings`] climbs, at most: `/P` is a reference a hostile
/// file can make into a cycle.
const MAX_CLIMB: usize = 64;

/// The anchor and its parent, climbed out of the groupings whose children Annex L's Table L.2
/// names one by one — a table and its rows and sections, a list and its items, a table of
/// contents and its items, ruby and warichu — none of which lists `Annot`, `Link` or `Form` among
/// a row's or an item's children, and out of `MathML`, whose own schema (§14.8.6.3) says what an
/// element of it holds and names none of the three. The element then becomes the next sibling of
/// the whole grouping, the closest place to the content that the annex admits; for a formula that
/// is a child of the `Formula` element around the `math`.
fn out_of_fixed_groupings(
    document: &Document,
    (dict_of, place): Objects<'_>,
    root_id: ObjectId,
    mut element: ObjectId,
    mut parent: ObjectId,
) -> (ObjectId, ObjectId) {
    use crate::structure::{Nonstandard, StandardType as T};
    let Some(tree) = crate::structure::Tree::of(document) else {
        return (element, parent);
    };
    for _ in 0..MAX_CLIMB {
        if parent == root_id {
            break;
        }
        let Some(dict) = dict_of(parent) else { break };
        let fixed = matches!(
            tree.mapped_role(document, &dict).standard,
            Ok(T::Table
                | T::TableRow
                | T::TableHead
                | T::TableBody
                | T::TableFoot
                | T::List
                | T::ListItem
                | T::TableOfContents
                | T::TableOfContentsItem
                | T::Ruby
                | T::Warichu)
                | Err(Nonstandard::MathMl)
        );
        let Some(grand) = dict
            .get("P")
            .and_then(Object::as_reference)
            .filter(|_| fixed)
        else {
            break;
        };
        element = parent;
        parent = place(grand);
    }
    (element, parent)
}

/// The language a new child of `parent` inherits: §14.9.2.2's nearest `/Lang` among `parent` and
/// its ancestors, and the catalog's where none states one. An empty string is a statement that
/// the language is unknown, and is answered as one, so that it never matches a tag.
fn inherited_language(
    catalog: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    dict_of: &dyn Fn(ObjectId) -> Option<Dictionary>,
    parent: &Dictionary,
    parent_id: ObjectId,
    root_id: ObjectId,
) -> Option<Vec<u8>> {
    let stated = |dict: &Dictionary| {
        dict.get("Lang")
            .map(resolve)
            .and_then(|value| value.as_string().map(<[u8]>::to_vec))
    };
    let mut current = (parent_id != root_id).then(|| parent.clone());
    for _ in 0..MAX_CLIMB {
        let Some(element) = current else { break };
        if let Some(language) = stated(&element) {
            return Some(language);
        }
        current = element
            .get("P")
            .and_then(Object::as_reference)
            .filter(|id| *id != root_id)
            .and_then(dict_of);
    }
    stated(catalog)
}

/// §14.7.5.4's next key: the one the structure tree root states, unless the tree already uses it,
/// in which case one past every key it holds.
fn next_key(
    root: &Dictionary,
    parent_tree: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
) -> i64 {
    let past_every_key = tree::number_pairs(parent_tree, resolve)
        .into_iter()
        .map(|(key, _)| key)
        .max()
        .map_or(0, |key| key.saturating_add(1));
    match root.get("ParentTreeNextKey").and_then(Object::as_integer) {
        Some(stated) if stated >= past_every_key => stated,
        _ => past_every_key,
    }
}

/// What the new element says of its namespace, and what the structure tree root gains for it.
#[derive(Default)]
struct Namespacing {
    /// The element's `/NS`; with none, it is in the default standard structure namespace.
    stated: Option<Object>,
    /// The namespace dictionary to write where the document has none for PDF 2.0, and the root's
    /// `/Namespaces` with it added.
    added: Option<(ObjectId, Dictionary, Vec<Object>)>,
}

/// The namespace a child of `parent` states so that Table 368's type is a standard one there.
///
/// ISO 32000-2 §14.8.6.2:
///
/// > In a tagged PDF, all structure elements shall be in at least one of the standard structure
/// > namespaces or in a namespace identified in 14.8.6.3
///
/// `Annot`, `Link` and `Form` are in both standard namespaces, so a parent in either — by its
/// `/NS`, or by stating none — is followed. A parent in any other namespace is not: its
/// `/RoleMapNS` maps the names its producer used, and `MathML` defines none of the three. The
/// element is then in PDF 2.0's, through the dictionary the root's `/Namespaces` already lists or
/// a new one added to that array, which Table 354 makes required once an element names one.
fn namespace_beside(
    parent: &Dictionary,
    root: &Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    next: &mut u32,
) -> Namespacing {
    use crate::structure::{DEFAULT_STANDARD_NAMESPACE, STANDARD_NAMESPACE_2_0};
    let named = |space: &Object| {
        resolve(space)
            .as_dict()
            .and_then(|space| space.get("NS"))
            .map(resolve)
            .and_then(|uri| uri.as_string().map(pdf_syntax::text_string))
    };
    let following = |space: &Object| Namespacing {
        stated: Some(space.clone()),
        added: None,
    };
    let Some(own) = parent
        .get("NS")
        .filter(|own| !matches!(resolve(own), Object::Null))
    else {
        return Namespacing::default();
    };
    if named(own)
        .is_some_and(|uri| uri == DEFAULT_STANDARD_NAMESPACE || uri == STANDARD_NAMESPACE_2_0)
    {
        return following(own);
    }
    let mut namespaces = match root.get("Namespaces").map(resolve) {
        Some(Object::Array(items)) => items.to_vec(),
        _ => Vec::new(),
    };
    // Table 355 makes `/NS` an indirect reference, so an entry written directly cannot be named.
    if let Some(listed) = namespaces.iter().find(|space| {
        space.as_reference().is_some() && named(space).as_deref() == Some(STANDARD_NAMESPACE_2_0)
    }) {
        return following(listed);
    }
    let id = take(next);
    let mut dictionary = Dictionary::new();
    dictionary.insert(name("Type"), Object::Name(name("Namespace")));
    dictionary.insert(
        name("NS"),
        Object::String(STANDARD_NAMESPACE_2_0.as_bytes().to_vec().into()),
    );
    namespaces.push(Object::Reference(id));
    Namespacing {
        stated: Some(Object::Reference(id)),
        added: Some((id, dictionary, namespaces)),
    }
}

/// The new element: Table 368's type, Table 358's object reference as its `/K`, and the namespace
/// [`namespace_beside`] answered.
fn new_element(
    annot: &Dictionary,
    namespace: Option<Object>,
    parent_id: ObjectId,
    page: ObjectId,
    annotation: ObjectId,
) -> Dictionary {
    let mut reference = Dictionary::new();
    reference.insert(name("Type"), Object::Name(name("OBJR")));
    reference.insert(name("Pg"), Object::Reference(page));
    reference.insert(name("Obj"), Object::Reference(annotation));
    let mut element = Dictionary::new();
    element.insert(name("Type"), Object::Name(name("StructElem")));
    element.insert(name("S"), Object::Name(name(structure_type(annot))));
    if let Some(namespace) = namespace {
        element.insert(name("NS"), namespace);
    }
    element.insert(name("P"), Object::Reference(parent_id));
    element.insert(name("Pg"), Object::Reference(page));
    element.insert(name("K"), Object::Dictionary(reference));
    element
}

/// `parent`'s `/K` with `element` in it: after `after` where `after` is among its kids, else last.
fn adopt(
    parent: &mut Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    after: Option<ObjectId>,
    element: ObjectId,
) {
    let mut kids = match parent.get("K").map(resolve) {
        Some(Object::Array(items)) => items.to_vec(),
        Some(Object::Null) | None => Vec::new(),
        Some(_) => parent.get("K").cloned().into_iter().collect(),
    };
    let at = after
        .and_then(|after| {
            kids.iter()
                .position(|kid| kid.as_reference() == Some(after))
        })
        .map_or(kids.len(), |index| index.saturating_add(1));
    kids.insert(at, Object::Reference(element));
    parent.insert(name("K"), Object::Array(kids.into()));
}

/// The parent tree with `key` naming `element`, and the new leaf to write where the tree's root has
/// `/Kids`: §7.9.7 lets a root with kids take one more after the others, which every key it holds
/// precedes.
fn add_entry(
    parent_tree: &mut Dictionary,
    resolve: &dyn Fn(&Object) -> Object,
    leaf_id: Option<ObjectId>,
    key: i64,
    element: ObjectId,
) -> Option<(ObjectId, Dictionary)> {
    let entry = [Object::Integer(key), Object::Reference(element)];
    let Some(leaf_id) = leaf_id else {
        let mut nums = match parent_tree.get("Nums").map(resolve) {
            Some(Object::Array(items)) => items.to_vec(),
            _ => Vec::new(),
        };
        nums.extend(entry);
        parent_tree.insert(name("Nums"), Object::Array(nums.into()));
        return None;
    };
    let mut leaf = Dictionary::new();
    leaf.insert(name("Nums"), Object::Array(entry.to_vec().into()));
    leaf.insert(
        name("Limits"),
        Object::Array(vec![Object::Integer(key), Object::Integer(key)].into()),
    );
    let mut kids = match parent_tree.get("Kids").map(resolve) {
        Some(Object::Array(items)) => items.to_vec(),
        _ => Vec::new(),
    };
    kids.push(Object::Reference(leaf_id));
    parent_tree.insert(name("Kids"), Object::Array(kids.into()));
    Some((leaf_id, leaf))
}

/// Table 368's type for an annotation: `Link` for a link, `Form` for a widget, `Annot` for the
/// rest — "Annot shall not be used for link annotations … or widget annotations".
fn structure_type(annot: &Dictionary) -> &'static str {
    match annot
        .get("Subtype")
        .and_then(Object::as_name)
        .map(Name::as_bytes)
    {
        Some(b"Link") => "Link",
        Some(b"Widget") => "Form",
        _ => "Annot",
    }
}

/// The next free object number, taken.
fn take(next: &mut u32) -> ObjectId {
    let number = *next;
    *next = next.saturating_add(1);
    ObjectId {
        number,
        generation: 0,
    }
}

/// A name from its bytes.
fn name(text: &str) -> Name {
    Name::new(text.as_bytes())
}

/// What a document says an annotation's own text is spoken in: ISO 32000-2 §14.9.2.3's hierarchy
/// read from the element §14.7.5.4's parent tree gives for its `/StructParent` — that element's
/// `/Lang`, its nearest ancestor's, and the catalog's — and the element itself, where the
/// annotation is all it holds.
pub(crate) struct Spoken {
    /// The language the annotation's text inherits; `None` where nothing states one.
    pub(crate) inherited: Option<Vec<u8>>,
    /// The element, by number, where its `/K` is the one object reference to this annotation and
    /// it states no `/Alt`, `/ActualText` or `/E` of its own — so that every text §14.9.2.1 makes
    /// its `/Lang` the language of is the annotation's.
    pub(crate) alone_in: Option<(ObjectId, Dictionary)>,
}

/// [`Spoken`] for `annotation`, whose dictionary is `annot`.
pub(crate) fn spoken(document: &Document, annotation: ObjectId, annot: &Dictionary) -> Spoken {
    let Ok(catalog) = document.catalog() else {
        // not a repair: an unreadable catalog states no language and no tree.
        return Spoken {
            inherited: None,
            alone_in: None,
        };
    };
    let resolve = |object: &Object| document.resolve(object);
    let dict_of = |id: ObjectId| document.value_of(id).as_dict().cloned();
    let root = document.get_key(&catalog, "StructTreeRoot");
    // not a repair: a root written directly has no number, and §7.5.4 makes object number 0
    //   one that "shall always be free", which no element is, so the climb stops at none for it.
    let root_id = catalog
        .get("StructTreeRoot")
        .and_then(Object::as_reference)
        .unwrap_or(ObjectId::new(0, 0));
    let element = annot
        .get("StructParent")
        .and_then(|key| resolve(key).as_integer())
        .and_then(|key| {
            let parent_tree = document.get_key(root.as_dict()?, "ParentTree");
            tree::lookup_unresolved(parent_tree.as_dict()?, &TreeKey::Number(key), &resolve)
        })
        .and_then(|found| {
            let id = found.as_reference()?;
            let element = dict_of(id)?;
            let kids = match document.get_key(&element, "K") {
                Object::Array(items) => items.to_vec(),
                other => vec![other],
            };
            let reaches = |kid: &Object| {
                resolve(kid).as_dict().is_some_and(|reference| {
                    reference.get("Obj").and_then(Object::as_reference) == Some(annotation)
                })
            };
            kids.iter().any(reaches).then_some((id, element, kids))
        });
    let Some((id, element, kids)) = element else {
        let stated = catalog
            .get("Lang")
            .map(resolve)
            .and_then(|value| value.as_string().map(<[u8]>::to_vec));
        return Spoken {
            inherited: stated,
            alone_in: None,
        };
    };
    // The element's own `/Lang` first, then its ancestors', then the catalog's: the hierarchy
    // `inherited_language` reads for a new child of `element`, which is where this text sits.
    let inherited = inherited_language(&catalog, &resolve, &dict_of, &element, id, root_id);
    let alone = kids.len() == 1
        && ["Alt", "ActualText", "E"]
            .iter()
            .all(|key| element.get(key).is_none());
    Spoken {
        inherited,
        alone_in: alone.then_some((id, element)),
    }
}

/// Whether text in `language` states a change from `inherited` (§14.9.2.2: "all language tags shall
/// be treated as case-insensitive"); an unstated inheritance is a change from nothing.
pub(crate) fn differs(language: &str, inherited: Option<&[u8]>) -> bool {
    inherited.is_none_or(|inherited| !inherited.eq_ignore_ascii_case(language.as_bytes()))
}
