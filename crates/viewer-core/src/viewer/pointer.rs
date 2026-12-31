//! A pointer over, on and off the page: §12.5.5's appearances, §12.6.3's triggers and what a
//! release activates.

use std::sync::Arc;

use pdf_model::action::Trigger;
use pdf_model::view::CommitKey;
use pdf_model::view::Pointer;
use pdf_syntax::ObjectId;

use super::authorizing::deliver;
use super::editing::{commit, commit_typed, is_widget_of};
use super::layout::damage;
use super::scripts::another_act;
use super::{DocumentId, Standing, Viewer};
#[cfg(doc)]
use crate::Query;
use crate::command::PointerAction;
use crate::event::{Event, Extraction};
use crate::interact;
use crate::open::{Chosen, Open};

impl Viewer {
    /// §12.5.5's three appearances, and what a release activates.
    ///
    /// The pointer state is only changed for an annotation that *states* the appearance in
    /// question, because changing it invalidates the page's display list: a cursor crossing a
    /// link whose only appearance stream is `/N` would otherwise re-interpret the page — 2 000 M
    /// instructions — for a picture that cannot differ.
    ///
    /// **Which annotation the pointer is on is `annotation_at`'s answer and not `link_at`'s**
    /// (ADR 0177). §12.5.5 is written about an annotation — "\[a]n annotation may define as many
    /// as three separate appearances" — and §12.5.6.19's `/H` is an entry of a *widget*; taking
    /// the region from the link one would mean that neither reached anything but a link, where
    /// `pdf_model` implements both for every annotation (ADR 0123). `over` is also the region
    /// §12.6.3's events already use, so this is one question asked once rather than two answers
    /// that could disagree.
    ///
    /// It is `annotation_at` for a second reason, which is a clause rather than a tidy-up: that
    /// function filters by `annotation::interacts`, and §12.5.3's `ReadOnly` says an annotation
    /// "should not respond to mouse clicks or change its appearance in response to mouse
    /// motions". Reading the region through it is what makes that sentence true here.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per pointer action, and each arm is a different clause: §12.6.3's four \
                  triggers, §12.5.1's activation, §12.5.5's appearance and the selection. \
                  Splitting it would separate the state they all read from the state they set"
    )]
    pub(super) fn pointer(
        &mut self,
        at: (f32, f32),
        action: PointerAction,
        events: &mut Vec<Event>,
    ) {
        // Whether this message is a move with the button down, read before this message changes
        // the button's state.
        let held = action == PointerAction::Moved && self.button_down;
        match action {
            PointerAction::Pressed => {
                self.button_down = true;
                self.pressed_in = self.in_front();
            }
            PointerAction::Released => self.button_down = false,
            PointerAction::Moved | PointerAction::Dragged => {}
        }
        // Whether the button went down in the file now in front, which a drag's selection is in.
        let pressed_here = self.pressed_in.is_some() && self.pressed_in == self.in_front();
        if action == PointerAction::Released {
            self.pressed_in = None;
        }
        let Some(id) = self.focused else { return };
        let viewport = self.viewport;
        // **Which page of Table 29's arrangement the pointer is over**, and where on it. Under
        // `SinglePage` that is always the page showing and every answer below is what it was;
        // under a column or a spread it is whichever page the point landed on, so that a link on
        // the page beside or below the current one is still a link.
        let point = self.focused().and_then(|open| self.user_space(open, at));
        let on_page = self.focused().and_then(|open| self.page_point(open, at));
        // **Where in the text this pointer message lands, decided against the display list the
        // person is looking at rather than against whatever survives this function.** §12.5.5's
        // appearance state is changed below, and changing it calls `Open::stale`, which throws
        // the interpretation away — so a press on text that happens to lie over an annotation
        // with a down appearance used to ask an interpretation that had just been dropped and
        // get no anchor at all, and the whole drag from it selected nothing. Found by
        // `viewer-core/tests/selection_census.rs` on its first run, on 44 corpus documents; ADR
        // 0424. Asked once here for both arms below, which is also what a drag over a widget
        // costs least; and for those two alone, since the answer is a pass over every glyph of the
        // page and nobody reads it of a move or a release (ADR 11266).
        let position = match action {
            PointerAction::Pressed | PointerAction::Dragged => {
                on_page.and_then(|(page, point)| self.focused()?.position_at(page, point))
            }
            PointerAction::Moved | PointerAction::Released => None,
        };
        let withheld = match action {
            PointerAction::Pressed => self.read_only_press(id, point),
            PointerAction::Moved | PointerAction::Dragged | PointerAction::Released => None,
        };
        let Some(open) = self.focused_mut() else {
            return;
        };
        // A press on a read-only annotation no fill follows is the restriction lifted, so the
        // reader's level for it is asked here rather than on an edit that never comes
        // (`doc/questions/A1376` option 2, ADR 4177). `ask` holds the whole click — nothing is
        // pressed, raised or followed until the answer — and `warn` says so before it goes ahead.
        // `on` never reaches this: the interaction gate already withholds the annotation.
        match withheld {
            Some((Standing::Ask(notes), annotation)) => {
                let operation = pdf_model::restriction::Operation::ChangeReadOnly;
                if let Some((page, at)) = point {
                    let held = crate::open::Held::Press {
                        annotation,
                        page,
                        at,
                    };
                    super::editing::ask(id, open, held, operation, notes, events);
                } else {
                    events.push(Event::Asking {
                        document: id,
                        operation,
                        notes,
                        number: crate::QuestionNumber::UNNUMBERED,
                    });
                }
                return;
            }
            Some((Standing::Warn(notes), _)) => events.push(Event::Warned {
                document: id,
                operation: pdf_model::restriction::Operation::ChangeReadOnly,
                notes,
            }),
            Some((Standing::Proceed | Standing::Refuse(_), _)) | None => {}
        }
        // What a *click* activates is the link one, and only that: §12.5.6.5's activation region
        // is a link's, and `open.pressed` below decides whether a release follows one.
        // A press and a release read it; a move does not.
        let under = match action {
            PointerAction::Pressed | PointerAction::Released => {
                point.and_then(|(page, (x, y))| interact::link_at(open, page, x, y))
            }
            PointerAction::Moved | PointerAction::Dragged => None,
        };
        // §12.6.3's events belong to *any* annotation, and so does §12.5.5's appearance (ADR
        // 0177). Asked once per pointer message, which is
        // what a `/Rect` test over a page's annotation array costs: the same shape
        // `Query::FieldAt` already pays at pointer speed.
        // **`point` is already in default user space**, which is what §12.5.2 states an
        // annotation's `/Rect` in, so it is handed straight to `annotation_at`. This arm used to
        // put it through `user_space_at` a *second* time — `Self::user_space` had already applied
        // it — so on every page whose crop box does not start at the origin, and on every page
        // §7.7.3.3 turns, §12.5.5's appearance, §12.6.3's four pointer triggers, the focus a press
        // gives a widget and §12.5.1's popup all hit-tested somewhere the pointer was not. No gate
        // clicks and `Query::LinkAt` next door was right, which is why it survived; trap 12a is
        // the shape of it and this is the third instance.
        let over = point.and_then(|(page, (x, y))| {
            let object = open.placed_page(page)?;
            pdf_model::view::annotation_at(&open.document, object, &open.view, x, y)
        });

        // **A move between a press and its release is a move with the button held**, whatever the
        // host called it: GTK's motion controller reports the pointer during a press as well as
        // between presses, so a `Moved` arrives right after every `Pressed`. §12.5.5 is stated
        // about the button, not about the message — "[t]he down appearance shall be used when the
        // mouse button is pressed or held down within the annotation's active area" — so while
        // the annotation the press went down on is still under the pointer, its down appearance
        // stays. ADR 1370.
        //
        // **And over anything else it shows nothing**, including after a press on no annotation
        // at all: the rollover "shall be used when the user moves the cursor into the
        // annotation's active area without pressing the mouse button", and the button is pressed.
        //
        // **A drag is the same move under another name**: winit reports the pointer with the
        // button down as `Dragged`, and the clause's "within the annotation's active area" holds
        // for it exactly as for a held `Moved`, so a drag off the pressed annotation ends its down
        // appearance and a drag onto another shows nothing of it.
        let wanted = match action {
            PointerAction::Moved if held => over
                .filter(|annotation| Some(*annotation) == open.pressed_on)
                .map(|annotation| (annotation, Pointer::Down)),
            PointerAction::Dragged => over
                .filter(|annotation| Some(*annotation) == open.pressed_on)
                .map(|annotation| (annotation, Pointer::Down)),
            PointerAction::Moved => over.map(|annotation| (annotation, Pointer::Over)),
            PointerAction::Pressed => over.map(|annotation| (annotation, Pointer::Down)),
            // Back to hovering: the button is up and the cursor is still where it was.
            PointerAction::Released => over.map(|annotation| (annotation, Pointer::Over)),
        };
        let wanted = wanted
            .filter(|(annotation, pointer)| interact::has_appearance(open, *annotation, *pointer));
        // The pointer on the page is what is looked at, whatever a list went to before.
        open.aim();
        if open.pointer != wanted {
            open.pointer = wanted;
            open.view.set_pointer(wanted);
            open.stale();
        }

        // A hybrid form's `mouseExit` and `mouseEnter` (XFA 3.3 page 391) are the pointer moving
        // out of a field's region and into one with a button up or down, so they follow `over` on
        // every message, before the `/X` and `/E` that §12.6.3's first constraint may hold back;
        // the exit comes first, as the cursor leaves one region before it reaches the next.
        if open.hovered != over {
            if let Some(left) = open.hovered.take() {
                form_pointer(open, left, FormPointer::Exit);
            }
            open.hovered = over;
            if let Some(entered) = over {
                form_pointer(open, entered, FormPointer::Enter);
            }
        }

        // Table 197's `/E` and `/X`, in the clause's own order: the cursor leaves one region
        // before it enters the next, and a document may act on both. §12.6.3's fourth constraint
        // needs nothing here because `over` is the topmost annotation rather than a set — "[i]n
        // the case of overlapping or nested annotations, entering a second annotation's active
        // area causes an X event to occur for the first annotation", and a cursor crossing into
        // an annotation nested inside the one it is in changes `over`, so both are raised.
        //
        // **The button decides whether an entry may happen at all.** §12.6.3 states four
        // constraints on the mouse events beside the table that defines them, and the first two
        // are about this pair: "[a]n E (enter) event may occur only when the mouse button is up"
        // and "[a]n X (exit) event may not occur without a preceding E event". A press puts the
        // button down and a drag keeps it there, so neither may enter — and the region the cursor
        // reached that way is therefore *not entered*, which is what keeps the second constraint
        // true when the cursor later leaves it. The entry is postponed rather than dropped: this
        // field stays empty until a message finds the button up over the same annotation, which
        // is the earliest moment the first constraint allows one.
        let button_down = matches!(action, PointerAction::Pressed | PointerAction::Dragged) || held;
        let mut raised: Vec<(ObjectId, Trigger)> = Vec::new();
        if open.inside != over {
            raised.extend(open.inside.map(|left| (left, Trigger::Exit)));
            if button_down {
                open.inside = None;
            } else {
                raised.extend(over.map(|entered| (entered, Trigger::Enter)));
                open.inside = over;
            }
        }

        match action {
            PointerAction::Moved => {}
            PointerAction::Pressed => {
                // A click on the page's own box is its value, this press and the release: one thing a
                // person did, and one step to undo (ADR 10319).
                open.turned_by_the_press = over
                    .filter(|widget| turns(&open.document, *widget))
                    .and_then(|widget| open.turned_just_now(widget));
                open.go_on_where_it_stands(open.turned_by_the_press);
                // Table 197's `/Bl` and `/Fo`, in the clause's own order, which is `/X` and
                // `/E`'s: one thing loses the focus before the next receives it.
                //
                // **How focus is acquired is not in the standard**, which says only what
                // happens when an annotation "receives the input focus" — so a press inside a
                // widget's active area giving it the focus is a choice, and it is the one every
                // pointing interface makes. Widgets only, because Table 197 says so of both
                // entries; a press on a link or a stamp therefore *blurs* whatever held it.
                //
                // **The press is where the old widget loses the focus, so its `/Bl` comes before
                // the new annotation's `/D`**, and the commit `raise` runs at a `/Bl` with it: a
                // `/D` that submits the form or reads the field just left reads its committed
                // value and the total the commit recalculated. `/Fo` follows `/D`, the press
                // being what gives the focus. Table 197 orders none of the three; this is a
                // choice (ADR 7936).
                let wants_focus = over.filter(|annotation| is_widget(&open.document, *annotation));
                let refocused = open.focus != wants_focus;
                if refocused {
                    raised.extend(open.focus.map(|left| (left, Trigger::Blur)));
                }
                // `/D`: "a mouse button is pressed inside the annotation's active area".
                raised.extend(over.map(|annotation| (annotation, Trigger::Down)));
                if refocused {
                    raised.extend(wants_focus.map(|got| (got, Trigger::Focus)));
                    open.focus = wants_focus;
                    open.aim();
                }
                if let Some((page, at)) = point {
                    interact::say_unreachable(open, page, at);
                }
                open.pressed = under;
                open.pressed_on = over;
                // A press starts an empty selection where it landed, so that the first drag
                // has an anchor. An empty selection highlights nothing and is not a selection
                // a person can see.
                open.selects_all_of = None;
                open.selection = position
                    .zip(on_page)
                    .map(|(position, (page, _))| Chosen::in_page(page, (position, position)));
                events.push(damage(viewport));
            }
            PointerAction::Dragged => {
                // A drag moves the selection's far end to wherever the pointer is, **on whatever
                // page of Table 29's arrangement that is**. It used to refuse to leave the page
                // the press landed on, because a range was into one page's readback and an offset
                // meant nothing anywhere else; both ends name their own page now, so a sweep down
                // a column selects the first page's tail, the pages between whole, and the last
                // page's head. §12.4.2 still gives no document-wide offset and this still does not
                // invent one — it carries the page beside the offset instead.
                //
                // A pointer over no page at all — the gap between two rows, the margin beside
                // them — leaves the selection where it was rather than dropping its far end
                // somewhere arbitrary, which is what `on_page` answering `None` already meant.
                //
                // **A drag still inside the annotation whose down appearance the press put up is
                // that press, not a selection.** The press anchored the selection in the readback
                // of the page as it was drawn *before* §12.5.5's down appearance replaced the
                // normal one, and the down appearance may carry text of its own — so an offset
                // taken now is into a different readback, and the two ends of the "selection"
                // would name characters of two different pages. GTK reports a drag at the press's
                // own point with every press, and that range was enough to turn a click on a push
                // button into a selection and withhold its `/A`. ADR 1370.
                //
                // A push button only: §12.7.5.2.2 makes it a control that "responds immediately to
                // user input", so a press on it is its activation, while a text field or an
                // annotation lying over the page's text is somewhere a person may start a
                // selection (ADR 0424).
                let pressing = open.pressed_on.is_some_and(|annotation| {
                    over == Some(annotation)
                        && open.pointer == Some((annotation, Pointer::Down))
                        && is_push_button(&open.document, annotation)
                });
                if !pressing
                    && pressed_here
                    && let (Some(chosen), Some(position), Some((page, _))) =
                        (open.selection, position, on_page)
                {
                    let dragged = Chosen {
                        from: chosen.from,
                        to: crate::open::Spot {
                            page,
                            offset: position,
                        },
                    };
                    // A drag within one character's half is no other selection, and a window drawn
                    // again for it would be the same picture (ADR 11266).
                    if dragged != chosen {
                        open.selection = Some(dragged);
                        events.push(damage(viewport));
                    }
                }
            }
            PointerAction::Released => {
                let turned = open.turned_by_the_press.take();
                open.go_on_where_it_stands(turned);
                let pressed = open.pressed.take();
                let pressed_on = open.pressed_on.take();
                // A press dragged off the annotation before release is a press the person
                // changed their mind about; see `PointerAction::Released`. And a press that
                // selected something was a drag rather than a click, so it does not follow the
                // link it happened to start on — which is what every viewer does and what a
                // person dragging across a paragraph of links expects.
                let selecting = open.selection.is_some_and(|chosen| !chosen.empty());
                let clicked = !selecting;
                // Table 197's `/U` — "an action that shall be performed when the mouse button is
                // released inside the annotation's active area" — for anything that is not the
                // link about to be activated. **The exclusion is the precedence rule, not a
                // shortcut**: the table says an annotation's `/A` "takes precedence over" its
                // `/AA /U`, `interact::activate` performs a link's `/A`, and
                // `action::for_annotation` would return the same list again — so routing a link
                // through both would perform its actions twice.
                //
                // **Raised before the link question is asked** (ADR 0191), and that is a clause
                // rather than a tidy-up: returning early whenever the release did not activate a
                // link would mean a click on a stamp, a widget or a markup annotation raised
                // nothing at all.
                //
                // **Table 197's sentence is not the whole condition**, and §12.6.3's third
                // constraint is the rest of it: "[a] U (up) event may not occur without preceding
                // E and D events". So a release inside an annotation's area raises `/U` only
                // where that same annotation has both — `inside` is the one an `/E` was raised
                // for and not withdrawn by an `/X`, and `pressed_on` is the one the `/D` went
                // down on. A press on the page that drags into an annotation and lets go there
                // has neither, and used to raise `/U` all the same.
                // A hybrid form's `mouseUp` is a release while the pointer is within the region
                // (XFA 3.3 page 392), wherever the press went down and whether or not the press
                // selected, so it is not `/U`'s, which §12.6.3 ties to a press within the same
                // annotation. It runs before the `/U` it may precede, as the release comes before
                // the click it completes (ADR 2627). It is raised at every level, since an event
                // may state a `submit` in a script's place (ADR 2767).
                if let Some(widget) = over {
                    form_pointer(open, widget, FormPointer::Up);
                }
                let entered = open.inside;
                if clicked
                    && let Some(annotation) = over
                        .filter(|over| Some(*over) != under)
                        .filter(|over| entered == Some(*over) && pressed_on == Some(*over))
                {
                    // A box whose value waits for the reader's answer, or was refused, is not
                    // turned, so what turning it does waits or is not done (ADR 10147).
                    if !waits_for_its_value(
                        open,
                        annotation,
                        crate::open::Rest::Release(point.map(|(_, at)| at)),
                    ) {
                        raised.push((annotation, Trigger::Up));
                    }
                }
                open.refused_turn = None;
                // §12.5.1's other half: "[w]hen the user activates the annotation by clicking it,
                // it exhibits its associated object, such as by opening a popup window displaying
                // a text note". A press and a release on one annotation, and the window §12.5.6.14
                // gives it opens — or closes, which the clause does not state and every reader of
                // a sticky note expects (`Open::toggle_popup`).
                let activated =
                    pressed_on.filter(|annotation| clicked && Some(*annotation) == over);
                let toggled =
                    activated.is_some_and(|annotation| exhibit(id, open, annotation, events));
                if toggled {
                    events.push(damage(viewport));
                }
                // §12.5.6.16's and §12.5.6.17's half of "exhibits its associated object": "by
                // playing a sound or a movie", whose file is handed over after `/U` is raised —
                // the order a link's activation below keeps (ADR 2382).
                let played = activated.and_then(|annotation| interact::exhibited(open, annotation));
                self.raise(
                    id,
                    raised,
                    point.map(|(_, at)| at),
                    Some(CommitKey::Click.into()),
                    events,
                );
                if let Some(outcome) = played {
                    self.apply(id, outcome, events);
                }
                if selecting || pressed.is_none() || pressed != under {
                    return;
                }
                let Some((page, (x, y))) = point else {
                    return;
                };
                let Some(open) = self.focused_mut() else {
                    return;
                };
                let outcome = interact::activate(open, page, x, y);
                self.apply(id, outcome, events);
                return;
            }
        }
        self.raise(
            id,
            raised,
            point.map(|(_, at)| at),
            Some(CommitKey::Click.into()),
            events,
        );
    }

    /// Performs §12.6.3's events the pointer just raised, in the order they were raised.
    ///
    /// `at` is where the pointer was, in the page's default user space, for the events a
    /// pointer raised — and `None` for the ones it did not, which are Table 198's page open and
    /// close and a focus change. Table 240 bit 5 is the one thing that reads it: "the
    /// coordinates of the mouse click that caused the submit-form action", and a submit button
    /// is a widget, so this is the path those coordinates arrive by.
    ///
    /// **Each event's scripts run here too** (ADR 1752): a pointer's and a focus's through
    /// `run_annotation_scripts`, under the runner the reader's `Scripts` level supplied, before the
    /// same chain's other actions — ADR 1602 keeps no order between the two. Table 197's `/PO`
    /// and `/PC` are not run here: their scripts are [`Self::page_events`]'s, page and
    /// annotations together, and the open sequence's at the first present (RFC 0008 section 6.5).
    /// `/PV` and `/PI` are, as the arrangement changes (ADR 2986).
    ///
    /// `blurred_by` is how a `/Bl` among `raised` came about, where the caller knows: a press,
    /// which a pointer makes outside the widget that held the focus, or a tab. A hybrid form's
    /// field reads it in its `exit` events as `$event.commitKey` (XFA 3.3 page 402; ADR 2726).
    pub(super) fn raise(
        &mut self,
        id: DocumentId,
        raised: Vec<(ObjectId, Trigger)>,
        at: Option<(f32, f32)>,
        blurred_by: Option<pdf_model::xfa::Exited>,
        events: &mut Vec<Event>,
    ) {
        // A hybrid form's `exit` and `enter` events name where the focus went and where it came
        // from (XFA 3.3 page 390), which are the other half of the same move.
        let left = raised
            .iter()
            .find(|(_, event)| *event == Trigger::Blur)
            .map(|(widget, _)| *widget);
        let reached = raised
            .iter()
            .find(|(_, event)| *event == Trigger::Focus)
            .map(|(widget, _)| *widget);
        self.raise_between(id, raised, at, ((left, reached), blurred_by), events);
    }

    /// [`Self::raise`] where the focus's move, from the first widget to the second, is told apart
    /// from the events: one of its two halves may be raised without the other.
    fn raise_between(
        &mut self,
        id: DocumentId,
        raised: Vec<(ObjectId, Trigger)>,
        at: Option<(f32, f32)>,
        (moved, blurred_by): (
            (Option<ObjectId>, Option<ObjectId>),
            Option<pdf_model::xfa::Exited>,
        ),
        events: &mut Vec<Event>,
    ) {
        let runner = !matches!(self.scripting, crate::Scripting::Off);
        for (annotation, event) in raised {
            let Some(open) = self.focused_mut() else {
                return;
            };
            // Table 197's `/Bl` is "when the annotation loses the input focus", and a value typed
            // into the widget's field is committed then, before the widget's own action — the
            // order Adobe's "Form event processing" gives, the commit's validate and calculate
            // ahead of the blur (ADR 1592).
            if event == Trigger::Blur
                && let Some((field, _)) =
                    pdf_model::view::field_of_widget(&open.document, annotation)
            {
                commit_typed(id, open, &field, events);
            }
            // A hybrid form's events are raised at every level: where no script runs, what of
            // them is not a script is still carried out (ADR 2767).
            if matches!(event, Trigger::Blur | Trigger::Focus) {
                form_focus(open, event, moved, blurred_by);
            }
            if event == Trigger::Down {
                form_pointer(open, annotation, FormPointer::Down);
            }
            if event == Trigger::Up {
                form_pointer(open, annotation, FormPointer::Click);
            }
            let scripted = match event {
                // `/PV` and `/PI` are raised where the arrangement gains or loses a page, which
                // is not where the current page turns, so their scripts run with them (ADR 2986);
                // before the open sequence has run, the sequence itself runs the presented
                // page's, and nothing is handed over here.
                Trigger::PageVisible | Trigger::PageInvisible if !open.view.scripts_opened() => {
                    runner
                }
                Trigger::Enter
                | Trigger::Exit
                | Trigger::Down
                | Trigger::Up
                | Trigger::Focus
                | Trigger::Blur
                | Trigger::PageVisible
                | Trigger::PageInvisible => {
                    let ran = open
                        .view
                        .run_annotation_scripts(&open.document, annotation, event);
                    // Interpreted again only where the scripts can have changed what the page
                    // draws: a `/E` that logs leaves the page as it was (ADR 1771).
                    if ran.changed {
                        open.stale();
                    }
                    ran.answered()
                }
                // `page_events` hands these two to the runner with the page's own, whenever
                // there is one, and the open sequence hands them over for the page an open shows.
                Trigger::PageOpen | Trigger::PageClose => runner,
            };
            let outcome = interact::trigger(open, annotation, event, at, scripted);
            self.apply(id, outcome, events);
        }
    }

    /// The reader's standing on a press that lands on a read-only annotation other than a widget,
    /// with the annotation; `None` for every other press.
    ///
    /// A widget is left out because a fill follows a press on one, and ADR 4007 asks the reader
    /// once, on the fill. Everything else a press reaches — a link, a markup annotation's window —
    /// has no edit after it to ask on (ADR 4177).
    fn read_only_press(
        &self,
        id: DocumentId,
        point: Option<(usize, (f32, f32))>,
    ) -> Option<(Standing, ObjectId)> {
        let (page, (x, y)) = point?;
        let open = self.focused()?;
        let object = open.placed_page(page)?;
        let annotation = pdf_model::view::annotation_at(&open.document, object, &open.view, x, y)?;
        if is_widget(&open.document, annotation) {
            return None;
        }
        let (_, standing) = self.read_only_standing(id, None, Some(annotation))?;
        Some((standing, annotation))
    }

    /// What a `yes` to [`Self::read_only_press`]'s question releases: the click it held, pressed
    /// and released on the same annotation at the same point (ADR 4177).
    ///
    /// Only on the document in front, which is the one the point was on: a person who turned to
    /// another document before answering has left the page the click was aimed at.
    pub(super) fn press_granted(
        &mut self,
        document: DocumentId,
        held: &crate::open::Held,
        events: &mut Vec<Event>,
    ) {
        let &crate::open::Held::Press {
            annotation,
            page,
            at,
        } = held
        else {
            return;
        };
        if self.focused != Some(document) {
            // Asked, answered `yes`, and released nothing: said, so the person is not left
            // waiting for a press that will not come (review 2470's V12, ADR 9199).
            events.push(Event::Reported {
                document,
                page: Some(page),
                notes: vec![
                    "the press the question was about was on a document no longer in front, so the \
                     yes released nothing; press the annotation again where it is shown"
                        .to_owned(),
                ],
            });
            return;
        }
        let viewport = self.viewport;
        let Some(open) = self.focused_mut() else {
            return;
        };
        if exhibit(document, open, annotation, events) {
            events.push(damage(viewport));
        }
        let played = interact::exhibited(open, annotation);
        self.raise(
            document,
            vec![(annotation, Trigger::Down), (annotation, Trigger::Up)],
            Some(at),
            Some(CommitKey::Click.into()),
            events,
        );
        if let Some(outcome) = played {
            self.apply(document, outcome, events);
        }
        let Some(open) = self.focused_mut() else {
            return;
        };
        let outcome = interact::activate(open, page, at.0, at.1);
        self.apply(document, outcome, events);
    }

    /// §12.3.3: activates an object a host is showing outside the page, or a widget it operates
    /// without a pointer.
    ///
    /// A widget a click would not reach — hidden, or its field read-only — is not reached here
    /// either, and that is said (ADR 10108).
    pub(super) fn activate(&mut self, object: ObjectId, events: &mut Vec<Event>) {
        let Some(id) = self.focused else { return };
        let Some(open) = self.focused_mut() else {
            return;
        };
        if is_widget(&open.document, object) {
            if self.out_of_reach(id, object, events) {
                return;
            }
            // A host that sends a box's value and its activation apart: the level asked about the
            // value holds for what turning the box does (ADR 10147).
            if let Some(open) = self.focused_mut()
                && waits_for_its_value(open, object, crate::open::Rest::Whole(None))
            {
                open.refused_turn = None;
                return;
            }
            self.operate(id, object, None, None, events);
            return;
        }
        let outcome = interact::activate_object(open, object);
        self.apply(id, outcome, events);
    }

    /// Whether a person may not operate `widget`, and says why where that is so: §12.5.3's flags, or
    /// Table 227's `ReadOnly` at a level that obeys it.
    pub(super) fn out_of_reach(
        &self,
        id: DocumentId,
        widget: ObjectId,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(open) = self.documents.get(&id) else {
            return true;
        };
        if pdf_model::view::annotation_interacts(&open.document, widget, &open.view) {
            return false;
        }
        let field = pdf_model::view::field_of_widget(&open.document, widget).map(|(name, _)| name);
        let read_only = field
            .as_ref()
            .is_some_and(|field| open.view.field_read_only(&open.document, field));
        let named = field.map_or_else(
            || format!("the widget {} {}", widget.number, widget.generation),
            |field| {
                let name = pdf_model::view::field_name(&open.document, &field.to_string());
                format!("the field {}", name.shown())
            },
        );
        let why = if read_only {
            "is read-only (Table 227), so its widget does not interact with the user"
        } else {
            "has a widget that is not shown here (§12.5.3), so nobody can operate it"
        };
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: vec![format!("{named} {why}")],
        });
        true
    }

    /// Presses and releases a widget that no pointer is on, `turned` being the value that pressing
    /// it gives its field, where it gives one, and `at` where a mouse turned a control placed over it.
    ///
    /// **A widget is pressed and released** because that is what activating one is: Table 197's
    /// `/D`, `/Fo` and `/U` are what a click on it raises, `/A` standing in for `/U` where it is
    /// stated, and a producer may put a control's work in any of them (ADR 10108). §12.6.3 lets no
    /// `/U` "occur without preceding E and D events", so `/E` comes first, and `/X` last, where the
    /// pointer has not entered the widget already.
    ///
    /// The widget left commits and blurs before anything else, the press's own order (ADR 7936), as
    /// an act of its own: with a pointer the press ends the typing and the release does the work,
    /// and an undo of the work leaves what was typed (ADR 10146). A value no widget takes activates
    /// nothing (ADR 10147).
    pub(super) fn operate(
        &mut self,
        id: DocumentId,
        widget: ObjectId,
        turned: Option<crate::open::Done>,
        at: Option<(f32, f32)>,
        events: &mut Vec<Event>,
    ) {
        let viewport = self.viewport;
        let by = Some(CommitKey::Click.into());
        let Some(open) = self.documents.get_mut(&id) else {
            return;
        };
        // A host may give a box its value and activate it behind that: one click still (ADR 10319).
        let turned_before = if turned.is_none() {
            open.turned_just_now(widget)
        } else {
            None
        };
        let had = open.focus.replace(widget);
        let left = had.filter(|left| *left != widget);
        let moved = (left, Some(widget));
        if let Some(left) = left {
            self.raise_between(id, vec![(left, Trigger::Blur)], None, (moved, by), events);
        }
        // What an action opened in this document's place has none of its widgets.
        let Some(open) = self.in_front_mut(id) else {
            return;
        };
        if left.is_some() {
            another_act(open);
        }
        open.go_on_where_it_stands(turned_before);
        let turns = turned.is_none_or(|done| commit(id, open, done, events));
        let entered = open.inside == Some(widget);
        let mut pressed = Vec::new();
        if turns {
            if !entered {
                form_pointer(open, widget, FormPointer::Enter);
                pressed.push((widget, Trigger::Enter));
            }
            pressed.push((widget, Trigger::Down));
        } else {
            events.push(Event::Reported {
                document: id,
                page: None,
                notes: vec![
                    "the button took no value, so what turning it does was not done".to_owned(),
                ],
            });
        }
        if had != Some(widget) {
            pressed.push((widget, Trigger::Focus));
        }
        self.raise_between(id, pressed, at, (moved, by), events);
        events.push(damage(viewport));
        if !turns {
            return;
        }
        let Some(open) = self.in_front_mut(id) else {
            return;
        };
        form_pointer(open, widget, FormPointer::Up);
        let mut released = vec![(widget, Trigger::Up)];
        if !entered {
            released.push((widget, Trigger::Exit));
        }
        self.raise_between(id, released, at, (moved, by), events);
        if !entered && let Some(open) = self.in_front_mut(id) {
            form_pointer(open, widget, FormPointer::Exit);
        }
    }

    /// The document `id` where it is the one in front, on which alone an event is raised.
    fn in_front_mut(&mut self, id: DocumentId) -> Option<&mut Open> {
        if self.focused == Some(id) {
            self.documents.get_mut(&id)
        } else {
            None
        }
    }

    /// What a `yes` releases of a button's turn: the value and what is left of the activation.
    ///
    /// Only on the document in front, as [`Self::press_granted`]'s click is, and whole or not at
    /// all: a box turned without its action is a state its form does not provide for.
    pub(super) fn turn_granted(
        &mut self,
        document: DocumentId,
        (done, widget, rest): (crate::open::Done, ObjectId, crate::open::Rest),
        events: &mut Vec<Event>,
    ) {
        if self.focused != Some(document) {
            events.push(Event::Reported {
                document,
                page: None,
                notes: vec![
                    "the button the question was about is in a document no longer in front, so the \
                     yes turned nothing; turn it again where it is shown"
                        .to_owned(),
                ],
            });
            return;
        }
        match rest {
            crate::open::Rest::Whole(at) => {
                self.operate(document, widget, Some(done), at, events);
            }
            crate::open::Rest::Release(at) => {
                let Some(open) = self.documents.get_mut(&document) else {
                    return;
                };
                if commit(document, open, done, events) {
                    self.raise(document, vec![(widget, Trigger::Up)], at, None, events);
                }
            }
        }
    }
}

