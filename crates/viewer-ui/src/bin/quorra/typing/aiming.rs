//! Which control a press or a focus addresses, and whether it takes characters at all.

use viewer_core::{Answer, Command, Edit, Query};
use viewer_host::form::{Clicked, ControlKind, control_kind};

use super::obscured::Held;
use super::{Aim, Pressed, Target, Typing, placed, within};
use crate::app::App;

impl App {
    /// Starts or stops typing, at a point of the page's own viewport.
    ///
    /// **The point is the caller's** (ADR 0425), because a pointer is not the only thing that
    /// clicks: an assistive technology asking `org.a11y.atspi.Action` for a click names a *node*,
    /// and [`App::click_page`] turns that into the same three steps a mouse takes. Reading
    /// `self.cursor` here would aim the keyboard wherever the mouse happened to be resting.
    ///
    /// A press inside a field somebody can type into aims the keyboard at it; a press anywhere
    /// else puts the keyboard back on the page. §12.7.5.1's four field types are not equal here —
    /// a button has no text and a signature field's value is a dictionary — and the *core* is what
    /// draws that line: `Answer::Field`'s value is `None` for a field whose value is not text and
    /// `Some("")` for an empty one, which is the same distinction §12.7.4.3 makes when it decides
    /// what to lay out.
    pub(crate) fn aim_at_field(&mut self, at: (f32, f32)) {
        if self.leave_field(Some(at)) {
            self.obscured = None;
        }
        let was = self.typing.is_some();
        // §12.5.6.6 first, because the core hit-tests it first: an annotation a person added is
        // drawn after the page's own `/Annots` and the thing on top is the thing under the
        // pointer. Asking in the other order would put the keyboard in a field underneath a note.
        if let Some(typing) = self.aim_at_free_text(at) {
            self.typing = Some(typing);
            return;
        }
        // **The caret goes where the click went**, which is `Query::Offset` — the inverse of
        // `Query::Caret` (ADR 0225). The point names the field and is also the point measured,
        // because a press is one place; a drag then asks the same question with the pointer's place
        // instead.
        let offset = match self.viewer.query(Query::Offset { at, point: at }) {
            Answer::Offset(offset) => Some(offset),
            _ => None,
        };
        self.typing = self.typing_in_the_field_at(at, offset);
        if was && self.typing.is_none() {
            viewer_host::tell!("note: the keyboard is back on the page");
        }
    }

    /// The keyboard in the field at a point, the caret `offset` into its value or at its end, or
    /// `None` where no field there takes typed characters.
    ///
    /// The press and §12.5.1's tab walk both come here, because the walk is a second way into a
    /// field and a rule that held for one of them would be a rule with a hole in it.
    fn typing_in_the_field_at(&self, at: (f32, f32), offset: Option<usize>) -> Option<Typing> {
        let Answer::Field {
            name,
            value: Some(shown),
        } = self.viewer.query(Query::FieldAt(at))
        else {
            return None;
        };
        let pressed = self.control_at(at)?;
        let said = crate::said(&name.shown());
        // The end of the value is what a field whose layout could not answer falls back to.
        let offset = offset.unwrap_or(shown.text.len());
        let target = Target::Field(pressed.annotation);
        let typing = Typing::at_offset(target, within(pressed.quad, at), offset);
        // Table 231 bit 14: the value answers as bullets, so the characters are this window's to
        // hold while it has the keyboard (`obscured`, ADR 9520).
        if shown.obscured {
            viewer_host::tell!("note: typing into the password field {said}, which shows bullets");
            return Some(self.aimed_at_password(typing, &name.qualified, &shown.text));
        }
        // **Table 233 bit 19's other half.** `Answer::Field` answers a combo box with characters
        // whether or not the flag is set — correctly, because the value *is* text and §12.7.4.3
        // lays it out — so "has a text value" does not say "takes typed characters": a person could
        // type *Purple* into a drop-down whose options are Red and Blue, and the file took it. The
        // bit binds in both directions and `ControlKind::takes_typed_characters` is where that
        // sentence lives for all three hosts (ADR 0596).
        if !pressed.kind.takes_typed_characters() {
            if matches!(pressed.kind, ControlKind::List { .. }) {
                viewer_host::tell!(
                    "note: {said} is a list box — the arrows select one of its options"
                );
            } else {
                viewer_host::tell!(
                    "note: {said} takes one of its own entries and nothing typed — the arrows \
                     choose one, and Space shows them all (ISO 32000-2 Table 233 bit 19 is clear)"
                );
            }
            return None;
        }
        viewer_host::tell!("note: typing into the field {said}");
        Some(typing)
    }

