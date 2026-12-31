//! Walks written independently of the crate, so that a gate's expected value is derived from
//! the document rather than read off what the tool printed.

#![expect(
    clippy::expect_used,
    dead_code,
    reason = "a support module is compiled into each test binary and each uses part of it"
)]

pub(crate) mod linearized;
#[path = "../../../../tools/conformance/test-support/scratch_dir.rs"]
pub(crate) mod scratch_dir;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

/// A specification, which every checkout has once the `doc/specs` submodule is checked out.
pub(crate) fn committed(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name)
}

/// A corpus document's path, or `None` when the submodule is not checked out.
pub(crate) fn corpus(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    path.exists().then_some(path)
}

/// Every page's dictionary, in page order: §7.7.3.2's tree walked from `/Root /Pages`, `/Kids`
/// first to last, leaves being the dictionaries whose `/Type` is `/Page`.
pub(crate) fn page_dictionaries(document: &Document) -> Vec<Dictionary> {
    let mut out = Vec::new();
    let Ok(catalog) = document.catalog() else {
        return out;
    };
    let root = document.get_key(&catalog, "Pages");
    let mut visited = BTreeSet::new();
    if let Some(root) = root.as_dict() {
        descend(document, root, &mut visited, &mut out, 0);
    }
    out
}

/// One node of the page tree.
fn descend(
    document: &Document,
    node: &Dictionary,
    visited: &mut BTreeSet<ObjectId>,
    out: &mut Vec<Dictionary>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }
    let kids = document.get_key(node, "Kids");
    let Some(kids) = kids.as_array() else {
        let kind = document.get_key(node, "Type");
        if kind.as_name().and_then(|name| name.as_str()) == Some("Page") {
            out.push(node.clone());
        }
        return;
    };
    for kid in kids {
        if let Object::Reference(id) = kid
            && !visited.insert(*id)
        {
            continue;
        }
        let kid = document.resolve(kid);
        if let Some(kid) = kid.as_dict() {
            descend(document, kid, visited, out, depth.saturating_add(1));
        }
    }
}

/// The distinct image `XObject`s a document's pages reach through their resources, forms
/// descended (§7.8.3's `/XObject` sub-dictionary, §8.10.2's form resources), by object id.
///
/// Counts what the standard's structure makes reachable, which is the population `images`
/// claims to list. A direct-object image (no reference) would be uncountable here and is not
/// in any committed document.
pub(crate) fn reachable_image_objects(document: &Document) -> BTreeSet<ObjectId> {
    let mut images = BTreeSet::new();
    let mut forms = BTreeSet::new();
    for page in page_dictionaries(document) {
        let resources = document.get_key(&page, "Resources");
        if let Some(resources) = resources.as_dict() {
            xobjects_of(document, resources, &mut images, &mut forms, 0);
        }
    }
    images
}

/// One resource dictionary's `/XObject`s.
fn xobjects_of(
    document: &Document,
    resources: &Dictionary,
    images: &mut BTreeSet<ObjectId>,
    forms: &mut BTreeSet<ObjectId>,
    depth: usize,
) {
    if depth > 16 {
        return;
    }
    let xobjects = document.get_key(resources, "XObject");
    let Some(xobjects) = xobjects.as_dict() else {
        return;
    };
    for (_, entry) in xobjects.iter() {
        let Object::Reference(id) = entry else {
            continue;
        };
        let resolved = document.resolve(entry);
        let Some(stream) = resolved.as_stream() else {
            continue;
        };
        let subtype = document.get_key(&stream.dict, "Subtype");
        match subtype.as_name().and_then(|name| name.as_str()) {
            Some("Image") => {
                images.insert(*id);
            }
            Some("Form") => {
                if !forms.insert(*id) {
                    continue;
                }
                let inner = document.get_key(&stream.dict, "Resources");
                if let Some(inner) = inner.as_dict() {
                    xobjects_of(document, inner, images, forms, depth.saturating_add(1));
                }
            }
            _ => {}
        }
    }
}

/// The file names §12.5.6.15's annotations carry, page by page in `/Annots` order: each
/// `/Subtype /FileAttachment` annotation's `/FS`, and Table 43's `/UF` else `/F` of it, as a
/// text string. Paired with the page number, counted from 1.
pub(crate) fn annotation_file_names(document: &Document) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (index, page) in page_dictionaries(document).iter().enumerate() {
        let annots = document.get_key(page, "Annots");
        let Some(annots) = annots.as_array() else {
            continue;
        };
        for annot in annots {
            let annot = document.resolve(annot);
            let Some(annot) = annot.as_dict() else {
                continue;
            };
            let subtype = document.get_key(annot, "Subtype");
            if subtype.as_name().and_then(|name| name.as_str()) != Some("FileAttachment") {
                continue;
            }
            let specification = document.get_key(annot, "FS");
            let Some(specification) = specification.as_dict() else {
                continue;
            };
            let name =
                ["UF", "F"]
                    .iter()
                    .find_map(|key| match document.get_key(specification, key) {
                        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
                        _ => None,
                    });
            if let Some(name) = name {
                out.push((index.saturating_add(1), name));
            }
        }
    }
    out
}

/// The oracle backend's raster of one page at 150 dpi — the pipeline
/// `crates/pdf-model/examples/render_at.rs` runs, stated here independently of the crate.
pub(crate) fn oracle(bytes: &[u8], index: usize) -> pdf_render::Raster {
    oracle_of(&Document::open(bytes.to_vec()).expect("a PDF"), index)
}

/// [`oracle`], of a document that is open.
pub(crate) fn oracle_of(document: &Document, index: usize) -> pdf_render::Raster {
    use pdf_render::Rasterizer as _;
    let pages = pdf_model::Pages::new(document);
    let page = pages.get(index).expect("that page");
    let view = pdf_model::view::ViewState::of(document);
    let interpretation = pdf_model::content::interpret_with_fonts(
        document,
        &page,
        &view,
        &pdf_model::content::FontCache::new(),
    );
    let list = interpretation.display_list;
    // ISO 32000-2 §8.3.2.3: 72 user-space units to the inch, so 150 dpi is 150/72.
    let target = pdf_render::TargetSpec::for_page(&list, 150.0 / 72.0, 1 << 28).expect("a target");
    // The count `quorra-transform render` states, so that the comparison is of the program's
    // pixels and not of two answers from whichever machine runs it (ADRs 1742, 1769).
    render_cpu::CpuRasterizer::new()
        .with_strips(render_cpu::MAX_STRIPS)
        .rasterize(&list, target)
        .expect("drawn")
}