/// Whether `widget` is one of §12.7.5.2's two buttons that keep a value, a check box or a radio button.
fn turns(document: &pdf_syntax::Document, widget: ObjectId) -> bool {
    button_flags(document, widget).is_some_and(|flags| flags & PUSH_BUTTON == 0)
}

/// Whether the button `widget` was clicked and not turned: its value waits for the reader's answer,
/// and `rest`, what is left of the click, then waits with it, or the reader's level refused it.
fn waits_for_its_value(open: &mut Open, widget: ObjectId, rest: crate::open::Rest) -> bool {
    use crate::open::{Done, Held};
    if !turns(&open.document, widget) {
        return false;
    }
    if let Some(refused) = &open.refused_turn
        && is_widget_of(&open.document, widget, refused)
    {
        return true;
    }
    let done = match &open.asking {
        Some(Held::Edit(done @ Done::SetField { field, .. }))
            if is_widget_of(&open.document, widget, field) =>
        {
            done.clone()
        }
        _ => return false,
    };
    open.asking = Some(Held::Turn { done, widget, rest });
    true
}

/// A hybrid form's `exit` events where the focus left `left`, and its `enter` events where it
/// reached `reached` (XFA 3.3 pages 390–391; ADR 2566): at the `/Bl` after the commit, so that an
/// `exit` script reads the person's entry, and at the `/Fo`, each before the widget's own
/// scripts; on a radio button's widget, those of the exclusion group's field its on value names
/// (ADR 2698). `blurred_by` is how the focus left, which the `exit` events read as
/// `$event.commitKey` (page 402; ADR 2726). A document with no XFA form runs nothing, and a view
/// state with no runner runs no script and carries out what of the events is not one (ADR 2767).
fn form_focus(
    open: &mut Open,
    event: Trigger,
    (left, reached): (Option<ObjectId>, Option<ObjectId>),
    blurred_by: Option<pdf_model::xfa::Exited>,
) {
    // The events address a field by its name as text, which a document with no form is not
    // made to write out on every focus change (ADR 4933).
    if (left.is_none() && reached.is_none()) || !open.view.holds_form(&open.document) {
        return;
    }
    // Each widget's field, with the on value that names an exclusion group's field (ADR 2698):
    // a lookup in the index kept beside the document, never a walk of every page's `/Annots` per
    // focus change (review 2496, B09; ADR 4458).
    let named = |widget: Option<ObjectId>| {
        let (name, widgets) = pdf_model::view::field_of_widget(&open.document, widget?)?;
        let on = pdf_model::form::button_on_value(&open.document, &widgets, widget?);
        Some((name.to_string(), on))
    };
    let (left, reached) = (named(left), named(reached));
    let (left_pair, reached_pair) = (borrowed(left.as_ref()), borrowed(reached.as_ref()));
    let changed = match (event, left_pair, reached_pair) {
        (Trigger::Blur, Some(left), reaching) => {
            open.view
                .activate_form_on_exit(&open.document, left, reaching, blurred_by)
        }
        (Trigger::Focus, leaving, Some(reached)) => {
            open.view
                .activate_form_on_enter(&open.document, reached, leaving)
        }
        _ => false,
    };
    if changed {
        open.stale();
    }
}

