//! One page weighed, drawn, compared, and put together again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::content::{FontCache, Interpretation, interpret_with_fonts, page_transform};
use pdf_model::view::ViewState;
use pdf_model::{Page, Pages};
use pdf_render::{Medium, Raster, Rasterizer, TargetSpec, Transform};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Edits, Streams, flate_encode};
use pdf_syntax::{Document, Lexer, Token};
use render_cpu::CpuRasterizer;

use super::painting::{Forms, Kind, Painting, read};
use super::picture::{Picture, pack};
use super::programs::{
    Letters, Matrix, Run, all_from_the_first, drawn, inverse, letters, prelude, remaining, runs,
    then,
};
use super::{Drawn, HEAVY, MOST_DIFFERENCE, MOST_OF_THE_PAINT};
use crate::Budget;

/// The most runs of one page that become pictures of their own, the heaviest first. Each is drawn
/// by itself, so a page of ten thousand short runs between its letters is not taken run by run.
const MOST_RUNS: usize = 64;

/// The least a run takes, packed, to be drawn by itself. A picture's own dictionaries and its
/// place on the page take a few hundred bytes.
const LEAST_RUN: usize = 4096;

/// The deflate level where the caller has the file's streams carried as they are: the serializer's
/// own default.
const LEVEL: u32 = 9;

/// How deep the letters of a form within a form are followed.
const MAX_FORM_DEPTH: usize = 8;

/// The objects that hold a page's painting: its `/Contents`, one stream or several.
pub(super) fn streams_of(document: &Document, page: &Page) -> BTreeSet<ObjectId> {
    let Some(stated) = page.dict.get("Contents") else {
        return BTreeSet::new();
    };
    let place = |value: &Object| value.as_reference().map(|id| document.place_of(id).0);
    match document.resolve(stated).as_array() {
        Some(parts) => parts.iter().filter_map(place).collect(),
        None => place(stated).into_iter().collect(),
    }
}

/// What became of one heavy page.
pub(super) struct Done {
    /// How many instructions it is painted with.
    pub(super) instructions: usize,
    /// What its painting takes.
    pub(super) before: usize,
    /// What it takes drawn.
    pub(super) after: Option<usize>,
    /// How it was drawn, or why not.
    pub(super) outcome: Result<Drawn, String>,
    /// What to write, where it was drawn.
    pub(super) written: Option<Written>,
}

/// A drawn page as it goes into the file.
pub(super) struct Written {
    /// The entries of the page's dictionary that change.
    pub(super) entries: Vec<(Name, Object)>,
    /// The objects they name.
    pub(super) objects: Edits,
}

/// What every page of a document is drawn with.
pub(super) struct Desk<'a> {
    /// The document.
    document: &'a Document,
    /// Dots an inch.
    dots: u16,
    /// The deflate level.
    level: u32,
    /// The ceilings.
    budget: &'a Budget,
    /// The state a page is drawn in: the document's own.
    view: ViewState,
    /// The fonts, read once.
    fonts: FontCache,
    /// The forms, read once.
    forms: Forms,
    /// How many pages each content stream belongs to.
    shared: BTreeMap<ObjectId, usize>,
    /// How many pages' resources name each `XObject`, counted when first asked.
    placed: Option<BTreeMap<ObjectId, usize>>,
    /// The last object number given out.
    last: u32,
    /// Whether the document has a structure tree (§14.7.2).
    tagged: bool,
}

/// One way a page could be written, before it is known to look the same.
struct Candidate {
    /// How the page is drawn in it.
    how: Drawn,
    /// Its content.
    content: Vec<u8>,
    /// Its pictures, each by the name the content gives it.
    pictures: Vec<(Vec<u8>, Picture)>,
    /// The forms that hold the letters of the page's own forms.
    letters: Vec<(Vec<u8>, Object)>,
    /// The parameter dictionary the pictures are placed under, where one is needed.
    plain: Option<Vec<u8>>,
    /// The whole of it, packed.
    weight: usize,
}

/// A page read, with what every way of drawing it needs.
struct Sheet<'p> {
    /// The page.
    page: &'p Page,
    /// Its content, decoded.
    content: Vec<u8>,
    /// That content as what it paints.
    painting: Painting,
    /// From default user space to dots (§8.3.2.3).
    to_dots: Matrix,
    /// What its painting takes, packed.
    before: usize,
    /// What of that is not paths.
    rest: usize,
    /// How it looks.
    looks: Raster,
}

impl Sheet<'_> {
    /// Whether a page of this weight takes little enough of what its paths took.
    fn is_worth(&self, weight: usize) -> bool {
        let paths = self.before.saturating_sub(self.rest);
        let drawn = weight.saturating_sub(self.rest);
        drawn.saturating_mul(MOST_OF_THE_PAINT) < paths
    }
}

