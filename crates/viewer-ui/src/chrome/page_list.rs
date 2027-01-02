//! The list of pages as a person chooses in it: where its rows are, which are drawn chosen, and the line under
//! them. What is chosen is [`viewer_host::page_choice::PageChoice`]'s to say.

use std::ops::RangeInclusive;

use pdf_render::DisplayList;

use super::{
    Act, BACKGROUND, Chrome, Color, Content, DIMMED, EDGE, ROW_HEIGHT, Sidebar, Style, TABS,
    TEXT_SIZE, THUMBNAIL_UNITS, rectangle,
};

/// A chosen page's row.
pub(super) const CHOSEN: Color = Color {
    r: 0.72,
    g: 0.81,
    b: 0.95,
    a: 1.0,
};

/// How much of the row at either side is beside the page, where a rectangle may begin.
const BESIDE: f32 = 0.2;

/// How far past an edge of the list a drag scrolls it each time the pointer moves, in logical pixels.
const EDGE_STEP: f32 = 16.0;

/// What of the list of pages a point is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnAPage {
    /// The page whose row it is.
    pub page: usize,
    /// It is beside the page's picture rather than on it.
    pub beside: bool,
    /// How far down the whole list that is, in logical pixels.
    pub down: f32,
}

/// A page's row, in logical pixels.
fn row() -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a row's height in row units, which is THUMBNAIL_UNITS and is seven"
    )]
    let units = THUMBNAIL_UNITS as f32;
    TEXT_SIZE * ROW_HEIGHT * units
}

impl Sidebar {
    /// Which page's row `at` is on, where the list of pages is in front.
    #[must_use]
    pub fn page_at(&self, at: (f32, f32), content: Content<'_>, scale: f32) -> Option<OnAPage> {
        if !self.shows_pages() {
            return None;
        }
        let (_, found) = self.row_at(at, content, scale)?;
        let Act::GoTo(page) = found.act else {
            return None;
        };
        let wide = self.wide(scale);
        let down = self.down(at.1, scale);
        let in_the_row = down % row();
        let on_the_picture = in_the_row < row() - TEXT_SIZE * ROW_HEIGHT;
        let across = at.0 / wide.max(1.0);
        Some(OnAPage {
            page,
            beside: on_the_picture && !(BESIDE..=1.0 - BESIDE).contains(&across),
            down,
        })
    }

    /// How far down the whole list a point of the window is, in logical pixels.
    fn down(&self, at: f32, scale: f32) -> f32 {
        at / scale.max(0.01) - TABS + self.scrolled()
    }

    /// The pages between `from`, which is a place down the whole list, and the pointer at `to`. Past an edge
    /// of the list it scrolls.
    pub fn pages_to(
        &mut self,
        from: f32,
        to: f32,
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> RangeInclusive<usize> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's height in pixels, which is thousands"
        )]
        let foot = height as f32;
        if to < TABS * scale {
            self.scroll(-EDGE_STEP, content, height, scale);
        } else if to > foot {
            self.scroll(EDGE_STEP, content, height, scale);
        }
        let to = self.down(to.clamp(TABS * scale, foot), scale);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a place in a list from a point below its top, which is not negative"
        )]
        let at = |down: f32| (down.max(0.0) / row()) as usize;
        at(from.min(to))..=at(from.max(to))
    }

    /// How many whole rows of pages the list shows.
    #[must_use]
    pub fn whole_pages(&self, height: u32, scale: f32) -> usize {
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a window's height over a row's, neither negative"
        )]
        let shown = ((height as f32 / scale.max(0.01) - TABS).max(0.0) / row()) as usize;
        shown.max(1)
    }

    /// Puts the keyboard on the row of `page` and brings it into sight.
    pub fn bring_the_page(&mut self, page: usize, content: Content<'_>, height: u32, scale: f32) {
        if self.cursor.replace(page) == Some(page) {
            return;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page's number and a window's height, both thousands"
        )]
        let (top, tall) = (
            page as f32 * row() - self.scrolled(),
            height as f32 / scale.max(0.01) - TABS - self.foot(content),
        );
        let by = if top < 0.0 {
            top
        } else {
            (top + row() - tall).clamp(0.0, top)
        };
        self.scroll(by, content, height, scale);
    }

    /// How high the line under the list is, in logical pixels: none where it says nothing.
    pub(super) fn foot(&self, content: Content<'_>) -> f32 {
        let says = self.shows_pages() && content.choice.is_some_and(|choice| choice.len() > 1);
        if says { TEXT_SIZE * ROW_HEIGHT } else { 0.0 }
    }

    /// Draws that line over the foot of a panel `tall` high.
    pub(super) fn draw_the_foot(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        content: Content<'_>,
        tall: f32,
        scale: f32,
    ) {
        let high = self.foot(content) * scale;
        let Some(says) = content
            .choice
            .and_then(viewer_host::page_choice::PageChoice::says)
            .filter(|_| high > 0.0)
        else {
            return;
        };
        let (width, size) = (self.wide(scale), TEXT_SIZE * scale);
        rectangle(list, (0.0, tall - high, width, high), BACKGROUND);
        rectangle(list, (0.0, tall - high, width, scale), EDGE);
        let _ = chrome.text(
            list,
            &says,
            (8.0 * scale, tall - high * 0.3),
            size,
            Style::default(),
            DIMMED,
        );
    }

    /// The pages near the keyboard in words, with which of them are chosen and how many there are in all.
    pub(super) fn pages_aloud(&self, content: Content<'_>) -> Option<viewer_accessibility::Asked> {
        /// As many as are said before the keyboard and after it: a reader asks for the next as it moves on.
        const NEAR: usize = 10;

        let choice = content.choice?;
        let at = self.cursor.unwrap_or(0);
        let near = at.saturating_sub(NEAR)..at.saturating_add(NEAR).min(choice.pages());
        let parts = near
            .map(|page| {
                let name = content.pages.and_then(|held| held.get(page)).map_or_else(
                    || format!("Page {}", page.saturating_add(1)),
                    |held| held.label.clone(),
                );
                viewer_accessibility::Part::Row {
                    chosen: self.cursor == Some(page),
                    words: if choice.len() > 1 && choice.is_chosen(page) {
                        format!("{name}, chosen")
                    } else {
                        name
                    },
                }
            })
            .collect();
        let title = self.tab.label();
        Some(viewer_accessibility::Asked {
            title: choice
                .says()
                .map_or_else(|| title.to_owned(), |says| format!("{title}, {says}")),
            parts,
        })
    }
}
