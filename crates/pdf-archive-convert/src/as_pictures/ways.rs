//! The ways through a document written as pictures: its bookmarks, its page labels and its links,
//! written again for the new pages (ADR 11590).
//!
//! A picture of a page is still that page, in its place in the same order, so what only *names* a
//! page, or a place outside the file, is as true of the new file as it was of the source: a bookmark
//! (ISO 32000-2 §12.3.3), a page's label (§12.4.2), a link's destination or address (§12.5.6.5).
//! Each is read by this reader and written anew, never copied, so nothing of what kept the source
//! out of an archive comes with it.
//!
//! What a link or a bookmark still says here is one of four things: a page of this file, a web
//! address, a place in another file, and the four page turns §12.6.4.12 names. ISO 19005-2 section
//! 6.5.1 and ISO 19005-4 section 6.6.1 permit all four. Anything else it did, a script, a
//! layer switched, a file played, has nothing here to act on: the entry is left out and counted, as
//! is one whose page the file does not hold. A bookmark that leads nowhere and heads others that
//! do is kept as their heading.
//!
//! The coordinates are the new page's: a picture's page is the source's as the window shows it,
//! turned and cropped, with the lower left corner at the origin
//! ([`pdf_model::content::page_transform`]).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::action::{Action, Sharing, TargetRoot};
use pdf_model::content::page_transform;
use pdf_model::destination::{Destination, View};
use pdf_model::link::Link;
use pdf_model::outline::{Item, Outline};
use pdf_model::page::Page;
use pdf_model::page_label::PageLabels;
use pdf_model::view::{ViewState, annotation_interacts};
use pdf_render::{Point, Transform};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::text_string::encode_text_string;

use super::super::attach::NO_SPARE_OBJECT;
use super::super::prepare::Spare;
use super::dictionary;

/// The most links one file of pictures is given: as many as a page of a real document has been seen
/// to hold, eight times over. The rest are left out and counted.
const MOST_LINKS: usize = 1 << 18;

/// Table 167's Print flag, which ISO 19005 asks of every annotation.
const PRINT: i64 = 4;

/// What was carried of a document's ways, and what was not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ways {
    /// The links written.
    pub links: usize,
    /// The links left out, because what they did or where they led is not in the new file.
    pub links_left_out: usize,
    /// The bookmarks written.
    pub bookmarks: usize,
    /// How many of [`Self::bookmarks`] lead nowhere and stand as the heading of others.
    pub headings: usize,
    /// The bookmarks left out.
    pub bookmarks_left_out: usize,
    /// Whether the source labels its pages, and the new pages therefore too.
    pub labels: bool,
}

impl Ways {
    /// What was carried, as one sentence, or the empty string where the source has none of it.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut said = Vec::new();
        if self.bookmarks > 0 || self.bookmarks_left_out > 0 {
            let mut line = format!("{} bookmark(s) are kept", self.bookmarks);
            // Writing into a `String` cannot fail.
            if self.headings > 0 {
                let _ = write!(
                    line,
                    ", {} of them only as the heading of others",
                    self.headings
                );
            }
            if self.bookmarks_left_out > 0 {
                let _ = write!(
                    line,
                    " and {} that lead nowhere in this file are left out",
                    self.bookmarks_left_out
                );
            }
            said.push(line);
        }
        if self.links > 0 || self.links_left_out > 0 {
            let mut line = format!("{} link(s) are kept", self.links);
            if self.links_left_out > 0 {
                let _ = write!(
                    line,
                    " and {} whose page or action is not in this file are left out",
                    self.links_left_out
                );
            }
            said.push(line);
        }
        if self.labels {
            said.push("the page labels are kept".to_owned());
        }
        said.join("; ")
    }
}

/// Where the source's pages stand in the new file.
struct Places<'a> {
    source: &'a Document,
    /// Every page object's place among the source's pages.
    indices: BTreeMap<ObjectId, usize>,
    /// The new page of each place, and what takes the source's page's space into it.
    pages: BTreeMap<usize, (ObjectId, Transform)>,
}

