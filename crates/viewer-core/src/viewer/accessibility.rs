//! The structure an assistive technology is told about, §14.7's elements and the controls no
//! element names.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::ObjectId;

use super::Viewer;
use super::page_fields::PageFields;
#[cfg(doc)]
use crate::Query;
use crate::accessibility::StatedText;
use crate::open::Open;
use crate::page_index::PageIndex;
use crate::query::PageStructure;

impl Viewer {
    /// §14.7's structure tree for every page the arrangement shows, with §14.9's entries applied.
    ///
    /// **One tree per page rather than one for the screen**, which is [`Query::AccessibilityTree`]'s
    /// own note: §14.7's structure is the document's, the route to a page's elements is
    /// §14.7.5.4's structural parent tree keyed by *that page's* `/StructParents`, and two pages'
    /// answers share their ancestors — so they are answered side by side and joining them is the
    /// platform's question rather than this crate's.
    ///
    /// Each page also says which of [`crate::Tagging`]'s four answers its list is (ADR 1393): the
    /// document's `/StructTreeRoot` and `/MarkInfo` are read once for the screen, because §14.7.1
    /// and §14.7.2 put both at the catalog and they are the same for every page on it.
    pub(super) fn accessibility(&self, open: &Open) -> Vec<PageStructure> {
        let structured = pdf_model::structure::Tree::of(&open.document).is_some();
        let marked = structured && pdf_model::structure::MarkInfo::read(&open.document).marked;
        open.on_screen
            .iter()
            .map(|on_screen| {
                let fields = PageFields::of(open, &on_screen.object);
                let (nodes, widgets, tagging, cut) = match self.structure(open, on_screen, &fields)
                {
                    Some((nodes, named, mut cut, stated)) => {
                        let widgets =
                            self.unreached_annotations(open, on_screen, &fields, &stated, &named);
                        cut.stated_text |= stated.cut();
                        cut.options |= fields.options_cut();
                        cut.field_text |= fields.text_cut();
                        let tagging = if !structured {
                            crate::Tagging::Untagged
                        } else if nodes.is_empty() {
                            crate::Tagging::Unreached { marked }
                        } else {
                            crate::Tagging::Reached
                        };
                        (nodes, widgets, tagging, cut)
                    }
                    // A page not yet interpreted has no elements to answer, and on a tagged page
                    // which widgets they reach is unknown until it has; an untagged page's
                    // widgets are reached by nothing whatever the interpreter says.
                    None if !structured => {
                        let stated = StatedText::new();
                        let widgets = self.unreached_annotations(
                            open,
                            on_screen,
                            &fields,
                            &stated,
                            &BTreeSet::new(),
                        );
                        let cut = crate::StructureCut {
                            options: fields.options_cut(),
                            field_text: fields.text_cut(),
                            stated_text: stated.cut(),
                            ..crate::StructureCut::default()
                        };
                        (Vec::new(), widgets, crate::Tagging::Untagged, cut)
                    }
                    None => (
                        Vec::new(),
                        Vec::new(),
                        crate::Tagging::Unread,
                        crate::StructureCut::default(),
                    ),
                };
                // A page no structure reaches has its text published as an untagged one does:
                // the document's structure states nothing of this page, so the drawing order
                // stands beside no order the author gave (`doc/questions/A1675`, ADR 4464).
                let drawn = matches!(
                    tagging,
                    crate::Tagging::Untagged | crate::Tagging::Unreached { .. }
                )
                .then(|| self.drawn_text(open, on_screen))
                .flatten();
                PageStructure {
                    page: on_screen.page,
                    nodes,
                    widgets,
                    tagging,
                    drawn,
                    cut,
                }
            })
            .collect()
    }

