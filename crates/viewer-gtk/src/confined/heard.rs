//! What the confined worker last answered, held on this side as the viewer the window asks
//! (ADR 5069).
//!
//! The window cannot ask the worker on GTK's thread — the pipe is the courier's, and GTK's thread
//! never waits on it (ADR 5005) — so the courier asks the questions a repaint and a copy need after
//! every batch, in the same exchange as the frame, and this holds the answers.
//! [`viewer_host::answering::Answering`] lends them back in `viewer-core`'s shapes, so
//! [`viewer_host::answering::marked`] and [`viewer_host::copying::copy_command`] read them exactly
//! as they read the in-process viewer.
//!
//! **The positional questions are asked at one point** (ADR 5101): `LinkAt`, `TextAt` and
//! `FieldAt` depend on where the pointer is, so no answer to them can be held ahead of time. The
//! window sends the pointer's last point with each batch, the courier asks the three about that
//! point after the batch's commands — which is when the in-process window asks them, after the
//! pointer's command — and they are answered here for that point only, as the find bar's places
//! are for its needle. Any other point is [`Answer::None`] until the next exchange.
//!
//! **What a person takes hold of is asked only while they are taking hold** (ADR 8397):
//! `Query::Annotation` at the pointer's point, with the three, and of the annotation held, by its
//! object, so that `viewer_host::Annotating` reads the worker's answers as it reads the in-process
//! viewer's. A window not in `e`'s mode asks neither.
//!
//! **The fields and the open popups are asked every exchange** (ADRs 5141, 5142), whole, as the
//! in-process window asks its viewer on every refresh: what the controls over the page and
//! §12.5.6.14's windows show is read from them.
//!
//! **§14.7's six questions are asked only in a batch that wants them** (ADR 5214): the page, its
//! structure, its reports, its readback, and each shown page's label and place — what
//! `viewer_accessibility::Reading::of` asks the in-process viewer — after a page turn, a resize or
//! a command that can change the tree, never in front of page one.
//!
//! **§7.11.4's files cross without their streams** (ADR 5301): the list, the external files and
//! §12.3.5's collection come with the panels' answers, each file as [`Listed`] — the worker's
//! `viewer_confined::Attachment`, which `viewer_host::panel::ListedFile` reads as it reads the
//! in-process viewer's — and §12.3.6's preview of a file only in the exchange after its row asked.

use std::borrow::Cow;

use pdf_model::view::{FieldName, ShownValue};
use pdf_syntax::ObjectId;
use viewer_confined::{Confined, ConfinedError, ReadShort, Reply, Reported, Structured};
use viewer_core::{
    Answer, FormField, Holding, PageGeometry, PageReadback, PageReports, PageStructure,
    PopupWindow, Query, Selected,
};
use viewer_host::answering::{Answering, NotYet};
use viewer_host::attaching;
use viewer_host::panel::{ListedFile, PanelRow, Tab};

use super::courier::{Batch, Hold};

/// The answers that crossed with the last exchange.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Heard {
    /// [`Query::Selection`]: the text, in page content order, and its shapes.
    selected: Option<(String, Vec<[f32; 8]>)>,
    /// [`Query::Find`] of the needle the window held when the batch went out, and its answer.
    found: Option<(String, Vec<Vec<[f32; 8]>>)>,
    /// [`Query::Highlight`].
    highlighted: Vec<[f32; 8]>,
    /// [`Query::Focus`].
    focus: Option<Held>,
    /// The three positional questions, at the point the batch carried.
    pointed: Option<Pointed>,
    /// [`Query::Annotation`] of the annotation the window holds, by its object, and where it is
    /// now; asked only while one is held (ADR 8397).
    held: Option<Held>,
    /// [`Query::Fields`]: the form fields with a widget on the page shown, which the window's
    /// controls are placed over (ADR 5141).
    fields: Vec<FormField>,
    /// [`Query::Popups`]: §12.5.6.14's windows open on the page shown (ADR 5142).
    popups: Vec<PopupWindow>,
    /// [`Query::SaveReadsTypingLanguage`]: whether a save now would state the language the person
    /// types in, asked only while the document holds an unsaved edit, since a save of an
    /// unedited document writes nothing a person typed (ADR 5167).
    save_reads_typing_language: bool,
    /// The four answers a panel of one answer is built from, asked only in a batch that wanted
    /// them (ADR 5189).
    panels: Option<Box<Panels>>,
    /// The panel the document opens on, where the batch asked (ADR 5317): `Some(None)` where it
    /// opens on none.
    presented: Option<OpensOn>,
    /// The answers §14.7's reading is gathered from, asked only in a batch that wanted them
    /// (ADR 5214).
    reading: Option<Box<ReadingAnswers>>,
    /// [`Query::PageGeometry`] of the page the batch named, as two corners in the viewport's
    /// pixels, asked while an assistive technology listens (ADR 10055).
    place: Option<(usize, [f32; 4])>,
    /// §12.3.4's rows the batch asked about, a page at a time (ADR 5294).
    miniatures: Vec<Miniature>,
    /// §12.3.6's preview of each file whose row the batch asked about, by `/EmbeddedFiles` key,
    /// and `None` where the file states none (ADR 5301).
    previews: Vec<(String, Option<pdf_model::thumbnail::Thumbnail>)>,
    /// [`Query::Screen`] of each annotation a clip's picture or poster is held up over, where it is
    /// on a page now placed (ADR 5357).
    screens: Vec<(ObjectId, [f32; 8])>,
    /// [`Query::FreeTextAt`] at each point the batch asked about, and the annotation this session
    /// added there with what it says, where there is one (ADR 8429).
    free_texts: Vec<FreeTextAt>,
    /// [`Query::Attachments`], asked alone where the batch wanted the list a removal is chosen
    /// from (ADR 8493).
    attached: Option<Vec<Listed>>,
}

