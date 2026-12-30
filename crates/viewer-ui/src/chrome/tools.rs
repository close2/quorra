//! The row of tools above the page and the bar of a task beneath it, as the window that draws its own
//! controls draws them (ADRs 10761, 11297).
//!
//! What stands where, what is lit and what goes behind *more* are [`viewer_host::tools`]'s, for every
//! window. Here are the shapes. **The geometry is computed once and used twice**, to draw the buttons
//! and to say which one a press landed on, for [`super::ChoiceList`]'s reason.

use std::borrow::Cow;

use pdf_render::{Command, DisplayList, Size, Transform};
use viewer_accessibility::{Asked, Part};
use viewer_host::command_search::chord_words;
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::picture::PictureSize;
use viewer_host::tools::{Lit, Look, MORE, PAGE_TIP, Place, SIZE_TIP, TASK_TIP, TASKS, fit};

use super::commands::{Rectangle, draw_picture_of, within};
use super::{
    BACKGROUND, CARD_INK, CARD_PAPER, Chrome, DIMMED, EDGE, HOVER, RESTRICTION_CURSOR, Style,
    TEXT_SIZE, rectangle, wrap,
};
use crate::winit_input::SYSTEM;

/// How tall the row and the bar each are, in logical pixels, the line at their foot among them.
pub const TOOLS_HEIGHT: f32 = 38.0;

/// How tall a button is.
const BUTTON: f32 = 30.0;

/// The room inside a button beside its picture and its words.
const PADDING: f32 = 6.0;

/// The room between two things, and at the ends of the row.
const GAP: f32 = 2.0;

/// How wide a line between groups is, with the room beside it.
const LINE: f32 = 9.0;

/// How wide the field with the page's number is: room for a name of eight letters.
const PAGE_FIELD: f32 = 64.0;

/// How wide the field with the size is: room for *100% · Fit Page*.
const SIZE_FIELD: f32 = 116.0;

/// How wide the mark is that says a button opens a list.
const ARROW: f32 = 14.0;

/// How wide the words about a button may be before they go on beneath.
const TIP: f32 = 320.0;

/// The colour round a field whose words mean nothing.
const REFUSED: pdf_render::Color = pdf_render::Color {
    r: 0.77,
    g: 0.17,
    b: 0.12,
    a: 1.0,
};

/// One thing a person can press or bring the keyboard to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolPart {
    /// A place of the row or the bar.
    At(Place),
    /// The arrow that opens the list of sizes.
    Sizes,
    /// The button at the end.
    More,
}

/// A field one is typing into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedField {
    /// Which: [`Place::Page`] or [`Place::Size`].
    pub place: Place,
    /// What stands in it.
    pub words: String,
    /// Whether nothing was typed yet, so that the first letter replaces what stands there.
    pub fresh: bool,
    /// Why what was typed means nothing.
    pub refused: Option<String>,
}

/// The row or the bar as it stands.
#[derive(Debug, Clone)]
pub struct ToolStrip<'a> {
    /// What a screen reader calls it.
    pub name: &'static str,
    /// What stands in it.
    pub places: Vec<Place>,
    /// Whether *more* stands however wide the window is.
    pub more: bool,
    /// What the buttons and the fields show.
    pub look: &'a Look,
    /// The field one is typing into, if one is.
    pub typed: Option<&'a TypedField>,
    /// What the keyboard is on.
    pub chosen: Option<ToolPart>,
    /// What the pointer is on.
    pub over: Option<ToolPart>,
}

/// Where the row or the bar stands, in device pixels of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripPlace {
    /// Its left edge.
    pub left: f32,
    /// Its upper edge.
    pub top: f32,
    /// How wide it is.
    pub width: f32,
    /// The display's device pixels for each logical one.
    pub scale: f32,
}

/// Where everything of a strip is.
struct Laid {
    /// What can be pressed, from the left.
    parts: Vec<(ToolPart, Rectangle)>,
    /// The left edge of each line between groups.
    lines: Vec<f32>,
    /// What had no room.
    hidden: Vec<Place>,
}