impl Places<'_> {
    /// `destination` as an array on its new page (§12.3.2.2), or `None` where the new file does not
    /// hold that page.
    fn destination(&self, destination: Destination) -> Option<Object> {
        let at = destination.page_index_with(self.source, &self.indices)?;
        let (page, onto) = self.pages.get(&at)?;
        let mut out = vec![Object::Reference(*page)];
        out.extend(view(destination.view, *onto));
        Some(Object::Array(out.into()))
    }

    /// What `destination` or `actions` still does in the new file, as the entry that states it.
    fn led_to(
        &self,
        destination: Option<Destination>,
        actions: &[Action],
        is_a_link: bool,
    ) -> Option<(&'static str, Object)> {
        if let Some(there) = destination.and_then(|there| self.destination(there)) {
            return Some(("Dest", there));
        }
        actions
            .iter()
            .find_map(|action| self.action(action, is_a_link))
            .map(|action| ("A", Object::Dictionary(action)))
    }

    /// `action` as a dictionary, where the new file can still perform it.
    fn action(&self, action: &Action, is_a_link: bool) -> Option<Dictionary> {
        match action {
            Action::GoTo(there) => Some(dictionary([
                ("S", name("GoTo")),
                ("D", self.destination(*there)?),
            ])),
            Action::Uri(address) if !address.uri.is_empty() => {
                let mut out = dictionary([
                    ("S", name("URI")),
                    ("URI", Object::String(address.uri.as_bytes().into())),
                ]);
                if address.is_map && is_a_link {
                    out.insert(Name::new(&b"IsMap"[..]), Object::Boolean(true));
                }
                Some(out)
            }
            Action::GoToR(elsewhere) => {
                let mut file = dictionary([("Type", name("Filespec"))]);
                match &elsewhere.file {
                    TargetRoot::File(path) if !path.is_empty() => {
                        file.insert(
                            Name::new(&b"F"[..]),
                            Object::String(encode_text_string(path).into()),
                        );
                        file.insert(
                            Name::new(&b"UF"[..]),
                            Object::String(encode_text_string(path).into()),
                        );
                    }
                    TargetRoot::Url { url, .. } => {
                        file.insert(Name::new(&b"FS"[..]), name("URL"));
                        file.insert(Name::new(&b"F"[..]), Object::String(url.as_bytes().into()));
                    }
                    TargetRoot::File(_) | TargetRoot::ForbiddenUrl(_) => return None,
                }
                Some(dictionary([
                    ("S", name("GoToR")),
                    ("F", Object::Dictionary(file)),
                    ("D", self.elsewhere(&elsewhere.destination)?),
                ]))
            }
            Action::Named(turn) => Some(dictionary([
                ("S", name("Named")),
                ("N", name(turn_of(*turn))),
            ])),
            _ => None,
        }
    }

    /// Table 203's `/D`: a destination's name in the other file, or a page number and its view. The
    /// other file is untouched, so its coordinates are too.
    fn elsewhere(&self, stated: &Object) -> Option<Object> {
        match self.source.resolve(stated) {
            named @ (Object::Name(_) | Object::String(_)) => Some(named),
            Object::Array(parts) => {
                let parts: Option<Vec<Object>> = parts
                    .iter()
                    .map(|part| match self.source.resolve(part) {
                        plain @ (Object::Integer(_)
                        | Object::Real(_)
                        | Object::Name(_)
                        | Object::Null) => Some(plain),
                        _ => None,
                    })
                    .collect();
                parts
                    .filter(|parts| matches!(parts.first(), Some(Object::Integer(_))))
                    .map(|parts| Object::Array(parts.into()))
            }
            _ => None,
        }
    }
}

/// §12.6.4.12's name of `turn`.
const fn turn_of(turn: pdf_model::action::Named) -> &'static str {
    use pdf_model::action::Named;
    match turn {
        Named::NextPage => "NextPage",
        Named::PrevPage => "PrevPage",
        Named::FirstPage => "FirstPage",
        Named::LastPage => "LastPage",
    }
}

/// The name `text`.
fn name(text: &str) -> Object {
    Object::Name(Name::new(text.as_bytes()))
}

/// A number of a new page's space.
fn number(value: f32) -> Object {
    Object::Real(f64::from(value))
}

