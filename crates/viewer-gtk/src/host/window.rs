//! The window: its widgets built once, the title, the status sentences, Table 29's catalog entries, and the chrome layer drawn over the page.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use viewer_host::native_window::NativeWindow;
use viewer_host::panel::Tab;

use super::commands::CommandMenus;
use super::find::find_bar;
use super::input::listen;
use super::panels::notebook_page;
use super::tools::ToolWidgets;
use super::{Chrome, Host, PANEL_WIDTH, Ui, with};

impl Host {
    /// The shapes the chrome layer draws, gathered from the four questions that answer them.
    ///
    /// Its own method rather than the tail of [`Host::refresh`] because all four are asked on
    /// every repaint and none of them touches a widget: what comes back is written into the one
    /// piece of state the draw function reads, and the layer is asked to redraw itself.
    pub(super) fn refresh_chrome(&mut self) {
        // The four questions are `viewer-host`'s, asked of whichever viewer the window has, so this
        // window and the confined one draw the same shapes from the same answers (ADR 5069).
        let viewer_host::answering::Marked {
            selection,
            matches,
            highlights,
            focus,
        } = viewer_host::answering::marked(&self.state.viewer, &self.state.needle);
        let card = self.note_box_place();
        {
            let mut chrome = self.chrome.borrow_mut();
            chrome.selection = selection;
            chrome.matches = matches;
            chrome.highlights = highlights;
            // A comment gone to in the list is ringed for a moment, as what the keyboard is on is.
            chrome.focus = viewer_host::comment_list::in_a_window::ring(&self.state).or(focus);
            chrome.measuring = self.state.showing.measuring.points().to_vec();
            chrome.held = viewer_host::annotating::held_outline(&self.state);
            chrome.over = self.state.strip.over(self.state.showing.noting.told());
            chrome.card = card;
            chrome.scale = self.scale;
        }
        self.ui.chrome.queue_draw();
    }

    /// One sentence for a person, in the status bar and on standard output.
    ///
    /// Both, because the status bar is what a person sees and the terminal is what a test reads —
    /// and the `Xvfb` runs this project checks a window with read the terminal.
    ///
    /// Every sentence this host says passes here, and many carry text from outside the program —
    /// a document's link, field names and values, a certificate's locations, a dropped file's
    /// name — so it is written through the hosts' one escape first, for the terminal and the
    /// status label alike (ADR 4040; review 2501's I03, ADR 4392).
    pub(super) fn say(&self, what: &str) {
        if what.is_empty() {
            return;
        }
        viewer_host::tell!("note: {what}");
        let what = &viewer_host::untrusted::said(
            &viewer_host::plain::plain(what),
            viewer_host::untrusted::SENTENCE_BYTES,
        );
        self.ui.status.set_text(what);
        // The label ellipsizes at the end, so a long sentence loses its tail — and the longest
        // sentence this window says is the one that names the way out of a refusal, whose tail is
        // the way out. Found by photographing the window this round's own fix was made for, which
        // is trap 1 one layer out from a page. A tooltip is GTK's own idiom for an elided label
        // and costs nothing when the text fits.
        self.ui.status.set_tooltip_text(Some(what));
    }

    /// Puts the caption in the title bar.
    pub(super) fn retitle(&self) {
        let mark = if self.state.showing.dirty { "• " } else { "" };
        // ADR 1831's sentence, where a page was drawn on the processor rather than the device, and
        // the pages whose marks a draw left to the library's converter (ADR 2290).
        let lane = self.state.title_notes();
        self.ui
            .window
            .set_title(Some(&viewer_host::terminal::title(format_args!(
                "{mark}{} — {}{lane}",
                self.named(),
                self.state.showing.caption
            ))));
    }

    /// Shows the document the way one of Table 29's six page modes asks for.
    ///
    /// Two callers and one mapping, which is the point: the document opening, where §7.7.2 states
    /// "how the document shall be displayed when opened", and full screen ending, where §12.2's
    /// `/NonFullScreenPageMode` states "how to display the document on exiting full-screen mode".
    ///
    /// Which panel each of Table 29's names opens is [`Tab::of_page_mode`]'s, shared with the
    /// other two hosts, and **`UseThumbs` is no longer among the names that reach none** — this
    /// host reported it as a mode it had no panel for until §12.3.4's list was built.
    /// `FullScreen` cannot arrive from the second caller, because `pdf_model` refuses that name for
    /// `/NonFullScreenPageMode`.
    pub(super) fn show_page_mode(&mut self, mode: pdf_model::viewer_preferences::PageMode) {
        use pdf_model::viewer_preferences::PageMode;
        if let Some(tab) = Tab::of_page_mode(mode) {
            self.ui.tabs.set_current_page(Some(notebook_page(tab)));
            return;
        }
        if matches!(mode, PageMode::FullScreen) {
            self.say(
                "presenting full screen (§7.7.2's FullScreen page mode) — Escape comes \
                      back",
            );
        }
    }

