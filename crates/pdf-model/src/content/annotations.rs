//! Drawing a page's annotations over its content, in `/Annots` order (§12.5.5).
//!
//! Each appearance is a form `XObject`, so what this module resolves is *where* it goes and
//! under which clip — `crate::annotation` decides what it looks like, and the same operator
//! loop that runs any other form runs it.

use std::sync::Arc;

use pdf_render::display_list::Clip;
use pdf_render::{
    BlendMode, Color, Command, FillRule, Paint, Path, PathCommand, Point, Rect, Stroke, Transform,
};
use pdf_syntax::{Dictionary, Object, ObjectId};

use crate::page::Page;

use super::ext_gstate::{blend_mode, known_blend_mode};
use super::report::{ContentStream, ObjectItem, ObjectSpan, Presence, Unsupported};
use super::{GraphicsState, Interpreter};

/// How much of a mark's ink is left where it is drawn pale.
const PALE: f32 = 0.2;

/// `command` with [`PALE`] of its ink: how a comment is drawn that a search left out (ADR 11379).
///
/// Each mark by itself and not all of them as one group, which not every backend draws; where two of
/// them lie over one another the lower shows through, which is no matter in a mark meant to be passed
/// over.
fn paled(command: Command) -> Command {
    let faded = |paint: &mut Paint| {
        if let Paint::Solid(colour) = paint {
            colour.a *= PALE;
        }
    };
    let mut command = command;
    match &mut command {
        Command::Fill { paint, .. } | Command::Stroke { paint, .. } => faded(paint),
        Command::Image { alpha, .. } | Command::Group { alpha, .. } => *alpha *= PALE,
        // A shape drawn through another keeps its look: nothing states an alpha beside it.
        _ => {}
    }
    command
}