/// `view` in the new page's space (Table 149), its keyword and its parameters.
///
/// The map is a quarter turn, a translation and a scale, so each new coordinate depends on one of the
/// source's: where that one is null, "unchanged", so is the new one. A line across the page is a line
/// down it once the page is turned, and `FitH` becomes `FitV` with it.
fn view(view: View, onto: Transform) -> Vec<Object> {
    let turned = onto.a == 0.0;
    let across = |left: Option<f32>, top: Option<f32>| {
        let to = onto.apply(Point::new(left.unwrap_or(0.0), top.unwrap_or(0.0)));
        let (x, y) = if turned { (top, left) } else { (left, top) };
        (x.map(|_| to.x), y.map(|_| to.y))
    };
    let or_null = |value: Option<f32>| value.map_or(Object::Null, number);
    let line = |keywords: [&str; 2], left: Option<f32>, top: Option<f32>| {
        let (x, y) = across(left, top);
        // A line with no place at all is where the reader already is, in the source's own keyword.
        let vertical = if x.is_none() && y.is_none() {
            top.is_none() && left.is_some()
        } else {
            x.is_some()
        };
        let [horizontally, vertically] = keywords;
        vec![
            name(if vertical { vertically } else { horizontally }),
            or_null(x.or(y)),
        ]
    };
    match view {
        View::Xyz { left, top, zoom } => {
            let (x, y) = across(left, top);
            vec![name("XYZ"), or_null(x), or_null(y), or_null(zoom)]
        }
        View::Fit => vec![name("Fit")],
        View::FitB => vec![name("FitB")],
        View::FitH { top } => line(["FitH", "FitV"], None, top),
        View::FitV { left: Some(left) } => line(["FitH", "FitV"], Some(left), None),
        View::FitBH { top } => line(["FitBH", "FitBV"], None, top),
        View::FitBV { left: Some(left) } => line(["FitBH", "FitBV"], Some(left), None),
        View::FitV { left: None } => vec![name("FitV"), Object::Null],
        View::FitBV { left: None } => vec![name("FitBV"), Object::Null],
        View::FitR { rect } => {
            let mut out = vec![name("FitR")];
            out.extend(mapped(rect, onto).map(number));
            out
        }
    }
}

/// `rect` in the new page's space, its corners in order (§7.9.5).
fn mapped([left, bottom, right, top]: [f32; 4], onto: Transform) -> [f32; 4] {
    let one = onto.apply(Point::new(left, bottom));
    let other = onto.apply(Point::new(right, top));
    [
        one.x.min(other.x),
        one.y.min(other.y),
        one.x.max(other.x),
        one.y.max(other.y),
    ]
}

/// One level of the new outline, as its parent names it (Tables 150 and 151).
struct Level {
    first: ObjectId,
    last: ObjectId,
    /// How many items show while the parent is open: these, and what the open ones among them show.
    visible: i64,
    /// Whether one of them is open.
    open: bool,
}

/// The new file's objects a walk of the source's links and bookmarks writes.
struct Writer<'a> {
    places: Places<'a>,
    file: &'a Document,
    spare: &'a mut Spare,
    written: &'a mut BTreeMap<ObjectId, Object>,
    /// Each action written once: ten thousand links may share one address of a megabyte (ADR 10606).
    actions: BTreeMap<String, ObjectId>,
    ways: Ways,
}