impl<'a> Desk<'a> {
    /// Everything needed, with no page read yet.
    pub(super) fn new(
        document: &'a Document,
        dots: u16,
        streams: Streams,
        budget: &'a Budget,
        shared: BTreeMap<ObjectId, usize>,
    ) -> Self {
        let highest = document.xref().object_numbers().max().unwrap_or(0);
        let size = document
            .trailer()
            .get("Size")
            .and_then(Object::as_integer)
            .and_then(|size| u32::try_from(size).ok())
            .unwrap_or(0);
        let tagged = document
            .trailer()
            .get("Root")
            .map(|root| document.resolve(root))
            .and_then(|root| {
                let tree = document.get_key(root.as_dict()?, "StructTreeRoot");
                Some(tree.as_dict().is_some())
            })
            .unwrap_or(false);
        Self {
            document,
            dots,
            level: match streams {
                Streams::Recompress { level } => level,
                Streams::Carry => LEVEL,
            },
            budget,
            view: budget.view_for(&ViewState::of(document)).into_owned(),
            fonts: FontCache::new(),
            forms: Forms::default(),
            shared,
            placed: None,
            last: highest.max(size),
            tagged,
        }
    }

    /// Weighs one page and draws it where that is worth it; `None` for a page that is not heavy.
    pub(super) fn page(&mut self, page: &Page) -> Option<Done> {
        let streams = streams_of(self.document, page);
        let stored: usize = streams
            .iter()
            .chain(self.forms_named(page).iter())
            .map(|id| stored(self.document, *id))
            .fold(0, usize::saturating_add);
        // Packing again only takes away, so a page that takes less as it is stored is not heavy.
        if stored < HEAVY {
            return None;
        }
        let (content, issues) = page.content_with_report(self.document);
        let painting = read(self.document, &content, &page.resources, &mut self.forms);
        let placed: BTreeSet<ObjectId> = painting.forms.values().copied().collect();
        let mut forms = 0usize;
        for id in placed {
            if self.pages_placing(id) <= 1 {
                forms = forms.saturating_add(self.form_weight(id));
            }
        }
        let whole = Run {
            first: 0,
            end: painting.items.len(),
        };
        let before = self.packed(&content).saturating_add(forms);
        let rest = self.packed(&remaining(
            &content,
            &painting.all_free(),
            &[(whole, Vec::new())],
        ));
        if before.saturating_sub(rest) < HEAVY {
            return None;
        }
        let stays = |why: String, after: Option<usize>| {
            Some(Done {
                instructions: painting.instructions,
                before,
                after,
                outcome: Err(why),
                written: None,
            })
        };
        if !issues.is_empty() {
            return stays("part of its content cannot be read".to_owned(), None);
        }
        if page.id.is_none() {
            return stays("the page is no object of its own".to_owned(), None);
        }
        if streams
            .iter()
            .any(|id| self.shared.get(id).is_some_and(|uses| *uses > 1))
        {
            return stays(
                "another page is painted with the same instructions".to_owned(),
                None,
            );
        }
        if let Some(press) = self.press() {
            return stays(press, None);
        }
        let mut bare = page.clone();
        bare.dict.remove("Annots");
        let (looks, target, missing) = match self.look(&bare, Medium::PAGE_ONLY) {
            Ok(seen) => seen,
            Err(why) => return stays(why, None),
        };
        if let Some(missing) = missing {
            return stays(
                format!("this reader does not draw all of it: {missing}"),
                None,
            );
        }
        let sheet = Sheet {
            page: &bare,
            content,
            painting,
            to_dots: to_dots(page, target.transform),
            before,
            rest,
            looks,
        };
        Some(self.best(&sheet))
    }

    /// The first way that is worth it and looks the same.
    fn best(&mut self, sheet: &Sheet<'_>) -> Done {
        let painting = &sheet.painting;
        let mut lightest: Option<usize> = None;
        let mut differs: Option<usize> = None;
        let mut failed: Option<String> = None;
        for way in [Self::by_runs, Self::beneath_the_letters, Self::whole] {
            let candidate = match way(self, sheet) {
                Ok(Some(candidate)) => candidate,
                Ok(None) => continue,
                Err(why) => {
                    failed = Some(why);
                    continue;
                }
            };
            if !sheet.is_worth(candidate.weight) {
                lightest =
                    Some(lightest.map_or(candidate.weight, |least| least.min(candidate.weight)));
                continue;
            }
            match self.changed(sheet, &candidate) {
                Ok(0) => {
                    return Done {
                        instructions: painting.instructions,
                        before: sheet.before,
                        after: Some(candidate.weight),
                        outcome: Ok(candidate.how),
                        written: Some(self.written(sheet, candidate)),
                    };
                }
                Ok(dots) => differs = Some(dots),
                Err(why) => failed = Some(why),
            }
        }
        let mut held = Vec::new();
        if painting.bars.spot {
            held.push("spot colours");
        }
        if painting.bars.overprint {
            held.push("overprint");
        }
        if painting.bars.optional {
            held.push("layers");
        }
        if painting.clips_by_text {
            held.push("letters used as a clip");
        }
        let why = if let Some(dots) = differs {
            format!("the picture does not look the same: {dots} dots differ")
        } else if let Some(least) = lightest {
            format!(
                "drawn at {} dots an inch it would take {}, not less than half",
                self.dots,
                super::size(least)
            )
        } else if !held.is_empty() {
            format!(
                "it is painted with {}, which a picture cannot hold",
                held.join(" and ")
            )
        } else {
            failed.unwrap_or_else(|| "no picture of it could be made".to_owned())
        };
        Done {
            instructions: painting.instructions,
            before: sheet.before,
            after: lightest,
            outcome: Err(why),
            written: None,
        }
    }