/// Decodes a PNG to its RGBA8 samples.
pub(crate) fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("a PNG");
    let mut data = vec![0; reader.output_buffer_size().expect("a bounded size")];
    let info = reader.next_frame(&mut data).expect("a frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    data.truncate(info.buffer_size());
    (info.width, info.height, data)
}

/// What §14.7's carry looks like in a derived document, judged against the clauses.
///
/// Every check here is derivable from ISO 32000-2 rather than from what the writer does, which
/// is the whole point of this module (trap 8): the walk asks the *output* whether it is a
/// conforming tagged document, not whether it matches what `structure.rs` intended.
pub(crate) struct StructureCheck {
    /// Whether the output states a `/StructTreeRoot` at all.
    pub(crate) carried: bool,
    /// Structure elements reached from the root.
    pub(crate) elements: usize,
    /// Pages whose `/StructParents` resolves in the output's own parent tree.
    pub(crate) resolved_pages: usize,
    /// Objects whose `/StructParent` resolves in it.
    pub(crate) resolved_objects: usize,
    /// Everything the output states that a clause forbids, each with the clause.
    pub(crate) faults: Vec<String>,
}

/// Reads a derived document's §14.7 structure and checks the four properties a carry owes.
///
/// 1. Every page stating Table 359's `/StructParents` has an entry in §14.7.5.4's parent tree,
///    and it is "an array of indirect references to the sequences' parent structure elements".
/// 2. Every object stating Table 359's `/StructParent` has one too, and it "shall be an indirect
///    reference to the parent structure element".
/// 3. Every structure element's Table 355 `/Pg` "shall be an indirect reference" to "[a] page
///    object", and the page has to be one this document holds — the property that separates a
///    pruned tree from a half-carried one.
/// 4. §14.7.5.4's `/ParentTreeNextKey` "shall hold an integer value greater than any that is
///    currently in use as a key in the structural parent tree".
///
/// And the four that ask the same tree from the other direction, so that an output whose keys
/// all resolve but resolve to the wrong thing fails as well:
///
/// 5. Every form `XObject` stating Table 359's `/StructParents` has an array entry, as a page does.
/// 6. Each array member `i` that names an element names one whose `/K` holds marked-content
///    identifier `i` in that stream: §14.7.5.4's array is "indexed by their marked-content
///    identifiers", and an entry is the parent of the sequence it indexes, so the element's
///    content items (Table 358's `/MCID`, `/Pg` and `/Stm`) have to include it.
/// 7. Every Table 359 object reference's `/Obj` names an object that is there; Table 359 makes
///    it "[a]n indirect reference to the referenced object", and a reference to nothing is null.
/// 8. Every Table 384 `/Headers` string is a key of Table 354's `/IDTree`, which maps "element
///    identifiers to the structure elements they denote": a header named by an identifier the
///    tree does not map is a header no reader can find.
pub(crate) fn check_structure(read: &Document) -> StructureCheck {
    let mut out = StructureCheck {
        carried: false,
        elements: 0,
        resolved_pages: 0,
        resolved_objects: 0,
        faults: Vec::new(),
    };
    let Ok(catalog) = read.catalog() else {
        return out;
    };
    let root = read.get_key(&catalog, "StructTreeRoot");
    let Some(root) = root.as_dict() else {
        return out;
    };
    out.carried = true;
    if read
        .get_key(root, "Type")
        .as_name()
        .is_none_or(|name| name.as_bytes() != b"StructTreeRoot")
    {
        out.faults
            .push("Table 354 makes /Type required and \"shall be StructTreeRoot\"".to_owned());
    }
    let tree = read.get_key(root, "ParentTree");
    let tree = tree.as_dict().cloned();
    let entry = |key: i64| {
        tree.as_ref().and_then(|tree| {
            pdf_syntax::tree::lookup_unresolved(tree, &pdf_syntax::tree::TreeKey::Number(key), &{
                |value: &Object| read.resolve(value)
            })
        })
    };

    let held: BTreeSet<ObjectId> = page_ids(read);
    let mut largest: Option<i64> = None;
    let note = |key: i64, largest: &mut Option<i64>| {
        *largest = Some(largest.map_or(key, |seen: i64| seen.max(key)));
    };

    let ids = read.get_key(root, "IDTree");
    let ids = ids.as_dict().cloned();
    let mut pages: Vec<(usize, ObjectId)> = pdf_model::Pages::new(read)
        .indices()
        .into_iter()
        .map(|(id, index)| (index, id))
        .collect();
    pages.sort_unstable();
    for (index, page_id) in pages {
        let page = read.get(page_id);
        let Some(page) = page.as_dict() else {
            continue;
        };
        let Some(key) = read.get_key(page, "StructParents").as_integer() else {
            continue;
        };
        note(key, &mut largest);
        match entry(key) {
            Some(Object::Array(members)) => {
                out.resolved_pages = out.resolved_pages.saturating_add(1);
                check_members(
                    read,
                    &members,
                    Owner::Page(page_id),
                    &format!("page {}", index.saturating_add(1)),
                    &mut out,
                );
            }
            Some(other) => out.faults.push(format!(
                "§14.7.5.4: page {}'s /StructParents {key} names {other:?} and the clause makes a \
                 content stream's value \"an array of indirect references\"",
                index.saturating_add(1)
            )),
            None => out.faults.push(format!(
                "§14.7.5.4: page {}'s /StructParents {key} has no entry in the parent tree",
                index.saturating_add(1)
            )),
        }
    }

    for number in read.xref().object_numbers() {
        check_one_object(
            read,
            number,
            &entry,
            ids.as_ref(),
            &held,
            &mut largest,
            &mut out,
        );
    }

    if let Some(next) = read.get_key(root, "ParentTreeNextKey").as_integer()
        && let Some(largest) = largest
        && next <= largest
    {
        out.faults.push(format!(
            "§14.7.5.4: /ParentTreeNextKey is {next} and \"shall hold an integer value greater \
             than any that is currently in use as a key\", which is {largest}"
        ));
    }
    out
}

