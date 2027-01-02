//! The list of pages as a person chooses in it: where its rows are, which are drawn chosen, and the line under
//! them. What is chosen is [`viewer_host::page_choice::PageChoice`]'s to say.

use pdf_render::DisplayList;
use viewer_host::page_choice::{DropAt, Rectangle, edge_scroll};
use viewer_host::page_grid;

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

/// The line where dragged pages go, and the ground of their number.
const DROP: Color = Color {
    r: 0.13,
    g: 0.37,
    b: 0.73,
    a: 1.0,
};

/// What lies over a page that is cut.
const VEIL: Color = Color {
    a: 0.6,
    ..BACKGROUND
};

/// How much of the row at either side is beside the page, where a rectangle may begin.
const BESIDE: f32 = 0.2;

/// How far past an edge of the list a drag scrolls it each time the pointer moves, in logical pixels.
const EDGE_STEP: f32 = 16.0;

/// How much wider a place of the grid is than its page at least, in logical pixels.
const BETWEEN: f32 = 16.0;

/// How wide the slider for the size of the pages is, in logical pixels, and how far it stands from the edge.
const SLIDER: (f32, f32) = (160.0, 16.0);

/// A page before there is a picture of it: paper of the usual shape.
const A_SHEET: f32 = 0.71;

/// How much of the list is seen in a panel `height` device pixels high, in logical pixels.
fn tall(height: u32, scale: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's height in pixels, which is thousands"
    )]
    let height = height as f32;
    (height / scale.max(0.01) - TABS).max(0.0)
}

/// What of the list of pages a point is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnAPage {
    /// The page whose row it is.
    pub page: usize,
    /// It is beside the page's picture rather than on it.
    pub beside: bool,
}

/// A rectangle dragged round pages: its two corners, across the list and down the whole of it, in logical
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Band {
    from: (f32, f32),
    to: (f32, f32),
}

/// Where the pages stand in the list, or in its grid, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cells {
    /// How many beside one another.
    across: usize,
    /// What is left beside the first.
    left: f32,
    /// How wide and how high one place is.
    wide: f32,
    high: f32,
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

/// A place counted in pages as a length.
#[expect(
    clippy::cast_precision_loss,
    reason = "a page's number, which is thousands"
)]
const fn count(pages: usize) -> f32 {
    pages as f32
}

/// How many whole ones fit in a length.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "how many pages fit in a part of a window, which is not negative"
)]
fn whole(length: f32) -> usize {
    length.max(0.0) as usize
}

impl Cells {
    /// Where the place of `page` begins, across and down the whole list.
    fn of(self, page: usize) -> (f32, f32) {
        let across = self.across.max(1);
        (
            count(page.checked_rem(across).unwrap_or(0)).mul_add(self.wide, self.left),
            count(page.checked_div(across).unwrap_or(0)) * self.high,
        )
    }

    /// How high `pages` of them are.
    pub(super) fn extent(self, pages: usize) -> f32 {
        count(pages.div_ceil(self.across.max(1))) * self.high
    }

    /// The page whose place a point of the whole list is in, whether or not there is one.
    fn at(self, (across, down): (f32, f32)) -> Option<usize> {
        let column = whole((across - self.left) / self.wide.max(1.0));
        (across >= self.left && down >= 0.0 && column < self.across).then(|| {
            whole(down / self.high.max(1.0))
                .saturating_mul(self.across)
                .saturating_add(column)
        })
    }

    /// The pages whose places a rectangle touches, of `pages`.
    fn touched(self, band: Band, pages: usize) -> Vec<usize> {
        let (left, right) = (band.from.0.min(band.to.0), band.from.0.max(band.to.0));
        let (top, bottom) = (band.from.1.min(band.to.1), band.from.1.max(band.to.1));
        let rows = whole(top / self.high.max(1.0))..=whole(bottom / self.high.max(1.0));
        rows.flat_map(|row| {
            (0..self.across)
                .map(move |column| row.saturating_mul(self.across).saturating_add(column))
        })
        .take_while(|page| *page < pages)
        .filter(|page| {
            let (x, _) = self.of(*page);
            self.across == 1 || (x < right && x + self.wide > left)
        })
        .collect()
    }
}