    /// Why nothing of this document is drawn: it is made for a printing condition whose colours
    /// are not red, green and blue, and a picture's are.
    fn press(&self) -> Option<String> {
        let root = self.document.trailer().get("Root")?;
        let root = self.document.resolve(root);
        let intents = self.document.get_key(root.as_dict()?, "OutputIntents");
        for intent in intents.as_array().unwrap_or_default() {
            let intent = self.document.resolve(intent);
            let Some(intent) = intent.as_dict() else {
                continue;
            };
            let profile = self.document.get_key(intent, "DestOutputProfile");
            let components = profile
                .as_stream()
                .and_then(|profile| self.document.integer_key(&profile.dict, "N"));
            let kind = self.document.get_key(intent, "S");
            let is_print = kind.as_name().map(Name::as_bytes) == Some(b"GTS_PDFX");
            if components.map_or(is_print, |components| components != 3) {
                return Some(
                    "the file states the press its colours are for (OutputIntents), and a \
                     picture's are a screen's"
                        .to_owned(),
                );
            }
        }
        None
    }

    /// A page drawn at the resolution asked for: the dots, where the page lies on them, and the
    /// first thing this reader could not draw.
    fn look(
        &self,
        page: &Page,
        medium: Medium,
    ) -> Result<(Raster, TargetSpec, Option<String>), String> {
        let read = interpret_with_fonts(self.document, page, &self.view, &self.fonts);
        if let Some(refusal) = read.past_form_entry_allowance() {
            return Err(refusal.to_string());
        }
        let missing = read.unsupported.first().map(crate::describe);
        let (raster, target) = self.raster(&read, medium)?;
        Ok((raster, target, missing))
    }

    /// What an interpretation looks like.
    fn raster(
        &self,
        read: &Interpretation,
        medium: Medium,
    ) -> Result<(Raster, TargetSpec), String> {
        let scale = f32::from(self.dots) / 72.0;
        let target = TargetSpec::for_page(&read.display_list, scale, self.budget.max_pixels)
            .map_err(|error| error.to_string())?;
        // As many strips as a file is drawn in: what is written is no function of the machine
        // (ADR 1769), and a confined worker may not ask for the machine's (ADR 0847).
        let raster = CpuRasterizer::new()
            .with_strips(render_cpu::MAX_STRIPS)
            .with_medium(medium)
            .rasterize(&read.display_list, target)
            .map_err(|error| error.to_string())?;
        Ok((raster, target))
    }

    /// The page with another content, and what that names beside its own resources.
    fn page_with(
        &self,
        page: &Page,
        content: Vec<u8>,
        added: &[(&'static str, Vec<u8>, Object)],
    ) -> Page {
        let mut page = page.clone();
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"Length"[..]),
            Object::Integer(i64::try_from(content.len()).unwrap_or(i64::MAX)),
        );
        page.dict.insert(
            Name::new(&b"Contents"[..]),
            Object::Stream(Arc::new(Stream {
                dict,
                data: content.into(),
                decryption_failed: false,
            })),
        );
        let mut resources = Dictionary::clone(&page.resources);
        add(self.document, &mut resources, added);
        page.resources = Arc::new(resources);
        page
    }

    /// One run as a picture, and the instructions that place it; `None` where it shows nothing.
    fn picture(
        &self,
        sheet: &Sheet<'_>,
        run: Run,
        name: &[u8],
        plain: &[u8],
    ) -> Result<Option<(Picture, Vec<u8>)>, String> {
        let state = prelude(&sheet.content, &sheet.painting, run.first);
        let program = drawn(&sheet.content, &sheet.painting, &state, run);
        let page = self.page_with(sheet.page, program, &[]);
        let paper = !state.beneath;
        let medium = if paper {
            Medium::PAGE_ONLY
        } else {
            Medium::NONE
        };
        let (raster, _, _) = self.look(&page, medium)?;
        let Some(picture) = pack(&raster, paper, self.level) else {
            return Ok(None);
        };
        let Some(from_dots) = inverse(then(state.matrix, sheet.to_dots)) else {
            return Ok(None);
        };
        let mut place = b"q ".to_vec();
        if state.parameters {
            // The picture has every transparency in force here already.
            place.push(b'/');
            place.extend_from_slice(plain);
            place.extend_from_slice(b" gs ");
        }
        for entry in then(on_dots(&picture), from_dots) {
            place.extend_from_slice(number(entry).as_bytes());
            place.push(b' ');
        }
        place.extend_from_slice(b"cm /");
        place.extend_from_slice(name);
        place.extend_from_slice(b" Do Q");
        if self.tagged && !stands_in_a_mark(&sheet.painting, run.first) {
            // §14.8.2.2: what no tag names is an artifact. The tags of the run stay, empty.
            place.splice(0..0, *b"/Artifact BMC ");
            place.extend_from_slice(b" EMC");
        }
        Ok(Some((picture, place)))
    }

