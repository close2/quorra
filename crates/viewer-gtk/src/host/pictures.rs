//! A clip's pictures in the GTK window: each picture converted on the processor by
//! `viewer_host::video::Pictures`, held up as a texture in a widget over the screen annotation
//! Table 294's `/W` 3 names — "\[t]he rectangle occupied by the screen annotation" — and looked at
//! again on a glib timeout at the next picture's time (RFC 0015 section 6, round 6; ADR 3545).
//!
//! **Why the processor.** This window's pages reach the screen as textures GTK draws, read back
//! where the graphics device drew them; a picture converted on the device would be read back the
//! same way, so the conversion is the oracle's own, which costs no read-back (ADR 3529).
//!
//! **What wakes the window.** The decoding thread's wake, at each picture it queues, invokes GTK's
//! main context; a one-shot timeout at [`viewer_host::video::Pictures::next_look`] shows a picture
//! queued early at its time, and ends a pass once its last picture has been up for its interval.
//! Only the newest timeout acts, so a wake and a timeout never multiply the looks.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Instant;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Query};
use viewer_host::native_window::NativeWindow;

use super::Host;
use super::media_window;

thread_local! {
    /// The windows that have shown a clip, on GTK's own thread, each as the look it makes at its
    /// pictures and whether it is still alive: `sounds`' `HEARING` for the decoding thread's wake,
    /// for its reason.
    static SHOWING: RefCell<Vec<Rc<dyn Fn() -> bool>>> = const { RefCell::new(Vec::new()) };
}

