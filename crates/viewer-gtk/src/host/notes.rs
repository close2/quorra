//! §12.5.6.14's popups placed over the page.

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::Command;

use viewer_host::c_text;
use viewer_host::trace::Topic;

use super::rich_text::rich_note;
use super::window::logical;
use super::{Host, POPUP_PADDING};

impl Host {
    /// §12.5.6.14's open windows, as real widgets over the page.
    ///
    /// **Rebuilt rather than moved, which is the opposite of [`Host::place_fields`]' rule and is
    /// right for the opposite reason.** A control holds the keyboard and a person's half-typed
    /// value, so rebuilding one costs them their place; a popup holds neither — the clause gives
    /// it "no appearance stream or associated actions of its own", and this host makes it untargetable
    /// — so there is nothing in one to lose. A page states as many windows as it has open comments,
    /// which is few, and the comparison below means a scroll that moves nothing rebuilds nothing.
    pub(super) fn place_popups(&mut self, popups: &[viewer_core::PopupWindow]) {
        if self.state.waits_for_its_document() {
            return;
        }
        if self.popups_shown == popups {
            return;
        }
        for placed in self.popups.drain(..) {
            self.ui.popups.remove(&placed);
        }
        let scale = self.scale;
        let placed = viewer_host::popup::windows(popups);
        for window in &placed {
            let (x, y, width, height) = window.place;
            let placed = popup_window(window);
            placed.set_size_request(
                logical(f64::from(width), scale),
                logical(f64::from(height), scale),
            );
            self.ui
                .popups
                .put(&placed, f64::from(x) / scale, f64::from(y) / scale);
            self.popups.push(placed);
        }
        // On what the *answer* held rather than on what was placed, so that a window the page
        // states and this host could not put anywhere is a line rather than a silence — which is
        // trap 5 applied to the one report that would otherwise say nothing about a refusal.
        if !popups.is_empty() || !self.popups_shown.is_empty() {
            self.state.trace.say(
                Topic::Panel,
                format_args!(
                    "{} of {} §12.5.6.14 popup window(s) placed",
                    placed.len(),
                    popups.len()
                ),
            );
        }
        self.popups_shown = popups.to_vec();
    }

    /// Tells the core the keyboard's Shift and Control, read off the display's keyboard, where they
    /// changed since it was last told: a script reads them at the event the pointer raises next
    /// (ADRs 1762, 1771).
    pub(super) fn tell_keys(&mut self) {
        self.tell_keys_with(false);
    }

    /// [`Self::tell_keys`], with whether an arrow key is making a choice field's selection — true
    /// only around the edit the arrow made, so that the field's Table 199 `/K` reads Adobe's
    /// `event.keyDown` true for it alone (ADR 1786).
    pub(super) fn tell_keys_with(&mut self, arrows: bool) {
        let Some(keys) = keys_held(arrows) else {
            return;
        };
        if keys != self.keys_told {
            self.keys_told = keys;
            self.dispatch(Command::Keys(keys));
        }
    }
}

/// Everything a buffer holds.
pub(super) fn all_of(buffer: &gtk4::TextBuffer) -> glib::GString {
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false)
}

/// A widget's own font size in points, which a rich run's relative size is of; ten where the
/// theme states none, a common label size and only a stand-in.
pub(super) fn label_size(widget: &impl IsA<gtk4::Widget>) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a font size in Pango units is far inside f32's exact integer range"
    )]
    widget
        .pango_context()
        .font_description()
        .map(|description| description.size() as f32 / pango::SCALE as f32)
        .filter(|size| *size > 0.0)
        .unwrap_or(10.0)
}