    /// Each heavy run of paths as a picture in its own place.
    fn by_runs(&mut self, sheet: &Sheet<'_>) -> Result<Option<Candidate>, String> {
        let Sheet {
            content, painting, ..
        } = sheet;
        if painting.clips_by_text || painting.irregular {
            return Ok(None);
        }
        let mut heavy: Vec<(usize, Run)> = runs(painting)
            .into_iter()
            .filter_map(|run| {
                let items = painting.items.get(run.first..run.end)?;
                let bytes = content.get(items.first()?.start..items.last()?.end)?;
                let forms: usize = items
                    .iter()
                    .filter(|item| item.kind == Kind::Form)
                    .filter_map(|item| painting.forms.get(&name_in(content, item)?))
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(|id| self.form_weight(*id))
                    .fold(0, usize::saturating_add);
                // Deflate takes at most a thousandth of a run, so a short one need not be packed.
                (bytes.len().saturating_add(forms) >= LEAST_RUN)
                    .then(|| self.packed(bytes).saturating_add(forms))
                    .filter(|weight| *weight >= LEAST_RUN)
                    .map(|weight| (weight, run))
            })
            .collect();
        heavy.sort_by_key(|(weight, run)| (std::cmp::Reverse(*weight), run.first));
        heavy.truncate(MOST_RUNS);
        heavy.sort_by_key(|(_, run)| run.first);
        let paths = sheet.before.saturating_sub(sheet.rest);
        let reachable = heavy
            .iter()
            .map(|(weight, _)| *weight)
            .fold(0, usize::saturating_add);
        if reachable.saturating_mul(MOST_OF_THE_PAINT) < paths {
            // Even at no weight at all, these pictures would leave more than half.
            return Ok(None);
        }
        let plain = self.free_name(sheet, "ExtGState", "DrawnPlain");
        let mut pictures = Vec::new();
        let mut places = Vec::new();
        for (weight, run) in heavy {
            let name = self.free_name(sheet, "XObject", &format!("Drawn{}", run.first));
            let Some((picture, place)) = self.picture(sheet, run, &name, &plain)? else {
                continue;
            };
            if picture.weight().saturating_mul(MOST_OF_THE_PAINT) < weight {
                pictures.push((name, picture));
                places.push((run, place));
            }
        }
        if pictures.is_empty() {
            return Ok(None);
        }
        let how = Drawn::Paths {
            pictures: pictures.len(),
        };
        let written = remaining(content, painting, &places);
        Ok(Some(self.candidate(
            how,
            written,
            pictures,
            Vec::new(),
            Some(plain),
        )))
    }

    /// All the paths of the page as one picture, in the place of the first.
    fn beneath_the_letters(&mut self, sheet: &Sheet<'_>) -> Result<Option<Candidate>, String> {
        let painting = &sheet.painting;
        // What may not go into the picture stays over it, but a layer cannot be cut in two.
        if painting.clips_by_text || painting.irregular || painting.bars.optional {
            return Ok(None);
        }
        let Some(run) = all_from_the_first(painting) else {
            return Ok(None);
        };
        let plain = self.free_name(sheet, "ExtGState", "DrawnPlain");
        let name = self.free_name(sheet, "XObject", "Drawn");
        let Some((picture, place)) = self.picture(sheet, run, &name, &plain)? else {
            return Ok(None);
        };
        let written = remaining(&sheet.content, painting, &[(run, place)]);
        Ok(Some(self.candidate(
            Drawn::Paths { pictures: 1 },
            written,
            vec![(name, picture)],
            Vec::new(),
            Some(plain),
        )))
    }