/// [`check_structure`]'s properties 2, 3 and 5 to 8 for object `number`, noting each key it
/// states in `largest`.
fn check_one_object(
    read: &Document,
    number: u32,
    entry: &dyn Fn(i64) -> Option<Object>,
    ids: Option<&Dictionary>,
    held: &BTreeSet<ObjectId>,
    largest: &mut Option<i64>,
    out: &mut StructureCheck,
) {
    let note = |key: i64, largest: &mut Option<i64>| {
        *largest = Some(largest.map_or(key, |seen: i64| seen.max(key)));
    };
    let id = ObjectId::new(number, 0);
    let value = read.get(id);
    let dict = match &value {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return,
    };
    if let Some(key) = dict.get("StructParent").and_then(Object::as_integer) {
        note(key, largest);
        check_object_key(entry, number, key, out);
    }
    if matches!(value, Object::Stream(_))
        && let Some(key) = dict.get("StructParents").and_then(Object::as_integer)
    {
        note(key, largest);
        match entry(key) {
            Some(Object::Array(members)) => check_members(
                read,
                &members,
                Owner::Form(id),
                &format!("form XObject {number}"),
                out,
            ),
            Some(other) => out.faults.push(format!(
                "§14.7.5.4: form XObject {number}'s /StructParents {key} names {other:?} and \
                 the clause makes a content stream's value \"an array of indirect references\""
            )),
            None => out.faults.push(format!(
                "§14.7.5.4: form XObject {number}'s /StructParents {key} has no entry in the \
                 parent tree"
            )),
        }
    }
    if dict
        .get("Type")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"OBJR")
        && matches!(
            dict.get("Obj").map(|target| read.resolve(target)),
            None | Some(Object::Null)
        )
    {
        out.faults.push(format!(
            "Table 359: object reference {number}'s /Obj names no object this document holds"
        ));
    }
    // A structure element is a dictionary with Table 355's two required entries; asked of
    // the file rather than of a `/Type`, which the table makes optional.
    if dict.get("S").is_none() || dict.get("P").is_none() {
        return;
    }
    out.elements = out.elements.saturating_add(1);
    for header in headers(read, dict) {
        let known = ids.as_ref().is_some_and(|tree| {
            pdf_syntax::tree::lookup_unresolved(
                tree,
                &pdf_syntax::tree::TreeKey::Name(&header),
                &|value: &Object| read.resolve(value),
            )
            .is_some()
        });
        if !known {
            out.faults.push(format!(
                "Table 384: element {number}'s /Headers names {:?}, which /IDTree does not map",
                String::from_utf8_lossy(&header)
            ));
        }
    }
    let Some(page) = dict.get("Pg").and_then(Object::as_reference) else {
        return;
    };
    if !held.contains(&page) {
        out.faults.push(format!(
            "Table 355: structure element {number}'s /Pg names object {} and this document \
             holds no such page",
            page.number
        ));
    }
}

/// The content stream a parent-tree array is for: a page's contents or a form `XObject`'s.
#[derive(Clone, Copy)]
enum Owner {
    Page(ObjectId),
    Form(ObjectId),
}

/// Property 6 of [`check_structure`] for one parent-tree array: each member naming an element
/// names one holding the marked-content identifier the member is indexed by, in `owner`.
fn check_members(
    read: &Document,
    members: &[Object],
    owner: Owner,
    what: &str,
    out: &mut StructureCheck,
) {
    for (mcid, member) in members.iter().enumerate() {
        let Some(element) = member.as_reference() else {
            continue;
        };
        let Ok(mcid) = i64::try_from(mcid) else {
            continue;
        };
        let object = read.get(element);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        if !holds(read, dict, mcid, owner) {
            out.faults.push(format!(
                "§14.7.5.4: {what}'s parent-tree array names element {} for marked content {mcid}, \
                 and that element's /K holds no such content item",
                element.number
            ));
        }
    }
}

/// Whether `element`'s `/K` holds marked-content identifier `mcid` in `owner`'s stream.
///
/// Table 355: an integer in `/K` is a marked-content identifier on the element's `/Pg`; Table 358's
/// marked-content reference states its `/MCID`, its own `/Pg` where it differs, and `/Stm` where
/// the sequence is in a form `XObject` rather than the page's contents. A page item with no `/Pg`
/// anywhere is matched by its identifier alone, since the stream it is in is then not stated.
fn holds(read: &Document, element: &Dictionary, mcid: i64, owner: Owner) -> bool {
    let element_page = element.get("Pg").and_then(Object::as_reference);
    let kids = match element.get("K").map(|kids| read.resolve(kids)) {
        Some(Object::Array(kids)) => kids.to_vec(),
        Some(kid) => vec![kid],
        None => Vec::new(),
    };
    kids.iter().any(|kid| match (read.resolve(kid), owner) {
        (Object::Integer(stated), Owner::Page(page)) => {
            stated == mcid && element_page.is_none_or(|stated_page| stated_page == page)
        }
        (Object::Dictionary(reference), _) => {
            if reference.get("MCID").and_then(Object::as_integer) != Some(mcid) {
                return false;
            }
            let stream = reference.get("Stm").and_then(Object::as_reference);
            let page = reference
                .get("Pg")
                .and_then(Object::as_reference)
                .or(element_page);
            match owner {
                Owner::Form(form) => stream == Some(form),
                Owner::Page(on) => stream.is_none() && page.is_none_or(|page| page == on),
            }
        }
        _ => false,
    })
}