    /// Where what is being typed into is on the screen now, in the page viewport's device pixels:
    /// the point the core is asked about it by. `None` where no page on the screen holds it.
    ///
    /// The focused widget answers `Query::Focus`, which reads one annotation; a field another
    /// annotation lies over takes the press and not the focus, and is found among the page's.
    pub(crate) fn typing_at(&self, typing: Typing) -> Option<(f32, f32)> {
        let quad = match typing.target {
            Target::Field(widget) => match self.viewer.query(Query::Focus) {
                Answer::Focus { object, quad } if object == widget => quad,
                _ => {
                    let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
                        return None;
                    };
                    let mut widgets = fields.iter().flat_map(|field| &field.widgets);
                    widgets.find(|one| one.annotation == widget)?.quad
                }
            },
            Target::FreeText(annotation) => self.free_text_quad(annotation)?,
            // A note's window is this host's own layout (`Self::note_offset`).
            Target::Note(_) => return None,
        };
        Some(placed(quad, typing.within))
    }

    /// A free text annotation's rectangle on the screen, wherever it now is.
    fn free_text_quad(&self, annotation: pdf_syntax::ObjectId) -> Option<[f32; 8]> {
        let holding = viewer_core::Holding::Object(annotation);
        match self.viewer.query(Query::Annotation(holding)) {
            Answer::Annotation { quad, .. } => Some(quad),
            _ => None,
        }
    }

    /// Takes the keyboard out of a field the core's focus has left: a page turned by a key, the
    /// wheel or a script, or a script that moved the focus (ADR 10050).
    ///
    /// The core commits the field as the focus leaves it (ADR 1592), so typing on would put
    /// characters into a value nothing commits. A page turned gives the keyboard to the page, and
    /// a focus moved to another field takes the keyboard there with it. A file-select control was
    /// committed with its pathname alone, so the file is read here (ADR 7939); where it names no
    /// readable file the control is emptied, the typing being past abandoning.
    pub(crate) fn follow_the_focus(&mut self) {
        let Some(typing) = self.typing else { return };
        let Target::Field(widget) = typing.target else {
            return;
        };
        let focus = match self.viewer.query(Query::Focus) {
            Answer::Focus { object, .. } => Some(object),
            _ => None,
        };
        if focus == Some(widget) {
            self.typing = Some(Typing {
                focused: true,
                ..typing
            });
            return;
        }
        if !typing.focused {
            return;
        }
        self.typing = None;
        self.obscured = None;
        viewer_host::tell!("note: the field being typed into has lost the focus, which commits it");
        if let Some((current, aim)) = self.aimed(typing)
            && let Aim::Field(field) = &aim
        {
            let read = self.commit_chosen_file(&aim, &current);
            if !read {
                self.dispatch(Command::Edit(Edit::SetField {
                    field: field.clone(),
                    value: viewer_core::Entered::Text(String::new()),
                }));
            }
            self.dispatch(Command::CommitField {
                field: field.clone(),
                by: viewer_core::Committing::Unstated,
            });
        }
        if focus.is_some() {
            self.aim_at_focus();
        }
    }

    /// The control a point is on: §12.7.4.2's name, the widget pressed, and what kind it is.
    ///
    /// **Two questions and not one**, because they answer about different things: `Query::FieldAt`
    /// says which *field* a point is in and whether its value is text, and `Query::Fields` says
    /// what §12.7.5's flags make the *control*. Table 233 bit 19 is a fact about the control, so
    /// nothing in the first answer could carry it. `App::toggle_button` has asked this pair since
    /// ADR 0235 for §12.7.5.2's own flag; this is that walk named once instead of twice.
    ///
    /// The *last* widget covering the point, because §12.5.2 draws them in `/Annots` order and the
    /// one on top is the one under the pointer.
    pub(super) fn control_at(&self, at: (f32, f32)) -> Option<Pressed> {
        let Answer::Field { name, .. } = self.viewer.query(Query::FieldAt(at)) else {
            return None;
        };
        let qualified = name.qualified;
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return None;
        };
        let field = fields
            .iter()
            .find(|field| field.name.qualified == qualified)?;
        let widget = field
            .widgets
            .iter()
            .rev()
            .find(|widget| viewer_host::covers(widget.quad, at))?;
        Some(Pressed {
            field: qualified,
            annotation: widget.annotation,
            quad: widget.quad,
            kind: control_kind(&field.control),
            read_only: field.read_only,
        })
    }

    /// Enter in a single-line field: the commit, and the keyboard back on the page.
    ///
    /// §12.7.5.3's file-select control: "the field's text represents the pathname of a file whose
    /// contents shall be submitted as the field's value". Enter is where this window commits a
    /// field, so the pathname `current` becomes a file *here* rather than on every keystroke — a
    /// filesystem read per character would be this host opening a file sixty times a second (ADR
    /// 1216) — and Escape, which abandons the typing, chooses none (ADR 2756).
    pub(super) fn commit_on_enter(&mut self, aim: Aim, current: &str) -> bool {
        let read = self.commit_chosen_file(&aim, current);
        let Aim::Field(field) = aim else {
            return false;
        };
        self.typing = None;
        self.obscured = None;
        // A path that named no readable file abandons the typing, which is Escape's command:
        // committing it would put the wrong value under the right name (trap 5, ADR 3041).
        self.dispatch(if read {
            Command::CommitField {
                field,
                by: viewer_core::Committing::Enter,
            }
        } else {
            Command::CancelField { field }
        });
        viewer_host::tell!("note: the keyboard is back on the page");
        self.redraw();
        true
    }

    /// The keyboard leaving the field it is in by a Tab, a press elsewhere or a page turned: a
    /// file-select control's file is read here as Enter reads it (ADR 7939).
    ///
    /// §12.7.5.3: "the field's text represents the pathname of a file whose contents shall be
    /// submitted as the field's value". The core commits the pathname where the focus leaves the
    /// widget (ADR 1592), and a pathname committed with no file read behind it submits nothing,
    /// so the file is read before the message that moves the focus. A path that names no
    /// readable file abandons the typing, as at Enter (ADR 3041). `to` is where a press landed:
    /// a press inside the same field moves its caret and leaves nothing.
    ///
    /// Answers whether the field was left. **What was typed into a password field is let go where the
    /// keyboard goes, not here**: a page turned past the last page turns nothing, the keyboard stays, and
    /// the next key goes on from the characters this window holds.
    pub(crate) fn leave_field(&mut self, to: Option<(f32, f32)>) -> bool {
        let Some(typing) = self.typing else {
            return false;
        };
        let Some((current, aim)) = self.aimed(typing) else {
            self.obscured = None;
            return true;
        };
        let Aim::Field(field) = &aim else {
            return false;
        };
        if let Some(at) = to
            && let Answer::Field { name, .. } = self.viewer.query(Query::FieldAt(at))
            && name.qualified == *field
        {
            return false;
        }
        if !self.commit_chosen_file(&aim, &current) {
            self.dispatch(Command::CancelField {
                field: field.clone(),
            });
        } else if !typing.focused {
            // A field another annotation lies over never had the core's focus, whose leaving is
            // what commits every other (ADR 10050).
            self.dispatch(Command::CommitField {
                field: field.clone(),
                by: viewer_core::Committing::Unstated,
            });
        }
        true
    }

    /// Escape while a field or an annotation has the keyboard: the keyboard back on the page, and
    /// for a field what was typed abandoned (ADR 2756).
    pub(super) fn abandon_on_escape(&mut self, aim: &Aim) -> bool {
        self.typing = None;
        self.obscured = None;
        if let Aim::Field(field) = aim {
            self.dispatch(Command::CancelField {
                field: field.clone(),
            });
            viewer_host::tell!("note: the typing is abandoned");
        }
        viewer_host::tell!("note: the keyboard is back on the page");
        // The caret goes with the keyboard, and the window is what has to be told: an annotation's
        // Escape changes nothing about the *document*, so no command is sent and nothing else
        // would ask for the frame that takes the caret off the screen.
        self.redraw();
        true
    }

    /// Whether the control at a point is a text field Table 231 bit 13 keeps to one line, or a
    /// combo box's edit — the two controls whose Enter is the commit rather than a character.
    pub(super) fn single_line(&self, at: (f32, f32)) -> bool {
        self.control_at(at).is_some_and(|pressed| {
            matches!(
                pressed.kind,
                ControlKind::Entry {
                    multiline: false,
                    ..
                } | ControlKind::Combo { .. }
            )
        })
    }

    /// Aims the keyboard at §12.5.6.6's annotation under the point, whoever wrote it.
    ///
    /// The same two questions a field takes, in the same order and for the same reasons:
    /// `Query::FreeTextAt` names the annotation and hands back Table 166's `/Contents` as it reads
    /// now, and `Query::Offset` says where inside that text the press landed. Neither is a second
    /// implementation of anything — the core answers both from §12.7.4.3's own layout, which is
    /// the subclause §12.5.6.6 sends this subtype to.
    ///
    /// **This host needed not one line to reach the file's own annotations** (ADR 0304): the core
    /// answered `Query::FreeTextAt` for an annotation a person had added and now answers it for
    /// the producer's too, and `Edit::SetFreeText` already named its target by object. A capability
    /// that arrives through an existing message is what `doc/ui-boundary.md` is arguing for.
    pub(super) fn aim_at_free_text(&mut self, at: (f32, f32)) -> Option<Typing> {
        let Answer::FreeText {
            annotation, text, ..
        } = self.viewer.query(Query::FreeTextAt { at })
        else {
            return None;
        };
        viewer_host::tell!(
            "note: typing into the text box {} {}",
            annotation.number,
            annotation.generation
        );
        let caret = match self.viewer.query(Query::Offset { at, point: at }) {
            Answer::Offset(offset) => offset,
            _ => text.len(),
        };
        let place = self
            .free_text_quad(annotation)
            .map_or(super::MIDDLE, |quad| within(quad, at));
        Some(Typing::at_offset(
            Target::FreeText(annotation),
            place,
            caret,
        ))
    }

    /// §12.7.5.2's two toggling kinds, clicked at a point of the page's own viewport.
    ///
    /// The point is the caller's, for the reason [`App::aim_at_field`] gives.
    ///
    /// **What `Query::Fields` made possible and nothing else could.** `Edit::SetField` takes a
    /// string, and for a check box or a radio button the only strings that mean anything are the
    /// names Table 170's appearance dictionary is keyed by — §12.7.5.2.3 makes `/V` "a name object
    /// representing the check box's appearance state, which shall be used to select the
    /// appropriate appearance from the appearance dictionary" — and those names are the file's own
    /// invention. This host had no way to learn one, so it could type into a form and not tick a
    /// box in it. `FormWidget::on_state` is the name to send. ADR 0235.
    ///
    /// Which widget: `Query::FieldAt` is the hit test, because it is the model's own and because a
    /// second one here could disagree with it; the quadrilaterals then say *which of the field's
    /// widgets* the point was in, which is the question §12.7.5.2.4's set makes real — "at most
    /// one button in a set may be on at any given time", and the one that goes on is the one under
    /// the pointer.
    ///
    /// What to send: §12.7.5.2.4 states the rule for turning one off, and it is a flag rather than
    /// a convention — "\[i]f set, exactly one radio button shall be selected at all times;
    /// selecting the currently selected button has no effect. If clear, clicking the selected
    /// button deselects it, leaving no button selected."
    ///
    /// Table 227 bit 1 is checked here as well as in the core, and neither is redundant: the core
    /// refuses the edit, and a host that sent it anyway would be a program that looks broken
    /// rather than one that obeys the document.
    ///
    /// **The rule itself is [`viewer_host::form::clicked`]**, one copy for three windows, so that
    /// each asks Table 227 before deciding §12.7.5.2 rather than reading its own toolkit's button
    /// (ADR 0630). The match is exhaustive in all three windows, which is what makes a case added
    /// to [`viewer_host::Clicked`] a compile error in three places.
    ///
    /// [`viewer_host::form::clicked`]: viewer_host::clicked
    /// [`viewer_host::Clicked`]: viewer_host::Clicked
    ///
    /// An assistive technology's click has no button to go down and come up, so for it, `whole`, the
    /// value and what turning the button does are the one [`Edit::Turn`] a key sends, and the answer
    /// is `true`: neither a press nor a release is left to tell (ADR 10147).
    pub(crate) fn toggle_button(&mut self, at: (f32, f32), whole: bool) -> bool {
        let clicked = viewer_host::clicked(&self.viewer, at);
        // `false`: this host draws the page's own widget appearances, so a click on a text or
        // choice field is one it aims a caret or a list at rather than one it cannot reach.
        if let Some(said) = clicked.note() {
            viewer_host::tell!("note: {said}");
        }
        match clicked {
            Clicked::Toggles {
                name,
                value,
                entered,
                annotation,
            } => {
                viewer_host::tell!("note: setting the field {} to {value}", name.shown());
                if whole {
                    self.dispatch(viewer_host::form::turned(
                        annotation,
                        name.qualified,
                        entered,
                        None,
                    ));
                    return true;
                }
                self.dispatch(Command::Edit(Edit::SetField {
                    field: name.qualified,
                    value: entered,
                }));
            }
            // Each of these has already been said by `note` above, or is not this method's:
            // `aim_at_field` and `lists_choices` ran before it for `Aimed`, and `Command::Pointer`
            // carries §12.6.3's triggers for `Pointed` and for the page.
            Clicked::ReadOnly { .. }
            | Clicked::Stays { .. }
            | Clicked::Unnamed { .. }
            | Clicked::Pointed { .. }
            | Clicked::Aimed { .. }
            | Clicked::Page => {}
        }
        false
    }

    /// Aims the keyboard at whatever §12.5.1's tab walk just landed on, where it takes text.
    ///
    /// **The decision `doc/todo/33` left open, and it needed no new message.** The worry it
    /// recorded was that a focus ring on a *button* means something else — a press activates it,
    /// it does not take characters — and the answer is the one this host already uses for a
    /// click: `Answer::Field`'s value is `Some` only for a field §12.7.4.3 lays text out for, so
    /// the same question decides both. What was missing was only the *point*, and `Query::Focus`
    /// answers with the annotation's quadrilateral in the same device pixels `Query::FieldAt`
    /// takes, so [`Self::place_on`]'s point inside the ring is the one to ask about.
    ///
    /// A walk onto anything else takes the keyboard back to the page, which is what makes Tab out
    /// of a field stop typing without a second binding for it.
    pub(crate) fn aim_at_focus(&mut self) {
        let Answer::Focus { object, quad } = self.viewer.query(Query::Focus) else {
            self.typing = None;
            return;
        };
        let Some(at) = self.place_on(object, quad) else {
            self.typing = None;
            self.redraw();
            return;
        };
        // The end of the value, and here that is not a fallback: a tab press names no point inside
        // the value, so there is nothing for `Query::Offset` to measure and the end is the place
        // ADR 0211 chose for a walk that arrives without one.
        self.typing = self.typing_in_the_field_at(at, None).map(|typing| Typing {
            focused: true,
            ..typing
        });
        self.redraw();
    }

    /// A point of the widget `focused`, shown at `quad`, that answers for it and for no field lying
    /// over it: its middle where that does, else the nearest place where it is the one on top. `None`
    /// for an annotation of no field that lies under one, and, said, for a field under others
    /// everywhere that was tried.
    ///
    /// Every question typing asks — the value, the caret, the offset — names its field by a point,
    /// and a point two fields share names the one on top, while §12.5.1's focus is on one widget by
    /// name. The characters belong to the widget the ring is round (ADR 10111).
    pub(super) fn place_on(
        &self,
        focused: pdf_syntax::ObjectId,
        quad: [f32; 8],
    ) -> Option<(f32, f32)> {
        let middle = middle(quad);
        let Some(over) = self.control_at(middle) else {
            // No field answers there: a push button's or a link's ring, which takes no characters.
            return Some(middle);
        };
        if over.annotation == focused {
            return Some(middle);
        }
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return None;
        };
        let widgets = || fields.iter().flat_map(|field| &field.widgets);
        if !widgets().any(|widget| widget.annotation == focused) {
            // A link's ring under a field: it takes no characters, and they are not that field's.
            return None;
        }
        let others: Vec<_> = widgets()
            .filter(|widget| widget.annotation != focused)
            .map(|widget| viewer_host::bounds(widget.quad))
            .collect();
        // What lies under the focused widget cuts it up and hides none of it, so a cell another
        // widget shares is asked like any other.
        let place = cells(viewer_host::bounds(quad), &others)
            .into_iter()
            .take(PLACES_ASKED)
            .find(|at| {
                self.control_at(*at)
                    .is_some_and(|there| there.annotation == focused)
            });
        if place.is_none() {
            viewer_host::tell!(
                "note: no place was found where the focused field is not under another, so the \
                 keyboard stays on the page"
            );
        }
        place
    }

    /// What the thing being typed into says now, and how an edit to it is addressed.
    ///
    /// One question per keystroke, asked twice — once before the key is applied and once after,
    /// because what the *document* took is what the caret has to be clamped to (ADR 0197). Which
    /// question it is depends on the target and nothing else does: a field is addressed by
    /// §12.7.4.2's qualified name and §12.5.6.6's annotation by its object, because an annotation
    /// has no name for anything to address it by.
    ///
    /// `None` where no page on the screen holds the thing any more, which is what takes the
    /// keyboard back to the page.
    pub(super) fn aimed(&self, typing: Typing) -> Option<(String, Aim)> {
        let at = self.typing_at(typing)?;
        match typing.target {
            Target::Field(_) => match self.viewer.query(Query::FieldAt(at)) {
                // Table 231 bit 14's field answers with its echo, and what stands behind it is
                // this window's to know: `password_held` says which of the two this is (ADR 9520).
                Answer::Field {
                    name,
                    value: Some(shown),
                } if shown.obscured => {
                    let (Held::Typed(text) | Held::Unread(text)) = self.password_held(typing)?;
                    Some((text, Aim::Field(name.qualified)))
                }
                Answer::Field { name, value } => Some((
                    value.map_or_else(String::new, |shown| shown.text),
                    Aim::Field(name.qualified.clone()),
                )),
                _ => None,
            },
            Target::FreeText(annotation) => match self.viewer.query(Query::FreeTextAt { at }) {
                Answer::FreeText { text, .. } => Some((text, Aim::FreeText(annotation))),
                _ => None,
            },
            // A note's window is typed into by `typed_into_note`, which reads the window's text.
            Target::Note(_) => None,
        }
    }
}

