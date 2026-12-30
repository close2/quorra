//! What is drawn over the page: geometry the core answered with, in this host's own colours.
//!
//! `doc/ui-boundary.md`'s rule that interactive chrome crosses as *geometry* is what this module
//! is: every shape here arrives from a query in the window's own device pixels, and the only
//! decisions taken are which colour it is drawn in and what order the lists go in. A native host
//! would ask its platform for the colours and draw the same shapes; this one has nobody to ask
//! and says so at each constant.

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command as DrawCommand, FillRule, Paint, Path, PathCommand, Point, Size,
    Transform,
};
use viewer_core::{Answer, Query};

use viewer_ui::chrome::moved_down;

use crate::app::App;
use crate::tools::Strip;
use crate::trace::Topic;

/// The colour §12.5.1's focus ring is drawn in.
///
/// A choice, and the only one available: the clause says nothing about showing a focus and this
/// host has no theme to ask. A native host uses its platform's ring and never sees this constant.
const FOCUS_RING: Color = Color {
    r: 0.10,
    g: 0.42,
    b: 0.85,
    a: 1.0,
};

/// How wide that ring is, in device pixels.
const FOCUS_RING_WIDTH: f32 = 2.0;

/// The colour the caret is drawn in.
///
/// A choice, and for the same reason the focus ring's is: no clause states a text cursor at all.
/// Black rather than the ring's blue, because a caret stands *in* the text and a person reads it
/// as part of the line — and this host has no theme to ask for the platform's insertion-point
/// colour, which a native one would use instead.
const CARET: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

/// How wide the caret is, in device pixels.
const CARET_WIDTH: f32 = 2.0;

/// The colour a selection is washed in.
///
/// A choice this host has to make and a native one does not: GTK draws the theme's foreground and
/// Qt draws `QPalette::Highlight`, and there is no platform here to ask.
const SELECTION: Color = Color {
    r: 140.0 / 255.0,
    g: 180.0 / 255.0,
    b: 1.0,
    a: 1.0,
};

/// The colour ISO 32000-2 §12.9's traced path is drawn in.
///
/// A choice, and the only one available: the clause states the arithmetic over a path and not one
/// word about what a person sees while they trace it. Red, because every other overlay this host
/// draws is blue, yellow or green and a measurement is the one shape the *person* is making.
const MEASURED: Color = Color {
    r: 0.85,
    g: 0.12,
    b: 0.12,
    a: 1.0,
};

/// How wide the traced path is, in device pixels.
const MEASURED_WIDTH: f32 = 1.5;

/// How large a mark one traced point gets, in device pixels.
///
/// Small enough not to cover the thing being measured, large enough to find on a dense page —
/// the same choice the two native hosts make.
const MEASURED_POINT: f32 = 2.5;

/// The colour ISO 32000-2 Annex O's `highlight` rectangle is washed in.
///
/// Table Annex O.4 says "\[t]he nature of the highlighting is implementation-dependent" outright,
/// so this is the one overlay whose colour the standard *hands* to a processor rather than leaving
/// unsaid. A third hue for the same reason the find bar's is a second one: "the rectangle the URI
/// asked for", "where else the word is" and "what you have selected" are three different
/// statements, and a person should not have to work out which wash is which. Green, because the
/// other two are blue and yellow.
const ANNEX_O_HIGHLIGHT: Color = Color {
    r: 0.60,
    g: 1.0,
    b: 0.62,
    a: 1.0,
};