/// Table 384's `/Headers` strings in `element`'s attribute objects: Table 355's `/A` is one
/// attribute object or an array of them, each optionally followed by a revision number.
fn headers(read: &Document, element: &Dictionary) -> Vec<Vec<u8>> {
    let attributes = match element.get("A").map(|attributes| read.resolve(attributes)) {
        Some(Object::Array(items)) => items.to_vec(),
        Some(item) => vec![item],
        None => Vec::new(),
    };
    let mut out = Vec::new();
    for attribute in &attributes {
        let attribute = read.resolve(attribute);
        let Some(attribute) = attribute.as_dict() else {
            continue;
        };
        if let Some(Object::Array(named)) =
            attribute.get("Headers").map(|value| read.resolve(value))
        {
            out.extend(
                named
                    .iter()
                    .filter_map(|name| read.resolve(name).as_string().map(<[u8]>::to_vec)),
            );
        }
    }
    out
}

/// Every page object's number, for the `/Pg` check above.
fn page_ids(document: &Document) -> BTreeSet<ObjectId> {
    pdf_model::Pages::new(document)
        .indices()
        .into_keys()
        .collect()
}

/// §14.7.5.4's second bullet, checked for one object: "[f]or an object identified as a content
/// item by means of an object reference … the value shall be an indirect reference to the parent
/// structure element."
fn check_object_key(
    entry: &dyn Fn(i64) -> Option<Object>,
    number: u32,
    key: i64,
    out: &mut StructureCheck,
) {
    match entry(key) {
        Some(Object::Reference(_)) => {
            out.resolved_objects = out.resolved_objects.saturating_add(1);
        }
        Some(other) => out.faults.push(format!(
            "§14.7.5.4: object {number}'s /StructParent {key} names {other:?} and the clause \
             makes an object's value \"an indirect reference to the parent structure element\""
        )),
        None => out.faults.push(format!(
            "§14.7.5.4: object {number}'s /StructParent {key} has no entry in the parent tree"
        )),
    }
}

/// What §7.5.7 and §7.5.5 say about a document `optimize` wrote, judged against the clauses.
///
/// The same discipline as [`check_structure`] and for the same reason (trap 8): every property
/// below is a sentence of ISO 32000-2 asked of the *output*, never a comparison with what
/// `optimize` meant to do. A file the writer built consistently wrong would satisfy the second
/// kind of check and fail these.
pub(crate) struct OptimizedCheck {
    /// How many objects the trailer's `/Size` declares, less §7.5.4's free head.
    pub(crate) declared: usize,
    /// How many §7.5.7 object streams the file holds.
    pub(crate) object_streams: usize,
    /// How many objects those carry, summed from each carrier's own `/N`.
    pub(crate) compressed: usize,
    /// Objects no path from `/Root` or `/Info` reaches, and which no clause excuses.
    pub(crate) unreachable: Vec<u32>,
    /// Everything the output states that a clause forbids, each with the clause.
    pub(crate) faults: Vec<String>,
}

/// Reads a rewritten document and checks what §7.5.5 and §7.5.7 require of it.
///
/// 1. **Nothing is written that nothing reaches.** §7.5.5's Table 15 makes `/Root` "[t]he
///    catalog dictionary for the PDF file" and §7.7.2's Table 29 the root of its object
///    hierarchy, so after a pruning rewrite every object a reader can ask for should be one
///    some path from `/Root` — or from the trailer's other root, §14.3.3's `/Info` — arrives
///    at. §7.5.7 states the one exception in as many words: an object stream is an indirect
///    object "although there might not be any references to it (of the form 243 0 R)", and
///    §7.5.8's cross-reference stream is the same. Both are recognised by their own `/Type`.
/// 2. **Table 16's entries.** `/Type` is `ObjStm`, `/N` is "[t]he number of indirect objects
///    stored in the stream" and `/First` "[t]he byte offset in the decoded stream of the first
///    compressed object" — so the header holds exactly `/N` pairs, and `/First` is where they
///    end.
/// 3. **"The byte offsets shall be in increasing order."**
/// 4. **`/Extends` "[a] reference to another object stream"**, whose links "form a directed
///    acyclic graph" — so a carrier that states one names an object whose `/Type` is `ObjStm`,
///    and following the chain terminates.
pub(crate) fn check_optimized(read: &Document) -> OptimizedCheck {
    let declared = read
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| usize::try_from(size).ok())
        .map_or(0, |size| size.saturating_sub(1));
    let mut out = OptimizedCheck {
        declared,
        object_streams: 0,
        compressed: 0,
        unreachable: Vec::new(),
        faults: Vec::new(),
    };

    let mut reached: BTreeSet<ObjectId> = BTreeSet::new();
    for key in ["Root", "Info"] {
        if let Some(id) = read.trailer().get(key).and_then(Object::as_reference) {
            walk_closure(read, id, &mut reached);
        }
    }

    for number in 1..=u32::try_from(declared).unwrap_or(0) {
        let id = ObjectId::new(number, 0);
        let value = read.get(id);
        if value == Object::Null {
            continue;
        }
        let kind = value
            .as_stream()
            .and_then(|stream| stream.dict.get("Type"))
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec());
        match kind.as_deref() {
            Some(b"ObjStm") => {
                out.object_streams = out.object_streams.saturating_add(1);
                check_object_stream(read, id, &mut out);
                continue;
            }
            // §7.5.8: "[l]ike any stream, a cross-reference stream shall be an indirect
            // object", and nothing refers to it either.
            Some(b"XRef") => continue,
            _ => {}
        }
        if !reached.contains(&id) {
            out.unreachable.push(number);
        }
    }
    out
}

