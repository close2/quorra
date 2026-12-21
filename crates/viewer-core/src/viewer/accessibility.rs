//! The structure an assistive technology is told about, §14.7's elements and the controls no
//! element names.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::ObjectId;

use super::Viewer;
use super::geometry::as_displayed;
#[cfg(doc)]
use crate::Answer;
#[cfg(doc)]
use crate::Query;
use crate::open::Open;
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
                let (nodes, widgets, tagging, cut) = match self.structure(open, on_screen) {
                    Some((nodes, named, cut)) => {
                        let widgets = self.unreached_widgets(open, on_screen, &named);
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
                    None if !structured => (
                        Vec::new(),
                        self.unreached_widgets(open, on_screen, &BTreeSet::new()),
                        crate::Tagging::Untagged,
                        crate::StructureCut::default(),
                    ),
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
                .beads_on_page(id)
                .into_iter()
                .filter_map(|bead| bead.rect)
                .map(|rect| display_box(&on_screen.object, rect))
                .collect()
        });
        // The catalog's `/Lang`, which §14.9.2.3 makes "the default natural language for all text
        // in the document": what each line's languages are told against (ADR 8950).
        let language = pdf_model::structure::document_language(&open.document);
        if beads.is_empty() {
            let ranges: Vec<(usize, usize)> =
                glyphs.iter().map(|&(start, end, _)| (start, end)).collect();
            let lines = self.device_lines(open, page, &ranges, language.as_deref());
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
            lines.extend(self.device_lines(open, page, &ranges, language.as_deref()));
        }
        let rest: Vec<(usize, usize)> = glyphs
            .iter()
            .zip(&taken)
            .filter(|(_, used)| !**used)
            .map(|(glyph, _)| (glyph.0, glyph.1))
            .collect();
        lines.extend(self.device_lines(open, page, &rest, language.as_deref()));
        (!lines.is_empty()).then_some(crate::DrawnText {
            order: crate::DrawnOrder::ArticleThreads,
            lines,
            language,
        })
    }

    /// The page's widget annotations that no published element names, as
    /// [`PageStructure::widgets`] states them: every one on an untagged page, and on a tagged page
    /// each one no element's §14.7.5.3 object reference reached.
    ///
    /// **What a person must be able to reach is decided by what the page lets them do, not by
    /// whether the producer tagged it.** §12.5.1 makes an annotation something "the user activates
    /// … by clicking it", and ADR 0425 made that one definition for the mouse and for an assistive
    /// technology; a field on an untagged page is exactly as interactive as one on a tagged page.
    /// What tagging adds is a *reading order*, and nothing here is one: the order is §12.5.1's
    /// tab order, which the page states for its annotations (Table 31's `/Tabs`) or which its
    /// default derives, and the name is Table 226's `/TU` — "\[a]n alternative field name that
    /// shall be used in place of the actual field name wherever the field shall be identified in
    /// the user interface" — or the §12.7.4.2 name where there is none. ADR 1369.
    ///
    /// **A tagged page's structure may leave a widget out, and the widget is still there.** Table
    /// 368's "\[i]n a tagged PDF, Form shall be used for each PDF widget annotation that belongs to
    /// the real content of the document" binds the producer; where one did not, the field is still
    /// §12.5.1's interactive content, and nothing in §14.7 lets a reader withhold what the page
    /// lets a person do. `named` is every object the page's published elements name through
    /// §14.7.5.3's `/OBJR` or Table 357's `/StmOwn`, so a widget is offered here exactly when no
    /// node already offers it — never twice, and never given a place in the structure's reading
    /// order it does not state. ADR 1381.
    ///
    /// §12.5.3's `Hidden` and `NoView` decide whether a widget is offered at all, as they decide
    /// whether a click reaches it; a read-only field's widget is offered, since Table 227 withholds
    /// only the pointer's response from it and a person still reads it (ADR 3413).
    fn unreached_widgets(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
        named: &BTreeSet<ObjectId>,
    ) -> Vec<crate::AccessibilityNode> {
        let Some(page_id) = on_screen.object.id else {
            return Vec::new();
        };
        let mut fields = pdf_model::form::fields(&open.document, &on_screen.object, &open.view);
        if fields.is_empty() {
            return Vec::new();
        }
        as_displayed(open, &mut fields);
        let languages =
            pdf_model::structure::annotation_languages(&open.document, &on_screen.object.dict);
        let order =
            pdf_model::tab_order::order(&open.document, &open.view, &on_screen.object, page_id);
        order
            .iter()
            .filter(|annotation| {
                !named.contains(*annotation)
                    && pdf_model::view::annotation_present(&open.document, **annotation, &open.view)
            })
            .filter_map(|annotation| {
                let (field, widget) = fields.iter().find_map(|field| {
                    field
                        .widgets
                        .iter()
                        .find(|widget| widget.annotation == *annotation)
                        .map(|widget| (field, widget))
                })?;
                // Where §12.7.4.3's layout placed each character, for the platform's text
                // interface (ADR 1501).
                let value_lines = field
                    .value
                    .as_ref()
                    .and_then(|value| {
                        let glyphs = open.view.field_glyphs(&open.document, *annotation)?;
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
                    language: languages.get(annotation).cloned(),
                    bounds: self.device_rect(open, on_screen.page, widget.rect),
                    control: Some(this_widgets_control(&field.control, widget)),
                    field_flags: field_flags(open, field),
                    value: field.value.clone(),
                    value_lines,
                    annotation: Some(*annotation),
                    // A widget states no `/QuadPoints`: its rectangle is where a click lands.
                    annotation_place: self.device_rect(open, on_screen.page, widget.rect),
                    ..crate::AccessibilityNode::blank()
                })
            })
            .collect()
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
    /// [`Self::unreached_widgets`] reads to offer a widget no element reached, and which bounds cut
    /// the walk that found them (ADR 8974). `None` while the page is not yet interpreted, when
    /// none of the three can be known.
    fn structure(
        &self,
        open: &Open,
        on_screen: &crate::open::OnScreen,
    ) -> Option<(
        Vec<crate::AccessibilityNode>,
        BTreeSet<ObjectId>,
        crate::StructureCut,
    )> {
        let readback = on_screen.readback(open)?;
        // Table 355's `/Pg` names a page *object*, and what this crate holds is an index.
        let Some(page) = on_screen.object.id else {
            return Some((Vec::new(), BTreeSet::new(), crate::StructureCut::default()));
        };
        let index = on_screen.page;
        let (gathered, cut) =
            crate::accessibility::nodes(&open.document, page, readback.language.as_deref());
        let named: BTreeSet<ObjectId> = gathered
            .iter()
            .flat_map(|(_, element)| element.objects.iter().copied())
            .collect();
        // §14.7.5.3's object references, answered once for the page. Both readings are skipped
        // entirely where no element states one, which is nearly every page: `shown_annotation_rectangles`
        // walks the page as shown and `form::fields` walks §12.7.4.1's field tree, and neither is worth
        // paying for an answer nothing will look at.
        let referenced = gathered
            .iter()
            .any(|(_, element)| !element.objects.is_empty());
        let referenced = if referenced {
            referenced_objects(open, &on_screen.object)
        } else {
            Referenced::default()
        };
        let hidden = crate::select::Hidden::of(&readback.text, &readback.placed);
        // An annotation a person deleted is withheld as one §8.11 hid is: the object reference
        // that named it is what a save takes out of its element (ADR 8165), and the element is
        // read now as it will be read then.
        let withheld: BTreeSet<ObjectId> = readback
            .hidden_objects
            .iter()
            .copied()
            .chain(open.view.removed().map(|(annotation, _)| annotation))
            .collect();
        let page = crate::accessibility::Readback {
            text: &readback.text,
            hidden: &hidden,
            marked: &readback.marked,
            objects: &readback.objects,
            hidden_objects: &withheld,
            hidden_identifiers: &readback.hidden_identifiers,
            described: &readback.described,
            places: &referenced.places,
            narrowed: &referenced.narrowed,
            languages: &referenced.languages,
            controls: &referenced.controls,
            field_flags: &referenced.field_flags,
            fields: &referenced.fields,
            contents: &referenced.contents,
            values: &referenced.values,
            glyphs: &referenced.glyphs,
        };
        let mut gathered = crate::accessibility::withhold_hidden(gathered, &page);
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
                    |start, end| self.device_quads(open, index, (start, end)),
                    |ranges, own| self.device_lines(open, index, ranges, own),
                    |rect| self.device_rect(open, index, rect),
                    |rect| self.device_marks(open, index, rect),
                )
            })
            .collect();
        Some((nodes, named, cut))
    }
}

