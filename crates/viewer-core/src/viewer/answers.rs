//! What the viewer answers when asked: [`Viewer::query`] and the printed-page and layer answers it
//! assembles from the open documents. Nothing here changes the state.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use pdf_model::optional_content::{ListMode, OptionalContent, Presented};
use pdf_render::TargetSpec;
use pdf_syntax::ObjectId;

#[cfg(doc)]
use super::pointer::attached_files;
use super::{DocumentId, MAX_PIXELS, Viewer};
use crate::interact;
use crate::open::Open;
use crate::query::{Answer, FrameView, Layer, PageReadback, PageReports, PageText, Query};
use crate::readback::ReadbackCache;

impl Viewer {
    /// Whether the reader's level has Table 99's `/Locked` stand in the panel, where a locked
    /// group's switch is then not offered (ADR 4008).
    pub(super) fn layer_locks_stand(&self, open: &Open) -> bool {
        self.restrictions
            .under(open.restrictions)
            .level(pdf_model::restriction::Operation::SwitchLockedLayer)
            == crate::RestrictionLevel::On
    }

    /// What one open document's readback cache is holding, or `None` for a document that is not
    /// open.
    ///
    /// An instrument rather than a [`Query`], and the difference is what each is for: a `Query`
    /// is a question a host asks in order to *draw* something, and six consumers plus a wire
    /// protocol match that enum exhaustively. This answers a question about the program's own
    /// memory, which no interface displays and which `--trace=search` and
    /// `viewer-core/examples/find_cost` print. `CLAUDE.md`'s rule about a budget is that it be
    /// legible as well as bounded, and this is the legible half.
    #[must_use]
    pub fn readback_cache(&self, document: DocumentId) -> Option<ReadbackCache> {
        self.documents
            .get(&document)
            .map(|open| open.readbacks.report())
    }