    /// Puts the window in the state [`viewer_host::Presenting`] says the document asked for.
    ///
    /// Five sentences, five widgets. §12.2's `/HideMenubar` is the two command menus;
    /// `/HideToolbar` is the tools and the find bar; `/HideWindowUI` — "scroll
    /// bars and navigation controls" — is the status line; Table 29's "any other window visible"
    /// is the notebook of three trees; and full screen is the window itself, with the titlebar
    /// gone because that sentence names the window controls too. **What a document may do is not
    /// the document's to hide** — a document that could hide the reader's own levels would be
    /// taking away the control over itself — so where `/HideMenubar` takes the command menus, the button for
    /// the levels takes their place, and the window says so (`viewer_host::restriction::NOT_THE_DOCUMENTS_TO_HIDE`; A2234,
    /// ADR 6189).
    pub(super) fn apply_chrome(&mut self) {
        let chrome = self.state.presenting.chrome();
        if !chrome.other_windows {
            self.state.showing.grid = viewer_host::page_grid::Stands::InThePanel;
        }
        // Every command stays on its key while the menus are hidden: the key table is the window's
        // controller, and the menus only show it (ADR 4140).
        self.ui.commands.set_visible(chrome.menu_bar);
        self.ui.levels.set_visible(!chrome.menu_bar);
        self.ui
            .tools
            .set_visible(chrome.tool_bar && !self.state.tools.hidden);
        self.stand_the_line_beneath_the_bar();
        if !chrome.tool_bar {
            self.ui.find.set_search_mode(false);
        }
        self.ui.find.set_visible(chrome.tool_bar);
        self.ui.status_bar.set_visible(chrome.window_ui);
        // **Taken out of the splitter rather than hidden**, because a `GtkPaned` carries a
        // `position` that was *set* and a hidden start child leaves that property standing —
        // which is a three-hundred-pixel hole where the panel was, and Table 29 says "no … other
        // window visible" rather than "no other window drawn". A removed child is unambiguous:
        // the end child gets the whole allocation. `Ui::tabs` holds the reference across the
        // unparenting, so the three trees inside it are still there when it goes back.
        //
        // **Two conditions rather than one since ADR 0526**: the clause's permission, and the
        // reader's own wish. `o` moves the second, and composing them here is what makes leaving
        // full screen put back what the *reader* had.
        if chrome.other_windows && self.panel_wanted && !self.state.showing.grid.is_open() {
            if self.ui.split.start_child().is_none() {
                self.ui.split.set_start_child(Some(&self.ui.tabs));
                self.ui.split.set_position(PANEL_WIDTH);
            }
        } else if self.ui.split.start_child().is_some() {
            self.ui.split.set_start_child(None::<&gtk4::Widget>);
        }
        // Table 158's `/Direction` `N` gives the files the page's half as well, and only while they
        // are on the screen: put away with `o` or by full screen they leave the page, because a
        // window of neither shows nothing at all. Taken out and not hidden, for the reason above
        // (ADR 9772).
        if self.files_take_the_window && self.ui.split.start_child().is_some() {
            if self.ui.split.end_child().is_some() {
                self.ui.split.set_end_child(None::<&gtk4::Widget>);
            }
        } else if self.ui.split.end_child().is_none() {
            let page_area = self.ui.message.around.clone();
            self.ui.split.set_end_child(Some(&page_area));
            self.ui.split.set_position(PANEL_WIDTH);
        }
        self.lay_out_the_pages();
        self.show_the_tabs();
        // **A layout asked for from outside the allocation**, because the first caller is inside
        // one: page one opens from `resized`, which is `GtkDrawingArea::resize`, and a widget
        // hidden while GTK is allocating is not laid out again until something else asks for a
        // frame. Under Table 29's `FullScreen` that left the page area its pre-full-screen size
        // until the first key press, so the first transition's faces were rasterised at that size
        // and the page jumped as the resize finally landed (ADR 1316).
        let window = self.ui.window.clone();
        glib::idle_add_local_once(move || window.queue_resize());
        if self.state.presenting.full_screen() {
            self.ui.window.set_decorated(false);
            self.ui.window.fullscreen();
        } else {
            self.ui.window.unfullscreen();
            self.ui.window.set_decorated(true);
        }
    }

    /// The third-party notices this binary is obliged to carry, in a window of their own.
    ///
    /// **A licence obligation with a surface**: `pdf-font` compiles the standard 14 font programs
    /// into every binary in this tree, and both of their licences require a binary distribution to
    /// reproduce their notices. The text is [`viewer_host::NOTICE`], shared with the other two
    /// hosts because a notice that differs between two binaries of one program is two claims about
    /// one obligation.
    ///
    /// Set in a monospace font and **not re-wrapped**: a BSD licence's paragraphs and a font
    /// list's columns are laid out by the file's own line breaks, and re-flowing text this program
    /// is obliged to reproduce would be editing it.
    pub(super) fn show_notices(&self) {
        let text = gtk4::TextView::new();
        text.set_editable(false);
        text.set_cursor_visible(false);
        text.set_monospace(true);
        text.set_left_margin(12);
        text.set_right_margin(12);
        text.set_top_margin(12);
        text.set_bottom_margin(12);
        text.buffer().set_text(viewer_host::NOTICE);
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_child(Some(&text));
        let window = gtk4::Window::builder()
            .title("Third-Party Notices")
            .transient_for(&self.ui.window)
            .modal(true)
            .default_width(760)
            .default_height(620)
            .child(&scroller)
            .build();
        window.present();
    }

    /// Where the page area's top-left corner sits in the window, in device pixels.
    ///
    /// The one place AT-SPI and this window agree on: GTK 4 reports its own widgets in the
    /// window's coordinates and in no others, and the document's nodes are the viewport's until the
    /// bridge is told this (ADR 1516). `(0, 0)` for a page area that is not in a window yet.
    pub(crate) fn viewport_origin(&self) -> (f32, f32) {
        let page = &self.ui.fixed;
        let Some((x, y)) = page
            .root()
            .and_then(|root| page.translate_coordinates(&root, 0.0, 0.0))
        else {
            return (0.0, 0.0);
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a widget's place in its window, in device pixels; f32 is exact to 2^24 and \
                      no window is that large"
        )]
        (x as f32, y as f32)
    }
}

/// What to call the document in a title bar: its file name, or the whole path where it has none.
/// What this window says to a document asking for Table 147's `/CenterWindow`.
///
/// GTK 4 removed the call that placed a top-level window, and on Wayland no client places its own
/// window at all; the position is the platform's. A departure the toolkit made rather than one this
/// program decided, and said once when the document opens rather than dropped (ADR 1429).
pub(super) const NO_POSITION_TO_SET: &str = "this document asks for its window in the centre of \
     the screen (§12.2's /CenterWindow), and this system lets no program place its own window, so \
     it stays where the platform put it";

pub(super) fn named(path: &Path) -> String {
    viewer_host::documents::label(path)
}

/// Device pixels as the logical ones GTK lays out in.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a widget extent inside a window is far inside i32's range, and this is the size \
              request GTK itself takes as an i32"
)]
pub(crate) fn logical(device: f64, scale: f64) -> i32 {
    (device / scale).round().max(1.0) as i32
}

/// Device pixels per logical pixel, as the compositor will show this widget's surface (ADR 2250).
///
/// GTK 4.12's `GdkSurface:scale` is the fractional scale a compositor states through
/// `wp_fractional_scale_v1`, and `gtk_widget_get_scale_factor` is that scale rounded *up* to a
/// whole number: a page rastered at the whole number is resampled by GSK on its way to an output
/// at 1.6, which is a blur by construction. The property is read by its name rather than through
/// the `v4_12` binding, so the feature floor stays `v4_10` (`Cargo.toml`): a GTK older than 4.12
/// has no such property, and its whole factor is then the scale its surface is drawn at.
pub(crate) fn surface_scale(widget: &impl IsA<gtk4::Widget>) -> f64 {
    let whole = f64::from(widget.scale_factor().max(1));
    let Some(surface) = widget.native().and_then(|native| native.surface()) else {
        return whole;
    };
    let stated = surface
        .find_property("scale")
        .filter(|spec| spec.value_type() == f64::static_type())
        .and_then(|_| surface.property_value("scale").get::<f64>().ok());
    match stated {
        Some(scale) if scale.is_finite() && scale > 0.0 => scale,
        _ => whole,
    }
}

