//! Annex O's `search`, as a bar a person types into and a colour over what it found.
//!
//! Two questions with two scopes, which is why the bar is not one loop: `Command::Find` reads the
//! *document* one page per step and this window pumps the steps, while `Query::Find` answers for
//! the page on the screen out of a readback that already exists. The first is what the note says
//! and the second is what the yellow shows.

use viewer_core::{Answer, Command, Find, FindDirection, Query};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use crate::trace::Topic;

/// How long a search goes between repaints of the find bar's progress count.
///
/// A choice with a measurement behind it — see [`App::searched`], which is where the numbers are —
/// and it belongs to this host alone: a native host repaints when its toolkit says to. Ten a
/// second is above what a person reads a moving count at and below what a present costs here,
/// so the progress indicator stays a fraction of the search rather than a multiple of it.
pub(crate) const SEARCH_PROGRESS: std::time::Duration = std::time::Duration::from_millis(100);

impl App {
    /// The find bar, where it is open.
    ///
    /// Across the whole window rather than only the page area, which is where both native hosts
    /// put theirs: a search is about the document and not about the page pane.
    pub(crate) fn find_list(&self, width: u32) -> Option<pdf_render::DisplayList> {
        let band = self.band_list(width)?;
        Some(viewer_ui::chrome::moved_down(band, self.tools_height()))
    }

    /// The band across the page's top, as it is at the window's.
    fn band_list(&self, width: u32) -> Option<pdf_render::DisplayList> {
        // The two bars share one band and are never up together, so the band is whichever is.
        if self.opener.shown {
            return self.opener_list(width);
        }
        if self.filing.files.is_some() {
            return self.filing_list(width);
        }
        let chrome = self.chrome.as_ref()?;
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        self.find.draw(chrome, width, scale)
    }

    /// Every occurrence of the find bar's string on the page being shown.
    ///
    /// Asked on every frame while the bar is open, because it is a query over a readback that
    /// already exists — `Query::Find` is this page and `Command::Find` is the document, and only
    /// the second interprets anything. Drawn *under* the selection, so that the occurrence a
    /// person is on reads as the one the selection colour is over.
    pub(crate) fn matches_list(
        &self,
        edge: (f32, f32),
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        if !self.find.shown || self.find.needle.is_empty() {
            return None;
        }
        let Answer::Found(occurrences) = self.viewer.query(Query::Find(&self.find.needle)) else {
            return None;
        };
        let mut quads: Vec<[f32; 8]> = occurrences.into_iter().flatten().collect();
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same
        // one addition `selection_list` makes.
        for quad in &mut quads {
            crate::app::place_in_the_window(quad, edge);
        }
        crate::overlays::highlight_list(&quads, MATCH, width, height)
    }

    /// The search `document` has running, whether it is in front or behind.
    pub(crate) fn search_of(
        &mut self,
        document: viewer_core::DocumentId,
    ) -> Option<&mut viewer_host::finding::Search> {
        if self.documents.focused() == document {
            return Some(&mut self.search);
        }
        self.documents
            .parked_mut(document)
            .map(|parked| &mut parked.search)
    }

    /// Takes the find bar away, where it is up, and forgets every search it began: in the document
    /// in front, in each tab behind it, and still waiting for a turn's read
    /// (`viewer_host::native_window::WindowState::forget_the_searches`, in this window).
    pub(crate) fn close_the_find_bar(&mut self) {
        if !self.find.shown {
            return;
        }
        self.find.toggle();
        self.search = viewer_host::finding::Search::default();
        for parked in self.documents.every_parked_mut() {
            parked.search = viewer_host::finding::Search::default();
            parked.finds.forget();
        }
        self.behind_the_turn
            .retain(|waiting| !matches!(waiting.command(), Some(Command::Find(_))));
        self.dispatch(Command::Find(Find::Stop));
    }

    /// A step of `document`'s search reported: what it found, and how much is left to read.
    ///
    /// A document that is not in front counts its own pages and says nothing here (ADR 9765).
    ///
    /// The sentence goes into the bar rather than only onto stdout, because a person watching a
    /// thousand-page document being read is the reason a step is one page.
    pub(crate) fn searched(
        &mut self,
        document: viewer_core::DocumentId,
        found: Option<&viewer_core::Found>,
        remaining: usize,
        wrapped: bool,
    ) {
        let front = self.documents.focused() == document;
        let Some(search) = self.search_of(document) else {
            return;
        };
        search.heard(remaining);
        if !front {
            return;
        }
        self.found_under_the_bar = found.is_some();
        self.find.went = found.is_some();
        self.find.note = match found {
            Some(found) => format!(
                "page {}{}",
                found.page.saturating_add(1),
                if wrapped { ", wrapped" } else { "" }
            ),
            None if remaining == 0 => "not in this document's text".to_owned(),
            None => format!("{remaining} page(s) left"),
        };
        if found.is_some() || remaining == 0 {
            viewer_host::tell!(
                "note: {}",
                viewer_host::finding::searched(self.search.needle(), found, remaining, wrapped)
            );
            // What the search left behind, which is the legible half of `viewer-core`'s readback
            // budget: a bound nobody can read is a bound nobody can check. Printed at the end of
            // a search rather than per step, because it changes by one entry a step and the flood
            // is what `--trace`'s topics exist to avoid (ADR 0227).
            if let Some(held) = self.viewer.readback_cache(document) {
                self.trace.say(
                    Topic::Search,
                    format_args!(
                        "search: readback cache holds {} page(s), {} of {} bytes,                          {} hit(s), {} miss(es), {} evicted",
                        held.pages,
                        held.bytes,
                        held.budget,
                        held.hits,
                        held.misses,
                        held.evicted
                    ),
                );
            }
        }
        // **Not on every step**, and the interval is measured rather than chosen. A redraw here is
        // a whole window presented, and under `Xvfb` with lavapipe that is about 13 ms — so
        // repainting once per page made a 1023-page sweep **19.25 s** of presenting a bar whose
        // text changes by one digit (ADR 0250). A step count would be a proxy for time calibrated
        // against one step cost, and `viewer-core`'s readback cache changes that cost: a repeated
        // sweep of ISO 32000-2 is 7.27 ms of searching, and 64 presents of a progress count make it
        // **0.51 s** in the window; the clock is the thing it was a proxy for, and it costs the
        // same on a cold sweep and nothing on a warm one (ADR 0256).
        let due = self
            .searched_at
            .is_none_or(|last| last.elapsed() >= SEARCH_PROGRESS);
        if found.is_some() || remaining == 0 {
            self.searched_at = None;
            self.redraw();
        } else if due {
            self.searched_at = Some(std::time::Instant::now());
            self.redraw();
        }
    }

