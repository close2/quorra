//! The strip beside the page, as GTK buttons between the page and the window's edge, and what ties it to
//! the page (ADRs 11102, 11106 and 11427).
//!
//! What stands in it is [`viewer_host::signature_strip`]'s. The plates are buttons, so that Tab reaches
//! them, Enter opens one and a screen reader reads a list of whole sentences without anything written for
//! it here. They are built again where what they say changes and only moved otherwise, so that a scroll
//! does not take the keyboard from one.

use std::cell::RefCell;
use std::rc::Weak;

use gtk4::prelude::*;
use gtk4::{glib, pango};
use viewer_host::signature_strip::{self, NAME, Of, Over, Plate, Shape, Shown, Tone};

use super::{Host, with};

/// How large a plate's shape is, in logical pixels.
const SHAPE: i32 = 22;
/// The room between a plate and the strip's edges, in logical pixels.
const ROUND: f64 = 4.0;

const STYLE: &str = "\
    .quorra-strip { background-color: @theme_bg_color; border-left: 1px solid alpha(currentColor, 0.2); }\
    .quorra-plate { padding: 2px 5px; min-width: 0; min-height: 0; background-image: none; \
      background-color: @theme_base_color; color: @theme_text_color; box-shadow: none; \
      border: 1px solid alpha(currentColor, 0.35); border-radius: 5px; }\
    .quorra-plate.quorra-flag { border-radius: 0; border-left: 3px solid #808890; }\
    .quorra-plate.quorra-loud { border-left-color: #b86a00; }\
    .quorra-plate.quorra-told { border-left-color: #3a7bd0; }\
    .quorra-plate:hover { background-color: mix(@theme_base_color, @theme_fg_color, 0.08); }\
    .quorra-plate.quorra-drawn { border-style: dashed; }\
    .quorra-plate label { font-size: 0.85em; }";

/// The strip's widgets.
#[derive(Debug)]
pub(super) struct StripWidgets {
    /// All of it: the ground gives it its width, and the plates over it ask for no height.
    pub(super) all: gtk4::Overlay,
    ground: gtk4::DrawingArea,
    plates: gtk4::Fixed,
    /// What the buttons were built from.
    built: Option<Shown>,
    buttons: Vec<gtk4::Button>,
    /// What a screen reader is told when something comes: nobody sees it.
    news: gtk4::Label,
    /// Whether the style sheet is on the display.
    styled: bool,
}