/// One point [`Query::FreeTextAt`] was asked about, and its answer.
type FreeTextAt = ((f32, f32), Option<(ObjectId, String, [f32; 3])>);

/// One of §7.11.4's files as the worker listed it, which the files panel's rows read
/// (ADR 5301).
///
/// A type of this crate's around `viewer_confined::Attachment` because the trait the rows read is
/// `viewer-host`'s and the type is `viewer-confined`'s, and the worker's crate links no host
/// crate (ADR 1871): the one crate that names both is a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed(pub(crate) viewer_confined::Attachment);

impl ListedFile for Listed {
    fn key(&self) -> &str {
        &self.0.name
    }

    fn file_name(&self) -> Option<&str> {
        self.0.file_name.as_deref()
    }

    fn description(&self) -> Option<&str> {
        self.0.description.as_deref()
    }

    fn media_type(&self) -> Option<&str> {
        self.0.media_type.as_deref()
    }

    fn size(&self) -> Option<i64> {
        self.0.size
    }

    fn created(&self) -> Option<&String> {
        self.0.created.as_ref()
    }

    fn modified(&self) -> Option<&String> {
        self.0.modified.as_ref()
    }

    fn compressed_size(&self) -> i64 {
        self.0.compressed_size
    }
}

/// §12.3.5's collection as it crossed: Table 153, the file it opens on and its `/Sort` applied.
type Arranged = (
    Box<pdf_model::collection::Collection>,
    pdf_model::collection::Initial,
    Vec<String>,
);

/// One page's [`Query::PageLabel`] and [`Query::Thumbnail`], asked because the panel's list is
/// about to draw its row (ADR 5294).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Miniature {
    /// The page index.
    pub(crate) page: usize,
    /// §12.4.2's label, where the worker's viewer answered one.
    label: Option<String>,
    /// §12.3.4's `/Thumb`, decoded, where the page states one.
    thumbnail: Option<pdf_model::thumbnail::Thumbnail>,
}

/// The panel a document opens on, by `viewer_host::panel::Tab::at_opening` over Table 29's
/// `/PageMode` and §12.3.5's collection as the worker's viewer answered them (ADR 5317): `None`
/// where it opens on none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpensOn(pub(crate) Option<Tab>);

/// What `viewer_accessibility::Reading::of` asks, owned as it crossed (ADR 5214).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ReadingAnswers {
    /// [`Query::CurrentPage`]: the page, its label and the page count.
    page: Option<(viewer_core::DocumentId, usize, Option<String>, usize)>,
    /// [`Query::AccessibilityTree`]: §14.7's structure of each page shown.
    structures: Vec<Structured>,
    /// [`Query::Reports`]: what each page shown could not draw.
    reports: Vec<Reported>,
    /// [`Query::Readback`]: §9.10.2's counts of each page shown.
    readback: Vec<ReadShort>,
    /// [`Query::PageLabel`] and [`Query::PageGeometry`] of each page in `structures`.
    pages: Vec<(usize, Option<String>, Option<PageGeometry>)>,
}

