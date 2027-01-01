//! `optimize --what` — what takes the room in a file, before anything is done about it (ADR 11056
//! point 1).
//!
//! Five shares, and together they are the file: the **pictures** (ISO 32000-2 §8.9), the **fonts**
//! (§9.9's programs and what goes with them), the **painting** (§7.8.2's content streams, of pages,
//! forms, patterns and glyphs, and §8.7.4's shadings), the **attached files** (§7.11.4), and the
//! **rest**, which is what is left of the file: its dictionaries, its structure, its metadata, its
//! tables, and whatever no reader of it can reach. A stream counts with the bytes it is stored in,
//! since those are what the file is made of.
//!
//! Each of the first four names its largest, with the page each is on, because "pictures: 40 MB"
//! helps nobody who does not know which.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{Edits, Streams};

use crate::json::Value;
use crate::smaller::dots::{Album, Made, PictureDone, PicturePlan, STEPS, stays};
use crate::smaller::shorten::{Shortened, shorten};
use crate::smaller::{HeavyPage, size};
use crate::{Budget, Listed, Report};

/// How many of the largest of each share are named.
pub const LARGEST: usize = 10;

/// How deep one object's direct values are followed.
const MAX_DEPTH: usize = 64;

/// What something in a file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Share {
    /// Images, with their masks and thumbnails.
    Pictures,
    /// Font programs, and the tables from codes to glyphs and to characters.
    Fonts,
    /// The instructions that paint pages, forms, patterns and glyphs, and shadings.
    Painting,
    /// Embedded files.
    Attached,
}

impl Share {
    /// Every one, in the order they are said in.
    pub const ALL: [Self; 4] = [Self::Pictures, Self::Fonts, Self::Painting, Self::Attached];

    /// Its name for a person.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pictures => "pictures",
            Self::Fonts => "fonts",
            Self::Painting => "painting",
            Self::Attached => "attached files",
        }
    }

    /// Its name in the JSON report, and among a window's facts.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Attached => "attached_files",
            other => other.name(),
        }
    }
}

/// One thing in a file that takes room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weighed {
    /// Which object it is.
    pub object: u32,
    /// How many bytes it is stored in.
    pub bytes: usize,
    /// The first page it is on, counted from 1, where it is on one.
    pub page: Option<usize>,
    /// What tells it from its like: a picture's size, a font's or a file's name.
    pub what: String,
}

/// One share of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Which.
    pub share: Share,
    /// How many bytes it takes.
    pub bytes: usize,
    /// How many streams it is.
    pub count: usize,
    /// The largest of them, the largest first, at most [`LARGEST`].
    pub largest: Vec<Weighed>,
}

/// What takes the room in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weighing {
    /// How many bytes the file is.
    pub total: usize,
    /// The four shares that are streams, in [`Share::ALL`]'s order.
    pub parts: Vec<Part>,
    /// Everything else.
    pub rest: usize,
    /// Whether the painting of a page takes so much that drawing it may be worth it.
    pub may_be_heavy: bool,
    /// The pages whose painting is what is large, and what drawing them would give.
    pub heavy: Vec<HeavyPage>,
    /// The dots an inch that was asked of.
    pub dots: u16,
    /// What each setting of `--images` would make of the pictures, the least loss first; none
    /// where the file holds no picture.
    pub pictures: Vec<PicturesWeighed>,
    /// What shorter numbers would make of the paths; `None` where no number would be shorter and no
    /// page is kept from it.
    pub paths: Option<Shortened>,
}

/// What one setting would make of a file's pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturesWeighed {
    /// The setting.
    pub plan: PicturePlan,
    /// Every picture, and what would become of it.
    pub done: Vec<PictureDone>,
}

impl PicturesWeighed {
    /// How many pictures would be written smaller, and what all of them take before and after.
    #[must_use]
    pub fn totals(&self) -> (usize, usize, usize) {
        let changed = self
            .done
            .iter()
            .filter(|one| matches!(one.made, Made::Smaller { .. }))
            .count();
        let sum = |of: &dyn Fn(&PictureDone) -> usize| {
            self.done.iter().map(of).fold(0, usize::saturating_add)
        };
        (changed, sum(&|one| one.bytes), sum(&PictureDone::after))
    }

    /// The line a person reads.
    fn line(&self) -> String {
        let (changed, before, after) = self.totals();
        format!(
            "  {}\t{changed} of {} pictures\t{} becomes {}",
            self.plan.setting(),
            self.done.len(),
            size(before),
            size(after)
        )
    }