/// What a window that holds a clip's pictures up over its pages lends the functions that do it:
/// the in-process window and the confined one (ADR 5357).
pub(crate) trait ShowsPictures: Sized + 'static {
    /// The video player's pictures.
    fn pictures(&self) -> &viewer_host::video::Pictures;
    /// The video player's pictures, to take the next one from.
    fn pictures_mut(&mut self) -> &mut viewer_host::video::Pictures;
    /// The widgets the pictures are held up in.
    fn held(&self) -> &HeldUp;
    /// The widgets the pictures are held up in, to make and change.
    fn held_mut(&mut self) -> &mut HeldUp;
    /// The document whose pages are in front.
    fn in_front(&self) -> viewer_core::DocumentId;
    /// Table 294's screen annotation's (or a movie annotation's) quad in device pixels of the
    /// viewport, where it is on a page now placed: `Query::Screen`'s answer.
    fn screen_of(&self, annotation: pdf_syntax::ObjectId) -> Option<[f32; 8]>;
    /// The layer the pages are placed in.
    fn page_layer(&self) -> gtk4::Fixed;
    /// Device pixels per logical unit of that layer.
    fn device_scale(&self) -> f64;
    /// The toplevel window: a clip's window takes its scale factor and its display from it.
    fn toplevel(&self) -> gtk4::Window;
    /// Says `what` where the window says what it did.
    fn say_about_pictures(&mut self, what: &str);
    /// Gives the viewer `command`, as the window's own input does.
    fn tell_the_viewer(&mut self, command: viewer_core::Command);
    /// The window, weakly, for a callback that may outlive it.
    fn this(&self) -> Weak<RefCell<Self>>;

    /// What the window does once the player has been looked at, before the pictures are held up:
    /// nothing for a window that asks its viewer where a rectangle is when it holds a picture up,
    /// and asking the worker again for one whose answers cross only with an exchange, where a clip
    /// or a poster appeared since its last (ADR 5357).
    fn looked(&mut self) {}

    /// [`NativeWindow::look_at_the_pictures`]: the picture that is due taken and held up, every
    /// sentence the player said said, and the next look armed.
    fn show_the_pictures(&mut self) {
        let now = Instant::now();
        let mut looked = self.pictures_mut().look(now);
        for said in &looked.said {
            self.say_about_pictures(said.sentence());
        }
        // Table 344's snapshot is drawn while a clip associated with its annotation is in hand
        // (ADR 3889).
        for command in std::mem::take(&mut looked.told) {
            self.tell_the_viewer(command);
        }
        self.looked();
        media_window::keep_the_media_window(self);
        // A sentence is a change of state — paused, showing again — which the controller bar's
        // button shows, so the bar is drawn again with it.
        if looked.changed || !looked.said.is_empty() {
            self.hold_up_the_picture();
        }
        arm_the_next_look(self, now);
    }

    /// Escape: the clip in hand stops and its picture comes down; answers whether there was one.
    fn stop_the_pictures(&mut self) -> bool {
        let stopped = self.pictures_mut().stop();
        if stopped {
            self.show_the_pictures();
        }
        stopped
    }

    /// Space: a clip held at its start or paused shows again; answers whether there was one.
    fn resume_the_pictures(&mut self) -> bool {
        let resumed = self.pictures_mut().resume();
        if resumed {
            self.show_the_pictures();
        }
        resumed
    }

    /// Puts the picture held up over its screen annotation — where the clip's document is the one
    /// in front and the annotation is on a page now placed — and takes it down otherwise. Called at
    /// each new picture and each time the pages are placed again, so the picture moves with them.
    fn hold_up_the_picture(&mut self) {
        if self.held().media_window.is_some() {
            media_window::hold_up_in_the_media_window(self);
        }
        // Under the playing picture and its bar, which are held up after them.
        hold_up_the_posters(self);
        // The clip's rectangle, whether a picture is held up over it or Table 344's snapshot
        // stands in the picture's place, which the bar goes over all the same (ADR 4080).
        let screen_quad = self
            .pictures()
            .screen()
            .filter(|(document, _)| *document == self.in_front())
            .and_then(|(_, screen)| self.screen_of(screen));
        // The bar goes over the picture, so it is held up after it.
        let placed = self
            .pictures()
            .picture()
            .zip(screen_quad)
            // Fitted by the clip's Table 291 `/F` (ADR 3553): the part of the picture shown, over
            // the part of the rectangle it covers.
            .and_then(|((raster, _, _), quad)| {
                let placed = self.pictures().placed(quad)?;
                Some((crate::page::texture(&placed.part_of(raster)), placed.quad))
            });
        let Some((texture, quad)) = placed else {
            if let Some(widget) = &self.held().widget {
                widget.set_paintable(gtk4::gdk::Paintable::NONE);
                widget.set_visible(false);
            }
            hold_up_the_bar(self, screen_quad);
            return;
        };
        let texture = match texture {
            Ok(texture) => texture,
            Err(refused) => {
                self.say_about_pictures(&format!("a clip's picture was not shown: {refused}"));
                return;
            }
        };
        let fixed = self.page_layer();
        let scale = self.device_scale();
        let widget = self.held_mut().widget.get_or_insert_with(|| {
            let widget = gtk4::Picture::new();
            widget.set_content_fit(gtk4::ContentFit::Fill);
            widget.set_can_shrink(false);
            widget.set_can_target(false);
            fixed.put(&widget, 0.0, 0.0);
            widget
        });
        // Over every page picture, which the placement adds to the same layer as it needs them.
        if fixed.last_child().as_ref() != Some(widget.upcast_ref()) {
            widget.insert_after(&fixed, fixed.last_child().as_ref());
        }
        let (width, height) = (texture.width(), texture.height());
        widget.set_paintable(Some(&texture));
        widget.set_size_request(width, height);
        widget.set_visible(true);
        fixed.set_child_transform(widget, Some(&placement(quad, (width, height), scale)));
        hold_up_the_bar(self, screen_quad);
    }

    /// A press at `at`, device pixels of the viewport, on the controller bar of the clip whose
    /// picture is held up: the bar's button pauses or resumes it, and the press is the bar's
    /// (Table 307's `/ShowControls`, Table 291's `/C`; ADR 3610), or over the snapshot that stands
    /// in the picture's place (ADR 4080). Answers whether it was.
    fn press_the_bar(&mut self, at: (f32, f32)) -> bool {
        let Some((document, screen)) = self.pictures().screen() else {
            return false;
        };
        if document != self.in_front() {
            return false;
        }
        let Some(quad) = self.screen_of(screen) else {
            return false;
        };
        let pressed = self.pictures_mut().press_over(quad, at);
        if pressed {
            self.show_the_pictures();
            // A paused clip has no next picture to draw its bar again with.
            self.hold_up_the_picture();
        }
        pressed
    }

    /// The wheel's travel `by` at `at`, device pixels of the viewport, over the clip whose picture
    /// is held up: where it is Table 291's `/F 3` and overflows its rectangle, the travel scrolls
    /// the part shown and is the picture's, not the page's (ADR 3901). Answers whether it was.
    fn scroll_the_picture(&mut self, at: (f32, f32), by: (f32, f32)) -> bool {
        let Some((_, document, screen)) = self.pictures().picture() else {
            return false;
        };
        if document != self.in_front() {
            return false;
        }
        let Some(quad) = self.screen_of(screen) else {
            return false;
        };
        let scrolled = self.pictures_mut().scroll_over(quad, at, by);
        if scrolled {
            // A paused clip has no next picture to carry the new part to the window.
            self.hold_up_the_picture();
        }
        scrolled
    }
}