impl Writer<'_> {
    fn take(&mut self) -> Result<ObjectId, String> {
        self.spare
            .take(self.file)
            .ok_or_else(|| NO_SPARE_OBJECT.to_owned())
    }

    /// `object`, written once however many links hold it.
    fn once(&mut self, object: Object) -> Result<Object, String> {
        let key = format!("{object:?}");
        if let Some(&at) = self.actions.get(&key) {
            return Ok(Object::Reference(at));
        }
        let at = self.take()?;
        self.written.insert(at, object);
        self.actions.insert(key, at);
        Ok(Object::Reference(at))
    }

    /// The links of the source's page `page`, on the new page `at`.
    fn links(&mut self, page: &Page, at: usize, view: &ViewState) -> Result<(), String> {
        let source = self.places.source;
        let Some(&(new, onto)) = self.places.pages.get(&at) else {
            return Ok(());
        };
        let mut sharing = Sharing::default();
        let mut annots = Vec::new();
        for area in pdf_model::link::areas(source, page) {
            let Some(id) = area.id else {
                continue;
            };
            // What the window neither showed nor let anyone press is no way through the document.
            if !annotation_interacts(source, id, view) {
                continue;
            }
            match pdf_model::link::of(source, id, &mut sharing) {
                Some(link) => annots.extend(self.link(&link, onto)?),
                None => self.ways.links_left_out = self.ways.links_left_out.saturating_add(1),
            }
        }
        for link in pdf_model::link::links(source, &without_named_annotations(source, page)) {
            annots.extend(self.link(&link, onto)?);
        }
        if !annots.is_empty()
            && let Some(Object::Dictionary(dict)) = self.written.get_mut(&new)
        {
            dict.insert(Name::new(&b"Annots"[..]), Object::Array(annots.into()));
        }
        Ok(())
    }

    /// `link` as an annotation of the new page, or `None`, counted, where it leads nowhere there.
    fn link(&mut self, link: &Link, onto: Transform) -> Result<Option<Object>, String> {
        let led = self.places.led_to(link.destination, &link.actions, true);
        let Some((key, value)) = led.filter(|_| self.ways.links < MOST_LINKS) else {
            self.ways.links_left_out = self.ways.links_left_out.saturating_add(1);
            return Ok(None);
        };
        let value = if key == "A" { self.once(value)? } else { value };
        // The picture holds the border the window drew, so the annotation draws none (Table 166).
        let mut dict = dictionary([
            ("Type", name("Annot")),
            ("Subtype", name("Link")),
            (
                "Rect",
                Object::Array(mapped(link.rect, onto).map(number).to_vec().into()),
            ),
            ("F", Object::Integer(PRINT)),
            ("Border", Object::Array(vec![Object::Integer(0); 3].into())),
            (key, value),
        ]);
        let quads: Vec<Object> = link
            .region
            .iter()
            .flat_map(|quad| quad.as_chunks::<2>().0)
            .flat_map(|&[x, y]| {
                let to = onto.apply(Point::new(x, y));
                [number(to.x), number(to.y)]
            })
            .collect();
        dict.insert(Name::new(&b"QuadPoints"[..]), Object::Array(quads.into()));
        let at = self.take()?;
        self.written.insert(at, Object::Dictionary(dict));
        self.ways.links = self.ways.links.saturating_add(1);
        Ok(Some(Object::Reference(at)))
    }

    /// `items` under `parent` as §12.3.3's linked list. `None` where none is kept.
    fn bookmarks(&mut self, items: &[Item], parent: ObjectId) -> Result<Option<Level>, String> {
        let mut kept: Vec<(ObjectId, Dictionary)> = Vec::new();
        let mut open = false;
        let mut visible = 0_i64;
        for item in items {
            let at = self.take()?;
            let below = self.bookmarks(&item.children, at)?;
            let source = self.places.source;
            let actions = match source.get(item.id).as_dict().and_then(|dict| dict.get("A")) {
                Some(entry) => pdf_model::action::read(source, entry),
                None => Vec::new(),
            };
            let led = self.places.led_to(item.destination, &actions, false);
            if led.is_none() && below.is_none() {
                self.ways.bookmarks_left_out = self.ways.bookmarks_left_out.saturating_add(1);
                continue;
            }
            self.ways.bookmarks = self.ways.bookmarks.saturating_add(1);
            let mut dict = dictionary([
                (
                    "Title",
                    Object::String(encode_text_string(&item.title).into()),
                ),
                ("Parent", Object::Reference(parent)),
            ]);
            match led {
                Some((key, value)) => {
                    let value = if key == "A" { self.once(value)? } else { value };
                    dict.insert(Name::new(key.as_bytes()), value);
                }
                None => self.ways.headings = self.ways.headings.saturating_add(1),
            }
            if item.colour.iter().any(|&part| part > 0.0) {
                dict.insert(
                    Name::new(&b"C"[..]),
                    Object::Array(item.colour.map(number).to_vec().into()),
                );
            }
            let flags = i64::from(item.italic) | (i64::from(item.bold) << 1);
            if flags != 0 {
                dict.insert(Name::new(&b"F"[..]), Object::Integer(flags));
            }
            visible = visible.saturating_add(1);
            if let Some(below) = below {
                dict.insert(Name::new(&b"First"[..]), Object::Reference(below.first));
                dict.insert(Name::new(&b"Last"[..]), Object::Reference(below.last));
                let count = if item.open {
                    open = true;
                    visible = visible.saturating_add(below.visible);
                    below.visible
                } else {
                    below.visible.saturating_neg()
                };
                dict.insert(Name::new(&b"Count"[..]), Object::Integer(count));
            }
            if let Some((before, previous)) = kept.last_mut() {
                previous.insert(Name::new(&b"Next"[..]), Object::Reference(at));
                dict.insert(Name::new(&b"Prev"[..]), Object::Reference(*before));
            }
            kept.push((at, dict));
        }
        let level = kept.first().zip(kept.last()).map(|(first, last)| Level {
            first: first.0,
            last: last.0,
            visible,
            open,
        });
        for (at, dict) in kept {
            self.written.insert(at, Object::Dictionary(dict));
        }
        Ok(level)
    }
}