/// One of §12.5.6.14's popup windows, as the widgets GTK draws it with.
///
/// The clause gives a popup "no appearance stream", so there is nothing on the page to show and a
/// window is furniture — which is why `viewer-core` answers a rectangle and three strings and why
/// this is a real [`gtk4::Frame`] rather than a rectangle painted on the chrome layer. What is
/// this host's is only the *look*: the border, the fonts and the two style classes below.
/// The three texts and the box are `viewer_host::popup`'s, shared with the other two hosts.
fn popup_window(window: &viewer_host::Window<'_>) -> gtk4::Overlay {
    // The paper and the one-pixel edge are the three windows' one choice (ADR 1466): opaque, so
    // the page's words do not show through the note's, and not the page's white, so the window's
    // extent can be seen. Painted under the content rather than asked of a `GtkFrame`, whose theme
    // draws a line and no ground at all.
    let frame = gtk4::Overlay::new();
    let paper = gtk4::DrawingArea::new();
    paper.set_draw_func(|_, cr, width, height| {
        let (edge, ground) = (viewer_host::popup::EDGE, viewer_host::popup::PAPER);
        cr.set_source_rgb(f64::from(edge.r), f64::from(edge.g), f64::from(edge.b));
        if let Err(error) = cr.paint() {
            viewer_host::say!("note: cannot draw a popup window's edge: {error}");
            return;
        }
        cr.set_source_rgb(
            f64::from(ground.r),
            f64::from(ground.g),
            f64::from(ground.b),
        );
        cr.rectangle(1.0, 1.0, f64::from(width) - 2.0, f64::from(height) - 2.0);
        if let Err(error) = cr.fill() {
            viewer_host::say!("note: cannot draw a popup window's paper: {error}");
        }
    });
    frame.set_child(Some(&paper));
    // §12.5.6.14: a popup has "no appearance stream or associated actions of its own", so there is
    // nothing on it to activate — and a widget over the page that swallowed a press would take the
    // selection, the link and the form control underneath it away from the reader.
    frame.set_can_target(false);
    frame.set_can_focus(false);
    // A window is the rectangle the *document* states, so text that does not fit stops at its edge
    // rather than growing it. The drawn host stops at the same place for the same reason.
    frame.set_overflow(gtk4::Overflow::Hidden);

    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    // Inside the edge, so that the title bar does not paint over it.
    column.set_margin_start(1);
    column.set_margin_end(1);
    column.set_margin_top(1);
    column.set_margin_bottom(1);
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, POPUP_PADDING);
    bar.set_margin_start(POPUP_PADDING);
    bar.set_margin_end(POPUP_PADDING);
    // §12.5.6.2's `/T`: "[t]he text label that shall be displayed in the title bar of the
    // annotation's popup window when open and active."
    let title = gtk4::Label::new(Some(&c_text::shown(window.title)));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(pango::EllipsizeMode::End);
    title.add_css_class("heading");
    bar.append(&title);
    // Table 166's `/M`, in the one format `viewer_host::stamp` gives every date this program
    // shows, so that a popup and §14.3.3's panel do not spell one clause's answer two ways.
    if let Some(when) = viewer_host::popup::modified(window) {
        let stamp = gtk4::Label::new(Some(&when));
        stamp.add_css_class("dim-label");
        bar.append(&stamp);
    }
    // Table 166's `/C` is "[t]he title bar of the annotation's popup window", so the colour is
    // painted *behind* the bar's two labels rather than applied to their text. A drawing area
    // under an overlay, because GTK4 has no per-widget background short of a style sheet and a
    // provider per window would be a document's colour reaching into this program's CSS.
    let painted = gtk4::Overlay::new();
    if let Some(colour) = window.colour {
        let ground = gtk4::DrawingArea::new();
        ground.set_draw_func(move |_, cr, _, _| {
            cr.set_source_rgb(
                f64::from(colour.r),
                f64::from(colour.g),
                f64::from(colour.b),
            );
            if let Err(error) = cr.paint() {
                viewer_host::say!("note: cannot draw a popup window's title bar: {error}");
            }
        });
        painted.set_child(Some(&ground));
    }
    painted.add_overlay(&bar);
    // **A `GtkOverlay` measures its main child and not its overlays**, and the main child here is
    // a drawing area with no natural size at all — so without this the title bar was allocated no
    // height and the note's first line was drawn through the author's name. Photographed, not
    // reasoned: the first screenshot of this window had the two on top of each other.
    painted.set_measure_overlay(&bar, true);
    column.append(&painted);

    // Table 172's `/RC` where the note states one this program reads, with each run's formatting
    // — "[a] rich text string … that shall be displayed in the popup window when the annotation is
    // opened" — and Table 166's `/Contents` otherwise. Wrapped by Pango either way, which is the
    // whole reason a native host places labels here instead of breaking lines for itself.
    let body = popup_body(window);
    column.append(&body);

    // §12.5.6.2's thread, under the note it answers. Table 172: "[i]nteractive PDF processors
    // shall not display replies to an annotation individually but together in the form of
    // threaded comments", so `pdf_model::popup` has folded each reply's own window into this one
    // (ADR 1090) and a host that placed only the label above would show the note and lose the
    // conversation. The indent is what *threaded* means and stops at four levels, which is the
    // deepest chain anything in this tree has measured.
    for reply in window.replies {
        let comment = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        comment.set_margin_start(
            POPUP_PADDING.saturating_mul(
                1i32.saturating_add(i32::try_from(reply.depth.min(4)).unwrap_or(4)),
            ),
        );
        comment.set_margin_end(POPUP_PADDING);
        if let Some(who) = reply.title.as_deref().filter(|who| !who.is_empty()) {
            let author = gtk4::Label::new(Some(&c_text::shown(who)));
            author.set_xalign(0.0);
            author.set_ellipsize(pango::EllipsizeMode::End);
            author.add_css_class("dim-label");
            comment.append(&author);
        }
        if let Some(rich) = reply.rich.as_ref() {
            comment.append(&rich_note(rich));
        } else {
            let said = gtk4::Label::new(Some(&c_text::shown(
                reply.text.as_deref().unwrap_or_default(),
            )));
            said.set_xalign(0.0);
            said.set_yalign(0.0);
            said.set_wrap(true);
            said.set_wrap_mode(pango::WrapMode::WordChar);
            comment.append(&said);
        }
        column.append(&comment);
    }

    // **In a scrolled window that scrolls nothing**, because an overlay child is allocated the
    // height it prefers at its narrowest width (trap 132): a column holding a thread was given the
    // height of every word on a line of its own, and the replies under the note were drawn below
    // the window's edge and clipped away. A scrolled window prefers no height of its own and hands
    // the column the window's width, at which the column is as tall as its lines; what the window's
    // rectangle cannot hold is still cut at its edge, as before.
    let held = gtk4::ScrolledWindow::new();
    held.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::External);
    held.set_propagate_natural_height(false);
    held.set_child(Some(&column));
    frame.add_overlay(&held);
    frame.set_measure_overlay(&held, true);
    frame
}