impl ShowsPictures for Host {
    fn pictures(&self) -> &viewer_host::video::Pictures {
        &self.state.pictures
    }

    fn pictures_mut(&mut self) -> &mut viewer_host::video::Pictures {
        &mut self.state.pictures
    }

    fn held(&self) -> &HeldUp {
        &self.shown
    }

    fn held_mut(&mut self) -> &mut HeldUp {
        &mut self.shown
    }

    fn in_front(&self) -> viewer_core::DocumentId {
        self.state.documents.focused()
    }

    fn screen_of(&self, annotation: pdf_syntax::ObjectId) -> Option<[f32; 8]> {
        match self.state.viewer.query(Query::Screen(annotation)) {
            Answer::Screen(quad) => Some(quad),
            _ => None,
        }
    }

    fn page_layer(&self) -> gtk4::Fixed {
        self.ui.fixed.clone()
    }

    fn device_scale(&self) -> f64 {
        self.scale
    }

    fn toplevel(&self) -> gtk4::Window {
        self.ui.window.clone().upcast()
    }

    fn say_about_pictures(&mut self, what: &str) {
        self.say(what);
    }

    fn tell_the_viewer(&mut self, command: viewer_core::Command) {
        self.dispatch(command);
    }

    fn this(&self) -> Weak<RefCell<Self>> {
        self.me.clone()
    }
}

/// Puts the controller bar over the bottom of `screen`, the clip's rectangle, where the clip in
/// hand asks for one, and takes it down otherwise (ADR 3595). Drawn again with each picture, so
/// its time and track move as the clip plays.
fn hold_up_the_bar<W: ShowsPictures>(window: &mut W, screen: Option<[f32; 8]>) {
    let bar = screen.and_then(|quad| window.pictures().controller_bar(quad, Instant::now()));
    let Some((raster, quad)) = bar else {
        if let Some(widget) = &window.held().bar {
            widget.set_visible(false);
        }
        return;
    };
    let texture = match crate::page::texture(&raster) {
        Ok(texture) => texture,
        Err(refused) => {
            window.say_about_pictures(&format!("a clip's controller bar was not shown: {refused}"));
            return;
        }
    };
    let fixed = window.page_layer();
    let scale = window.device_scale();
    let widget = window.held_mut().bar.get_or_insert_with(|| {
        let widget = gtk4::Picture::new();
        widget.set_content_fit(gtk4::ContentFit::Fill);
        widget.set_can_shrink(false);
        widget.set_can_target(false);
        fixed.put(&widget, 0.0, 0.0);
        widget
    });
    if fixed.last_child().as_ref() != Some(widget.upcast_ref()) {
        widget.insert_after(&fixed, fixed.last_child().as_ref());
    }
    let (width, height) = (texture.width(), texture.height());
    widget.set_paintable(Some(&texture));
    widget.set_size_request(width, height);
    widget.set_visible(true);
    fixed.set_child_transform(widget, Some(&placement(quad, (width, height), scale)));
}