impl ReadingAnswers {
    /// Asks the questions, the last two of each page the structure answer is about.
    fn ask(confined: &mut Confined) -> Result<Self, ConfinedError> {
        let page = match confined.query(Query::CurrentPage)? {
            Reply::Page {
                document,
                index,
                label,
                of,
            } => Some((document, index, label, of)),
            _ => None,
        };
        let structures = match confined.query(Query::AccessibilityTree)? {
            Reply::Accessibility(pages) => pages,
            _ => Vec::new(),
        };
        let reports = match confined.query(Query::Reports)? {
            Reply::Reports(pages) => pages,
            _ => Vec::new(),
        };
        let readback = match confined.query(Query::Readback)? {
            Reply::Readback(pages) => pages,
            _ => Vec::new(),
        };
        let mut pages = Vec::with_capacity(structures.len());
        for structure in &structures {
            let label = match confined.query(Query::PageLabel(structure.page))? {
                Reply::Label(label) => Some(label),
                _ => None,
            };
            let geometry = match confined.query(Query::PageGeometry(structure.page))? {
                Reply::Geometry(geometry) => Some(geometry),
                _ => None,
            };
            pages.push((structure.page, label, geometry));
        }
        Ok(Self {
            page,
            structures,
            reports,
            readback,
            pages,
        })
    }
}

/// §12.3.3's outline, §8.11.4.3's layers, §12.4.3's threads and §14.3.3's properties, owned as
/// they crossed, which `viewer_host::panel::rows` reads as the in-process viewer's own answers.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Panels {
    /// The panels these are the answers for; what only another panel shows is left empty.
    carried: Vec<Tab>,
    outline: pdf_model::outline::Outline,
    layers: Vec<viewer_core::Layer>,
    articles: Vec<pdf_model::article::Thread>,
    information: pdf_model::metadata::Information,
    metadata: Option<Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
    /// The largest line of page one, asked for a document nobody gave a title.
    title_on_the_page: Option<String>,
    /// §7.11.4's embedded files, without their streams.
    files: Vec<Listed>,
    /// §14.13.2's associated files outside the document.
    external: Vec<pdf_model::attachment::ExternalAssociatedFile>,
    /// §12.3.5's collection, where the document states one.
    collection: Option<Arranged>,
}

/// §7.11.4's embedded files as the worker lists them, without their streams.
fn listed(confined: &mut Confined) -> Result<Vec<Listed>, ConfinedError> {
    Ok(match confined.query(Query::Attachments)? {
        Reply::Attachments(files) => files.into_iter().map(Listed).collect(),
        _ => Vec::new(),
    })
}

impl Panels {
    /// Asks what `carried` show: a question each for four of them, and the files panel's three.
    ///
    /// **Not every exchange**: a panel is chrome a person opens, and these answers change only
    /// when the document does, a layer is turned or the page in view carries files — so they are
    /// asked when the panels are shown and for the one panel whose list moved, never in front of
    /// page one (`CLAUDE.md` principle 2's "nothing eager").
    fn ask(confined: &mut Confined, carried: Vec<Tab>) -> Result<Self, ConfinedError> {
        let mut panels = Self::default();
        for tab in &carried {
            panels.fill(confined, *tab)?;
        }
        panels.carried = carried;
        Ok(panels)
    }

    /// The one answer a panel of these is made of; [`Answer::None`] for any other question.
    fn answer(&self, query: Query<'_>) -> Answer<'static> {
        match query {
            Query::Outline => Answer::Outline(self.outline.clone()),
            Query::Layers => Answer::Layers(self.layers.clone()),
            Query::Articles => Answer::Articles(self.articles.clone()),
            Query::Properties => Answer::Properties {
                information: self.information.clone(),
                metadata: self.metadata.clone(),
            },
            Query::TitleOnThePage => self
                .title_on_the_page
                .clone()
                .map_or(Answer::None, Answer::Label),
            _ => Answer::None,
        }
    }

    /// Asks what one panel shows. The page list asks a row at a time and has nothing here.
    fn fill(&mut self, confined: &mut Confined, tab: Tab) -> Result<(), ConfinedError> {
        match tab {
            // The reading of the comments and of the finds is not on the wire, and the panels say so.
            Tab::Pages | Tab::Comments | Tab::Finds => {}
            Tab::Contents => {
                if let Reply::Outline(outline) = confined.query(Query::Outline)? {
                    self.outline = outline;
                }
            }
            Tab::Layers => {
                if let Reply::Layers(layers) = confined.query(Query::Layers)? {
                    self.layers = layers;
                }
            }
            Tab::Articles => {
                if let Reply::Articles(threads) = confined.query(Query::Articles)? {
                    self.articles = threads;
                }
            }
            Tab::Document => {
                if let Reply::Properties {
                    information,
                    metadata,
                } = confined.query(Query::Properties)?
                {
                    (self.information, self.metadata) = (*information, metadata);
                    if viewer_host::about::asks_page_one(&self.information, self.metadata.as_ref())
                        && let Reply::Label(line) = confined.query(Query::TitleOnThePage)?
                    {
                        self.title_on_the_page = Some(line);
                    }
                }
            }
            Tab::Files => {
                self.files = listed(confined)?;
                if let Reply::ExternalFiles(external) = confined.query(Query::ExternalFiles)? {
                    self.external = external;
                }
                if let Reply::Collection {
                    collection,
                    initial,
                    order,
                } = confined.query(Query::Collection)?
                {
                    self.collection = Some((collection, initial, order));
                }
            }
        }
        Ok(())
    }
}

/// What the worker answered about one point of the viewport (ADR 5101).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pointed {
    /// The point, in device pixels from the viewport's top-left corner.
    pub at: (f32, f32),
    /// [`Query::LinkAt`]: a §12.5.6.5 link would be followed by a press there.
    pub link: bool,
    /// [`Query::TextAt`]: a glyph of the page's text is there.
    pub text: bool,
    /// [`Query::FieldAt`]: the form field whose widget is there, and what it says now.
    pub field: Option<(FieldName, Option<ShownValue>)>,
    /// [`Query::Annotation`] by the point.
    pub annotation: Holdable,
}