/// `list` with everything in it `by` device pixels further down.
///
/// For what this window draws itself, which is made of fills, strokes and pictures without clips.
#[must_use]
pub fn moved_down(list: DisplayList, by: f32) -> DisplayList {
    if by <= 0.0 {
        return list;
    }
    let mut moved = DisplayList::new(list.page_size);
    for command in list.commands() {
        let mut command = command.clone();
        if let Command::Fill { transform, .. }
        | Command::Stroke { transform, .. }
        | Command::Image { transform, .. } = &mut command
        {
            *transform = transform.then(Transform::translate(0.0, by));
        }
        moved.push(command);
    }
    moved
}

/// The size of the words.
fn words_size(scale: f32) -> f32 {
    (TEXT_SIZE + 1.0) * scale
}

/// The entry a place is the button of.
fn entry_of(place: Place, look: &Look) -> Option<&'static Entry> {
    match place {
        Place::Command(index) => ENTRIES.get(index),
        Place::Hand => look.apart.and_then(|index| ENTRIES.get(index)),
        _ => None,
    }
}

/// The picture of a place and the words beside it.
fn face(place: Place, look: &Look) -> (Option<&'static str>, Option<&'static str>) {
    match place {
        Place::Menu(menu) => (Some(menu.label), Some(menu.label)),
        Place::Task => (None, Some(look.task.title())),
        _ => match entry_of(place, look) {
            Some(entry) => (
                Some(entry.label),
                (!viewer_host::tools::stands_without_words(entry)).then_some(entry.label),
            ),
            None => (None, None),
        },
    }
}

