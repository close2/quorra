//! A clip's pictures in a window of their own: ISO 32000-2 Table 294's `/W` 0, "\[a] floating
//! window", and 1, "\[a] full-screen window that obscures all other windows", with Table 295's
//! floating window parameters and §13.2.7.5's monitor specifier as far as GTK 4 can honour them
//! (RFC 0015 section 6, rounds 10 and 11; ADRs 3586, 3587).
//!
//! **What GTK 4 cannot do, and what that costs.** GTK 4 places no toplevel: the window manager
//! puts a floating window where it chooses, so Table 295's `/RT` and `/P`, and `/M` for a floating
//! window, cannot be honoured — the core was told so ([`SCREENS`]), so a rendition that must have
//! them is non-viable and one that would like them has them set aside and said, and the window
//! says once that the window manager placed it. A full-screen window goes on the monitor `/M`
//! names through `gtk_window_fullscreen_on_monitor`. GDK 4 reports no colour depth and no primary
//! monitor, so Table 304's 3 is not offered, and 2 is "treat\[ed] as case 0" as the table says;
//! nor where the document window stands, only the monitor holding most of it, so 1 is not offered
//! either.
//!
//! **What is drawn.** [`viewer_host::video::Pictures::window_picture`]: Table 294's `/B` over the
//! window and the picture fitted by Table 291's `/F`, drawn by the processor at the window's own
//! size and held up as a texture.

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::media::{MonitorSpecifier, Resize, Screens, WindowKind};
use viewer_host::video::screens::{self, Area, DocumentWindow, Monitor};

use super::pictures::ShowsPictures;

/// What this window's toolkit can do for a clip's window, as the core is told at the launch:
/// windows open; none is placed; Table 304's 0, 2, 4, 5 and 6 are found, and 1 and 3 are not.
pub(crate) const SCREENS: Screens = Screens {
    windows: true,
    placed: false,
    monitors: [true, false, true, false, true, true, true],
};

/// The window a clip's pictures are shown in, and the widget holding them.
#[derive(Debug)]
pub(super) struct MediaWindow {
    /// The toplevel.
    window: gtk4::Window,
    /// The picture, filling it.
    picture: gtk4::Picture,
    /// The size a floating window was asked for, in pixels, for a picture drawn before GTK has
    /// given the widget one.
    asked: Option<(u32, u32)>,
}

impl MediaWindow {
    /// The toplevel, for a test.
    #[cfg(test)]
    pub(super) fn window(&self) -> &gtk4::Window {
        &self.window
    }

    /// The widget holding the picture, for a test.
    #[cfg(test)]
    pub(super) fn picture(&self) -> &gtk4::Picture {
        &self.picture
    }
}

/// GDK's monitors, as the shared arithmetic reads them: each one's geometry in device pixels,
/// no colour depth (GDK 4 reports none) and no primary (GDK 4 has no such notion).
fn monitors(display: &gdk::Display) -> Vec<(gdk::Monitor, Monitor)> {
    let list = display.monitors();
    (0..list.n_items())
        .filter_map(|index| list.item(index)?.downcast::<gdk::Monitor>().ok())
        .map(|monitor| {
            let geometry = monitor.geometry();
            let scale = monitor.scale_factor().max(1);
            let pixels = |logical: i32| u32::try_from(logical.saturating_mul(scale)).unwrap_or(0);
            let described = Monitor {
                name: monitor
                    .connector()
                    .map_or_else(|| "a monitor".to_owned(), |name| name.to_string()),
                area: Area {
                    x: geometry.x().saturating_mul(scale),
                    y: geometry.y().saturating_mul(scale),
                    width: pixels(geometry.width()),
                    height: pixels(geometry.height()),
                },
                colour_depth: None,
                primary: false,
            };
            (monitor, described)
        })
        .collect()
}

/// Opens the window the clip in hand asks for where none is open, and closes the one open where
/// no such clip is in hand — at each look, so a clip held at its start has its window too.
pub(crate) fn keep_the_media_window<W: ShowsPictures>(shows: &mut W) {
    let wanted = shows
        .pictures()
        .window()
        .map(|(_, label, window)| (label.to_owned(), window.clone()));
    match (wanted, shows.held().media_window.is_some()) {
        (Some((label, window)), false) => {
            open_the_media_window(shows, &label, &window);
            hold_up_in_the_media_window(shows);
        }
        (None, true) => {
            if let Some(open) = shows.held_mut().media_window.take() {
                open.window.destroy();
            }
        }
        _ => {}
    }
}

