//! What this window's title bar says, composed in one place from every state it carries.
//!
//! **One composer**, as `viewer_host::native_window::WindowState::title_notes` is the toolkit
//! windows' one: a title written by two functions is whichever of them ran last, and each dropped
//! what only the other carried — the unsaved mark and Table 147's `/DisplayDocTitle` on one side,
//! the count of what the pages on screen could not draw (ADR 2290's declined pages among it) on
//! the other (review 2394, U01; ADR 8341).
//!
//! The pieces are the window's; the sentences are here, pure, so that what the title says of
//! each state is held by a test rather than by a window.

/// What the title says of a frame neither lane could draw: the processor was asked, after the
/// device, and could not put the page on the window either, so the area shows what was there
/// before. Said as such rather than as "drawn on the processor", which names a page that is not
/// on the screen (review 2394, U03; ADR 8341).
pub(crate) const NOT_DRAWN: &str = "this page could not be drawn";

/// The whole title: the unsaved mark, the document's name, the page's caption, the notes about
/// the drawing, and what the pages on screen could not draw — each after a dash, and nothing where
/// none holds.
///
/// `named` is already Table 147's choice (`App::named`): "the document title taken from the
/// dc:title element of the XMP metadata stream" where `/DisplayDocTitle` is true, the file's name
/// otherwise. `incomplete` is `(items, pages)` from `Query::Reports`, asked for every page on
/// screen; `None` or no items says nothing.
pub(crate) fn composed(
    dirty: bool,
    named: &str,
    caption: &str,
    notes: &str,
    incomplete: Option<(usize, usize)>,
) -> String {
    let mark = if dirty { "• " } else { "" };
    // No caption before the document is taken in, which is when a bar is in the title.
    let caption = if caption.is_empty() {
        String::new()
    } else {
        format!(" — {caption}")
    };
    let incomplete = match incomplete {
        Some((items, pages)) if items > 0 => {
            format!(" — incomplete: {items} item(s) not drawn on {pages} page(s) on screen")
        }
        _ => String::new(),
    };
    viewer_host::terminal::line(format_args!("{mark}{named}{caption}{notes}{incomplete}"))
}

/// ADR 1831's lane sentence for the window as it stands: a window whose surface is the
/// processor's, for want of a device or by `--cpu`, draws every page there and says so as the
/// toolkit windows say it ([`viewer_host::native_window::NO_DEVICE_TITLE`], ADR 3984); a window
/// with a device says what its last landed frame said, if anything (review 2394, U02; ADR 8341).
pub(crate) fn lane(no_device: bool, landed: Option<&str>) -> Option<&str> {
    if no_device {
        Some(viewer_host::native_window::NO_DEVICE_TITLE)
    } else {
        landed
    }
}

/// What the title says of one landed frame's lane: a frame neither lane drew first, then the
/// device's refusal, then the processor chosen as the faster lane, then page one finished from
/// its read. **A title is one line**, so a refusal in several takes its first, which names what
/// was refused (ADR 1962).
pub(crate) fn landed(
    refused: Option<&str>,
    fell_back: Option<&str>,
    chose: Option<String>,
    finished_ahead: bool,
) -> Option<String> {
    let first = |said: &str| said.lines().next().unwrap_or(said).to_owned();
    match (refused, fell_back, chose) {
        (Some(problem), ..) => Some(format!("{NOT_DRAWN}: {}", first(problem))),
        (None, Some(problem), _) => Some(format!(
            "drawn on the processor: the graphics device {}",
            first(problem)
        )),
        (None, None, Some(chose)) => Some(format!("drawn on the processor: {chose}")),
        (None, None, None) if finished_ahead => {
            Some("drawn on the processor while it was read".to_owned())
        }
        (None, None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// U01: an edit's unsaved mark and a page's count of what it could not draw are both in the
    /// title, whichever state changed last — ADR 1831's "said out loud in the title", and ADR
    /// 2290's declined pages, which reach the title only through the count.
    #[test]
    fn an_unsaved_document_keeps_its_count_of_what_was_not_drawn() {
        let title = composed(true, "Report", "page 1 of 2", "", Some((1, 1)));
        assert_eq!(
            title,
            "• Report — page 1 of 2 — incomplete: 1 item(s) not drawn on 1 page(s) on screen"
        );
    }

    /// U01's other half: the name is the one Table 147 chose, passed in, and an empty caption
    /// leaves no bare dash behind it.
    #[test]
    fn the_name_is_table_147s_and_an_empty_caption_says_nothing() {
        assert_eq!(
            composed(false, "dc:title", "", " — reading", Some((3, 2))),
            "dc:title — reading — incomplete: 3 item(s) not drawn on 2 page(s) on screen"
        );
        assert_eq!(composed(false, "a.pdf", "", "", Some((0, 0))), "a.pdf");
        assert_eq!(composed(false, "a.pdf", "", "", None), "a.pdf");
    }

    /// U02: a window on the processor's surface says ADR 3984's sentence whatever its last frame
    /// said, and a window with a device says its frame's.
    #[test]
    fn a_window_drawing_on_the_processor_for_want_of_a_device_says_so_in_its_title() {
        assert_eq!(
            lane(true, None),
            Some(viewer_host::native_window::NO_DEVICE_TITLE)
        );
        assert_eq!(
            lane(true, Some("drawn on the processor while it was read")),
            Some(viewer_host::native_window::NO_DEVICE_TITLE)
        );
        assert_eq!(lane(false, Some("x")), Some("x"));
        assert_eq!(lane(false, None), None);
    }

    /// U03: a frame the device refused and the processor then could not draw is not titled as
    /// drawn; the first line of the processor's refusal names why.
    #[test]
    fn a_frame_neither_lane_drew_is_not_titled_as_drawn() {
        let said = landed(
            Some("the raster could not be put on the window\nmore"),
            Some("refused the pipeline"),
            None,
            false,
        )
        .expect("a refused frame is said");
        assert_eq!(
            said,
            "this page could not be drawn: the raster could not be put on the window"
        );
        assert!(!said.contains("drawn on the processor"));
        assert_eq!(
            landed(None, Some("refused it\nbecause"), None, false).as_deref(),
            Some("drawn on the processor: the graphics device refused it")
        );
        assert_eq!(landed(None, None, None, false), None);
    }
}