/// What §14.7.5.3's object references can name on this page: §12.5.2's rectangles and `/Lang`,
/// and §12.7's controls.
///
/// Both are keyed by the annotation, which is what an object reference names, and both are the
/// same readings the rest of this crate uses — `form::fields` with **this view's** state, so a
/// check box a person has just ticked answers `on` in the accessibility tree exactly as it does
/// in [`Answer::Fields`].
///
/// **Keyed by the annotation means answering for the annotation**, which is what
/// [`this_widgets_control`] is for: storing the *field's* control under each of a radio set's
/// widgets would make every button of the set say it was selected.
///
/// Takes the page the arrangement is already holding rather than an index into the page tree:
/// under a column this is asked once per page on the screen, and `Pages::get` is the walk ADR
/// 0124 cached `OnScreen::object` to avoid.
fn referenced_objects(open: &Open, shown: &pdf_model::Page) -> Referenced {
    // The page as shown (ADR 8165): a moved annotation's element is placed where it now is.
    let places =
        pdf_model::structure::shown_annotation_rectangles(&open.document, &open.view, shown);
    let narrowed = narrowed_links(open, shown, &places);
    let languages = pdf_model::structure::annotation_languages(&open.document, &shown.dict);
    let mut controls = BTreeMap::new();
    let mut flags = BTreeMap::new();
    let mut fields = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut glyphs = BTreeMap::new();
    let mut on_page = pdf_model::form::fields(&open.document, shown, &open.view);
    as_displayed(open, &mut on_page);
    for field in on_page {
        for widget in &field.widgets {
            if let Some(value) = &field.value {
                values.insert(widget.annotation, value.clone());
                if let Some(placed) = open.view.field_glyphs(&open.document, widget.annotation) {
                    glyphs.insert(widget.annotation, placed);
                }
            }
            controls.insert(
                widget.annotation,
                this_widgets_control(&field.control, widget),
            );
            flags.insert(widget.annotation, field_flags(open, &field));
            fields.insert(widget.annotation, field.name.shown().into_owned());
        }
    }
    Referenced {
        places,
        narrowed,
        languages,
        controls,
        field_flags: flags,
        fields,
        contents: annotation_contents(open, shown),
        values,
        glyphs,
    }
}