/// Puts each poster over its movie annotation, where its document is the one in front and the
/// annotation is on a page now placed, and takes the rest down (ADR 3609). A poster's texture
/// is made when it first goes up and again only where the part of it shown changes.
fn hold_up_the_posters<W: ShowsPictures>(window: &mut W) {
    let focused = window.in_front();
    let mut wanted = Vec::new();
    let mut refusals = Vec::new();
    for poster in window.pictures().posters() {
        if poster.document != focused {
            continue;
        }
        let Some(quad) = window.screen_of(poster.annotation) else {
            continue;
        };
        let Some(placed) = poster.placed(quad) else {
            continue;
        };
        let part = [placed.left, placed.top, placed.right, placed.bottom];
        let made = window.held().posters.iter().any(|held| {
            held.document == poster.document
                && held.annotation == poster.annotation
                && held.part == part
        });
        let texture = if made {
            None
        } else {
            match crate::page::texture(&placed.part_of(poster.raster)) {
                Ok(texture) => Some(texture),
                Err(refused) => {
                    refusals.push(format!("a movie's poster was not shown: {refused}"));
                    continue;
                }
            }
        };
        wanted.push((
            poster.document,
            poster.annotation,
            part,
            placed.quad,
            texture,
        ));
    }
    for refused in &refusals {
        window.say_about_pictures(refused);
    }
    let fixed = window.page_layer();
    let scale = window.device_scale();
    let mut kept = Vec::new();
    for (document, annotation, part, quad, texture) in wanted {
        let at = window
            .held()
            .posters
            .iter()
            .position(|held| held.document == document && held.annotation == annotation);
        let mut held = if let Some(at) = at {
            window.held_mut().posters.swap_remove(at)
        } else {
            let widget = gtk4::Picture::new();
            widget.set_content_fit(gtk4::ContentFit::Fill);
            widget.set_can_shrink(false);
            widget.set_can_target(false);
            fixed.put(&widget, 0.0, 0.0);
            HeldPoster {
                document,
                annotation,
                part,
                widget,
            }
        };
        if let Some(texture) = texture {
            held.widget.set_paintable(Some(&texture));
            held.widget
                .set_size_request(texture.width(), texture.height());
            held.part = part;
        }
        if fixed.last_child().as_ref() != Some(held.widget.upcast_ref()) {
            held.widget
                .insert_after(&fixed, fixed.last_child().as_ref());
        }
        let size = (held.widget.width_request(), held.widget.height_request());
        held.widget.set_visible(true);
        fixed.set_child_transform(&held.widget, Some(&placement(quad, size, scale)));
        kept.push(held);
    }
    // A poster whose movie plays, whose page left the screen or whose document closed.
    for gone in window.held_mut().posters.drain(..) {
        fixed.remove(&gone.widget);
    }
    window.held_mut().posters = kept;
}

/// Arms a one-shot look at the player's next time, where it has one; the one armed before is
/// left to fire and do nothing.
fn arm_the_next_look<W: ShowsPictures>(window: &mut W, now: Instant) {
    window.held_mut().armed = window.held().armed.wrapping_add(1);
    let Some(at) = window.pictures().next_look(now) else {
        return;
    };
    let armed = window.held().armed;
    let me = window.this();
    glib::timeout_add_local_once(at.saturating_duration_since(now), move || {
        let Some(window) = me.upgrade() else {
            return;
        };
        let current = window
            .try_borrow()
            .map_or(true, |shows| shows.held().armed == armed);
        if current {
            look_or_later(&window);
        }
    });
}

/// The wake for the video player of the window `me`, made at its first clip: a call queued on
/// GTK's main context from the decoding thread.
pub(crate) fn wake<W: ShowsPictures>(me: Weak<RefCell<W>>) -> viewer_host::sound::Wake {
    SHOWING.with(|showing| {
        showing.borrow_mut().push(Rc::new(move || {
            let Some(window) = me.upgrade() else {
                return false;
            };
            look_or_later(&window);
            true
        }));
    });
    Box::new(|| super::on_gtk_s_thread(seen))
}

/// What the wake runs on GTK's thread: one look at each window's pictures, and the windows that
/// are gone forgotten.
fn seen() {
    // Cloned out of the borrow, so that a look that makes a window's first wake finds it free.
    let looks: Vec<_> = SHOWING.with(|showing| showing.borrow().clone());
    let gone: Vec<_> = looks.iter().filter(|look| !look()).collect();
    if !gone.is_empty() {
        SHOWING.with(|showing| {
            showing
                .borrow_mut()
                .retain(|look| !gone.iter().any(|gone| Rc::ptr_eq(gone, look)));
        });
    }
}

