//! *About* in the list this window draws: what a document says of itself, and the line a person types
//! into in the row it is of (ADR 11314).

use pdf_render::DisplayList;
use viewer_host::{PanelRow, RowAction};

use super::{
    CARD_INK, CARD_PAPER, Chrome, Content, DIMMED, Listing, Marker, RESTRICTION_CURSOR, Row,
    Sidebar, Style, TEXT_SIZE, frame, rectangle, shared_row,
};

/// What one is typing of the document, in the row it stands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// Which entry, as [`RowAction::Type`] names it.
    pub key: String,
    /// What stands in the line.
    pub words: String,
    /// What stood in it at first.
    began: String,
    /// Whether nothing was typed yet, so that the first letter replaces what stands there.
    fresh: bool,
}

impl Sidebar {
    /// Offers the largest line of the first page as the title, or nothing
    /// (`viewer_host::about::title_offered`).
    pub fn offer_the_title(&mut self, line: Option<String>) {
        self.from_the_page = line;
    }

    /// Opens the row of `key` to type in, with `words` in the line.
    pub fn type_into(&mut self, key: &str, words: &str) {
        let began = self
            .said
            .take()
            .filter(|said| said.key == key)
            .map_or_else(|| words.to_owned(), |said| said.began);
        self.said = Some(Said {
            key: key.to_owned(),
            words: words.to_owned(),
            began,
            fresh: true,
        });
    }

    /// Whether a line of the list is typed into.
    #[must_use]
    pub const fn is_typed_into(&self) -> bool {
        self.said.is_some()
    }

    /// Adds `letters` to the line.
    pub fn typed(&mut self, letters: &str) {
        if let Some(said) = &mut self.said {
            if std::mem::take(&mut said.fresh) {
                said.words.clear();
            }
            said.words.push_str(letters);
        }
    }

    /// Takes the last letter of the line away, or all of it where all of it is marked.
    pub fn rub_out(&mut self) {
        if let Some(said) = &mut self.said {
            if std::mem::take(&mut said.fresh) {
                said.words.clear();
            } else {
                said.words.pop();
            }
        }
    }

    /// Marks the whole line, so that the next letter replaces it, or marks nothing.
    pub const fn mark_all(&mut self, all: bool) {
        if let Some(said) = &mut self.said {
            said.fresh = all;
        }
    }

    /// Closes the line without saying anything.
    pub fn say_nothing(&mut self) {
        self.said = None;
    }

    /// Closes the line, and what is to be said of the document: what stands in it where Enter was
    /// pressed, and only what was typed where it was left another way.
    pub fn say_it(&mut self, entered: bool) -> Option<RowAction> {
        let said = self.said.take()?;
        (entered || said.words != said.began).then_some(RowAction::Say {
            key: said.key,
            value: Some(said.words),
        })
    }

    /// Shuts what was open beneath the single things known: the list is of other things now.
    pub fn known_changed(&mut self) {
        self.known.retain(|at| *at == 0);
    }

    /// Shows or hides what is beneath the heading of the things known, or beneath one of them.
    pub(super) fn disclose_known(&mut self, at: usize) {
        if !self.known.insert(at) {
            self.known.remove(&at);
        }
    }

    /// What a document says of itself: the fields, what is asked about them, and all that is known.
    pub(super) fn about_rows(&self, content: Content<'_>, out: &mut Listing) {
        let rows = viewer_host::about::rows(
            content.information,
            content.metadata,
            self.from_the_page.as_deref(),
        );
        for row in &rows {
            let known = row.label == viewer_host::about::ALL_THAT_IS_KNOWN;
            let mut drawn = about_row(row, 0);
            if let RowAction::Type { key, .. } = &row.action {
                drawn.typed = self.said.clone().filter(|said| said.key == *key);
            }
            let open = !known || self.known.contains(&0);
            if known {
                drawn.marker = Marker::Known { at: 0, open };
            }
            out.push(drawn);
            if !open {
                continue;
            }
            for (at, under) in row.children.iter().enumerate() {
                let mut drawn = about_row(under, 1);
                let at = at.saturating_add(1);
                let open = self.known.contains(&at);
                if !under.children.is_empty() {
                    drawn.marker = Marker::Known { at, open };
                }
                out.push(drawn);
                if open {
                    for last in &under.children {
                        out.push(about_row(last, 2));
                    }
                }
            }
        }
    }
}

/// One row of them, `depth` in.
fn about_row(row: &PanelRow, depth: usize) -> Row {
    let mut drawn = shared_row(row);
    drawn.depth = depth;
    if row.action != RowAction::Inert {
        drawn.act = super::Act::Change(row.action.clone());
    }
    drawn
}

/// The line typed into, from `left` over `room`, its words standing on `baseline`: a frame, what stands
/// in it, and the place the next letter goes to.
pub(super) fn draw_the_line(
    list: &mut DisplayList,
    chrome: &Chrome,
    said: &Said,
    (left, room, baseline): (f32, f32, f32),
    scale: f32,
) {
    let size = TEXT_SIZE * scale;
    let (top, high) = (baseline - size, size * 1.35);
    rectangle(list, (left, top, room, high), CARD_PAPER);
    frame(list, (left, top, room, high), scale);
    let inner = room - 8.0 * scale;
    let width = |words: &str| chrome.width(words, size, Style::default());
    // While typing, the end is what one looks at.
    let mut words = said.words.as_str();
    while width(words) > inner {
        let mut rest = words.chars();
        if rest.next().is_none() {
            break;
        }
        words = rest.as_str();
    }
    let (from, end) = (left + 4.0 * scale, width(words));
    let (above, tall) = (top + 2.0 * scale, high - 4.0 * scale);
    if said.fresh {
        rectangle(list, (from, above, end, tall), RESTRICTION_CURSOR);
    }
    let ink = if words.is_empty() { DIMMED } else { CARD_INK };
    chrome.text(list, words, (from, baseline), size, Style::default(), ink);
    rectangle(list, (from + end + scale, above, scale, tall), CARD_INK);
}