    /// An untagged page's text, or the text of a tagged document's page its structure does not
    /// reach, in §12.4.3's article order where a thread has beads on the page and in
    /// §14.8.2.5.1's page content order otherwise (`doc/questions/A1193` and A1675, ADRs 3993
    /// and 4464).
    ///
    /// **What a bead covers is decided by where the glyph is**, because a bead's `/R` is "\[a]
    /// rectangle specifying the location of this bead on the page in default user space" and
    /// nothing else in the file ties a glyph to a bead: a glyph belongs to the first bead, in
    /// thread order, whose rectangle holds the centre of its box. A glyph no bead holds is still
    /// text on the page, so it follows the beads in page content order rather than being left out.
    /// Inside a bead the glyphs keep the order the page drew them, so nothing here sorts by
    /// position.
    ///
    /// `None` where the page is not yet interpreted, or where it drew no text.
    fn drawn_text(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
    ) -> Option<crate::DrawnText> {
        let page = on_screen.page;
        let readback = open.readback(page)?;
        // **Only the artifacts a producer declared are left out.** §14.8.2.2.2's other sentence,
        // "Any content that is not included in the structure tree is an artifact", makes every
        // glyph of a page no structure reaches an artifact in a document whose `/MarkInfo` claims
        // §14.8 — which is the whole of this page, and is the defect ADR 1393's sentence names
        // before the text. The owner's `doc/questions/A1675` publishes that text under that
        // sentence (ADR 4464); an untagged document has no artifact by absence at all.
        //
        // The declared ranges are sorted once and each glyph found among them by a binary search,
        // because a glyph scanning every artifact made a page's tree build cost its glyphs times
        // its artifacts at every turn (review 2388's Y04, ADR 9402). Overlapping ranges are kept
        // as they are: the search finds the last range starting at or before the glyph, and the
        // running end is what says whether any range before it still covers the glyph.
        let mut declared: Vec<std::ops::Range<usize>> = readback
            .artifacts
            .iter()
            .filter(|artifact| artifact.found == pdf_model::content::ArtifactSource::Declared)
            .map(|artifact| artifact.range.clone())
            .collect();
        declared.sort_by_key(|range| range.start);
        let reach: Vec<usize> = declared
            .iter()
            .scan(0, |reach, range| {
                *reach = (*reach).max(range.end);
                Some(*reach)
            })
            .collect();
        let authored = |start: usize| {
            let before = declared.partition_point(|range| range.start <= start);
            before
                .checked_sub(1)
                .and_then(|last| reach.get(last))
                .is_none_or(|&end| end <= start)
        };
        let glyphs: Vec<(usize, usize, (f32, f32))> = readback
            .placed
            .iter()
            .filter(|glyph| !glyph.span.is_empty() && authored(glyph.span.start))
            .map(|glyph| (glyph.span.start, glyph.span.end, centre(&glyph.quad)))
            .collect();
        if glyphs.is_empty() {
            return None;
        }
        let beads: Vec<[f32; 4]> = on_screen.object.id.map_or_else(Vec::new, |id| {
            open.articles()
                .beads_on_page(&open.document, id)
                .into_iter()
                .filter_map(|bead| bead.rect)
                .map(|rect| display_box(&on_screen.object, rect))
                .collect()
        });
        // The catalog's `/Lang`, which §14.9.2.3 makes "the default natural language for all text
        // in the document": what each line's languages are told against (ADR 8950).
        let language = pdf_model::structure::document_language(&open.document);
        let indexed = PageIndex::of(readback);
        if beads.is_empty() {
            let ranges: Vec<(usize, usize)> =
                glyphs.iter().map(|&(start, end, _)| (start, end)).collect();
            let lines = self.device_lines(open, page, &indexed, &ranges, language.as_deref());
            return (!lines.is_empty()).then_some(crate::DrawnText {
                order: crate::DrawnOrder::PageContent,
                lines,
                language,
            });
        }
        let mut taken = vec![false; glyphs.len()];
        let mut lines = Vec::new();
        for bead in &beads {
            let mut ranges = Vec::new();
            for (glyph, used) in glyphs.iter().zip(taken.iter_mut()) {
                if !*used && inside(*bead, glyph.2) {
                    *used = true;
                    ranges.push((glyph.0, glyph.1));
                }
            }
            lines.extend(self.device_lines(open, page, &indexed, &ranges, language.as_deref()));
        }
        let rest: Vec<(usize, usize)> = glyphs
            .iter()
            .zip(&taken)
            .filter(|(_, used)| !**used)
            .map(|(glyph, _)| (glyph.0, glyph.1))
            .collect();
        lines.extend(self.device_lines(open, page, &indexed, &rest, language.as_deref()));
        (!lines.is_empty()).then_some(crate::DrawnText {
            order: crate::DrawnOrder::ArticleThreads,
            lines,
            language,
        })
    }