/// A field's name and its widget's on value, borrowed as the view state takes them.
fn borrowed(named: Option<&(String, Option<String>)>) -> Option<(&str, Option<&str>)> {
    named.map(|(name, on)| (name.as_str(), on.as_deref()))
}

/// Which of a hybrid form's pointer events a widget's field is given (XFA 3.3 pages 391–392).
#[derive(Clone, Copy)]
enum FormPointer {
    /// `mouseDown`, at Table 197's `/D`: page 392's press while the pointer is within the region
    /// is `/D`'s "pressed inside the annotation's active area".
    Down,
    /// `mouseUp`, at any release over the widget (page 392).
    Up,
    /// `click`, at Table 197's `/U` (ADR 2584): page 391 has a `click` fire when a mouse click
    /// occurs within the region, which is a press and a release both within it, and `/U` is
    /// raised only for a release within the annotation a press went down on (§12.6.3's third
    /// constraint).
    Click,
    /// `mouseEnter`, at the pointer moving over the widget, a button up or down (page 391).
    Enter,
    /// `mouseExit`, at the pointer moving off the widget, a button up or down (page 391).
    Exit,
}

/// A hybrid form's pointer events on the field whose widget is `widget`, each before the widget's
/// own scripts, as the focus events run (ADRs 2584, 2627); on a radio button's widget, the events
/// of the exclusion group's field its on value names (ADR 2698). A document with no XFA form and an
/// annotation that is no field's widget run nothing; a view state with no runner runs no script and
/// holds the `submit` an event states in a script's place (ADR 2767).
fn form_pointer(open: &mut Open, widget: ObjectId, event: FormPointer) {
    if !is_widget(&open.document, widget) || !open.view.holds_form(&open.document) {
        return;
    }
    let Some((field, widgets)) = pdf_model::view::field_of_widget(&open.document, widget) else {
        return;
    };
    // An XFA form's events take the field by its name as text, made for a document that states
    // one (ADR 4933).
    let field = field.to_string();
    // A radio button's widget names its exclusion group's field by its on value (ADR 2698).
    let on = pdf_model::form::button_on_value(&open.document, &widgets, widget);
    let button = on.as_deref();
    let document = &open.document;
    let changed = match event {
        FormPointer::Down => open
            .view
            .activate_form_on_mouse_down(document, &field, button),
        FormPointer::Up => open
            .view
            .activate_form_on_mouse_up(document, &field, button),
        FormPointer::Click => open.view.activate_form_on_click(document, &field, button),
        FormPointer::Enter => open
            .view
            .activate_form_on_mouse_enter(document, &field, button),
        FormPointer::Exit => open
            .view
            .activate_form_on_mouse_exit(document, &field, button),
    };
    if changed {
        open.stale();
    }
}