    /// Answers a question about the viewer's state without changing any of it.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per variant of this crate's own question enum, and the count is that \
                  enum's. Splitting it would put half the vocabulary in another function and lose \
                  what the exhaustive match is here for: the compiler naming the question nobody \
                  answered"
    )]
    pub fn query(&self, query: Query<'_>) -> Answer<'_> {
        // Every document's, before the focused one is looked for: a timer runs in a document
        // behind another, and a window with none in front still owes it its ticks (ADR 1702).
        if matches!(query, Query::TimerDue) {
            // A print job holds every timer still, and a host is owed no tick until it ends
            // (ADR 4363).
            if self.printing() {
                return Answer::TimerDue(None);
            }
            // A form `XObject` clip's end is owed a tick as a script's timer is (ADR 4179).
            return Answer::TimerDue(
                self.documents
                    .values()
                    .filter_map(|open| open.view.timer_due())
                    .chain(
                        self.documents
                            .values()
                            .filter_map(super::media::form_clip_due),
                    )
                    .min(),
            );
        }
        let (Some(id), Some(open)) = (self.focused, self.focused()) else {
            return Answer::None;
        };
        match query {
            Query::PageCount => Answer::Count(open.page_count),
            Query::CurrentPage => Answer::Page {
                document: id,
                index: open.page_index,
                label: label(open, open.page_index),
                of: open.page_count,
            },
            Query::PageGeometry(index) => self
                .shown_geometry(open, id, index)
                .map_or(Answer::None, Answer::Geometry),
            // The three as this crate holds them, settled: `Viewer::handle` clamps the scroll at
            // the end of every command, so what a host reads here is where the reader is rather
            // than where the last message asked for them to be.
            Query::View => Answer::View(open.viewing()),
            // Cloned rather than lent, since ADR 0247: every consumer cloned it anyway, because a
            // panel outlives the query that filled it. Measured by
            // `viewer-host --example outline_census`, median of five: ISO 32000-2's own outline
            // is 988 items and the whole answer takes **80.7 µs**; the five-page application
            // note's fourteen take **481 ns**. Against ADR 0246's 3.66 ms to build the three
            // panel models those 988 rows go into, the clone is 2% of what a host does with it.
            Query::Outline => Answer::Outline(open.outline().clone()),
            Query::Layers => Answer::Layers(layers(open, self.layer_locks_stand(open))),
            // The log's view rather than the file's (ADR 0814): a file attached this sitting is
            // in the list before anything is saved, and
            // one detached is out of it. `ViewState::attachments` says which home the list is.
            Query::Attachments => Answer::Attachments(attachments_in_view(open)),
            Query::ExternalFiles => Answer::ExternalFiles(external_files_in_view(open)),
            // Read at first use rather than at launch (`Open::articles`). Two of the 974 corpus
            // documents state a `/Threads` entry at all, one of them an empty array and one a
            // null, so a list built at launch would be empty 999 times in a thousand.
            Query::Articles => Answer::Articles(open.articles().threads.clone()),
            // Read on demand for the same reason: not one of the 974 corpus documents states a
            // `/Collection`, and a read at launch would walk a folder tree that is never there.
            Query::Collection => collection(open),
            Query::PageLabel(index) => label(open, index).map_or(Answer::None, Answer::Label),
            Query::Thumbnail(index) => open
                .pages()
                .get(index)
                .and_then(|page| pdf_model::thumbnail::read(&open.document, &page.dict))
                .and_then(Result::ok)
                .map_or(Answer::None, Answer::Thumbnail),
            Query::AttachmentPreview(name) => {
                attachment_preview(open, name).map_or(Answer::None, Answer::Thumbnail)
            }
            // §7.6.4.2's bit 3 was asked by `Command::Print`, so this answers only inside the
            // grant that command made: no job, no page. The interpretation is fresh and not kept
            // — a print job asks for each page once, and a thousand-page document's lists would
            // otherwise sit in this crate for as long as the document is open.
            Query::PrintPage(index) => open
                .printing
                .and_then(|sheet| print_page(open, index, sheet))
                .map_or(Answer::None, |page| Answer::PrintPage(Box::new(page))),
            // The page dictionary's own extent, read through `Open::page`, which under
            // `Purpose::Print` has put the page onto `/PrintArea`'s boundary: the page
            // `print_page` would interpret, and no interpretation. Not `Open::page_size`, whose
            // answer for a page on the screen is the list drawn there, which may predate the grant.
            Query::PrintSize(index) => open
                .printing
                .and_then(|_| open.page_to_print(index))
                .map_or(Answer::None, |page| {
                    Answer::PrintSize(pdf_model::content::displayed_size(&page))
                }),
            Query::LinkAt(at) => Answer::Link(
                self.user_space(open, at)
                    .and_then(|(page, (x, y))| interact::link_at(open, page, x, y))
                    .is_some(),
            ),
            // Against the interpretation already held for the page under the point, never a
            // fresh one: a pointer move that interpreted a page would put a page's whole cost on
            // the pointer, and a page not yet interpreted has no glyph a person could be over.
            Query::TextAt(at) => Answer::OverText(
                self.page_point(open, at)
                    .is_some_and(|(page, point)| open.text_at(page, point)),
            ),
            Query::FieldAt(at) => self
                .user_space(open, at)
                .and_then(|(page, (x, y))| {
                    let object = open.placed_page(page)?;
                    pdf_model::view::field_at_in_view(&open.document, object, &open.view, x, y)
                })
                .map_or(Answer::None, |name| {
                    // The value is the *view*'s and the names are the document's, which is why
                    // they are gathered here rather than inside `field_at`: `pdf_model::view`'s
                    // walk knows the widget and this knows what has been typed into it.
                    // The characters and whether they *are* the characters, from one reading:
                    // a host that asked twice could be told the string is the field's own after
                    // being handed the bullets. ADR 0247.
                    let value = open.view.field_value(&open.document, &name.qualified);
                    Answer::Field { name, value }
                }),
            Query::Fields => Answer::Fields(self.form_fields(open)),
            Query::Caret { at, offset } => self
                .caret(open, at, offset)
                .map_or(Answer::None, |(from, to)| Answer::Caret { from, to }),
            Query::Offset { at, point } => self
                .offset(open, at, point)
                .map_or(Answer::None, Answer::Offset),
            Query::FieldSelection { at, from, to } => self
                .field_selection(open, at, (from, to))
                .map_or(Answer::None, Answer::FieldSelection),
            Query::FreeTextAt { at } => self
                .user_space(open, at)
                .and_then(|(page, (x, y))| {
                    let object = open.placed_page(page)?;
                    let (annotation, text) =
                        open.view.free_text_at(&open.document, object, x, y)?;
                    let ink = open.view.free_text_ink(&open.document, object, x, y)?;
                    Some((annotation, text, ink))
                })
                .map_or(Answer::None, |(annotation, text, ink)| Answer::FreeText {
                    annotation,
                    text,
                    ink,
                }),
            Query::Annotation(holding) => {
                self.held_annotation(open, holding)
                    .map_or(Answer::None, |(annotation, quad)| Answer::Annotation {
                        annotation,
                        quad,
                    })
            }
            Query::Measure(points) => {
                self.measured(open, points)
                    .map_or(Answer::None, |(traced, located)| Answer::Measured {
                        traced,
                        located,
                    })
            }
            Query::Dirty => Answer::Dirty(open.dirty()),
            Query::SaveReadsTypingLanguage => Answer::SaveReadsTypingLanguage(
                open.view.save_reads_typing_language(&open.document),
            ),
            Query::TimerDue => Answer::None,
            Query::Properties => {
                let about = open.view.about_the_document(&open.document);
                Answer::Properties {
                    information: about.information,
                    metadata: about.metadata,
                }
            }
            Query::HiddenAnnotations => Answer::HiddenAnnotations(open.view.annotations_hidden()),
            Query::TitleOnThePage => open
                .readback(0)
                .and_then(|page| crate::select::largest_line(&page.text, &page.placed))
                .map_or(Answer::None, Answer::Label),
            // The arrangement the document opened at, which is the reader's where the document
            // states none (ADR 11241).
            Query::Opening => {
                let mut opening = pdf_model::viewer_preferences::Opening::read(&open.document);
                if open.stated_layout.is_none() {
                    opening.layout = self.layout_where_unstated;
                }
                Answer::Opening(opening)
            }
            Query::Preferences => Answer::Preferences(
                pdf_model::viewer_preferences::ViewerPreferences::read(&open.document),
            ),
            Query::Find(needle) => Answer::Found(self.found(open, needle)),
            Query::Focus => self
                .focus_quad(open)
                .map_or(Answer::None, |(object, quad)| Answer::Focus {
                    object,
                    quad,
                }),
            Query::Screen(object) => self
                .screen_quad(open, object)
                .map_or(Answer::None, Answer::Screen),
            Query::Highlight => Answer::Highlighted(self.highlight_quads(open)),
            Query::Popups => Answer::Popups(self.popup_windows(open)),
            Query::Selection => self.selected(open).map_or(Answer::None, Answer::Selected),
            Query::LogicalSelection => {
                Self::logical_selection(open).map_or(Answer::None, Answer::LogicalSelection)
            }
            // `Answer::None` for a tier-2 host, which hands back no pixels at all, and a list —
            // possibly empty — for a tier-1 host. The two are told apart by the same flag the
            // pixel budget is: a host that has answered `Rendered::Presented` holds its own.
            //
            // **A page the host answered `Rendered::Listed` for is simply not in the list**, and
            // that is the answer rather than an omission: this crate is holding no pixels of it
            // because the host took its display list, and the host knows which pages those are —
            // it said so. What matters is that the question goes on being answered for the
            // page's neighbours, which is what `Rendered::Presented` could not have left true.
            Query::Frame if !self.holds_rasters => Answer::None,
            Query::Frame => Answer::Frame(
                open.on_screen
                    .iter()
                    .filter_map(|on_screen| {
                        Some(FrameView {
                            page: on_screen.page,
                            raster: on_screen.frame.as_ref()?,
                            origin: on_screen.origin,
                        })
                    })
                    .collect(),
            ),
            Query::AccessibilityTree => Answer::Accessibility(self.accessibility(open)),
            // One entry per page the arrangement is showing and this crate has read — the same
            // population `Answer::Frame` and `Query::PageGeometry` answer over, and the same
            // reason: a host given the current page's sentences for a screen holding four would
            // be reassuring a person about three pages nothing looked at.
            Query::Reports => Answer::Reports(
                open.on_screen
                    .iter()
                    .filter_map(|on_screen| {
                        Some(PageReports {
                            page: on_screen.page,
                            notes: Cow::Borrowed(&on_screen.interpreted.as_ref()?.reports),
                        })
                    })
                    .collect(),
            ),
            // An **empty list** rather than a tally of zeroes where no page has been interpreted:
            // "nothing was lost" and "nothing has been read yet" are different answers, and a
            // host that showed the first for the second would be reassuring a person about a
            // page it has not looked at. `Answer::None` stays what it is for every question here
            // — no document is focused.
            // Not of a page shown as an older state of the document had it (ADR 10181): nothing of the
            // page as it stands has been read, and its counts come with the read that is out.
            Query::Readback => Answer::Readback(
                open.on_screen
                    .iter()
                    .filter(|on_screen| on_screen.behind.is_none())
                    .filter_map(|on_screen| {
                        Some(PageReadback {
                            page: on_screen.page,
                            shortfall: on_screen.interpreted.as_ref()?.shortfall,
                        })
                    })
                    .collect(),
            ),
            // The same empty list as `Readback`, for its reason.
            Query::Text => Answer::Text(
                open.on_screen
                    .iter()
                    .filter_map(|on_screen| {
                        Some(PageText {
                            page: on_screen.page,
                            text: Cow::Borrowed(&on_screen.readback(open)?.text),
                        })
                    })
                    .collect(),
            ),
            Query::TrustedListReferences => {
                Answer::TrustedListReferences(Cow::Borrowed(&open.about(&self.trust).references))
            }
            Query::Signatures => Answer::Signatures(crate::viewer::signed_revision::named(open)),
            Query::RevocationLocations => {
                Answer::RevocationLocations(Cow::Borrowed(&open.about(&self.trust).revocation))
            }
        }
    }
}