    /// The same for the JSON report.
    fn to_json(&self) -> Value {
        let (changed, before, after) = self.totals();
        Value::Object(vec![
            ("images".to_owned(), Value::text(self.plan.setting())),
            ("changed".to_owned(), Value::count(changed)),
            ("count".to_owned(), Value::count(self.done.len())),
            ("bytes_before".to_owned(), Value::count(before)),
            ("bytes_after".to_owned(), Value::count(after)),
        ])
    }
}

impl Weighing {
    /// Says beside each of the largest pictures how many dots an inch it has where it stands.
    fn say_the_dots(&mut self, pictures: &[PicturesWeighed]) {
        let Some(known) = pictures.first() else {
            return;
        };
        for part in &mut self.parts {
            if part.share != Share::Pictures {
                continue;
            }
            for one in &mut part.largest {
                let dots = known
                    .done
                    .iter()
                    .find(|done| done.object == one.object)
                    .and_then(|done| done.dots);
                if let Some(dots) = dots {
                    one.what = format!("{}, {dots} an inch", one.what);
                }
            }
        }
    }

    /// The lines a person reads.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let percent = |bytes: usize| {
            bytes
                .saturating_mul(100)
                .saturating_add(self.total / 2)
                .checked_div(self.total)
                .unwrap_or(0)
        };
        let mut lines = vec![format!("the file\t{}", size(self.total))];
        for part in &self.parts {
            lines.push(format!(
                "{}\t{}\t{} %",
                part.share.name(),
                size(part.bytes),
                percent(part.bytes)
            ));
            for one in &part.largest {
                let page = one
                    .page
                    .map_or_else(|| "no page".to_owned(), |page| format!("page {page}"));
                lines.push(format!("  {}\t{page}\t{}", size(one.bytes), one.what));
            }
        }
        lines.push(format!(
            "the rest\t{}\t{} %",
            size(self.rest),
            percent(self.rest)
        ));
        if !self.pictures.is_empty() {
            lines.push("the pictures, if they lost something (--images)".to_owned());
        }
        lines.extend(self.pictures.iter().map(PicturesWeighed::line));
        if let Some(gentlest) = self.pictures.first() {
            lines.extend(
                stays(&gentlest.done)
                    .into_iter()
                    .map(|line| format!("  {line}")),
            );
        }
        if let Some(paths) = &self.paths {
            lines.push(
                "the lines and areas, if their numbers were shortened (--paths shorten)".to_owned(),
            );
            lines.extend(paths.lines().into_iter().map(|line| format!("  {line}")));
        }
        if !self.heavy.is_empty() {
            lines.push("heavy pages, if they were drawn (--draw-heavy)".to_owned());
        }
        for page in &self.heavy {
            lines.push(format!("  {}", page.sentence(self.dots)));
        }
        lines
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("kind".to_owned(), Value::text("weighing")),
            ("bytes".to_owned(), Value::count(self.total)),
        ];
        for part in &self.parts {
            let largest = part
                .largest
                .iter()
                .map(|one| {
                    Value::Object(vec![
                        ("object".to_owned(), Value::Integer(i64::from(one.object))),
                        ("bytes".to_owned(), Value::count(one.bytes)),
                        (
                            "page".to_owned(),
                            one.page.map_or(Value::Null, Value::count),
                        ),
                        ("what".to_owned(), Value::text(&one.what)),
                    ])
                })
                .collect();
            fields.push((
                part.share.key().to_owned(),
                Value::Object(vec![
                    ("bytes".to_owned(), Value::count(part.bytes)),
                    ("count".to_owned(), Value::count(part.count)),
                    ("largest".to_owned(), Value::Array(largest)),
                ]),
            ));
        }
        fields.push((
            "rest".to_owned(),
            Value::Object(vec![("bytes".to_owned(), Value::count(self.rest))]),
        ));
        fields.push((
            "dots_per_inch".to_owned(),
            Value::Integer(i64::from(self.dots)),
        ));
        fields.push((
            "heavy_pages".to_owned(),
            Value::Array(self.heavy.iter().map(HeavyPage::to_json).collect()),
        ));
        fields.push((
            "paths".to_owned(),
            self.paths.as_ref().map_or(Value::Null, Shortened::to_json),
        ));
        fields.push((
            "pictures_by_setting".to_owned(),
            Value::Array(self.pictures.iter().map(PicturesWeighed::to_json).collect()),
        ));
        Value::Object(fields)
    }
}

/// What a weighing asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeighPlan {
    /// Which source.
    pub source: usize,
    /// The dots an inch at which the heavy pages would be drawn.
    pub dots: u16,
    /// The one setting asked about for the pictures; [`STEPS`] where none is.
    pub pictures: Option<PicturePlan>,
    /// Whether the shares are all that is wanted, without what any loss would give: what reads no page's
    /// painting, and so is there at once.
    pub shares_only: bool,
}