/// Makes and presents the window `window` describes for the clip called `label`.
fn open_the_media_window<W: ShowsPictures>(
    shows: &mut W,
    label: &str,
    window: &pdf_model::media::Window,
) {
    let toplevel = gtk4::Window::new();
    // §13.2.6.1's "windows containing arbitrary media content" are to say they hold one: the
    // title names the clip and its document, after the document's own `/TT` (ADR 3587).
    let title = match &window.kind {
        WindowKind::Floating(floating) => floating
            .title
            .as_ref()
            .map_or_else(|| label.to_owned(), |text| format!("{text} — {label}")),
        WindowKind::FullScreen => label.to_owned(),
    };
    toplevel.set_title(Some(&viewer_host::terminal::line(format_args!("{title}"))));
    let picture = gtk4::Picture::new();
    picture.set_content_fit(gtk4::ContentFit::Fill);
    picture.set_can_shrink(true);
    toplevel.set_child(Some(&picture));
    let mut asked = None;
    match &window.kind {
        WindowKind::Floating(floating) => {
            // The fractional scale, as the page area reads it (ADR 2250): at 1.5 the whole
            // number would size the window for 2.
            let scale = super::surface_scale(&shows.toplevel());
            let room = gdk::Display::default().and_then(|display| {
                let surface = shows.toplevel().surface()?;
                let geometry = display.monitor_at_surface(&surface)?.geometry();
                Some((geometry.width(), geometry.height()))
            });
            let sized = floating_default(floating.size, scale, room);
            toplevel.set_default_size(sized.size.0, sized.size.1);
            // Table 295's `/R`: 2 lets the reader resize it; 0 does not, and 1 — "only if
            // aspect ratio is preserved" — is honoured by not resizing, since GTK 4 keeps no
            // aspect for a toplevel (ADR 3587). A window the bound made smaller than `/D` is
            // resizable whatever `/R` says: the clause's `/R` is about the size it stated, which
            // this window is not (ADR 8274).
            toplevel.set_resizable(floating.resize == Resize::Free || sized.bounded);
            // The picture drawn before GTK allocates the widget is drawn at this size, so it is
            // the bounded one, in device pixels at the whole scale the picture is drawn at.
            asked = Some(if sized.bounded {
                let whole = u32::try_from(shows.toplevel().scale_factor().max(1)).unwrap_or(1);
                let pixels = |side: i32| u32::try_from(side).unwrap_or(1).saturating_mul(whole);
                (pixels(sized.size.0), pixels(sized.size.1))
            } else {
                floating.size
            });
            let bounded = if sized.bounded {
                format!(
                    ", bounded to {} by {} so that it fits the display, and resizable",
                    sized.size.0, sized.size.1
                )
            } else {
                String::new()
            };
            shows.say_about_pictures(&format!(
                "{label}: shown in a floating window of {} by {} pixels{bounded}, which the \
                 window manager places: GTK 4 places no window",
                floating.size.0, floating.size.1
            ));
        }
        WindowKind::FullScreen => full_screen(shows, &toplevel, label, window),
    }
    closes_with_the_clip(shows, &toplevel);
    presses_reach_the_bar(shows, &picture);
    wheels_reach_the_picture(shows, &picture);
    toplevel.present();
    shows.held_mut().media_window = Some(MediaWindow {
        window: toplevel,
        picture,
        asked,
    });
}

/// The bound on a floating window's side, in logical pixels, where no monitor says how large the
/// display is: the bound the rich-media path holds a window to (`pdf_model::media::rich_media`).
const NO_MONITOR_SIDE: i32 = 65_536;

/// A floating window's default size in logical pixels, and whether a bound made it smaller than
/// the document asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FloatingDefault {
    /// Width and height, each at least one.
    pub(crate) size: (i32, i32),
    /// Whether either side is smaller than Table 295's `/D` asked.
    pub(crate) bounded: bool,
}

/// Table 295's `/D`, "the width and height of the window in pixels", as a toplevel's default size
/// at `scale` device pixels to the logical one, each side held within `room`, the logical size
/// of the monitor holding the document's window, or [`NO_MONITOR_SIDE`] where none is known
/// (ADR 8274).
///
/// **The size is the document's, and a document is not trusted with a window's size**
/// (principle 3's budgets). `/D` may be any integer a file can write, and GTK asked for a toplevel
/// of `i32::MAX` logical pixels tries to allocate its surface; a window larger than every
/// monitor, made unresizable by `/R 0`, is one the reader cannot shrink. The model keeps the
/// document's value; the bound is placed here, where the display is known.
pub(crate) fn floating_default(
    asked: (u32, u32),
    scale: f64,
    room: Option<(i32, i32)>,
) -> FloatingDefault {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let (wide, high) = room.map_or((NO_MONITOR_SIDE, NO_MONITOR_SIDE), |(wide, high)| {
        (
            wide.clamp(1, NO_MONITOR_SIDE),
            high.clamp(1, NO_MONITOR_SIDE),
        )
    });
    let side = |pixels: u32, bound: i32| -> (i32, bool) {
        let logical = (f64::from(pixels) / scale).round().max(1.0);
        if logical > f64::from(bound) {
            return (bound, true);
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "at least one and at most the bound, itself an i32, before the cast"
        )]
        let logical = logical as i32;
        (logical, false)
    };
    let (width, narrowed) = side(asked.0, wide);
    let (height, shortened) = side(asked.1, high);
    FloatingDefault {
        size: (width, height),
        bounded: narrowed || shortened,
    }
}