impl Sidebar {
    /// The list of pages is the grid, `wide` logical pixels wide with pages whose longer side is `side`; or it
    /// is a list again, with nothing.
    pub fn stand_the_grid(&mut self, grid: Option<(f32, f32)>) {
        // No page is wider than the grid.
        self.grid = grid.map(|(wide, side)| (wide, side.min(wide - BETWEEN).max(1.0)));
    }

    /// Where the pages stand now.
    pub(super) fn cells(&self) -> Cells {
        let Some((all, side)) = self.grid else {
            return Cells {
                across: 1,
                left: 0.0,
                wide: self.wide(1.0),
                high: row(),
            };
        };
        let wide = side + BETWEEN;
        let across = whole(all / wide).max(1);
        Cells {
            across,
            left: count(across).mul_add(-wide, all).max(0.0) / 2.0,
            wide,
            high: TEXT_SIZE.mul_add(ROW_HEIGHT, side + BETWEEN / 2.0),
        }
    }

    /// How many pages stand beside one another.
    #[must_use]
    pub fn across(&self) -> usize {
        self.cells().across
    }

    /// The longer side of a page where the list stands now, in logical pixels.
    #[must_use]
    pub fn page_side(&self) -> f32 {
        self.grid
            .map_or_else(|| row() - TEXT_SIZE * ROW_HEIGHT, |(_, side)| side)
    }

    /// The pages in sight, with one row more at either end.
    pub(super) fn pages_in_sight(
        &self,
        pages: usize,
        height: u32,
        scale: f32,
    ) -> std::ops::Range<usize> {
        let cells = self.cells();
        let tall = tall(height, scale);
        let first = whole(self.scrolled() / cells.high).saturating_sub(1);
        let behind = whole((self.scrolled() + tall) / cells.high).saturating_add(2);
        let last = behind.saturating_mul(cells.across).min(pages);
        first.saturating_mul(cells.across).min(last)..last
    }

    /// The pages in sight and no others.
    #[must_use]
    pub fn pages_seen(&self, pages: usize, height: u32, scale: f32) -> std::ops::Range<usize> {
        let cells = self.cells();
        let first = whole(self.scrolled() / cells.high);
        let behind = whole((self.scrolled() + tall(height, scale)) / cells.high).saturating_add(1);
        let last = behind.saturating_mul(cells.across).min(pages);
        first.saturating_mul(cells.across).min(last)..last
    }