impl StripWidgets {
    /// The strip, empty and hidden.
    pub(super) fn new() -> Self {
        let ground = gtk4::DrawingArea::new();
        ground.set_vexpand(true);
        let plates = gtk4::Fixed::new();
        plates.set_overflow(gtk4::Overflow::Hidden);
        let all = gtk4::Overlay::builder()
            .accessible_role(gtk4::AccessibleRole::Group)
            .child(&ground)
            .build();
        // An overlay's child is not measured, so many plates make no window taller.
        all.add_overlay(&plates);
        all.add_css_class("quorra-strip");
        all.update_property(&[gtk4::accessible::Property::Label(NAME)]);
        // An alert is read when it changes. It lies over the strip's corner, and shows nothing.
        let news = gtk4::Label::builder()
            .accessible_role(gtk4::AccessibleRole::Alert)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::End)
            .can_target(false)
            .opacity(0.0)
            .visible(false)
            .build();
        all.add_overlay(&news);
        all.set_visible(false);
        Self {
            all,
            ground,
            plates,
            built: None,
            buttons: Vec::new(),
            news,
            styled: false,
        }
    }

    /// The plates' buttons, from the top.
    #[cfg(test)]
    pub(super) fn buttons(&self) -> &[gtk4::Button] {
        &self.buttons
    }

    /// The style sheet put on the display, when the first plate is built.
    fn dress(&mut self) {
        if std::mem::replace(&mut self.styled, true) {
            return;
        }
        let sheet = gtk4::CssProvider::new();
        sheet.load_from_data(STYLE);
        gtk4::style_context_add_provider_for_display(
            &WidgetExt::display(&self.all),
            &sheet,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Whether `new` says what `old` does, so that its buttons are moved and not built again.
fn says_the_same(old: &Shown, new: &Shown) -> bool {
    let words = |plate: &Plate| Plate {
        top: 0.0,
        frames: Vec::new(),
        ..plate.clone()
    };
    old.wide == new.wide
        && old.plates.len() == new.plates.len()
        && old
            .plates
            .iter()
            .zip(&new.plates)
            .all(|(old, new)| words(old) == words(new))
}

/// `shape` in the colours of `tone`, against the theme as the widget has it.
fn picture(shape: Shape, tone: Tone) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::new();
    area.set_size_request(SHAPE, SHAPE);
    area.set_valign(gtk4::Align::Center);
    area.set_halign(gtk4::Align::Center);
    area.set_can_target(false);
    area.set_draw_func(move |area, cr, wide, tall| {
        let words = area.color();
        let dark = words.red() + words.green() + words.blue() > 1.5;
        let side = f64::from(wide.min(tall));
        coloured(cr, tone.colour(dark));
        cr.set_line_width(side * 0.09);
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.set_line_join(gtk4::cairo::LineJoin::Round);
        for line in shape.lines() {
            trace(cr, &line.points, line.closed, side);
        }
        if let Err(error) = cr.stroke() {
            viewer_host::say!("note: cannot draw the strip: {error}");
        }
    });
    area
}

/// The context drawing in `colour` from now on.
fn coloured(cr: &gtk4::cairo::Context, [red, green, blue]: [u8; 3]) {
    let part = |value: u8| f64::from(value) / 255.0;
    cr.set_source_rgb(part(red), part(green), part(blue));
}

/// A line through `points`, each `times` as far from the corner.
fn trace(cr: &gtk4::cairo::Context, points: &[(f32, f32)], closed: bool, times: f64) {
    for (index, (x, y)) in points.iter().enumerate() {
        let (x, y) = (f64::from(*x) * times, f64::from(*y) * times);
        if index == 0 {
            cr.move_to(x, y);
        } else {
            cr.line_to(x, y);
        }
    }
    if closed {
        cr.close_path();
    }
}

/// `whole` without `places`, in rectangles that do not lie over one another; each is
/// `(left, top, width, height)`.
///
/// Rectangles and no clip by the odd-even rule: with the renderer GTK takes where there is no graphics
/// device, cairo comes to grief over such a clip when a frame is drawn again from what was recorded of it.
pub(super) fn all_but(whole: [f64; 4], places: &[[f64; 4]]) -> Vec<[f64; 4]> {
    places.iter().fold(vec![whole], |left_over, place| {
        let [from_x, from_y, across, down] = *place;
        let (to_x, to_y) = (from_x + across, from_y + down);
        left_over
            .into_iter()
            .flat_map(|[left, top, wide, tall]| {
                let (right, bottom) = (left + wide, top + tall);
                let [x0, x1] = [from_x, to_x].map(|x| x.clamp(left, right));
                let [y0, y1] = [from_y, to_y].map(|y| y.clamp(top, bottom));
                [
                    [left, top, wide, y0 - top],
                    [left, y0, x0 - left, y1 - y0],
                    [x1, y0, right - x1, y1 - y0],
                    [left, y1, wide, bottom - y1],
                ]
            })
            .filter(|[_, _, wide, tall]| *wide > 0.0 && *tall > 0.0)
            .collect()
    })
}

/// What lies over the page: dark but for one signature and for the card `(left, top, width, height)`, and
/// the frames and leaders. `scale` is device pixels in a logical one; the card is in logical ones.
pub(super) fn draw_over(
    area: &gtk4::DrawingArea,
    cr: &gtk4::cairo::Context,
    over: &Over,
    card: Option<[f64; 4]>,
    scale: f64,
) -> Result<(), gtk4::cairo::Error> {
    let whole = [0.0, 0.0, f64::from(area.width()), f64::from(area.height())];
    if let Some((dark, light)) = over.shade {
        let light = light.map(|quad| {
            let (left, top, wide, tall) = viewer_host::geometry::bounds(quad);
            [left, top, wide, tall].map(|length| f64::from(length) / scale)
        });
        let places: Vec<[f64; 4]> = light.into_iter().chain(card).collect();
        for [left, top, across, down] in all_but(whole, &places) {
            cr.rectangle(left, top, across, down);
        }
        cr.set_source_rgba(0.0, 0.0, 0.0, f64::from(dark) / 255.0);
        cr.fill()?;
    }
    for stroke in &over.strokes {
        cr.save()?;
        // The card lies over the lines.
        if let Some(card) = card {
            for [left, top, across, down] in all_but(whole, &[card]) {
                cr.rectangle(left, top, across, down);
            }
            cr.clip();
        }
        coloured(cr, stroke.colour);
        cr.set_line_width(f64::from(stroke.width) / scale);
        if stroke.dashed {
            let dash = f64::from(stroke.dash) / scale;
            cr.set_dash(&[dash, dash], 0.0);
        }
        trace(cr, &stroke.points, stroke.closed, 1.0 / scale);
        cr.stroke()?;
        cr.restore()?;
    }
    Ok(())
}

/// The button of `plate`, which opens its card.
fn button(me: &Weak<RefCell<Host>>, plate: &Plate, wide: bool) -> gtk4::Button {
    let face = gtk4::Box::new(gtk4::Orientation::Horizontal, 7);
    face.append(&picture(plate.shape, plate.tone));
    if wide {
        let words = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        words.set_valign(gtk4::Align::Center);
        for (text, strong, lines) in [(&plate.heading, true, 1), (&plate.under, false, 2)] {
            let label = gtk4::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_wrap(lines > 1);
            label.set_wrap_mode(pango::WrapMode::WordChar);
            label.set_lines(lines);
            label.set_ellipsize(pango::EllipsizeMode::End);
            // As wide as the plate leaves it and no wider.
            label.set_max_width_chars(1);
            label.set_hexpand(true);
            if strong {
                label.add_css_class("heading");
            }
            words.append(&label);
        }
        words.set_hexpand(true);
        face.append(&words);
    } else {
        face.set_halign(gtk4::Align::Center);
    }
    let button = gtk4::Button::new();
    button.set_child(Some(&face));
    button.add_css_class("quorra-plate");
    if plate.dashed {
        button.add_css_class("quorra-drawn");
    }
    if plate.of.is_a_flag() {
        button.add_css_class("quorra-flag");
        match plate.tone {
            Tone::Look => button.add_css_class("quorra-loud"),
            Tone::Told => button.add_css_class("quorra-told"),
            _ => {}
        }
    }
    button.set_focus_on_click(false);
    button.set_tooltip_text(Some(&plate.sentence));
    button.update_property(&[gtk4::accessible::Property::Label(&plate.sentence)]);
    let (me, of) = (me.clone(), plate.of);
    button.connect_clicked(move |_| {
        let me = me.clone();
        // From the loop: what it does may build this very button again.
        glib::idle_add_local_once(move || with(&me, |host| host.press_a_plate(of)));
    });
    button
}

impl Host {
    /// The strip as the viewer answers it now.
    pub(super) fn show_the_strip(&mut self) {
        let shown = self.state.strip.shown().cloned();
        if let Some(news) = self.state.strip.take_news() {
            let label = &self.ui.strip.news;
            // Away and there again, so that it is another alert.
            label.set_visible(false);
            label.update_property(&[gtk4::accessible::Property::Label(&news)]);
            label.set_visible(true);
        }
        let strip = &mut self.ui.strip;
        let Some(shown) = shown else {
            if strip.built.take().is_some() {
                for button in strip.buttons.drain(..) {
                    strip.plates.remove(&button);
                }
                strip.all.set_visible(false);
            }
            return;
        };
        if strip.built.as_ref() == Some(&shown) {
            return;
        }
        let width = f64::from(shown.width);
        let stands = strip
            .built
            .as_ref()
            .is_some_and(|built| says_the_same(built, &shown));
        if !stands {
            strip.dress();
            let focused = GtkWindowExt::focus(&self.ui.window);
            let held = strip
                .buttons
                .iter()
                .position(|button| focused.as_ref() == Some(button.upcast_ref()));
            for button in strip.buttons.drain(..) {
                strip.plates.remove(&button);
            }
            strip.buttons = shown
                .plates
                .iter()
                .map(|plate| button(&self.me, plate, shown.wide))
                .collect();
            for button in &strip.buttons {
                strip.plates.put(button, 0.0, 0.0);
            }
            if let Some(button) = held.and_then(|at| strip.buttons.get(at)) {
                button.grab_focus();
            }
        }
        for (button, plate) in strip.buttons.iter().zip(&shown.plates) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a plate's size, two hundred pixels at most"
            )]
            button.set_size_request(
                (width - 2.0 * ROUND - 1.0) as i32,
                f64::from(plate.height) as i32,
            );
            strip.plates.move_(button, ROUND, f64::from(plate.top));
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a strip's width, two hundred pixels at most"
        )]
        // The strip's own edge is the one pixel more.
        strip
            .ground
            .set_content_width((width as i32).saturating_sub(1));
        strip.all.set_visible(true);
        strip.built = Some(shown);
    }

    /// A plate was pressed.
    fn press_a_plate(&mut self, of: Of) {
        signature_strip::pressed(self, of);
        self.mind_the_popups();
        self.refresh_chrome();
    }

    /// A key was let go, or the window lost the keyboard: what was signed is seen no longer.
    pub(super) fn let_go_of_what_was_signed(&mut self) {
        if self.state.strip.is_held() {
            self.about_the_signatures(viewer_host::WindowAct::AsSigned(viewer_host::Hold::LetGo));
        }
    }

    /// One of the commands about the signatures was chosen, or its key pressed.
    pub(super) fn about_the_signatures(&mut self, act: viewer_host::WindowAct) {
        signature_strip::named(self, act);
        self.mind_the_popups();
        self.refresh_chrome();
    }
}