/// The window's text: [`rich_note`] where the note states a rich text string this program reads,
/// and Table 166's `/Contents` in one wrapped label otherwise.
fn popup_body(window: &viewer_host::Window<'_>) -> gtk4::Widget {
    if let Some(rich) = window.rich {
        return rich_note(rich).upcast();
    }
    let note = gtk4::Label::new(Some(&c_text::shown(window.text)));
    note.set_xalign(0.0);
    note.set_yalign(0.0);
    note.set_wrap(true);
    note.set_wrap_mode(pango::WrapMode::WordChar);
    note.set_vexpand(true);
    note.set_margin_start(POPUP_PADDING);
    note.set_margin_end(POPUP_PADDING);
    note.set_margin_top(POPUP_PADDING);
    note.upcast()
}

/// The keyboard's Shift and Control, read off the display's keyboard, with whether an arrow key is
/// making a choice field's selection: what [`Host::tell_keys_with`] tells
/// the viewer as `Command::Keys` (ADRs 1762, 1786, 5141). `None` where the display has no
/// keyboard to read.
pub(crate) fn keys_held(arrows: bool) -> Option<pdf_model::view::Keys> {
    let held = gtk4::gdk::Display::default()
        .and_then(|display| display.default_seat())
        .and_then(|seat| seat.keyboard())
        .map(|keyboard| keyboard.modifier_state())?;
    Some(pdf_model::view::Keys {
        shift: held.contains(gtk4::gdk::ModifierType::SHIFT_MASK),
        modifier: held.contains(gtk4::gdk::ModifierType::CONTROL_MASK),
        arrows,
    })
}