/// An annotation a person can hold, and its rectangle in device pixels of the viewport.
type Held = (ObjectId, [f32; 8]);

/// What the worker said can be held at a point (ADR 8397).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Holdable {
    /// Not asked, because the window was not taking hold of annotations.
    #[default]
    Unasked,
    /// Asked, and nothing can be held there.
    Nothing,
    /// This annotation, and its rectangle in device pixels of the viewport.
    Annotation(ObjectId, [f32; 8]),
}

impl Holdable {
    /// The annotation and its rectangle, where there is one.
    const fn held(self) -> Option<Held> {
        match self {
            Self::Annotation(annotation, quad) => Some((annotation, quad)),
            Self::Unasked | Self::Nothing => None,
        }
    }
}

impl Pointed {
    /// Asks `confined` the three questions about `at`, and the fourth where `arranging`.
    fn ask(
        confined: &mut Confined,
        at: (f32, f32),
        arranging: bool,
    ) -> Result<Self, ConfinedError> {
        let link = matches!(confined.query(Query::LinkAt(at))?, Reply::Link(true));
        let text = matches!(confined.query(Query::TextAt(at))?, Reply::OverText(true));
        let field = match confined.query(Query::FieldAt(at))? {
            Reply::Field {
                qualified,
                alternative,
                value,
            } => Some((
                FieldName {
                    qualified,
                    alternative,
                },
                value,
            )),
            _ => None,
        };
        let annotation = if arranging {
            annotation(confined, Holding::At(at))?.map_or(Holdable::Nothing, |(found, quad)| {
                Holdable::Annotation(found, quad)
            })
        } else {
            Holdable::Unasked
        };
        Ok(Self {
            at,
            link,
            text,
            field,
            annotation,
        })
    }
}

/// [`Query::Annotation`] asked of `confined`: what a person can take hold of there, and where it is.
fn annotation(confined: &mut Confined, holding: Holding) -> Result<Option<Held>, ConfinedError> {
    Ok(match confined.query(Query::Annotation(holding))? {
        Reply::Annotation { annotation, quad } => Some((annotation, quad)),
        _ => None,
    })
}

impl Heard {
    /// The positional questions at the batch's point, and where the annotation held is, where
    /// one is (ADRs 5101, 8397).
    fn point_and_hold(
        confined: &mut Confined,
        batch: &Batch,
    ) -> Result<(Option<Pointed>, Option<Held>), ConfinedError> {
        let arranging = matches!(batch.holding, Hold::On(_));
        let pointed = batch
            .pointer
            .map(|at| Pointed::ask(confined, at, arranging))
            .transpose()?;
        let held = match batch.holding {
            Hold::On(Some(object)) => annotation(confined, Holding::Object(object))?,
            Hold::On(None) | Hold::Off => None,
        };
        Ok((pointed, held))
    }