    /// The whole page as one picture, with its characters over it unseen.
    fn whole(&mut self, sheet: &Sheet<'_>) -> Result<Option<Candidate>, String> {
        if sheet.painting.bars.any() {
            return Ok(None);
        }
        let Some(picture) = pack(&sheet.looks, true, self.level) else {
            return Ok(None);
        };
        let Some(from_dots) = inverse(sheet.to_dots) else {
            return Ok(None);
        };
        let name = self.free_name(sheet, "XObject", "Drawn");
        let mut content = if self.tagged {
            b"/Artifact BMC q ".to_vec()
        } else {
            b"q ".to_vec()
        };
        for entry in then(on_dots(&picture), from_dots) {
            content.extend_from_slice(number(entry).as_bytes());
            content.push(b' ');
        }
        content.extend_from_slice(b"cm /");
        content.extend_from_slice(&name);
        content.extend_from_slice(if self.tagged {
            b" Do Q EMC\n"
        } else {
            b" Do Q\n"
        });
        let hidden = self.unseen(sheet)?;
        let mut forms = Vec::new();
        self.letters_of(
            &sheet.content,
            &sheet.painting,
            &sheet.page.resources,
            &hidden,
            0,
            &mut content,
            &mut forms,
        );
        let how = Drawn::Whole {
            hidden: hidden.len(),
        };
        Ok(Some(self.candidate(
            how,
            content,
            vec![(name, picture)],
            forms,
            None,
        )))
    }