/// A look at `window`'s pictures, or — where the window is inside a turn of its own — the same a
/// moment later, so that a picture's look is never lost to a borrow.
fn look_or_later<W: ShowsPictures>(window: &Rc<RefCell<W>>) {
    if let Ok(mut shows) = window.try_borrow_mut() {
        shows.show_the_pictures();
        return;
    }
    let again = Rc::downgrade(window);
    glib::timeout_add_local_once(RETRY, move || {
        if let Some(window) = again.upgrade() {
            look_or_later(&window);
        }
    });
}

/// How soon a look the window was too busy for is tried again: well inside a picture's interval.
const RETRY: std::time::Duration = std::time::Duration::from_millis(5);

/// The widget the pictures are held up in, and the look the newest timeout belongs to.
#[derive(Debug, Default)]
pub(crate) struct HeldUp {
    /// Made at the first picture, in the page layer.
    widget: Option<gtk4::Picture>,
    /// The controller bar over the rectangle's bottom, made at the first clip that asks for one
    /// (Table 307's `/ShowControls`, ADR 3595).
    bar: Option<gtk4::Picture>,
    /// Table 306's posters retrieved from their movie files, one widget each, with the movie
    /// annotation it shows and the part of the picture its texture was made of (ADR 3609).
    posters: Vec<HeldPoster>,
    /// Counts the timeouts armed; one whose number is not this one's is stale.
    armed: u64,
    /// The window of its own a clip that Table 294's `/W` 0 or 1 asks for is shown in, while one
    /// is in hand (ADR 3587).
    pub(super) media_window: Option<media_window::MediaWindow>,
}

/// One poster's widget, and what its texture was made from, so that a placement that moves it
/// makes no new texture.
#[derive(Debug)]
struct HeldPoster {
    document: viewer_core::DocumentId,
    annotation: pdf_syntax::ObjectId,
    part: [u32; 4],
    widget: gtk4::Picture,
}

impl HeldUp {
    /// Whether any widget of a clip is up, so that a placement takes it down where its clip has
    /// ended.
    pub(crate) fn holds_anything(&self) -> bool {
        self.widget.as_ref().is_some_and(WidgetExt::is_visible)
            || self.bar.as_ref().is_some_and(WidgetExt::is_visible)
            || !self.posters.is_empty()
            || self.media_window.is_some()
    }

    /// The window of its own a clip is shown in, for a test.
    #[cfg(test)]
    pub(crate) fn media_toplevel(&self) -> Option<gtk4::Window> {
        self.media_window.as_ref().map(|open| open.window().clone())
    }

    /// The posters held up and shown, for a test.
    #[cfg(test)]
    pub(crate) fn posters_shown(&self) -> usize {
        self.posters
            .iter()
            .filter(|poster| poster.widget.is_visible())
            .count()
    }

    /// The widget, for a test that reads the picture it holds.
    #[cfg(test)]
    pub(crate) fn widget(&self) -> Option<&gtk4::Picture> {
        self.widget.as_ref()
    }

    /// Whether the controller bar is held up, for a test.
    #[cfg(test)]
    pub(crate) fn bar_shown(&self) -> bool {
        self.bar.as_ref().is_some_and(WidgetExt::is_visible)
    }
}

/// The texture of `size` laid over the bounding box of `quad` — the part of the rectangle the fitted
/// picture covers — device pixels of the viewport, in the page layer's logical units at `scale`:
/// [`super::stand_in::place`]'s construction. A page turned by a quarter keeps its rectangle's box,
/// and the picture fills it upright.
fn placement(quad: [f32; 8], size: (i32, i32), scale: f64) -> gtk4::gsk::Transform {
    let xs = [quad[0], quad[2], quad[4], quad[6]];
    let ys = [quad[1], quad[3], quad[5], quad[7]];
    let left = xs.iter().copied().fold(f32::INFINITY, f32::min);
    let right = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let top = ys.iter().copied().fold(f32::INFINITY, f32::min);
    let bottom = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "viewport coordinates and texture extents are far inside f32's range"
    )]
    let (at, fill) = (
        gtk4::graphene::Point::new(
            (f64::from(left) / scale) as f32,
            (f64::from(top) / scale) as f32,
        ),
        (
            (f64::from(right - left) / f64::from(size.0.max(1)) / scale) as f32,
            (f64::from(bottom - top) / f64::from(size.1.max(1)) / scale) as f32,
        ),
    );
    gtk4::gsk::Transform::new()
        .translate(&at)
        .scale(fill.0, fill.1)
}