/// Table 229 bit 17, `Pushbutton`.
const PUSH_BUTTON: i64 = 1 << 16;

/// Whether an annotation is a push button: a widget whose field states Table 229 bit 17 with a
/// `/FT` of `Btn` (Table 226). ADR 1370.
fn is_push_button(document: &pdf_syntax::Document, annotation: ObjectId) -> bool {
    button_flags(document, annotation).is_some_and(|flags| flags & PUSH_BUTTON != 0)
}

/// Table 227's `/Ff` of the button field an annotation is a widget of, and `None` for a widget of
/// any other: both entries are inheritable through `/Parent` (Table 226).
fn button_flags(document: &pdf_syntax::Document, annotation: ObjectId) -> Option<i64> {
    /// How far up `/Parent` the inheritable entries are looked for, as `pdf_model::form` bounds it.
    const DEPTH: usize = 32;
    let mut field_type: Option<bool> = None;
    let mut flags: Option<i64> = None;
    let mut node = document.get(annotation);
    for _ in 0..DEPTH {
        let Some(dict) = node.as_dict() else {
            break;
        };
        if field_type.is_none() {
            field_type = document
                .get_key(dict, "FT")
                .as_name()
                .map(|name| name.as_bytes() == b"Btn");
        }
        if flags.is_none() {
            flags = document.integer_key(dict, "Ff");
        }
        if field_type.is_some() && flags.is_some() {
            break;
        }
        let parent = document.get_key(dict, "Parent");
        let Some(next) = parent.as_reference() else {
            break;
        };
        node = document.get(next);
    }
    // not a repair: a field that states no `/Ff` sets no flag, Table 226's own default.
    (field_type == Some(true)).then(|| flags.unwrap_or(0))
}