    /// The page's annotations that no published element names, as [`PageStructure::widgets`] states
    /// them: every one a person can reach on an untagged page, and on a tagged page each one no
    /// element's §14.7.5.3 object reference reached.
    ///
    /// **What a person must be able to reach is decided by what the page lets them do, not by
    /// whether the producer tagged it.** §12.5.1 makes an annotation something "the user activates
    /// … by clicking it", and ADR 0425 made that one definition for the mouse and for an assistive
    /// technology; a field or a link on an untagged page is exactly as interactive as one on a
    /// tagged page. What tagging adds is a *reading order*, and nothing here is one: the order is
    /// §12.5.1's tab order, which the page states for its annotations (Table 31's `/Tabs`) or which
    /// its default derives. ADRs 1369 and 10055.
    ///
    /// **A tagged page's structure may leave an annotation out, and it is still there.** Table
    /// 368's "\[i]n a tagged PDF, Form shall be used for each PDF widget annotation that belongs to
    /// the real content of the document" binds the producer; where one did not, the field is still
    /// §12.5.1's interactive content, and nothing in §14.7 lets a reader withhold what the page
    /// lets a person do. `named` is every object the page's published elements name through
    /// §14.7.5.3's `/OBJR` or Table 357's `/StmOwn`, so an annotation is offered here exactly when
    /// no node already offers it — never twice, and never given a place in the structure's reading
    /// order it does not state. ADR 1381.
    ///
    /// §12.5.3's flags decide whether an annotation is offered at all, as they decide whether a
    /// click reaches it (`pdf_model::view::annotation_present`); a read-only field's widget is
    /// offered, since Table 227 withholds only the pointer's response from it and a person still
    /// reads it (ADR 3413).
    fn unreached_annotations(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
        fields: &PageFields,
        stated: &StatedText,
        named: &BTreeSet<ObjectId>,
    ) -> Vec<crate::AccessibilityNode> {
        let page = &on_screen.object;
        let left_out: Vec<ObjectId> =
            pdf_model::tab_order::order(&open.document, &open.view, page, page.id)
                .into_iter()
                .filter(|annotation| {
                    !named.contains(annotation)
                        && pdf_model::view::annotation_present(
                            &open.document,
                            *annotation,
                            &open.view,
                        )
                })
                .collect();
        if left_out.is_empty() {
            return Vec::new();
        }
        let referenced = referenced_objects(open, &on_screen.object, stated);
        let links: BTreeMap<ObjectId, pdf_model::link::Area> =
            pdf_model::link::areas(&open.document, &on_screen.object)
                .into_iter()
                .filter_map(|link| Some((link.id?, link)))
                .collect();
        // Sorted for the first link with no `/Contents`, which many pages have none of.
        let text = std::cell::OnceCell::new();
        let covered = |link: &pdf_model::link::Area, rect: [f32; 4]| {
            text.get_or_init(|| open.readback(on_screen.page).map(PlacedText::of))
                .as_ref()?
                .inside_link(&on_screen.object, link, rect)
        };
        // §14.9.2.3: the catalog's `/Lang` is "the default natural language for all text in the
        // document", and no element stands between it and these.
        let default = pdf_model::structure::document_language(&open.document);
        left_out
            .into_iter()
            .filter_map(|annotation| {
                // An empty identifier is §14.9.2.2's statement that the language is unknown, so it
                // stands before the default and is carried as none.
                let language = referenced
                    .languages
                    .get(&annotation)
                    .or(default.as_ref())
                    .filter(|tag| !tag.is_empty())
                    .cloned();
                let node = self
                    .widget_node(open, on_screen, fields, annotation)
                    .or_else(|| {
                        let link = links.get(&annotation);
                        let named = Naming {
                            link,
                            covered: &covered,
                            page: page.id,
                        };
                        self.annotation_node(open, on_screen.page, &referenced, &named, annotation)
                    })?;
                // not a repair: a name that did not fit is empty, and the page says it was cut.
                Some(crate::AccessibilityNode {
                    language: language.and_then(|tag| stated.name(tag)),
                    name: stated.words(node.name).unwrap_or_default(),
                    link_target: node.link_target.and_then(|target| stated.target(target)),
                    ..node
                })
            })
            .collect()
    }

    /// A widget annotation as the control it is, named by Table 226's `/TU` — "\[a]n alternative
    /// field name that shall be used in place of the actual field name wherever the field shall be
    /// identified in the user interface" — or by the §12.7.4.2 name where there is none.
    ///
    /// `None` for an annotation that is no field's widget.
    fn widget_node(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
        fields: &PageFields,
        annotation: ObjectId,
    ) -> Option<crate::AccessibilityNode> {
        let (field, widget) = fields.widget(annotation)?;
        // Where §12.7.4.3's layout placed each character, for the platform's text
        // interface (ADR 1501).
        let value = fields.value(field);
        let value_lines = value
            .as_ref()
            .filter(|value| !value.text.is_empty())
            .and_then(|value| {
                let glyphs = open.view.field_glyphs(&open.document, annotation)?;
                Some(crate::accessibility::value_lines(
                    &value.text,
                    &glyphs,
                    |rect| self.device_rect(open, on_screen.page, rect),
                ))
            })
            .unwrap_or_default();
        Some(crate::AccessibilityNode {
            role: "Form".to_owned(),
            // §14.8.4.7.2's widget type, which is what this node is whatever namespace a
            // tagged page's elements are in: no element stated it (ADR 1369).
            standard: Ok(pdf_model::structure::StandardType::Form),
            name: field.name.shown().into_owned(),
            bounds: self.device_rect(open, on_screen.page, widget.rect),
            control: fields.control(annotation),
            field_flags: fields.flags(field),
            value,
            value_lines,
            annotation: Some(annotation),
            // A widget states no `/QuadPoints`: its rectangle is where a click lands.
            annotation_place: self.device_rect(open, on_screen.page, widget.rect),
            ..crate::AccessibilityNode::blank()
        })
    }