    /// What can be held at a point, and where a held annotation is, as far as the last exchange
    /// asked: the point's answer only for the point asked, and the object's only for the one held
    /// or the one under that point, for the reason the pointer's other questions are.
    fn holding(&self, holding: Holding) -> Answer<'static> {
        let found = match holding {
            Holding::At(at) => self
                .pointed
                .as_ref()
                .filter(|pointed| pointed.at == at)
                .and_then(|pointed| pointed.annotation.held()),
            Holding::Object(object) => self
                .held
                .into_iter()
                .chain(
                    self.pointed
                        .as_ref()
                        .and_then(|pointed| pointed.annotation.held()),
                )
                .find(|(annotation, _)| *annotation == object),
        };
        found.map_or(Answer::None, |(annotation, quad)| Answer::Annotation {
            annotation,
            quad,
        })
    }

    /// Asks `confined` the questions the window reads between exchanges; `needle` is the find
    /// bar's, and an empty one is not asked about, and `point` is the pointer's last point over
    /// the pages, where it is over them. `dirty` is whether the document holds an unsaved edit,
    /// and `panels` whether the batch wanted the panels' answers.
    pub(crate) fn ask(
        confined: &mut Confined,
        batch: &Batch,
        dirty: bool,
    ) -> Result<Self, ConfinedError> {
        let needle = batch.needle.as_str();
        let selected = match confined.query(Query::Selection)? {
            Reply::Selected { text, quads } => Some((text, quads)),
            _ => None,
        };
        let found = if needle.is_empty() {
            None
        } else {
            match confined.query(Query::Find(needle))? {
                Reply::Found(occurrences) => Some((needle.to_owned(), occurrences)),
                _ => None,
            }
        };
        let highlighted = match confined.query(Query::Highlight)? {
            Reply::Highlighted(quads) => quads,
            _ => Vec::new(),
        };
        let focus = match confined.query(Query::Focus)? {
            Reply::Focus { object, quad } => Some((object, quad)),
            _ => None,
        };
        let (pointed, held) = Self::point_and_hold(confined, batch)?;
        // Every exchange, as the in-process window asks its viewer on every refresh: a field's
        // value, a widget's place and a window's opening are each a command's consequence, and the
        // command may be any of them — a scroll moves widgets, a click opens a window.
        let fields = match confined.query(Query::Fields)? {
            Reply::Fields(fields) => fields,
            _ => Vec::new(),
        };
        let popups = match confined.query(Query::Popups)? {
            Reply::Popups(popups) => popups,
            _ => Vec::new(),
        };
        let save_reads_typing_language = dirty
            && matches!(
                confined.query(Query::SaveReadsTypingLanguage)?,
                Reply::SaveReadsTypingLanguage(true)
            );
        let panels = if batch.panels.is_empty() {
            None
        } else {
            Some(Box::new(Panels::ask(confined, batch.panels.clone())?))
        };
        let presented = if batch.presentation {
            Some(Self::opening_panel(confined)?)
        } else {
            None
        };
        let reading = batch
            .reading
            .then(|| ReadingAnswers::ask(confined).map(Box::new))
            .transpose()?;
        // A page at a time, and only the pages a row asked for: the in-process panel decodes a
        // `/Thumb` when GTK binds its row, and so does this one, one exchange later.
        let miniatures = batch
            .miniatures
            .iter()
            .map(|&page| {
                let label = match confined.query(Query::PageLabel(page))? {
                    Reply::Label(label) => Some(label),
                    _ => None,
                };
                let thumbnail = match confined.query(Query::Thumbnail(page))? {
                    Reply::Thumbnail(thumbnail) => Some(thumbnail),
                    _ => None,
                };
                Ok(Miniature {
                    page,
                    label,
                    thumbnail,
                })
            })
            .collect::<Result<_, ConfinedError>>()?;
        // A file at a time, and only the files whose rows asked, as the miniatures are.
        let previews = batch
            .previews
            .iter()
            .map(|name| {
                let preview = match confined.query(Query::AttachmentPreview(name))? {
                    Reply::Thumbnail(thumbnail) => Some(thumbnail),
                    _ => None,
                };
                Ok((name.clone(), preview))
            })
            .collect::<Result<_, ConfinedError>>()?;
        let screens = Self::screens(confined, &batch.screens)?;
        Ok(Self {
            selected,
            found,
            highlighted,
            focus,
            pointed,
            held,
            fields,
            popups,
            save_reads_typing_language,
            panels,
            presented,
            reading,
            place: Self::place(confined, batch.place_of)?,
            miniatures,
            previews,
            screens,
            free_texts: Self::free_texts(confined, &batch.free_texts)?,
            attached: batch.attachments.then(|| listed(confined)).transpose()?,
        })
    }

    /// [`Query::PageGeometry`] of `page`, where the batch named one (ADR 10055).
    fn place(
        confined: &mut Confined,
        page: Option<usize>,
    ) -> Result<Option<(usize, [f32; 4])>, ConfinedError> {
        let Some(page) = page else {
            return Ok(None);
        };
        Ok(match confined.query(Query::PageGeometry(page))? {
            Reply::Geometry(geometry) => Some((page, viewer_accessibility::corners(geometry))),
            _ => None,
        })
    }

    /// [`Query::FreeTextAt`] at each of `asked` (ADR 8429).
    fn free_texts(
        confined: &mut Confined,
        asked: &[(f32, f32)],
    ) -> Result<Vec<FreeTextAt>, ConfinedError> {
        asked
            .iter()
            .map(|&at| {
                let found = match confined.query(Query::FreeTextAt { at })? {
                    Reply::FreeText {
                        annotation,
                        text,
                        ink,
                    } => Some((annotation, text, ink)),
                    _ => None,
                };
                Ok((at, found))
            })
            .collect()
    }

    /// [`Query::Screen`] of each of `asked`, the annotations a picture or a poster is held up over
    /// (ADR 5357). Every exchange while one is: a scroll, a zoom or a turn moves its rectangle or
    /// takes its page off the screen, and the frame this exchange carries is the one the picture
    /// goes over.
    fn screens(
        confined: &mut Confined,
        asked: &[ObjectId],
    ) -> Result<Vec<(ObjectId, [f32; 8])>, ConfinedError> {
        let mut screens = Vec::with_capacity(asked.len());
        for &annotation in asked {
            if let Reply::Screen(quad) = confined.query(Query::Screen(annotation))? {
                screens.push((annotation, quad));
            }
        }
        Ok(screens)
    }

    /// The pages whose rows this exchange answered.
    pub(crate) fn miniature_pages(&self) -> impl Iterator<Item = usize> + '_ {
        self.miniatures.iter().map(|miniature| miniature.page)
    }

    /// Whether this exchange carried §14.7's reading answers.
    pub(crate) const fn has_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Where `page` was in the viewport after this exchange's commands, where it was asked.
    pub(crate) fn place_of(&self, page: usize) -> Option<[f32; 4]> {
        self.place
            .filter(|(asked, _)| *asked == page)
            .map(|(_, place)| place)
    }

    /// What this exchange answered about `page`'s row, where it was asked.
    fn miniature(&self, page: usize) -> Option<&Miniature> {
        self.miniatures
            .iter()
            .find(|miniature| miniature.page == page)
    }

    /// Table 29's `/PageMode` and §12.3.5's collection, asked of the worker's viewer, read by
    /// `viewer_host::panel::Tab::at_opening` as the in-process window reads its own (ADR 5317).
    fn opening_panel(confined: &mut Confined) -> Result<OpensOn, ConfinedError> {
        let mode = match confined.query(Query::Opening)? {
            Reply::Opening(opening) => opening.mode,
            _ => pdf_model::viewer_preferences::PageMode::default(),
        };
        let collection = match confined.query(Query::Collection)? {
            Reply::Collection { collection, .. } => Some(collection),
            _ => None,
        };
        Ok(OpensOn(Tab::at_opening(mode, collection.as_deref())))
    }

    /// The panel the document opens on, where this exchange carried the question.
    pub(crate) const fn presented(&self) -> Option<OpensOn> {
        self.presented
    }

    /// The widget the worker's focus is on, where the view shows it.
    pub(crate) fn focused(&self) -> Option<ObjectId> {
        self.focus.map(|(widget, _)| widget)
    }

    /// The panels whose answers this exchange carried.
    pub(crate) fn panels_carried(&self) -> &[Tab] {
        self.panels.as_ref().map_or(&[], |panels| &panels.carried)
    }

    /// The files panel's rows, by `viewer_host::panel::files_panel` as the in-process window
    /// builds them, where this exchange carried the panels' answers.
    pub(crate) fn file_rows(&self) -> Option<Vec<PanelRow>> {
        let panels = self.panels.as_ref()?;
        let arranged = panels
            .collection
            .as_ref()
            .map(|(collection, initial, order)| (&**collection, initial, order.as_slice()));
        Some(viewer_host::panel::files_panel(
            &panels.files,
            &panels.external,
            arranged,
        ))
    }

    /// §12.3.5's collection, where this exchange carried the panels' answers and the document
    /// states one.
    pub(crate) fn collection(&self) -> Option<&pdf_model::collection::Collection> {
        let (collection, _, _) = self.panels.as_ref()?.collection.as_ref()?;
        Some(collection)
    }

    /// §12.3.6's previews this exchange answered, by key.
    pub(crate) fn previews(&self) -> impl Iterator<Item = (&str, Option<&pdf_render::Image>)> {
        self.previews.iter().map(|(name, preview)| {
            (
                name.as_str(),
                preview.as_ref().map(|thumbnail| &thumbnail.image),
            )
        })
    }

    /// What the worker answered about the point the last batch carried, where it carried one.
    pub(crate) fn pointed(&self) -> Option<&Pointed> {
        self.pointed.as_ref()
    }

    /// Whether the worker was asked what can be held at `at`, whatever it answered: until it was,
    /// a press there in `e`'s mode cannot yet be told from a press on nothing (ADR 8397).
    pub(crate) fn asked_what_is_held_at(&self, at: (f32, f32)) -> bool {
        self.pointed
            .as_ref()
            .is_some_and(|pointed| pointed.at == at && pointed.annotation != Holdable::Unasked)
    }

    /// Whether the worker was asked [`Query::FreeTextAt`] at `at`, whatever it answered: until it
    /// was, a press there cannot yet be told from a press on the page (ADR 8429).
    pub(crate) fn asked_free_text_at(&self, at: (f32, f32)) -> bool {
        self.free_texts.iter().any(|(asked, _)| *asked == at)
    }

    /// The names a removal is chosen from, where this exchange asked for them (ADR 8493).
    pub(crate) fn detachable(&self) -> Option<Vec<String>> {
        self.attached.as_deref().map(attaching::names_of)
    }

    /// The selected text, where anything is selected.
    #[cfg(test)]
    pub(crate) fn selected_text(&self) -> Option<&str> {
        self.selected.as_ref().map(|(text, _)| text.as_str())
    }
}