    /// Appends to `out` the letters of one content, and to `forms` the forms that hold those of
    /// the forms it places.
    #[expect(
        clippy::too_many_arguments,
        reason = "one content and what it is read with, going down into forms"
    )]
    fn letters_of(
        &mut self,
        content: &[u8],
        painting: &Painting,
        resources: &Dictionary,
        hidden: &BTreeSet<usize>,
        depth: usize,
        out: &mut Vec<u8>,
        forms: &mut Vec<(Vec<u8>, Object)>,
    ) {
        let document = self.document;
        let xobjects = document.get_key(resources, "XObject");
        let mut names: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
        for item in &painting.items {
            if item.kind != Kind::Mixed || depth >= MAX_FORM_DEPTH {
                continue;
            }
            let Some(name) = name_in(content, item).filter(|name| !names.contains_key(name)) else {
                continue;
            };
            let object = xobjects.as_dict().map_or(Object::Null, |all| {
                document.get_key_by_name(all, &Name::new(name.as_slice()))
            });
            if let Some(form) = object
                .as_stream()
                .and_then(|stream| self.letters_of_a_form(stream, resources, depth))
            {
                let new = format!("Letters{depth}x{}", forms.len()).into_bytes();
                forms.push((new.clone(), form));
                names.insert(name, new);
            }
        }
        let parameters = document.get_key(resources, "ExtGState");
        out.extend_from_slice(&letters(
            content,
            painting,
            &Letters::Unseen(hidden),
            |placed| names.get(&first_name(placed)?).cloned(),
            |set| {
                first_name(set)
                    .and_then(|name| {
                        let all = parameters.as_dict()?;
                        let one = document.get_key_by_name(all, &Name::new(name));
                        Some(one.as_dict()?.get("Font").is_some())
                    })
                    .unwrap_or(false)
            },
        ));
    }

    /// A form that shows the letters of `stream` unseen, or `None` where it has none.
    fn letters_of_a_form(
        &mut self,
        stream: &Stream,
        outer: &Dictionary,
        depth: usize,
    ) -> Option<Object> {
        let content = self.document.decoded_stream_data(stream)?;
        let own = self.document.get_key(&stream.dict, "Resources");
        let resources = own.as_dict().unwrap_or(outer);
        let painting = read(self.document, &content, resources, &mut self.forms);
        if !painting.shows {
            return None;
        }
        let mut out = Vec::new();
        let mut inner = Vec::new();
        self.letters_of(
            &content,
            &painting,
            resources,
            &BTreeSet::new(),
            depth.saturating_add(1),
            &mut out,
            &mut inner,
        );
        let mut kept = resources.clone();
        for category in ["XObject", "Pattern", "Shading", "ColorSpace"] {
            kept.remove(category);
        }
        let added: Vec<_> = inner
            .into_iter()
            .map(|(name, form)| ("XObject", name, form))
            .collect();
        add(self.document, &mut kept, &added);
        let mut dict = stream.dict.clone();
        for key in [
            "Filter",
            "DecodeParms",
            "Length",
            "Group",
            "Metadata",
            "PieceInfo",
        ] {
            dict.remove(key);
        }
        dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(kept));
        Some(self.stream(dict, &out))
    }

    /// The items whose text nobody sees on the page: taking all letters away changes no dot where
    /// they lie. It was painted over, clipped off, or in the colour of what is beneath.
    ///
    /// Text the file itself shows in §9.3.6's mode 3 is not among them: it is the reading of a
    /// scanned page, put there to be found.
    fn unseen(&self, sheet: &Sheet<'_>) -> Result<BTreeSet<usize>, String> {
        let Sheet {
            page,
            content,
            painting,
            looks,
            ..
        } = sheet;
        let shows: BTreeSet<usize> = seen_modes(painting);
        if shows.is_empty() {
            return Ok(shows);
        }
        let numbered = letters(content, painting, &Letters::Numbered, |_| None, |_| true);
        let read = interpret_with_fonts(
            self.document,
            &self.page_with(page, numbered, &[]),
            &self.view,
            &self.fonts,
        );
        let mut without = Vec::new();
        for item in &painting.items {
            if item.kind != Kind::Show {
                without.extend_from_slice(content.get(item.start..item.end).unwrap_or_default());
                without.push(b'\n');
            }
        }
        let (bare, target, _) =
            self.look(&self.page_with(page, without, &[]), Medium::PAGE_ONLY)?;
        if bare.data.len() != looks.data.len() {
            return Ok(BTreeSet::new());
        }
        let mut unseen = BTreeSet::new();
        for span in &read.marked {
            let Some(at) = usize::try_from(span.mcid)
                .ok()
                .filter(|at| shows.contains(at))
            else {
                continue;
            };
            let says = read.text.get(span.range.clone()).unwrap_or_default();
            let mut boxes = read
                .text_layer
                .iter()
                .filter(|placed| {
                    placed.span.start >= span.range.start
                        && placed.span.end <= span.range.end
                        && !placed.span.is_empty()
                })
                .peekable();
            if says.trim().is_empty() || boxes.peek().is_none() {
                continue;
            }
            if boxes.all(|placed| same_within(looks, &bare, around(&placed.quad, target.transform)))
            {
                unseen.insert(at);
            }
        }
        Ok(unseen)
    }

    /// One way put together, with its weight.
    fn candidate(
        &self,
        how: Drawn,
        content: Vec<u8>,
        pictures: Vec<(Vec<u8>, Picture)>,
        letters: Vec<(Vec<u8>, Object)>,
        plain: Option<Vec<u8>>,
    ) -> Candidate {
        let held = letters
            .iter()
            .filter_map(|(_, form)| Some(form.as_stream()?.data.len()));
        let weight = pictures
            .iter()
            .map(|(_, picture)| picture.weight())
            .chain(held)
            .fold(self.packed(&content), usize::saturating_add);
        // Named only where a picture is placed under it.
        let plain = plain.filter(|name| {
            let mut placed = b"/".to_vec();
            placed.extend_from_slice(name);
            placed.extend_from_slice(b" gs ");
            content
                .windows(placed.len())
                .any(|window| window == placed.as_slice())
        });
        Candidate {
            how,
            content,
            pictures,
            letters,
            plain,
            weight,
        }
    }

    /// How many dots of the page look different when it is written so.
    fn changed(&self, sheet: &Sheet<'_>, candidate: &Candidate) -> Result<usize, String> {
        let mut added = Vec::new();
        for (name, picture) in &candidate.pictures {
            added.push(("XObject", name.clone(), picture.image(picture.mask())));
        }
        for (name, form) in &candidate.letters {
            added.push(("XObject", name.clone(), form.clone()));
        }
        if let Some(name) = &candidate.plain {
            added.push(("ExtGState", name.clone(), plain_parameters()));
        }
        let page = self.page_with(sheet.page, candidate.content.clone(), &added);
        let (seen, _, missing) = self.look(&page, Medium::PAGE_ONLY)?;
        if let Some(missing) = missing {
            return Err(format!("its picture is not drawn whole: {missing}"));
        }
        let (before, after) = (&sheet.looks.data, &seen.data);
        if before.len() != after.len() {
            return Err("the picture has another size".to_owned());
        }
        Ok(before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(after.as_chunks::<4>().0)
            .filter(|(before, after)| differs(**before, **after))
            .count())
    }

    /// The page as it goes into the file.
    fn written(&mut self, sheet: &Sheet<'_>, candidate: Candidate) -> Written {
        let mut objects = Edits::new();
        let mut file = |desk: &mut Self, object: Object| {
            desk.last = desk.last.saturating_add(1);
            let id = ObjectId::new(desk.last, 0);
            objects.insert(id, object);
            Object::Reference(id)
        };
        let mut added = Vec::new();
        for (name, picture) in &candidate.pictures {
            let mask = picture.mask().map(|mask| file(self, mask));
            added.push(("XObject", name.clone(), file(self, picture.image(mask))));
        }
        for (name, form) in candidate.letters {
            let form = file(self, form);
            added.push(("XObject", name, form));
        }
        if let Some(name) = candidate.plain {
            added.push(("ExtGState", name, plain_parameters()));
        }
        let names = names_in(self.document, &candidate.content, &sheet.page.resources);
        // Asked of the page as it is in the file, whose annotations may look names up in it too.
        let page = sheet
            .page
            .id
            .and_then(|id| self.document.get(id).as_dict().cloned())
            .map_or_else(
                || sheet.page.clone(),
                |dict| Page {
                    dict,
                    ..sheet.page.clone()
                },
            );
        let mut resources = crate::page_resources::naming(self.document, &page, &names)
            .unwrap_or_else(|| Dictionary::clone(&page.resources));
        add(self.document, &mut resources, &added);
        let content = self.stream(Dictionary::new(), &candidate.content);
        let content = file(self, content);
        Written {
            entries: vec![
                (Name::new(&b"Contents"[..]), content),
                (Name::new(&b"Resources"[..]), Object::Dictionary(resources)),
            ],
            objects,
        }
    }

    /// A stream of `data`, packed where that takes less.
    fn stream(&self, mut dict: Dictionary, data: &[u8]) -> Object {
        let packed = flate_encode(data, self.level).filter(|packed| packed.len() < data.len());
        let data = match packed {
            Some(packed) => {
                dict.insert(
                    Name::new(&b"Filter"[..]),
                    Object::Name(Name::new(&b"FlateDecode"[..])),
                );
                packed
            }
            None => data.to_vec(),
        };
        dict.insert(
            Name::new(&b"Length"[..]),
            Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
        );
        Object::Stream(Arc::new(Stream {
            dict,
            data: data.into(),
            decryption_failed: false,
        }))
    }

    /// What a content takes in the file.
    fn packed(&self, content: &[u8]) -> usize {
        flate_encode(content, self.level)
            .map_or(content.len(), |packed| packed.len().min(content.len()))
    }

    /// What a form's own content takes in the file.
    fn form_weight(&self, id: ObjectId) -> usize {
        let form = self.document.get(id);
        let Some(stream) = form.as_stream() else {
            return 0;
        };
        self.document
            .decoded_stream_data(stream)
            .map_or(stream.data.len(), |content| {
                self.packed(&content).min(stream.data.len())
            })
    }

    /// The forms a page's resources name.
    fn forms_named(&self, page: &Page) -> BTreeSet<ObjectId> {
        self.xobjects_named(page)
            .into_iter()
            .filter(|id| {
                self.document.get(*id).as_stream().is_some_and(|stream| {
                    self.document
                        .get_key(&stream.dict, "Subtype")
                        .as_name()
                        .map(Name::as_bytes)
                        == Some(b"Form")
                })
            })
            .collect()
    }

    /// The objects a page's resources name as `XObject`s.
    fn xobjects_named(&self, page: &Page) -> BTreeSet<ObjectId> {
        let entries = self.document.get_key(&page.resources, "XObject");
        entries
            .as_dict()
            .into_iter()
            .flat_map(Dictionary::iter)
            .filter_map(|(_, value)| value.as_reference())
            .map(|id| self.document.place_of(id).0)
            .collect()
    }

    /// How many pages' resources name an `XObject`: one that another page has stays in the file.
    fn pages_placing(&mut self, id: ObjectId) -> usize {
        if self.placed.is_none() {
            let mut placed: BTreeMap<ObjectId, usize> = BTreeMap::new();
            for page in Pages::new(self.document).every().iter().flatten() {
                for id in self.xobjects_named(page) {
                    let pages = placed.entry(id).or_insert(0);
                    *pages = pages.saturating_add(1);
                }
            }
            self.placed = Some(placed);
        }
        self.placed
            .as_ref()
            .and_then(|placed| placed.get(&id).copied())
            .unwrap_or(0)
    }

    /// A name the page's resources do not have yet.
    fn free_name(&self, sheet: &Sheet<'_>, category: &str, wanted: &str) -> Vec<u8> {
        let entries = self.document.get_key(&sheet.page.resources, category);
        let mut name = wanted.to_owned();
        while entries
            .as_dict()
            .is_some_and(|entries| entries.get(&name).is_some())
        {
            name.push('x');
        }
        name.into_bytes()
    }
}