/// A logical extent in device pixels at `scale`, rounded to the nearest whole pixel; `None` for a
/// negative or unrepresentable extent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is checked to be finite, non-negative and inside u32's range first"
)]
pub(super) fn device(logical: i32, scale: f64) -> Option<u32> {
    let device = (f64::from(logical) * scale).round();
    (device.is_finite() && device >= 0.0 && device <= f64::from(u32::MAX)).then_some(device as u32)
}

/// Where `widget`'s top-left corner falls on its surface, in the surface's logical units.
///
/// GTK positions widgets in logical units, so at a fractional scale a widget can begin part-way
/// through a device pixel — 381 logical pixels are 609.6 at 1.6 (ADR 2250). A widget not yet in a
/// window has no surface to fall on, and is taken to begin at its corner, which is where a whole
/// scale always puts a device pixel.
pub(super) fn on_the_surface(widget: &impl IsA<gtk4::Widget>) -> (f64, f64) {
    let Some(native) = widget.native() else {
        return (0.0, 0.0);
    };
    let Some(at) = widget.compute_point(&native, &gtk4::graphene::Point::new(0.0, 0.0)) else {
        return (0.0, 0.0);
    };
    let (x, y) = native.surface_transform();
    (f64::from(at.x()) + x, f64::from(at.y()) + y)
}

/// The device pixels a widget of this logical size covers whole on its surface: from the first
/// pixel at or after its top-left edge to the last before its bottom-right edge, so that a page
/// area from 476.25 to 1250 is 773 pixels and not 774 (ADR 2250). GSK clips the area to those
/// pixels, and a texture this size put at that first pixel (`stand_in::place`) fills them.
pub(super) fn device_extent(
    widget: &impl IsA<gtk4::Widget>,
    width: i32,
    height: i32,
    scale: f64,
) -> Option<(u32, u32)> {
    let (x, y) = on_the_surface(widget);
    let across = |start: f64, length: i32| {
        let pixels = ((start + f64::from(length)) * scale).floor() - (start * scale).ceil();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the value is checked to be finite, non-negative and inside u32's range first"
        )]
        (pixels.is_finite() && pixels >= 0.0 && pixels <= f64::from(u32::MAX))
            .then_some(pixels as u32)
    };
    Some((across(x, width)?, across(y, height)?))
}

/// Paints [`pdf_render::SURROUND`] behind the pages, so that a reader can see a page's edge.
///
/// **This is not §11.4.7's 𝑊 and must never be confused with it.** The page's own colour is the
/// standard's, is white, and is imposed by `render-cpu` inside the page's boundary; what lies
/// *outside* every page is not any clause's subject and is this program's documented choice —
/// `pdf_render::medium` has both readings. The colour is taken from there rather than restated
/// here so that all three hosts and all three rasterisers say one thing.
///
/// **Why a native host does not simply take the toolkit's window background.** It sounds like the
/// native answer and it is not one: GTK's default background under Adwaita is within a few levels
/// of white, so a continuous column drew white paper on almost-white ground and the gap between two
/// pages was as good as invisible — measured on the screen, not assumed. The toolkit has no notion
/// of "the surface a document is laid on", so there is no platform value to inherit; picking one is
/// the application's job either way, and picking the same one in all three hosts is `doc/todo/30`'s
/// standing decision that the hosts stay level.
///
/// A failure to load the rule is reported and nothing else: a window whose ground is the
/// toolkit's default still shows every page, so refusing to open would be a worse answer than
/// the faint boundary this exists to sharpen.
fn surround(widget: &impl IsA<gtk4::Widget>) {
    /// The class the rule below names, and the only widget that carries it.
    const CLASS: &str = "pdf-page-surround";
    let level = |component: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a colour component in 0..=1 scaled by 255"
        )]
        {
            (component.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        }
    };
    let colour = pdf_render::SURROUND;
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        ".{CLASS} {{ background-color: rgb({}, {}, {}); }}\n\
         .page-sheet {{ background-color: alpha(currentColor, 0.08); }}\n\
         gridview > child box.{} {{ margin: 0; border-spacing: 2px; }}\n\
         .page-drop, .page-many {{ box-shadow: 0 0 0 1px @theme_selected_fg_color; }}\n\
         .page-drop {{ background-color: @theme_selected_bg_color; border-radius: 2px; }}\n\
         .page-many {{ background-color: @theme_selected_bg_color; color: @theme_selected_fg_color; \
         border-radius: 9px; padding: 1px 7px; font-weight: bold; }}",
        level(colour.r),
        level(colour.g),
        level(colour.b),
        crate::pages::ROW,
    ));
    let Some(display) = gtk4::gdk::Display::default() else {
        viewer_host::say!(
            "note: no display to style the page's surround on; it stays the toolkit's"
        );
        return;
    };
    gtk4::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    widget.as_ref().add_css_class(CLASS);
}