/// The middle of a quadrilateral, which is inside the widget's `/Rect` by construction: §12.5.5
/// places the appearance *on* that rectangle and `Query::Focus` answers with it.
fn middle(quad: [f32; 8]) -> (f32, f32) {
    (
        f32::midpoint(quad[0], quad[4]),
        f32::midpoint(quad[1], quad[5]),
    )
}

/// How many places of a widget [`App::place_on`] asks about. Each question reads the form, and a
/// file may pile up fields whose edges cut one another into millions of cells.
const PLACES_ASKED: usize = 256;

/// The middles of the cells the edges of `others` cut `(left, top, width, height)` into, the
/// nearest its own middle first.
///
/// Upright rectangles only, which is what a widget's `/Rect` is at every one of §7.7.3.3's quarter
/// turns, so one widget is on top in the whole of a cell and one point of each is enough.
fn cells(
    (left, top, width, height): (f32, f32, f32, f32),
    others: &[(f32, f32, f32, f32)],
) -> Vec<(f32, f32)> {
    let (right, bottom) = (left + width, top + height);
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    let over: Vec<_> = others
        .iter()
        .map(|&(x, y, w, h)| (x, y, x + w, y + h))
        .filter(|&(x0, y0, x1, y1)| x0 < right && x1 > left && y0 < bottom && y1 > top)
        .collect();
    let between = |low: f32, high: f32, edges: Vec<f32>, middle: f32| -> Vec<f32> {
        let mut cuts: Vec<f32> = edges.into_iter().map(|cut| cut.clamp(low, high)).collect();
        cuts.extend([low, high]);
        cuts.sort_by(f32::total_cmp);
        let mut middles: Vec<f32> = cuts
            .windows(2)
            .filter_map(|pair| match pair {
                [from, to] if from < to => Some(f32::midpoint(*from, *to)),
                _ => None,
            })
            .collect();
        middles.sort_by(|one, other| (one - middle).abs().total_cmp(&(other - middle).abs()));
        // No more of one side than places are asked about, so a pile of fields stays cheap.
        middles.truncate(PLACES_ASKED);
        middles
    };
    let columns = between(
        left,
        right,
        over.iter().flat_map(|at| [at.0, at.2]).collect(),
        middle.0,
    );
    let rows = between(
        top,
        bottom,
        over.iter().flat_map(|at| [at.1, at.3]).collect(),
        middle.1,
    );
    let mut places: Vec<(f32, f32)> = columns
        .iter()
        .flat_map(|x| rows.iter().map(move |y| (*x, *y)))
        .collect();
    let from_the_middle = |&(x, y): &(f32, f32)| (x - middle.0).hypot(y - middle.1);
    places.sort_by(|one, other| from_the_middle(one).total_cmp(&from_the_middle(other)));
    places
}