fn print_page(open: &Open, index: usize, sheet: crate::Sheet) -> Option<crate::PrintPage> {
    let read = crate::open::interpret_to_print(open, index)?;
    let after_drawing = read.interpretation.after_drawing();
    // ADR 4340's first check, on every page every job asks for, before anything is spooled:
    // each field's value against what its widget's appearance put on this page. Its losses are
    // said beside the interpretation's own, which carry the page here because a job's reports are
    // read away from the page they came from (ADR 4337).
    let fields = pdf_model::printed::check(
        &open.document,
        &read.object,
        &open.view,
        &read.interpretation,
    );
    // ADR 4337 point 5 counts these by kind, so they are kept apart from the sentences beside them.
    let page_number = index.saturating_add(1);
    let annotations_lost: Vec<String> = read
        .interpretation
        .unsupported
        .iter()
        .filter(|item| matches!(item, pdf_model::Unsupported::Annotation { .. }))
        .map(|item| format!("page {page_number}: {}", crate::report::describe(item)))
        .collect();
    let glyphs = Arc::from(read.interpretation.glyph_marks);
    let images = Arc::from(read.interpretation.image_marks);
    let tiled_fills = Arc::from(read.interpretation.tiled_fills);
    let unmarked_glyphs = read.interpretation.unmarked_glyphs;
    let colours = Arc::from(read.interpretation.colour_marks);
    let colours_in_srgb = read.interpretation.colours_in_srgb;
    let list = Arc::new(read.interpretation.display_list);
    let mut reports: Vec<String> = read
        .reports
        .into_iter()
        .map(|report| format!("page {page_number}: {report}"))
        .collect();
    reports.extend(fields.iter().filter_map(|field| field.sentence(index)));
    let target = match TargetSpec::for_page(&list, sheet.scale, MAX_PIXELS) {
        Ok(target) => Some(target),
        // Trap 5: a page this crate will not rasterise at the printer's resolution is said out
        // loud rather than handed back as an empty sheet. The sentence is the backend's own,
        // which already names the budget and what was asked of it.
        Err(refusal) => {
            reports.push(crate::PrintPage::will_not_print(page_number, &refusal));
            None
        }
    };
    Some(crate::PrintPage {
        page: index,
        list,
        glyphs,
        images,
        tiled_fills,
        unmarked_glyphs,
        colours,
        colours_in_srgb,
        target,
        reports,
        fields,
        annotations_lost,
        press: pdf_model::output_intent::press_on_page(&open.document, index, &open.view),
        after_drawing,
    })
}

