//! *Notes and fields become part of the page*: what they show is drawn by the page's own content, and
//! they are gone (ADR 11524).
//!
//! ISO 32000-2 §12.5.5 makes an appearance a form `XObject` and states the matrix that puts it on the
//! page. That form is the producer's, or a person's who gave it to the open document; here the page's
//! content draws it under that matrix, and not a mark is composed. It is `CLAUDE.md`'s clause-driven
//! relocation of a producer-written appearance stream (`doc/scope-ratifications.md`).
//!
//! **The page looks the same, on the screen and on paper**, or the annotation stays one and is counted
//! under [`Why`]. What a page draws by its content lies under all its annotations, so one that is seen
//! over another that stays, stays with it.
//!
//! In a tagged document the element that held the annotation holds the form in its place: §14.7.5.3 has
//! an object reference name either.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::on_the_page::{Answer, Moved, Reach, Reader, Stays};
use pdf_model::structure::Tree;
use pdf_model::submission::is_markup;
use pdf_model::{Page, Pages};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::MAX_FIELD_DEPTH;
use pdf_syntax::{Document, Lexer, Token};

use super::notes::listed;
use super::{Changed, with};
use crate::Refusal;

/// Why a note or a field is one still.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// The file holds no picture of it.
    NoPicture,
    /// It is hidden.
    Hidden,
    /// It is seen on the screen and not on paper, or the other way round.
    OneOutput,
    /// Its picture cannot be read whole.
    Damaged,
    /// It holds a file or a sound, or marks what is to be blacked out.
    Holds,
    /// It waits for a signature.
    Signature,
    /// It lies over or belongs with one that stays.
    WithAnother,
    /// The document's form is laid out anew by whoever opens it (Annex K).
    LaidOut,
    /// The page's content does not end where a mark could follow it.
    Page,
}

impl Why {
    /// The reason, after the number of them.
    #[must_use]
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::NoPicture => "that the file holds no picture of",
            Self::Hidden => "that are hidden",
            Self::OneOutput => "that are on the screen only, or on paper only",
            Self::Damaged => "whose picture cannot be read",
            Self::Holds => "that hold a file or a sound, or mark what is to be blacked out",
            Self::Signature => "that wait for a signature",
            Self::WithAnother => "that lie over one of these or belong to it",
            Self::LaidOut => "of a form that is laid out each time it is opened",
            Self::Page => "on a page whose content is damaged",
        }
    }
}

impl From<Stays> for Why {
    fn from(stays: Stays) -> Self {
        match stays {
            Stays::NoPicture => Self::NoPicture,
            Stays::Hidden => Self::Hidden,
            Stays::OneOutput => Self::OneOutput,
            Stays::Damaged => Self::Damaged,
        }
    }
}

/// How many went into the pages, and how many did not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Joined {
    /// The notes and fields that are part of their page.
    pub joined: usize,
    /// Those that stay, by the reason.
    pub stay: BTreeMap<Why, usize>,
}

impl Joined {
    /// What stays, a sentence for each reason.
    pub fn sentences(&self) -> impl Iterator<Item = String> + '_ {
        self.stay
            .iter()
            .map(|(why, many)| format!("{many} {}", why.sentence()))
    }
}

/// How many notes and fields of `document` its pages could show themselves.
pub(super) fn still(document: &Document) -> usize {
    let mut sheets = sheets(document);
    settle(&mut sheets);
    sheets
        .iter()
        .flat_map(|sheet| &sheet.entries)
        .filter(|entry| matches!(entry.becomes, Some(Ok(_))))
        .count()
}

/// One annotation of a page's list.
struct Entry {
    id: ObjectId,
    dict: Dictionary,
    /// The place it draws in.
    reach: Reach,
    /// What it becomes, or why it does not; `None` for what is no note and no field.
    becomes: Option<Result<Box<Moved>, Why>>,
    /// The annotation it answers or is the window of.
    of: Option<ObjectId>,
    window: bool,
    /// Whether it is the box of a field.
    field: bool,
}