impl Interpreter<'_> {
    /// Draws the page's annotations over its content, in `/Annots` order.
    ///
    /// ISO 32000-2 §12.5.5: each appearance is a form `XObject`, so this resolves *where* it
    /// goes — `crate::annotation` does that — and then hands it to the same machinery that
    /// runs any other form. The only reason it is a separate pass rather than a `Do` is
    /// that nothing in the content stream refers to it.
    pub(super) fn draw_annotations(&mut self, page: &Page, base: Transform) {
        let annotations = crate::annotation::page_annots(self.document, &page.dict);
        if let Some(entries) = annotations.as_array().map(<[Object]>::to_vec) {
            for entry in &entries {
                let resolved = self.document.resolve(entry);
                let Some(dict) = resolved.as_dict() else {
                    continue;
                };
                // What a person deleted is not drawn, and what they moved is drawn where they
                // moved it (ADRs 8125, 8126).
                let Some(dict) = self
                    .view
                    .as_shown(self.document, entry.as_reference(), dict)
                    .map(std::borrow::Cow::into_owned)
                else {
                    continue;
                };
                let dict = self
                    .view
                    .framed(self.document, std::borrow::Cow::Owned(dict))
                    .into_owned();
                self.draw_annotation(&dict, entry.as_reference(), page, base);
            }
        }
        // §12.5.6.10's markups a *person* added, after the page's own and in the order they
        // were added — which is §12.5.5's rule applied to the log beside `/Annots`: an
        // annotation's group "shall be composited with a backdrop consisting of the page content
        // along with any previously painted annotations", and later is later either way.
        // They are drawn from the same three functions the file's own annotations take, because
        // an annotation this program constructed is not a second kind of annotation.
        let added: Vec<(ObjectId, Dictionary)> = self
            .view
            .added_on(page.id)
            .map(|added| (added.id, added.dict.clone()))
            .collect();
        for (id, dict) in added {
            self.draw_annotation(&dict, Some(id), page, base);
        }
    }

    /// Whether any annotation on this page sets ISO 32000-2 §12.5.3's `NoZoom`.
    ///
    /// Table 167's bit 4 is exactly what `ViewGeometry::adjustment` reports back as
    /// `ViewAdjust::view_dependent`, so this is the same question one pass earlier — asked before
    /// the pass runs because what it decides is whether the interpreter's state is worth keeping
    /// at all (`content::Checkpoint`).
    ///
    /// **It over-approximates in one direction only, and that is the direction that costs
    /// nothing.** An annotation this pass then declines to draw — §12.5.3's Hidden or `NoView`,
    /// §8.11.3.3's `/OC`, §12.6.4.11's action, §6.3.2.2's delegation — leaves the page not
    /// view-dependent after all, and the checkpoint is discarded once the pass has said so. The
    /// other direction cannot happen: nothing sets the flag that the file did not.
    ///
    /// The annotations a *person* added are asked too, for `draw_annotations`' reason: an
    /// annotation this program constructed is not a second kind of annotation.
    pub(super) fn any_no_zoom(&self, page: &Page) -> bool {
        self.view.any_no_zoom(self.document, page)
    }

    /// Draws one annotation, whether the file states it or a person added it, with its object
    /// in force for every report it raises and every mark it records (ADR 4337).
    fn draw_annotation(
        &mut self,
        dict: &Dictionary,
        id: Option<ObjectId>,
        page: &Page,
        base: Transform,
    ) {
        self.annotation_drawing = id;
        let mark = self.list.commands().len();
        self.draw_one_annotation(dict, id, page, base);
        if id.is_some_and(|id| self.view.is_pale(id))
            && self.view.purpose() == crate::optional_content::Purpose::View
        {
            for command in self.list.split_off_commands(mark) {
                self.list.push(paled(command));
            }
        }
        self.annotation_drawing = None;
    }

    /// An annotation that could not be drawn as it states, said with its object number.
    fn note_annotation(&mut self, detail: String) {
        let object = self.annotation_drawing;
        self.note(Unsupported::Annotation { object, detail });
    }

    /// A stored appearance set aside and constructed from its field's value, said with the
    /// annotation's object number (ADR 4342).
    fn note_repaired(&mut self, detail: String) {
        let object = self.annotation_drawing;
        self.note(Unsupported::AppearanceRepaired { object, detail });
    }

    /// The code just placed in the text layer painted nothing: listed in the running
    /// annotation's [`super::AnnotationMarks::unpainted`] while a print interpretation records
    /// one. A reversed string's codes (§14.8.2.5.3) enter the layer after its loop and are not
    /// yet there to be named.
    pub(super) fn note_unpainted_code(&mut self) {
        if self.recording_marks
            && self.reversed_chars == 0
            && let Some(glyph) = self.text_layer.len().checked_sub(1)
        {
            self.note_unpainted(glyph);
        }
    }

    /// Whether `glyph` of the text layer, a code that painted nothing, belongs to an annotation's
    /// appearance now running: what [`super::AnnotationMarks::unpainted`] holds.
    pub(super) fn note_unpainted(&mut self, glyph: usize) {
        if let Some(marks) = self.annotation_marks.last_mut()
            && marks.glyphs.end == usize::MAX
        {
            marks.unpainted.push(glyph);
        }
    }

    /// Runs one annotation's appearance, recording which glyphs of the text layer it placed
    /// (ADR 4341). The span opens with an end no range can reach, so that
    /// [`Self::note_unpainted`] knows it is still running.
    fn draw_recorded(
        &mut self,
        appearance: &crate::annotation::Appearance,
        id: Option<ObjectId>,
        base: Transform,
        page_resources: &Dictionary,
    ) {
        // Only a print interpretation records, because only a print job's check reads the
        // spans: a page on the screen pays nothing for them (ADR 4341).
        if self.view.purpose() != crate::optional_content::Purpose::Print {
            self.draw_appearance(appearance, base, page_resources);
            return;
        }
        let first_glyph = self.text_layer.len();
        self.annotation_marks.push(super::AnnotationMarks {
            object: id,
            glyphs: first_glyph..usize::MAX,
            unpainted: Vec::new(),
            clip: appearance
                .bbox
                .map(|bbox| clip_box(bbox, appearance.transform.then(base))),
            state: appearance.state.clone(),
        });
        self.recording_marks = true;
        self.draw_appearance(appearance, base, page_resources);
        self.recording_marks = false;
        let last_glyph = self.text_layer.len();
        if let Some(marks) = self.annotation_marks.last_mut() {
            marks.glyphs = first_glyph..last_glyph;
            marks
                .unpainted
                .retain(|glyph| (first_glyph..last_glyph).contains(glyph));
            marks.unpainted.dedup();
        }
    }

    /// Whether Table 93's `/OC` of an annotation's appearance stream skips it, recording the
    /// meeting for [`super::Interpretation::hidden_objects`].
    ///
    /// §12.5.5 makes every appearance stream a form `XObject`, and Table 93 asks a form's `/OC`
    /// before the form is processed: "If it is determined to be invisible, the entire form shall
    /// be skipped, as if there were no Do operator to invoke it." The annotation dictionary's `/OC`
    /// (§8.11.3.3) was asked before this, and both must show. A constructed appearance is no
    /// stream the file wrote and states none. The annotation and its stream are both recorded,
    /// because an object reference names the one and a marked-content reference's `/Stm` the
    /// other (§14.7.5.2, §14.7.5.3); a skipped stream is read for what it would have named, as a
    /// skipped form is (ADR 7286, ADR 7349).
    fn appearance_skipped(
        &mut self,
        appearance: &crate::annotation::Appearance,
        id: Option<ObjectId>,
    ) -> bool {
        let skipped = if let crate::annotation::Content::Stored(stream) = &appearance.content
            && let Some(oc) = stream.dict.get("OC").cloned()
        {
            !self.shows_optional_content(&oc)
        } else {
            false
        };
        let presence = Presence::of(skipped);
        self.note_met_object(id, presence);
        self.note_met_object(appearance.source, presence);
        if skipped && let crate::annotation::Content::Stored(stream) = &appearance.content {
            self.walk_skipped_appearance(appearance.source, stream);
        }
        skipped
    }

    /// What [`crate::annotation::decide`] is told of the page and the output an annotation is
    /// drawn onto.
    pub(super) fn annotation_geometry(&self, page: &Page) -> crate::annotation::ViewGeometry {
        crate::annotation::ViewGeometry {
            rotate: page.rotate,
            // ISO 32000-2 §12.5.3's NoZoom keeps a size "on the screen" against "the
            // magnification level at which the page itself is displayed"; a printed sheet is
            // drawn at the job's scale and no screen's magnification reaches it (ADR 2813).
            magnification: if self.view.purpose() == crate::optional_content::Purpose::Print {
                None
            } else {
                self.view.magnification()
            },
            // §12.5.6.22's media, for a watermark stating Table 193's `/FixedPrint`: "When
            // displaying a watermark annotation on-screen, interactive PDF processors shall
            // use the dimensions of the media box".
            media_box: page.media_box,
        }
    }

    /// [`Self::draw_annotation`]'s body.
    fn draw_one_annotation(
        &mut self,
        dict: &Dictionary,
        id: Option<ObjectId>,
        page: &Page,
        base: Transform,
    ) {
        // §6.3.2.2's "unless otherwise instructed": a host drawing this field in its own
        // control asked for the page without the picture of it, and §12.5.6.19 makes that
        // picture the field's appearance rather than page content. Silent for the same reason
        // the two conditions below are — an appearance somebody else is drawing is not one this
        // program failed to draw — and narrow for the reason `form::delegated_widgets` states:
        // the set is what `Query::Fields` answered, so nothing leaves the page that no control
        // replaced.
        if let Some(id) = id
            && self.delegated.contains(&id)
        {
            return;
        }
        // §8.11.3.3: "If an annotation contains an OC entry, it shall be visible for
        // screen or print only if the flags have the appropriate settings and the group
        // or membership dictionary indicates it shall be visible." The flags are
        // `decide`'s business (§12.5.3); this is the other half of the condition, and it
        // is silent because an annotation the document hides is not one we failed to
        // draw.
        if let Some(oc) = dict.get("OC").cloned()
            && !self.shows_optional_content(&oc)
        {
            self.note_met_object(id, Presence::HiddenByOptionalContent);
            self.walk_hidden_annotation(dict, id, page);
            return;
        }
        // §12.6.4.11: a hide action "hides or shows one or more annotations on the screen
        // by setting or clearing their Hidden flags", so what it states is the same flag
        // §12.5.3 defines and overrides what the file wrote there. Silent for the same
        // reason the line above is: an annotation something switched off is not one this
        // program failed to draw.
        // Everything the view state says about this annotation, in one call: whether a hide
        // action named it, which of §12.5.5's three appearances the pointer asks for, and —
        // for a widget — where its value comes from, which §12.7.6.3's reset and §12.7.8's
        // import each change and which decides what §12.7.4.3 lays out. The object number is
        // handed over rather than unwrapped because two of the answers are about the *output*
        // rather than about this annotation — §12.5.3's device and §12.5.6.22's media — and a
        // direct annotation dictionary is drawn onto the same one as the annotations beside it
        // (ADR 1179).
        let view = self.view.annotation_on(page, id);
        if view.hidden_by_action == Some(true) {
            return;
        }
        // Table 294's `/W` 3: a sound playing in this screen annotation's rectangle paints the
        // table's `/B` over it, after whatever the annotation draws (ADR 3407).
        // On the screen alone and only where the annotation is shown: a printed sheet plays
        // nothing, and §12.5.3's Hidden and `NoView` leave no rectangle on the screen to play in.
        let form = self.form_shown_in(dict, id, view);
        let mut playing = id
            .and_then(|id| {
                self.view
                    .playing_in()
                    .filter(|(screen, _)| *screen == id)
                    .map(|(_, background)| background)
            })
            .filter(|_| {
                self.view.purpose() == crate::optional_content::Purpose::View
                    && crate::annotation::displayed(self.document, dict, view)
            });
        // ISO 32000-2 §13.7.2.3.5, of a rich media view's snapshot:
        //
        // > If the Snapshot entry exists, the image it describes shall be displayed in place of the
        // > current artwork.
        //
        // and Table 338's `/Transparent` false draws "the rich media artwork ... over an opaque
        // background prior to composition over the page content". The snapshot stands where the
        // artwork would, so the background a clip plays over goes under it, never over it (ADR 4071).
        let snapshot = view.snapshot;
        let page_base = base;
        match crate::annotation::decide(
            self.document,
            dict,
            view,
            self.annotation_geometry(page),
            &self.layout_fonts,
        ) {
            crate::annotation::Decision::Nothing => {}
            crate::annotation::Decision::Unsupported(detail) => {
                self.note_annotation(detail);
            }
            crate::annotation::Decision::Draw {
                appearance,
                owed,
                repaired,
                highlight,
                adjust,
            } => {
                if let Some(detail) = repaired {
                    self.note_repaired(detail);
                }
                // What the subtype's clause asks for and `crate::appearance` could not
                // construct — a field's value, a stamp's legend — said out loud beside the
                // part that *is* drawn, rather than either being lost.
                if let Some(detail) = owed {
                    self.note_annotation(detail);
                }
                let before = self.text.len();
                // §12.5.5: "Any transformation applied to the annotation as a whole shall
                // be applied to the appearance within it" — so §12.5.3's adjustment goes
                // between the appearance's own placement and the page's transform, where it
                // is still in default user space and can undo what the page does to it.
                self.view_dependent |= adjust.view_dependent;
                let base = adjust.transform.then(base);
                // Silent, as the annotation's own `/OC` is; a sound playing in the rectangle is
                // still painted below, as it is over an appearance that draws nothing.
                let skipped = self.appearance_skipped(&appearance, id);
                if snapshot && let Some(background) = playing.take() {
                    self.draw_playing(dict, background, page_base);
                }
                if !skipped {
                    // Before the drawing, as a `Do` notes its form before running it: a form the
                    // appearance draws is inside it, and is met first in the reverse search (ADR 3030).
                    self.note_measured_appearance(&appearance, base);
                    self.draw_recorded(&appearance, id, base, &page.resources);
                    self.describe_annotation(dict, before);
                    // §14.7.5.3: an annotation is one of the two kinds of content item, and Table 359
                    // gives it a `/StructParent` of its own. An appearance stream states no `/MCID`,
                    // so this is the only thing that can say its text is in the structure tree — and
                    // §14.8.2.2.2's rule about content that is not would otherwise reclassify every
                    // filled-in field on a tagged form as an artifact.
                    if let Some(tree) = &self.tagged
                        && self.text.len() > before
                        && tree.claims_object(self.document, dict)
                    {
                        self.object_items.push(ObjectSpan {
                            object: id,
                            range: before..self.text.len(),
                            item: ObjectItem::Annotation,
                        });
                    }
                    // §12.5.6.19's `/H`, over the appearance rather than instead of it: the
                    // clause calls it a *highlighting* mode, and what it highlights is whatever
                    // the annotation looks like.
                    if let Some(mark) = highlight {
                        self.draw_highlight(mark, base);
                    }
                }
            }
        }
        if let Some(background) = playing {
            self.draw_playing(dict, background, base);
        }
        if let Some(form) = form {
            self.draw_form_clip(dict, &form, &page.resources, base);
        }
    }

    /// Table 285's form `XObject` clip playing in this screen annotation's rectangle, on the terms
    /// a sound's background is painted on: on the screen alone, and only where the annotation is
    /// shown (ADRs 3407, 4179).
    fn form_shown_in(
        &self,
        dict: &Dictionary,
        id: Option<ObjectId>,
        view: crate::view::AnnotationView<'_>,
    ) -> Option<crate::media::FormInRect> {
        id.and_then(|id| self.view.form_in(id).cloned())
            .filter(|_| {
                self.view.purpose() == crate::optional_content::Purpose::View
                    && crate::annotation::displayed(self.document, dict, view)
            })
    }

    /// ISO 32000-2 Table 285's form `XObject` clip, drawn in its screen annotation's rectangle:
    /// "the form `XObject` shall be rendered as if it were any other data type", in "the rectangle
    /// occupied by the screen annotation" Table 294's `/W` 3 names (ADR 4179).
    ///
    /// Table 294's `/B` is painted first, at `/O`'s opacity, because it "shall be used if the media
    /// object does not entirely cover the rectangle or if it has transparent sections"; then the
    /// form, placed by Table 291's `/F` ([`crate::media::form_placement`]) and clipped to the
    /// rectangle, inside which "Only the portions of the media rectangle that intersect the play
    /// rectangle shall be displayed" for `/F` 4 and a slice's overflow is cut for `/F` 1. The form
    /// runs as an appearance stream does — its `/BBox` its own clip (§8.10.2), its `/Resources`
    /// its names — because both are form `XObject`s drawn over a page by nothing in its content.
    fn draw_form_clip(
        &mut self,
        dict: &Dictionary,
        form: &crate::media::FormInRect,
        page_resources: &Dictionary,
        base: Transform,
    ) {
        let Some(rect) = crate::annotation::rectangle(self.document, dict, "Rect") else {
            return;
        };
        self.draw_playing(dict, form.background, base);
        // §8.10.2 makes `/BBox` required of a form; one without it is no form this can place.
        let Some(bbox) = crate::annotation::rectangle(self.document, &form.form.dict, "BBox")
        else {
            self.note_annotation("a form XObject media clip states no /BBox (§8.10.2)".to_owned());
            return;
        };
        let matrix = crate::annotation::matrix(self.document, &form.form.dict);
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(rect[0], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[3])));
        path.push(PathCommand::LineTo(Point::new(rect[0], rect[3])));
        path.push(PathCommand::Close);
        let Ok(clip) = self.list.add_clip(Clip {
            path,
            transform: base,
            parent: self.annotations_clipped_to,
            fill_rule: FillRule::NonZero,
        }) else {
            self.note(Unsupported::LimitReached { limit: "max_clips" });
            return;
        };
        let appearance = crate::annotation::Appearance {
            content: crate::annotation::Content::Stored(Arc::clone(&form.form)),
            source: None,
            state: None,
            transform: crate::media::form_placement(bbox, matrix, rect, form.fit),
            bbox: Some(bbox),
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            blend: None,
            damaged: None,
        };
        let outer = self.annotations_clipped_to.replace(clip);
        self.draw_appearance(&appearance, base, page_resources);
        self.annotations_clipped_to = outer;
    }

    /// ISO 32000-2 Table 294's background for a media object playing in this screen annotation's
    /// rectangle (`/W` 3): `/B`, "used if the media object does not entirely cover the rectangle",
    /// at `/O`'s "constant opacity value that shall be used in painting the background colour".
    /// A sound covers none of the rectangle, so the whole `/Rect` is filled, in default user space
    /// under the page's transform and above the annotation's appearance, as the media would be.
    fn draw_playing(
        &mut self,
        dict: &Dictionary,
        background: crate::media::Background,
        base: Transform,
    ) {
        let Some(rect) = crate::annotation::rectangle(self.document, dict, "Rect") else {
            return;
        };
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(rect[0], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[3])));
        path.push(PathCommand::LineTo(Point::new(rect[0], rect[3])));
        path.push(PathCommand::Close);
        let [r, g, b] = background.colour;
        self.draw(Command::Fill {
            path: Arc::new(path),
            transform: base,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color {
                r,
                g,
                b,
                a: background.opacity,
            }),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }

    /// §14.9.3's third location for an alternate description: the annotation itself.
    ///
    /// > Any type of annotation (see 12.5, "Annotations") that does not already have a text
    /// > representation, through a Contents entry in the annotation dictionary
    ///
    /// The condition is the clause's own and it is checked rather than assumed: `from` is where
    /// the readback stood before the appearance ran, so an appearance that drew nameable text
    /// *has* a text representation and its `/Contents` is not a substitute for it. One that drew
    /// none — a stamp, a figure, a signature whose glyphs no method can name — has nothing to
    /// vocalise, and the clause says what to say instead.
    ///
    /// The span is empty by construction, because the description replaces nothing: it is what
    /// a screen reader is given *in place of* an annotation that reads as nothing at all.
    /// `speech` puts a word break on each side of it, which is §14.9.3's rule for two
    /// consecutive descriptions and is what keeps it from running into the page's own text.
    fn describe_annotation(&mut self, annotation: &Dictionary, from: usize) {
        if self.text.len() > from {
            return;
        }
        let Object::String(bytes) = self.document.get_key(annotation, "Contents") else {
            return;
        };
        let text = pdf_syntax::text_string(&bytes);
        if text.is_empty() {
            return;
        }
        self.described.push(crate::accessibility::Described {
            range: from..from,
            alt: Some(text),
            expansion: None,
            language: None,
            phrase_languages: pdf_syntax::text_string_languages(&bytes),
        });
    }

    /// Draws §12.5.6.19's `/H` mark over a pressed annotation.
    ///
    /// The clause states the effect arithmetically — "colour values shall be transformed by the
    /// function f(x) = 1 - x" — and §11.3.5.2's Difference mode against white is exactly that:
    /// `B(cb, cs) = |cb - cs|` with every source component at 1 leaves `1 - cb`. So both modes
    /// are one white shape under one blend mode, and neither needs anything new in the display
    /// list or in either backend.
    ///
    /// Not clipped to the appearance's `/BBox`: the clause's subject is "the contents of the
    /// annotation rectangle", which is the rectangle rather than whatever the appearance drew
    /// inside it.
    fn draw_highlight(&mut self, mark: crate::annotation::Mark, base: Transform) {
        let (rect, width) = match mark {
            crate::annotation::Mark::Rectangle(rect) => (rect, None),
            crate::annotation::Mark::Border { rect, width } => (rect, Some(width)),
        };
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(rect[0], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[1])));
        path.push(PathCommand::LineTo(Point::new(rect[2], rect[3])));
        path.push(PathCommand::LineTo(Point::new(rect[0], rect[3])));
        path.push(PathCommand::Close);
        let path = Arc::new(path);
        let paint = Paint::Solid(Color::rgb(1.0, 1.0, 1.0));
        match width {
            None => self.draw(Command::Fill {
                path,
                transform: base,
                fill_rule: FillRule::NonZero,
                paint,
                clip: None,
                mask: None,
                blend: BlendMode::Difference,
            }),
            // §12.5.4 draws a border "completely inside the annotation rectangle", so the
            // stroke is inset by half its own width — the same rule `appearance.rs` applies to
            // the border it draws, and this has to land on the same pixels.
            Some(width) => {
                let half = width / 2.0;
                let inset = [
                    rect[0] + half,
                    rect[1] + half,
                    rect[2] - half,
                    rect[3] - half,
                ];
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(Point::new(inset[0], inset[1])));
                path.push(PathCommand::LineTo(Point::new(inset[2], inset[1])));
                path.push(PathCommand::LineTo(Point::new(inset[2], inset[3])));
                path.push(PathCommand::LineTo(Point::new(inset[0], inset[3])));
                path.push(PathCommand::Close);
                self.draw(Command::Stroke {
                    path: Arc::new(path),
                    transform: base,
                    stroke: Stroke {
                        width,
                        ..Stroke::default()
                    },
                    paint,
                    clip: None,
                    mask: None,
                    blend: BlendMode::Difference,
                });
            }
        }
    }

    /// §12.5.5: "Each appearance stream is a form `XObject`", so Table 95's `/Measure` applies to
    /// a stored appearance as to a form a `Do` draws, and Table 269's unit square maps to its
    /// bounds where §12.5.5's algorithm put them: `/BBox` through `AA` and `base`, the transform
    /// [`Self::draw_appearance`] draws it with (ADR 3061). A construction states no measure, having
    /// no dictionary of the file's.
    fn note_measured_appearance(
        &mut self,
        appearance: &crate::annotation::Appearance,
        base: Transform,
    ) {
        if let (crate::annotation::Content::Stored(stream), Some(bbox)) =
            (&appearance.content, appearance.bbox)
        {
            self.note_measured(&stream.dict, appearance.transform.then(base), bbox);
        }
    }

    /// A stored appearance stream's `/Resources`, or the page's where it states none.
    ///
    /// The inheritance is on the entry's absence, as a form's is (`content/xobject.rs`, ADR 0255);
    /// a `/Resources` Table 93 does not allow, a dictionary, is read as a stream's dictionary or
    /// else as absent, and logged (`FORM_RESOURCES_NOT_A_DICTIONARY`).
    fn stored_resources(
        &mut self,
        stream: &pdf_syntax::Stream,
        page_resources: &Dictionary,
    ) -> Dictionary {
        let stated = self.document.get_key(&stream.dict, "Resources");
        if !matches!(stated, Object::Null | Object::Dictionary(_)) {
            self.record_repair(&crate::repair::FORM_RESOURCES_NOT_A_DICTIONARY);
        }
        stated
            .as_dict()
            .cloned()
            .unwrap_or_else(|| page_resources.clone())
    }

    /// Table 166's `/BM`, which takes §11.6.3's names: one outside Tables 134 and 135 is drawn
    /// as `Normal` and said, as a graphics state's is (ADR 3392).
    fn appearance_blend(&mut self, name: &str) -> BlendMode {
        if known_blend_mode(name.as_bytes()).is_none() {
            self.record_repair(&crate::repair::BLEND_MODE_UNKNOWN);
            self.note(Unsupported::UnknownBlendMode {
                detail: format!("an annotation's appearance states /BM /{name}"),
            });
        }
        blend_mode(name.as_bytes())
    }

    /// Runs one appearance stream, clipped to its `/BBox`.
    fn draw_appearance(
        &mut self,
        appearance: &crate::annotation::Appearance,
        base: Transform,
        page_resources: &Dictionary,
    ) {
        // §12.5.5's stream decoded only as far as its damage, said beside what it drew rather
        // than where it was read — see `crate::annotation::Appearance::damaged` for why the two
        // are different places, and [`Interpreter::content_stream`] for the clause.
        if let Some(stream) = appearance.damaged.clone() {
            self.note(Unsupported::DamagedContentStream { stream });
        }
        let data = match &appearance.content {
            // §12.5.5's stream is one of §7.8.2's four, and it is read as a source rather
            // than as a buffer for the reason ADR 0427 gives: a bomb inside an appearance is
            // as effective as one inside a page, and the memo's own condition decides which
            // of the two shapes it gets.
            crate::annotation::Content::Stored(stream) => {
                let Ok(content) = crate::content::reader::NestedContent::of(
                    self.document,
                    stream,
                    "an annotation's appearance stream (§12.5.5)".to_owned(),
                ) else {
                    self.note_annotation("undecodable appearance stream".to_owned());
                    return;
                };
                content
            }
            crate::annotation::Content::Constructed { bytes, .. } => {
                crate::content::reader::NestedContent::constructed(
                    Arc::from(bytes.as_slice()),
                    "a constructed appearance stream (§12.7.4.3)".to_owned(),
                )
            }
        };

        let transform = appearance.transform.then(base);
        let mut state = GraphicsState::initial(transform);
        // Table 166: `/ca` and `/CA` are the opacities a *constructed* appearance's nonstroking
        // and stroking operations use. A stored stream carries 1.0 here, because §12.5.2 has a
        // reader ignore both — see `crate::annotation`.
        state.fill_alpha = appearance.fill_alpha;
        state.stroke_alpha = appearance.stroke_alpha;
        if let Some(name) = &appearance.blend {
            state.blend = self.appearance_blend(name);
        }

        // §8.10.2: a form `XObject`'s `/BBox` "shall be" the clip for its content. §12.5.5
        // relies on that — the whole algorithm is about making the box cover `/Rect`, and
        // an appearance drawing outside its own box would spill across the page.
        //
        // **A construction is not a form XObject and may have no box at all**: four subtypes
        // state their geometry "in default user space" rather than inside a box, and a file whose
        // `/Rect` does not contain what its own `/L` or `/QuadPoints` states would otherwise have
        // those marks clipped away in silence.
        // `crate::appearance::Constructed::bounded` is the reading; ADR 0193 is the argument.
        //
        // §14.11.2.1's clip is not part of that exception either, and it is not a `Clip` here:
        // an annotation is drawn over the page and is not exempt from where the page's contents
        // stop, but that boundary is the whole list's and is stated once, as
        // `DisplayList::set_content_clip`. So what this builds is the box alone.
        let clip = match appearance.bbox {
            Some(bbox) => {
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(Point::new(bbox[0], bbox[1])));
                path.push(PathCommand::LineTo(Point::new(bbox[2], bbox[1])));
                path.push(PathCommand::LineTo(Point::new(bbox[2], bbox[3])));
                path.push(PathCommand::LineTo(Point::new(bbox[0], bbox[3])));
                path.push(PathCommand::Close);
                let Ok(clip) = self.list.add_clip(Clip {
                    path,
                    transform,
                    // `None` for a page of this document; §8.10.4's imported page is drawn
                    // inside the proxy's bounding box and so are its appearances. See
                    // [`Interpreter::annotations_clipped_to`].
                    parent: self.annotations_clipped_to,
                    fill_rule: FillRule::NonZero,
                }) else {
                    self.note(Unsupported::LimitReached { limit: "max_clips" });
                    return;
                };
                Some(clip)
            }
            None => self.annotations_clipped_to,
        };
        state.clip = clip;

        // §7.8.3: an appearance stream is a form `XObject` (§12.5.5), and one written before
        // PDF 1.2 may omit `/Resources` altogether, in which case the page's dictionary is
        // what its names are looked up in. An empty dictionary instead loses every named font
        // and image the appearance draws with.
        //
        // Errata Collection 3 Issue #128 strikes §7.8.3's bullet — "All resources that are
        // referenced from those forms and fonts shall be inherited from the resource dictionary
        // of the page on which they are used" — and replaces it with NOTE 3, which is
        // informative and reports the rule rather than stating it: "PDF files written obeying
        // earlier versions of PDF may have omitted the Resources entry in form XObjects, Type 3
        // glyph descriptions or annotation appearance streams used on a page. Those earlier
        // versions state that resources that were referenced from those content streams can be
        // inherited from the resource dictionary of the page on which they are used." The
        // inheritance is therefore a *choice* about malformed and pre-2.0 files rather than a
        // `shall` — and NOTE 3 is the wider of the two, since it names an annotation
        // appearance stream where the struck bullet named only forms and Type 3 fonts, which is
        // exactly the case this line is. ADR 0255.
        let resources = match &appearance.content {
            crate::annotation::Content::Stored(stream) => {
                self.stored_resources(stream, page_resources)
            }
            // A constructed stream names at most the fonts §12.7.4.3's `/DA` string reaches,
            // which `crate::appearance` took from Table 224's `/DR`. Everything else it draws
            // is a path in a device colour and names nothing.
            crate::annotation::Content::Constructed { resources, .. } => resources.clone(),
        };

        // §8.7.2, of where a pattern's matrix points:
        //
        // > Similarly, if a pattern is used within a form XObject (see 8.10, "Form XObjects" ),
        // > the pattern matrix maps pattern space to the form's default user space (that is, the
        // > form coordinate space at the time the form is painted with the Do operator).
        //
        // **An appearance stream is a form XObject** — §12.5.5 says so and the comment above
        // this one repeats it — so its patterns map to *its* default space, not to the page's.
        // `run_form` has done this since it was written; this path is the other way into a
        // form's content and did not, so a shading pattern in an annotation's appearance was
        // positioned by the page's default transform. `issue7821.pdf` is a stamp whose rounded
        // box is filled with a `PatternType 2` axial shading: the page's crop box starts at x
        // 445.966 and the shading's `/Coords` run from 163.729 to 315.349, so the whole axis
        // landed off the visible page and `/Extend [true true]` painted the box one flat colour.
        // ADR 0160.
        let outer_base = std::mem::replace(&mut self.base, transform);
        // §14.7.5.2's identifier is unique within its own content stream, and Table 357's `/Stm`
        // names an appearance stream as readily as a form — "see 8.10, "Form XObjects" and 12.5.5,
        // "Appearance streams"". So a sequence closing in here is *not* the page's, whatever
        // number it carries — and where the appearance dictionary named the stream by an indirect
        // reference, it is a stream `/Stm` can name, by the object it is. `Unnameable` is left
        // for what a reference genuinely cannot reach: a stream written directly into the
        // dictionary, or a construction (§12.7.4.3), which is this program's bytes and has no
        // object at all. This used to be `Unnameable` for every appearance, a limit `doc/todo/31`
        // carried; `crate::annotation::Appearance::source` is the reference carried through.
        let outer_stream = std::mem::replace(
            &mut self.stream,
            appearance
                .source
                .map_or(ContentStream::Unnameable, ContentStream::Object),
        );
        // §14.7.5.4's route back is per stream, and an appearance stream may state a
        // `/StructParents` of its own like any other; a stored one that does is read with its own
        // array rather than with the page's.
        let outer_structure = match &appearance.content {
            crate::annotation::Content::Stored(stream) => {
                self.enter_stream_structure(appearance.source, &stream.dict)
            }
            crate::annotation::Content::Constructed { .. } => None,
        };
        // An appearance is itself a form, so it is one level of nesting and a chain of forms
        // inside it is bounded the same way one inside the page content is.
        let mark = self.list.command_count();
        self.enter_ledger_frame(super::ledger::Route::Appearance, appearance.source);
        match &appearance.content {
            // §12.5.5 makes a stored appearance a transparency group whatever its dictionary
            // says — the entry decides only which group — and states how that group meets the
            // page it is drawn over:
            //
            // > The transparency group shall be composited with a backdrop consisting of the
            // > page content along with any previously painted annotations,
            //
            // *using the value of the BM entry in the annotation dictionary* and a soft mask of
            // None, in the words of pdf-issues #850's correction, which the PDF TWG agreed and
            // pdf-issues.pdfa.org publishes and which is therefore the standard (ADR 3581).
            //
            // `state` is that composite as well as the content's own start, which is why one
            // value is passed twice: §11.6.6 has [`Interpreter::run_transparency_group`] reset
            // the blend mode, both alpha constants and the soft mask on the *inner* copy — the
            // parameters "apply to the group as a whole" — and read the outer one for what the
            // group is painted with. Its `/BM` is there (`crate::annotation::blend_mode`), its
            // opacity is 1.0 because Table 166, §12.5.2 and the corrected sentence all keep
            // `/ca` and `/CA` off a stored stream, and its soft mask is `None` because
            // `GraphicsState::initial` starts with none and this clause asks for none.
            crate::annotation::Content::Stored(stream) => {
                let group = self.appearance_group(&stream.dict);
                self.run_transparency_group(&group, &data, &resources, &state, &state);
            }
            // A construction (§12.7.4.3) is this program's own bytes: it states no `/Group`,
            // and Table 166 states its `/ca` and `/CA` as the opacities its operations use
            // rather than as a group's constant, which is what `state` already carries.
            crate::annotation::Content::Constructed { .. } => self.run(&data, &resources, &state),
        }
        self.leave_ledger_frame();
        self.leave_stream_structure(outer_structure);
        self.stream = outer_stream;
        // §8.10.2's box clips the appearance, and where it cuts nothing it is taken back off.
        // A widget's border is the case this was found on: `bug1863910.pdf` states
        // `0.5 0.5 149 21 re s` inside a `/BBox [0 0 150 22]`, so a one-point stroke's outer
        // edge lies *exactly* on the box, and multiplying the stroke's anti-aliased coverage by
        // the clip's cost it **22% of the page's ink**. ADR 0165.
        if let Some(bbox) = appearance.bbox {
            let box_in_page = Rect::from_corners(
                transform.apply(Point::new(bbox[0], bbox[1])),
                transform.apply(Point::new(bbox[2], bbox[3])),
            );
            self.unclip_redundant(
                mark,
                box_in_page,
                Transform::IDENTITY,
                self.annotations_clipped_to,
            );
        }
        self.base = outer_base;
    }
}

/// The smallest axis-aligned rectangle holding `bbox`'s four corners mapped through `transform`:
/// where §8.10.2's clip lets an appearance's marks reach, in the display list's space.
///
/// A rectangle rather than the quadrilateral because a widget's appearance is placed by §12.5.5's
/// algorithm onto `/Rect`, which is axis-aligned on the page unless the page rotates by a quarter
/// turn, and a quarter turn keeps it axis-aligned; only a `/Matrix` with a shear makes this box
/// larger than the clip, and then it admits a glyph the clip would cut, never the other way.
fn clip_box(bbox: [f32; 4], transform: Transform) -> [f32; 4] {
    let corners = [
        Point::new(bbox[0], bbox[1]),
        Point::new(bbox[2], bbox[1]),
        Point::new(bbox[2], bbox[3]),
        Point::new(bbox[0], bbox[3]),
    ]
    .map(|corner| transform.apply(corner));
    corners.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |[x0, y0, x1, y1], corner| {
            [
                x0.min(corner.x),
                y0.min(corner.y),
                x1.max(corner.x),
                y1.max(corner.y),
            ]
        },
    )
}