/// §12.3.5's collection, and the document §12.3.5.1's `/D` says to present first.
///
/// The resolution happens here rather than in a host because Table 153's `/D` "identifies an
/// entry in the `EmbeddedFiles` name tree" and that tree is the document's — a panel holding the
/// collection dictionary has no way to tell a `/D` naming a file from a `/D` naming nothing.
/// [`Answer::Collection`] carries both halves for that reason.
///
/// A document presented inside a collection answers with the container's: see
/// [`collection_frame`].
fn collection(open: &Open) -> Answer<'static> {
    match collection_frame(open) {
        Some(container) => collection_of(container, &pdf_model::attachment::attachments(container)),
        None => collection_of(&open.document, &open.view.attachments(&open.document)),
    }
}

/// [`collection`] for one document and the attachments its panel lists.
fn collection_of(
    document: &pdf_syntax::Document,
    attachments: &[pdf_model::attachment::Attachment],
) -> Answer<'static> {
    pdf_model::collection::Collection::read(document).map_or(Answer::None, |collection| {
        let initial = collection.initial_document(document);
        // Table 153's `/Sort` is a `shall` about the order rows stand in, and the values it
        // orders by need both the document and the attachments — so it is resolved once here
        // rather than by each panel that draws the list (ADR 1168).
        let order = pdf_model::collection::sorted_keys(document, &collection, attachments)
            .unwrap_or_default();
        Answer::Collection {
            collection,
            initial,
            order,
        }
    })
}