/// Table 166's `/Contents` of each annotation the page's own `/Annots` lists, as this view shows
/// it: the text a person retyped where they retyped one, else the file's.
///
/// §14.9.3 makes the entry the annotation's alternate description (see
/// `crate::accessibility::finish`). Decoded as §7.9.2.2's text string, its language escapes taken
/// out. An empty one says nothing and is left out, so an element whose annotation states one is
/// not named by an empty string over its other names.
fn annotation_contents(open: &Open, shown: &pdf_model::Page) -> BTreeMap<ObjectId, String> {
    let mut out = BTreeMap::new();
    let entry = pdf_model::page_annots(&open.document, &shown.dict);
    let Some(array) = entry.as_array() else {
        return out;
    };
    for object in array.iter().filter_map(pdf_syntax::Object::as_reference) {
        let text = if let Some(retyped) = open.view.annotation(object).contents {
            retyped.to_owned()
        } else {
            let stated = open.document.get(object);
            let Some(dict) = stated.as_dict() else {
                continue;
            };
            let pdf_syntax::Object::String(bytes) = open.document.get_key(dict, "Contents") else {
                continue;
            };
            open.document
                .text_string(&bytes, pdf_syntax::Site::WholeFile)
        };
        if !text.trim().is_empty() {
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
    open: &Open,
    shown: &pdf_model::Page,
    places: &BTreeMap<ObjectId, [f32; 4]>,
) -> BTreeMap<ObjectId, [f32; 4]> {
    let mut narrowed = BTreeMap::new();
    for link in pdf_model::link::links(&open.document, shown) {
        let Some(id) = link.id else { continue };
        if places.get(&id) != Some(&link.rect) {
            continue;
        }
        let Some(first) = link.region.first() else {
            continue;
        };
        let xs = [first[0], first[2], first[4], first[6]];
        let ys = [first[1], first[3], first[5], first[7]];
        let bounding = [
            xs.into_iter().fold(f32::INFINITY, f32::min),
            ys.into_iter().fold(f32::INFINITY, f32::min),
            xs.into_iter().fold(f32::NEG_INFINITY, f32::max),
            ys.into_iter().fold(f32::NEG_INFINITY, f32::max),
        ];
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
    /// §12.7's control for each widget annotation of a field with a widget on this page.
    controls: BTreeMap<ObjectId, pdf_model::form::Control>,
    /// Table 227's `ReadOnly` and `Required` for each such widget's field (ADR 7407).
    field_flags: BTreeMap<ObjectId, crate::FieldFlags>,
    /// The name §14.9.3 says a user interface shows for each such widget's field (ADR 1394).
    fields: BTreeMap<ObjectId, String>,
    /// §14.9.3's alternate description of each annotation the page lists ([`annotation_contents`]).
    contents: BTreeMap<ObjectId, String>,
    /// §12.7.4.3's text for each such widget whose field is a text field or a combo box (ADR 1489).
    values: BTreeMap<ObjectId, pdf_model::view::ShownValue>,
    /// Where §12.7.4.3's layout placed each glyph of those values, in default user space
    /// (ADR 1501).
    glyphs: BTreeMap<ObjectId, Vec<pdf_model::view::FieldGlyph>>,
}

/// Table 227's two flags of `field` as an assistive technology is owed them (ADR 7407).
///
/// `ReadOnly` is published where it still binds: the reader's level for
/// `pdf_model::restriction::Operation::ChangeReadOnly` lifts it as it lifts the refused fill
/// (ADR 4007), and a field the reader may fill announced as one they may not is the sentence a
/// screen reader would get wrong. `Required` restricts the export, not the reader, and stands.
fn field_flags(open: &Open, field: &pdf_model::form::FormField) -> crate::FieldFlags {
    crate::FieldFlags {
        read_only: field.read_only && !open.view.reaches_read_only(),
        required: field.required,
    }
}

/// The field's control with §12.7.5.2's on state replaced by **this widget's**.
///
/// **§14.7.5.3's object reference names one widget annotation**, so a node built from it is a
/// button rather than a field — and `pdf_model::form::Control::RadioButton`'s `on` is "\[w]hether
/// any widget of the set is on", which is the field's answer and the wrong one here.
/// `pdf_model::form::Widget::on` is the right one and sits beside it, saying so in its own doc
/// comment: "[`Control::CheckBox`] carries the same fact for the field as a whole; this is the
/// per-widget answer a radio set needs."
///
/// Without it a clause is broken, and it was measured on a real AT-SPI bus (ADR 0630): a screen
/// reader is told **every** button of a set is selected as soon as one of them is. ISO 32000-2
/// §12.7.5.2.4:
///
/// > Like check boxes, individual radio buttons have two states, on and off.
///
/// and §12.7.5.2.3 makes the exclusion a `shall` where Table 229 bit 26 is clear: "at most one
/// radio button in a field shall be set at a time". A tree that says three are is the sharpest
/// form of trap 5 — the person it misleads is the one for whom the picture is no answer.
///
/// The fallback is the one both native hosts already apply to their own buttons: a widget whose
/// `/AP` names no on state at all cannot be on by name, so the field's answer is what is left.
///
/// [`Control::CheckBox`]: pdf_model::form::Control::CheckBox
fn this_widgets_control(
    control: &pdf_model::form::Control,
    widget: &pdf_model::form::Widget,
) -> pdf_model::form::Control {
    match control {
        pdf_model::form::Control::CheckBox { on } => pdf_model::form::Control::CheckBox {
            on: widget.on || (*on && widget.on_state.is_none()),
        },
        pdf_model::form::Control::RadioButton {
            on,
            no_toggle_to_off,
            in_unison,
        } => pdf_model::form::Control::RadioButton {
            on: widget.on || (*on && widget.on_state.is_none()),
            no_toggle_to_off: *no_toggle_to_off,
            in_unison: *in_unison,
        },
        // Every other type states one value for the field and no widget of its own has another.
        other => other.clone(),
    }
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
