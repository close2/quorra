//! The line above the page (ADRs 10759, 11213): a banner for what stands, a toast for what was done,
//! and the list of *Notices*. What they say is `viewer_host::message_line`'s.
//!
//! GNOME's banner and toast are libadwaita's, which this window does not take in; both are drawn here
//! with GTK's own widgets and colours. The toast stands in the line's place and not over the page.
//!
//! Until there is something to say there is [`Place`] alone: an overlay round the page's area, with
//! nothing in it.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Weak;
use std::time::Instant;
use viewer_host::native_window::NativeWindow as _;

use gtk4::prelude::*;
use gtk4::{gdk, glib, pango};
use viewer_core::Command;
use viewer_host::message_line::kept::{Notice, so_far};
use viewer_host::message_line::room::Change;
use viewer_host::message_line::{Act, ActDoes, Kind, Message};
use viewer_host::picture::PictureSize;

use super::{Host, tools, with};

/// How tall the line is taken to be before one was laid out, in logical pixels: two lines of words with
/// their edges, which the theme's own sizes move by little.
const FORESEEN: i32 = 44;

/// The narrowest page's area in which the line shows its buttons; in a narrower one they stand in the
/// list the last button opens.
const ROOM_FOR_BUTTONS: i32 = 620;

/// The narrowest page's area in which a question has its buttons beside its words. In a narrower one they
/// stand beneath: beside them the words would have a column of a few letters, and a person has to know
/// what they answer.
const ROOM_BESIDE_A_QUESTION: i32 = 900;

/// The most lines the words of a line take. The longest there is needs four beside its buttons at
/// [`ROOM_FOR_BUTTONS`]; what is cut after these, a name of a hundred letters, is whole in *Notices*.
const MOST_LINES: i32 = 5;

const STYLE: &str = "\
    .quorra-message { background-color: @theme_bg_color; color: @theme_fg_color; \
      min-height: 43px; padding: 0 6px 0 12px; border-bottom: 1px solid alpha(currentColor, 0.25); }\
    .quorra-message.quorra-warns { background-image: \
      linear-gradient(alpha(#e5a50a, 0.22), alpha(#e5a50a, 0.22)); }\
    .quorra-message.quorra-asks { background-image: \
      linear-gradient(alpha(#3584e4, 0.18), alpha(#3584e4, 0.18)); }\
    .quorra-message.quorra-in-two { padding-top: 4px; padding-bottom: 6px; }\
    .quorra-toasted { background-color: @theme_bg_color; min-height: 44px; }\
    .quorra-toast { background-color: #303030; color: white; border-radius: 18px; \
      padding: 0 6px 0 14px; margin: 4px; }\
    .quorra-toast button { color: white; background: transparent; border-color: #808080; \
    box-shadow: none; text-shadow: none; }\
    .quorra-toast button:hover, .quorra-toast button:checked { background-color: #505050; }";

/// How much room the page's area has for a line, which says where its buttons stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
    /// Beside the words, whatever it says.
    Wide,
    /// Beside the words, and beneath those of a question.
    Less,
    /// Beneath a question, and in the list the last button opens for everything else.
    Narrow,
}

impl Room {
    /// The room in `width` logical pixels.
    const fn of(width: i32) -> Self {
        if width >= ROOM_BESIDE_A_QUESTION {
            Self::Wide
        } else if width >= ROOM_FOR_BUTTONS {
            Self::Less
        } else {
            Self::Narrow
        }
    }
}

/// Where the line stands, and what stands there.
#[derive(Debug)]
pub(super) struct Place {
    /// Round the page's area, which gives the line a row by a margin at its top.
    pub(super) around: gtk4::Overlay,
    /// The line, while one is shown.
    line: Option<gtk4::Box>,
    /// What [`viewer_host::message_line::Messages::changes`] was, of which document and in what width,
    /// when the line was made.
    made_of: Option<(u64, viewer_core::DocumentId, Room, bool)>,
    /// How far the page is scrolled on once its area has its new height, in device pixels.
    scrolls: Option<i32>,
    /// The clock that looks at the line next.
    clock: Option<glib::SourceId>,
    /// Whether the style sheet is on the display.
    styled: bool,
}