/// The collection a document is presented inside, where it is one: the root of its parents, when
/// that root holds a `/Collection` and the document itself holds none.
///
/// §12.3.5.1 presents an embedded document *in the user interface of the collection* — the
/// container "may be the container PDF or one of the embedded documents" that is presented, and
/// the panel goes on listing the collection's files around it. So for such a document the panel's
/// three answers are the container's: [`Query::Collection`], [`Query::Attachments`] and the file a
/// row extracts (ADR 3040). A document that is a collection itself answers for itself.
pub(super) fn collection_frame(open: &Open) -> Option<&Arc<pdf_syntax::Document>> {
    let container = open.parents.first()?;
    (!holds_collection(&open.document) && holds_collection(container)).then_some(container)
}

/// Whether the catalog states §12.3.5's `/Collection`: one lookup, for the panel's every answer.
fn holds_collection(document: &pdf_syntax::Document) -> bool {
    document
        .catalog()
        .is_ok_and(|catalog| catalog.get("Collection").is_some())
}

/// §12.4.2's label for a page, where the document states one — an empty one included.
///
/// ISO 32000-2 §12.4.2 Table 161, of `/S`:
///
/// > There is no default numbering style; if no S entry is present, page labels shall consist
/// > solely of a label prefix with no numeric portion. ... (If the P entry is also missing or
/// > empty, the page label is an empty string.)
///
/// So a range with neither `/S` nor `/P`, or with an empty `/P`, labels its pages with the empty
/// string, and that is the label rather than the absence of one: answering [`None`] would hand
/// the page to a host's own "Page n" for pages the document has labelled (ADR 2814).
pub(super) fn label(open: &Open, index: usize) -> Option<String> {
    open.label(index)
}

/// §8.11.4.3's `/Order`, turned into what a layer panel shows.
///
/// **Table 99's `/ListMode` is applied here and nowhere else**, because it is the one entry of
/// that table whose answer depends on the window rather than on the file:
///
/// > A name specifying which optional content groups in the Order array shall be displayed to
/// > the user. Valid values shall be: AllPages Display all groups in the Order array.
/// > VisiblePages Display only those groups in the Order array that are referenced by one or
/// > more visible pages.
///
/// "One or more visible pages" are the pages the window's arrangement shows — every page of a
/// two-page or continuous layout that is on the screen, as Table 197's `/PV` takes them (ADR
/// 2814, ADR 2967).
/// `pdf_model` supplies the half that is about the file, `groups_referenced_by`, and this
/// supplies the half that is about the window. One corpus document states the entry (`visibility_expressions.pdf`, on a scan of every
/// uncompressed `/ListMode` in all 974), and it states `VisiblePages`.
///
/// A collection whose children all disappear disappears with them: §8.11.4.3 makes a label
/// "non-selectable" and a heading over nothing is not what the clause asked to be displayed.
fn layers(open: &Open, locks_stand: bool) -> Vec<Layer> {
    let Some(content) = open.view.optional_content() else {
        return Vec::new();
    };
    let shown = match content.list_mode() {
        ListMode::AllPages => None,
        // Every page placed on the screen; where nothing is placed yet no page is known to be
        // visible, and every group is listed until one is.
        ListMode::VisiblePages => (!open.on_screen.is_empty()).then(|| {
            open.on_screen
                .iter()
                .flat_map(|shown| {
                    pdf_model::optional_content::groups_referenced_by(&open.document, &shown.object)
                })
                .collect()
        }),
    };
    let language = pdf_model::structure::document_language(&open.document);
    build_layers(
        open,
        content,
        content.presentation(),
        language.as_deref(),
        shown.as_ref(),
        locks_stand,
    )
}

/// Every group Table 99's `/Order` lists, in its order and through its nesting, with the state it
/// stands at: what a list of layers shows that a command may have moved (ADR 9769).
pub(super) fn layer_states(
    content: &OptionalContent,
) -> impl Iterator<Item = (ObjectId, Option<bool>)> + '_ {
    let mut levels = vec![content.presentation().iter()];
    std::iter::from_fn(move || {
        loop {
            match levels.last_mut()?.next() {
                Some(Presented::Group(group)) => return Some((*group, content.state(*group))),
                Some(Presented::Collection { children, .. }) => levels.push(children.iter()),
                None => {
                    levels.pop();
                }
            }
        }
    })
}