/// `page` with only the annotations it states in place, the ones no object number names.
fn without_named_annotations(source: &Document, page: &Page) -> Page {
    let mut own = page.clone();
    let annots = pdf_model::page_annots(source, &page.dict);
    let in_place: Vec<Object> = annots
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter(|annotation| annotation.as_reference().is_none())
        .cloned()
        .collect();
    own.dict
        .insert(Name::new(&b"Annots"[..]), Object::Array(in_place.into()));
    own
}

/// §12.4.2's number tree for the new pages, `from` each one's place in the source: a range begins
/// where a page's label does not follow from the one before it. `None` where the source labels none.
fn labels(source: &Document, from: &[usize]) -> Option<Object> {
    let stated = PageLabels::read(source);
    if stated.is_empty() {
        return None;
    }
    let mut nums = Vec::new();
    let mut before: Option<(Option<&'static [u8]>, String, u64)> = None;
    for (new, &index) in from.iter().enumerate() {
        // A page before the first range has no label of its own: §12.4.2 asks a range at page 0, so
        // it is given the default, its number.
        let (style, prefix, start) = stated.entry(index).map_or_else(
            || {
                let plain = u64::try_from(index).unwrap_or(u64::MAX);
                (Some(&b"D"[..]), String::new(), plain.saturating_add(1))
            },
            |entry| (entry.style, entry.prefix, entry.start),
        );
        let follows = before.as_ref().is_some_and(|(last, held, number)| {
            *last == style && *held == prefix && number.saturating_add(1) == start
        });
        if !follows {
            let mut range = Dictionary::new();
            if let Some(style) = style {
                range.insert(Name::new(&b"S"[..]), Object::Name(Name::new(style)));
            }
            if !prefix.is_empty() {
                range.insert(
                    Name::new(&b"P"[..]),
                    Object::String(encode_text_string(&prefix).into()),
                );
            }
            if start != 1 {
                range.insert(
                    Name::new(&b"St"[..]),
                    Object::Integer(i64::try_from(start).unwrap_or(i64::MAX)),
                );
            }
            nums.push(Object::Integer(i64::try_from(new).unwrap_or(i64::MAX)));
            nums.push(Object::Dictionary(range));
        }
        before = Some((style, prefix, start));
    }
    Some(Object::Dictionary(dictionary([(
        "Nums",
        Object::Array(nums.into()),
    )])))
}

/// Writes the source's bookmarks, labels and links for the new pages `kids`, each the source's page
/// at the place `from` names, into `written` and the new file's `catalog`.
///
/// # Errors
///
/// That the new file has no object number left.
pub(super) fn carry(
    source: &Document,
    (kids, from): (&[ObjectId], &[usize]),
    (file, spare): (&Document, &mut Spare),
    written: &mut BTreeMap<ObjectId, Object>,
    catalog: &mut Dictionary,
) -> Result<Ways, String> {
    let pages = Pages::new(source);
    let every = pages.every();
    let held: Vec<(usize, ObjectId, &Page)> = kids
        .iter()
        .zip(from)
        .filter_map(|(&kid, &index)| Some((index, kid, every.get(index)?.as_ref()?)))
        .collect();
    let mut writer = Writer {
        places: Places {
            source,
            indices: pages.indices(),
            pages: held
                .iter()
                .map(|&(index, kid, page)| (index, (kid, page_transform(page))))
                .collect(),
        },
        file,
        spare,
        written,
        actions: BTreeMap::new(),
        ways: Ways::default(),
    };
    let view = ViewState::of(source);
    for &(index, _, page) in &held {
        writer.links(page, index, &view)?;
    }
    let outline = Outline::read(source, &pages);
    if !outline.items.is_empty() {
        let root = writer.take()?;
        if let Some(level) = writer.bookmarks(&outline.items, root)? {
            let mut dict = dictionary([
                ("Type", name("Outlines")),
                ("First", Object::Reference(level.first)),
                ("Last", Object::Reference(level.last)),
            ]);
            // Table 150 asks for the total only where an item is open.
            if level.open {
                dict.insert(Name::new(&b"Count"[..]), Object::Integer(level.visible));
            }
            writer.written.insert(root, Object::Dictionary(dict));
            catalog.insert(Name::new(&b"Outlines"[..]), Object::Reference(root));
        }
    }
    if let Some(labels) = labels(source, from) {
        catalog.insert(Name::new(&b"PageLabels"[..]), labels);
        writer.ways.labels = true;
    }
    Ok(writer.ways)
}