impl ToolStrip<'_> {
    /// How a command stands.
    fn lit(&self, place: Place) -> Option<Lit> {
        match place {
            Place::Command(index) => self.look.lit.iter().find(|lit| lit.entry == index).copied(),
            Place::Hand => self.look.apart.map(|entry| Lit {
                entry,
                dimmed: None,
                on: true,
            }),
            _ => None,
        }
    }

    /// How wide a place is, in device pixels.
    fn wide(&self, place: Place, chrome: &Chrome, scale: f32) -> f32 {
        let size = words_size(scale);
        let words = |words: &str| chrome.width(words, size, Style::default());
        match place {
            Place::Line => LINE * scale,
            Place::Page => (PAGE_FIELD + 3.0 * PADDING) * scale + words(&self.look.page.beside),
            Place::Size => (SIZE_FIELD + ARROW + 2.0 * GAP) * scale,
            // As wide for each task, so that nothing beside it moves as another is chosen.
            Place::Task => {
                let widest = TASKS
                    .iter()
                    .map(|task| words(task.title()))
                    .fold(0.0, f32::max);
                widest + (ARROW + 2.0 * PADDING) * scale
            }
            Place::Command(_) | Place::Menu(_) | Place::Hand => {
                let (picture, beside) = face(place, self.look);
                if picture.is_none() {
                    return 0.0;
                }
                let beside = beside.map_or(0.0, |beside| words(beside) + PADDING * scale);
                let arrow = if matches!(place, Place::Menu(_)) {
                    ARROW * scale
                } else {
                    0.0
                };
                (PictureSize::Row.extent() + 2.0 * PADDING) * scale + beside + arrow
            }
            Place::Space | Place::File | Place::Tabs | Place::Search => 0.0,
        }
    }

    /// Where everything is.
    fn laid_out(&self, chrome: &Chrome, place: StripPlace) -> Laid {
        let scale = place.scale;
        let gap = GAP * scale;
        let more = BUTTON * scale + gap;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a button's width and a window's in pixels, which are thousands"
        )]
        let whole = |pixels: f32| pixels.ceil() as i32;
        let widths: Vec<f32> = self
            .places
            .iter()
            .map(|place| match self.wide(*place, chrome, scale) {
                0.0 => 0.0,
                wide => wide.ceil() + gap,
            })
            .collect();
        let whole_widths: Vec<i32> = widths.iter().map(|wide| whole(*wide)).collect();
        let room = place.width - 3.0 * gap;
        let stays = if self.more {
            fit(&self.places, &whole_widths, whole(room - more), 0)
        } else {
            fit(&self.places, &whole_widths, whole(room), whole(more))
        };
        let hidden: Vec<Place> = self
            .places
            .iter()
            .zip(&stays)
            .filter(|(place, stays)| !**stays && !matches!(place, Place::Line | Place::Space))
            .map(|(place, _)| *place)
            .collect();
        let has_more = self.more || !hidden.is_empty();
        let taken: f32 = widths
            .iter()
            .zip(&stays)
            .filter_map(|(wide, stays)| stays.then_some(wide))
            .sum();
        let spare = (room - if has_more { more } else { 0.0 } - taken).max(0.0);
        let mut laid = Laid {
            parts: Vec::new(),
            lines: Vec::new(),
            hidden,
        };
        let top = place.top + (TOOLS_HEIGHT - 1.0 - BUTTON) / 2.0 * scale;
        let tall = BUTTON * scale;
        let mut left = place.left + 2.0 * gap;
        for ((at, wide), stays) in self.places.iter().zip(&widths).zip(&stays) {
            if !stays {
                continue;
            }
            match at {
                Place::Space => left += spare,
                Place::Line => laid.lines.push(left + (wide - gap) / 2.0),
                Place::Size => {
                    let field = SIZE_FIELD * scale;
                    laid.parts
                        .push((ToolPart::At(*at), (left, top, field, tall)));
                    laid.parts.push((
                        ToolPart::Sizes,
                        (left + field, top, ARROW * scale + gap, tall),
                    ));
                }
                _ if *wide > 0.0 => {
                    laid.parts
                        .push((ToolPart::At(*at), (left, top, wide - gap, tall)));
                }
                _ => {}
            }
            left += wide;
        }
        if has_more {
            // At the far end, where every program has it.
            let at = place.left + place.width - more - gap;
            laid.parts
                .push((ToolPart::More, (at.max(left), top, BUTTON * scale, tall)));
        }
        laid
    }

    /// What had no room and stands behind *more*.
    #[must_use]
    pub fn hidden(&self, chrome: &Chrome, place: StripPlace) -> Vec<Place> {
        self.laid_out(chrome, place).hidden
    }

    /// What the keyboard goes through, in its order.
    #[must_use]
    pub fn stops(&self, chrome: &Chrome, place: StripPlace) -> Vec<ToolPart> {
        let laid = self.laid_out(chrome, place);
        laid.parts.into_iter().map(|(part, _)| part).collect()
    }

    /// Where `part` is, in device pixels of the window.
    #[must_use]
    pub fn place_of(
        &self,
        part: ToolPart,
        chrome: &Chrome,
        place: StripPlace,
    ) -> Option<(f32, f32, f32, f32)> {
        self.laid_out(chrome, place)
            .parts
            .into_iter()
            .find_map(|(at, rectangle)| (at == part).then_some(rectangle))
    }

    /// What is at `at`, in the window's device pixels: `Some(None)` between two things, and `None`
    /// beside the strip.
    #[must_use]
    pub fn part_at(
        &self,
        at: (f32, f32),
        chrome: &Chrome,
        place: StripPlace,
    ) -> Option<Option<ToolPart>> {
        let ground = (
            place.left,
            place.top,
            place.width,
            TOOLS_HEIGHT * place.scale,
        );
        within(ground, at).then(|| {
            let laid = self.laid_out(chrome, place);
            laid.parts
                .into_iter()
                .find_map(|(part, rectangle)| within(rectangle, at).then_some(part))
        })
    }

    /// A strip's ground with nothing on it, which is what a first frame has in its place.
    #[must_use]
    pub fn ground(place: StripPlace, window: (u32, u32)) -> DisplayList {
        let mut list = empty(window);
        let edge = place.scale.max(1.0);
        let tall = TOOLS_HEIGHT * place.scale;
        rectangle(
            &mut list,
            (place.left, place.top, place.width, tall),
            BACKGROUND,
        );
        rectangle(
            &mut list,
            (place.left, place.top + tall - edge, place.width, edge),
            EDGE,
        );
        list
    }

    /// The strip, in a window of this extent.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, place: StripPlace, window: (u32, u32)) -> DisplayList {
        let mut list = Self::ground(place, window);
        let scale = place.scale;
        let edge = scale.max(1.0);
        let tall = TOOLS_HEIGHT * scale;
        let laid = self.laid_out(chrome, place);
        for line in &laid.lines {
            let middle = place.top + PADDING * scale;
            rectangle(
                &mut list,
                (*line, middle, edge, tall - 2.0 * PADDING * scale),
                EDGE,
            );
        }
        for (part, at) in &laid.parts {
            self.draw_part(&mut list, chrome, scale, *part, *at);
        }
        list
    }

    /// One thing of the strip.
    fn draw_part(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        scale: f32,
        part: ToolPart,
        at: Rectangle,
    ) {
        let (x, y, wide, tall) = at;
        let edge = scale.max(1.0);
        let size = words_size(scale);
        let baseline = y + tall / 2.0 + size * 0.35;
        if let ToolPart::At(field @ (Place::Page | Place::Size)) = part {
            self.draw_field(list, chrome, scale, field, at);
            return;
        }
        let place = match part {
            ToolPart::At(place) => Some(place),
            ToolPart::Sizes | ToolPart::More => None,
        };
        let lamp = place.and_then(|place| self.lit(place));
        let on = lamp.is_some_and(|lamp| lamp.on);
        if self.chosen == Some(part) {
            rectangle(list, at, RESTRICTION_CURSOR);
        } else if on || self.over == Some(part) {
            rectangle(list, at, HOVER);
        }
        if on {
            // Beneath the picture too, so that it is seen without telling two greys apart.
            let bar = 3.0 * scale;
            rectangle(list, (x, y + tall - bar, wide, bar), CARD_INK);
        }
        let faint = lamp.is_some_and(|lamp| lamp.dimmed.is_some());
        let square = PictureSize::Row.extent() * scale;
        let picture_at = |left: f32| (left, y + (tall - square) / 2.0);
        match part {
            ToolPart::Sizes => arrow(list, (x + wide / 2.0, y + tall / 2.0), scale),
            ToolPart::More => {
                let corner = picture_at(x + (wide - square) / 2.0);
                draw_picture_of(list, MORE, corner, scale, false, PictureSize::Row);
            }
            ToolPart::At(place) => {
                let (picture, words) = face(place, self.look);
                let mut left = x + PADDING * scale;
                if let Some(picture) = picture {
                    draw_picture_of(
                        list,
                        picture,
                        picture_at(left),
                        scale,
                        faint,
                        PictureSize::Row,
                    );
                    left += square + PADDING * scale;
                }
                if let Some(words) = words {
                    let ink = if faint { DIMMED } else { CARD_INK };
                    chrome.text(list, words, (left, baseline), size, Style::default(), ink);
                }
                if matches!(place, Place::Menu(_) | Place::Task) {
                    let middle = x + wide - (ARROW / 2.0 + GAP) * scale;
                    arrow(list, (middle, y + tall / 2.0), scale);
                }
                if place == Place::Task && self.chosen != Some(part) {
                    for side in [
                        (x, y, wide, edge),
                        (x, y + tall - edge, wide, edge),
                        (x, y, edge, tall),
                        (x + wide - edge, y, edge, tall),
                    ] {
                        rectangle(list, side, EDGE);
                    }
                }
            }
        }
    }

    /// The field with the page's number or with the size.
    fn draw_field(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        scale: f32,
        field: Place,
        (x, y, wide, tall): Rectangle,
    ) {
        let edge = scale.max(1.0);
        let size = words_size(scale);
        let baseline = y + tall / 2.0 + size * 0.35;
        let typed = self.typed.filter(|typed| typed.place == field);
        let (shown, box_wide) = if field == Place::Page {
            (&self.look.page.shown, PAGE_FIELD * scale)
        } else {
            (&self.look.size.shown, wide)
        };
        let ring = if typed.is_some_and(|typed| typed.refused.is_some()) {
            REFUSED
        } else if typed.is_some() || self.chosen == Some(ToolPart::At(field)) {
            CARD_INK
        } else {
            EDGE
        };
        let (inset, high) = (3.0 * scale, tall - 6.0 * scale);
        rectangle(list, (x, y + inset, box_wide, high), ring);
        let inside = (
            x + edge,
            y + inset + edge,
            box_wide - 2.0 * edge,
            high - 2.0 * edge,
        );
        rectangle(list, inside, CARD_PAPER);
        let left = x + PADDING * scale;
        let room = box_wide - 2.0 * PADDING * scale;
        let words = typed.map_or(shown.as_str(), |typed| typed.words.as_str());
        // While typing, the end is what one looks at.
        let mut words: Cow<'_, str> = Cow::Borrowed(words);
        let width = |words: &str| chrome.width(words, size, Style::default());
        if typed.is_some() {
            while width(&words) > room {
                let mut rest = words.chars();
                if rest.next().is_none() {
                    break;
                }
                words = Cow::Owned(rest.as_str().to_owned());
            }
        } else if width(&words) > room {
            words = Cow::Owned(super::elide(chrome, &words, size, Style::default(), room));
        }
        let end = width(&words);
        if typed.is_some_and(|typed| typed.fresh) {
            let selected = (left, y + inset + 3.0 * edge, end, high - 6.0 * edge);
            rectangle(list, selected, RESTRICTION_CURSOR);
        }
        chrome.text(
            list,
            &words,
            (left, baseline),
            size,
            Style::default(),
            CARD_INK,
        );
        if typed.is_some() {
            let caret = (
                left + end + edge,
                y + inset + 3.0 * edge,
                edge,
                high - 6.0 * edge,
            );
            rectangle(list, caret, CARD_INK);
        }
        if field == Place::Page {
            chrome.text(
                list,
                &self.look.page.beside,
                (x + box_wide + PADDING * scale, baseline),
                size,
                Style::default(),
                DIMMED,
            );
        }
    }

    /// What `part` is called and what it does, for one who rests on it: a picture says neither.
    #[must_use]
    pub fn tip(&self, part: ToolPart) -> (String, String) {
        let place = match part {
            ToolPart::Sizes => return ("Sizes".to_owned(), SIZE_TIP.to_owned()),
            ToolPart::More if self.more && self.places.contains(&Place::Page) => {
                return (
                    "More".to_owned(),
                    "Every command of the program, found by a word of its name.".to_owned(),
                );
            }
            ToolPart::More => {
                return (
                    "More".to_owned(),
                    "The other commands of this task.".to_owned(),
                );
            }
            ToolPart::At(place) => place,
        };
        let refused = self
            .typed
            .filter(|typed| typed.place == place)
            .and_then(|typed| typed.refused.clone());
        match place {
            Place::Page => (
                "Page".to_owned(),
                refused.unwrap_or_else(|| PAGE_TIP.to_owned()),
            ),
            Place::Size => (
                "Size".to_owned(),
                refused.unwrap_or_else(|| SIZE_TIP.to_owned()),
            ),
            Place::Task => ("Task".to_owned(), TASK_TIP.to_owned()),
            Place::Menu(menu) => (menu.label.to_owned(), menu.tip.to_owned()),
            _ => {
                let Some(entry) = entry_of(place, self.look) else {
                    return (String::new(), String::new());
                };
                let name = match entry.chord(SYSTEM) {
                    Some(chord) => format!("{} ({})", entry.label, chord_words(chord)),
                    None => entry.label.to_owned(),
                };
                let about = match self.lit(place).and_then(|lit| lit.dimmed) {
                    Some(why) => why.to_owned(),
                    None => entry.tip_with(&self.look.steps).into_owned(),
                };
                (name, about)
            }
        }
    }

    /// The words about `part` beneath it, in a window of this extent.
    #[must_use]
    pub fn draw_tip(
        &self,
        part: ToolPart,
        chrome: &Chrome,
        place: StripPlace,
        window: (u32, u32),
    ) -> Option<DisplayList> {
        let under = self.place_of(part, chrome, place)?;
        let (name, about) = self.tip(part);
        let scale = place.scale;
        let size = words_size(scale);
        let edge = scale.max(1.0);
        let pad = PADDING * scale;
        let mut list = empty(window);
        let room = (TIP * scale).min(list.page_size.width - 4.0 * pad);
        let lines = wrap(chrome, &about, size, room);
        let wide = if lines.len() > 1 {
            room
        } else {
            chrome
                .width(&about, size, Style::default())
                .max(chrome.width(&name, size, BOLD))
        } + 2.0 * pad;
        let step = size * 1.3;
        #[expect(clippy::cast_precision_loss, reason = "a handful of lines of words")]
        let tall = step * (lines.len() as f32 + 1.0) + 2.0 * pad;
        let x = under.0.min(list.page_size.width - wide - edge).max(edge);
        let y = under.1 + under.3 + pad;
        rectangle(
            &mut list,
            (x - edge, y - edge, wide + 2.0 * edge, tall + 2.0 * edge),
            DIMMED,
        );
        rectangle(&mut list, (x, y, wide, tall), CARD_PAPER);
        let mut baseline = y + pad + size;
        chrome.text(&mut list, &name, (x + pad, baseline), size, BOLD, CARD_INK);
        for line in &lines {
            baseline += step;
            let at = (x + pad, baseline);
            chrome.label(&mut list, line, at, size, Style::default(), CARD_INK);
        }
        Some(list)
    }

    /// The strip in words, while the keyboard is on it.
    #[must_use]
    pub fn aloud(&self, chrome: &Chrome, place: StripPlace) -> Asked {
        let parts = self.stops(chrome, place).into_iter().map(|part| {
            let chosen = self.chosen == Some(part);
            let field = match part {
                ToolPart::At(Place::Page) => Some(("Page", &self.look.page.shown)),
                ToolPart::At(Place::Size) => Some(("Size", &self.look.size.shown)),
                _ => None,
            };
            if let (Some((name, shown)), Some(typed)) = (field, self.typed)
                && ToolPart::At(typed.place) == part
            {
                let refused = typed.refused.as_deref().unwrap_or_default();
                let shows = if typed.words.is_empty() {
                    shown
                } else {
                    &typed.words
                };
                return Part::Entry {
                    name: format!("{name} {refused}").trim_end().to_owned(),
                    shows: shows.clone(),
                    password: false,
                };
            }
            let (name, _) = self.tip(part);
            let says = match part {
                ToolPart::At(Place::Page) => {
                    format!("{name}: {} {}", self.look.page.shown, self.look.page.beside)
                }
                ToolPart::At(Place::Size) => format!("{name}: {}", self.look.size.shown),
                ToolPart::At(Place::Task) => format!("{name}: {}", self.look.task.title()),
                ToolPart::At(place) => match self.lit(place) {
                    Some(Lit {
                        dimmed: Some(why), ..
                    }) => format!("{name}, not available: {why}"),
                    Some(Lit { on: true, .. }) => format!("{name}, on"),
                    _ => name,
                },
                ToolPart::Sizes | ToolPart::More => name,
            };
            Part::Row {
                words: says,
                chosen,
            }
        });
        Asked {
            title: self.name.to_owned(),
            parts: parts.collect(),
        }
    }
}