/// One level of `/Order`, and its children.
///
/// `language` is the catalog's `/Lang`, which §14.9.2.1 gives "names for optional content
/// groups" wherever an escape does not override it. `shown` is `None` where every group is
/// displayed, and the set a page references where `/ListMode` is `VisiblePages`. `locks_stand` is
/// whether the reader's level for Table 99's `/Locked` is `on` (ADR 4008).
fn build_layers(
    open: &Open,
    content: &OptionalContent,
    entries: &[Presented],
    language: Option<&str>,
    shown: Option<&BTreeSet<ObjectId>>,
    locks_stand: bool,
) -> Vec<Layer> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Presented::Group(group) => {
                if shown.is_some_and(|shown| !shown.contains(group)) {
                    return None;
                }
                let name = content.name(&open.document, *group);
                // A group stating no `/Name` has no text the document wrote, so no language
                // either: the panel names it by its object instead.
                let languages = if name.is_some() {
                    pdf_model::structure::language_runs(
                        language,
                        content.name_languages(&open.document, *group),
                    )
                } else {
                    Vec::new()
                };
                Some(Layer::Group {
                    group: *group,
                    name,
                    languages,
                    // A group `/Order` names but `/OCGs` does not is not a group this document
                    // configured, and Table 99 does not say what it is. It reads as on, which is
                    // what content governed by no group is.
                    on: content.state(*group).unwrap_or(true),
                    // The lock as the reader's level stands: a host builds the switch
                    // insensitive only where a press would be refused (ADR 4008).
                    locked: content.is_locked(*group) && locks_stand,
                })
            }
            Presented::Collection {
                label,
                label_languages,
                children,
            } => {
                let children = build_layers(open, content, children, language, shown, locks_stand);
                if shown.is_some() && children.is_empty() {
                    return None;
                }
                Some(Layer::Collection {
                    label: label.clone(),
                    languages: if label.is_some() {
                        pdf_model::structure::language_runs(language, label_languages.clone())
                    } else {
                        Vec::new()
                    },
                    children,
                })
            }
        })
        .collect()
}

/// What the attachments panel lists: the document's files, and §14.13.4's files of the page in
/// view.
///
/// §14.13.4 states the second population and states it of a *page*:
///
/// > One or more files may be associated with any PDF page by including a file specification
/// > dictionary (7.11.3, "File specification dictionaries") for each file as one of the members
/// > of the array value of the AF key in the appropriate page dictionary (7.7.3.3, "Page
/// > objects"). The relationship that the associated files have to the page is supplied by the
/// > AFRelationship key in each file specification dictionary.
///
/// **The page in view rather than every page, until a person opens the list** — then
/// [`carried_elsewhere`] adds the rest, read on a thread the host chooses (ADR 11687). Before that
/// it is principle 2:
/// A panel listing every page's associated files has to walk the whole page tree, which is what
/// `CLAUDE.md` forbids on the launch path and what every host would pay for, since each of them
/// asks [`Query::Attachments`] when a document opens — the same measurement ADR 0295 took for
/// §12.5.6.15's annotations, 78 to 123 ms cold over ISO 32000-2's 1023 pages. The page the reader
/// is on is a page this crate has already built, so the entry costs one dictionary lookup, and
/// the panel follows the reader exactly as `attached_files` follows the pointer.
///
/// `pdf_model::attachment::associated` had no caller anywhere in this tree that handed it a page
/// dictionary, which is the shape §14.13.3's catalog `/AF` and §12.5.6.15's `/FS` were both in
/// before a consumer reached them: a reading that exists, a row that calls it implemented, and a
/// payload no panel could list. ADR 1186.
///
/// **§13.7.2.3.2's assets of the page's rich media annotations join it, for the same reason and
/// at the same cost**: each is an embedded file a person may save and no player can use, so the
/// owner's A631 lists them here under the existing level for embedded files, and an annotation is
/// on a page, so a document-wide list would be the walk above (ADR 2399).
///
/// **So do the files the page's annotations carry** — §12.5.6.15's `/FS` and §14.13.9's `/AF`,
/// the files [`attached_files`] finds under a click — because a click only offers them: storing
/// one is a person choosing its row here (ADR 4032). The cost is two more lookups per annotation
/// of a page already built.
///
/// One payload named twice is one file, deduplicated by the stream's identity as
/// `attachment::attachments` and [`attached_files`] both do it. [`crate::Command::Extract`] looks a
/// name up in this same list, so every file the panel shows comes out by its name — **and each
/// name is a key no other row holds**: Table 43's `/UF` is a name for a person and not an identity,
/// so two files that show one name would be two rows saving the first. A name met again is keyed
/// `name (2)`, `name (3)` and so on, in the list's own order, which leaves every `/EmbeddedFiles`
/// key, listed first, as the tree states it (ADR 4033).
pub(super) fn attachments_in_view(open: &Open) -> Vec<pdf_model::attachment::Attachment> {
    // A document presented inside a collection lists the collection's files (ADR 3040).
    if let Some(container) = collection_frame(open) {
        return distinct_keys(pdf_model::attachment::attachments(container));
    }
    let mut out = open.view.attachments(&open.document);
    let Some(page) = open.page(open.page_index) else {
        return distinct_keys(out);
    };
    let mut seen: HashSet<*const pdf_syntax::Stream> =
        out.iter().map(|file| Arc::as_ptr(&file.stream)).collect();
    let on_the_page = carried_by_the_page(open, &page);
    for file in on_the_page.into_iter().chain(carried_elsewhere(open)) {
        if seen.insert(Arc::as_ptr(&file.stream)) {
            out.push(file);
        }
    }
    distinct_keys(out)
}