impl Place {
    /// The place of the line over `page`, empty.
    pub(super) fn new(page: &gtk4::Box) -> Self {
        let around = gtk4::Overlay::new();
        around.set_child(Some(page));
        Self {
            around,
            line: None,
            made_of: None,
            scrolls: None,
            clock: None,
            styled: false,
        }
    }

    /// The line, while one is shown.
    pub(super) fn line(&self) -> Option<&gtk4::Box> {
        self.line.as_ref()
    }

    /// Whether the line's colours were made.
    #[cfg(test)]
    pub(super) fn is_dressed(&self) -> bool {
        self.styled
    }

    /// How tall the line is in logical pixels, or will be taken to be.
    fn height(&self) -> i32 {
        self.line
            .as_ref()
            .map_or(FORESEEN, |line| line.height().max(FORESEEN))
    }
}

/// `sentence` as a label that takes the lines it needs, up to [`MOST_LINES`], with the whole of it as its
/// tip.
fn words(sentence: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(sentence));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_lines(MOST_LINES);
    label.set_ellipsize(pango::EllipsizeMode::End);
    label.set_natural_wrap_mode(gtk4::NaturalWrapMode::None);
    label.set_tooltip_text(Some(sentence));
    label
}

/// A flat button that says `label`.
fn button(label: &str) -> gtk4::Button {
    let button = gtk4::Button::with_label(label);
    button.set_valign(gtk4::Align::Center);
    button
}

/// A row for `message`: its picture, its sentence, and its buttons where `buttons` are shown.
///
/// `role` is what a reader of the screen takes it for: an alert is read aloud when it comes, and a line
/// in the list is not.
fn row(
    me: &Weak<RefCell<Host>>,
    message: &Message,
    buttons: bool,
    role: gtk4::AccessibleRole,
) -> gtk4::Box {
    let row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .accessible_role(role)
        .build();
    if let Some(picture) = tools::picture(message.saying.kind.picture(), PictureSize::Row) {
        row.append(&picture);
    }
    let label = words(&message.saying.sentence);
    label.set_hexpand(true);
    row.append(&label);
    if buttons {
        for act in message.acts() {
            row.append(&act_button(me, act, &message.saying.sentence));
        }
    }
    row
}

/// The button of `act`, on the line that says `sentence`.
fn act_button(me: &Weak<RefCell<Host>>, act: Act, sentence: &str) -> gtk4::Button {
    let button = button(act.label);
    let me = me.clone();
    let sentence = sentence.to_owned();
    button.connect_clicked(move |button| {
        let sentence = sentence.clone();
        let list = button.ancestor(gtk4::Popover::static_type());
        if let Some(list) = list.and_downcast::<gtk4::Popover>() {
            list.popdown();
        }
        let me = me.clone();
        // From the loop: what it does may take this very button away.
        glib::idle_add_local_once(move || {
            with(&me, |host| {
                host.do_what_the_line_offers(act.does, &sentence);
            });
        });
    });
    button
}

/// *Hide It*.
fn hide_button(me: &Weak<RefCell<Host>>, number: u64) -> gtk4::Button {
    let hide = gtk4::Button::new();
    hide.set_child(tools::picture("Hide It", PictureSize::Menu).as_ref());
    hide.set_has_frame(false);
    hide.set_valign(gtk4::Align::Center);
    hide.set_tooltip_text(Some("Hide It"));
    hide.update_property(&[gtk4::accessible::Property::Label("Hide It")]);
    let me = me.clone();
    hide.connect_clicked(move |_| {
        let me = me.clone();
        glib::idle_add_local_once(move || with(&me, |host| host.hide_the_line(number)));
    });
    hide
}

impl Host {
    /// Shows the line that stands now, where another stands than was shown.
    pub(super) fn show_the_line(&mut self) {
        let document = self.state.documents.focused();
        let room = Room::of(self.ui.message.around.width());
        let shown = !self.state.presenting.full_screen();
        let made_of = (self.state.messages.changes(), document, room, shown);
        if self.ui.message.made_of == Some(made_of) {
            return;
        }
        self.ui.message.made_of = Some(made_of);
        let had_the_keyboard = self.ui.message.line.take().is_some_and(|line| {
            let focused = GtkWindowExt::focus(&self.ui.window)
                .is_some_and(|focused| focused.is_ancestor(&line));
            self.ui.message.around.remove_overlay(&line);
            focused
        });
        let look = self.state.messages.look(document, Instant::now());
        self.look_again_in(look.again);
        if let Some(front) = shown.then(|| self.state.messages.front(document)).flatten() {
            let line = self.line_of(front, room);
            self.dress_the_line();
            self.ui.message.around.add_overlay(&line);
            self.ui.message.line = Some(line);
            self.stand_the_line_beneath_the_bar();
        }
        if had_the_keyboard {
            let next = self.ui.message.line.as_ref();
            if !next.is_some_and(|line| line.child_focus(gtk4::DirectionType::TabForward)) {
                self.ui.page_area.grab_focus();
            }
        }
    }