    /// Any other annotation: §12.5.6.5's link as Table 368's `Link`, and the rest as its `Annot`.
    ///
    /// **Its name is its `/Contents`**, which §14.9.3 makes an annotation's alternate description.
    /// A link without one is called by the page's text inside its activation region, which is what
    /// a person who sees the page is offered to click, then by the URI it opens; the standard names
    /// no such fallback, so both are this reader's choice, and a link with none of the three is
    /// published with its role alone. Any other annotation without one is called by its subtype,
    /// which is the one thing the file says it is. ADR 10055.
    ///
    /// `None` for a widget no field holds, which a click does nothing to, and for a popup, whose
    /// text is its parent's.
    fn annotation_node(
        &self,
        open: &Open,
        page: usize,
        referenced: &Referenced,
        named: &Naming<'_>,
        annotation: ObjectId,
    ) -> Option<crate::AccessibilityNode> {
        let rect = *referenced.places.get(&annotation)?;
        let bounds = self.device_rect(open, page, rect);
        let stated = referenced.contents.get(&annotation).cloned();
        let leads = referenced.leads.get(&annotation);
        let (role, standard, name) = if let Some(link) = named.link {
            let name = stated
                .or_else(|| (named.covered)(link, rect))
                .or_else(|| match leads {
                    Some(crate::LinkTarget::Uri(uri)) => Some(uri.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            ("Link", pdf_model::structure::StandardType::Link, name)
        } else {
            // not a repair: an annotation stating no subtype has no name of its own to give.
            let subtype = subtype(open, named.page, annotation).unwrap_or_default();
            if matches!(subtype.as_str(), "Widget" | "Popup") {
                return None;
            }
            (
                "Annot",
                pdf_model::structure::StandardType::Annotation,
                stated.unwrap_or(subtype),
            )
        };
        let narrowed = referenced.narrowed.get(&annotation).copied();
        Some(crate::AccessibilityNode {
            role: role.to_owned(),
            standard: Ok(standard),
            name,
            bounds,
            annotation: Some(annotation),
            annotation_place: narrowed.map_or(bounds, |rect| self.device_rect(open, page, rect)),
            link_target: leads.cloned(),
            ..crate::AccessibilityNode::blank()
        })
    }

    /// One page's elements, as [`crate::AccessibilityNode`]s indexed within that page.
    ///
    /// Built on demand rather than kept, because a screen reader asks when it attaches and on a
    /// page change, and no other consumer asks at all — while a drag asks
    /// [`Query::Selection`] sixty times a second, which is why *that* one's inputs are cached.
    ///
    /// **Everything about the page comes from the arrangement's own entry**, and that is the
    /// answer to what a column costs: [`crate::open::OnScreen::object`] is the page ADR 0124
    /// cached to keep `Pages::get`'s tree walk — 3.8 ms on ISO 32000-2's thousandth page — off
    /// the paths a person drives. Asking the page tree once per page on the screen would have put
    /// several of those walks behind one question.
    ///
    /// Answered beside the elements: every object their own content items name, which is what
    /// [`Self::unreached_annotations`] reads to offer an annotation no element reached, and which
    /// bounds cut the walk that found them (ADR 8974). `None` while the page is not yet
    /// interpreted, when none of the three can be known.
    fn structure(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
        fields: &PageFields,
    ) -> Option<(
        Vec<crate::AccessibilityNode>,
        BTreeSet<ObjectId>,
        crate::StructureCut,
        StatedText,
    )> {
        let readback = on_screen.readback(open)?;
        // Table 355's `/Pg` names a page *object*, and what this crate holds is an index.
        let Some(page) = on_screen.object.id else {
            return Some((
                Vec::new(),
                BTreeSet::new(),
                crate::StructureCut::default(),
                StatedText::new(),
            ));
        };
        let index = on_screen.page;
        // The catalog's `/Lang` itself where the readback carries none: a page that drew no text
        // still has fields and pictures to name in a language.
        let default = readback
            .language
            .clone()
            .or_else(|| pdf_model::structure::document_language(&open.document));
        let (gathered, cut, stated) =
            crate::accessibility::nodes(&open.document, page, default.as_deref());
        let mut indexed = PageIndex::of(readback);
        // An annotation a person deleted is withheld as one §8.11 hid is: the object reference
        // that named it is what a save takes out of its element (ADR 8165), and the element is
        // read now as it will be read then. One §12.5.3's flags or a hide action keep off the
        // screen is withheld the same way: the interpreter draws nothing of it and records no
        // meeting, so it is asked here (ADR 9757).
        if !gathered.is_empty() {
            indexed
                .withheld
                .extend(withheld_annotations(open, &on_screen.object));
        }
        indexed
            .withheld
            .extend(open.view.removed().map(|(annotation, _)| annotation));
        let mut gathered = crate::accessibility::one_widget_each(
            crate::accessibility::withhold_hidden(gathered, &indexed),
            |object| fields.holds(object),
        );
        // What the published elements name, so that a widget none of them is is offered beside
        // them; one withheld is not on the screen to be offered.
        let mut named = indexed.withheld.clone();
        named.extend(
            gathered
                .iter()
                .flat_map(|(_, element)| element.objects.iter().copied()),
        );
        // §14.7.5.3's object references, answered once for the page, and not at all where no
        // element states one, which is nearly every page: `shown_annotation_rectangles` walks the
        // page as shown, and is not worth paying for an answer nothing will look at.
        let referenced = if gathered
            .iter()
            .any(|(_, element)| !element.objects.is_empty())
        {
            referenced_objects(open, &on_screen.object, &stated)
        } else {
            Referenced::default()
        };
        let page = crate::accessibility::Readback {
            indexed: &indexed,
            places: &referenced.places,
            narrowed: &referenced.narrowed,
            leads: &referenced.leads,
            languages: &referenced.languages,
            fields,
            contents: &referenced.contents,
            stated: &stated,
            glyphs: &|widget| open.view.field_glyphs(&open.document, widget),
        };
        // Where each element's children stand among its own content items, collected before the
        // elements are consumed: a child is finished on its own, and its parent needs the answer.
        for at in 0..gathered.len() {
            let (parent, after_own) = match gathered.get(at) {
                Some((parent, element)) => (*parent, element.after_own),
                None => continue,
            };
            if let Some((_, above)) = parent.and_then(|parent| gathered.get_mut(parent)) {
                above.children_after.push(after_own);
            }
        }
        let nodes = gathered
            .into_iter()
            .map(|(parent, gathered)| {
                crate::accessibility::finish(
                    gathered,
                    parent,
                    &page,
                    |start, end| {
                        self.device_shapes(open, index, indexed.glyphs.quads((start, end)))
                    },
                    |ranges, own| self.device_lines(open, index, &indexed, ranges, own),
                    |rect| self.device_rect(open, index, rect),
                    |rect| self.device_marks(open, index, rect),
                )
            })
            .collect();
        Some((nodes, named, cut, stated))
    }
}

/// The annotations of the page the screen neither shows nor lets a person reach, and the
/// appearance streams only they name.
///
/// ISO 32000-2 §12.5.3, Table 167, of `NoView`: the annotation "should be considered hidden for
/// purposes of on-screen display and user interaction", and of `Hidden`: "do not render the
/// annotation or allow it to interact with the user". `pdf_model::view::annotation_withheld` is
/// the question, asked of this view, so an annotation §12.6.4.11's hide action set or cleared
/// answers as it stands now.
///
/// **The appearance streams too**, because Table 357's `/Stm` lets an element name a sequence
/// inside one, and nothing of a stream that was not drawn says why. A stream some annotation of
/// the page still shows is left out: hiding one of its two users hides neither it nor what the
/// element names in it.
fn withheld_annotations(open: &Open, shown: &pdf_model::Page) -> BTreeSet<ObjectId> {
    let mut withheld = BTreeSet::new();
    let entry = pdf_model::page_annots(&open.document, &shown.dict);
    let Some(array) = entry.as_array() else {
        return withheld;
    };
    let mut unshown = BTreeSet::new();
    let mut still_shown = BTreeSet::new();
    for object in array {
        let id = object.as_reference();
        let hidden = id
            .is_some_and(|id| pdf_model::view::annotation_withheld(&open.document, id, &open.view));
        let streams = if hidden {
            withheld.extend(id);
            &mut unshown
        } else {
            &mut still_shown
        };
        appearance_streams(open, object, streams);
    }
    withheld.extend(unshown.difference(&still_shown).copied());
    withheld
}

/// The appearance streams one entry of `/Annots` names, by object: §12.5.5's Table 170, each entry
/// "a single appearance stream or an appearance subdictionary" of them.
fn appearance_streams(open: &Open, annotation: &pdf_syntax::Object, out: &mut BTreeSet<ObjectId>) {
    let annotation = open.document.resolve(annotation);
    let Some(dict) = annotation.as_dict() else {
        return;
    };
    let appearances = open.document.get_key(dict, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return;
    };
    for (_, entry) in appearances.iter() {
        let states = open.document.resolve(entry);
        if states.as_stream().is_some() {
            out.extend(entry.as_reference());
        } else if let Some(states) = states.as_dict() {
            out.extend(states.iter().filter_map(|(_, state)| state.as_reference()));
        }
    }
}

/// What §14.7.5.3's object references can name on this page beside [`PageFields`]: §12.5.2's
/// rectangles, `/Lang` and `/Contents`. All are keyed by the annotation, which is what an object reference names.
///
/// Takes the page the arrangement is already holding rather than an index into the page tree:
/// under a column this is asked once per page on the screen, and `Pages::get` is the walk ADR
/// 0124 cached `OnScreen::object` to avoid.
///
/// The strings are read to a bound of their own, because they are copied once more into the nodes
/// that state them, and `stated` is told where one did not fit.
fn referenced_objects(open: &Open, shown: &pdf_model::Page, stated: &StatedText) -> Referenced {
    // The page as shown (ADR 8165): a moved annotation's element is placed where it now is.
    let places =
        pdf_model::structure::shown_annotation_rectangles(&open.document, &open.view, shown);
    let areas = pdf_model::link::areas(&open.document, shown);
    let narrowed = narrowed_links(&areas, &places);
    let languages = pdf_model::structure::annotation_languages(&open.document, &shown.dict);
    let read = StatedText::new();
    let contents = annotation_contents(open, shown, &read);
    // Room of its own, so that a page's addresses take none from its annotations' words.
    let addresses = StatedText::new();
    let leads = link_targets(open, shown, &areas, &addresses);
    if languages.truncated || read.cut() || addresses.cut() {
        stated.was_cut();
    }
    Referenced {
        places,
        narrowed,
        languages: languages.items.into_iter().collect(),
        contents,
        leads,
    }
}

/// Table 166's `/Contents` of each annotation the page's own `/Annots` lists and of each this
/// session added, as this view shows it: the text a person retyped where they retyped one, else the file's.
///
/// §14.9.3 makes the entry the annotation's alternate description (see
/// `crate::accessibility::finish`). Decoded as §7.9.2.2's text string, its language escapes taken
/// out. An empty one says nothing and is left out, so an element whose annotation states one is
/// not named by an empty string over its other names.
fn annotation_contents(
    open: &Open,
    shown: &pdf_model::Page,
    read: &StatedText,
) -> BTreeMap<ObjectId, String> {
    let mut out = BTreeMap::new();
    let entry = pdf_model::page_annots(&open.document, &shown.dict);
    let added: BTreeMap<ObjectId, &pdf_syntax::Dictionary> = open
        .view
        .added_on(shown.id)
        .map(|added| (added.id, &added.dict))
        .collect();
    let listed = entry
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(pdf_syntax::Object::as_reference);
    for object in listed.chain(added.keys().copied()) {
        let text = if let Some(retyped) = open.view.annotation(object).contents {
            retyped.to_owned()
        } else {
            let stated = open.document.value_of(object);
            let Some(dict) = added.get(&object).copied().or_else(|| stated.as_dict()) else {
                continue;
            };
            let pdf_syntax::Object::String(bytes) = open.document.get_key(dict, "Contents") else {
                continue;
            };
            open.document
                .text_string(&bytes, pdf_syntax::Site::WholeFile)
        };
        if !text.trim().is_empty()
            && let Some(text) = read.words(text)
        {
            out.insert(object, text);
        }
    }
    out
}

/// Where a click on each link annotation of the page lands for certain, where its §12.5.6.5
/// `/QuadPoints` narrow it: the rectangle bounding its first quadrilateral (ADR 8567).
///
/// `pdf_model::link::links` reads the clause — "the region specified by the Rect entry should be
/// used" where the entry is absent, and a quadrilateral outside the rectangle is ignored — so a
/// link whose region is its rectangle is left out and its rectangle in `places` stands. A link a
/// person moved is left out too: its quadrilaterals are where the file put it, and only its
/// rectangle is where the page shows it (ADR 8165).
#[expect(
    clippy::float_cmp,
    reason = "identity, not arithmetic: each side is the same entry read from the same file, so \
              equal means unmoved and unnarrowed, and a tolerance would call a moved link unmoved"
)]
fn narrowed_links(
    areas: &[pdf_model::link::Area],
    places: &BTreeMap<ObjectId, [f32; 4]>,
) -> BTreeMap<ObjectId, [f32; 4]> {
    let mut narrowed = BTreeMap::new();
    for link in areas {
        let Some(id) = link.id else { continue };
        if places.get(&id) != Some(&link.rect) {
            continue;
        }
        let Some(first) = link.region.first() else {
            continue;
        };
        let bounding = bounding(first);
        if bounding != link.rect {
            narrowed.insert(id, bounding);
        }
    }
    narrowed
}

/// The readings [`referenced_objects`] answers with, keyed by the annotation each is about.
///
/// A value rather than a tuple because they are different facts about one page and a caller
/// reading `.1` would have to remember which; `Default` is the answer for a page whose structure
/// tree names no object at all, which is nearly every page.
#[derive(Default)]
struct Referenced {
    /// §12.5.2's `/Rect` for each annotation the page lists, in default user space.
    places: BTreeMap<ObjectId, [f32; 4]>,
    /// The rectangle bounding the first quadrilateral of each link annotation whose `/QuadPoints`
    /// narrow its region, in default user space ([`narrowed_links`]).
    narrowed: BTreeMap<ObjectId, [f32; 4]>,
    /// Table 166's `/Lang` for each annotation that states one.
    languages: BTreeMap<ObjectId, String>,
    /// §14.9.3's alternate description of each annotation the page lists ([`annotation_contents`]).
    contents: BTreeMap<ObjectId, String>,
    /// Where each link annotation leads ([`link_targets`]).
    leads: BTreeMap<ObjectId, crate::LinkTarget>,
}

/// What an annotation that is no field's widget is named from beside its `/Contents`.
struct Naming<'a> {
    /// The annotation read as §12.5.6.5's link, where it is one.
    link: Option<&'a pdf_model::link::Area>,
    /// The page's text a link covers where the page shows it ([`PlacedText::inside_link`]).
    covered: &'a dyn Fn(&pdf_model::link::Area, [f32; 4]) -> Option<String>,
    /// The page's own object, where it has one: a page made of an own template has none.
    page: Option<ObjectId>,
}