/// Runs the plan: everything into the report, nothing into a sink.
pub(crate) fn run(plan: WeighPlan, document: &Document, budget: &Budget, report: &mut Report) {
    if plan.shares_only {
        let mut weighing = weigh(document, Vec::new(), plan.dots);
        weighing.may_be_heavy = crate::smaller::may_be_heavy(document, budget);
        report.listed.push(Listed::Weighing(weighing));
        return;
    }
    let heavy = crate::smaller::draw(
        document,
        plan.dots,
        Streams::DEFAULT,
        budget,
        &Edits::new(),
        BTreeSet::new(),
    );
    let album = Album::of(document, Streams::DEFAULT);
    let pictures = if album.is_empty() {
        Vec::new()
    } else {
        let plans = plan
            .pictures
            .map_or_else(|| STEPS.to_vec(), |one| vec![one]);
        let weighed = album.weigh(&plans);
        plans
            .into_iter()
            .zip(weighed)
            .map(|(plan, done)| PicturesWeighed { plan, done })
            .collect()
    };
    let mut weighing = weigh(document, heavy.pages, plan.dots);
    weighing.say_the_dots(&pictures);
    weighing.pictures = pictures;
    let paths = shorten(document, Streams::DEFAULT, budget, &Edits::new()).said;
    weighing.paths = Some(paths).filter(|paths| paths.numbers > 0 || !paths.kept.is_empty());
    report.listed.push(Listed::Weighing(weighing));
}

/// Weighs a document. `heavy` is what drawing its heavy pages at `dots` an inch would give.
fn weigh(document: &Document, heavy: Vec<HeavyPage>, dots: u16) -> Weighing {
    let roles = Roles::of(document);
    let on_page = first_pages(document);
    let mut held: BTreeMap<Share, Vec<Weighed>> = BTreeMap::new();
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let object = document.get(id);
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let Some((share, what)) = roles.role(document, id, &stream.dict) else {
            continue;
        };
        held.entry(share).or_default().push(Weighed {
            object: number,
            bytes: stream.data.len(),
            page: on_page.get(&id).copied(),
            what,
        });
    }
    let total = document.bytes().len();
    let mut rest = total;
    let parts = Share::ALL
        .into_iter()
        .map(|share| {
            // not a repair: a file without pictures has none.
            let mut all = held.remove(&share).unwrap_or_default();
            all.sort_by_key(|one| (std::cmp::Reverse(one.bytes), one.object));
            let bytes = all
                .iter()
                .map(|one| one.bytes)
                .fold(0, usize::saturating_add);
            rest = rest.saturating_sub(bytes);
            let count = all.len();
            all.truncate(LARGEST);
            Part {
                share,
                bytes,
                count,
                largest: all,
            }
        })
        .collect();
    Weighing {
        total,
        parts,
        rest,
        may_be_heavy: !heavy.is_empty(),
        heavy,
        dots,
        pictures: Vec::new(),
        paths: None,
    }
}

/// What a stream is for, where what names it decides that rather than what it says of itself.
#[derive(Debug, Default)]
struct Roles {
    /// The streams a font names, with the font's name.
    fonts: BTreeMap<ObjectId, String>,
    /// The streams a file specification names, with the file's name.
    files: BTreeMap<ObjectId, String>,
    /// The parts of pages' contents.
    contents: BTreeSet<ObjectId>,
}

impl Roles {
    /// Reads every object of the document for the names it gives others.
    fn of(document: &Document) -> Self {
        let mut roles = Self::default();
        for number in document.xref().object_numbers() {
            let object = document.get(document.defined_id(number));
            roles.look(document, &object, 0);
        }
        roles
    }

    /// Reads one value, and what is written in it.
    fn look(&mut self, document: &Document, value: &Object, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        let next = depth.saturating_add(1);
        let dict = match value {
            Object::Array(items) => {
                for item in items.iter() {
                    self.look(document, item, next);
                }
                return;
            }
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return,
        };
        self.names_of(document, dict);
        for (_, entry) in dict.iter() {
            self.look(document, entry, next);
        }
    }