/// One §7.5.7 carrier read back against Table 16 and the clause's own sentences.
fn check_object_stream(read: &Document, id: ObjectId, out: &mut OptimizedCheck) {
    let value = read.get(id);
    let Some(stream) = value.as_stream() else {
        return;
    };
    let Some(count) = read
        .get_key(&stream.dict, "N")
        .as_integer()
        .and_then(|value| usize::try_from(value).ok())
    else {
        out.faults.push(format!(
            "§7.5.7 Table 16: object stream {} states no /N, which is \"( Required ) The number \
             of indirect objects stored in the stream\"",
            id.number
        ));
        return;
    };
    let Some(first) = read
        .get_key(&stream.dict, "First")
        .as_integer()
        .and_then(|value| usize::try_from(value).ok())
    else {
        out.faults.push(format!(
            "§7.5.7 Table 16: object stream {} states no /First",
            id.number
        ));
        return;
    };
    out.compressed = out.compressed.saturating_add(count);

    let Some(data) = read.decoded_stream_data(stream) else {
        out.faults.push(format!(
            "§7.5.7: object stream {}'s data does not decode",
            id.number
        ));
        return;
    };
    let Some(head) = data.get(..first) else {
        out.faults.push(format!(
            "§7.5.7: object stream {}'s /First {first} is past its {} decoded bytes",
            id.number,
            data.len()
        ));
        return;
    };
    let numbers: Vec<i64> = String::from_utf8_lossy(head)
        .split_ascii_whitespace()
        .filter_map(|word| word.parse::<i64>().ok())
        .collect();
    if numbers.len() != count.saturating_mul(2) {
        out.faults.push(format!(
            "§7.5.7: object stream {} states /N {count} and its header holds {} integer(s), and \
             the clause makes the header \"N pairs of integers\"",
            id.number,
            numbers.len()
        ));
        return;
    }
    let mut previous: Option<i64> = None;
    for pair in numbers.as_chunks::<2>().0 {
        let (member, offset) = (pair[0], pair[1]);
        if previous.is_some_and(|last| offset <= last) {
            out.faults.push(format!(
                "§7.5.7: object stream {}'s offsets are not increasing, and \"[t]he byte offsets \
                 shall be in increasing order\"",
                id.number
            ));
        }
        previous = Some(offset);
        if first.saturating_add(usize::try_from(offset).unwrap_or(usize::MAX)) > data.len() {
            out.faults.push(format!(
                "§7.5.7: object stream {}'s member {member} starts past the decoded stream",
                id.number
            ));
        }
        // "The following objects shall not be stored in an object stream:", whose first
        // bullet is "Stream objects".
        let Ok(number) = u32::try_from(member) else {
            out.faults.push(format!(
                "§7.5.7: object stream {} names member {member}",
                id.number
            ));
            continue;
        };
        if read.get(ObjectId::new(number, 0)).as_stream().is_some() {
            out.faults.push(format!(
                "§7.5.7: object {number} is a stream and is stored in object stream {}, and \
                 \"[t]he following objects shall not be stored in an object stream:\", whose \
                 first bullet is \"Stream objects\"",
                id.number
            ));
        }
    }

    check_extends(read, id, out);
}

/// Table 16's `/Extends`, and the sentence that bounds it: the links "form a directed acyclic
/// graph", so following them from one carrier has to terminate at another.
fn check_extends(read: &Document, id: ObjectId, out: &mut OptimizedCheck) {
    let mut at = id;
    let mut seen = BTreeSet::new();
    while let Some(next) = read
        .get(at)
        .as_stream()
        .and_then(|stream| stream.dict.get("Extends"))
        .and_then(Object::as_reference)
    {
        if !seen.insert(next) {
            out.faults.push(format!(
                "§7.5.7: /Extends from object stream {} is a cycle, and the clause makes the \
                 links \"a directed acyclic graph\"",
                id.number
            ));
            break;
        }
        let extended = read.get(next);
        let is_carrier = extended
            .as_stream()
            .and_then(|stream| stream.dict.get("Type"))
            .and_then(Object::as_name)
            .is_some_and(|name| name.as_bytes() == b"ObjStm");
        if !is_carrier {
            out.faults.push(format!(
                "§7.5.7: object stream {}'s /Extends names object {}, which is not an object \
                 stream, and the entry is \"[a] reference to another object stream\"",
                id.number, next.number
            ));
            break;
        }
        at = next;
    }
}

/// Every object one root reaches, `/Length` excepted for the reason `optimize` gives.
fn walk_closure(read: &Document, start: ObjectId, reached: &mut BTreeSet<ObjectId>) {
    let mut queue = vec![start];
    reached.insert(start);
    while let Some(id) = queue.pop() {
        let value = read.get(id);
        collect(&value, 0, reached, &mut queue);
    }
}

/// Every reference in one value, queued once.
fn collect(
    value: &Object,
    depth: usize,
    reached: &mut BTreeSet<ObjectId>,
    queue: &mut Vec<ObjectId>,
) {
    if depth >= 256 {
        return;
    }
    match value {
        Object::Reference(id) => {
            if reached.insert(*id) {
                queue.push(*id);
            }
        }
        Object::Array(items) => {
            for item in items.iter() {
                collect(item, depth.saturating_add(1), reached, queue);
            }
        }
        Object::Dictionary(dict) => {
            for (_, item) in dict.iter() {
                collect(item, depth.saturating_add(1), reached, queue);
            }
        }
        Object::Stream(stream) => {
            for (_, item) in stream.dict.iter() {
                collect(item, depth.saturating_add(1), reached, queue);
            }
        }
        _ => {}
    }
}

/// What §12.3.3, §12.4.2 and §12.3.2.4 say about a derived document's navigation.
///
/// The same discipline as [`check_structure`] and for the same reason (trap 8): every property
/// below is a sentence of ISO 32000-2 asked of the *output*, never a comparison with what
/// `split` meant to write. A piece that carried its source's outline whole would satisfy every
/// "did the writer do what it intended" check and fail the first of these.
pub(crate) struct NavigationCheck {
    /// The document states §12.3.3's outline.
    pub(crate) outline: bool,
    /// Outline items whose destination resolves to a page this document holds.
    pub(crate) items_resolving: usize,
    /// §12.3.2.4 destination entries the document states, in either home.
    pub(crate) destinations: usize,
    /// The document states §12.4.2's `/PageLabels`.
    pub(crate) labels: bool,
    /// Everything the clauses forbid that this document does.
    pub(crate) faults: Vec<String>,
}