/// Whether an annotation is a widget, which is what §12.6.3's Table 197 makes `/Fo` and `/Bl`
/// about — both entries are
///
/// > (Optional; PDF 1.2; widget annotations only)
///
/// and nothing else in the table carries that restriction.
pub(super) fn is_widget(document: &pdf_syntax::Document, annotation: ObjectId) -> bool {
    let object = document.get(annotation);
    object.as_dict().is_some_and(|dict| {
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Widget")
    })
}

/// §12.5.1: what an annotation a person just clicked "exhibits", and whether the page changed.
///
/// > When the user activates the annotation by clicking it, it exhibits its associated object,
/// > such as by opening a popup window displaying a text note ("Figure 77 -Open annotation") or
/// > by playing a sound or a movie.
///
/// Two associated objects, and the clause's "such as" is why they are one function rather than
/// two conditions in the pointer arm. §12.5.6.14's window opens or closes (`Open::toggle_popup`,
/// ADR 0191). §12.5.6.15's *file* comes out: "\[a] file attachment annotation contains a
/// reference to a file, which typically shall be embedded in the PDF file", and the clause says
/// what activating one does — "activating the annotation extracts the embedded file and gives
/// the user an opportunity to view it or store it in the file system". The bytes cross as
/// [`Event::Extracted`] marked [`Extraction::Activated`]: the click is the extraction and the
/// opportunity, and storing is a second act — a person choosing the file's row, which the list
/// `Query::Attachments` answers holds for every file the page in view carries, and which comes
/// back as [`crate::Command::Extract`] (ADR 4032). One click on a link carrying a long `/AF`
/// therefore writes nothing.
///
/// **The file is reached here rather than from a document-wide list, and that is a
/// measurement**: a panel listing every page's attachments has to walk every page, which costs
/// 78 to 123 ms cold over three runs on ISO 32000-2's 1023 pages and 13 to 15 ms warm
/// (`pdf-model --example file_attachment_census`) — and every host asks [`Query::Attachments`]
/// when a document opens, which is exactly where `CLAUDE.md` forbids a full page-tree walk. A
/// click has already found its page. ADR 0295.
///
/// **A rich media annotation's assets come out the same way** (§13.7.2.3.2, ADR 2399): the owner's
/// A631 makes them files a person saves, so a click hands each over as an embedded file under the
/// reader's level for those, with any departure of its name said — except where the press plays
/// the annotation's `Sound` or `Video` configuration, which is §13.7.2.1's activation (ADR 3855).
fn exhibit(id: DocumentId, open: &mut Open, annotation: ObjectId, events: &mut Vec<Event>) -> bool {
    let toggled = open.toggle_popup(annotation);
    let assets = rich_media_assets(open, annotation);
    if !assets.departures.is_empty() {
        events.push(Event::Reported {
            document: id,
            page: None,
            notes: assets.departures,
        });
    }
    let mut files = attached_files(open, annotation);
    files.extend(assets.files);
    // Extracted and offered, never stored: the store is the person's next act (ADR 4032). One
    // click is one act, so its files share one budget however many the annotation names (ADR 9604).
    deliver(
        id,
        open,
        &files,
        &(Extraction::Activated, None),
        Some(annotation),
        events,
    );
    toggled
}