/// Everything the window is made of, and the callbacks that reach the host from it.
#[expect(
    clippy::too_many_lines,
    reason = "one window, built once: the widgets, the strip of open documents, the eight panels \
              and the signals that reach the host. Splitting it would put half a window's \
              construction in another function and lose the one property it has — that a reader \
              can see the whole widget tree in one place"
)]
pub(super) fn build_window(
    app: &gtk4::Application,
    path: &Path,
    me: &Weak<RefCell<Host>>,
    chrome_state: &Rc<RefCell<Chrome>>,
    size: Option<(u32, u32)>,
) -> Ui {
    let window = gtk4::ApplicationWindow::new(app);
    // The person's own size where they left one (ADR 11240), which GTK itself holds to the screen.
    let (width, height) = size.unwrap_or(super::DELIVERED.window_size); // not a repair: none kept.
    window.set_default_size(width.cast_signed(), height.cast_signed());
    window.set_title(Some(&named(path)));
    super::sounds::end_on_close(&window, me);
    super::pressed_at::watch(&window);
    // Whether a screen reader is told this is the window a person is in (ADR 1565). On the idle
    // queue for `connect_search_mode_enabled_notify`'s reason below: GTK raises the notification
    // from inside calls that can be holding the host borrowed.
    let listener = me.clone();
    window.connect_is_active_notify(move |window| {
        let active = window.is_active();
        let listener = listener.clone();
        glib::idle_add_local_once(move || {
            with(&listener, |host| {
                if !active {
                    host.let_go_of_what_was_signed();
                }
                host.window_focused(active);
            });
        });
    });

    let (fixed, popups, chrome, overlay) = page_area(chrome_state);

    // One notebook page per `viewer_host::Tab`, in that list's own order and with that list's own
    // wording — so a panel added there has its page here without a line changing.
    let (tabs, slots) = panel_notebook(Tab::ALL);
    super::panels::fill_once_seen(&slots, me);
    super::comments::read_while_seen(&slots, me);
    super::finds::fill_once_seen(&slots, me);
    tabs.set_size_request(PANEL_WIDTH - 20, -1);

    let split = gtk4::Paned::new(gtk4::Orientation::Horizontal);
    // No start child yet: the panel goes in once the document names one to open on (ADR 5333).
    // The strip that says who signed stands beside the page, and the line above both (ADR 11427).
    let strip = super::signature_strip::StripWidgets::new();
    let beside = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    beside.append(&overlay);
    beside.append(&strip.all);
    let message = super::message_line::Place::new(&beside);
    split.set_end_child(Some(&message.around));
    split.set_position(PANEL_WIDTH);
    split.set_resize_start_child(false);

    let status = super::tools::sentence();
    let tools = ToolWidgets::new();

    let (find, find_entry, find_beside) = find_bar();

    let foot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    foot.append(&tools.foot_start);
    foot.append(&status);
    foot.append(&tools.foot_end);
    // A foot that asks for no width itself makes no window wider: what there is no room for is hidden
    // (`ToolWidgets::fit_the_foot`).
    let foot = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::External)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .child(&foot)
        .build();
    let loading = gtk4::ProgressBar::new();
    let status_bar = status_bar(&foot, &loading);

    let documents = gtk4::Notebook::new();
    documents.set_scrollable(true);
    documents.set_show_border(false);
    // One document, so no strip: a window that opened one file is the window it was.
    documents.set_show_tabs(false);
    let first = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    first.append(&split);
    documents.append_page(&first, Some(&gtk4::Label::new(Some(&named(path)))));

    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&tools.ribbon.room);
    column.append(&find);
    // Over the top of the page's area, which gives it a row of its own when the page next moves (ADR 11296).
    message.around.add_overlay(&tools.bar);
    // The open tab of a folded ribbon stands over the page (ADR 11188).
    let under_the_tabs = gtk4::Overlay::new();
    under_the_tabs.set_child(Some(&documents));
    under_the_tabs.add_overlay(&tools.ribbon.over_the_page);
    column.append(&under_the_tabs);
    column.append(&status_bar);
    documents.set_vexpand(true);
    split.set_vexpand(true);
    window.set_child(Some(&column));
    // The key table's commands, by name, at the end of the bar where GNOME's programs have them: a
    // command reached only by a key a person must already know is one most never find, and a layout
    // that writes another script reached none (review 2392-Q10, ADR 4140).
    // Without their menus until page one is on the screen (ADR 8632); a pointer that reaches the
    // header first furnishes them then.
    let commands = CommandMenus::new();
    let levels = levels_button(me);
    let bar = header(&tools, &levels, &commands);
    let reached = gtk4::EventControllerMotion::new();
    let listener = me.clone();
    reached.connect_enter(move |_, _, _| {
        with(&listener, Host::furnish_the_command_menus);
    });
    bar.add_controller(reached);
    window.set_titlebar(Some(&bar));

    // Three signals, and each is a different question a find bar answers. Typing changes what is
    // highlighted *on this page*, which is a query and costs nothing; activating asks the core for
    // the next occurrence anywhere; and `GtkSearchEntry`'s own next/previous — Ctrl+G and
    // Ctrl+Shift+G — are the same command in each direction.
    let listener = me.clone();
    find_entry.connect_search_changed(move |entry| {
        let typed = entry.text().to_string();
        with(&listener, |host| host.retype(typed));
    });
    let listener = me.clone();
    find_entry.connect_activate(move |_| {
        with(&listener, |host| host.find_what_stands(false));
    });
    // Shift with Enter is the previous occurrence, as it is in the other two windows' find bars
    // (ADR 1453). Taken in the capture phase because `GtkSearchEntry` activates on either.
    let shifted = gtk4::EventControllerKey::new();
    shifted.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    shifted.connect_key_pressed(move |_, key, _, held| {
        let enter = matches!(key, gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter);
        if !enter || !held.contains(gtk4::gdk::ModifierType::SHIFT_MASK) {
            return glib::Propagation::Proceed;
        }
        with(&listener, |host| host.find_what_stands(true));
        glib::Propagation::Stop
    });
    find_entry.add_controller(shifted);
    let listener = me.clone();
    find_entry.connect_next_match(move |_| {
        with(&listener, |host| host.find_what_stands(false));
    });
    let listener = me.clone();
    find_entry.connect_previous_match(move |_| {
        with(&listener, |host| host.find_what_stands(true));
    });
    find_beside.listen(&find, me);
    let listener = me.clone();
    find.connect_search_mode_enabled_notify(move |bar| {
        // **On the idle queue, not here.** This signal fires *synchronously* from
        // `set_search_mode`, which `Host::key` calls while it is holding the host's `RefCell` —
        // so calling in would find it borrowed and `with` would print "the host was busy and an
        // action was dropped", which is what the first run under `Xvfb` printed. Deferring lets
        // the key handler unwind first, and is the same move `viewer-qt` makes with
        // `QTimer::singleShot` for `QDialog::exec`.
        if bar.is_search_mode() {
            return;
        }
        let listener = listener.clone();
        glib::idle_add_local_once(move || with(&listener, Host::find_bar_closed));
    });

    // A person's click on a tab, told apart from this host's own `set_current_page` by the flag
    // the host sets around it — and deferred to the idle queue for the find bar's reason, because
    // the signal is emitted synchronously from inside a call this host makes while borrowed.
    let listener = me.clone();
    documents.connect_switch_page(move |_, _, index| {
        let listener = listener.clone();
        glib::idle_add_local_once(move || {
            with(&listener, |host| host.tab_chosen(index as usize));
        });
    });

    let probe = ZoomProbe::new();
    watch_zoom_paints(&fixed, &probe);
    listen(&window, &overlay, &chrome, &documents, me, &probe);
    listen_for_the_tools(&window, &documents, me);
    listen_at_the_edge(&split, me);
    super::presentation::watch_visibility(&window, me);

    window.present();
    // The page has the keyboard as the window opens, for `Host::page_takes_the_keyboard`'s reason:
    // otherwise GTK gives it to the first panel row, which takes Home and End (ADR 1453).
    GtkWindowExt::set_focus(&window, Some(&overlay));

    Ui {
        probe,
        window,
        fixed,
        popups,
        pictures: Vec::new(),
        textures: crate::page::Textures::default(),
        chrome,
        slots,
        tabs,
        documents,
        split,
        page_area: overlay,
        beside,
        strip,
        message,
        tools,
        commands,
        levels,
        settings: Vec::new(),
        smaller: None,
        status_bar,
        status,
        loading,
        find,
        find_entry,
        find_beside,
    }
}