/// Reads a derived document's navigation and checks what the three clauses require of it.
///
/// 1. **§12.3.3, through §12.3.2.** An outline is "a visual table of contents to display the
///    document's structure to the user", and an item's destination names a page. Every item that
///    states one shall therefore resolve to a page *this* document holds — the property that
///    separates a pruned outline from a carried one.
/// 2. **Table 150 and Table 151's hierarchy.** `/First` and `/Last` are "( Required if there are
///    any open or closed outline entries )"; "[t]he parent of a top-level item shall be the
///    outline dictionary itself"; `/Prev` is "( Required for all but the first item at each
///    level )" and `/Next` "( Required for all but the last item at each level )", so the first
///    item of a level states no `/Prev` and the last states no `/Next`.
/// 3. **§12.4.2's number tree.** "The tree shall include a value for page index 0", "[l]abelling
///    ranges shall not overlap", and a key is "the page index of the first page in a labelling
///    range" — so every key is a page this document has, and no key appears twice.
/// 4. **§12.3.2.4's tables.** A named destination is looked up in the catalog's `/Dests` or the
///    name dictionary's, and what it names is a page — of this document, since a name is not an
///    indirect reference for §7.3.10 to answer.
pub(crate) fn check_navigation(read: &Document) -> NavigationCheck {
    let pages = pdf_model::Pages::new(read);
    let mut out = NavigationCheck {
        outline: false,
        items_resolving: 0,
        destinations: 0,
        labels: false,
        faults: Vec::new(),
    };
    let Ok(catalog) = read.catalog() else {
        return out;
    };

    let outline = pdf_model::outline::Outline::read(read, &pages);
    out.outline = !outline.is_empty();
    if out.outline {
        let indices = pages.indices();
        check_items(read, &pages, &indices, &outline.items, &mut out);
        let root = read.get_key(&catalog, "Outlines");
        if let Some(root) = root.as_dict() {
            let dictionary = catalog.get("Outlines").and_then(Object::as_reference);
            if root.get("First").is_none() || root.get("Last").is_none() {
                out.faults.push(
                    "Table 150: the outline holds entries and states no /First or no /Last"
                        .to_owned(),
                );
            }
            check_level(read, root, dictionary, &outline.items, &mut out);
        } else {
            out.faults
                .push("§12.3.3: /Outlines is not a dictionary".to_owned());
        }
    }

    let labels = read.get_key(&catalog, "PageLabels");
    if let Some(root) = labels.as_dict() {
        out.labels = true;
        let pairs = pdf_syntax::tree::number_pairs(root, &|object| read.resolve(object));
        let keys: BTreeSet<i64> = pairs.iter().map(|(key, _)| *key).collect();
        if !keys.contains(&0) {
            out.faults
                .push("§12.4.2: \"[t]he tree shall include a value for page index 0\"".to_owned());
        }
        if keys.len() != pairs.len() {
            out.faults.push(
                "§12.4.2: \"[l]abelling ranges shall not overlap\" and a key is stated twice"
                    .to_owned(),
            );
        }
        let count = i64::try_from(pages.len()).unwrap_or(i64::MAX);
        for key in &keys {
            if *key < 0 || *key >= count {
                out.faults.push(format!(
                    "§12.4.2: a labelling range starts at page index {key} and the document has \
                     {count} page(s)"
                ));
            }
        }
    }

    for (key, value) in destination_entries(read, &catalog) {
        out.destinations = out.destinations.saturating_add(1);
        let landed = pdf_model::destination::Destination::read(read, &value)
            .and_then(|destination| destination.page_index(read, &pages));
        if landed.is_none_or(|index| index >= pages.len()) {
            out.faults.push(format!(
                "§12.3.2.4: the destination named {:?} resolves to no page of this document",
                String::from_utf8_lossy(&key)
            ));
        }
    }
    out
}

/// §12.3.2.4's two homes, as key bytes and unresolved values.
fn destination_entries(read: &Document, catalog: &Dictionary) -> Vec<(Vec<u8>, Object)> {
    let mut out = Vec::new();
    if let Some(dests) = read.get_key(catalog, "Dests").as_dict() {
        for (key, value) in dests.iter() {
            out.push((key.as_bytes().to_vec(), value.clone()));
        }
    }
    if let Some(names) = read.get_key(catalog, "Names").as_dict()
        && let Some(root) = read.get_key(names, "Dests").as_dict()
    {
        out.extend(pdf_syntax::tree::name_entries(root, &|object| {
            read.resolve(object)
        }));
    }
    out
}

/// Property 1, over the whole hierarchy.
fn check_items(
    read: &Document,
    pages: &pdf_model::Pages<'_>,
    indices: &std::collections::BTreeMap<ObjectId, usize>,
    items: &[pdf_model::outline::Item],
    out: &mut NavigationCheck,
) {
    for item in items {
        if let Some(destination) = &item.destination {
            match destination.page_index_with(read, indices) {
                Some(index) if index < pages.len() => {
                    out.items_resolving = out.items_resolving.saturating_add(1);
                }
                other => out.faults.push(format!(
                    "§12.3.3: the outline item {:?} states a destination resolving to {other:?} \
                     in a {}-page document",
                    item.title.chars().take(40).collect::<String>(),
                    pages.len()
                )),
            }
        }
        check_items(read, pages, indices, &item.children, out);
    }
}

/// Property 2, one level at a time.
fn check_level(
    read: &Document,
    parent_dict: &Dictionary,
    parent: Option<ObjectId>,
    level: &[pdf_model::outline::Item],
    out: &mut NavigationCheck,
) {
    let _ = parent_dict;
    for (position, item) in level.iter().enumerate() {
        let dict = read.get(item.id);
        let Some(dict) = dict.as_dict() else {
            out.faults
                .push("§12.3.3: an outline item is not a dictionary".to_owned());
            continue;
        };
        if position == 0 && dict.get("Prev").is_some() {
            out.faults.push(format!(
                "Table 151: {:?} is the first item at its level and states /Prev",
                item.title.chars().take(40).collect::<String>()
            ));
        }
        if position.saturating_add(1) == level.len() && dict.get("Next").is_some() {
            out.faults.push(format!(
                "Table 151: {:?} is the last item at its level and states /Next",
                item.title.chars().take(40).collect::<String>()
            ));
        }
        if let Some(parent) = parent
            && dict.get("Parent").and_then(Object::as_reference) != Some(parent)
        {
            out.faults.push(format!(
                "Table 151: {:?} does not name its own parent",
                item.title.chars().take(40).collect::<String>()
            ));
        }
        check_level(read, dict, Some(item.id), &item.children, out);
    }
}