    /// The line stands beneath the bar of the task, where one does.
    pub(super) fn stand_the_line_beneath_the_bar(&self) {
        let tools = &self.ui.tools;
        if let Some(line) = &self.ui.message.line {
            line.set_margin_top(if tools.bar.get_visible() {
                tools.bar_height()
            } else {
                0
            });
        }
    }

    /// The line is looked at again in `after`, and at no other time.
    fn look_again_in(&mut self, after: Option<std::time::Duration>) {
        if let Some(clock) = self.ui.message.clock.take() {
            clock.remove();
        }
        let me = self.me.clone();
        self.ui.message.clock = after.map(|after| {
            // A little past the moment, so that the look finds it gone.
            let after = after.saturating_add(std::time::Duration::from_millis(20));
            glib::timeout_add_local_once(after, move || {
                with(&me, |host| {
                    host.ui.message.clock = None;
                    host.ui.message.made_of = None;
                    host.show_the_line();
                });
            })
        });
    }

    /// The widget of the line in front.
    fn line_of(&self, front: viewer_host::message_line::Front<'_>, room: Room) -> gtk4::Box {
        let message = front.message;
        let beneath = message.saying.kind == Kind::Decide && room != Room::Wide;
        let beside = !beneath && room != Room::Narrow;
        let line = row(&self.me, message, beside, gtk4::AccessibleRole::Alert);
        line.set_valign(gtk4::Align::Start);
        line.update_property(&[gtk4::accessible::Property::Label(&message.aloud())]);
        let hidden = !beneath && !beside && message.acts().next().is_some();
        let mut more_of_it = None;
        if front.more > 0 || hidden {
            let more = gtk4::MenuButton::new();
            more.set_label(
                &front
                    .more_words()
                    .unwrap_or_else(|| "What to Do".to_owned()),
            );
            more.set_valign(gtk4::Align::Center);
            more.set_popover(Some(&self.the_rest(hidden)));
            more_of_it = Some(more);
        }
        let hide = hide_button(&self.me, message.number);
        let line = if beneath {
            line.append(&hide);
            let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            buttons.set_halign(gtk4::Align::End);
            for act in message.acts() {
                buttons.append(&act_button(&self.me, act, &message.saying.sentence));
            }
            if let Some(more) = more_of_it {
                buttons.append(&more);
            }
            let both = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            both.set_valign(gtk4::Align::Start);
            both.add_css_class("quorra-in-two");
            both.append(&line);
            both.append(&buttons);
            both
        } else {
            if let Some(more) = more_of_it {
                line.append(&more);
            }
            line.append(&hide);
            line
        };
        match message.saying.kind {
            Kind::Done | Kind::CanBeDone => {}
            Kind::MayBeWrong => line.add_css_class("quorra-warns"),
            Kind::Decide => line.add_css_class("quorra-asks"),
        }
        let line = if message.saying.kind == Kind::Done {
            // A toast: as wide as its words, in the middle of the line's place.
            line.add_css_class("quorra-toast");
            line.set_halign(gtk4::Align::Center);
            line.set_valign(gtk4::Align::Center);
            line.set_hexpand(true);
            let place = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            place.add_css_class("quorra-toasted");
            place.set_valign(gtk4::Align::Start);
            place.append(&line);
            place
        } else {
            line.add_css_class("quorra-message");
            line
        };
        // The pointer or the keyboard on it keeps it.
        let pointer = gtk4::EventControllerMotion::new();
        let keyboard = gtk4::EventControllerFocus::new();
        let hold = |held: bool| {
            let me = self.me.clone();
            move || {
                let me = me.clone();
                glib::idle_add_local_once(move || with(&me, |host| host.hold_the_line(held)));
            }
        };
        let (on, off) = (hold(true), hold(false));
        pointer.connect_enter(move |_, _, _| on());
        pointer.connect_leave(move |_| off());
        let (on, off) = (hold(true), hold(false));
        keyboard.connect_enter(move |_| on());
        keyboard.connect_leave(move |_| off());
        line.add_controller(pointer);
        line.add_controller(keyboard);
        line
    }