/// The words a tip begins with.
const BOLD: Style = Style {
    bold: true,
    italic: false,
};

/// A list of a window of this extent with nothing in it.
fn empty((width, height): (u32, u32)) -> DisplayList {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent in pixels, which is thousands"
    )]
    DisplayList::new(Size::new(width as f32, height as f32))
}

/// The mark that says a list opens beneath, its middle at `at`.
fn arrow(list: &mut DisplayList, (x, y): (f32, f32), scale: f32) {
    let (wide, tall) = (3.5 * scale, 2.0 * scale);
    super::outline_of(
        list,
        &[(x - wide, y - tall), (x + wide, y - tall), (x, y + tall)],
        CARD_INK,
    );
}

#[cfg(test)]
mod tests {
    use viewer_host::menu::Task;
    use viewer_host::tools::{Around, Lamp, Look, Place, TASKS, Tools, bar, layout, look_of};

    use super::{StripPlace, TOOLS_HEIGHT, ToolPart, ToolStrip, TypedField};
    use crate::chrome::Chrome;
    use crate::winit_input::SYSTEM;

    /// What the tools of a window with no document show.
    fn look(task: Task) -> Look {
        let mut tools = Tools::default();
        tools.task = task;
        let viewer = viewer_core::Viewer::new(800, 600, 1.0);
        let around = Around {
            viewer: &viewer,
            steps: viewer_host::past::Steps::default(),
            display: 1.0,
            panel: false,
        };
        let lamp = |_: &viewer_host::menu::Entry| Lamp {
            dimmed: None,
            on: false,
        };
        look_of(&tools, None, SYSTEM, &around, &lamp)
    }