    /// The page of the grid a point of the window is on, as a row of the list would be.
    pub(super) fn in_the_grid(
        &self,
        at: (f32, f32),
        content: Content<'_>,
        scale: f32,
    ) -> Option<(usize, super::Row)> {
        let page = self.cells().at(self.in_the_list(at, scale))?;
        (page < content.page_count).then(|| {
            let mut row = super::Row::plain(0, String::new());
            row.act = Act::GoTo(page);
            (page, row)
        })
    }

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
        let cells = self.cells();
        let (x, y) = self.in_the_list(at, scale);
        let (left, top) = cells.of(page);
        let on_the_picture = y - top < cells.high - TEXT_SIZE * ROW_HEIGHT;
        let across = (x - left) / cells.wide.max(1.0);
        let beside = self.beside(page, content);
        Some(OnAPage {
            page,
            beside: on_the_picture && !(beside..=1.0 - beside).contains(&across),
        })
    }

    /// Which part of a page's place is beside it at either side.
    fn beside(&self, page: usize, content: Content<'_>) -> f32 {
        let Some((_, side)) = self.grid else {
            return BESIDE;
        };
        let shape = content
            .choice
            .and_then(|kept| kept.pictures.picture(page))
            .map_or(A_SHEET, |picture| {
                count(picture.width as usize) / count(picture.height.max(1) as usize)
            });
        let wide = side * shape.min(1.0);
        (1.0 - wide / (side + BETWEEN)) / 2.0
    }

    /// A point of the window across the list and down the whole of it, in logical pixels.
    #[must_use]
    pub fn in_the_list(&self, at: (f32, f32), scale: f32) -> (f32, f32) {
        let scale = scale.max(0.01);
        (at.0 / scale, at.1 / scale - TABS + self.scrolled())
    }

    /// The pages a rectangle touches, from `from` in the whole list to the pointer at `to`. Past an edge of the
    /// list it scrolls. The rectangle is drawn until [`Self::band_ends`].
    pub fn pages_to(
        &mut self,
        from: (f32, f32),
        to: (f32, f32),
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> Vec<usize> {
        self.scroll_at_an_edge(to.1, content, height, scale);
        let foot = TABS.mul_add(scale, tall(height, scale) * scale);
        let to = (to.0, to.1.clamp(TABS * scale, foot));
        let band = Band {
            from,
            to: self.in_the_list(to, scale),
        };
        self.band = Some(band);
        self.cells().touched(band, content.page_count)
    }

    /// Scrolls where the pointer is held past an edge of the list, at `down` of the window: whether it is.
    pub fn scroll_at_an_edge(
        &mut self,
        down: f32,
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> bool {
        let foot = (TABS + tall(height, scale) - self.foot(content)) * scale;
        let by = if down < TABS * scale {
            -EDGE_STEP
        } else if down > foot - 1.0 {
            EDGE_STEP
        } else {
            return false;
        };
        self.scroll(by, content, height, scale);
        true
    }

    /// The rectangle is finished.
    pub const fn band_ends(&mut self) {
        self.band = None;
    }

    /// The place of `page` in the part of the list that is seen, in logical pixels.
    fn place(&self, page: usize) -> Rectangle {
        let cells = self.cells();
        let (left, top) = cells.of(page);
        (left, top - self.scrolled(), cells.wide, cells.high)
    }

    /// Where pages held at `at` of the panel would go: nowhere beside the panel.
    #[must_use]
    pub fn drop_at(
        &self,
        at: (f32, f32),
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> Option<DropAt> {
        let (x, down) = self.in_the_list(at, scale);
        let wide = self.grid.map_or_else(|| self.wide(1.0), |(wide, _)| wide);
        if !(0.0..=wide).contains(&x) {
            return None;
        }
        let y = (down - self.scrolled()).clamp(0.0, tall(height, scale));
        let cells = self
            .pages_seen(content.page_count, height, scale)
            .map(|page| (page, self.place(page)));
        DropAt::near(cells, (x, y), self.across())
    }

    /// The pages chosen are dragged, with the pointer at this point of the panel; or nothing is.
    pub const fn carry(&mut self, at: Option<(f32, f32)>) {
        self.carried = at;
    }

    /// Scrolls on where pages are held `down` the panel near an edge of the list: whether it does.
    pub fn scroll_with_pages(
        &mut self,
        down: f32,
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> bool {
        let list = tall(height, scale) - self.foot(content);
        let before = self.scrolled();
        self.scroll(
            edge_scroll(down / scale.max(0.01) - TABS, list),
            content,
            height,
            scale,
        );
        self.scrolled().to_bits() != before.to_bits()
    }

    /// Draws the pages that are cut paler, and while pages are dragged the line where they go and how many they
    /// are beside the pointer.
    pub(super) fn draw_the_drag(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        content: Content<'_>,
        high: f32,
        scale: f32,
    ) {
        /// How thick the line is, in logical pixels.
        const THICK: f32 = 4.0;

        let Some(choice) = content.choice.map(|kept| kept.chosen) else {
            return;
        };
        let on_the_panel = |(x, y, wide, high): Rectangle| {
            (x * scale, (y + TABS) * scale, wide * scale, high * scale)
        };
        for page in choice.cut() {
            let place = on_the_panel(self.place(page));
            if place.1 < high && place.1 + place.3 > 0.0 {
                rectangle(list, place, VEIL);
            }
        }
        let Some((x, y)) = self.carried else {
            return;
        };
        if let Some(drop) = choice.drop_at() {
            let line = drop.line(self.place(drop.page), self.across(), THICK);
            rectangle(
                list,
                on_the_panel((line.0, line.1.max(0.0), line.2, line.3)),
                DROP,
            );
        }
        let (number, size) = (choice.carries().to_string(), TEXT_SIZE * scale);
        let letters = chrome.width(&number, size, Style::default());
        let all = self
            .grid
            .map_or_else(|| self.wide(scale), |(wide, _)| wide * scale);
        // Right of the pointer and below it, as far as the list goes.
        let (wide, tall) = (12.0_f32.mul_add(scale, letters), 1.5 * size);
        let left = 14.0_f32.mul_add(scale, x).min(all - wide).max(0.0);
        let top = 14.0_f32
            .mul_add(scale, y)
            .min(high - tall)
            .max(TABS * scale);
        rectangle(list, (left, top, wide, tall), DROP);
        let _ = chrome.text(
            list,
            &number,
            (left + (wide - letters) / 2.0, 1.1_f32.mul_add(size, top)),
            size,
            Style::default(),
            Color::WHITE,
        );
    }

    /// How many whole rows of pages the list shows.
    #[must_use]
    pub fn whole_pages(&self, height: u32, scale: f32) -> usize {
        whole(tall(height, scale) / self.cells().high).max(1)
    }

    /// Puts the keyboard on the row of `page` and brings it into sight.
    pub fn bring_the_page(&mut self, page: usize, content: Content<'_>, height: u32, scale: f32) {
        if self.cursor.replace(page) != Some(page) {
            self.into_sight(page, content, height, scale);
        }
    }

    /// Brings `page` into sight.
    pub fn into_sight(&mut self, page: usize, content: Content<'_>, height: u32, scale: f32) {
        let cells = self.cells();
        let (top, tall) = (
            cells.of(page).1 - self.scrolled(),
            tall(height, scale) - self.foot(content),
        );
        let by = if top < 0.0 {
            top
        } else {
            (top + cells.high - tall).clamp(0.0, top)
        };
        self.scroll(by, content, height, scale);
    }

    /// Draws the grid's pages in sight, those chosen on their ground, and the rectangle that is dragged.
    pub(super) fn draw_the_grid(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        content: Content<'_>,
        high: f32,
        scale: f32,
    ) {
        let (cells, size) = (self.cells(), TEXT_SIZE * scale);
        let top = |down: f32| (TABS + down - self.scrolled()) * scale;
        let first = whole(self.scrolled() / cells.high).saturating_mul(cells.across);
        for page in first..content.page_count {
            let (x, y) = cells.of(page);
            let (x, y) = (x * scale, top(y));
            if y > high {
                break;
            }
            let place = (x, y, cells.wide * scale, cells.high * scale);
            let chosen = content
                .choice
                .is_some_and(|kept| kept.chosen.is_chosen(page));
            if chosen || self.hovered == Some(page) {
                rectangle(list, place, if chosen { CHOSEN } else { super::HOVER });
            }
            if self.has_the_keyboard() && self.cursor == Some(page) {
                super::frame(list, place, scale);
            }
            self.draw_a_page(list, page, content, place, scale);
            let held = content.pages.and_then(|held| held.get(page));
            let name = held.map_or_else(
                || format!("Page {}", page.saturating_add(1)),
                |held| held.label.clone(),
            );
            let name = super::elide(chrome, &name, size, Style::default(), place.2 - 8.0 * scale);
            let wide = chrome.width(&name, size, Style::default());
            let _ = chrome.text(
                list,
                &name,
                (
                    x + (place.2 - wide) / 2.0,
                    TEXT_SIZE.mul_add(-ROW_HEIGHT * 0.3 * scale, y + place.3),
                ),
                size,
                Style::default(),
                Color::BLACK,
            );
        }
        if let Some(Band { from, to }) = self.band {
            let (left, right) = (from.0.min(to.0) * scale, from.0.max(to.0) * scale);
            let (upper, lower) = (top(from.1.min(to.1)), top(from.1.max(to.1)));
            super::frame(list, (left, upper, right - left, lower - upper), scale);
        }
    }

    /// One page in its `place`: its picture, or an empty sheet.
    fn draw_a_page(
        &self,
        list: &mut DisplayList,
        page: usize,
        content: Content<'_>,
        (x, y, wide, _): (f32, f32, f32, f32),
        scale: f32,
    ) {
        let side = self.page_side() * scale;
        let drawn = content.choice.and_then(|kept| kept.pictures.picture(page));
        let image = drawn
            .map(viewer_host::step_pictures::Small::image)
            .or_else(|| content.pages?.get(page)?.picture.clone());
        let (left, upper) = (x, BETWEEN.mul_add(scale / 2.0, y));
        let Some(image) = image else {
            let sheet = side * A_SHEET;
            let at = (left + (wide - sheet) / 2.0, upper, sheet, side);
            rectangle(list, at, super::HOVER);
            return;
        };
        let (w, h) = (
            count(image.width.max(1) as usize),
            count(image.height.max(1) as usize),
        );
        let fit = side / w.max(h);
        // One drawn for this size keeps its own pixels.
        let fit = if (fit - 1.0).abs() * w.max(h) < 1.5 {
            1.0
        } else {
            fit
        };
        let (w, h) = (w * fit, h * fit);
        let (left, upper) = (
            (left + (wide - w) / 2.0).round(),
            (upper + (side - h) / 2.0).round(),
        );
        list.push(pdf_render::Command::Image {
            image: image.into(),
            transform: pdf_render::Transform::new(w, 0.0, 0.0, -h, left, upper + h),
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        });
    }

    /// Where the slider for the size of the pages is, in a panel `height` high: its left, its middle and its
    /// length in device pixels.
    fn slider(&self, height: u32, scale: f32) -> Option<(f32, f32, f32)> {
        let (wide, _) = self.grid?;
        let long = SLIDER.0.min(wide / 2.0);
        let down = tall(height, scale) + TABS - TEXT_SIZE * ROW_HEIGHT / 2.0;
        Some(((wide - SLIDER.1 - long) * scale, down * scale, long * scale))
    }

    /// The size the slider says at a point of the panel, where the point is on it or `held` since it was.
    #[must_use]
    pub fn size_at(&self, at: (f32, f32), held: bool, height: u32, scale: f32) -> Option<f32> {
        let (left, middle, long) = self.slider(height, scale)?;
        let near = TEXT_SIZE * ROW_HEIGHT / 2.0 * scale;
        let on =
            (at.1 - middle).abs() <= near && (left - near..=left + long + near).contains(&at.0);
        let part = ((at.0 - left) / long.max(1.0)).clamp(0.0, 1.0);
        (on || held).then(|| (page_grid::MOST - page_grid::LEAST).mul_add(part, page_grid::LEAST))
    }

    /// How high the line under the list is, in logical pixels: none where it says nothing.
    pub(super) fn foot(&self, content: Content<'_>) -> f32 {
        let speaks = content
            .choice
            .is_some_and(|kept| kept.chosen.says().is_some());
        let says = self.shows_pages() && (speaks || self.grid.is_some());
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
        if high <= 0.0 {
            return;
        }
        let (width, size) = (self.wide(scale), TEXT_SIZE * scale);
        rectangle(list, (0.0, tall - high, width, high), BACKGROUND);
        rectangle(list, (0.0, tall - high, width, scale), EDGE);
        if let Some((_, side)) = self.grid {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a panel's height in pixels"
            )]
            let found = self.slider(tall as u32, scale);
            if let Some((left, middle, long)) = found {
                let part = (side - page_grid::LEAST) / (page_grid::MOST - page_grid::LEAST);
                let knob = long.mul_add(part.clamp(0.0, 1.0), left);
                rectangle(list, (left, middle - scale, long, 2.0 * scale), DIMMED);
                let half = 5.0 * scale;
                let knob = (knob - half, middle - half, 2.0 * half, 2.0 * half);
                rectangle(list, knob, Color::BLACK);
            }
        }
        let Some(says) = content.choice.and_then(|kept| kept.chosen.says()) else {
            return;
        };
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

        let choice = content.choice?.chosen;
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