/// What the whole document carries beyond the catalog, once a person opened the list
/// ([`crate::Viewer::look_at_every_file`]); nothing before.
///
/// The catalog's own are left to `ViewState::attachments`, which knows the ones a person detached,
/// and the files of an annotation a person deleted are left out as [`carried_by_the_page`] leaves
/// them.
fn carried_elsewhere(open: &Open) -> Vec<pdf_model::attachment::Attachment> {
    use pdf_model::attachment::everywhere::Home;
    use pdf_model::attachment::linked::Carrier;

    let Some(every) = open
        .every_file
        .as_ref()
        .filter(|every| Arc::ptr_eq(&every.of, &open.document))
    else {
        return Vec::new();
    };
    let deleted: Vec<_> = open
        .view
        .removed()
        .filter_map(|(annotation, _)| {
            let annotation = open.document.get(annotation);
            Some(carried_by(open, annotation.as_dict()?))
        })
        .flatten()
        .collect();
    every
        .found
        .iter()
        .filter(|found| match found.home {
            Home::Document => false,
            Home::FileAttachment | Home::On(Carrier::Annotation) => !deleted
                .iter()
                .any(|file| Arc::ptr_eq(&file.stream, &found.attachment.stream)),
            Home::On(_) | Home::StructureElement => true,
        })
        .map(|found| found.attachment.clone())
        .collect()
}

/// The embedded files a page carries: §14.13.4's `/AF` of the page itself, then what each of its
/// annotations carries.
///
/// A `/Subtype` and an `/AF` lookup per annotation the first frame has already resolved, and a
/// walk only of a `RichMedia` one's tree: the cost this adds to the launch path's
/// `Query::Attachments`. An annotation a person deleted carries nothing the page still offers.
fn carried_by_the_page(
    open: &Open,
    page: &pdf_model::Page,
) -> Vec<pdf_model::attachment::Attachment> {
    let mut files = pdf_model::attachment::associated(&open.document, &page.dict);
    let annotations = pdf_model::page_annots(&open.document, &page.dict);
    files.extend(
        annotations
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter(|item| {
                item.as_reference()
                    .is_none_or(|annotation| !open.view.is_removed(annotation))
            })
            .flat_map(|item| match open.document.resolve(item).as_dict() {
                Some(annotation) => carried_by(open, annotation),
                None => Vec::new(),
            }),
    );
    files
}

/// Whether the page at `index` carries files that [`attachments_in_view`] or
/// [`external_files_in_view`] lists while it is in view and not otherwise.
///
/// A document presented inside a collection lists the collection's embedded files whichever of its
/// pages is in view.
pub(super) fn page_carries_files(open: &Open, index: usize) -> bool {
    let carries = |page: &pdf_model::Page| {
        !pdf_model::attachment::external_associated(&open.document, &page.dict).is_empty()
            || (collection_frame(open).is_none() && !carried_by_the_page(open, page).is_empty())
    };
    // A page on the screen is built already, which spares a page turn the walk of the page tree.
    match open.on(index) {
        Some(on_screen) => carries(&on_screen.object),
        None => open.page(index).as_ref().is_some_and(carries),
    }
}

/// The files one annotation carries: §12.5.6.15's `/FS` for a file attachment, §14.13.9's `/AF`
/// for any subtype, and §13.7.2.3.2's rich media assets — [`attached_files`]' two and the assets a
/// click on a rich media annotation offers.
fn carried_by(
    open: &Open,
    annotation: &pdf_syntax::Dictionary,
) -> Vec<pdf_model::attachment::Attachment> {
    let mut files = Vec::new();
    if open
        .document
        .get_key(annotation, "Subtype")
        .as_name()
        .map(pdf_syntax::Name::as_bytes)
        == Some(b"FileAttachment")
        && let Some(file) = pdf_model::attachment::of_annotation(&open.document, annotation)
    {
        files.push(file);
    }
    files.extend(pdf_model::attachment::associated(
        &open.document,
        annotation,
    ));
    files.extend(pdf_model::attachment::rich_media::assets(&open.document, annotation).files);
    files
}