    fn row(look: &Look) -> ToolStrip<'_> {
        ToolStrip {
            name: "Tools",
            places: layout(SYSTEM).row,
            more: true,
            look,
            typed: None,
            chosen: None,
            over: None,
        }
    }

    fn across(width: f32, scale: f32) -> StripPlace {
        StripPlace {
            left: 0.0,
            top: 0.0,
            width: width * scale,
            scale,
        }
    }

    /// In a wide window everything stands, in a narrow one the page's number goes last, and nothing
    /// lies over another or outside the row at any width.
    #[test]
    fn nothing_overlaps_at_any_width() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let look = look(Task::Read);
        let row = row(&look);
        assert_eq!(row.hidden(&chrome, across(1100.0, 1.0)), []);
        for scale in [1.0, 2.0] {
            for width in [180.0, 320.0, 480.0, 700.0, 1100.0] {
                let place = across(width, scale);
                let laid = row.laid_out(&chrome, place);
                let mut edge = 0.0;
                for (part, (x, y, wide, tall)) in &laid.parts {
                    assert!(*x >= edge, "{part:?} at {width}");
                    assert!(*y >= 0.0 && y + tall <= TOOLS_HEIGHT * scale);
                    edge = x + wide;
                }
                assert!(edge <= place.width, "at {width}: {edge}");
                assert!(laid.parts.iter().any(|(part, _)| *part == ToolPart::More));
                assert!(
                    laid.parts
                        .iter()
                        .any(|(part, _)| *part == ToolPart::At(Place::Page)),
                    "one sees where one is at {width}"
                );
            }
        }
    }

    /// Every bar has its commands in reach: in it or behind its *more*.
    #[test]
    fn every_bar_is_whole_at_any_width() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        for task in TASKS {
            let look = look(task);
            let bar = bar(SYSTEM, task);
            let strip = ToolStrip {
                name: "Task",
                places: bar.shown.clone(),
                more: !bar.behind.is_empty(),
                ..row(&look)
            };
            for width in [300.0, 1000.0] {
                let laid = strip.laid_out(&chrome, across(width, 1.0));
                for place in bar.shown.iter().filter(|place| **place != Place::Line) {
                    let stands = laid
                        .parts
                        .iter()
                        .any(|(part, _)| *part == ToolPart::At(*place));
                    assert_ne!(stands, laid.hidden.contains(place), "{place:?} of {task:?}");
                }
            }
        }
    }

    /// A press lands on what is drawn there, between two things on none, and beneath the row beside it.
    #[test]
    fn a_press_is_on_what_is_drawn_there() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let look = look(Task::Read);
        let row = row(&look);
        let place = across(1000.0, 1.0);
        for part in row.stops(&chrome, place) {
            let (x, y, wide, tall) = row.place_of(part, &chrome, place).expect("it stands");
            let middle = (x + wide / 2.0, y + tall / 2.0);
            assert_eq!(row.part_at(middle, &chrome, place), Some(Some(part)));
        }
        assert_eq!(row.part_at((1.0, 1.0), &chrome, place), Some(None));
        assert_eq!(row.part_at((20.0, 60.0), &chrome, place), None);
    }

    /// Every button without words says its name to one who rests on it, and to a screen reader.
    #[test]
    fn every_picture_has_a_name() {
        let chrome = Chrome::new().expect("the faces are compiled in");
        let look = look(Task::Comment);
        let typed = TypedField {
            place: Place::Page,
            words: "40".to_owned(),
            fresh: false,
            refused: None,
        };
        let row = ToolStrip {
            typed: Some(&typed),
            ..row(&look)
        };
        let place = across(1000.0, 1.0);
        for part in row.stops(&chrome, place) {
            let (name, about) = row.tip(part);
            assert!(!name.is_empty() && !about.is_empty(), "{part:?}");
            assert!(row.draw_tip(part, &chrome, place, (1000, 700)).is_some());
        }
        let aloud = row.aloud(&chrome, place);
        assert!(aloud.parts.iter().any(|part| matches!(
            part,
            viewer_accessibility::Part::Entry { shows, .. } if shows == "40"
        )));
    }
}