/// A page's glyphs by where they are, for the text each of its links covers.
///
/// Sorted once and searched for each link: a contents page holds hundreds of links over thousands of
/// glyphs, and the tree is built for every frame that shows the page somewhere new.
struct PlacedText<'a> {
    text: &'a str,
    /// Each glyph §8.11 shows, as its centre in the display list's space, its place in the order
    /// the page drew them and its bytes of `text`; lowest centre first.
    glyphs: Vec<((f32, f32), usize, std::ops::Range<usize>)>,
}

impl<'a> PlacedText<'a> {
    fn of(readback: &'a crate::open::Readback) -> Self {
        let hidden = crate::select::Hidden::of(&readback.text, &readback.placed);
        let mut glyphs: Vec<_> = readback
            .placed
            .iter()
            .enumerate()
            .filter(|(_, glyph)| !hidden.hides(glyph.span.start))
            .map(|(order, glyph)| (centre(&glyph.quad), order, glyph.span.clone()))
            .collect();
        glyphs.sort_by(|(a, ..), (b, ..)| a.1.total_cmp(&b.1));
        Self {
            text: &readback.text,
            glyphs,
        }
    }

    /// The text a link's activation region covers: each glyph whose centre it holds, in the order
    /// the page drew them, with a space between two that are not neighbours in the text. `None`
    /// where it covers none.
    ///
    /// `rect` is where the page shows the annotation: a link a person moved is read at that
    /// rectangle, because its `/QuadPoints` are where the file put it (ADR 8165).
    #[expect(
        clippy::float_cmp,
        reason = "identity, not arithmetic: both are one entry of one file, so unequal means moved"
    )]
    fn inside_link(
        &self,
        page: &pdf_model::Page,
        link: &pdf_model::link::Area,
        rect: [f32; 4],
    ) -> Option<String> {
        let parts: Vec<[f32; 4]> = if link.rect == rect {
            link.region.iter().map(bounding).collect()
        } else {
            vec![rect]
        };
        // By the order drawn, so that a glyph two quadrilaterals share is taken once.
        let mut covered = BTreeMap::new();
        for part in parts {
            let part = display_box(page, part);
            let first = self.glyphs.partition_point(|(at, ..)| at.1 < part[1]);
            covered.extend(
                self.glyphs
                    .iter()
                    .skip(first)
                    .take_while(|(at, ..)| at.1 <= part[3])
                    .filter(|(at, ..)| inside(part, *at))
                    .map(|(_, order, span)| (*order, span)),
            );
        }
        let mut said = String::new();
        let mut previous: Option<usize> = None;
        for span in covered.into_values() {
            if previous.is_some_and(|end| end != span.start) && !said.ends_with(char::is_whitespace)
            {
                said.push(' ');
            }
            said.push_str(self.text.get(span.clone()).unwrap_or_default());
            previous = Some(span.end);
        }
        let said = said.trim();
        (!said.is_empty()).then(|| said.to_owned())
    }
}