    /// The streams one dictionary gives a role by the key it names them under.
    fn names_of(&mut self, document: &Document, dict: &Dictionary) {
        let place = |value: &Object| value.as_reference().map(|id| document.place_of(id).0);
        let text = |keys: &[&str]| {
            keys.iter()
                .find_map(|key| match document.get_key(dict, key) {
                    Object::Name(name) => {
                        Some(String::from_utf8_lossy(name.as_bytes()).into_owned())
                    }
                    Object::String(text) => Some(pdf_syntax::text_string(&text)),
                    _ => None,
                })
                .unwrap_or_default()
        };
        // Table 120's three programs and its /CIDSet; Tables 109, 115 and 119's streams.
        for key in [
            "FontFile",
            "FontFile2",
            "FontFile3",
            "CIDSet",
            "ToUnicode",
            "CIDToGIDMap",
        ] {
            if let Some(id) = dict.get(key).and_then(place) {
                self.fonts.insert(id, text(&["FontName", "BaseFont"]));
            }
        }
        let is = |key: &str, name: &[u8]| {
            document.get_key(dict, key).as_name().map(Name::as_bytes) == Some(name)
        };
        if is("Type", b"Font")
            && let Some(id) = dict.get("Encoding").and_then(place)
        {
            self.fonts.insert(id, text(&["BaseFont"]));
        }
        if is("Type", b"Page")
            && let Some(stated) = dict.get("Contents")
        {
            self.contents.extend(place(stated));
            if let Some(parts) = document.resolve(stated).as_array() {
                self.contents.extend(parts.iter().filter_map(place));
            }
        }
        if let Some(files) = document.get_key(dict, "EF").as_dict() {
            for (_, file) in files.iter() {
                if let Some(id) = place(file) {
                    self.files.insert(id, text(&["UF", "F"]));
                }
            }
        }
    }

    /// Which share a stream belongs to, and what tells it from its like.
    fn role(
        &self,
        document: &Document,
        id: ObjectId,
        dict: &Dictionary,
    ) -> Option<(Share, String)> {
        if let Some(name) = self.files.get(&id) {
            return Some((Share::Attached, name.clone()));
        }
        if let Some(name) = self.fonts.get(&id) {
            return Some((Share::Fonts, name.clone()));
        }
        if self.contents.contains(&id) {
            return Some((Share::Painting, "the page's own instructions".to_owned()));
        }
        let name = |key: &str| {
            document
                .get_key(dict, key)
                .as_name()
                .map(|name| name.as_bytes().to_vec())
        };
        match name("Subtype").as_deref() {
            Some(b"Image") => {
                let side = |key: &str| document.integer_key(dict, key).unwrap_or(0);
                return Some((
                    Share::Pictures,
                    format!("{} x {} dots", side("Width"), side("Height")),
                ));
            }
            Some(b"Form") => {
                return Some((Share::Painting, "a form placed on a page".to_owned()));
            }
            _ => {}
        }
        if name("Type").as_deref() == Some(b"EmbeddedFile") {
            return Some((Share::Attached, String::new()));
        }
        if name("Type").as_deref() == Some(b"CMap") {
            return Some((Share::Fonts, String::new()));
        }
        if dict.get("PatternType").is_some() {
            return Some((Share::Painting, "a pattern".to_owned()));
        }
        dict.get("ShadingType")
            .is_some()
            .then(|| (Share::Painting, "a shading".to_owned()))
    }
}

/// The first page each object is on: what a page's dictionary reaches without going up the page
/// tree or the structure tree, or over to another page.
fn first_pages(document: &Document) -> BTreeMap<ObjectId, usize> {
    let mut first = BTreeMap::new();
    let pages = Pages::new(document);
    for (index, page) in pages.every().iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let mut walk = Walk {
            document,
            page: index.saturating_add(1),
            first: &mut first,
            waiting: Vec::new(),
        };
        walk.entries(&page.dict, 0);
        walk.entries(&page.resources, 0);
        while let Some(id) = walk.waiting.pop() {
            let value = document.get(id);
            walk.value(&value, 0);
        }
    }
    first
}

/// The walk from one page.
struct Walk<'a> {
    /// The document.
    document: &'a Document,
    /// The page, counted from 1.
    page: usize,
    /// What has been reached, by this page or one before.
    first: &'a mut BTreeMap<ObjectId, usize>,
    /// The objects reached and not looked into yet.
    waiting: Vec<ObjectId>,
}

impl Walk<'_> {
    /// The entries of one dictionary.
    fn entries(&mut self, dict: &Dictionary, depth: usize) {
        for (key, value) in dict.iter() {
            let leads_away = matches!(
                key.as_bytes(),
                b"Parent" | b"P" | b"Pg" | b"Dest" | b"A" | b"AA" | b"StructParent" | b"B"
            );
            if !leads_away {
                self.value(value, depth);
            }
        }
    }

    /// One value.
    fn value(&mut self, value: &Object, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        let next = depth.saturating_add(1);
        match value {
            Object::Reference(id) => {
                let id = self.document.place_of(*id).0;
                if let std::collections::btree_map::Entry::Vacant(place) = self.first.entry(id) {
                    place.insert(self.page);
                    self.waiting.push(id);
                }
            }
            Object::Array(items) => {
                for item in items.iter() {
                    self.value(item, next);
                }
            }
            Object::Dictionary(dict) => self.entries(dict, next),
            Object::Stream(stream) => self.entries(&stream.dict, next),
            _ => {}
        }
    }
}