/// The keys the tools take before the page or a field has them, and the press on the page that puts a
/// tab over it away.
fn listen_for_the_tools(
    window: &gtk4::ApplicationWindow,
    documents: &gtk4::Notebook,
    me: &Weak<RefCell<Host>>,
) {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    keys.connect_key_pressed(move |_, key, keycode, held| {
        let mut taken = false;
        with(&listener, |host| {
            taken = host.tool_key(key, keycode, held);
        });
        if taken {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    let listener = me.clone();
    keys.connect_key_released(move |_, key, _, _| {
        if matches!(key, gtk4::gdk::Key::Alt_L | gtk4::gdk::Key::Alt_R) {
            with(&listener, |host| {
                host.press_the_ribbon(viewer_host::ribbon::Press::AltReleased);
            });
        }
        with(&listener, Host::let_go_of_what_was_signed);
    });
    window.add_controller(keys);
    let press = gtk4::GestureClick::new();
    press.set_propagation_phase(gtk4::PropagationPhase::Capture);
    press.set_button(0);
    let listener = me.clone();
    press.connect_pressed(move |_, _, _, _| {
        with(&listener, |host| {
            viewer_host::ribbon::put_away(&mut host.state);
        });
    });
    documents.add_controller(press);
}

/// A double click on the edge between the side panel and the page gives the list of pages the page's place
/// (ADR 11748).
fn listen_at_the_edge(split: &gtk4::Paned, me: &Weak<RefCell<Host>>) {
    let press = gtk4::GestureClick::new();
    press.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    press.connect_pressed(move |press, times, across, _| {
        let Some(split) = press.widget().and_downcast::<gtk4::Paned>() else {
            return;
        };
        let near = (across - f64::from(split.position())).abs()
            <= f64::from(viewer_host::page_grid::AT_THE_EDGE);
        if times == 2 && near && split.start_child().is_some() && split.end_child().is_some() {
            let listener = listener.clone();
            // Once the splitter has done with the press itself.
            glib::idle_add_local_once(move || {
                with(&listener, |host| viewer_host::page_grid::give(host, true));
            });
        }
    });
    split.add_controller(press);
}

/// The four widgets the page is drawn in, and the order they are stacked in.
///
/// Its own function because it is one decision — *what is over what* — and stating it beside the
/// notebook, the header bar and the status bar buried it. Bottom to top: the page's own pictures
/// and §12.7's controls, §12.5.6.14's windows, and the layer the selection and §12.5.1's ring are
/// drawn on.
fn page_area(
    chrome_state: &Rc<RefCell<Chrome>>,
) -> (gtk4::Fixed, gtk4::Fixed, gtk4::DrawingArea, gtk4::Overlay) {
    let fixed = gtk4::Fixed::new();
    fixed.set_overflow(gtk4::Overflow::Hidden);
    surround(&fixed);

    let chrome = chrome_layer(chrome_state);

    // §12.5.6.14's windows go in a layer of their own, and **not** in the `GtkFixed` the page and
    // the form controls are in. A `GtkFixed` measures the union of its children, so a popup whose
    // `/Rect` the document put *beside* the page — which is where every one of `issue14438.pdf`'s
    // six is — asks the `GtkPaned` for more room, which widens the viewport, which moves the
    // window further out, which asks for more room again: measured, the page area walked from 509
    // to 1229 device pixels in nine frames before the geometric series ran out. An overlay child
    // is not measured by `GtkOverlay` unless `set_measure_overlay` says so, and it is allocated
    // the overlay's own size, so a window outside the viewport is clipped instead of moving it.
    let popups = gtk4::Fixed::new();
    popups.set_can_target(false);
    popups.set_overflow(gtk4::Overflow::Hidden);

    // **The page's `GtkFixed` is an overlay child as well, over a ground that is measured in its
    // place**, for the popups' reason and for Table 147's `/FitWindow`: a `GtkFixed` measures the
    // union of its children, so a page centred in a tall viewport makes the viewport's *natural*
    // height its own offset plus its height, and GTK 4 will not size a window below its natural
    // size — a window asked to fit a page 812 pixels tall stopped at 915, and every retry halved
    // the gap rather than closing it. The ground expands and states no size of its own, so the
    // window's size is the window's (ADR 1429). The fixed is still allocated the whole overlay, so
    // its surround and its children are where they were.
    let ground = gtk4::DrawingArea::new();
    ground.set_can_target(false);
    ground.set_hexpand(true);
    ground.set_vexpand(true);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&ground));
    overlay.add_overlay(&fixed);
    // Under the chrome layer: a selection, a match and §12.5.1's ring are marks *on the page*, and
    // a window that hid them would be furniture eating the document. The window is opaque either
    // way, so what this decides is only what happens where the two meet.
    overlay.add_overlay(&popups);
    overlay.add_overlay(&chrome);
    overlay.set_overflow(gtk4::Overflow::Hidden);
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    // Focusable so that a press on the page can give it the keyboard: the key table listens on
    // the window, and only a focused widget that does not bind the key lets it reach there
    // (`Host::page_takes_the_keyboard`, ADR 1453).
    overlay.set_focusable(true);

    (fixed, popups, chrome, overlay)
}

/// The button for the levels, which stands where a document has the menus hidden.
fn levels_button(me: &Weak<RefCell<Host>>) -> gtk4::Button {
    use viewer_host::settings_dialogue::Which;
    let button = gtk4::Button::with_label(Which::ThisDocument.title());
    button.set_visible(false);
    let listener = me.clone();
    button.connect_clicked(move |_| {
        with(&listener, |host| {
            host.put_up_the_settings(Which::ThisDocument, 0);
        });
    });
    button
}

/// The title bar, with the room of the tools at its two ends.
///
/// §12.2's `/HideToolbar` and Table 29's "window controls" name different things and GTK4 puts both
/// in one widget: a document asking for no tool bar loses the tools and keeps its way out of the
/// window.
///
/// `commands` stand at its end, the program's menu outermost, and the reader's `levels` before them.
fn header(tools: &ToolWidgets, levels: &gtk4::Button, commands: &CommandMenus) -> gtk4::HeaderBar {
    let bar = gtk4::HeaderBar::new();
    bar.pack_start(&tools.start);
    bar.pack_end(&commands.program);
    bar.pack_end(&commands.document);
    bar.pack_end(levels);
    bar.pack_end(&tools.end);
    bar
}

/// The layer the chrome is drawn in, over the page, drawn from `state` — this window's and the
/// confined window's alike (ADR 5069).
pub(crate) fn chrome_layer(state: &Rc<RefCell<Chrome>>) -> gtk4::DrawingArea {
    let chrome = gtk4::DrawingArea::new();
    // The chrome layer is over the page and over the controls, so it must not take a click that
    // belongs to either: this is what makes a `GtkEntry` under it still receive the keyboard.
    chrome.set_can_target(false);
    chrome.set_hexpand(true);
    chrome.set_vexpand(true);
    let state = Rc::clone(state);
    chrome.set_draw_func(move |area, cr, _, _| {
        if let Err(error) = draw_chrome(area, cr, &state.borrow()) {
            viewer_host::say!("note: cannot draw the chrome: {error}");
        }
    });
    chrome
}

/// `words`, the theme's colour for words, as a mark on the page has it: black where the theme's is light,
/// since paper is not dark because the window is, and white on white marks nothing (ADR 11168).
fn on_paper(words: gtk4::gdk::RGBA) -> gtk4::gdk::RGBA {
    if words.red() + words.green() + words.blue() > 1.5 {
        gtk4::gdk::RGBA::BLACK
    } else {
        words
    }
}

/// The interactive chrome, in the platform's own colour.
///
/// `doc/ui-boundary.md`: "\[e]mitting them as quads and points lets a native host draw selection in
/// **macOS's selection colour, KDE's accent, the Windows highlight brush**". The colour here is
/// [`gtk4::prelude::WidgetExt::color`] — the theme's own foreground at this widget, which follows
/// a light or dark theme without this program knowing which is on. It is deliberately *not* the
/// desktop's accent colour, because GTK 4.22 exposes none to application code: there is no
/// `gtk_widget_get_accent_color`, and `@accent_bg_color` is a CSS name libadwaita defines, which
/// is a dependency this crate did not take. ADR 0244. A dark theme's is a light one, which on the
/// page [`on_paper`] turns dark (ADR 11168).
fn draw_chrome(
    area: &gtk4::DrawingArea,
    cr: &gtk4::cairo::Context,
    chrome: &Chrome,
) -> Result<(), gtk4::cairo::Error> {
    let colour = on_paper(area.color());
    let scale = if chrome.scale > 0.0 {
        chrome.scale
    } else {
        1.0
    };
    if !chrome.highlights.is_empty() {
        // Annex O's rectangle, under both of the others: it says how the document was *opened*,
        // where a match and a selection say what is happening now. Fainter still, for the same
        // reason the matches are fainter than the selection.
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.18,
        );
        for quad in &chrome.highlights {
            trace_quad(cr, *quad, scale);
        }
        cr.fill()?;
    }
    if !chrome.matches.is_empty() {
        // Fainter than the selection and in the same colour, which is this platform's answer to
        // "what does a match look like": GTK exposes no accent colour to application code, so
        // there is nothing else honest to draw it in. The alpha is what distinguishes *a* match
        // from *the* match a person is on.
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.12,
        );
        for quad in &chrome.matches {
            trace_quad(cr, *quad, scale);
        }
        cr.fill()?;
    }
    if !chrome.selection.is_empty() {
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.25,
        );
        for quad in &chrome.selection {
            trace_quad(cr, *quad, scale);
        }
        cr.fill()?;
    }
    if chrome.measuring.len() > 1 {
        // §12.9's path itself. Solid and on top: every other shape here is something the document
        // or a search put on the page, and this is the one a person is drawing.
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.85,
        );
        cr.set_line_width(1.5);
        for (index, point) in chrome.measuring.iter().enumerate() {
            let (x, y) = (f64::from(point[0]) / scale, f64::from(point[1]) / scale);
            if index == 0 {
                cr.move_to(x, y);
            } else {
                cr.line_to(x, y);
            }
        }
        cr.stroke()?;
    }
    for point in &chrome.measuring {
        // Each press, marked, because the path between two of them is a straight line and a
        // person who put a third point down on top of a second would otherwise see nothing.
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.85,
        );
        cr.arc(
            f64::from(point[0]) / scale,
            f64::from(point[1]) / scale,
            MEASURED_POINT,
            0.0,
            std::f64::consts::TAU,
        );
        cr.fill()?;
    }
    if let Some(quad) = chrome.focus {
        // §12.5.1: an annotation with the input focus. What a focus ring looks like is the
        // platform's, which is why this crosses as one quadrilateral and not as pixels.
        cr.set_source_rgba(
            f64::from(colour.red()),
            f64::from(colour.green()),
            f64::from(colour.blue()),
            0.9,
        );
        cr.set_line_width(2.0);
        trace_quad(cr, quad, scale);
        cr.stroke()?;
    }
    if let Some(quad) = chrome.held {
        draw_held(cr, colour, quad, scale)?;
    }
    super::signature_strip::draw_over(area, cr, &chrome.over, chrome.card, scale)?;
    Ok(())
}

