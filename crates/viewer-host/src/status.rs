//! What a status bar says about the pages on the screen, which is a sentence rather than a list.
//!
//! `viewer_core::Query::Reports` answers with one entry per page Table 29's arrangement is
//! showing, because a column shows several and a refusal belongs to one of them. What a host does
//! with that is put it somewhere a person reads, and the surfaces differ — a `GtkLabel`, a
//! `QStatusBar`, a title bar — while the **wording** does not, which is what this crate is for:
//! the third copy of a sentence is where two hosts stop agreeing about what they are saying (ADR
//! 0246).
//!
//! **This paragraph said "and a line of chrome" for the third host, and there is no such line.**
//! `viewer-ui` draws cards, a find bar, a sidebar and a choice list, and it has never had a status
//! band: what it does with [`on_screen`]'s subject is put a *count* of undrawn items in its title
//! bar, and what it does with the three sentences below is put them there too. Recorded rather
//! than tidied away, because a sentence in this crate that names a widget nobody built is exactly
//! the claim that goes stale here.
//!
//! The page is named because it has to be. Under `SinglePage` a note needs no attribution — there
//! is one page and it is the one being looked at — and under a column a bare "could not draw the
//! shading" is a sentence about one of four pages with nothing saying which.
//!
//! # The three sentences a slow draw needs
//!
//! [`still_drawing`], [`stopped_drawing`] and [`drew_after_all`] are the *warn* half of the
//! owner's "warn the user and allow the user to abort, however don't block", and they are here
//! rather than in a host for a reason the rest of this module only has by analogy: the first of
//! them names a **key**, and which key that is is [`crate::keys`]'s decision for all three windows
//! at once. A window offering a different key would be a window whose table had come apart from
//! its chrome.

use viewer_core::PageReports;