impl Answering for Heard {
    /// Always an answer: this window decides nothing out of a silence yet, and a question its worker was not
    /// asked is [`Answer::None`] here (ADR 10459).
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Ok(match query {
            Query::Selection => match &self.selected {
                Some((text, quads)) => Answer::Selected(Selected {
                    text: Cow::Borrowed(text),
                    quads: quads.clone(),
                }),
                None => Answer::None,
            },
            // Only the needle that was asked: a needle typed since is answered by the next batch,
            // and an answer about another needle would draw the wrong word's places.
            Query::Find(needle) => match &self.found {
                Some((asked, occurrences)) if asked == needle => Answer::Found(occurrences.clone()),
                _ => Answer::None,
            },
            Query::Highlight => Answer::Highlighted(self.highlighted.clone()),
            Query::Focus => match self.focus {
                Some((object, quad)) => Answer::Focus { object, quad },
                None => Answer::None,
            },
            // Only the point that was asked, for the needle's reason: an answer about another
            // point would put a link's cursor over a picture.
            Query::LinkAt(at) => match &self.pointed {
                Some(pointed) if pointed.at == at => Answer::Link(pointed.link),
                _ => Answer::None,
            },
            Query::TextAt(at) => match &self.pointed {
                Some(pointed) if pointed.at == at => Answer::OverText(pointed.text),
                _ => Answer::None,
            },
            Query::FieldAt(at) => match &self.pointed {
                Some(Pointed {
                    at: asked,
                    field: Some((name, value)),
                    ..
                }) if *asked == at => Answer::Field {
                    name: name.clone(),
                    value: value.clone(),
                },
                _ => Answer::None,
            },
            Query::Annotation(holding) => self.holding(holding),
            // Only a point that was asked, for the pointer's questions' reason: an answer about
            // another point would put the editor up on the wrong annotation.
            Query::FreeTextAt { at } => self
                .free_texts
                .iter()
                .find(|(asked, _)| *asked == at)
                .and_then(|(_, found)| found.as_ref())
                .map_or(Answer::None, |(annotation, text, ink)| Answer::FreeText {
                    annotation: *annotation,
                    text: text.clone(),
                    ink: *ink,
                }),
            // Only the annotations the batch asked about, as the pointer's questions are: a clip
            // started since is placed by the next exchange (ADR 5357).
            Query::Screen(annotation) => self
                .screens
                .iter()
                .find(|(asked, _)| *asked == annotation)
                .map_or(Answer::None, |(_, quad)| Answer::Screen(*quad)),
            Query::Fields => Answer::Fields(self.fields.clone()),
            Query::Popups => Answer::Popups(self.popups.clone()),
            Query::SaveReadsTypingLanguage => {
                Answer::SaveReadsTypingLanguage(self.save_reads_typing_language)
            }
            Query::Outline
            | Query::Layers
            | Query::Articles
            | Query::Properties
            | Query::TitleOnThePage => self
                .panels
                .as_ref()
                .map_or(Answer::None, |panels| panels.answer(query)),
            // A row's label first, then the reading's: both are the worker's answer about the
            // same page, asked in the same exchange where both were.
            Query::PageLabel(page) => match self
                .miniature(page)
                .and_then(|miniature| miniature.label.as_ref())
            {
                Some(label) => Answer::Label(label.clone()),
                None => self
                    .reading
                    .as_ref()
                    .map_or(Answer::None, |reading| reading.answer(query)),
            },
            Query::Thumbnail(page) => self
                .miniature(page)
                .and_then(|miniature| miniature.thumbnail.clone())
                .map_or(Answer::None, Answer::Thumbnail),
            Query::CurrentPage
            | Query::AccessibilityTree
            | Query::Reports
            | Query::Readback
            | Query::PageGeometry(_) => self
                .reading
                .as_ref()
                .map_or(Answer::None, |reading| reading.answer(query)),
            _ => Answer::None,
        })
    }
}