    /// Scrolls the word a search just found out from under the find bar.
    ///
    /// The core brings a word found into the viewport, and in this window the bar lies over the
    /// viewport's top, where the two toolkits give theirs a band of its own. So a word the bar
    /// covers is brought down to stand its own height below it.
    ///
    /// **By no more than the page is scrolled**, as the core holds its own scroll: in a continuous
    /// view a step past the page's top makes the page before the current one, and *next* would
    /// then find the same word again. So a word within the bar's height of the top of any page
    /// stays under the bar until the reader scrolls or closes it (ADR 9770).
    pub(crate) fn clear_the_word_of_the_bar(&mut self) {
        if !std::mem::take(&mut self.found_under_the_bar) {
            return;
        }
        let Answer::Selected(selection) = self.viewer.query(Query::Selection) else {
            return;
        };
        let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
        for down in selection
            .quads
            .iter()
            .flat_map(|quad| quad.iter().skip(1).step_by(2))
        {
            top = top.min(*down);
            bottom = bottom.max(*down);
        }
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        // The bar begins beneath the row of tools, and the page beneath whatever has a row.
        let covered = self.find_covers(scale) + self.tools_height() - self.corner().1;
        if top >= covered || top > bottom {
            return;
        }
        let Answer::View(view) = self.viewer.query(Query::View) else {
            return;
        };
        let up = (top - (covered + (bottom - top))).max(-view.scroll.1.max(0.0));
        if up < 0.0 {
            self.dispatch(Command::Scroll { dx: 0.0, dy: up });
        }
    }

    /// The next place the bar's words stand anywhere in the document, or the one before; with
    /// nothing typed there is nothing to look for, so the bar is put up to ask what.
    pub(crate) fn find_again(&mut self, backward: bool) {
        if self.find.needle.is_empty() {
            if !self.find.shown {
                self.find.toggle();
                self.redraw();
            }
            return;
        }
        let needle = self.find.needle.clone();
        let direction = if backward {
            FindDirection::Backward
        } else {
            FindDirection::Forward
        };
        self.search = viewer_host::finding::Search::of(&needle);
        self.dispatch(Command::Find(Find::Start { needle, direction }));
    }

    /// A key press while the find bar is open. Answers whether the bar took it.
    ///
    /// Every printable key is a character of the string, which is what makes this the first
    /// branch in the key handler rather than the last. Enter is *next* and shift-Enter is
    /// *previous* — one keystroke for each direction, which is what every find bar has —
    /// and Escape closes the bar and forgets the plan.
    pub(crate) fn find_key(&mut self, key: &Key<&str>) -> bool {
        if self.key_on_a_switch(key) {
            self.redraw();
            return true;
        }
        match key {
            Key::Named(NamedKey::Escape) => {
                self.close_the_find_bar();
            }
            // The keys that search again work while the bar is up as they do on the page.
            Key::Named(NamedKey::Enter | NamedKey::F3) => {
                if self.find.needle.is_empty() {
                    return true;
                }
                self.find_again(self.shift);
            }
            Key::Character(text) if self.control && !self.alt => {
                if text.eq_ignore_ascii_case("g") {
                    self.find_again(self.shift);
                } else if text.eq_ignore_ascii_case("f") {
                    // The key that opens the bar asks for another word where it is open: what is
                    // typed next is that word and no end of the last one (ADR 11457).
                    self.find.needle.clear();
                    self.find.note.clear();
                }
            }
            Key::Named(NamedKey::Backspace) => {
                self.find.backspace();
                self.find.note.clear();
            }
            Key::Named(NamedKey::Space) => {
                self.find.typed(" ");
                self.find.note.clear();
            }
            Key::Character(text) if !text.is_empty() => {
                self.find.typed(text);
                self.find.note.clear();
            }
            // A key with no character and no meaning here — an arrow, a function key. Taken
            // anyway: while the bar has the keyboard, letting one through to turn the page would
            // move the document out from under the search a person is typing.
            _ => {}
        }
        self.redraw();
        true
    }
}

/// The colour every occurrence of a search string is washed in.
///
/// A paler yellow than [`overlays::SELECTION`](crate::overlays)'s blue, and washed over the page
/// as it is so that the glyphs underneath stay readable. **The colour is a
/// choice** — the standard describes no find bar and says nothing about what a match looks like —
/// and it is chosen to be a different *hue* from the selection rather than a different weight of
/// it, so that "where else the word is" and "which one you are on" cannot be confused at a glance.
/// The two native hosts made the other choice, one hue at two alphas, because a platform hands
/// them a selection colour and no second one; this host has no theme to ask and so may pick both.
const MATCH: pdf_render::Color = pdf_render::Color {
    r: 1.0,
    g: 0.87,
    b: 0.35,
    a: 1.0,
};