/// A two-page document stating §14.12's document-part hierarchy: a `/DPartRoot` whose root node
/// has two leaves, each page's range, and each page's `/DPart` pointing back at its own leaf as
/// §14.12.3 requires.
pub(crate) fn document_parts() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /DPartRoot 8 0 R >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
                /Contents 4 0 R /DPart 10 0 R >>\nendobj\n\
                4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
                5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
                /Contents 4 0 R /DPart 11 0 R >>\nendobj\n\
                6 0 obj\nnull\nendobj\n\
                7 0 obj\nnull\nendobj\n\
                8 0 obj\n<< /Type /DPartRoot /DPartRootNode 9 0 R >>\nendobj\n\
                9 0 obj\n<< /Type /DPart /Parent 8 0 R /DParts [[10 0 R 11 0 R]] >>\nendobj\n\
                10 0 obj\n<< /Type /DPart /Parent 9 0 R /Start 3 0 R >>\nendobj\n\
                11 0 obj\n<< /Type /DPart /Parent 9 0 R /Start 5 0 R >>\nendobj\n";
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Whether any object `document`'s pages or catalog reach states §14.12's `/DPart` or
/// `/DPartRoot` — the two halves of the hierarchy a page list's edit leaves behind.
pub(crate) fn states_document_parts(document: &Document) -> bool {
    let catalog = document.catalog().ok();
    catalog.is_some_and(|catalog| catalog.get("DPartRoot").is_some())
        || page_dictionaries(document)
            .iter()
            .any(|page| page.get("DPart").is_some())
}

/// A one-page document stating §14.10's web capture structures: the catalog's `/SpiderInfo`, a
/// page set filed in both of §14.10.3.1's name trees, and the page's `/ID` naming it.
pub(crate) fn web_capture() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /SpiderInfo << /V 1.0 >> \
                /Names << /IDS << /Names [<00112233445566778899AABBCCDDEEFF> 5 0 R] >> \
                /URLS << /Names [(http://example.org/) 5 0 R] >> >> >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
                /Contents 4 0 R /ID <00112233445566778899AABBCCDDEEFF> >>\nendobj\n\
                4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
                5 0 obj\n<< /Type /SpiderContentSet /S /SPS \
                /ID <00112233445566778899AABBCCDDEEFF> /O [3 0 R] >>\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A one-page document whose `/Names /Dests` tree passes the name-tree walk's bound in key
/// bytes: 1 025 keys each naming one 64 KiB string, a key past
/// `pdf_syntax::tree::MAX_TREE_KEY_BYTES` from a file of 70 KiB. Every key names page one with
/// `/Fit`, so a verb that carries the tree keeps what it reads.
pub(crate) fn cut_name_tree() -> Vec<u8> {
    let names: String = (0..=1024).map(|_| "5 0 R [3 0 R /Fit] ").collect();
    let key = "k".repeat(1 << 16);
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names [{names}] >> >> >>\n\
         endobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n({key})\nendobj\n"
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Which of §14.10.3.1's two name trees `document`'s `/Names` dictionary states.
pub(crate) fn web_capture_trees(document: &Document) -> Vec<&'static str> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return Vec::new();
    };
    ["IDS", "URLS"]
        .into_iter()
        .filter(|tree| names.get(tree).is_some())
        .collect()
}

/// A one-page document of the stated `version`, with §14.3.3's dictionary and §14.3.2's packet
/// as given — the shape the metadata tests vary, built rather than found because what they vary
/// is the version and the presence of each source, which no committed document lets a test
/// choose.
pub(crate) fn with_metadata(version: &str, info: Option<&str>, packet: Option<&str>) -> Vec<u8> {
    let metadata = if packet.is_some() {
        " /Metadata 5 0 R"
    } else {
        ""
    };
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R{metadata} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n"
    );
    match packet {
        Some(packet) => {
            let _ = write!(
                body,
                "5 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\n\
                 endstream\nendobj\n",
                packet.len().saturating_add(1)
            );
        }
        None => body.push_str("5 0 obj\nnull\nendobj\n"),
    }
    let info_entry = match info {
        Some(info) => {
            let _ = write!(body, "6 0 obj\n<< {info} >>\nendobj\n");
            " /Info 6 0 R"
        }
        None => "",
    };
    let mut out = format!("%PDF-{version}\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R{info_entry} /ID [<0102> <0304>] >>\nstartxref\n\
         {xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// An XMP packet in §14.3.3's EXAMPLE's own wrapper, holding `properties` in one description
/// that binds the three prefixes Table 349's NOTEs use.
pub(crate) fn packet(properties: &str) -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n\
         {properties}\n</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
}

/// The document's §14.3.2 packet, read back, or `None` where the catalog names none.
pub(crate) fn document_packet(document: &Document) -> Option<pdf_model::xmp::Xmp> {
    pdf_model::xmp::Xmp::document(document).map(|read| read.expect("the packet parses"))
}

/// One text entry of the trailer's §14.3.3 dictionary, decoded.
pub(crate) fn info_text(document: &Document, key: &str) -> Option<String> {
    let info = document.get_key(document.trailer(), "Info");
    let info = info.as_dict()?;
    match document.get_key(info, key) {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        Object::Name(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
        _ => None,
    }
}

/// What ISO 32000-2 §7.5's file structure requires of `bytes` and they do not hold, read by this
/// tree's own reader; empty where every requirement below holds (review 2308 T05).
///
/// The clauses `qpdf --check` stands in for, so that a test's verdict on a file this program wrote
/// is derived from the standard and qpdf's is corroboration printed beside it (principle 5):
///
/// 1. §7.5.5's `startxref` names the last cross-reference section, §7.5.6's `/Prev` chain reaches
///    every earlier one, and each section reads whole: the reader neither rebuilt the table by
///    scanning, nor cut the chain, nor lost an entry a stream's `/Index` declared.
/// 2. §7.5.4: an in-use entry is "the number of bytes from the beginning of the file to the
///    beginning of the object", and §7.3.10 begins an indirect object with its number, its
///    generation and `obj` — so the bytes at every such offset are that header.
/// 3. Table 15's `/Size` "shall be 1 greater than the highest object number defined in the PDF
///    file", and an object past it "shall be ignored": no object this file uses is numbered at or
///    past `/Size`.
/// 4. Every object the table names loads without a repair this reader had to make.
pub(crate) fn file_structure_faults(bytes: &[u8]) -> Vec<String> {
    let document = match Document::open(bytes.to_vec()) {
        Ok(document) => document,
        Err(error) => return vec![format!("does not open: {error}")],
    };
    let mut faults = Vec::new();
    if document.was_recovered() {
        faults
            .push("the cross-reference table was rebuilt by scanning (§7.5.4, §7.5.5)".to_owned());
    }
    if document.cross_reference_chain_was_cut() {
        faults.push("a /Prev names a section that does not read (§7.5.6)".to_owned());
    }
    if document.cross_reference_entries_lost() > 0 {
        faults.push(format!(
            "{} cross-reference entries declared and not carried (§7.5.8.2)",
            document.cross_reference_entries_lost()
        ));
    }
    let numbers: Vec<u32> = document.xref().object_numbers().collect();
    for &number in &numbers {
        let id = document.defined_id(number);
        if let Some(pdf_syntax::xref::Location::Offset(offset)) = document.xref().location(number) {
            let header = format!("{} {} obj", id.number, id.generation);
            let at = offset.saturating_add(document.offset_origin());
            if !bytes
                .get(at..)
                .is_some_and(|rest| rest.starts_with(header.as_bytes()))
            {
                faults.push(format!(
                    "object {number}'s offset {offset} is not `{header}` (§7.5.4)"
                ));
            }
        }
        let _ = document.get(id);
    }
    let size = document.trailer().get("Size").and_then(Object::as_integer);
    match (size, numbers.last()) {
        (None, _) => faults.push("the trailer states no /Size (Table 15)".to_owned()),
        (Some(size), Some(&highest)) if i64::from(highest) >= size => faults.push(format!(
            "object {highest} is at or past /Size {size} (Table 15)"
        )),
        _ => {}
    }
    let misfiled = document.misfiled_objects();
    if !misfiled.is_empty() {
        faults.push(format!(
            "objects {misfiled:?} were found by their header, not their entry (§7.5.4)"
        ));
    }
    for repair in document.repairs() {
        faults.push(format!(
            "read with a repair: {} ({})",
            repair.class.name, repair.class.clause
        ));
    }
    faults
}

/// Asserts that `bytes` hold §7.5's file structure ([`file_structure_faults`]), and prints what
/// `qpdf --check` makes of them beside it.
///
/// **The assertion is the standard's and the print is qpdf's**: principle 5 makes another reader
/// evidence about this tree's reading, so agreement raises confidence and a refusal is a question
/// to take back to §7.5 — never a failure by itself, and never a pass skipped on a machine that
/// lacks the program (review 2308 T05).
pub(crate) fn assert_file_structure(bytes: &[u8], what: &str) {
    let faults = file_structure_faults(bytes);
    assert!(
        faults.is_empty(),
        "{what} breaks §7.5's file structure: {faults:?}"
    );
    println!(
        "{what}: qpdf --check {}",
        match qpdf_check(bytes) {
            Some(true) => "accepts it",
            Some(false) => "refuses it, which is a question for §7.5 rather than a verdict",
            None => "was not run, qpdf is not installed",
        }
    );
}

/// `qpdf --check` on these bytes, where qpdf is installed: `Some(accepted)`.
fn qpdf_check(bytes: &[u8]) -> Option<bool> {
    let directory = scratch_dir::ScratchDir::new("pdfv-qpdf-check");
    let path = directory.join("checked.pdf");
    std::fs::write(&path, bytes).ok()?;
    let output = std::process::Command::new("qpdf")
        .arg("--check")
        .arg(&path)
        .output()
        .ok()?;
    Some(output.status.success())
}

/// A file of `pages` blank pages whose catalog states `/PageLabels << /Nums [0 range] >>`, with
/// `range` the one labelling range's dictionary as written.
pub(crate) fn labelled_pages(pages: usize, range: &str) -> Vec<u8> {
    let mut kids = String::new();
    for at in 0..pages {
        let _ = write!(kids, "{} 0 R ", at.saturating_add(3));
    }
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 {range}] >> >>"),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
    ];
    for _ in 0..pages {
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Resources << >> >>".to_owned(),
        );
    }
    file_of(&objects)
}