    /// The list behind the line: the other lines, or every one with its buttons where the line has no
    /// room for its own.
    fn the_rest(&self, with_the_first: bool) -> gtk4::Popover {
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        let all = self.state.messages.all(self.state.documents.focused());
        for message in all.into_iter().skip(usize::from(!with_the_first)) {
            // Its buttons beneath its words: the list is no wider than a narrow window.
            let entry = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
            let row = row(&self.me, message, false, gtk4::AccessibleRole::Group);
            for label in [
                row.first_child(),
                row.first_child().and_then(|first| first.next_sibling()),
            ] {
                if let Some(label) = label.and_downcast::<gtk4::Label>() {
                    label.set_max_width_chars(40);
                    label.set_natural_wrap_mode(gtk4::NaturalWrapMode::Inherit);
                    label.set_lines(-1);
                    label.set_ellipsize(pango::EllipsizeMode::None);
                }
            }
            row.append(&hide_button(&self.me, message.number));
            entry.append(&row);
            let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            buttons.set_halign(gtk4::Align::End);
            for act in message.acts() {
                buttons.append(&act_button(&self.me, act, &message.saying.sentence));
            }
            entry.append(&buttons);
            column.append(&entry);
        }
        column.set_size_request(300, -1);
        let popover = gtk4::Popover::new();
        popover.set_child(Some(&column));
        popover
    }

    /// The line's colours, put on the display with the first line.
    fn dress_the_line(&mut self) {
        if std::mem::replace(&mut self.ui.message.styled, true) {
            return;
        }
        if let Some(display) = gdk::Display::default() {
            let provider = gtk4::CssProvider::new();
            provider.load_from_data(STYLE);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    }

    /// The pointer or the keyboard came to the line, or left it.
    fn hold_the_line(&mut self, held: bool) {
        self.state.messages.hold(held);
        // Its time stands still, or begins again; the line itself stays as it is.
        let document = self.state.documents.focused();
        let look = self.state.messages.look(document, Instant::now());
        self.look_again_in(look.again);
    }

    /// *Hide It*.
    pub(super) fn hide_the_line(&mut self, number: u64) {
        self.state.messages.hide(number);
        self.show_the_line();
    }

    /// What a button of the line that says `sentence` does.
    pub(super) fn do_what_the_line_offers(&mut self, does: ActDoes, sentence: &str) {
        match does {
            ActDoes::Command(entry) => self.choose_command(entry),
            ActDoes::Reply(reply) => {
                self.replied(reply);
                self.show_the_line();
            }
            ActDoes::Notices => self.show_what_was_said(Some(sentence)),
        }
    }

    /// How tall the line's row is, in device pixels.
    pub(super) fn row_of_the_line(&self) -> u32 {
        super::window::device(self.ui.message.height(), self.scale).unwrap_or(0)
    }

    /// How tall the row of the task's bar is, in device pixels.
    pub(super) fn row_of_the_bar(&self) -> u32 {
        super::window::device(self.ui.tools.bar_height(), self.scale).unwrap_or(0)
    }

    /// Makes the page's area as much shorter as `change` says. The size arrives by itself, and the page
    /// is scrolled on then ([`Self::scroll_on_with_the_line`]).
    ///
    /// The layout is asked for once more when the loop is idle. A row that changes with the window's size
    /// does so while GTK is giving that size out, and GTK drops what a widget asks for within its own
    /// allocation: the page would keep the old height until something else moved.
    pub(super) fn change_the_row(&mut self, change: Change, scrolled: bool) {
        let margin = match change.row {
            0 => 0,
            row => super::window::logical(f64::from(row), self.scale),
        };
        self.ui.beside.set_margin_top(margin);
        let page = self.ui.beside.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(page) = page.upgrade() {
                page.queue_resize();
            }
        });
        self.ui.message.scrolls = scrolled.then_some(change.by);
    }

    /// The page's area has a size: what a row given or taken back owed the page being scrolled.
    pub(super) fn scroll_on_with_the_line(&mut self) {
        if let Some(by) = self.ui.message.scrolls.take() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the height of a line of words in pixels"
            )]
            let dy = by as f32;
            self.dispatch(Command::Scroll { dx: 0.0, dy });
        }
    }

    /// *Notices*: everything that was said, the newest first, in a window of its own, with the keyboard on
    /// the words of `about` where a line's button asked for them.
    pub(super) fn show_what_was_said(&self, about: Option<&str>) {
        let list = gtk4::ListBox::new();
        list.set_selection_mode(gtk4::SelectionMode::None);
        list.set_show_separators(true);
        let kept = so_far();
        let mut asked = None;
        for notice in kept.newest_first() {
            let row = gtk4::ListBoxRow::new();
            row.set_child(Some(&notice_row(notice)));
            list.append(&row);
            if asked.is_none() && about.is_some_and(|about| notice.is_about(about)) {
                asked = Some(row);
            }
        }
        if kept.newest_first().next().is_none() {
            list.append(&words("Nothing was said yet."));
        }
        if let Some(missing) = kept.missing() {
            list.append(&words(&missing));
        }
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_child(Some(&list));
        scroller.set_hscrollbar_policy(gtk4::PolicyType::Never);
        let window = gtk4::Window::builder()
            .title("Notices")
            .transient_for(&self.ui.window)
            .modal(true)
            .default_width(640)
            .default_height(520)
            .child(&scroller)
            .build();
        // As every dialogue of GNOME.
        let keys = gtk4::ShortcutController::new();
        keys.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Escape"),
            Some(gtk4::NamedAction::new("window.close")),
        ));
        window.add_controller(keys);
        window.present();
        if let Some(row) = asked {
            // The list scrolls to the row the keyboard is on.
            row.grab_focus();
        }
    }
}