/// What the pages on the screen could not draw, worded for a status bar.
///
/// The empty string where nothing was reported, which is most documents' every page: a host says
/// nothing rather than saying that there is nothing to say. Pages are separated by ` · ` and a
/// page's own notes by `; `, so that the boundary between two pages is visible in one line.
#[must_use]
pub fn on_screen(pages: &[PageReports<'_>]) -> String {
    pages
        .iter()
        .filter(|page| !page.notes.is_empty())
        .map(|page| {
            format!(
                "page {}: {}",
                page.page.saturating_add(1),
                page.notes.join("; ")
            )
        })
        .collect::<Vec<String>>()
        .join(" · ")
}

/// What a title bar says while a signed document's signatures are being checked (ADR 10232): the
/// window's name is what an assistive technology reads, and a window with no status line has no
/// other place for it.
pub const CHECKING_SIGNATURES: &str = "signatures not checked yet";

/// Whether the signatures are still being checked after `Event::Reported` said `notes` of `page`,
/// for a window whose viewer is in another process; `was` is what held before.
///
/// Every sentence about the document comes with the report, so the first that is not
/// [`viewer_core::SIGNATURES_BEING_CHECKED`] ends the wait. A page's sentence says nothing of it.
#[must_use]
pub fn still_checking(was: bool, page: Option<usize>, notes: &[String]) -> bool {
    if page.is_some() || notes.is_empty() {
        return was;
    }
    notes
        .iter()
        .any(|note| note == viewer_core::SIGNATURES_BEING_CHECKED)
}

/// What a title bar says of the pages a draw of which left marks to the library's converter — the
/// title's half of ADR 2290, beside ADR 1831's lane sentence; `None` where no page's did.
///
/// A list of pages and not the sentences, which are long and name pixels: the core says each one
/// once, where the window says things, and the title says only that the page holds such a mark.
#[must_use]
pub fn declined_pages(pages: &std::collections::BTreeSet<usize>) -> Option<String> {
    let named: Vec<String> = pages
        .iter()
        .map(|page| page.saturating_add(1).to_string())
        .collect();
    match named.as_slice() {
        [] => None,
        [page] => Some(format!("fine edges drawn a little coarser on page {page}")),
        _ => Some(format!(
            "fine edges drawn a little coarser on pages {}",
            named.join(", ")
        )),
    }
}

/// What a window says about a draw that has outlasted [`crate::drawing::WARN`], and how to stop
/// it.
///
/// **The *warn* half of the owner's "warn the user and allow the user to abort, however don't
/// block"**, and it is here for this module's own reason: three windows, three widgets, and one
/// sentence — which matters more for this one than for the rest, because the sentence is what
/// tells a person that Escape has temporarily stopped meaning what it usually means
/// ([`crate::keys::Waiting`]). Three copies of it would be three windows disagreeing about which
/// key they were offering.
///
/// `page` names the page where the host draws them one at a time, which the two native windows do
/// ([`crate::drawing::Drawing`]); it is `None` where the unit of drawing is the whole view, which
/// is `viewer-ui`'s composing thread. Neither says *why* the draw is slow, and that is deliberate
/// — a magnified legitimate page and a document written to be expensive are indistinguishable
/// from here (`WARN` has the measurement), so the sentence is about the wait rather than about
/// the document.
#[must_use]
pub fn still_drawing(page: Option<usize>) -> String {
    let what = drawing_of(page);
    format!("{what} is taking a long time to draw — press Escape to stop drawing it")
}

/// What follows [`crate::loading::reading`]'s sentence where Escape ends the reading, as it ends a
/// draw past [`still_drawing`]'s.
pub const ESCAPE_ENDS_IT: &str = " — press Escape to stop reading it";

/// What follows [`still_drawing`]'s sentence, or the one about a page being read, where the key it
/// offers ends the worker that holds the person's unsaved changes: they are lost with it, and the
/// person decides knowing that.
pub const AND_LOSES: &str = "; what is not saved is lost then";

/// What a window says where a worker has long been reading the document in front, whose changes are not
/// saved where `loses`. Another page can be turned to meanwhile, and the key it offers ends the worker.
#[must_use]
pub fn still_reading(loses: bool) -> String {
    format!(
        "this is taking a long time to read, and you can turn to another page{ESCAPE_ENDS_IT}{}",
        if loses { AND_LOSES } else { "" }
    )
}

/// What a window says once the person has pressed the key [`still_drawing`] offered.
///
/// **It names what the abort costs, which is the part a person cannot see.** The page keeps
/// whatever picture it had and is not asked for again in this view — nothing is reported to
/// `viewer_core` for an abandoned draw, by trap 20 — so a reader who is told only that it stopped
/// would be left wondering whether the program had given up on the page for good. It draws again
/// as soon as the view changes, because a changed view is a new request.
#[must_use]
pub fn stopped_drawing(page: Option<usize>) -> String {
    let what = drawing_of(page);
    format!("stopped drawing {what} — it will be drawn again when the view changes")
}

/// What a window says where the draw it warned about finished before the person answered.
///
/// The retraction, and it exists because the warning is a sentence that stays on a status bar
/// until something replaces it: a window still offering Escape for a draw that has finished is
/// offering a key that would now clear the selection instead. Said only where [`still_drawing`]
/// was said, so an ordinary page turn is as silent as it ever was.
#[must_use]
pub fn drew_after_all(page: Option<usize>) -> String {
    let what = drawing_of(page);
    format!("{what} finished drawing after all")
}

/// What one of the three sentences above calls the thing being drawn.
///
/// A page where the host draws pages, the view where it draws views — written once because the
/// three sentences have to agree about it, which is this module's whole subject one size down.
fn drawing_of(page: Option<usize>) -> String {
    match page {
        Some(page) => format!("page {}", page.saturating_add(1)),
        None => "this view".to_owned(),
    }
}

/// What a window says when [`viewer_core::Event::OpenFailed`] arrives.
///
/// **One sentence, three windows, and it replaced an `exit(1)` in the third.** `viewer-ui` printed
/// this on `stderr` and left the process; the two native hosts each built their own version of the
/// line and stayed up. That is the shape ADR 0545 corrected for §7.6.4.1's password one round
/// earlier and deliberately did not widen — a window refusing the *environment* rather than
/// answering the document — and the argument is the same: a person who launched a viewer from a
/// desktop is told nothing at all by a process that is no longer there.
///
/// `named` is what the person asked for, not a path this crate went looking for: [`viewer_core`]'s
/// rule 2 is that the crate has no filesystem, so which file it was is the host's to say.
#[must_use]
pub fn cannot_open(named: &str, reason: &str) -> String {
    crate::terminal::line(format_args!("{named} could not be opened: {reason}"))
}

/// What a window says about a document that opened and has no pages in it.
///
/// **Not an error, and that is why it is a sentence rather than an exit.** §7.7.3.2 makes a page
/// tree's `/Count` "the number of leaf nodes (page objects) that are descendants of this node", and
/// states no floor on it; §7.7.2's `/Pages` is required and a tree with no leaves is a document
/// with nothing to show. So this program has read the file correctly and there is nothing on the
/// screen, which is exactly the case a reader most needs told — a blank window and a window with a
/// broken file behind it look identical.
#[must_use]
pub fn no_pages(named: &str) -> String {
    crate::terminal::line(format_args!(
        "{named} states no pages (§7.7.3.2's /Count is zero), so there is nothing to show"
    ))
}

/// What a title bar says of the §8.7.4.5.2 function shadings the graphics device declined and drew
/// from the processor's grid instead — the right picture, about four orders of magnitude slower
/// (ADR 0376) — or `None` where it declined none.
///
/// One line, as every title note is (ADR 1962), and the count alone: the terminal has said every ground in
/// full, and the device's words for one tell a person nothing. Shared by `quorra` and `quorra-confined`, which said
/// it only in their traces until review 2338's finding V04.
#[must_use]
pub fn function_shadings(grounds: &[String]) -> Option<String> {
    match grounds.len() {
        0 => None,
        1 => Some("a run of colours drawn without the graphics card".to_owned()),
        count => Some(format!(
            "{count} runs of colours drawn without the graphics card"
        )),
    }
}

#[cfg(test)]
mod tests {
    /// **A declined function shading is in the title**, not only in a trace (review 2338 finding
    /// V04, ADR 0376): one line whatever the device's ground, and none of the device's words.
    #[test]
    fn a_declined_function_shading_is_titled_in_one_line() {
        assert_eq!(super::function_shadings(&[]), None);
        let one = super::function_shadings(&["past the device's budget\nand more".to_owned()]);
        assert_eq!(
            one.as_deref(),
            Some("a run of colours drawn without the graphics card")
        );
        let two =
            super::function_shadings(&["first".to_owned(), "second".to_owned()]).expect("titled");
        assert_eq!(two, "2 runs of colours drawn without the graphics card");
    }

    use viewer_core::PageReports;

    use super::on_screen;

    /// Nothing to report is nothing said, which is what a status bar wants.
    #[test]
    fn a_screen_with_nothing_to_report_is_silent() {
        assert_eq!(on_screen(&[]), "");
        let quiet = [PageReports {
            page: 0,
            notes: (&[]).into(),
        }];
        assert_eq!(on_screen(&quiet), "");
    }

    /// Every page that reported is named, and a page that did not is not mentioned.
    ///
    /// The case this exists for is the middle one: under a column, page 3 reporting while pages 2
    /// and 4 do not must read as a sentence about page 3 — which is exactly what a host showing
    /// the *current* page's reports for the whole screen could not say.
    #[test]
    fn each_reporting_page_is_named_and_the_quiet_ones_are_not() {
        let second: Vec<String> = vec!["a shading this reader could not draw".to_owned()];
        let third: Vec<String> = vec!["one font".to_owned(), "one image".to_owned()];
        let pages = [
            PageReports {
                page: 1,
                notes: (&second).into(),
            },
            PageReports {
                page: 2,
                notes: (&third).into(),
            },
            PageReports {
                page: 3,
                notes: (&[]).into(),
            },
        ];
        assert_eq!(
            on_screen(&pages),
            "page 2: a shading this reader could not draw · page 3: one font; one image"
        );
    }
}