/// Puts a full-screen window on the monitor Table 294's `/M` names among GDK's, and says
/// which; where it cannot be found the window manager chooses, said.
fn full_screen<W: ShowsPictures>(
    shows: &mut W,
    toplevel: &gtk4::Window,
    label: &str,
    window: &pdf_model::media::Window,
) {
    let chosen = gdk::Display::default().map(|display| {
        let listed = monitors(&display);
        let described: Vec<Monitor> = listed.iter().map(|(_, monitor)| monitor.clone()).collect();
        let holding = shows
            .toplevel()
            .surface()
            .and_then(|surface| display.monitor_at_surface(&surface))
            .and_then(|holding| listed.iter().position(|(gdk, _)| *gdk == holding));
        let document = holding.map_or(DocumentWindow::Unknown, DocumentWindow::On);
        screens::monitor(window.monitor, &described, document)
            .map(|index| (listed[index].0.clone(), described[index].name.clone()))
    });
    match chosen {
        Some(Ok((monitor, name))) => {
            toplevel.fullscreen_on_monitor(&monitor);
            shows.say_about_pictures(&format!(
                "{label}: shown full screen on {name}, Table 304's {} ({})",
                window.monitor.value(),
                describe(window.monitor)
            ));
        }
        Some(Err(why)) => {
            toplevel.fullscreen();
            shows.say_about_pictures(&format!(
                "{label}: shown full screen where the window manager chooses, because \
                 Table 304's {} cannot be found: {why}",
                window.monitor.value()
            ));
        }
        None => {
            toplevel.fullscreen();
            shows.say_about_pictures(&format!(
                "{label}: shown full screen where the window manager chooses: GDK \
                 names no display"
            ));
        }
    }
}

/// The reader closes the window, by its title bar or Escape, and the clip stops.
fn closes_with_the_clip<W: ShowsPictures>(shows: &W, toplevel: &gtk4::Window) {
    // The reader closes it, by its title bar or Escape, and the clip stops: Table 295's `/T`
    // and `/UC` false ask for nothing the reader is denied (ADR 3587).
    let me = shows.this();
    toplevel.connect_close_request(move |_| {
        let me = me.clone();
        glib::idle_add_local_once(move || {
            if let Some(shows) = me.upgrade()
                && let Ok(mut shows) = shows.try_borrow_mut()
            {
                shows.held_mut().media_window = None;
                shows.stop_the_pictures();
            }
        });
        glib::Propagation::Proceed
    });
    let keys = gtk4::EventControllerKey::new();
    let me = shows.this();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gdk::Key::Escape {
            return glib::Propagation::Proceed;
        }
        if let Some(shows) = me.upgrade()
            && let Ok(mut shows) = shows.try_borrow_mut()
        {
            shows.stop_the_pictures();
        }
        glib::Propagation::Stop
    });
    toplevel.add_controller(keys);
}

/// A press on the controller bar over the window's bottom pauses or resumes the clip, as one
/// on the bar over a rectangle of the page does (ADR 3610).
fn presses_reach_the_bar<W: ShowsPictures>(shows: &W, picture: &gtk4::Picture) {
    let click = gtk4::GestureClick::new();
    let me = shows.this();
    let widget = picture.clone();
    click.connect_pressed(move |_, _, x, y| {
        let Some(shows) = me.upgrade() else {
            return;
        };
        let Ok(mut shows) = shows.try_borrow_mut() else {
            return;
        };
        let scale = widget.scale_factor().max(1);
        let pixels = |side: i32| u32::try_from(side.saturating_mul(scale)).unwrap_or(0);
        let inner = (pixels(widget.width()), pixels(widget.height()));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = ((x * f64::from(scale)) as f32, (y * f64::from(scale)) as f32);
        let quad = screens::whole(inner);
        if shows.pictures_mut().press_over(quad, at) {
            shows.show_the_pictures();
            hold_up_in_the_media_window(&mut *shows);
        }
    });
    picture.add_controller(click);
}