/// A page and its annotations, in the order they are painted.
struct Sheet {
    page: Page,
    id: ObjectId,
    entries: Vec<Entry>,
    /// The page's content, closed: how many states it leaves open. `None` where nothing may follow it.
    open: Option<usize>,
}

/// `document`, whose catalog is `root`, with its notes and fields drawn by its pages.
///
/// # Errors
///
/// [`Refusal::Assembly`] where a number of the matrix cannot be written.
pub(super) fn joined(document: Document, root: ObjectId) -> Result<(Document, Joined), Refusal> {
    let document = numbered(document);
    let mut sheets = sheets(&document);
    settle(&mut sheets);

    let mut account = Joined::default();
    let mut gone = BTreeSet::new();
    let mut writing = Writing::of(&document);
    for sheet in &sheets {
        let moving: Vec<(&Entry, &Moved)> = sheet
            .entries
            .iter()
            .filter_map(|entry| match &entry.becomes {
                Some(Ok(moved)) => Some((entry, moved.as_ref())),
                _ => None,
            })
            .collect();
        for entry in &sheet.entries {
            if let Some(Err(why)) = &entry.becomes {
                let many = account.stay.entry(*why).or_default();
                *many = many.saturating_add(1);
            }
        }
        if moving.is_empty() {
            continue;
        }
        account.joined = account.joined.saturating_add(moving.len());
        gone.extend(moving.iter().map(|(entry, _)| entry.id));
        writing.page(sheet, &moving)?;
    }
    if gone.is_empty() {
        return Ok((document, account));
    }
    // A window and an answer go with what they belong to; one that is seen has kept it here.
    let mut more = true;
    while more {
        more = false;
        for entry in sheets.iter().flat_map(|sheet| &sheet.entries) {
            if entry.of.is_some_and(|of| gone.contains(&of)) && gone.insert(entry.id) {
                more = true;
                if let Some(Err(why)) = &entry.becomes
                    && let Some(many) = account.stay.get_mut(why)
                {
                    *many = many.saturating_sub(1);
                }
            }
        }
    }
    account.stay.retain(|_, many| *many > 0);
    let changed = writing.changed;
    let drawn = with(&document, changed);
    let going =
        |place: Option<ObjectId>, _: &Dictionary| place.is_some_and(|place| gone.contains(&place));
    let shorter = crate::unsigned::without_those(drawn, root, &going);
    // A field whose box is on a page is one also where the form does not name it.
    let boxes = sheets
        .iter()
        .flat_map(|sheet| &sheet.entries)
        .any(|entry| entry.field && !gone.contains(&entry.id));
    Ok((without_the_other_form(shorter, root, boxes), account))
}

/// `document` with every annotation an object of its own, since one written in its page's list has no
/// name to be taken out by.
fn numbered(document: Document) -> Document {
    let mut changed = Changed::new();
    let mut next = document.next_object_number();
    for page in Pages::new(&document).every().iter().flatten() {
        let Some(place) = page.id.map(|id| document.place_of(id).0) else {
            continue;
        };
        let list = listed(&document, &page.dict);
        if changed.contains_key(&place) || list.iter().all(|entry| entry.as_reference().is_some()) {
            continue;
        }
        let Object::Dictionary(mut dict) = document.get(place) else {
            continue;
        };
        let named = list
            .into_iter()
            .map(|entry| match entry {
                Object::Dictionary(_) => {
                    let id = ObjectId::new(next, 0);
                    next = next.saturating_add(1);
                    changed.insert(id, entry);
                    Object::Reference(id)
                }
                other => other,
            })
            .collect::<Vec<_>>();
        dict.insert(Name::new(&b"Annots"[..]), Object::Array(named.into()));
        changed.insert(place, Object::Dictionary(dict));
    }
    if changed.is_empty() {
        document
    } else {
        with(&document, changed)
    }
}