/// The held annotation: its outline and a square at each corner, the corners being where a drag
/// resizes it (`viewer_host::annotating::GRIP`). Solid, as the measuring path is, because it is a
/// shape a person is handling (ADR 8389).
fn draw_held(
    cr: &gtk4::cairo::Context,
    colour: gtk4::gdk::RGBA,
    quad: [f32; 8],
    scale: f64,
) -> Result<(), gtk4::cairo::Error> {
    cr.set_source_rgba(
        f64::from(colour.red()),
        f64::from(colour.green()),
        f64::from(colour.blue()),
        0.9,
    );
    cr.set_line_width(1.0);
    trace_quad(cr, quad, scale);
    cr.stroke()?;
    let side = 2.0 * f64::from(viewer_host::annotating::GRIP) / scale;
    for corner in quad.as_chunks::<2>().0 {
        let (x, y) = (f64::from(corner[0]) / scale, f64::from(corner[1]) / scale);
        cr.rectangle(x - side / 2.0, y - side / 2.0, side, side);
    }
    cr.fill()
}

/// One `[x0, y0, … x3, y3]` in device pixels, as a closed path in logical ones.
fn trace_quad(cr: &gtk4::cairo::Context, quad: [f32; 8], scale: f64) {
    cr.move_to(f64::from(quad[0]) / scale, f64::from(quad[1]) / scale);
    cr.line_to(f64::from(quad[2]) / scale, f64::from(quad[3]) / scale);
    cr.line_to(f64::from(quad[4]) / scale, f64::from(quad[5]) / scale);
    cr.line_to(f64::from(quad[6]) / scale, f64::from(quad[7]) / scale);
    cr.close_path();
}