/// The wheel over the window scrolls an `/F 3` picture that overflows it, its scrolling
/// interface, as over a rectangle of the page (ADR 3901). The whole window is the play
/// rectangle, so the wheel's place in it — which GTK's scroll event does not carry — is any
/// point inside, and its middle is taken.
fn wheels_reach_the_picture<W: ShowsPictures>(shows: &W, picture: &gtk4::Picture) {
    let scrolling = gtk4::EventControllerScroll::new(
        gtk4::EventControllerScrollFlags::BOTH_AXES | gtk4::EventControllerScrollFlags::DISCRETE,
    );
    let me = shows.this();
    let widget = picture.clone();
    scrolling.connect_scroll(move |_, dx, dy| {
        let Some(shows) = me.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let Ok(mut shows) = shows.try_borrow_mut() else {
            return glib::Propagation::Proceed;
        };
        let scale = widget.scale_factor().max(1);
        let pixels = |side: i32| u32::try_from(side.saturating_mul(scale)).unwrap_or(0);
        let inner = (pixels(widget.width()), pixels(widget.height()));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole notches the controller counted, a handful"
        )]
        let (x, y) = viewer_host::WheelTravel::Notches {
            x: dx as f32,
            y: dy as f32,
        }
        .distance();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's scale and pixels, far inside f32's exact integers"
        )]
        let (by, at) = (
            (x * scale as f32, y * scale as f32),
            (inner.0 as f32 / 2.0, inner.1 as f32 / 2.0),
        );
        if shows
            .pictures_mut()
            .scroll_over(screens::whole(inner), at, by)
        {
            hold_up_in_the_media_window(&mut *shows);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    picture.add_controller(scrolling);
}

/// Holds up the picture in the window of its own, drawn at the widget's size in pixels.
pub(super) fn hold_up_in_the_media_window<W: ShowsPictures>(shows: &mut W) {
    let Some(open) = &shows.held().media_window else {
        return;
    };
    let picture = open.picture.clone();
    let asked = open.asked;
    let scale = picture.scale_factor().max(1);
    let allocated = (
        u32::try_from(picture.width().saturating_mul(scale)).unwrap_or(0),
        u32::try_from(picture.height().saturating_mul(scale)).unwrap_or(0),
    );
    let inner = if allocated.0 > 0 && allocated.1 > 0 {
        allocated
    } else {
        asked.unwrap_or((1, 1))
    };
    let drawn = shows.pictures_mut().window_picture(inner);
    let texture = match drawn {
        Some(Ok(raster)) => crate::page::texture(&raster).map_err(|refused| refused.to_string()),
        Some(Err(refused)) => Err(refused),
        None => return,
    };
    match texture {
        Ok(texture) => picture.set_paintable(Some(&texture)),
        Err(refused) => {
            shows.say_about_pictures(&format!("a clip's picture was not shown: {refused}"));
        }
    }
}

/// Table 304's description of `specifier`, for the sentence that says where a window went.
fn describe(specifier: MonitorSpecifier) -> &'static str {
    match specifier {
        MonitorSpecifier::Largest => {
            "the monitor containing the largest section of the document window"
        }
        MonitorSpecifier::Smallest => {
            "the monitor containing the smallest section of the document window"
        }
        MonitorSpecifier::Primary => "the primary monitor, or with none the document window's",
        MonitorSpecifier::ColourDepth => "the monitor with the greatest colour depth",
        MonitorSpecifier::Area => "the monitor with the greatest area",
        MonitorSpecifier::Height => "the monitor with the greatest height",
        MonitorSpecifier::Width => "the monitor with the greatest width",
    }
}

/// Table 295's `/D` as a floating window's default size, bounded by the display (ADR 8274).
#[cfg(test)]
mod tests {
    use super::{FloatingDefault, NO_MONITOR_SIDE, floating_default};

    /// A `/D` that fits is the window's size at the fractional scale, not the whole one: at 1.5,
    /// 600 by 300 pixels is 400 by 200 logical pixels, where the whole scale of 2 made 300 by 150.
    #[test]
    fn a_size_that_fits_is_the_documents_at_the_fractional_scale() {
        assert_eq!(
            floating_default((600, 300), 1.5, Some((1920, 1080))),
            FloatingDefault {
                size: (400, 200),
                bounded: false
            }
        );
    }

    /// Table 295's `/D` at the largest integer a file can write is held to the monitor, and said
    /// to be bounded, which is what makes the window resizable whatever `/R` says.
    #[test]
    fn a_size_past_the_display_is_held_to_it() {
        assert_eq!(
            floating_default((u32::MAX, 300), 1.0, Some((1920, 1080))),
            FloatingDefault {
                size: (1920, 300),
                bounded: true
            }
        );
    }

    /// Where no monitor is known the window is still bounded, at the rich-media path's bound.
    #[test]
    fn with_no_monitor_known_the_size_is_still_bounded() {
        assert_eq!(
            floating_default((u32::MAX, u32::MAX), 1.0, None),
            FloatingDefault {
                size: (NO_MONITOR_SIDE, NO_MONITOR_SIDE),
                bounded: true
            }
        );
    }
}
