//! The size of a window this program draws itself: the first one, and the one it is left at.
//!
//! Shared by the two windows of this crate, which are one size as delivered and keep one size
//! between them (ADR 11240).

use viewer_host::kept_settings::{Delivered, Look};
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// The window as delivered. A4 and US Letter whole at the opening `FitPage`, inside a 1080-line
/// display's work area with the title bar (ADR 3105); and no tools, which this window draws none
/// of.
pub const DELIVERED: Delivered = Delivered {
    window_size: (800, 1000),
    tools: None,
};

/// The size to make the window at: the person's own where they left one, no larger than the
/// largest screen there is now, since they may have left it on another.
#[must_use]
pub fn first(look: Look, event_loop: &ActiveEventLoop) -> LogicalSize<f64> {
    let (width, height) = look.window_size.unwrap_or(DELIVERED.window_size); // not a repair: none is kept.
    let asked = LogicalSize::new(f64::from(width), f64::from(height));
    if look.window_size.is_none() {
        return asked;
    }
    let screens = event_loop
        .available_monitors()
        .map(|screen| screen.size().to_logical::<f64>(screen.scale_factor()));
    let area = |size: &LogicalSize<f64>| size.width * size.height;
    let largest = screens.max_by(|one, other| area(one).total_cmp(&area(other)));
    largest.map_or(asked, |screen| {
        LogicalSize::new(
            asked.width.min(screen.width),
            asked.height.min(screen.height),
        )
    })
}

/// The inside of `window` in points, or `None` while it is maximised or full screen, whose size is
/// the screen's rather than anybody's choice.
#[must_use]
pub fn of(window: &Window) -> Option<(u32, u32)> {
    if window.is_maximized() || window.fullscreen().is_some() {
        return None;
    }
    let inside = window.inner_size().to_logical::<u32>(window.scale_factor());
    Some((inside.width, inside.height))
}