/// How large a mark one of §12.9's traced points gets, in logical pixels.
///
/// A choice, and written down as one: the clause states the arithmetic over a path and not one
/// word about what a person sees while they trace it. Small enough not to cover the thing being
/// measured, large enough to find on a dense page.
const MEASURED_POINT: f64 = 2.5;

/// Opt-in toolkit diagnostics, kept off the ordinary input and frame paths.
pub(super) fn zoom_probe_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("PDFVIEWER_ZOOM_PROBE").is_some())
}

pub(super) fn zoom_probe(message: std::fmt::Arguments<'_>) {
    if zoom_probe_enabled() {
        viewer_host::say!("zoom-probe gtk us={} {message}", glib::monotonic_time());
    }
}

/// Records actual GTK paint cycles only when the toolkit probe was requested.
fn watch_zoom_paints(fixed: &gtk4::Fixed, probe: &Rc<ZoomProbe>) {
    if zoom_probe_enabled() {
        let probe = Rc::clone(probe);
        fixed.connect_realize(move |widget| {
            if let Some(clock) = widget.frame_clock() {
                let weak = widget.downgrade();
                let probe = Rc::clone(&probe);
                clock.connect_after_paint(move |clock| {
                    if let Some(widget) = weak.upgrade() {
                        probe.geometry(&widget);
                        probe.painted(&widget, clock.frame_counter());
                        zoom_probe(format_args!(
                            "fixed allocation logical={}x{} scale={}",
                            widget.width(),
                            widget.height(),
                            widget.scale_factor()
                        ));
                        let mut child = widget.first_child();
                        while let Some(slot) = child {
                            child = slot.next_sibling();
                            if slot.is::<gtk4::Picture>() && slot.is_visible() {
                                zoom_probe(format_args!(
                                    "allocated logical={}x{} bounds={:?}",
                                    slot.width(),
                                    slot.height(),
                                    slot.compute_bounds(&widget)
                                ));
                            }
                        }
                    }
                    zoom_probe(format_args!(
                        "after-paint frame={} frame_us={}",
                        clock.frame_counter(),
                        clock.frame_time()
                    ));
                    // Presentation feedback can arrive after after-paint; retain the previous
                    // frame too. A zero timestamp explicitly means feedback is unavailable.
                    if let Some(previous) = clock.frame_counter().checked_sub(1)
                        && let Some(timing) = clock.timings(previous)
                    {
                        zoom_probe(format_args!(
                            "feedback frame={} complete={} presented_us={}",
                            timing.frame_counter(),
                            timing.is_complete(),
                            timing.presentation_time()
                        ));
                    }
                });
            }
        });
    }
}

/// Probe-only identities and counters, never a second authority for viewport geometry.
#[derive(Debug)]
pub(super) struct ZoomProbe {
    window: u64,
    sequence: Cell<u64>,
    geometry_sequence: Cell<u64>,
    observation: super::observation::State,
}