/// Two pages under a node stating `/Rotate` as `rotate` spells it and a `/CropBox`: page 1 states an undefined
/// object for the one and a box enclosing no area for the other, and page 2 states neither, so
/// §7.7.3.4 gives both pages the node's two values.
pub(crate) fn turned_by_an_ancestor(rotate: &str) -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /Rotate {rotate} /CropBox [10 10 90 90] >>"
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Rotate 9 0 R \
         /CropBox [0 0 0 0] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_owned(),
    ])
}

/// A file of `objects`, numbered from 1, with object 1 as its catalog.
pub(crate) fn file_of(objects: &[String]) -> Vec<u8> {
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
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// One labelling range as a file states it: `(/S, /St, /P)`, each `None` where absent.
pub(crate) type StatedRange = (Option<Vec<u8>>, Option<i64>, Option<Vec<u8>>);

/// The catalog's `/PageLabels /Nums` ranges, in order.
pub(crate) fn stated_label_ranges(document: &Document) -> Vec<StatedRange> {
    let catalog = document.catalog().expect("a catalog");
    let tree = document.get_key(&catalog, "PageLabels");
    let tree = tree.as_dict().expect("the output states /PageLabels");
    let nums = document.get_key(tree, "Nums");
    let nums = nums.as_array().expect("a flat /Nums");
    nums.iter()
        .skip(1)
        .step_by(2)
        .map(|range| {
            let range = document.resolve(range);
            let range = range.as_dict().expect("a range dictionary");
            (
                document
                    .get_key(range, "S")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                document.get_key(range, "St").as_integer(),
                match document.get_key(range, "P") {
                    Object::String(bytes) => Some(bytes.to_vec()),
                    _ => None,
                },
            )
        })
        .collect()
}