/// The list with every name made a key no earlier row holds, as [`attachments_in_view`] says.
fn distinct_keys(
    mut files: Vec<pdf_model::attachment::Attachment>,
) -> Vec<pdf_model::attachment::Attachment> {
    let mut taken = BTreeSet::new();
    for file in &mut files {
        if taken.insert(file.name.clone()) {
            continue;
        }
        // Terminates: `taken` is finite, so some ordinal past its size is free.
        let mut ordinal: usize = 2;
        let key = loop {
            let candidate = format!("{} ({ordinal})", file.name);
            if taken.insert(candidate.clone()) {
                break candidate;
            }
            ordinal = ordinal.saturating_add(1);
        };
        file.name = key;
    }
    files
}

/// §14.13.2's associated files outside the document, from the two places [`attachments_in_view`]
/// lists embedded ones from: §14.13.3's catalog `/AF`, then §14.13.4's `/AF` of the page in view.
/// ISO 32000-2 §14.13.2 states both forms:
///
/// > The file specification for an associated file represents either a file external to the PDF
/// > file or an embedded file stream (see 7.11.4, "Embedded file streams") within the PDF file.
///
/// The same two dictionaries for the same reason: a panel that lists a page's embedded files and
/// not its external ones would be telling a reader the page carries everything it names. The cost
/// is the one `attachments_in_view` already pays — the catalog and a page the core has built, one
/// `/AF` lookup each.
///
/// **A file named in both places is listed once.** An external file carries no stream whose
/// identity could say two specifications are one, so two entries stating the same name and the
/// same relationship are one row: a reader shown both could not tell them apart, and the panel
/// would be listing the document's syntax rather than its files. ADR 2799.
pub(super) fn external_files_in_view(
    open: &Open,
) -> Vec<pdf_model::attachment::ExternalAssociatedFile> {
    let mut out = Vec::new();
    let catalog = open.document.catalog().ok();
    let page = open.page(open.page_index);
    let homes = catalog.iter().chain(page.iter().map(|page| &page.dict));
    for home in homes {
        for file in pdf_model::attachment::external_associated(&open.document, home) {
            if !out.contains(&file) {
                out.push(file);
            }
        }
    }
    out
}

/// §12.3.6's preview picture for one attachment: its own first page's §12.3.4 `/Thumb`.
///
/// Three of Table 160's layouts are made of pictures of the attachments — a strip of thumbnails,
/// thumbnails scattered over the view, a large preview beside the metadata — and §12.3.4 is the
/// one place the standard says what a picture of a document's page is:
///
/// > The thumbnail image for a page shall be an image XObject specified by the Thumb entry in the
/// > page object
///
/// So the preview is the attachment's producer's own miniature of its first page, and this
/// program invents nothing where a file states none. `None` covers every such file: one that is
/// not a PDF, one whose first page states no `/Thumb`, one whose bytes this reader cannot decode.
/// A panel says which of its files had no picture rather than drawing a substitute (ADR 1251).
///
/// **Bounded by what already bounds a stream.** The attachment's bytes come out under
/// `pdf_syntax::Limits::max_stream_len` and the nested document parses under the same limits, so
/// a decompression bomb attached to a collection is refused by the bound that refuses one in the
/// containing file — no second number is chosen here (trap 38).
///
/// **One level.** The nested document is asked for a page's `/Thumb` and never for *its*
/// attachments, so a document embedding itself is one open rather than a walk.
///
/// **The name is one of the panel's rows**, so it is looked for in the list the panel is built
/// from and its bytes are read out of the document that list is of: the collection's, where one
/// of its files is presented (ADR 3040), and the page's own files with the names the list gave
/// them (ADR 9771).
fn attachment_preview(open: &Open, name: &str) -> Option<pdf_model::thumbnail::Thumbnail> {
    let file = attachments_in_view(open)
        .into_iter()
        .find(|file| file.name == name)?;
    let holder = collection_frame(open).unwrap_or(&open.document);
    let bytes = holder.decoded_stream_data(&file.stream)?;
    let embedded = pdf_syntax::Document::open(bytes.to_vec()).ok()?;
    let page = pdf_model::Pages::new(&embedded).get(0)?;
    pdf_model::thumbnail::read(&embedded, &page.dict)?.ok()
}