/// How many bytes an object's stream takes as it is stored.
fn stored(document: &Document, id: ObjectId) -> usize {
    document
        .get(id)
        .as_stream()
        .map_or(0, |stream| stream.data.len())
}

/// Whether an item stands in a marked-content sequence.
fn stands_in_a_mark(painting: &Painting, at: usize) -> bool {
    let mut open = 0usize;
    for item in painting.items.get(..at).unwrap_or_default() {
        match item.kind {
            Kind::Mark { .. } => open = open.saturating_add(1),
            Kind::Unmark { .. } => open = open.saturating_sub(1),
            _ => {}
        }
    }
    open > 0
}

/// The items that show text in a mode other than 3 (§9.3.6; the mode is part of the text state,
/// which `q` keeps).
fn seen_modes(painting: &Painting) -> BTreeSet<usize> {
    let mut mode = 0;
    let mut saved = Vec::new();
    let mut seen = BTreeSet::new();
    for (at, item) in painting.items.iter().enumerate() {
        match item.kind {
            Kind::Save => saved.push(mode),
            Kind::Restore => mode = saved.pop().unwrap_or(mode),
            Kind::Mode(set) => mode = set,
            Kind::Show if mode != 3 => {
                seen.insert(at);
            }
            _ => {}
        }
    }
    seen
}