/// One notice: its time, its sentence in bold where it stood above the page, and the longer words.
fn notice_row(notice: &Notice) -> gtk4::Box {
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    column.set_margin_top(6);
    column.set_margin_bottom(6);
    column.set_margin_start(12);
    column.set_margin_end(12);
    let mut head = time_of(notice.at);
    if let Some(line) = notice
        .line
        .as_ref()
        .filter(|line| !line.document.is_empty())
    {
        head.push_str(" · ");
        head.push_str(&line.document);
    }
    if notice.times > 1 {
        // Writing into a `String` cannot fail.
        let _ = write!(head, " · {} times", notice.times);
    }
    let head = gtk4::Label::new(Some(&head));
    head.add_css_class("dim-label");
    head.add_css_class("caption");
    head.set_xalign(0.0);
    head.set_wrap(true);
    column.append(&head);
    let say = |said: &str, heading: bool| {
        let label = said_by(said);
        if heading {
            label.add_css_class("heading");
        }
        column.append(&label);
    };
    if let Some(line) = &notice.line {
        say(&line.sentence, true);
    }
    if !notice.words.is_empty() {
        say(&notice.words, false);
    }
    let copy = button("Copy");
    copy.add_css_class("flat");
    copy.set_tooltip_text(Some("Copy All of This Notice"));
    copy.set_halign(gtk4::Align::End);
    copy.set_valign(gtk4::Align::Start);
    let whole = notice.whole();
    copy.connect_clicked(move |copy| copy.clipboard().set_text(&whole));
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    if notice.details.is_empty() {
        row.append(&gtk4::Box::builder().hexpand(true).build());
    } else {
        let fold = gtk4::Expander::new(Some("Details"));
        fold.set_hexpand(true);
        fold.set_child(Some(&said_by(&notice.details.join("\n"))));
        row.append(&fold);
    }
    row.append(&copy);
    column.append(&row);
    column
}

/// Words of a notice: broken to the width, and to be marked with the pointer.
fn said_by(words: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(words));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_selectable(true);
    // The keyboard goes from notice to notice and not into the words of the first.
    label.set_can_focus(false);
    label
}

/// `at` as this system writes a time of day.
fn time_of(at: std::time::SystemTime) -> String {
    at.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .and_then(|seconds| glib::DateTime::from_unix_local(seconds).ok())
        .and_then(|time| time.format("%X").ok())
        .map_or_else(String::new, String::from)
}