impl ReadingAnswers {
    /// The held answer to one of the six questions, lent as the in-process viewer lends it.
    fn answer(&self, query: Query<'_>) -> Answer<'_> {
        match query {
            Query::CurrentPage => match &self.page {
                Some((document, index, label, of)) => Answer::Page {
                    document: *document,
                    index: *index,
                    label: label.clone(),
                    of: *of,
                },
                None => Answer::None,
            },
            Query::AccessibilityTree => Answer::Accessibility(
                self.structures
                    .iter()
                    .map(|structure| PageStructure {
                        page: structure.page,
                        nodes: structure.nodes.clone(),
                        widgets: structure.widgets.clone(),
                        tagging: structure.tagging,
                        drawn: structure.drawn.clone(),
                        cut: structure.cut,
                    })
                    .collect(),
            ),
            Query::Reports => Answer::Reports(
                self.reports
                    .iter()
                    .map(|reported| PageReports {
                        page: reported.page,
                        notes: Cow::Borrowed(&reported.notes),
                    })
                    .collect(),
            ),
            Query::Readback => Answer::Readback(
                self.readback
                    .iter()
                    .map(|short| PageReadback {
                        page: short.page,
                        shortfall: short.shortfall,
                    })
                    .collect(),
            ),
            // Only the pages the structure answer was about, which are the pages a reading asks.
            Query::PageLabel(page) => self
                .pages
                .iter()
                .find_map(|(at, label, _)| (*at == page).then_some(label.as_ref()).flatten())
                .map_or(Answer::None, |label| Answer::Label(label.clone())),
            Query::PageGeometry(page) => self
                .pages
                .iter()
                .find_map(|(at, _, geometry)| (*at == page).then_some(*geometry).flatten())
                .map_or(Answer::None, Answer::Geometry),
            _ => Answer::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Answer, Query};
    use viewer_host::answering::{Answering, marked};

    use super::{Heard, Holdable, Pointed};

    const QUAD: [f32; 8] = [1.0, 1.0, 9.0, 1.0, 9.0, 5.0, 1.0, 5.0];

    /// The held answers read as the in-process viewer's would, and a needle the worker was not
    /// asked about has no places.
    #[test]
    fn held_answers_lend_back_as_the_viewer_s_own() {
        let heard = Heard {
            selected: Some(("Hello".to_owned(), vec![QUAD])),
            found: Some(("Hello".to_owned(), vec![vec![QUAD]])),
            highlighted: Vec::new(),
            focus: None,
            pointed: None,
            held: None,
            fields: Vec::new(),
            popups: Vec::new(),
            save_reads_typing_language: false,
            panels: None,
            presented: None,
            reading: None,
            place: None,
            miniatures: Vec::new(),
            previews: Vec::new(),
            screens: Vec::new(),
            free_texts: Vec::new(),
            attached: None,
        };
        let Answer::Selected(selected) = heard.query(Query::Selection) else {
            panic!("a held selection is answered");
        };
        assert_eq!(
            (&*selected.text, selected.quads.as_slice()),
            ("Hello", &[QUAD][..])
        );
        assert_eq!(marked(&heard, "Hello").matches, vec![QUAD]);
        assert_eq!(marked(&heard, "Help").matches, Vec::<[f32; 8]>::new());
        assert!(matches!(
            Heard::default().query(Query::Selection),
            Answer::None
        ));
    }

    /// The positional answers are the point's that was asked, and no other point's: a pointer
    /// that has moved on since is answered by the next exchange, not by this one (ADR 5101).
    #[test]
    fn positional_answers_are_for_the_point_asked_only() {
        use pdf_model::view::{FieldName, QualifiedName};

        let name = FieldName {
            qualified: QualifiedName::root("name"),
            alternative: Some("Your name".to_owned()),
        };
        let heard = Heard {
            pointed: Some(Pointed {
                at: (10.0, 20.0),
                link: true,
                text: false,
                field: Some((name.clone(), None)),
                annotation: Holdable::Unasked,
            }),
            ..Heard::default()
        };
        assert!(matches!(
            heard.query(Query::LinkAt((10.0, 20.0))),
            Answer::Link(true)
        ));
        assert!(matches!(
            heard.query(Query::TextAt((10.0, 20.0))),
            Answer::OverText(false)
        ));
        assert_eq!(viewer_host::field_at(&heard, (10.0, 20.0)), Some(name));
        assert_eq!(
            viewer_host::Under::at(&heard, (10.0, 20.0)),
            viewer_host::Under::Link
        );
        for elsewhere in [
            Query::LinkAt((10.0, 21.0)),
            Query::TextAt((11.0, 20.0)),
            Query::FieldAt((0.0, 0.0)),
        ] {
            assert!(matches!(heard.query(elsewhere), Answer::None));
        }
        assert_eq!(
            viewer_host::Under::at(&heard, (11.0, 20.0)),
            viewer_host::Under::Nothing
        );
    }
}