/// Table 166's `/Subtype` of an annotation of the page, one this session added included.
fn subtype(open: &Open, page: Option<ObjectId>, annotation: ObjectId) -> Option<String> {
    let of = |dict: &pdf_syntax::Dictionary| {
        open.document
            .get_key(dict, "Subtype")
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    };
    open.view
        .added_on(page)
        .find(|added| added.id == annotation)
        .map_or_else(
            || open.document.value_of(annotation).as_dict().and_then(of),
            |added| of(&added.dict),
        )
}

/// What each link annotation of the page does (ADRs 10606, 10718).
///
/// Only what is told of each link is kept, all of them are read under one allowance, and the first
/// address without room ends the reading: ten thousand links may share one action that states a
/// megabyte.
fn link_targets(
    open: &Open,
    shown: &pdf_model::Page,
    areas: &[pdf_model::link::Area],
    room: &StatedText,
) -> BTreeMap<ObjectId, crate::LinkTarget> {
    let mut leads = BTreeMap::new();
    let mut sharing = pdf_model::action::Sharing::default();
    let current = (shown.id).and_then(|page| open.page_indices().get(&page).copied());
    for id in areas.iter().filter_map(|area| area.id) {
        let target = pdf_model::link::of(&open.document, id, &mut sharing)
            .and_then(|link| link_target(open, current, link));
        if sharing.ended() {
            room.was_cut();
            break;
        }
        let Some(target) = target else { continue };
        let Some(target) = room.target(target) else {
            break;
        };
        leads.insert(id, target);
    }
    leads
}