/// From default user space to the dots of a target.
fn to_dots(page: &Page, target: Transform) -> Matrix {
    let matrix = |from: Transform| [from.a, from.b, from.c, from.d, from.e, from.f].map(f64::from);
    then(matrix(page_transform(page)), matrix(target))
}

/// From an image's unit square, whose top is at 1 (§8.9.5.1), to the dots it was taken from.
fn on_dots(picture: &Picture) -> Matrix {
    let part = picture.part;
    let (width, height) = (f64::from(part.width), f64::from(part.height));
    let (left, top) = (f64::from(part.left), f64::from(part.top));
    [width, 0.0, 0.0, -height, left, top + height]
}

/// A number as §7.3.3 has it: no exponent, and no digit that says nothing.
fn number(value: f64) -> String {
    let written = format!("{value:.10}");
    let written = written.trim_end_matches('0').trim_end_matches('.');
    match written {
        "" | "-" | "-0" => "0".to_owned(),
        written => written.to_owned(),
    }
}

/// The parameters under which a picture is placed as it is: opaque, over what is beneath, with no
/// mask but its own (Table 57).
fn plain_parameters() -> Object {
    let name = |name: &'static [u8]| Object::Name(Name::new(name));
    let mut dict = Dictionary::new();
    for (key, value) in [
        (&b"ca"[..], Object::Integer(1)),
        (b"CA", Object::Integer(1)),
        (b"BM", name(b"Normal")),
        (b"SMask", name(b"None")),
    ] {
        dict.insert(Name::new(key), value);
    }
    Object::Dictionary(dict)
}

/// Puts entries into the categories of a resource dictionary.
fn add(document: &Document, resources: &mut Dictionary, added: &[(&'static str, Vec<u8>, Object)]) {
    for (category, name, value) in added {
        let held = document.get_key(resources, category);
        // not a repair: a category the page does not have begins empty (§7.8.3).
        let mut entries = held.as_dict().cloned().unwrap_or_default();
        entries.insert(Name::new(name.as_slice()), value.clone());
        resources.insert(Name::new(category.as_bytes()), Object::Dictionary(entries));
    }
}

/// The first name an instruction states.
fn first_name(instruction: &[u8]) -> Option<Vec<u8>> {
    match Lexer::new(instruction).next_token()? {
        Token::Name(name) => Some(name),
        _ => None,
    }
}

/// The name an item places.
fn name_in(content: &[u8], item: &super::painting::Item) -> Option<Vec<u8>> {
    first_name(content.get(item.start..item.end)?)
}

/// The names a content states, those of its inline images' dictionaries among them and their
/// samples not.
fn names_in(document: &Document, content: &[u8], resources: &Dictionary) -> BTreeSet<Vec<u8>> {
    let mut names = BTreeSet::new();
    let mut lexer = Lexer::new(content);
    let mut image: Option<usize> = None;
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Name(name) => {
                names.insert(name);
            }
            Token::Keyword(b"BI") => image = Some(lexer.position()),
            Token::Keyword(b"ID") => {
                if let Some(at) = image.take() {
                    let scan =
                        pdf_model::inline_image::scan(document, content, at, resources, true);
                    lexer.seek(scan.resume.max(lexer.position()));
                }
            }
            _ => {}
        }
    }
    names
}

/// Whether two dots look different.
fn differs(one: [u8; 4], other: [u8; 4]) -> bool {
    one.iter()
        .zip(other)
        .any(|(one, other)| one.abs_diff(other) > MOST_DIFFERENCE)
}

/// The dots a glyph's box touches, one wider on each side: left, top, right and bottom.
fn around(quad: &[f32; 8], target: Transform) -> [f32; 4] {
    let mut edges = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for corner in quad.as_chunks::<2>().0 {
        let at = target.apply(pdf_render::Point::new(corner[0], corner[1]));
        edges = [
            edges[0].min(at.x),
            edges[1].min(at.y),
            edges[2].max(at.x),
            edges[3].max(at.y),
        ];
    }
    [
        edges[0].floor() - 1.0,
        edges[1].floor() - 1.0,
        edges[2].ceil() + 1.0,
        edges[3].ceil() + 1.0,
    ]
}

/// Whether two rasters of one size are the same between these edges.
fn same_within(one: &Raster, other: &Raster, edges: [f32; 4]) -> bool {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a cast saturates, and an edge outside the raster is one at its border"
    )]
    let [left, top, right, bottom] = edges.map(|edge| edge.max(0.0) as usize);
    let width = usize::try_from(one.width).unwrap_or(0);
    let stride = width.saturating_mul(4);
    let (from, to) = (
        left.min(width).saturating_mul(4),
        right.min(width).saturating_mul(4),
    );
    one.data
        .chunks_exact(stride.max(1))
        .zip(other.data.chunks_exact(stride.max(1)))
        .take(bottom)
        .skip(top)
        .all(|(one, other)| one.get(from..to) == other.get(from..to))
}