impl ZoomProbe {
    fn new() -> Rc<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Rc::new(Self {
            window: if zoom_probe_enabled() {
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            } else {
                0
            },
            sequence: Cell::new(0),
            geometry_sequence: Cell::new(0),
            observation: super::observation::State::default(),
        })
    }

    pub(super) fn begin_refresh(&self) -> u64 {
        if self.window == 0 {
            return 0;
        }
        let generation = self.observation.begin();
        self.record("refresh-begin", format_args!("\"generation\":{generation}"));
        generation
    }

    pub(super) fn applied(&self, snapshot: Option<super::observation::Snapshot>) {
        if self.window != 0 {
            self.observation.applied(snapshot);
        }
    }

    pub(super) fn capture(
        &self,
        generation: u64,
        document: u64,
        observation: &super::observation::Observation,
        raster: &pdf_render::Raster,
    ) {
        if self.window == 0 {
            return;
        }
        if let Some(directory) = self.observation.directory() {
            match super::observation::dump(directory, generation, document, observation, raster) {
                Ok(Some(id)) => self.record(
                    "raster-dump",
                    format_args!("\"generation\":{generation},\"capture_id\":{id}"),
                ),
                Ok(None) => {}
                Err(error) => {
                    self.observation.disable_capture();
                    zoom_probe(format_args!("raster dump failed: {error}"));
                }
            }
        }
    }

    fn painted(&self, fixed: &gtk4::Fixed, frame: i64) {
        let snapshot = self.observation.snapshot();
        let Some(snapshot) = snapshot.as_ref() else {
            return;
        };
        let Some(observation) = snapshot.placements.first() else {
            return;
        };
        if !fixed.is_visible() {
            return;
        }
        let mut visible = Vec::new();
        let mut child = fixed.first_child();
        while let Some(slot) = child {
            child = slot.next_sibling();
            if slot.is::<gtk4::Picture>() && slot.is_visible() {
                visible.push(slot);
            }
        }
        if visible.len() != 1 {
            return;
        }
        let Some(bounds) = visible.first().and_then(|slot| slot.compute_bounds(fixed)) else {
            return;
        };
        let Some(content) = fixed.parent() else {
            return;
        };
        let Some(fixed_bounds) = fixed.compute_bounds(&content) else {
            return;
        };
        let source_index = observation
            .source_index
            .map_or_else(|| "null".to_owned(), |index| index.to_string());
        self.record("raster-paint", format_args!(
            "\"generation\":{},\"document\":{},\"page\":{},\"source_index\":{source_index},\"native_completed\":{},\"width\":{},\"height\":{},\"origin_x\":{},\"origin_y\":{},\"extent_width\":{},\"extent_height\":{},\"fixed_x_logical\":{},\"fixed_y_logical\":{},\"bounds_x_logical\":{},\"bounds_y_logical\":{},\"bounds_width_logical\":{},\"bounds_height_logical\":{},\"frame\":{frame}",
            snapshot.generation, snapshot.document, observation.page, observation.native_completed,
            observation.width, observation.height, observation.origin.0, observation.origin.1,
            observation.extent.0, observation.extent.1, fixed_bounds.x(), fixed_bounds.y(), bounds.x(), bounds.y(), bounds.width(), bounds.height()));
    }

    pub(super) fn next(&self) -> u64 {
        if self.window == 0 {
            return 0;
        }
        let sequence = self.sequence.get().saturating_add(1);
        self.sequence.set(sequence);
        sequence
    }

    pub(super) fn record(&self, kind: &str, fields: std::fmt::Arguments<'_>) {
        if self.window != 0 {
            viewer_host::say!(
                "zoom-record {{\"v\":1,\"host\":\"gtk\",\"pid\":{},\"window\":{},\"us\":{},\"kind\":\"{kind}\",{fields}}}",
                std::process::id(),
                self.window,
                glib::monotonic_time(),
            );
        }
    }

    fn geometry(&self, fixed: &gtk4::Fixed) {
        let Some(content) = fixed.parent() else {
            return;
        };
        let Some(root) = fixed.root().map(Cast::upcast::<gtk4::Widget>) else {
            return;
        };
        let sequence = self.geometry_sequence.get().saturating_add(1);
        self.geometry_sequence.set(sequence);
        let bounds = content.compute_bounds(&root);
        let scale = surface_scale(&content);
        let x = bounds.map_or_else(|| "null".to_owned(), |b| b.x().to_string());
        let y = bounds.map_or_else(|| "null".to_owned(), |b| b.y().to_string());
        let dx = bounds.map_or_else(
            || "null".to_owned(),
            |b| (f64::from(b.x()) * scale).to_string(),
        );
        let dy = bounds.map_or_else(
            || "null".to_owned(),
            |b| (f64::from(b.y()) * scale).to_string(),
        );
        let surface_scale = fixed.native().and_then(|n| n.surface()).map_or_else(
            || "null".to_owned(),
            |surface| surface.scale_factor().to_string(),
        );
        let whole_scale = content.scale_factor();
        self.record("geometry", format_args!(
            "\"geometry_sequence\":{sequence},\"backend\":\"{}\",\"client_width_logical\":{},\"client_height_logical\":{},\"content_x_logical\":{x},\"content_y_logical\":{y},\"content_width_logical\":{},\"content_height_logical\":{},\"scale\":{scale},\"whole_scale\":{whole_scale},\"surface_scale\":{surface_scale},\"content_x_device_derived\":{dx},\"content_y_device_derived\":{dy},\"content_width_device_derived\":{},\"content_height_device_derived\":{},\"fixed_width_logical\":{},\"fixed_height_logical\":{}",
            fixed.display().type_().name(), root.width(), root.height(), content.width(), content.height(),
            f64::from(content.width()) * scale, f64::from(content.height()) * scale, fixed.width(), fixed.height(),
        ));
    }
}

/// A notebook down the side with one empty page per panel of `tabs`, in that order and with
/// [`Tab::label`]'s wording, and the slot each panel's widget goes in — the in-process window's
/// six and the confined window's four (ADR 5189).
pub(crate) fn panel_notebook(tabs: &[Tab]) -> (gtk4::Notebook, Vec<gtk4::Box>) {
    let notebook = gtk4::Notebook::new();
    // **Down the side rather than across the top**, and the screen is what decided it: seven labels
    // do not fit across a sidebar, and a `GtkNotebook` that cannot fit its tabs puts the rest
    // behind scroll arrows — so most of `viewer_host::Tab`'s panels were reachable only by
    // pressing an arrow nobody would look for. A vertical strip holds them all at any width this
    // panel would sensibly have. `set_scrollable` stays on regardless, because a theme with a
    // taller font is nobody's to predict.
    notebook.set_tab_pos(gtk4::PositionType::Left);
    notebook.set_scrollable(true);
    let slots = tabs
        .iter()
        .map(|tab| {
            let slot = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            notebook.append_page(&slot, Some(&gtk4::Label::new(Some(tab.label()))));
            slot
        })
        .collect();
    (notebook, slots)
}
/// The line at the window's foot: a rule, what the window last said, and the bar of a page being read
/// or drawn, hidden until there is one.
///
/// The rule and the label are in one box, because §12.2's `/HideWindowUI` names "scroll bars and
/// navigation controls" as one thing to hide and a rule that left a hairline behind would be obeying
/// half of it.
///
/// **The bar lies over the label's foot and takes no room of its own.** A bar under the label makes the
/// page area shorter as it appears; the page is then asked for at another size, the draw the bar was
/// about is given up, the bar goes, and the page area is as tall as before — for ever, so that a page
/// the processor draws for longer than `viewer_host::drawing::GLIMPSE_AFTER` never arrived (ADR 11123).
fn status_bar(foot: &impl IsA<gtk4::Widget>, loading: &gtk4::ProgressBar) -> gtk4::Box {
    loading.set_margin_start(6);
    loading.set_margin_end(6);
    loading.set_valign(gtk4::Align::End);
    // The foot's buttons stay under the pointer while the bar is up.
    loading.set_can_target(false);
    loading.set_visible(false);
    let line = gtk4::Overlay::new();
    line.set_child(Some(foot));
    line.add_overlay(loading);
    let bar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    bar.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
    bar.append(&line);
    bar
}

#[cfg(test)]
mod tests {
    use gtk4::prelude::*;

    /// The bar of a page still being drawn leaves the page area its size (ADR 11123): one that
    /// changed it asked for the page again, which gave up the draw the bar was about.
    #[gtk4::test]
    fn the_loading_bar_takes_no_room_from_the_page() {
        let status = gtk4::Label::new(Some("found on page 1"));
        let loading = gtk4::ProgressBar::new();
        let bar = super::status_bar(&status, &loading);
        let (without, ..) = bar.measure(gtk4::Orientation::Vertical, -1);
        assert!(without > 0, "the line has a height");
        loading.set_visible(true);
        loading.set_fraction(0.5);
        let (with, ..) = bar.measure(gtk4::Orientation::Vertical, -1);
        assert_eq!(with, without, "the line grows as the bar appears");
    }
}