/// What activating a link does: each of its actions in §12.6.2's order, else its destination. An address
/// that is empty names nowhere, and an action this program performs nothing of is none. `current` is the
/// page the link is on, from which §12.6.4.12's named actions count.
fn link_target(
    open: &Open,
    current: Option<usize>,
    link: pdf_model::link::Link,
) -> Option<crate::LinkTarget> {
    use crate::LinkTarget;
    use pdf_model::action::{Action, TargetRoot};

    let page = |destination: &pdf_model::destination::Destination| {
        destination
            .page_index_with(&open.document, open.page_indices())
            .map(LinkTarget::Page)
    };
    let file = |root: TargetRoot| {
        match root {
            TargetRoot::File(file) => Some(file),
            TargetRoot::Url { url, .. } => Some(url),
            // Nothing is opened there.
            TargetRoot::ForbiddenUrl(_) => None,
        }
        .filter(|file| !file.is_empty())
    };
    let stated = |text: String| Some(text).filter(|text| !text.is_empty());
    let act = |action: Action| match action {
        Action::GoTo(destination) => page(&destination),
        Action::Named(named) => named
            .page_from(current?, open.page_count)
            .map(LinkTarget::Page),
        Action::GoToDp(jump) => {
            let part = open.document.value_of(jump.part);
            let page = pdf_model::document_part::first_page(&open.document, part.as_dict()?)?;
            open.page_indices()
                .get(&page)
                .copied()
                .map(LinkTarget::Page)
        }
        Action::Uri(uri) => stated(uri.uri).map(LinkTarget::Uri),
        Action::GoToR(remote) | Action::Launch(remote) => file(remote.file).map(LinkTarget::File),
        Action::SubmitForm(form) => stated(form.url).map(LinkTarget::Submission),
        Action::ImportData(import) => stated(import.file).map(LinkTarget::Import),
        Action::GoToE(embedded) => match embedded.root {
            Some(root) => file(root).map(|file| LinkTarget::Embedded(Some(file))),
            None => Some(LinkTarget::Embedded(None)),
        },
        Action::Thread(thread) => match thread.file {
            Some(root) => file(root).map(|file| LinkTarget::Article(Some(file))),
            None => Some(LinkTarget::Article(None)),
        },
        Action::Rendition(rendition) if rendition.script => Some(LinkTarget::Script),
        // The one refusal that is performed all the same, by the runner a host supplies.
        Action::Refused(why) if why.starts_with("JavaScript") => Some(LinkTarget::Script),
        Action::SetOcgState(_)
        | Action::Hide(_)
        | Action::ResetForm(_)
        | Action::Rendition(_)
        | Action::Movie(_)
        | Action::Sound(_) => Some(LinkTarget::Here),
        // How the page is turned, and what this program does not do.
        Action::Trans(_) | Action::Refused(_) => None,
    };
    let is_only_a_place = link.actions.is_empty();
    LinkTarget::in_turn(link.actions.into_iter().filter_map(act))
        .or_else(|| page(&link.destination.filter(|_| is_only_a_place)?))
}