/// Every page that lists an annotation, each once.
fn sheets(document: &Document) -> Vec<Sheet> {
    let reader = Reader::of(document);
    // Table 29: the pages of such a file are not what a reader of its form shows.
    let laid_out = document.catalog().is_ok_and(|catalog| {
        matches!(
            document.get_key(&catalog, "NeedsRendering"),
            Object::Boolean(true)
        )
    });
    let mut seen = BTreeSet::new();
    let mut sheets = Vec::new();
    for page in Pages::new(document).every().into_iter().flatten() {
        let Some(id) = page.id.map(|id| document.place_of(id).0) else {
            continue;
        };
        let list = listed(document, &page.dict);
        if list.is_empty() || !seen.insert(id) {
            continue;
        }
        let entries: Vec<Entry> = list
            .iter()
            .filter_map(|entry| read(document, &reader, &page, entry, laid_out))
            .collect();
        let open = if entries
            .iter()
            .any(|entry| matches!(entry.becomes, Some(Ok(_))))
        {
            open_states(document, &page)
        } else {
            None
        };
        sheets.push(Sheet {
            page,
            id,
            entries,
            open,
        });
    }
    sheets
}

fn read(
    document: &Document,
    reader: &Reader<'_>,
    page: &Page,
    entry: &Object,
    laid_out: bool,
) -> Option<Entry> {
    let id = document.place_of(entry.as_reference()?).0;
    let Object::Dictionary(dict) = document.resolve(entry) else {
        return None;
    };
    let kind = document.get_key(&dict, "Subtype");
    let is = |name: &str| kind.as_name().is_some_and(|kind| *kind == name);
    let (window, field) = (is("Popup"), is("Widget"));
    let read = reader.answer(page, &dict, Some(id));
    let becomes = if !field && (window || !is_markup(document, &dict)) {
        None
    } else if is("FileAttachment") || is("Sound") || is("Redact") {
        Some(Err(Why::Holds))
    } else if field && laid_out {
        Some(Err(Why::LaidOut))
    } else if field && is_a_signature(document, &dict) {
        Some(Err(Why::Signature))
    } else {
        Some(match read.answer {
            Answer::Moves(moved) => Ok(moved),
            Answer::Stays(stays) => Err(stays.into()),
        })
    };
    let of = dict
        .get(if window { "Parent" } else { "IRT" })
        .filter(|_| !field)
        .and_then(Object::as_reference)
        .map(|of| document.place_of(of).0);
    Some(Entry {
        id,
        dict,
        reach: read.reach,
        becomes,
        of,
        window,
        field,
    })
}

/// Whether the field of a box, or one above it, is a signature's (§12.7.5.5).
fn is_a_signature(document: &Document, widget: &Dictionary) -> bool {
    let mut at = widget.clone();
    for _ in 0..MAX_FIELD_DEPTH {
        if let Some(kind) = document.get_key(&at, "FT").as_name() {
            return *kind == "Sig";
        }
        let Object::Dictionary(parent) = document.get_key(&at, "Parent") else {
            return false;
        };
        at = parent;
    }
    false
}