/// The rich media assets a click on `annotation` offers: none where a configuration the players
/// take is played by the press instead (ADR 3855), whose assets stay listed among the document's
/// attachments, to be saved from there.
fn rich_media_assets(
    open: &Open,
    annotation: ObjectId,
) -> pdf_model::attachment::rich_media::Assets {
    match open.document.get(annotation).as_dict() {
        Some(dict) if !interact::rich_media_plays(open, dict) => {
            pdf_model::attachment::rich_media::assets(&open.document, dict)
        }
        _ => pdf_model::attachment::rich_media::Assets::default(),
    }
}

/// Every file a click on `annotation` hands over, in the order [`exhibit`] hands them.
pub(super) fn carried_files(
    open: &Open,
    annotation: ObjectId,
) -> Vec<pdf_model::attachment::Attachment> {
    let mut files = attached_files(open, annotation);
    files.extend(rich_media_assets(open, annotation).files);
    files
}

/// The files the annotation under the click carries: §12.5.6.15's, and §14.13.9's.
///
/// Empty for nearly every click, and the question is asked of one annotation the pointer already
/// found, so it costs two dictionary lookups rather than a walk.
///
/// **§12.5.6.15's `/FS` first**, because its clause is the one that states the extraction outright
/// — "activating the annotation extracts the embedded file and gives the user an opportunity to
/// view it or store it in the file system" — and it belongs to that subtype alone.
///
/// **Then §14.13.9's `/AF`, for every subtype**, which is that clause read through the one above
/// it: "\[t]o associate files with annotations, the annotation dictionary shall contain an AF entry
/// which represents the associated files for that annotation", and §12.5.1 says what activating an
/// annotation does with what belongs to it — "it exhibits its associated object, such as by
/// opening a popup window displaying a text note … or by playing a sound or a movie". The *such
/// as* is examples rather than a closed list, and an associated file is an associated object in
/// the plainest sense the standard has.
///
/// This is the entry's caller (ADR 1065). Without one it is in the shape of a reading that
/// exists, a row that calls it implemented, and a payload no host can extract.
///
/// One payload named both ways is one file, deduplicated by the stream's identity exactly as
/// `attachment::attachments` does it — a producer that writes a `/FS` and repeats it in `/AF` has
/// attached one file.
pub(super) fn attached_files(
    open: &Open,
    annotation: ObjectId,
) -> Vec<pdf_model::attachment::Attachment> {
    if open.view.is_removed(annotation) {
        return Vec::new();
    }
    let object = open.document.get(annotation);
    let Some(dict) = object.as_dict() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if open
        .document
        .get_key(dict, "Subtype")
        .as_name()
        .map(pdf_syntax::Name::as_bytes)
        == Some(b"FileAttachment")
        && let Some(file) = pdf_model::attachment::of_annotation(&open.document, dict)
    {
        out.push(file);
    }
    for file in pdf_model::attachment::associated(&open.document, dict) {
        if out
            .iter()
            .any(|seen| Arc::ptr_eq(&seen.stream, &file.stream))
        {
            continue;
        }
        out.push(file);
    }
    out
}