/// The rectangle a quadrilateral lies in, `[x0, y0, x1, y1]` in its own space.
fn bounding(quad: &[f32; 8]) -> [f32; 4] {
    let xs = [quad[0], quad[2], quad[4], quad[6]];
    let ys = [quad[1], quad[3], quad[5], quad[7]];
    [
        xs.into_iter().fold(f32::INFINITY, f32::min),
        ys.into_iter().fold(f32::INFINITY, f32::min),
        xs.into_iter().fold(f32::NEG_INFINITY, f32::max),
        ys.into_iter().fold(f32::NEG_INFINITY, f32::max),
    ]
}

/// The centre of a glyph's quadrilateral, in the display list's space.
fn centre(quad: &[f32; 8]) -> (f32, f32) {
    (
        (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0,
        (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0,
    )
}

/// A bead's `/R`, stated in default user space, as `[x0, y0, x1, y1]` of the display list's space
/// (§7.7.3.3's rotation, the crop box's origin, `/UserUnit`), the space every glyph's box is in.
fn display_box(page: &pdf_model::Page, rect: [f32; 4]) -> [f32; 4] {
    let (a, b) = (
        pdf_model::content::page_space_at(page, rect[0], rect[1]),
        pdf_model::content::page_space_at(page, rect[2], rect[3]),
    );
    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
}

/// Whether a point lies in a box, edges included.
fn inside(bounds: [f32; 4], (x, y): (f32, f32)) -> bool {
    (bounds[0]..=bounds[2]).contains(&x) && (bounds[1]..=bounds[3]).contains(&y)
}