/// Keeps what cannot go without a change to what is seen: on a page that nothing may follow, over
/// another that stays, on two pages of which one keeps it, and with an answer that is seen and stays.
fn settle(sheets: &mut [Sheet]) {
    for sheet in sheets.iter_mut().filter(|sheet| sheet.open.is_none()) {
        for entry in &mut sheet.entries {
            if matches!(entry.becomes, Some(Ok(_))) {
                entry.becomes = Some(Err(Why::Page));
            }
        }
    }
    loop {
        let mut keep = BTreeSet::new();
        for sheet in sheets.iter() {
            let mut under: Vec<Reach> = Vec::new();
            for entry in &sheet.entries {
                let moves = matches!(entry.becomes, Some(Ok(_)));
                if moves && under.iter().any(|one| one.meets(entry.reach)) {
                    keep.insert(entry.id);
                } else if !moves {
                    under.push(entry.reach);
                    keep.insert(entry.id);
                    if !entry.window && entry.reach != Reach::Nowhere {
                        keep.extend(entry.of);
                    }
                }
            }
        }
        let mut changed = false;
        for entry in sheets.iter_mut().flat_map(|sheet| &mut sheet.entries) {
            if matches!(entry.becomes, Some(Ok(_))) && keep.contains(&entry.id) {
                entry.becomes = Some(Err(Why::WithAnother));
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

/// How many graphics states the content of `page` leaves open, or `None` where a mark that follows it
/// would not be drawn as one of its own: a part cannot be read, a `Q` takes away more than a `q` put
/// (§8.4.2), or a string, a list, a text object or marked content is not closed.
fn open_states(document: &Document, page: &Page) -> Option<usize> {
    let (mut content, issues) = page.content_with_report(document);
    if !issues.is_empty() {
        return None;
    }
    // What follows is this operator, so the content is whole where it is read as one.
    content.extend_from_slice(b"\nQ\n");
    let last = content.len().saturating_sub(2);
    let mut lexer = Lexer::new(&content);
    let (mut states, mut lists, mut texts, mut marked) = (0_usize, 0_i64, 0_i64, 0_i64);
    loop {
        match lexer.next_token()? {
            Token::Keyword(b"Q") => {
                if lexer.position() > last {
                    return (lists == 0 && texts == 0 && marked == 0).then_some(states);
                }
                states = states.checked_sub(1)?;
            }
            Token::Keyword(b"q") => states = states.saturating_add(1),
            Token::Keyword(b"BT") => texts = texts.saturating_add(1),
            Token::Keyword(b"ET") => texts = texts.saturating_sub(1),
            Token::Keyword(b"BMC" | b"BDC") => marked = marked.saturating_add(1),
            Token::Keyword(b"EMC") => marked = marked.saturating_sub(1),
            Token::Keyword(b"BI") => {
                let scan = pdf_model::inline_image::scan(
                    document,
                    &content,
                    lexer.position(),
                    &page.resources,
                    true,
                );
                lexer.seek(scan.resume);
            }
            Token::ArrayOpen | Token::DictOpen => lists = lists.saturating_add(1),
            Token::ArrayClose | Token::DictClose => lists = lists.saturating_sub(1),
            _ => {}
        }
        if texts < 0 || marked < 0 {
            return None;
        }
    }
}

/// The objects written again, and the new ones.
struct Writing<'a> {
    document: &'a Document,
    changed: Changed,
    next: u32,
    /// The structure tree, where the document is tagged.
    tree: Option<Tree>,
}

impl<'a> Writing<'a> {
    fn of(document: &'a Document) -> Self {
        Self {
            document,
            changed: Changed::new(),
            next: document.next_object_number(),
            tree: Tree::of(document),
        }
    }

    fn put(&mut self, object: Object) -> ObjectId {
        let id = ObjectId::new(self.next, 0);
        self.next = self.next.saturating_add(1);
        self.changed.insert(id, object);
        id
    }

    /// The page of `sheet` with `moving` drawn after its content, in their order.
    fn page(&mut self, sheet: &Sheet, moving: &[(&Entry, &Moved)]) -> Result<(), Refusal> {
        let Object::Dictionary(mut page) = self.document.get(sheet.id) else {
            return Ok(());
        };
        let mut resources = sheet.page.resources.as_ref().clone();
        let mut closing = String::new();
        for _ in 0..=sheet.open.unwrap_or(0) {
            closing.push_str("Q\n");
        }
        for (entry, moved) in moving {
            let form = self.form(entry, moved);
            let layer = entry
                .dict
                .get("OC")
                .map(|oc| self.named(&mut resources, "Properties", "Layer", oc.clone()));
            if let Some(layer) = &layer {
                closing.extend(["/OC /", layer, " BDC\n"]);
            }
            closing.push_str("q\n");
            if let Some(mode) = &moved.blend {
                let mut state = Dictionary::new();
                state.insert(
                    Name::new(&b"BM"[..]),
                    Object::Name(Name::new(mode.as_bytes())),
                );
                let state = self.named(
                    &mut resources,
                    "ExtGState",
                    "Blend",
                    Object::Dictionary(state),
                );
                closing.extend(["/", &state, " gs\n"]);
            }
            for value in moved.matrix {
                closing.push_str(
                    &pdf_syntax::write::real_number_f32(value)
                        .map_err(|error| Refusal::Assembly(error.to_string()))?,
                );
                closing.push(' ');
            }
            let name = self.named(&mut resources, "XObject", "Note", Object::Reference(form));
            closing.extend(["cm\n/", &name, " Do\nQ\n"]);
            if layer.is_some() {
                closing.push_str("EMC\n");
            }
        }
        let opening = self.put(content(b"q\n"));
        let mut parts = vec![Object::Reference(opening)];
        match (
            page.get("Contents"),
            self.document.get_key(&page, "Contents"),
        ) {
            (_, Object::Array(several)) => parts.extend(several.iter().cloned()),
            (Some(one @ Object::Reference(_)), Object::Stream(_)) => parts.push(one.clone()),
            _ => {}
        }
        parts.push(Object::Reference(self.put(content(closing.as_bytes()))));
        page.insert(Name::new(&b"Contents"[..]), Object::Array(parts.into()));
        page.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        self.changed.insert(sheet.id, Object::Dictionary(page));
        Ok(())
    }

    /// `value` in `category` of `resources`, under a name of its own that begins with `base`.
    fn named(
        &self,
        resources: &mut Dictionary,
        category: &'static str,
        base: &str,
        value: Object,
    ) -> String {
        let mut of = match self.document.get_key(resources, category) {
            Object::Dictionary(stated) => stated,
            _ => Dictionary::new(),
        };
        let mut name = base.to_owned();
        let mut at = 1_u32;
        while of.get(&name).is_some() {
            name = format!("{base}{at}");
            at = at.saturating_add(1);
        }
        of.insert(Name::new(name.as_bytes()), value);
        resources.insert(Name::new(category.as_bytes()), Object::Dictionary(of));
        name
    }

    /// The object the content draws `moved` by: the producer's own form, or that form again where
    /// a `Do` needs what an annotation's appearance may leave out, or where an element is to hold it.
    fn form(&mut self, entry: &Entry, moved: &Moved) -> ObjectId {
        let mut dict = moved.form.dict.clone();
        let mut again = false;
        // §8.10.2's two required entries. An appearance is a form whatever it says of itself
        // (§12.5.5), and an `XObject` is what its `/Subtype` says.
        let subtype = self.document.get_key(&dict, "Subtype");
        if subtype.as_name().is_none_or(|kind| *kind != "Form") {
            dict.insert(
                Name::new(&b"Subtype"[..]),
                Object::Name(Name::new(&b"Form"[..])),
            );
            again = true;
        }
        let stated = self.document.get_key(&dict, "BBox");
        if stated.as_array().is_none_or(|stated| stated.len() != 4) {
            let numbers = moved
                .bbox
                .iter()
                .map(|value| Object::Real(f64::from(*value)));
            dict.insert(
                Name::new(&b"BBox"[..]),
                Object::Array(numbers.collect::<Vec<_>>().into()),
            );
            again = true;
        }
        // Table 359 gives an object one of the two keys: a form whose own marked content is in the tree
        // is there by that.
        let free = dict.get("StructParent").is_none() && dict.get("StructParents").is_none();
        let held = self
            .tree
            .as_ref()
            .filter(|_| free)
            .and_then(|tree| tree.object_owner(self.document, &entry.dict));
        if let (Some(_), Some(key)) = (held, entry.dict.get("StructParent")) {
            dict.insert(Name::new(&b"StructParent"[..]), key.clone());
            again = true;
        }
        if !again {
            return moved.appearance;
        }
        let form = self.put(Object::Stream(Arc::new(Stream {
            dict,
            ..moved.form.as_ref().clone()
        })));
        if let Some(element) = held {
            self.held(element, entry, form);
        }
        form
    }

    /// `element` holding `form` where it held the annotation of `entry` (§14.7.5.3).
    fn held(&mut self, element: ObjectId, entry: &Entry, form: ObjectId) {
        let place = self.document.place_of(element).0;
        let stated = self
            .changed
            .get(&place)
            .cloned()
            .unwrap_or_else(|| self.document.get(place));
        let Object::Dictionary(mut stated) = stated else {
            return;
        };
        let kids = match self.document.get_key(&stated, "K") {
            Object::Array(kids) => Object::Array(
                kids.iter()
                    .map(|kid| self.kid(kid, entry.id, form))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            // not a repair: Table 355 lets an element hold nothing, and then it is written as it is.
            _ => match stated.get("K") {
                Some(kid) => self.kid(kid, entry.id, form),
                None => return,
            },
        };
        stated.insert(Name::new(&b"K"[..]), kids);
        self.changed.insert(place, Object::Dictionary(stated));
        // The annotation goes, and what it says of its element is the form's now.
        let mut annotation = entry.dict.clone();
        annotation.remove("StructParent");
        self.changed
            .insert(entry.id, Object::Dictionary(annotation));
    }

    /// `kid`, naming `form` where it is an object reference to `annotation`.
    fn kid(&self, kid: &Object, annotation: ObjectId, form: ObjectId) -> Object {
        let Object::Dictionary(mut reference) = self.document.resolve(kid) else {
            return kid.clone();
        };
        let names = reference
            .get("Obj")
            .and_then(Object::as_reference)
            .is_some_and(|named| self.document.place_of(named).0 == annotation);
        if !names {
            return kid.clone();
        }
        reference.insert(Name::new(&b"Obj"[..]), Object::Reference(form));
        Object::Dictionary(reference)
    }
}

/// `data` as a content stream (§7.8.2); the writer packs it.
fn content(data: &[u8]) -> Object {
    let mut dict = Dictionary::new();
    if let Ok(length) = i64::try_from(data.len()) {
        dict.insert(Name::new(&b"Length"[..]), Object::Integer(length));
    }
    Object::Stream(Arc::new(Stream {
        dict,
        data: data.to_vec().into(),
        decryption_failed: false,
    }))
}

/// `document` without Annex K's `/XFA`, which states the fields a second time with what was written in
/// them, and without a form that has no field left.
fn without_the_other_form(document: Document, root: ObjectId, boxes: bool) -> Document {
    let (place, Object::Dictionary(mut catalog)) = document.place_of(root) else {
        return document;
    };
    let Some(stated) = catalog.get("AcroForm").cloned() else {
        return document;
    };
    let Object::Dictionary(mut form) = document.resolve(&stated) else {
        return document;
    };
    let none_left = !boxes
        && document
            .get_key(&form, "Fields")
            .as_array()
            .is_none_or(<[Object]>::is_empty);
    if !none_left && form.get("XFA").is_none() {
        return document;
    }
    let mut changed = Changed::new();
    if none_left {
        catalog.remove("AcroForm");
        changed.insert(place, Object::Dictionary(catalog));
    } else {
        form.remove("XFA");
        if let Some(id) = stated.as_reference() {
            changed.insert(document.place_of(id).0, Object::Dictionary(form));
        } else {
            catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
            changed.insert(place, Object::Dictionary(catalog));
        }
    }
    with(&document, changed)
}