impl App {
    /// Draws the outstanding request onto the surface and presents it.
    ///
    /// Returns what to tell the core, or `None` where there is nothing to tell it: a redraw the
    /// swapchain gave back never reached a screen, and saying it did would leave the window
    /// showing the last page until something else happened to change.
    ///
    /// **That last sentence is the whole reason this returns an outcome rather than a `bool`.**
    /// A draw that *fails* used to print a line to stdout and answer `Presented`, so the core
    /// recorded the page as shown, never asked again, and the window kept the previous page under
    /// a title bar naming the new one. A person looking at the window saw a page that would not
    /// change and no reason why. Trap 5, on a path a person reaches with an arrow key.
    /// The selection's shapes, in the window's own pixels, or `None` when nothing is selected.
    ///
    /// Interactive chrome crosses as geometry, not pixels: the core hands over the shapes and this
    /// host draws them in its own colour. A native one would use macOS's selection colour, KDE's
    /// accent or the Windows highlight brush; this one has no theme to ask, so it picks a blue and
    /// says so.
    pub(crate) fn selection_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let mut quads = match self.viewer.query(Query::Selection) {
            Answer::Selected(selection) => selection.quads,
            _ => Vec::new(),
        };
        // The quads are device pixels of the *page's* viewport, which begins where the panel
        // ends. One addition here rather than a second coordinate space in the core.
        for quad in &mut quads {
            crate::app::place_in_the_window(quad, edge);
        }
        // The number every part of `doc/todo/13` turned on: the frame the compositor refused was 63
        // quads, and a present cost 1.9 ms a quad before it. Kept in the tree so that a selection's
        // cost stays visible rather than being rediscovered. On stdout with every other trace line,
        // because PowerShell wraps each stderr line in six of its own (ADR 0227).
        self.trace.say(
            Topic::Selection,
            format_args!("SELECTION quads {}", quads.len()),
        );
        highlight_list(&quads, SELECTION, width, height)
    }

    /// ISO 32000-2 Annex O's `highlight`: the rectangle the URI's fragment asked to be shown.
    ///
    /// Table Annex O.4: "Open the document with the specified rectangle highlighted." The core
    /// answers with the shapes on the page being shown, in this window's own device pixels, and
    /// the annex leaves what they look like to a processor — so this host washes them in a colour
    /// of its own, exactly as it does a selection and a search's matches. Under everything else
    /// for the same reason the matches are: it belongs to the page rather than to what a person is
    /// doing now.
    ///
    /// `None` for every document opened without a fragment naming one, which is nearly all of
    /// them, and for a page other than the one the rectangle was measured on.
    pub(crate) fn annex_o_highlight_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let Answer::Highlighted(mut quads) = self.viewer.query(Query::Highlight) else {
            return None;
        };
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same one
        // addition `selection_list` and `matches_list` make.
        for quad in &mut quads {
            crate::app::place_in_the_window(quad, edge);
        }
        highlight_list(&quads, ANNEX_O_HIGHLIGHT, width, height)
    }

    /// §12.5.6.14's popup windows, over the page and under the sidebar.
    ///
    /// The core says which windows are open, where they are and what they say; this host decides
    /// what a window looks like, because the clause describes none of that — see
    /// `chrome::popup_windows`. Over the page and *under* the panel, which is the order the
    /// overlays already state: a window belongs to the document and the sidebar belongs to the
    /// program.
    pub(crate) fn popup_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let Answer::Popups(mut windows) = self.viewer.query(Query::Popups) else {
            return None;
        };
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same
        // one addition `selection_list` makes, and for the same reason.
        for window in &mut windows {
            crate::app::place_in_the_window(&mut window.quad, edge);
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        viewer_ui::chrome::popup_windows(chrome, &windows, width, height, scale)
    }

    /// §12.7.5.4's options, listed under the choice field somebody pressed.
    ///
    /// The whole layout is [`App::choices`], because the press that picks a row uses the same one:
    /// two derivations of one list is how a control comes to show one option and act on another.
    /// Nothing is drawn while no list is open, which is every frame until somebody presses a
    /// choice field.
    pub(crate) fn choices_list(&self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let chrome = self.chrome.as_ref()?;
        let (list, _) = self.choices()?;
        Some(list.draw(chrome, width, height))
    }

    /// §12.5.1's focus ring: a stroked box round whatever the tab key last landed on.
    ///
    /// The clause lets a processor walk the annotations with the tab key and says nothing about
    /// showing which one a person is on — so the ring is entirely this host's, in this host's own
    /// colour, and a native one would use its platform's focus ring instead. What it is *not* is
    /// this host's arithmetic: `Query::Focus` answers with the quadrilateral in the viewport's
    /// own pixels, for the same reason `Query::Selection` does.
    pub(crate) fn focus_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        // A note's window that has the keyboard is ringed in place of §12.5.1's focus: it is where
        // the next key goes (ADR 1726).
        let typed_note = self
            .typing
            .and_then(crate::typing::Typing::note)
            .and_then(|note| match self.viewer.query(Query::Popups) {
                Answer::Popups(windows) => windows
                    .into_iter()
                    .find(|window| window.note == Some(note))
                    .map(|window| window.quad),
                _ => None,
            });
        let quad = if let Some(quad) = typed_note {
            quad
        } else {
            let Answer::Focus { quad, .. } = self.viewer.query(Query::Focus) else {
                return None;
            };
            quad
        };
        let mut quad = quad;
        crate::app::place_in_the_window(&mut quad, edge);
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let mut list = pdf_render::DisplayList::new(Size::new(width as f32, height as f32));
        let mut path = Path::new();
        for (index, corner) in quad.as_chunks::<2>().0.iter().enumerate() {
            let point = Point::new(corner[0], corner[1]);
            path.push(if index == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        path.push(PathCommand::Close);
        list.push(DrawCommand::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: pdf_render::Stroke {
                width: FOCUS_RING_WIDTH,
                ..pdf_render::Stroke::default()
            },
            paint: Paint::Solid(FOCUS_RING),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        Some(list)
    }

    /// The annotation `e`'s mode holds: its outline in the focus ring's colour, and a filled
    /// square at each corner where a drag resizes it, of side twice
    /// `viewer_host::annotating::GRIP`. Where it is, or where the drag in progress would put it,
    /// as `viewer_host::Annotating::outline` answers; nothing while nothing is held.
    pub(crate) fn held_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        // The number held would be looked up in the document that was left.
        if self.waits_for_its_document() {
            return None;
        }
        let mut quad = self.arranging.outline(&self.viewer)?;
        crate::app::place_in_the_window(&mut quad, edge);
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let mut list = pdf_render::DisplayList::new(Size::new(width as f32, height as f32));
        let corners = quad.as_chunks::<2>().0;
        let closed = |points: &[[f32; 2]]| {
            let mut path = Path::new();
            for (index, corner) in points.iter().enumerate() {
                let point = Point::new(corner[0], corner[1]);
                path.push(if index == 0 {
                    PathCommand::MoveTo(point)
                } else {
                    PathCommand::LineTo(point)
                });
            }
            path.push(PathCommand::Close);
            Arc::new(path)
        };
        list.push(DrawCommand::Stroke {
            path: closed(corners),
            transform: Transform::IDENTITY,
            stroke: pdf_render::Stroke {
                width: 1.0,
                ..pdf_render::Stroke::default()
            },
            paint: Paint::Solid(FOCUS_RING),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let half = viewer_host::annotating::GRIP;
        for [x, y] in corners {
            let square = [
                [x - half, y - half],
                [x + half, y - half],
                [x + half, y + half],
                [x - half, y + half],
            ];
            list.push(DrawCommand::Fill {
                path: closed(&square),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(FOCUS_RING),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        Some(list)
    }

    /// What is selected *inside* a field's value, in the window's own pixels.
    ///
    /// The same blue `Query::Selection`'s shapes are drawn in, deliberately: a person sweeping
    /// text on the page and a person sweeping text in a field are doing one thing, and two colours
    /// would say they were doing two. Where the shapes come from is the core — `Query::FieldSelection`
    /// answers one quadrilateral per line, because §12.7.5.3's Multiline flag lets the layout break
    /// a value where this host cannot see (ADR 0225).
    ///
    /// `None` while nothing is selected, which is a caret's ordinary state: the two offsets are
    /// equal and the core answers with no shapes at all.
    pub(crate) fn field_selection_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let typing = self.typing?;
        let (from, to) = typing.range();
        if from == to {
            return None;
        }
        let Answer::FieldSelection(mut quads) = self.viewer.query(Query::FieldSelection {
            at: self.typing_at(typing)?,
            from,
            to,
        }) else {
            return None;
        };
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same one
        // addition `selection_list`, `focus_list` and `caret_list` make.
        for quad in &mut quads {
            crate::app::place_in_the_window(quad, edge);
        }
        highlight_list(&quads, SELECTION, width, height)
    }

    /// The caret: a line where the next character will be drawn, while a field has the keyboard.
    ///
    /// **The standard states no caret**, and §12.5.6.11's caret *annotation* is a different thing
    /// entirely — so its width, its colour and whether it blinks are this host's, exactly as
    /// §12.5.1's focus ring is. This one is a steady line two pixels wide: a blink needs a clock,
    /// and `viewer-core` has none by rule 3, so a host that wanted one would drive it from its own
    /// timer. What is *not* this host's is where it goes — `Query::Caret` answers that from
    /// §12.7.4.3's own layout, because a host laying the value out again to find the place would
    /// be a second opinion about the field's font, its auto-sizing and its wrapping. ADR 0211.
    ///
    /// `in_a_window` asks for a note's caret, which is drawn over the popup windows rather than
    /// under them with the page's: the window it stands in is one of them (ADR 1739).
    pub(crate) fn caret_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
        in_a_window: bool,
    ) -> Option<pdf_render::DisplayList> {
        let typing = self
            .typing
            .filter(|typing| typing.note().is_some() == in_a_window)?;
        // A note's caret is in its window, which this host lays out, so the place is the window's
        // own layout's (ADR 1739), a rich window's glyphs included (ADR 1770); `Query::Caret`
        // answers for what is on the page under it.
        let (from, to) = if let Some(note) = typing.note() {
            let chrome = self.chrome.as_ref()?;
            let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
            let Answer::Popups(windows) = self.viewer.query(Query::Popups) else {
                return None;
            };
            let window = windows.iter().find(|window| window.note == Some(note))?;
            viewer_ui::chrome::popup_caret(chrome, window, typing.caret, scale)?
        } else {
            let Answer::Caret { from, to } = self.viewer.query(Query::Caret {
                at: self.typing_at(typing)?,
                offset: typing.caret,
            }) else {
                return None;
            };
            (from, to)
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let mut list = pdf_render::DisplayList::new(Size::new(width as f32, height as f32));
        let mut path = Path::new();
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same
        // one addition `selection_list` and `focus_list` make.
        path.push(PathCommand::MoveTo(Point::new(
            from.0 + edge.0,
            from.1 + edge.1,
        )));
        path.push(PathCommand::LineTo(Point::new(
            to.0 + edge.0,
            to.1 + edge.1,
        )));
        list.push(DrawCommand::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: pdf_render::Stroke {
                width: CARET_WIDTH,
                ..pdf_render::Stroke::default()
            },
            paint: Paint::Solid(CARET),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        Some(list)
    }
}

/// Lays a list of shapes over the page, washed in one colour.
///
/// Three overlays are the same drawing — what is selected, where else the find bar's string is,
/// and Annex O's highlighted rectangle — and they differ only in the colour, which is why that is
/// the argument and why there is one of these rather than three.
///
/// The quadrilaterals arrive from `viewer-core` in device pixels of this window, so nothing here
/// composes a transform: that is the whole point of chrome crossing as geometry rather than as
/// pixels. **Washed rather than painted**: the colour is laid at [`WASH`] of its opacity, so the
/// glyphs under it stay readable. A blend mode cannot do that here, because every overlay is drawn
/// into a layer of its own over a transparent backdrop and only then composited over the page — a
/// `Multiply` against nothing is the colour itself, and the selection, the find bar's matches and
/// Annex O's rectangle all covered their words opaquely in both of this window's lanes until it was
/// driven under `Xvfb` (ADR 1453). A native host asks its platform for the colour; this one has
/// nobody to ask, and a hard-coded blue that says so is better than one that pretends.
///
/// **One fill, one subpath per quad**, and the count matters rather than the shape: a compositor
/// gives every non-`Over` blend its own layer and prices its internal textures before allocating
/// them, so a fill per quad made a selection cost `(quads + 1) × 2 × width × height × 4` bytes of
/// frame budget — 6.4 MB a quad at 800 × 1000, spending a 256 MiB budget at 63 quads, which is one
/// short paragraph. Under one layer the cost stops depending on what is selected at all. The
/// per-quad blend it replaces was preserving something nobody wants: `Query::Selection` answers
/// one quad per *run*, runs tile rather than overlap, and the two overlapping pairs out of 171
/// measured on three lines of `tracemonkey.pdf` overlap by 0.28 and 0.17 of a device pixel. Under
/// the non-zero rule one path is one shape, so those slivers stop darkening twice as well.
pub(crate) fn highlight_list(
    quads: &[[f32; 8]],
    colour: Color,
    width: u32,
    height: u32,
) -> Option<pdf_render::DisplayList> {
    if quads.is_empty() {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "window dimensions are far below f32's exact integer range"
    )]
    let mut list = pdf_render::DisplayList::new(Size::new(width as f32, height as f32));
    let mut path = Path::new();
    for quad in quads {
        for (index, corner) in quad.as_chunks::<2>().0.iter().enumerate() {
            let point = Point::new(corner[0], corner[1]);
            path.push(if index == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        path.push(PathCommand::Close);
    }
    list.push(DrawCommand::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color {
            a: colour.a * WASH,
            ..colour
        }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    Some(list)
}

/// How much of a wash's colour covers the page under it.
///
/// A choice: the standard draws no selection. Under half, so that black text under the palest of
/// the three colours stays darker than the wash beside it, and enough that the wash is still
/// legible against a white page.
const WASH: f32 = 0.45;

impl App {
    /// §12.9's traced path — the rubber band a person draws while measuring.
    ///
    /// **Chrome and not a message.** The clause states no state for a viewer to be in, so the
    /// points are this host's (`viewer_host::Measuring`) and what they look like is this host's
    /// too; `viewer_core::Query::Measure` answers what they *mean* and never sees a pixel of it.
    /// Over the page and under the sidebar, where a selection is drawn (ADR 1264).
    ///
    /// The points are in device pixels of the *page's* viewport, which begins where the panel
    /// ends — the same one addition [`App::selection_list`] makes.
    pub(crate) fn measuring_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let points = self.measuring.points();
        if points.is_empty() {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let mut list = pdf_render::DisplayList::new(Size::new(width as f32, height as f32));
        if points.len() > 1 {
            let mut path = Path::new();
            for (index, point) in points.iter().enumerate() {
                let at = Point::new(point[0] + edge.0, point[1] + edge.1);
                path.push(if index == 0 {
                    PathCommand::MoveTo(at)
                } else {
                    PathCommand::LineTo(at)
                });
            }
            list.push(DrawCommand::Stroke {
                path: Arc::new(path),
                transform: Transform::IDENTITY,
                stroke: pdf_render::Stroke {
                    width: MEASURED_WIDTH,
                    ..pdf_render::Stroke::default()
                },
                paint: Paint::Solid(MEASURED),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        // Each press, marked: the path between two points is a straight line, so a third point
        // put down on top of a second would otherwise show nothing at all.
        let mut marks = Path::new();
        for point in points {
            let (x, y) = (point[0] + edge.0, point[1] + edge.1);
            marks.push(PathCommand::MoveTo(Point::new(x - MEASURED_POINT, y)));
            marks.push(PathCommand::LineTo(Point::new(x, y - MEASURED_POINT)));
            marks.push(PathCommand::LineTo(Point::new(x + MEASURED_POINT, y)));
            marks.push(PathCommand::LineTo(Point::new(x, y + MEASURED_POINT)));
            marks.push(PathCommand::Close);
        }
        list.push(DrawCommand::Fill {
            path: Arc::new(marks),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(MEASURED),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        Some(list)
    }

    /// The strip of open documents, where this window has more than one.
    ///
    /// Across the whole width including the sidebar's, where the find bar is: a tab names a
    /// *document* rather than anything about the page area. Nothing at all for one document, so a
    /// window that opened one file is the window it was (ADR 1264). Nothing under Table 29's
    /// `FullScreen` either — [`App::strip_shown`].
    pub(crate) fn documents_list(&self, width: u32) -> Option<pdf_render::DisplayList> {
        if !self.strip_shown() {
            return None;
        }
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let strip = self.strip.draw(chrome, width, scale)?;
        Some(moved_down(strip, self.tools_height()))
    }
}

/// The chrome drawn over a page, as display lists in the window's own pixels.
///
/// Gathered once per frame and handed to the presenter beside the page, which is why they are
/// display lists and not backend calls: they draw through the same translation as the page
/// itself, and that is what a `--cpu` run and a page the graphics device refuses both need.
///
/// Held in one value so that the borrowed lists [`Self::lists`] hands the presenter outlive the
/// call: each of these is built for this frame and dropped after it.
#[derive(Default)]
pub(crate) struct Overlays {
    /// Annex O's highlighted rectangle, under everything: it says how the document was opened.
    annex_o_highlight: Option<pdf_render::DisplayList>,
    /// Every occurrence of the find bar's string on this page, under the selection.
    matches: Option<pdf_render::DisplayList>,
    /// What is selected on the page, which belongs to the page and so is under everything else.
    selection: Option<pdf_render::DisplayList>,
    /// Table 306's posters over their movie annotations, on either kind of window (ADR 3609).
    posters: Option<pdf_render::DisplayList>,
    /// A clip's picture over its screen annotation, on a window the processor draws (ADR 3545).
    picture: Option<pdf_render::DisplayList>,
    /// The controller bar over the clip's rectangle, on either kind of window (ADR 3595).
    controller: Option<pdf_render::DisplayList>,
    /// What is selected inside a form field (ADR 0225).
    field_selection: Option<pdf_render::DisplayList>,
    /// §12.5.1's focus ring, round whatever the tab key last landed on.
    focus: Option<pdf_render::DisplayList>,
    /// The annotation `e`'s mode holds, with a handle at each corner (ADR 8389).
    held: Option<pdf_render::DisplayList>,
    /// §12.7.4.3's caret, where the next character goes (ADR 0211).
    caret: Option<pdf_render::DisplayList>,
    /// §12.9's traced path, over the page: it is the shape a *person* is drawing, and everything
    /// under it is the document's.
    measuring: Option<pdf_render::DisplayList>,
    /// §12.5.6.14's popup windows, which belong to the document and so are under the sidebar.
    popups: Option<pdf_render::DisplayList>,
    /// A note's caret, in its window and so over the windows (ADR 1739).
    note_caret: Option<pdf_render::DisplayList>,
    /// §12.7.5.4's options, where a choice field has been pressed. **Over the popups**: it is a
    /// control this host is showing rather than something the document states, and a control a
    /// person has just opened is the thing they are looking at.
    choices: Option<pdf_render::DisplayList>,
    /// The sidebar, where it is shown.
    panel: Option<pdf_render::DisplayList>,
    /// The line above the page and the list behind it (ADR 11213).
    line: Option<pdf_render::DisplayList>,
    /// The find bar, over the sidebar and under the modal card.
    find: Option<pdf_render::DisplayList>,
    /// The strip of open documents, beside the find bar and for its reason: both are bands of
    /// this host's own chrome about the *document* rather than about the page area.
    documents: Option<pdf_render::DisplayList>,
    /// The bar of the task, over the page's top (ADR 11296).
    bar: Option<pdf_render::DisplayList>,
    /// The row of tools, above everything that is not a card (ADR 11297).
    tools: Option<pdf_render::DisplayList>,
    /// The words about the button the pointer rests on, over the page.
    tip: Option<pdf_render::DisplayList>,
    /// `/NOTICE`, where it is shown. A modal card, so the sidebar is behind it.
    about: Option<pdf_render::DisplayList>,
    /// `CLAUDE.md`'s four levels, over the notices card and under the two below it: it is the
    /// reader's own policy rather than anything about the document, and what is under it is still
    /// the document.
    menu: Option<pdf_render::DisplayList>,
    /// *Find a Command…*, over the menu, which it closes (ADR 11166).
    commands: Option<pdf_render::DisplayList>,
    /// The menu of a right click (ADR 11212).
    context_menu: Option<pdf_render::DisplayList>,
    /// ISO 19005's conversion being chosen, beside the menu and for its reason: a card of the
    /// reader's own choices, over a document that is still the document (ADR 1966).
    archive: Option<pdf_render::DisplayList>,
    /// The ticks of a clean copy or a file's earlier states, for the same reason.
    list: Option<pdf_render::DisplayList>,
    /// The print panel, beside the archive card and for its reason (ADR 8998).
    print: Option<pdf_render::DisplayList>,
    /// `CLAUDE.md`'s question, over the menu: the core is holding an operation until it is
    /// answered, and a person who opened the menu while one stood would be answering nothing.
    question: Option<pdf_render::DisplayList>,
    /// §7.6.4.1's prompt. **Last but one, so it is on top of everything including the notices
    /// card**: the document behind it is not open, so nothing drawn over it could be about this
    /// document.
    password: Option<pdf_render::DisplayList>,
    /// Why there is no document at all, where there is none. **Last**, for the prompt's reason
    /// carried one step further: a window saying it could not open the file has nothing behind the
    /// sentence that could be about the file.
    refusal: Option<pdf_render::DisplayList>,
}

impl Overlays {
    /// Builds every one of them for this frame.
    pub(crate) fn of(app: &App, edge: (f32, f32), width: u32, height: u32) -> Self {
        Self {
            annex_o_highlight: app.annex_o_highlight_list(edge, width, height),
            matches: app.matches_list(edge, width, height),
            selection: app.selection_list(edge, width, height),
            posters: app.poster_list(width, height),
            picture: app.picture_list(width, height),
            controller: app.controller_list(width, height),
            field_selection: app.field_selection_list(edge, width, height),
            focus: app.focus_list(edge, width, height),
            held: app.held_list(edge, width, height),
            caret: app.caret_list(edge, width, height, false),
            measuring: app.measuring_list(edge, width, height),
            popups: app.popup_list(edge, width, height),
            note_caret: app.caret_list(edge, width, height, true),
            choices: app.choices_list(width, height),
            panel: app.panel_list(),
            line: app.line_list(width, height),
            find: app.find_list(width),
            documents: app.documents_list(width),
            bar: app.tools_list(Strip::Bar, width, height),
            tools: app.tools_list(Strip::Row, width, height),
            tip: app.tip_list(width, height),
            about: app.about_list(width, height),
            menu: app.menu_list(width, height),
            commands: app.commands_list(width, height),
            context_menu: app.context_menu_list(width, height),
            archive: app.archive_list(width, height),
            list: app.list_card_list(width, height),
            print: app.print_list(width, height),
            question: app.question_list(width, height),
            password: app.password_list(width, height),
            refusal: app.refusal_list(width, height),
        }
    }

    /// The ones there are, in the order they are drawn: selection first (it belongs to the page),
    /// then the sidebar, then the modal card on top — the order the Vello host drew them in.
    pub(crate) fn lists(&self) -> Vec<&pdf_render::DisplayList> {
        [
            // A clip's picture over its screen annotation is the page's, and every piece of
            // chrome is over it (ADR 3545); a movie's poster is under a playing clip's picture.
            self.posters.as_ref(),
            self.picture.as_ref(),
            self.controller.as_ref(),
            self.annex_o_highlight.as_ref(),
            self.matches.as_ref(),
            self.selection.as_ref(),
            self.field_selection.as_ref(),
            self.focus.as_ref(),
            self.held.as_ref(),
            self.caret.as_ref(),
            self.measuring.as_ref(),
            self.popups.as_ref(),
            self.note_caret.as_ref(),
            self.choices.as_ref(),
            self.panel.as_ref(),
            self.line.as_ref(),
            self.bar.as_ref(),
            // The strip under the bar rather than over it: both are a band across the top, and a
            // bar a person is typing into that the strip covered would take keys it did not show
            // (ADR 1275).
            self.documents.as_ref(),
            self.find.as_ref(),
            self.tools.as_ref(),
            self.tip.as_ref(),
            self.about.as_ref(),
            self.menu.as_ref(),
            self.commands.as_ref(),
            self.context_menu.as_ref(),
            self.archive.as_ref(),
            self.list.as_ref(),
            self.print.as_ref(),
            self.question.as_ref(),
            self.password.as_ref(),
            self.refusal.as_ref(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The same lists, owned, for a frame that is drawn on another thread.
    ///
    /// **Cloned rather than moved out, and it costs nothing worth avoiding**: every one of these
    /// is built from scratch by [`Self::of`] on the frame that uses it, and a window's chrome is
    /// tens of commands against a page's tens of thousands. What it buys is that the caller still
    /// has them for the trace and for the processor's path, which takes them by reference.
    pub(crate) fn owned(&self) -> Vec<pdf_render::DisplayList> {
        self.lists().into_iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use pdf_render::{Raster, RasterFormat};

    use super::{SELECTION, highlight_list};

    /// The selection over a word leaves the word readable, which is the whole of what a wash owes.
    ///
    /// The page is black on its left half and white on its right — a glyph and the paper beside
    /// it — and one quad covers both. Composed through the processor's path, which is the one
    /// every overlay of this window goes through as a layer of its own; the device lane composes
    /// the same layer the same way, which is why a `Multiply` that reached nothing under it hid
    /// the selected words in both (ADR 1453).
    #[test]
    fn a_selection_over_a_glyph_leaves_the_glyph_darker_than_the_paper_beside_it() {
        let (width, height) = (8_u32, 2_u32);
        let mut data = Vec::new();
        for _ in 0..height {
            for x in 0..width {
                let level = if x < width / 2 { 0 } else { 255 };
                data.extend_from_slice(&[level, level, level, 255]);
            }
        }
        let page = Raster {
            width,
            height,
            format: RasterFormat::Rgba8,
            data,
        };
        let quad = [0.0, 0.0, 8.0, 0.0, 8.0, 2.0, 0.0, 2.0];
        let list = highlight_list(&[quad], SELECTION, width, height).expect("one quad is a list");
        let composed = viewer_ui::software::compose(&page, &[&list]).expect("compose");
        let glyph = &composed.data[0..4];
        let paper = &composed.data[7 * 4..8 * 4];
        assert!(
            glyph.iter().take(3).all(|level| *level < 128),
            "the glyph under the wash is still dark: {glyph:?}"
        );
        assert!(
            paper[0] < 255 && paper[2] == 255,
            "the paper under the wash is tinted blue: {paper:?}"
        );
    }
}
