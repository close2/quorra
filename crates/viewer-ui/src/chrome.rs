//! Text and panels this program draws for itself.
//!
//! Everything here is **this host's own chrome**, and none of it belongs in `viewer-core`. A
//! native host draws §12.3.3's outline in a `QTreeView`, an `NSOutlineView` or a `GtkListView`,
//! with the platform's fonts, its focus ring and its scrollbars, and it gets the data from
//! [`viewer_core::Query::Outline`]. This program has no toolkit — winit is a window and an event
//! loop and nothing else — so it draws the panels itself, and that is the whole reason this
//! module exists.
//!
//! # Three lists, one shape
//!
//! [`Sidebar`] shows one of four things a document says about itself, chosen by a tab:
//! §12.3.3's outline, §8.11.4.3's `/Order` of optional content groups, §7.11.4's embedded files,
//! and §14.3.3's document information dictionary. They are one piece of code because they are
//! one shape — indented rows with a label, a marker at the left and something a click does — and
//! because the differences between them are the interesting part: an outline row *navigates*, a
//! layer row is a **switch** the clause may forbid, an attachment row hands a file over, and a
//! property is a statement with nothing to click.
//!
//! # What it is drawn with
//!
//! A [`pdf_render::DisplayList`] and [`pdf_font::LoadedFont::standard`], which means the panel goes
//! to whichever backend drew the page and looks the same on a machine with no fonts installed. That
//! is not a trick: Table 109 lets a document name one of §9.6.2.2's fourteen and say nothing else
//! about it, so a processor has to have them to draw a page at all, and they are available as bytes
//! in the binary (ADR 0133) — so an interface drawn in Helvetica is drawn in the same Helvetica
//! everywhere. Errata Collection 3 strikes the sentence of §9.6.2.2 that would otherwise be quoted
//! here, and [`pdf_font::standard`] carries the reading that replaces it (ADR 0254).
//!
//! **And it is addressed by character, not by character code.** A document's text selects glyphs
//! through §9.6.5's encoding, which is 256 codes wide; a panel's text has no codes at all, so it
//! asks [`pdf_font::LoadedFont::character_glyph`] what the face itself states — which is four and
//! a half times as many characters as any encoding of it can name, and is why an outline title in
//! Greek or Cyrillic is words rather than boxes (ADR 0326).
//!
//! # Coordinates
//!
//! Device pixels of the window, **y downwards**, which is the raster's space and not the page's
//! (trap 12a). The display list is handed to a [`pdf_render::TargetSpec`] whose transform is the
//! identity, so nothing here composes a page transform and nothing here has to think about
//! §7.7.3.3's rotation. Glyph outlines arrive from `pdf-font` in font units with y *upwards*, and
//! [`Chrome::text`] is the one place that flip happens.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use pdf_render::{Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Transform};
use pdf_syntax::ObjectId;

use viewer_core::{Layer, Moment};

use listing::{Listed, Listing};

mod about;
mod archive;
mod commands;
mod context_menu;
mod list;
mod listing;
mod message_line;
mod panel_keys;
mod print;
mod rich;
mod spoken;
mod tools;

pub use about::Said;
pub use archive::{ArchiveCard, ArchivePress};
pub use commands::{CommandCard, CommandPress};
pub use context_menu::{ContextCard, ContextLine, ContextLineDoes, ContextPress};
pub use list::{ListCard, ListPress};
pub use message_line::{
    LINE_HEIGHT, LineButton, LineDoes, LinePlace, LineRow, MessageLine, ROOM_FOR_BUTTONS,
};
pub use print::{a_page, print_card};
pub use spoken::panel_aloud;
pub use tools::{StripPlace, TOOLS_HEIGHT, ToolPart, ToolStrip, TypedField, moved_down};

/// How wide the panel is, in logical pixels.
///
/// A choice, and the only rule behind it is that an outline's titles are sentences: §12.3.3's
/// `/Title` is "the text that shall be displayed on the screen for this item", and documents write
/// whole clause headings there. Narrower than this and the specification's own outline is all
/// ellipsis; wider and the page it is beside stops being the thing on the screen. The strip of tabs
/// has to fit in it too.
const PANEL_WIDTH: f32 = 300.0;

/// How tall one row is, as a multiple of the text size.
///
/// Wide enough that a click lands on the row a person aimed at, which is the only requirement a
/// list of clickable rows has.
const ROW_HEIGHT: f32 = 1.7;

/// The text size in logical pixels.
const TEXT_SIZE: f32 = 12.0;

/// How far one level of nesting indents, in logical pixels.
const INDENT: f32 = 14.0;

/// How much of the row's left edge the marker owns, in logical pixels.
///
/// A click inside it works the marker — discloses a subtree, throws a switch — instead of doing
/// what the rest of the row does. That is what every list of this shape does, and for the
/// outline it is what §12.3.3's `/Count` sign makes meaningful: a negative count is a closed
/// item, and closed items are the ones with something to disclose.
const MARKER: f32 = 14.0;

/// How tall a row carrying §12.3.4's thumbnail is, in row heights.
///
/// A choice: seven row heights is about 140 logical pixels of picture, which shows a portrait
/// page's miniature at roughly the size a producer writes one — Table 87's examples are a few
/// score samples on a side — with a line of text under it for the page's label.
const THUMBNAIL_UNITS: usize = 7;

/// How wide §12.3.6's `FreeForm` thumbnails are drawn, in logical pixels.
///
/// The clause states nothing about size — "thumbnails for each item in the collection contents are
/// displayed at a random location on the view" — so this is this window's ink. Fifty-six is about
/// a fifth of the panel's width, which leaves a scatter that is a scatter rather than a collision
/// (ADR 1251).
const SCATTER_SIDE: f32 = 56.0;

/// How tall the tab strip is, in logical pixels.
const TABS: f32 = TEXT_SIZE * ROW_HEIGHT + 6.0;

/// The panel's background.
const BACKGROUND: Color = Color {
    r: 0.94,
    g: 0.94,
    b: 0.95,
    a: 1.0,
};

/// The colour an outline entry's text is drawn in on [`BACKGROUND`] (ADR 11165).
fn readable(style: viewer_host::ItemStyle) -> Color {
    // `BACKGROUND` in the eight bits a component has there.
    match style.ink_on([240, 240, 242]) {
        None => Color::BLACK,
        Some([red, green, blue]) => Color {
            r: f32::from(red) / 255.0,
            g: f32::from(green) / 255.0,
            b: f32::from(blue) / 255.0,
            a: 1.0,
        },
    }
}

/// The line separating the panel from the page, and the marker's ink.
const EDGE: Color = Color {
    r: 0.78,
    g: 0.78,
    b: 0.80,
    a: 1.0,
};

/// The row under the pointer, and the tab in front.
const HOVER: Color = Color {
    r: 0.86,
    g: 0.88,
    b: 0.93,
    a: 1.0,
};

/// Text that states something rather than naming something: a media type, a size, "no layers".
const DIMMED: Color = Color {
    r: 0.42,
    g: 0.42,
    b: 0.45,
    a: 1.0,
};

/// How wide the box standing for a character §9.6.2.2's fourteen have no glyph for is, in ems.
///
/// **A choice, and it is this host's own** — the standard says nothing about an interface's own
/// text. The argument for the number is that §9.6.2.2's Courier advances *every* code by exactly
/// 0.6 em: a placeholder claims nothing about the character it stands for, so the one width the
/// fourteen state for everything is the honest width to give it. See [`Chrome::set`] for why
/// there is a box at all.
const MISSING_WIDTH: f32 = 0.6;

/// How tall that box is, in ems: a capital's height, so a run of them reads as a run of text.
const MISSING_HEIGHT: f32 = 0.62;

/// How thick its edge is, in ems.
const MISSING_EDGE: f32 = 0.06;

/// The fonts this program draws its own text with.
///
/// Four faces rather than one because §12.3.3's Table 151 gives an outline item a `/F` whose two
/// low bits are Table 152's italic and bold — "\[a] set of flags specifying style characteristics
/// for displaying the outline item's text" — so a document that asks for bold gets bold. Loaded
/// once and held: `LoadedFont` caches its own outlines, and re-deriving Liberation Sans' glyphs per
/// frame would be the one avoidable cost on a path that runs at pointer speed.
pub struct Chrome {
    /// Regular, bold, italic, bold italic — the order [`pdf_font::standard::face`] holds the
    /// same four in.
    faces: [pdf_font::LoadedFont; 4],
    /// Courier, for text whose *columns* mean something.
    ///
    /// `/NOTICE` is wrapped and aligned as characters, so setting it in a proportional face
    /// would turn its licence texts into ragged prose — and both licences it carries oblige a
    /// binary to reproduce them. §9.6.2.2 supplies a fixed-pitch face for exactly this.
    mono: pdf_font::LoadedFont,
    /// §9.6.2.2's other families — Times, Courier, Symbol and `ZapfDingbats`, in [`Family`]'s
    /// order after Helvetica — each in the four styles [`Self::faces`] holds, loaded the first
    /// time a rich note's run is set in one (ADR 1654): no panel asks for them, so the launch
    /// path parses none.
    others: [[OnceLock<Option<pdf_font::LoadedFont>>; 4]; 4],
    /// The machine's faces for characters the four above state no glyph for, found as a line asks
    /// for them; `None` where this chrome draws the compiled-in faces alone.
    ///
    /// Asked only after both of [`Chrome::set`]'s routes into the compiled-in face have failed, so
    /// every character those faces state is drawn the same on every machine, which is ADR 0133's
    /// argument kept whole; what varies from machine to machine is only what would otherwise be a
    /// box on all of them (ADR 1382). **The search never runs on the thread that draws** (ADR
    /// 1406): a character nobody has answered is the box on this frame, the search is queued on
    /// [`viewer_host::machine_faces`]'s thread, and the window is woken to draw again when the face
    /// lands — so a label holding one such character costs the launch path no catalogue walk.
    machine: Option<MachineFaces>,
}

/// The machine's faces behind [`Chrome`]: the search, shared with `quorra-qt`, and each face it
/// found loaded as the chrome draws it.
struct MachineFaces {
    /// Which file answers a character, asked off this thread.
    search: viewer_host::machine_faces::MachineFaces,
    /// Face `n` of [`Self::search`], loaded on first use; `None` where it would not load.
    loaded: Mutex<BTreeMap<usize, Option<Arc<pdf_font::LoadedFont>>>>,
}

impl std::fmt::Debug for Chrome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chrome").finish_non_exhaustive()
    }
}

/// Which of §9.6.2.2's five families a run of a rich note is set in (ADR 1654).
///
/// The chrome's own text is Helvetica throughout; a popup's Table 172 `/RC` names its runs' faces,
/// and this window, which has no toolkit to ask for a family by name, sets each run in the one of
/// the fourteen its search path reaches — the faces the binary carries, so a note looks the same
/// on every machine (ADR 0133).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Family {
    /// Helvetica, the chrome's own.
    #[default]
    Sans,
    /// Times.
    Serif,
    /// Courier.
    Mono,
    /// Symbol, in one style.
    Symbol,
    /// `ZapfDingbats`, in one style.
    Dingbats,
}

impl Family {
    /// The fourteen's names for this family in regular, bold, italic and bold italic — the order
    /// [`Chrome::faces`] holds Helvetica's in.
    const fn names(self) -> [&'static str; 4] {
        match self {
            Self::Sans => [
                "Helvetica",
                "Helvetica-Bold",
                "Helvetica-Oblique",
                "Helvetica-BoldOblique",
            ],
            Self::Serif => [
                "Times-Roman",
                "Times-Bold",
                "Times-Italic",
                "Times-BoldItalic",
            ],
            Self::Mono => [
                "Courier",
                "Courier-Bold",
                "Courier-Oblique",
                "Courier-BoldOblique",
            ],
            Self::Symbol => ["Symbol"; 4],
            Self::Dingbats => ["ZapfDingbats"; 4],
        }
    }
}

/// Which of the four faces a run of chrome text is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// Table 152's `/F` bit 2.
    pub bold: bool,
    /// Table 152's `/F` bit 1.
    pub italic: bool,
}

impl Chrome {
    /// Loads the four faces, or says which one §9.6.2.2 could not supply.
    ///
    /// # Errors
    ///
    /// The sentence `pdf-font` produced. A compiled-in face that will not parse is a defect in
    /// this build rather than in any document, and `pdf-font`'s own
    /// `every_compiled_in_face_parses` is what should catch it first — but a program that drew
    /// no chrome and said nothing would be trap 5 in its own interface.
    pub fn new() -> Result<Self, String> {
        let mut chrome = Self::compiled_in_only()?;
        chrome.machine = Some(MachineFaces {
            search: viewer_host::machine_faces::MachineFaces::new(),
            loaded: Mutex::new(BTreeMap::new()),
        });
        Ok(chrome)
    }

    /// What to call, from the searching thread, when a machine face lands (ADR 1406).
    ///
    /// A window's event loop is what to wake: the line that drew a box for the character will draw
    /// the character when it is drawn again. Does nothing for [`Self::compiled_in_only`].
    pub fn wake_with(&self, wake: impl Fn() + Send + Sync + 'static) {
        if let Some(machine) = self.machine.as_ref() {
            machine.search.wake_with(wake);
        }
    }

    /// Whether a machine face has landed since this was last asked, which is when a window whose
    /// chrome drew a box for want of one draws again.
    #[must_use]
    pub fn take_arrivals(&self) -> bool {
        self.machine
            .as_ref()
            .is_some_and(|machine| machine.search.take_arrivals())
    }

    /// Whether a character this chrome asked the machine for is still being searched for, which a
    /// window with no waker polls on.
    #[must_use]
    pub fn searching(&self) -> bool {
        self.machine
            .as_ref()
            .is_some_and(|machine| machine.search.searching())
    }

    /// Waits until every character this chrome has asked the machine for is answered.
    ///
    /// **For a caller measuring the chrome, never for a window**: a test comparing a line with the
    /// machine's face behind it, or an example counting coverage. A window that waited here would
    /// have put the catalogue walk back on the path ADR 1406 takes it off.
    pub fn settle(&self) {
        if let Some(machine) = self.machine.as_ref() {
            machine.search.settle();
        }
    }

    /// The same four faces, with no machine face behind them: a character §9.6.2.2's fourteen do
    /// not state is a box on every machine.
    ///
    /// What [`Self::new`] adds to this is ADR 1382's; this is the chrome whose every pixel is the
    /// binary's, for a caller that measures the compiled-in faces themselves.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn compiled_in_only() -> Result<Self, String> {
        let named = |name: &str| {
            pdf_font::LoadedFont::standard(name)
                .map_err(|error| format!("the interface's own {name}: {error}"))
        };
        Ok(Self {
            faces: [
                named("Helvetica")?,
                named("Helvetica-Bold")?,
                named("Helvetica-Oblique")?,
                named("Helvetica-BoldOblique")?,
            ],
            mono: named("Courier")?,
            others: std::array::from_fn(|_| std::array::from_fn(|_| OnceLock::new())),
            machine: None,
        })
    }

    /// One character's advance in the fixed-pitch face, at a size.
    ///
    /// A fixed pitch is a fact about the face rather than about a string, which is why this is
    /// one number and [`Self::width`] is a sum: §9.6.2.2's Courier advances every code 600
    /// thousandths of an em.
    #[must_use]
    pub fn mono_advance(&self, size: f32) -> f32 {
        self.mono
            .code_for('0')
            .map_or(size * 0.6, |code| self.mono.advance(code) * size)
    }

    /// Draws a line in the fixed-pitch face, with its baseline at `at.1`.
    pub fn mono_text(&self, list: &mut DisplayList, text: &str, at: (f32, f32), size: f32) {
        let mut x = at.0;
        for character in text.chars() {
            let Some(code) = self.mono.code_for(character) else {
                // A code the face does not map still advances: the notice's columns are what
                // this face is for, and skipping the cell would shift the rest of the line.
                x += self.mono_advance(size);
                continue;
            };
            if let Some(path) = self.mono.outline(code) {
                list.push(Command::Fill {
                    path,
                    transform: Transform {
                        a: size,
                        b: 0.0,
                        c: 0.0,
                        d: -size,
                        e: x,
                        f: at.1,
                    },
                    fill_rule: FillRule::NonZero,
                    paint: Paint::Solid(Color::BLACK),
                    clip: None,
                    mask: None,
                    blend: pdf_render::BlendMode::Normal,
                });
            }
            x += self.mono.advance(code) * size;
        }
    }

    /// The face for a style.
    ///
    /// Destructured rather than indexed: four faces and four combinations, so the match is total
    /// and there is no arm for a case that cannot happen.
    fn face(&self, style: Style) -> &pdf_font::LoadedFont {
        let [regular, bold, italic, bold_italic] = &self.faces;
        match (style.bold, style.italic) {
            (false, false) => regular,
            (true, false) => bold,
            (false, true) => italic,
            (true, true) => bold_italic,
        }
    }

    /// The face for a family and a style, loaded on first use; Helvetica's where the family's
    /// will not load, which is a defect of this build that `pdf-font`'s
    /// `every_compiled_in_face_parses` catches first.
    fn face_of(&self, family: Family, style: Style) -> &pdf_font::LoadedFont {
        let slot = usize::from(style.bold) | (usize::from(style.italic) << 1);
        let others = match family {
            Family::Sans => return self.face(style),
            Family::Serif => self.others.first(),
            Family::Mono => self.others.get(1),
            Family::Symbol => self.others.get(2),
            Family::Dingbats => self.others.get(3),
        };
        let name = family.names().get(slot).copied().unwrap_or("Helvetica");
        others
            .and_then(|faces| faces.get(slot))
            .and_then(|cell| {
                cell.get_or_init(|| pdf_font::LoadedFont::standard(name).ok())
                    .as_ref()
            })
            .unwrap_or_else(|| self.face(style))
    }

    /// One character's advance in a family's face, in ems: [`Self::set`]'s answer, so a rich
    /// note is measured as [`Self::glyph`] draws it.
    pub(crate) fn glyph_advance(&self, family: Family, style: Style, character: char) -> f32 {
        self.set_in(family, style, character).1
    }

    /// Draws one character — already joined, ordered and mirrored by the caller — with its left
    /// edge at `at.0` and its baseline at `at.1`, `scale` ems wide and tall: chapter 27's two font
    /// scales are a rich note's, and a label's are both its size (ADR 1654).
    pub(crate) fn glyph(
        &self,
        list: &mut DisplayList,
        (family, style): (Family, Style),
        character: char,
        at: (f32, f32),
        scale: (f32, f32),
        colour: Color,
    ) {
        let (set, _) = self.set_in(family, style, character);
        self.draw_set(list, self.face_of(family, style), set, at, scale, colour);
    }

    /// [`Self::set`] in a family's face rather than the chrome's own.
    fn set_in(&self, family: Family, style: Style, character: char) -> (Set, f32) {
        if family == Family::Sans {
            return self.set(style, character);
        }
        if let Some(set) = Self::set_from(self.face_of(family, style), character) {
            return set;
        }
        if character != char::REPLACEMENT_CHARACTER
            && let Some((index, advance)) = self.machine_glyph(style, character)
        {
            return (Set::Machine(index, character), advance);
        }
        (Set::Missing, MISSING_WIDTH)
    }

    /// One glyph [`Self::set`] chose, drawn: `scale` is how many pixels an em is across and up.
    fn draw_set(
        &self,
        list: &mut DisplayList,
        face: &pdf_font::LoadedFont,
        set: Set,
        (x, y): (f32, f32),
        (across, up): (f32, f32),
        colour: Color,
    ) {
        let path = match set {
            Set::Glyph(code) => face.outline(code),
            Set::Character(character) => face
                .character_glyph(character)
                .and_then(|glyph| glyph.outline),
            Set::Machine(index, character) => self.machine_outline(index, character),
            Set::Blank => None,
            Set::Missing => {
                missing_box(list, (x, y), up, colour);
                None
            }
        };
        if let Some(path) = path {
            list.push(Command::Fill {
                path,
                transform: Transform {
                    a: across,
                    b: 0.0,
                    c: 0.0,
                    d: -up,
                    e: x,
                    f: y,
                },
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(colour),
                clip: None,
                mask: None,
                blend: pdf_render::BlendMode::Normal,
            });
        }
    }

    /// What one character costs a line of chrome, and what stands for it.
    ///
    /// The one place [`Self::text`] and [`Self::width`] agree about a character, so that a string
    /// cannot be measured one way and drawn another — which is what elision, wrapping and the
    /// popup's title bar all depend on.
    ///
    /// **A character the face states no code for used to draw nothing and advance nothing**, so a
    /// row of Japanese was an empty row and a person had been told the document says nothing
    /// (trap 5, and `doc/todo/27`). It gets a box: the standard states no artwork for an
    /// interface's own text, so this is a documented choice and not a reading, and it is the one
    /// every text engine makes for the same reason.
    ///
    /// **And a character with no code may still be one the face has**, which is the arm below the
    /// first and the reason `doc/todo/27`'s "coverage" question was smaller than it looked: of the
    /// 54 corpus documents whose panels lost a character, 41 lose none at all once the face is
    /// asked by character, and the commonest thing it had been drawing boxes for was an accented
    /// Latin letter. ADR 0326, `pdf-model --example interface_font_census`.
    ///
    /// **And a character neither route reaches is asked of the machine before it is a box**
    /// (ADR 1382): the same catalogue search §9.7.4.2's substituted composite fonts are drawn
    /// through, [`pdf_font::substitute::installed_covering`], asked for this one character. Where
    /// the machine offers no face it is still the box, and nothing else is said; while the search
    /// is running it is the box too, and the line is drawn again when it lands (ADR 1406).
    fn set(&self, style: Style, character: char) -> (Set, f32) {
        if let Some(set) = self.set_compiled_in(style, character) {
            return set;
        }
        // U+FFFD stays a box, for the reason `set_compiled_in` gives: it is §7.9.2.2's report about
        // the file rather than a character a face could be missing.
        if character != char::REPLACEMENT_CHARACTER
            && let Some((index, advance)) = self.machine_glyph(style, character)
        {
            return (Set::Machine(index, character), advance);
        }
        (Set::Missing, MISSING_WIDTH)
    }

    /// What [`Self::set`] answers from the compiled-in faces alone, or `None` for a character
    /// that is the machine's to answer or a box.
    fn set_compiled_in(&self, style: Style, character: char) -> Option<(Set, f32)> {
        Self::set_from(self.face(style), character)
    }

    /// [`Self::set_compiled_in`] from one face.
    fn set_from(face: &pdf_font::LoadedFont, character: char) -> Option<(Set, f32)> {
        if formats_only(character) {
            return Some((Set::Blank, 0.0));
        }
        if let Some(code) = face.code_for(character) {
            return Some((Set::Glyph(code), face.advance(code)));
        }
        // **The face knows more characters than any encoding of it can name**, and this line is
        // what makes that matter. A code is one byte (§9.7.1: "each byte of a string to be shown
        // selects one glyph"), so the route above reaches the 149 characters §9.6.5.2's
        // `StandardEncoding` names and stops — while the compiled-in Helvetica is Liberation Sans,
        // whose `cmap` states 668, Greek and Cyrillic among them. A panel's text has no character
        // *codes* at all, so asking the face by character is not a way round the encoding: there is
        // no encoding in the question. `pdf-model --example interface_font_census` is the
        // measurement and ADR 0326 the argument.
        if let Some(glyph) = face.character_glyph(character) {
            return Some((Set::Character(character), glyph.advance));
        }
        if character.is_whitespace() {
            // A space this face cannot spell — U+00A0 and U+3000 are the ones documents write —
            // is still a space, and a box in place of one would be a claim about a character
            // nobody can see. It takes the width of the space the face *does* state.
            let blank = face.code_for(' ').map_or(0.25, |code| face.advance(code));
            return Some((Set::Blank, blank));
        }
        if character.is_control() {
            // Nor is a control character something a producer meant a person to see: it has no
            // visible form to be missing, so a box would be saying something untrue rather than
            // saying nothing. One `/Info` value in the corpus carries one.
            //
            // **U+FFFD is deliberately not in this arm.** §7.9.2.2's undefined code point is
            // exactly a byte that represents no character, and `pdf_syntax::text_string`'s own
            // comment says a caller "reports it rather than dropping it silently" — the box is
            // that report. `bug1146106.pdf` writes its layer names as UTF-16 **little**-endian,
            // which is none of the clause's three encodings, so 51 characters of one name are
            // that case and the panel says so.
            return Some((Set::Blank, 0.0));
        }
        None
    }

    /// The characters of one word the compiled-in faces lack, set in one machine face where the
    /// machine has one stating them all (ADR 1430).
    ///
    /// `glyphs` is one word — a run of the line with no white space in it — and `sets` what the
    /// compiled-in faces answered for each of its glyphs. A character asked alone is answered by
    /// the first face found that states it, so a word whose first form one face states and whose
    /// last only another does would change face in its middle; asking for the word's characters
    /// together is what keeps it in one. Where the machine has no single face for the word, the
    /// entries are left for [`Self::set`] to answer character by character, which is the old
    /// answer and still better than a box; while the word's search is running, they are boxes, so
    /// that a frame never draws half a word in a face the whole word will not be drawn in.
    fn set_word(
        &self,
        style: Style,
        glyphs: &[pdf_font::shaping::Glyph],
        sets: &mut [Option<(Set, f32)>],
    ) {
        let Some(machine) = self.machine.as_ref() else {
            return;
        };
        let lacking: Vec<char> = glyphs
            .iter()
            .zip(sets.iter())
            .filter(|(glyph, set)| set.is_none() && glyph.character != char::REPLACEMENT_CHARACTER)
            .map(|(glyph, _)| glyph.character)
            .collect();
        let word = viewer_host::machine_faces::Word::new(&lacking, style.bold, style.italic);
        // One character is a character's question, and asking it as one shares its answer with
        // every other line that asks for it.
        if word.characters().len() < 2 {
            return;
        }
        let answer = machine.search.ask_word(&word);
        let face = match answer {
            viewer_host::machine_faces::Answer::Face(index) => {
                machine.face(index).map(|face| (index, face))
            }
            viewer_host::machine_faces::Answer::Pending => None,
            viewer_host::machine_faces::Answer::Nothing => return,
        };
        for (glyph, set) in glyphs.iter().zip(sets.iter_mut()) {
            if set.is_some() || glyph.character == char::REPLACEMENT_CHARACTER {
                continue;
            }
            *set = Some(
                face.as_ref()
                    .and_then(|(index, face)| {
                        let advance = face.character_glyph(glyph.character)?.advance;
                        Some((Set::Machine(*index, glyph.character), advance))
                    })
                    .unwrap_or((Set::Missing, MISSING_WIDTH)),
            );
        }
    }

    /// Which machine face states a glyph for `character` in `style`, and its advance in ems.
    ///
    /// `None` while the search is running as well as where it found nothing: this asks
    /// [`viewer_host::machine_faces::MachineFaces::ask`], which never searches on this thread.
    fn machine_glyph(&self, style: Style, character: char) -> Option<(usize, f32)> {
        let machine = self.machine.as_ref()?;
        let wanted = viewer_host::machine_faces::Wanted {
            character,
            bold: style.bold,
            italic: style.italic,
        };
        let viewer_host::machine_faces::Answer::Face(index) = machine.search.ask(wanted) else {
            return None;
        };
        let advance = machine.face(index)?.character_glyph(character)?.advance;
        Some((index, advance))
    }

    /// The outline machine face `index` states for `character`, in ems, y upwards.
    fn machine_outline(&self, index: usize, character: char) -> Option<Arc<Path>> {
        self.machine
            .as_ref()?
            .face(index)?
            .character_glyph(character)?
            .outline
    }

    /// How wide a string is at a size, in the same pixels [`Self::text`] draws it in.
    ///
    /// Character for character with [`Self::text`], through `Self::set`: a placeholder box has
    /// a width because it is drawn, and a measurement that disagreed with the drawing would put
    /// every elision and every wrap in the wrong place.
    #[must_use]
    pub fn width(&self, text: &str, size: f32, style: Style) -> f32 {
        self.laid_out(text, style)
            .1
            .iter()
            .map(|(_, advance)| advance * size)
            .sum()
    }

    /// A line of chrome as it is displayed: joined, in UAX #9's order, and what stands for each
    /// glyph, left to right (ADR 1417).
    ///
    /// **The one place a label becomes glyphs**, so that [`Self::width`], [`Self::text`],
    /// [`Self::caret`] and [`Self::without_a_code`] cannot disagree about a right-to-left label any
    /// more than [`Self::set`] lets them disagree about a character. The label is one paragraph
    /// whose direction is its own first strong character's, by rules P2 and P3, and not this
    /// window's: §12.3.3's title is "\[t]he text that shall be displayed on the screen for this
    /// item", and the standard states no direction for it, for a file name or for any text of this
    /// window's own. A presentation form or a mirrored bracket is a character like any other to
    /// [`Self::set`], so a face the machine offers for it is asked for off this thread (ADR 1406).
    fn laid_out(&self, text: &str, style: Style) -> (pdf_font::shaping::Label, Vec<(Set, f32)>) {
        let label = pdf_font::shaping::Label::new(text);
        let sets = self.sets(&label, style);
        (label, sets)
    }

    /// What stands for each glyph of a laid-out label, a word at a time (ADR 1430).
    ///
    /// The compiled-in faces answer first, glyph by glyph; what they lack is asked of the machine
    /// by the word it belongs to ([`Self::set_word`]), and what no word's face answered falls to
    /// [`Self::set`] one character at a time.
    fn sets(&self, label: &pdf_font::shaping::Label, style: Style) -> Vec<(Set, f32)> {
        let glyphs = label.glyphs();
        let mut sets: Vec<Option<(Set, f32)>> = glyphs
            .iter()
            .map(|glyph| self.set_compiled_in(style, glyph.character))
            .collect();
        let mut start = 0;
        while start < glyphs.len() {
            let blank = |glyph: &pdf_font::shaping::Glyph| glyph.character.is_whitespace();
            if glyphs.get(start).is_some_and(blank) {
                start = start.saturating_add(1);
                continue;
            }
            let end = (start..glyphs.len())
                .find(|&at| glyphs.get(at).is_some_and(blank))
                .unwrap_or(glyphs.len());
            if let (Some(word), Some(word_sets)) =
                (glyphs.get(start..end), sets.get_mut(start..end))
            {
                self.set_word(style, word, word_sets);
            }
            start = end;
        }
        sets.into_iter()
            .zip(glyphs)
            .map(|(set, glyph)| set.unwrap_or_else(|| self.set(style, glyph.character)))
            .collect()
    }

    /// How far from a line's left edge a caret at byte `at` of `text` stands, in the same pixels
    /// [`Self::text`] draws the line in.
    ///
    /// Through the display order, the way a field's caret is (ADR 1413): at the end of a
    /// right-to-left line the caret is at its left edge, which is where the next letter typed
    /// will appear.
    #[must_use]
    pub fn caret(&self, text: &str, at: usize, size: f32, style: Style) -> f32 {
        let (label, sets) = self.laid_out(text, style);
        sets.iter()
            .take(label.boundary(at))
            .map(|(_, advance)| advance * size)
            .sum()
    }

    /// How many of a string's characters this face has no glyph for at all.
    ///
    /// **The count of boxes**, which `Self::set` decides: a character the `cmap` states draws
    /// instead of counting, so this is not the count of characters with no *code* (ADR 0326).
    ///
    /// [`Self::text`] draws a box for one, which says *that* something is missing and cannot say
    /// how much; this is what lets a caller say how many — which is what §12.5.6.14's popup does
    /// under a note (ADR 0191).
    ///
    /// Counted through `Self::set`, so it counts exactly the boxes: a blank and a control
    /// character are not among them, and a count that disagreed with the picture beside it would
    /// be worse than no count.
    #[must_use]
    pub fn without_a_code(&self, text: &str, style: Style) -> usize {
        self.laid_out(text, style)
            .1
            .iter()
            .filter(|(set, _)| matches!(set, Set::Missing))
            .count()
    }

    /// Draws a string with its left edge at `at` and its **baseline** at `at.1`.
    ///
    /// Returns where the next run would start. The transform is the flip this module's header
    /// names: glyph outlines are y-up in font units and the panel is y-down in pixels, so the
    /// `d` component is negative and `f` is the baseline itself.
    ///
    /// The string is drawn as `Self::laid_out` displays it, so an Arabic or Hebrew label reads
    /// right to left from its left edge, joined; a line is anchored at its left whatever its
    /// direction, because the window's layout is left to right and a list whose rows started at
    /// different edges would no longer read as one list (ADR 1417).
    pub fn text(
        &self,
        list: &mut DisplayList,
        text: &str,
        at: (f32, f32),
        size: f32,
        style: Style,
        colour: Color,
    ) -> f32 {
        let label = pdf_font::shaping::Label::new(text);
        self.label(list, &label, at, size, style, colour)
    }

    /// Draws a laid-out label as [`Self::text`] draws a string: left edge at `at`, baseline at
    /// `at.1`, and where the next run would start returned.
    ///
    /// For a line this window has wrapped out of a paragraph, laid out by
    /// [`pdf_font::shaping::Label::line_of`] so that it reads in its paragraph's direction rather
    /// than its own: UAX #9's rules P2 and P3 find a *paragraph's* direction, and a wrapped line
    /// that begins with a word of the other direction is still part of it.
    pub fn label(
        &self,
        list: &mut DisplayList,
        label: &pdf_font::shaping::Label,
        at: (f32, f32),
        size: f32,
        style: Style,
        colour: Color,
    ) -> f32 {
        let face = self.face(style);
        let mut x = at.0;
        for (set, advance) in self.sets(label, style) {
            self.draw_set(list, face, set, (x, at.1), (size, size), colour);
            x += advance * size;
        }
        x
    }
}

/// What stands for one character on a line of chrome.
///
/// Five cases rather than two, because a space and a character with no glyph at all are
/// different silences — one of them is what the document meant — and because a character with a
/// glyph and no *code* is a third thing again, and one only the machine's face states a fourth.
#[derive(Debug, Clone, Copy)]
enum Set {
    /// The face states a code for it, and this is it.
    Glyph(pdf_font::Code),
    /// No code names it and the face's own `cmap` states a glyph for it anyway.
    ///
    /// Carries the character rather than the glyph so that this stays [`Copy`] and so that both
    /// arms are the same shape: [`Chrome::set`] settles what is drawn and what it costs, and
    /// [`Chrome::text`] asks the face for the outline, exactly as it does for a code.
    Character(char),
    /// The compiled-in face states no glyph for it and machine face `.0` does (ADR 1382).
    Machine(usize, char),
    /// Nothing is drawn and the line still moves.
    Blank,
    /// [`missing_box`], because §9.6.2.2's fourteen have no glyph for it by either route.
    Missing,
}

impl MachineFaces {
    /// Face `index` of the search, loaded the first time the chrome draws from it.
    fn face(&self, index: usize) -> Option<Arc<pdf_font::LoadedFont>> {
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        loaded
            .entry(index)
            .or_insert_with(|| {
                self.search
                    .face(index)
                    .and_then(|bytes| machine_face(bytes).map(Arc::new))
            })
            .clone()
    }
}

/// A face the machine offered, loaded the ordinary way.
///
/// The search is [`pdf_font::substitute::installed_covering`], which is how a substituted
/// composite font's face is found (§9.7.4.2): the sans-serif family's preferred faces first and
/// the whole catalogue after them, kept only if the face states the character. **The route to a
/// [`pdf_font::LoadedFont`] is the one [`pdf_font::LoadedFont::standard`] takes**: a font
/// dictionary is assembled — here a `/TrueType` one whose descriptor's `/FontFile2` holds the
/// face, which Table 124 gives to a `TrueType` program and which the loader reads for any `sfnt`
/// face — and handed to [`pdf_font::LoadedFont::load`] against an empty document, so there is no
/// second reader of a font program here. `None` where the face will not load.
fn machine_face(bytes: Arc<[u8]>) -> Option<pdf_font::LoadedFont> {
    use pdf_syntax::{Dictionary, Name, Object};
    let name = |value: &str| Object::Name(Name::new(value.as_bytes().to_vec()));
    let key = |value: &str| Name::new(value.as_bytes().to_vec());
    let mut stream = Dictionary::new();
    stream.insert(
        key("Length"),
        Object::Integer(i64::try_from(bytes.len()).ok()?),
    );
    let mut descriptor = Dictionary::new();
    descriptor.insert(key("Type"), name("FontDescriptor"));
    descriptor.insert(key("FontName"), name("InterfaceFallback"));
    // Table 121's bit 6, Nonsymbolic: the face is asked by character and never through a
    // symbolic font's built-in code table.
    descriptor.insert(key("Flags"), Object::Integer(32));
    descriptor.insert(
        key("FontFile2"),
        Object::Stream(Arc::new(pdf_syntax::Stream {
            dict: stream,
            data: bytes.into(),
            decryption_failed: false,
        })),
    );
    let mut font = Dictionary::new();
    font.insert(key("Type"), name("Font"));
    font.insert(key("Subtype"), name("TrueType"));
    font.insert(key("BaseFont"), name("InterfaceFallback"));
    font.insert(key("FontDescriptor"), Object::Dictionary(descriptor));
    pdf_font::LoadedFont::load(
        &pdf_syntax::Document::empty(),
        &font,
        "the interface's machine face",
    )
    .ok()
}

/// Whether a character only directs the text around it and has no picture of its own.
///
/// The directional marks, embeddings, overrides and isolates, whose work `pdf_font::shaping` has
/// done by the time a glyph is chosen, and the zero-width characters beside them: characters the
/// Unicode Standard (section 5.21) calls default ignorable, for which a renderer shows nothing
/// rather than a missing glyph's box. A question wraps each string a document
/// chose in a pair of isolates (ADR 8271), so without this every name in one stands between two
/// boxes until the machine's faces have been searched, and between a stranger's two glyphs after
/// (ADR 11119).
fn formats_only(character: char) -> bool {
    matches!(
        character,
        '\u{61C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// The box drawn for a character the interface's own font cannot set.
///
/// A hollow rectangle: one path with two rings and [`FillRule::EvenOdd`], which is the cheapest
/// way to draw an outline in a display list whose only primitive here is a fill. `at.1` is the
/// baseline and this module's y runs downwards, so the box grows *up* from it.
fn missing_box(list: &mut DisplayList, at: (f32, f32), size: f32, colour: Color) {
    let edge = MISSING_EDGE * size;
    let left = at.0 + edge;
    let right = at.0 + (MISSING_WIDTH - MISSING_EDGE) * size;
    let bottom = at.1;
    let top = at.1 - MISSING_HEIGHT * size;
    let mut path = Path::new();
    for ring in [
        [(left, top), (right, top), (right, bottom), (left, bottom)],
        [
            (left + edge, top + edge),
            (right - edge, top + edge),
            (right - edge, bottom - edge),
            (left + edge, bottom - edge),
        ],
    ] {
        for (index, (x, y)) in ring.into_iter().enumerate() {
            let point = pdf_render::Point { x, y };
            if index == 0 {
                path.push(PathCommand::MoveTo(point));
            } else {
                path.push(PathCommand::LineTo(point));
            }
        }
        path.push(PathCommand::Close);
    }
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::EvenOdd,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
}

/// A filled axis-aligned rectangle, in the panel's pixels.
fn rectangle(list: &mut DisplayList, (x, y, w, h): (f32, f32, f32, f32), colour: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    outline_of(
        list,
        &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        colour,
    );
}

/// A filled polygon, which is every shape this module draws that is not a glyph.
fn outline_of(list: &mut DisplayList, corners: &[(f32, f32)], colour: Color) {
    let mut path = Path::new();
    for (index, (x, y)) in corners.iter().enumerate() {
        let point = pdf_render::Point { x: *x, y: *y };
        if index == 0 {
            path.push(PathCommand::MoveTo(point));
        } else {
            path.push(PathCommand::LineTo(point));
        }
    }
    path.push(PathCommand::Close);
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
}

/// What a row's left edge carries, and what a click there does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    /// Nothing: a heading, or a row with no state of its own.
    None,
    /// §12.3.3's disclosure triangle, keyed by the item's pre-order number.
    Disclosure {
        /// Which outline item, in the numbering [`Sidebar::toggled`] uses.
        id: usize,
        /// Whether its children are showing.
        open: bool,
    },
    /// §8.11.2.1's on/off state of an optional content group.
    Switch {
        /// Whether the group is on.
        on: bool,
        /// Table 99's `/Locked`, which forbids offering the switch at all.
        locked: bool,
    },
    /// The same triangle on a line of *What I Changed*, which is known by its name in that list: a
    /// place in it would be another line's after the next change (ADR 11280).
    Line {
        /// The line's name.
        at: Moment,
        /// Whether what can be done with it is showing.
        open: bool,
    },
    /// The same on *All That Is Known About This File* and on each thing under it (ADR 11314).
    Known {
        /// Nothing for the heading, and from one on the things under it.
        at: usize,
        /// Whether what is beneath it is showing.
        open: bool,
    },
    /// The picture a §12.3.5 row carries: Table 153's `/View T` "small icon", and §12.3.6's
    /// larger thumbnail and preview.
    ///
    /// The two native hosts ask the running icon theme for the picture; this window draws its own
    /// ink and has no theme, so it draws one — a page, or a folder, with a mark inside it naming
    /// the kind — at the size [`viewer_host::panel::Picture`] asks for. **The clause states no
    /// artwork at all**, which is what makes this a choice rather than a reading (ADRs 1215,
    /// 1251).
    Picture(viewer_host::panel::Picture),
}

/// What the rest of the row does when it is clicked.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    /// Nothing: a heading, an attachment, a group whose row acts only through its switch.
    None,
    /// §12.3.3: activate the item, whatever `/Dest` or `/A` says that means.
    Activate(ObjectId),
    /// §7.11.4: take this embedded file's bytes out, by its `/EmbeddedFiles` key.
    Extract(String),
    /// §12.3.4: show this page, by its zero-based index.
    GoTo(usize),
    /// Something of *What I Changed*, or something said of the document in *About*.
    Change(viewer_host::RowAction),
}

/// The whole of a list, for the arrangements that place every row by its own name.
const EVERY_ROW: Range<usize> = 0..usize::MAX;

/// One drawn line of a panel.
#[derive(Debug, Clone)]
struct Row {
    /// How deep, for the indent.
    depth: usize,
    /// What it says.
    label: String,
    /// A second, dimmed run after the label — a media type, a size.
    detail: Option<String>,
    /// Which face.
    style: Style,
    /// The label's colour, which for an outline item is Table 151's `/C`.
    colour: Color,
    /// The left edge.
    marker: Marker,
    /// What the rest of the row does.
    act: Act,
    /// §8.11's group, where the marker is a switch.
    group: Option<ObjectId>,
    /// How tall the row is, in row heights.
    ///
    /// One for every row of text, which is every row this panel drew before §12.3.4's thumbnails
    /// arrived. A picture needs more than a line of text, and expressing that as a *multiple*
    /// rather than as a pixel height keeps the scroll arithmetic integral: a list's extent is the
    /// sum of its units, and the row under a point is found by walking them.
    units: usize,
    /// §12.3.4's thumbnail, drawn inside the row's box above the label.
    image: Option<pdf_render::Image>,
    /// The line of *What I Changed* the row is, or is beneath. Its [`Self::detail`] stands under the
    /// label and not after it.
    line: Option<Moment>,
    /// Whether the label is struck through.
    struck: bool,
    /// The line typed into in the place of [`Self::detail`].
    typed: Option<Said>,
}

impl Row {
    /// A plain row of text at a depth.
    fn plain(depth: usize, label: String) -> Self {
        Self {
            depth,
            label,
            detail: None,
            style: Style::default(),
            colour: Color::BLACK,
            marker: Marker::None,
            act: Act::None,
            group: None,
            units: 1,
            image: None,
            line: None,
            struck: false,
            typed: None,
        }
    }
}

/// Which of the sidebar's lists it is showing.
///
/// **`viewer_host::Tab`'s, and this crate has none of its own.** The list of panels is one value
/// all three hosts read, exactly as `viewer_host::keys` is one key table (ADR 0526), so the hosts
/// cannot draw different panels (ADR 0564).
pub use panel_keys::Step;
pub use viewer_host::Tab;

/// One [`viewer_host::PanelRow`] as this panel draws one.
///
/// §12.4.3's threads and §14.3.3's information are built by `viewer_host::panel` so that three
/// hosts say one thing about them, and what is left here is the *styling*, which is this host's
/// because this host is the one that draws its own rows: a label with a value under it is a label,
/// so it is set in bold, and a row that is a sentence about the document is dimmed and italic —
/// the same distinction GTK makes with a `dim-label` and Qt by clearing `Qt::ItemIsEnabled`.
fn shared_row(row: &viewer_host::PanelRow) -> Row {
    if row.note {
        return nothing(&row.label);
    }
    let mut drawn = Row::plain(0, row.label.clone());
    drawn.detail.clone_from(&row.detail);
    drawn.style = Style {
        bold: row.detail.is_some() || row.emphasis,
        italic: false,
    };
    if let viewer_host::RowAction::Activate(object) = row.action {
        drawn.act = Act::Activate(object);
    }
    drawn
}

/// A row that is a line of *What I Changed*, or is `beneath` one, or is about the list.
///
/// Pale where the document no longer has it, struck through where it was taken out by itself, and
/// slanted where it is the point of a save, as in the toolkit windows; its second line says so in words.
fn changes_row(row: &viewer_host::PanelRow, beneath: Option<Moment>) -> Row {
    let line = beneath.or_else(|| row.change.map(|change| change.at));
    let mut drawn = Row::plain(usize::from(beneath.is_some()), row.label.clone());
    drawn.line = line;
    drawn.detail.clone_from(&row.detail);
    drawn.units = if line.is_some() && row.detail.is_some() {
        2
    } else {
        1
    };
    drawn.style.bold = row.emphasis;
    if row.note {
        drawn.colour = DIMMED;
    }
    if row.action != viewer_host::RowAction::Inert {
        drawn.act = Act::Change(row.action.clone());
    }
    if let Some(change) = row.change {
        drawn.style.italic = change.saved;
        drawn.struck = change.stands == viewer_host::past::Stands::TakenOut;
        if change.stands != viewer_host::past::Stands::Done {
            drawn.colour = DIMMED;
        }
    }
    drawn
}

/// What the sidebar shows, gathered by the host from three queries.
///
/// Borrowed rather than owned, and passed on every call rather than kept: the sidebar holds only
/// what the *view* owns — which tab, which subtrees are open, how far each list is scrolled — so
/// nothing here can go stale against the document.
#[derive(Debug, Clone, Copy)]
pub struct Content<'a> {
    /// [`viewer_core::Query::Outline`].
    pub outline: &'a pdf_model::outline::Outline,
    /// [`viewer_core::Query::Layers`].
    pub layers: &'a [Layer],
    /// [`viewer_core::Query::Attachments`].
    pub attachments: &'a [pdf_model::attachment::Attachment],
    /// [`viewer_core::Query::ExternalFiles`]: §14.13.2's associated files outside the document,
    /// listed after the files it holds as rows that offer no save (ADR 2799).
    pub external_files: &'a [pdf_model::attachment::ExternalAssociatedFile],
    /// [`viewer_core::Query::Articles`]: §12.4.3's threads, in the `/Threads` array's order.
    pub articles: &'a [pdf_model::article::Thread],
    /// [`viewer_core::Query::Collection`]: §12.3.5's collection, where the document states one.
    ///
    /// `None` for every document anyone has opened. Where it is `Some`, the files tab draws
    /// §12.3.5.2's folder tree and the schema's visible columns instead of a flat list — the same
    /// files, presented as the clause says a collection shall be presented.
    pub collection: Option<Presentation<'a>>,
    /// §14.3.3's Table 349, from [`viewer_core::Query::Properties`].
    pub information: &'a pdf_model::metadata::Information,
    /// §14.3.2's metadata stream, read — `None` where the catalog names none.
    pub metadata: Option<&'a Result<pdf_model::xmp::Xmp, pdf_model::xmp::XmpError>>,
    /// How many rows §12.3.4's tab has, which is how many pages the document has.
    pub page_count: usize,
    /// The rows of that tab the host has actually fetched.
    ///
    /// **Only the ones about to be drawn, and this used to be every one of them.** A thumbnail is
    /// a decoded image and `viewer_core::Query::Thumbnail` answers one page at a time so that a
    /// host can obey `CLAUDE.md` section 2 — and this one did not: it built the whole list the
    /// first time the tab was shown, which for a thousand-page document stating Table 29's
    /// `/PageMode /UseThumbs` put **121 ms of a 156 ms launch** into decoding miniatures for rows
    /// nobody was looking at. [`Sidebar::visible_pages`] is what a host fills before it draws, and
    /// [`viewer_host::Miniatures`] is what bounds what it keeps.
    ///
    /// A row the host has not fetched is still a row: it draws its number, because §12.4.2 makes
    /// the index what identifies a page when no label does — and [`None`] is a host that has
    /// fetched none of them, which is every host until somebody opens that tab.
    pub pages: Option<&'a viewer_host::Miniatures<pdf_render::Image>>,
    /// The rows of *What I Changed* ([`viewer_host::past::rows`]), which stand under what the document
    /// says about itself: none where nothing was done, and none while nobody looks (ADR 11280).
    pub changes: &'a [viewer_host::PanelRow],
}

/// §12.3.5's collection as this panel needs it: the dictionary, and where the clause says to open.
///
/// The two travel together because neither presents a collection on its own. Table 153 says what
/// the files are and how they are arranged; §12.3.5.1's `/D` says which of them a person is
/// looking at when the document opens, and it is a *resolved* answer rather than the entry —
/// [`viewer_core::Answer::Collection`] explains why the resolution is not a panel's to make.
#[derive(Debug, Clone, Copy)]
pub struct Presentation<'a> {
    /// Table 153, whole, with the schema's columns and §12.3.5.2's folder tree.
    pub collection: &'a pdf_model::collection::Collection,
    /// Which document §12.3.5.1 says shall be presented first.
    pub initial: &'a pdf_model::collection::Initial,
    /// Table 153's `/Sort` applied: the `/EmbeddedFiles` keys in the order the collection states
    /// its items "shall be sorted in the user interface", empty where it states no `/Sort`.
    ///
    /// Resolved for the same reason `initial` is, and applied by
    /// `viewer_host::panel::in_sort_order`, which is one answer for all three windows.
    pub order: &'a [String],
    /// §12.3.6's preview pictures this panel has decoded, by `/EmbeddedFiles` key.
    ///
    /// Three of Table 160's layouts are made of pictures of the attachments rather than of this
    /// document's pages, and a picture is a decoded image — so the host fills these for the rows
    /// it is about to draw and `viewer_host::panel::Previews` bounds what it keeps, exactly as
    /// `pages` does for §12.3.4's miniatures.
    pub previews: &'a viewer_host::panel::Previews<pdf_render::Image>,
}

/// What a click on the sidebar asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    /// §12.3.3: activate this outline item — jump, or trigger whatever `/A` states.
    Activate(ObjectId),
    /// §7.11.4: take this embedded file's bytes out, by its `/EmbeddedFiles` key.
    Extract(String),
    /// §12.3.4: show this page, by its zero-based index.
    ///
    /// A page index rather than an object, unlike the outline's [`Self::Activate`]: §12.3.4's
    /// thumbnail "represent\[s] the contents of its page", and the page is already numbered — so
    /// there is no destination to resolve and nothing for the document to decide.
    GoTo(usize),
    /// §8.11: switch an optional content group on or off.
    SetGroup {
        /// Which group.
        group: ObjectId,
        /// Whether it is now on.
        on: bool,
    },
    /// Something of *What I Changed*: a line's place, going back to it, taking it out, or the list
    /// copied; or something of *About*: a line to type in, what is said in it, a thing taken out.
    Change(viewer_host::RowAction),
    /// The sidebar changed shape — a tab, a disclosure — and wants drawing again.
    Redraw,
    /// Inside the sidebar, on nothing that acts. Swallowed, so it does not reach the page.
    Nothing,
}

/// The three lists a document keeps about itself, as this program draws them.
#[derive(Debug, Default)]
pub struct Sidebar {
    /// Whether the sidebar is shown at all.
    pub shown: bool,
    /// Which list.
    tab: Tab,
    /// Outline items whose open state differs from the document's own `/Count`.
    ///
    /// A *difference* rather than a set of open items, so that §12.3.3's own answer is the
    /// default: "if the item is open, the total number of its open descendants … if the item is
    /// closed, a negative integer". A document that opens its first two levels opens them here,
    /// and this records only what a person changed.
    toggled: std::collections::BTreeSet<usize>,
    /// The lines of *What I Changed* under which what can be done with them is showing.
    opened: std::collections::BTreeSet<Moment>,
    /// Which of the things known show what is beneath them, by [`Marker::Known`]'s numbers.
    known: std::collections::BTreeSet<usize>,
    /// The largest line of the first page, where the document needs a title.
    from_the_page: Option<String>,
    /// The line of *About* typed into.
    said: Option<Said>,
    /// How far each list is scrolled, in logical pixels, never negative.
    scroll: [f32; 6],
    /// Which row the pointer is over, for the hover highlight.
    hovered: Option<usize>,
    /// Which row the keyboard is on, once a click or a key has put it on one.
    cursor: Option<usize>,
    /// Whether the keys go to the list rather than to the page.
    keyboard: bool,
    /// Whether the outline is still being read.
    reading_the_outline: bool,
    /// Table 158's `/Direction` `N`: the window's logical width, where the panel has the window.
    ///
    /// §12.3.5.1, Table 158:
    ///
    /// > N indicates that the window is not split. The entire window region shall be dedicated to
    /// > the file navigation view.
    ///
    /// [`None`] is every other document and is the panel's own width. `viewer_host::panel::whole_window`
    /// is what reads the entry; this is a *width*, because that is the whole of what obeying it
    /// means for a panel that already sits beside the page (ADR 1252).
    dedicated: Option<f32>,
}

/// Where a person left the panel's lists of one document: which outline items they opened or
/// closed, and how far each list is scrolled.
///
/// An outline item is named by its place in the document's own list, so these are the document's
/// and wait with its tab: kept across a change of document they would open the same places of an
/// outline nobody touched (ADR 9768).
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// [`Sidebar`]'s outline items opened or closed by hand.
    toggled: std::collections::BTreeSet<usize>,
    /// The lines of *What I Changed* opened.
    opened: std::collections::BTreeSet<Moment>,
    /// How far each list is scrolled.
    scroll: [f32; 6],
}

impl Sidebar {
    /// Takes where the person left the lists of the document in front, which leaves them as a
    /// document just opened has them.
    pub fn take_places(&mut self) -> Places {
        self.hovered = None;
        self.cursor = None;
        self.keyboard = false;
        Places {
            toggled: std::mem::take(&mut self.toggled),
            opened: std::mem::take(&mut self.opened),
            scroll: std::mem::take(&mut self.scroll),
        }
    }

    /// Puts the lists back where the person left them in this document.
    pub fn put_places(&mut self, places: Places) {
        let Places {
            toggled,
            opened,
            scroll,
        } = places;
        self.hovered = None;
        self.cursor = None;
        self.keyboard = false;
        self.toggled = toggled;
        self.opened = opened;
        self.scroll = scroll;
    }

    /// Table 158's `/Direction` `N`: give the whole window region to the file navigation view.
    ///
    /// `Some(width)` is the window's logical width and `None` puts the panel back at its own. A
    /// person closes the panel to get the page back, which is the way out the clause does not
    /// state and this window has anyway (ADR 1252).
    pub const fn dedicate(&mut self, window: Option<f32>) {
        self.dedicated = window;
    }

    /// How wide the panel is drawn, in device pixels.
    fn wide(&self, scale: f32) -> f32 {
        self.dedicated.unwrap_or(PANEL_WIDTH) * scale
    }

    /// The sidebar's width in device pixels, or zero when it is hidden.
    ///
    /// This is what insets the page: the viewport `viewer-core` is told about is the window less
    /// this, so the page centres itself in what is left rather than behind the sidebar.
    #[must_use]
    pub fn inset(&self, scale: f32) -> u32 {
        if self.shown {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a panel width in pixels: positive, and a few hundred"
            )]
            let width = (self.wide(scale)).round() as u32;
            width
        } else {
            0
        }
    }

    /// Which of §12.3.4's rows are on the screen, so that a host fetches those and no others.
    ///
    /// **The half that makes the panel demand-driven**, and it is answerable only because every
    /// row of that tab is `THUMBNAIL_UNITS` tall whether or not it has a picture — see
    /// [`Content::pages`] for what a height that depended on the fetch cost this host.
    ///
    /// One row of margin either side, because a list is scrolled: a fetch bounded exactly to what
    /// is visible decodes the row a reader is scrolling onto in the frame that shows it.
    #[must_use]
    pub fn visible_pages(&self, page_count: usize, height: u32, scale: f32) -> Range<usize> {
        if !self.shows_pages() {
            return 0..0;
        }
        self.picture_rows(page_count, height, scale)
    }

    /// Which of §12.3.6's picture rows are on the screen, on [`Self::visible_pages`]'s reasoning.
    ///
    /// `count` is how many rows of the files tab carry one of Table 160's thumbnails or previews,
    /// in the order [`viewer_host::panel::collection_rows`] put them. A preview is an embedded
    /// document opened and a page decoded, so the same demand-driven rule applies: fetch what is
    /// on the screen and one row either side (ADR 1251).
    #[must_use]
    pub fn visible_previews(&self, count: usize, height: u32, scale: f32) -> Range<usize> {
        if !self.shows_files() {
            return 0..0;
        }
        self.picture_rows(count, height, scale)
    }

    /// The rows of a list of [`THUMBNAIL_UNITS`]-tall rows that the window is showing.
    fn picture_rows(&self, count: usize, height: u32, scale: f32) -> Range<usize> {
        if count == 0 {
            return 0..0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's height in pixels, which is thousands"
        )]
        let tall = height as f32 / scale.max(0.01);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row's height in row units, which is THUMBNAIL_UNITS and is seven"
        )]
        let row = TEXT_SIZE * ROW_HEIGHT * THUMBNAIL_UNITS as f32;
        let top = self.scrolled();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a row index from a scroll position, both bounded by the list's own length"
        )]
        let first = (top / row.max(1.0)) as usize;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the same"
        )]
        let rows = ((tall - TABS) / row.max(1.0)) as usize;
        let first = first.saturating_sub(1);
        let last = first.saturating_add(rows).saturating_add(2).min(count);
        first.min(last)..last
    }

    /// Which row heights of the current list a window `tall` device pixels high shows, with one
    /// to spare at either end: what is partly shown is drawn, and the drawing decides which that is.
    fn units_shown(&self, tall: f32, scale: f32) -> Range<usize> {
        let row = TEXT_SIZE * ROW_HEIGHT * scale;
        let above = self.scrolled() * scale / row;
        let shown = ((tall - TABS * scale) / row).max(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a scroll position and a window's height, neither negative"
        )]
        let (first, last) = (above as usize, (above + shown) as usize);
        first.saturating_sub(1)..last.saturating_add(2)
    }

    /// Whether §12.3.4's tab is the one showing.
    ///
    /// Asked by the host before it builds the page list, because that list means decoding every
    /// thumbnail the document carries and a document opens at a page rather than at a contact
    /// sheet.
    #[must_use]
    pub const fn shows_pages(&self) -> bool {
        self.shown && matches!(self.tab, Tab::Pages)
    }

    /// Whether §12.3.5's tab is the one showing.
    ///
    /// Asked by the host before it fetches §12.3.6's preview pictures, for the reason
    /// [`Self::shows_pages`] is asked before the page list is built: a preview means opening an
    /// embedded document, and a document opens at a page rather than at a contact sheet.
    #[must_use]
    pub const fn shows_files(&self) -> bool {
        self.shown && matches!(self.tab, Tab::Files)
    }

    /// Whether the files tab is drawing §12.3.6's `FreeForm` scatter rather than a list of rows.
    ///
    /// The one layout of Table 160 that is not a list: "thumbnails for each item in the collection
    /// contents are displayed at a random location on the view". A run of rows with pictures in
    /// them is `FilmStrip` — "a single strip of thumbnails" — and drawing one for the other would
    /// be the presentation the document asked for replaced in silence (trap 5).
    fn scattering(&self, content: Content<'_>) -> bool {
        matches!(self.tab, Tab::Files)
            && content.collection.is_some_and(|presentation| {
                viewer_host::panel::presentation(presentation.collection)
                    == viewer_host::panel::Mode::FreeForm
            })
    }

    /// Where each of `FreeForm`'s thumbnails lands, and the sentences that are not thumbnails.
    ///
    /// One function for the drawing and the hit test, because a scatter a person can see and a
    /// scatter a person can click have to be the same scatter — and the place itself is
    /// `viewer_host::panel::scattered`'s, so that the three windows agree about which file is
    /// where (ADR 1251).
    fn scatter_places(&self, content: Content<'_>, scale: f32) -> (Vec<(Row, f32, f32)>, Vec<Row>) {
        let (mut placed, mut sentences) = (Vec::new(), Vec::new());
        for Listed { row, .. } in self.rows(content, EVERY_ROW) {
            match row.act {
                Act::Extract(_) => placed.push(row),
                _ => sentences.push(row),
            }
        }
        let (strip, thumb) = (TABS * scale, SCATTER_SIDE * scale);
        let room = (
            (self.wide(scale) - thumb).max(0.0),
            scatter_surface(placed.len(), scale),
        );
        let top = strip - self.scrolled() * scale;
        let placed = placed
            .into_iter()
            .map(|row| {
                let name = match &row.act {
                    Act::Extract(name) => name.as_str(),
                    _ => "",
                };
                let (across, down) = viewer_host::panel::scattered(name);
                let at = (across * room.0, top + down * room.1);
                (row, at.0, at.1)
            })
            .collect();
        (placed, sentences)
    }

    /// Shows or hides the sidebar.
    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        self.keyboard = false;
    }

    /// Opens the sidebar on a tab, which is what Table 29's `/PageMode` asks for.
    pub fn show(&mut self, tab: Tab) {
        self.shown = true;
        if self.tab != tab {
            self.tab = tab;
            self.hovered = None;
            self.cursor = None;
        }
    }

    /// Scrolls the current list by a number of **logical** pixels, clamped to its own ends.
    ///
    /// Clamped rather than wrapped or unbounded, for the same reason `Command::Scroll` clamps a
    /// page: a list scrolled past its last row shows nothing and says nothing about why.
    pub fn scroll(&mut self, by: f32, content: Content<'_>, height: u32, scale: f32) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row count and a window height, both thousands at most"
        )]
        let (rows, tall) = (
            self.list(content, 0..0).units() as f32,
            height as f32 / scale.max(0.01),
        );
        // §12.3.6's `FreeForm` is a surface of its own height rather than a stack of rows, so
        // what a person can scroll to is that surface's foot (ADR 1251).
        let extent = if self.scattering(content) {
            scatter_surface(
                self.rows(content, EVERY_ROW)
                    .iter()
                    .filter(|listed| matches!(listed.row.act, Act::Extract(_)))
                    .count(),
                1.0,
            ) + SCATTER_SIDE
        } else {
            rows * (TEXT_SIZE * ROW_HEIGHT)
        };
        let furthest = (extent - (tall - TABS)).max(0.0);
        let at = self.tab.index();
        if let Some(scroll) = self.scroll.get_mut(at) {
            *scroll = (*scroll + by).clamp(0.0, furthest);
        }
    }

    /// How far the current list is scrolled.
    fn scrolled(&self) -> f32 {
        self.scroll.get(self.tab.index()).copied().unwrap_or(0.0)
    }

    /// Remembers where the pointer is, and answers whether the highlight moved.
    pub fn hover(&mut self, at: (f32, f32), content: Content<'_>, scale: f32) -> bool {
        let was = self.hovered;
        self.hovered = self
            .row_at(at, content, scale)
            .map(|(index, _)| index)
            .filter(|_| self.shown);
        was != self.hovered
    }

    /// What a click at a point in the window does.
    ///
    /// `None` for a point outside the sidebar, which is the caller's signal to hand it to the
    /// page. Everything inside is answered, including a click on empty space: a panel that let
    /// clicks fall through to the document underneath it would start a text selection on a page
    /// the person cannot see.
    #[must_use]
    pub fn click(&mut self, at: (f32, f32), content: Content<'_>, scale: f32) -> Option<Hit> {
        if !self.shown || at.0 >= self.wide(scale) {
            return None;
        }
        self.keyboard = true;
        if at.1 < TABS * scale {
            self.show(tab_at(at.0, self.wide(scale)));
            return Some(Hit::Redraw);
        }
        let Some((index, row)) = self.row_at(at, content, scale) else {
            return Some(Hit::Nothing);
        };
        self.cursor = Some(index);
        // §12.3.6's `FreeForm` has no left edge to click: its items are thumbnails at places of
        // their own, and the clause says what one does — "[w]hen a thumbnail is selected, an
        // interactive PDF processor should display the attachment" (ADR 1251).
        if !self.scattering(content) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a nesting depth, which pdf-model bounds"
            )]
            let indent = (MARKER + INDENT * row.depth as f32) * scale;
            if at.0 < indent {
                return Some(match row.marker {
                    Marker::Disclosure { id, .. } => {
                        self.disclose(id);
                        Hit::Redraw
                    }
                    Marker::Line { at, .. } => {
                        self.disclose_line(at);
                        Hit::Redraw
                    }
                    Marker::Known { at, .. } => {
                        self.disclose_known(at);
                        Hit::Redraw
                    }
                    // §8.11.4.3 on `/Locked`: "[t]he state of a locked group cannot be changed
                    // through the user interface of an interactive PDF processor." So the switch is
                    // drawn — a person is entitled to see the state — and clicking it does nothing.
                    Marker::Switch { on, locked: false } => match row.group {
                        Some(group) => Hit::SetGroup { group, on: !on },
                        None => Hit::Nothing,
                    },
                    // A tile's icon says what kind of file the row is and is not a control, so the
                    // row's own `Act` is what a click on it reaches.
                    Marker::Switch { locked: true, .. } | Marker::Picture(_) | Marker::None => {
                        Hit::Nothing
                    }
                });
            }
        }
        if let (Marker::Known { at, .. }, Act::None) = (row.marker, &row.act) {
            // Its name does nothing else.
            self.disclose_known(at);
            return Some(Hit::Redraw);
        }
        Some(row.act.into())
    }

    /// Opens an outline item that is closed, and closes one that is open.
    fn disclose(&mut self, id: usize) {
        if !self.toggled.insert(id) {
            self.toggled.remove(&id);
        }
    }

    /// Shows or hides what can be done with a line of *What I Changed*.
    fn disclose_line(&mut self, at: Moment) {
        if !self.opened.insert(at) {
            self.opened.remove(&at);
        }
    }

    /// The row under a point, and which of the visible rows it is.
    fn row_at(&self, at: (f32, f32), content: Content<'_>, scale: f32) -> Option<(usize, Row)> {
        if !self.shown || at.0 >= self.wide(scale) || at.1 < TABS * scale {
            return None;
        }
        if self.scattering(content) {
            return self.scattered_at(at, content, scale);
        }
        let row_height = TEXT_SIZE * ROW_HEIGHT * scale;
        let offset = at.1 - TABS * scale + self.scrolled() * scale;
        if offset < 0.0 {
            return None;
        }
        // The row that takes up the row height the point is in: a row is as many of them tall as
        // its `units` says, and §12.3.4's thumbnails are why there is more than one kind.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a place in a list from a point below its top, which is not negative"
        )]
        let unit = (offset / row_height) as usize;
        self.rows(content, unit..unit.saturating_add(1))
            .into_iter()
            .next()
            .map(|listed| (listed.index, listed.row))
    }

    /// The scattered thumbnail under a point, and which of them it is.
    ///
    /// The same places [`Self::draw_scatter`] drew, walked from the last to the first so that the
    /// thumbnail a person can see on top is the one a click reaches — a random scatter overlaps,
    /// and the clause asks for the scatter rather than for room between its items.
    fn scattered_at(
        &self,
        at: (f32, f32),
        content: Content<'_>,
        scale: f32,
    ) -> Option<(usize, Row)> {
        let (placed, _) = self.scatter_places(content, scale);
        let thumb = SCATTER_SIDE * scale;
        placed
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (_, x, y))| at.0 >= *x && at.0 < x + thumb && at.1 >= *y && at.1 < y + thumb)
            .map(|(index, (row, _, _))| (index, row.clone()))
    }

    /// Whether an outline item's children are shown.
    ///
    /// §12.3.3's `/Count` states the document's own answer and [`pdf_model::outline::Item::open`]
    /// carries it; the set records only where a person disagreed.
    fn is_open(&self, id: usize, stated: bool) -> bool {
        stated != self.toggled.contains(&id)
    }

    /// The rows of the current tab that meet `wanted`, which is in row heights from the list's
    /// top, in the order they are drawn.
    fn rows(&self, content: Content<'_>, wanted: Range<usize>) -> Vec<Listed> {
        self.list(content, wanted).into_rows()
    }

    /// The current tab's list, walked for the rows that meet `wanted`.
    fn list(&self, content: Content<'_>, wanted: Range<usize>) -> Listing {
        let mut out = Listing::over(wanted);
        match self.tab {
            Tab::Contents => {
                let mut next = 0;
                self.flatten(&content.outline.items, 0, &mut next, &mut out);
                if out.is_empty() {
                    out.push(nothing(if self.reading_the_outline {
                        viewer_host::panel::READING_THE_OUTLINE
                    } else {
                        self.tab.nothing().unwrap_or_default()
                    }));
                }
            }
            Tab::Layers => {
                layer_rows(content.layers, 0, &mut out);
                if out.is_empty() {
                    out.push(nothing(self.tab.nothing().unwrap_or_default()));
                }
            }
            Tab::Files => {
                match content.collection {
                    // §12.3.5: "[i]f this dictionary is present in a PDF document, the interactive
                    // PDF processor shall present the document as a portable collection." The same
                    // files, in §12.3.5.2's folders and with the schema's columns beside them.
                    Some(presentation) => {
                        for row in &viewer_host::panel::collection_rows(
                            presentation.collection,
                            presentation.initial,
                            presentation.order,
                            content.attachments,
                        ) {
                            collection_row(row, 0, presentation.previews, &mut out);
                        }
                    }
                    None => {
                        for file in content.attachments {
                            let mut row = Row::plain(
                                0,
                                file.file_name.clone().unwrap_or_else(|| file.name.clone()),
                            );
                            row.detail = describe(file);
                            // §7.11.4's whole point from a person's side: the bytes are inside the
                            // document and a click takes them out. The key is the tree's, which is
                            // what `Command::Extract` names a file by.
                            row.act = Act::Extract(file.name.clone());
                            out.push(row);
                        }
                    }
                }
                // A list that ends at the reader's bound says so where it ends (ADR 10604).
                let ends = viewer_host::panel::where_the_list_ends(content.attachments.len());
                if let Some(ends) = ends {
                    out.push(nothing(&ends.label));
                }
                // §14.13.2's other form follows either arrangement, the owner's row shape
                // (`doc/questions/A45`): the name, "outside this document" and the relationship
                // where the size would be, and no action, since there are no bytes to take out.
                // `viewer_host::panel::external_rows` is the one wording every window shares.
                for external in viewer_host::panel::external_rows(content.external_files) {
                    let mut row = Row::plain(0, external.label);
                    row.detail = external.detail;
                    out.push(row);
                }
                if out.is_empty() {
                    out.push(nothing(self.tab.nothing().unwrap_or_default()));
                }
            }
            Tab::Pages => {
                // **Every row is the same height, whether or not it has a picture**, and that
                // is what makes the list demand-driven rather than a preference about looks: a
                // row whose height depended on whether its `/Thumb` had been decoded would
                // make the layout a function of the fetch and the fetch a function of the
                // layout, which is exactly why this host used to decode all of them. It is
                // also what lets the rows off the screen be passed over uncounted.
                //
                // A page with no thumbnail is still a row: §12.3.4's NOTE says they "are not
                // required, and can be included for some pages and not for others", so a panel
                // that listed only the pages that have one would be a list of the document's
                // *thumbnails* rather than of its pages.
                out.offer_run(content.page_count, THUMBNAIL_UNITS, |index| {
                    let held = content.pages.and_then(|held| held.get(index));
                    let mut row = Row::plain(
                        0,
                        held.map_or_else(
                            || format!("Page {}", index.saturating_add(1)),
                            |held| held.label.clone(),
                        ),
                    );
                    row.act = Act::GoTo(index);
                    row.units = THUMBNAIL_UNITS;
                    row.image = held.and_then(|held| held.picture.clone());
                    row
                });
                if out.is_empty() {
                    out.push(nothing(self.tab.nothing().unwrap_or_default()));
                }
            }
            // §12.4.3's threads and §14.3.3's information are `viewer_host::panel`'s rows, so
            // that the sentence a reader is shown about an untitled thread or an absent `/Info` is
            // one sentence rather than three. What this host adds is how they are drawn.
            Tab::Articles => {
                for row in &viewer_host::article_rows(content.articles) {
                    out.push(shared_row(row));
                }
            }
            Tab::Document => self.document_rows(content, &mut out),
        }
        out
    }

    /// [`Self::rows`] for §12.3.3, one level at a time.
    ///
    /// `next` numbers **every** item in pre-order, open or not, so that an identity does not
    /// change when a subtree above it closes — a set of open items keyed by a *visible* row index
    /// would reassign every identity on the first click.
    fn flatten(
        &self,
        items: &[pdf_model::outline::Item],
        depth: usize,
        next: &mut usize,
        out: &mut Listing,
    ) {
        for item in items {
            let id = *next;
            *next = next.saturating_add(1);
            let open = self.is_open(id, item.open);
            out.offer(1, || Row {
                depth,
                label: item.title.clone(),
                detail: None,
                style: Style {
                    bold: item.bold,
                    italic: item.italic,
                },
                colour: readable(viewer_host::ItemStyle::of(item)),
                marker: if item.children.is_empty() {
                    Marker::None
                } else {
                    Marker::Disclosure { id, open }
                },
                // **Activation rather than navigation**, because §12.3.3 asks for both halves
                // of one sentence: "jump to a destination or trigger an action associated with
                // the item". A `Follow` here would perform the first half of an item whose `/A`
                // is a URI and silently drop the second.
                act: Act::Activate(item.id),
                group: None,
                units: 1,
                image: None,
                line: None,
                struck: false,
                typed: None,
            });
            if item.children.is_empty() {
                continue;
            }
            if open {
                self.flatten(&item.children, depth.saturating_add(1), next, out);
            } else {
                // The subtree is not drawn, but its identities are still spent, which is what
                // keeps them stable across a close and a reopen.
                let mut skipped = 0;
                count(&item.children, &mut skipped);
                *next = next.saturating_add(skipped);
            }
        }
    }

    /// What the document says of itself, and under it what the person changed.
    fn document_rows(&self, content: Content<'_>, out: &mut Listing) {
        self.about_rows(content, out);
        for row in content.changes {
            let mut drawn = changes_row(row, None);
            let open = drawn.line.is_some_and(|at| self.opened.contains(&at));
            if let Some(at) = drawn.line.filter(|_| !row.children.is_empty()) {
                drawn.marker = Marker::Line { at, open };
            }
            let line = drawn.line;
            out.push(drawn);
            if open {
                for under in &row.children {
                    out.push(changes_row(under, line));
                }
            }
        }
    }

    /// The words of one row, the name's line standing on `foot`: its label, struck through where it
    /// is taken back, and beside it or beneath it what else it says.
    fn draw_words(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        row: &Row,
        (indent, foot): (f32, f32),
        scale: f32,
    ) {
        let (size, width) = (TEXT_SIZE * scale, self.wide(scale));
        let row_height = TEXT_SIZE * ROW_HEIGHT * scale;
        // Clipped by measurement rather than by a clip path: the label is truncated to what
        // fits and an ellipsis says so, which is what a list of sentences needs. A clip would
        // cut a letter in half and say nothing.
        let baseline = foot - row_height * 0.3;
        let room = width - indent - 8.0 * scale;
        let label = elide(chrome, &row.label, size, row.style, room);
        let after = chrome.text(
            list,
            &label,
            (indent, baseline),
            size,
            row.style,
            row.colour,
        );
        if row.struck {
            let middle = baseline - size * 0.28;
            rectangle(list, (indent, middle, after - indent, scale), row.colour);
        }
        if let Some(said) = &row.typed {
            let left = after + 6.0 * scale;
            let room = width - left - 6.0 * scale;
            about::draw_the_line(list, chrome, said, (left, room, baseline), scale);
        } else if let Some(detail) = &row.detail {
            let (left, baseline) = if row.line.is_some() {
                (indent, baseline + row_height * 0.9)
            } else {
                (after + 6.0 * scale, baseline)
            };
            let detail = elide(
                chrome,
                detail,
                size,
                Style::default(),
                width - left - 8.0 * scale,
            );
            chrome.text(
                list,
                &detail,
                (left, baseline),
                size,
                Style::default(),
                DIMMED,
            );
        }
    }

    /// The display list for the sidebar, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        content: Content<'_>,
        height: u32,
        scale: f32,
    ) -> DisplayList {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window height in pixels, which is thousands and not billions"
        )]
        let tall = height as f32;
        let width = self.wide(scale);
        // The list's "page size" is the sidebar itself: nothing here is a page, and what the
        // backends use it for is the extent of the thing being drawn.
        let mut list = DisplayList::new(pdf_render::Size {
            width,
            height: tall,
        });
        if !self.shown {
            return list;
        }
        rectangle(&mut list, (0.0, 0.0, width, tall), BACKGROUND);

        let size = TEXT_SIZE * scale;
        let strip = TABS * scale;
        // §12.3.6's `FreeForm` is a surface rather than a list, so it takes the whole panel below
        // the tabs and the row loop below is skipped entirely (ADR 1251).
        if self.scattering(content) {
            self.draw_scatter(&mut list, chrome, content, tall, size, scale);
            self.draw_tabs(&mut list, chrome, content, size, scale);
            rectangle(&mut list, (0.0, strip - scale, width, scale), EDGE);
            rectangle(&mut list, (width - scale, 0.0, scale, tall), EDGE);
            return list;
        }
        let row_height = TEXT_SIZE * ROW_HEIGHT * scale;
        let first = strip - self.scrolled() * scale;
        for Listed { index, top, row } in self.rows(content, self.units_shown(tall, scale)) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a place in a list and a row's height, both in row heights"
            )]
            let (top, tall_row) = (
                first + top as f32 * row_height,
                row.units as f32 * row_height,
            );
            if top + tall_row < strip || top > tall {
                continue;
            }
            if self.hovered == Some(index) {
                rectangle(&mut list, (0.0, top, width - scale, tall_row), HOVER);
            }
            if self.has_the_keyboard() && self.cursor == Some(index) {
                frame(&mut list, (0.0, top, width - scale, tall_row), scale);
            }
            // §12.3.4's miniature, above its own label and inside the row's box. Scaled to fit
            // the width the panel has, never magnified: the entry is "a small image … of the
            // page's appearance", and a thumbnail blown up past its own grid is a blur claiming
            // to be a page.
            if let Some(image) = &row.image {
                draw_thumbnail(
                    &mut list,
                    image,
                    (0.0, top, width, tall_row - row_height),
                    scale,
                );
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "a nesting depth, which pdf-model bounds"
            )]
            let indent = (MARKER + INDENT * row.depth as f32) * scale;
            // A line of What I Changed has its name in its first line and its place in the second; a
            // miniature has its label in the last.
            let foot = if row.line.is_some() {
                top + row_height
            } else {
                top + tall_row
            };
            draw_marker(
                &mut list,
                row.marker,
                (indent - MARKER * 0.5 * scale, foot - row_height * 0.5),
                scale,
            );
            self.draw_words(&mut list, chrome, &row, (indent, foot), scale);
        }

        // The tab strip is drawn *last*, over its own background: a scrolled row's top half would
        // otherwise appear above the separator, which is what the first run of this panel did.
        // A clip would do the same job and would cut the letters in half rather than hide them.
        self.draw_tabs(&mut list, chrome, content, size, scale);
        rectangle(&mut list, (0.0, strip - scale, width, scale), EDGE);
        rectangle(&mut list, (width - scale, 0.0, scale, tall), EDGE);
        list
    }

    /// §12.3.6's `FreeForm`: each attachment's thumbnail at its own place on the panel.
    ///
    /// > The FreeForm layout provides a simple layout, in which thumbnails for each item in the
    /// > collection contents are displayed at a random location on the view.
    ///
    /// The picture is the attachment's own first page's §12.3.4 `/Thumb` where it states one, and
    /// [`Marker::Picture`]'s drawing where it does not — the panel's own sentence says which files
    /// those were, because an icon passed off as a thumbnail is trap 5's shape (ADR 1251).
    ///
    /// The sentences a list would have at its foot are drawn at the foot here too: a scatter is
    /// where the *files* go, and "this collection lists no files" is not a file.
    fn draw_scatter(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        content: Content<'_>,
        tall: f32,
        size: f32,
        scale: f32,
    ) {
        let (placed, sentences) = self.scatter_places(content, scale);
        let thumb = SCATTER_SIDE * scale;
        for (index, (row, x, y)) in placed.iter().enumerate() {
            if self.hovered == Some(index) {
                rectangle(list, (*x, *y, thumb, thumb), HOVER);
            }
            if self.has_the_keyboard() && self.cursor == Some(index) {
                frame(list, (*x, *y, thumb, thumb), scale);
            }
            match row.image.as_ref() {
                Some(image) => draw_thumbnail(list, image, (*x, *y, thumb, thumb), scale),
                None => draw_marker(
                    list,
                    row.marker,
                    (x + thumb * 0.5, y + thumb * 0.5),
                    scale * 2.0,
                ),
            }
            let label = elide(chrome, &row.label, size, row.style, thumb * 1.6);
            chrome.text(
                list,
                &label,
                (*x, y + thumb + size),
                size,
                row.style,
                row.colour,
            );
        }
        let mut baseline = tall - size * 0.5;
        for row in sentences.iter().rev() {
            let label = elide(
                chrome,
                &row.label,
                size,
                row.style,
                self.wide(scale) - 8.0 * scale,
            );
            chrome.text(
                list,
                &label,
                (4.0 * scale, baseline),
                size,
                row.style,
                row.colour,
            );
            baseline -= TEXT_SIZE * ROW_HEIGHT * scale;
        }
    }

    /// The strip of tab labels across the top, with the current one lit and those of the empty lists
    /// dimmed.
    fn draw_tabs(
        &self,
        list: &mut DisplayList,
        chrome: &Chrome,
        content: Content<'_>,
        size: f32,
        scale: f32,
    ) {
        let strip = TABS * scale;
        let width = self.wide(scale);
        rectangle(list, (0.0, 0.0, width, strip - scale), BACKGROUND);
        #[expect(
            clippy::cast_precision_loss,
            reason = "the number of tabs, which is six"
        )]
        let each = width / Tab::ALL.len() as f32;
        for (index, tab) in Tab::ALL.iter().copied().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "one of five tabs")]
            let left = index as f32 * each;
            if tab == self.tab {
                rectangle(list, (left, 0.0, each, strip - scale), HOVER);
            }
            let label = tab.label();
            let centred = left + (each - chrome.width(label, size, Style::default())) * 0.5;
            chrome.text(
                list,
                label,
                (centred, strip - 10.0 * scale),
                size,
                Style {
                    bold: tab == self.tab,
                    italic: false,
                },
                if self.why_empty(tab, content).is_some() {
                    DIMMED
                } else {
                    Color::BLACK
                },
            );
        }
    }
}

/// The frame round the row the keyboard is on, inside `(left, top, width, height)`: a line rather than a
/// fill, so that it is told from the pointer's highlight and reads over it.
fn frame(list: &mut DisplayList, within: (f32, f32, f32, f32), scale: f32) {
    let (left, top, width, height) = within;
    let line = 1.5 * scale;
    for side in [
        (left, top, width, line),
        (left, top + height - line, width, line),
        (left, top, line, height),
        (left + width - line, top, line, height),
    ] {
        rectangle(list, side, DIMMED);
    }
}

/// How tall §12.3.6's `FreeForm` surface is, in device pixels, for this many thumbnails.
///
/// **From the items rather than from the window**, which is what lets the drawing and the hit test
/// agree without either of them being told how tall the window is — and what keeps a file in the
/// same place when the window is resized, which a scatter measured against the viewport would not.
/// The shape is a square: a scatter of `n` items over a surface `sqrt(n)` items tall is about as
/// crowded whatever `n` is, and four is the floor so that a collection of one file is not a
/// thumbnail alone on a strip of nothing. This is ink and not a reading — the clause states a
/// random location and no extent (ADR 1251).
fn scatter_surface(count: usize, scale: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of a document's embedded files, which is tens"
    )]
    let rows = (count.max(4) as f32).sqrt().ceil();
    rows * (SCATTER_SIDE + TEXT_SIZE * ROW_HEIGHT) * scale
}

/// Which tab a horizontal position is in.
fn tab_at(x: f32, width: f32) -> Tab {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the number of tabs, which is five"
    )]
    let each = width / Tab::ALL.len() as f32;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a tab index from a position already known to be inside the strip"
    )]
    let index = (x / each.max(1.0)) as usize;
    Tab::ALL.get(index).copied().unwrap_or(Tab::Document)
}

/// One [`viewer_host::PanelRow`] of §12.3.5's collection, and everything under it.
///
/// **The arrangement is `viewer_host::panel::collection_rows`'s and the ink is this host's**,
/// which is the division ADR 0711 drew for the other two windows and ADR 1251 extends to this
/// one: §12.3.6's three further layouts tripled what a panel has to decide about a collection —
/// which files are flat, which one is previewed, what size each picture is — and a third copy of
/// those decisions is where two windows begin disagreeing about what the clause says. What is
/// left here is how a row looks: bold for §12.3.5.1's `/D`, dimmed and italic for a sentence
/// about the document, and a taller row for a picture.
fn collection_row(
    row: &viewer_host::PanelRow,
    depth: usize,
    previews: &viewer_host::panel::Previews<pdf_render::Image>,
    out: &mut Listing,
) {
    if row.note {
        out.push(nothing(&row.label));
        return;
    }
    let mut drawn = Row::plain(depth, row.label.clone());
    drawn.detail.clone_from(&row.detail);
    // §12.3.5.1's `/D`: "the document that shall be initially presented in the user interface".
    // The clause states no appearance, so bold is this window's way of setting one row apart —
    // Qt uses a bold `Qt::FontRole` and GTK Adwaita's heading class.
    drawn.style = Style {
        bold: row.emphasis,
        italic: false,
    };
    if let viewer_host::RowAction::Extract { name } = &row.action {
        drawn.act = Act::Extract(name.clone());
    }
    if let Some(picture) = row.picture {
        drawn.marker = Marker::Picture(picture);
        if picture.wants_the_files_own_picture() {
            // §12.3.6's thumbnail and preview are pictures of the *attachment*, so the row is as
            // tall as §12.3.4's miniature rows and carries the file's own first-page `/Thumb`
            // where it states one. Where it states none the marker's drawing stands in, and the
            // panel's own sentence says which files those were (ADR 1251).
            drawn.units = THUMBNAIL_UNITS;
            if let viewer_host::RowAction::Extract { name } = &row.action {
                drawn.image = previews.get(name).and_then(Clone::clone);
            }
        }
    }
    out.push(drawn);
    for child in &row.children {
        collection_row(child, depth.saturating_add(1), previews, out);
    }
}

/// A row that says why a list is empty.
///
/// A list is empty because the *document* said nothing, and saying so is not decoration: an
/// empty panel and a panel this program failed to fill look identical, and only one of them is
/// a fact about the file.
fn nothing(sentence: &str) -> Row {
    let mut row = Row::plain(0, sentence.to_owned());
    row.colour = DIMMED;
    row.style = Style {
        bold: false,
        italic: true,
    };
    row
}

/// §7.11.4's second line for an attachment: what it is and how big the file says it is.
fn describe(file: &pdf_model::attachment::Attachment) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(media) = &file.media_type {
        parts.push(media.clone());
    }
    // Table 45's `/Size` is "the size of the uncompressed embedded file, in bytes" — the
    // document's claim rather than a measurement, which is why it is shown beside the media type
    // rather than presented as a fact about the stream.
    if let Some(size) = file.size {
        parts.push(match size {
            0..=1023 => format!("{size} bytes"),
            1024..=1_048_575 => format!("{} kB", size / 1024),
            _ => format!("{} MB", size / 1_048_576),
        });
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// §8.11.4.3's `/Order`, flattened into rows.
///
/// A collection nests and is **not** disclosable: the clause makes the nesting a statement about
/// the content — "a nested array … specifying the order of the optional content groups" — rather
/// than a place to hide things, and a heading with its groups folded away would be a panel
/// deciding what a person may see. An outline's `/Count` says the opposite in as many words,
/// which is why the two differ here.
fn layer_rows(layers: &[Layer], depth: usize, out: &mut Listing) {
    for layer in layers {
        match layer {
            Layer::Group {
                group,
                name,
                on,
                locked,
                ..
            } => {
                let mut row = Row::plain(
                    depth,
                    name.clone().unwrap_or_else(|| "(unnamed layer)".to_owned()),
                );
                row.marker = Marker::Switch {
                    on: *on,
                    locked: *locked,
                };
                row.group = Some(*group);
                if *locked {
                    row.colour = DIMMED;
                }
                out.push(row);
            }
            Layer::Collection {
                label, children, ..
            } => {
                if let Some(label) = label {
                    let mut row = Row::plain(depth, label.clone());
                    row.style = Style {
                        bold: true,
                        italic: false,
                    };
                    out.push(row);
                }
                layer_rows(children, depth.saturating_add(1), out);
            }
        }
    }
}

/// A row's left-edge marker.
/// Draws §12.3.4's thumbnail inside a row's picture box, fitted and centred.
///
/// > A PDF document may contain thumbnail images representing the contents of its pages in
/// > miniature form.
///
/// The clause states no size for one and no rule for placing it, so both are this program's: the
/// miniature is fitted to the box, kept to its own aspect ratio, and centred.
///
/// **Fitted rather than drawn at its own sample size**, which is a choice and was made the other
/// way first. A thumbnail is typically a few score samples on a side and this box is a hundred
/// and twenty logical pixels tall: at 1:1 the panel shows a stamp in the middle of a lot of
/// background, which tells a person less about the page than the row's label already does. What
/// it costs is a magnification of about two, and §8.9.5.3 is where the file gets a say in how
/// that looks — `/Interpolate` is "an attempt to produce a smooth transition between adjacent
/// sample values when rendering an image whose resolution is significantly lower than that of
/// the output device", which is exactly this, and the backends already honour it.
fn draw_thumbnail(
    list: &mut DisplayList,
    image: &pdf_render::Image,
    box_of: (f32, f32, f32, f32),
    scale: f32,
) {
    let (left, top, width, height) = box_of;
    if image.width == 0 || image.height == 0 || width <= 0.0 || height <= 0.0 {
        return;
    }
    let margin = 6.0 * scale;
    let (room_x, room_y) = (width - margin * 2.0, height - margin);
    if room_x <= 0.0 || room_y <= 0.0 {
        return;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a thumbnail's sample count, which §12.3.4 makes miniature"
    )]
    let (w, h) = (image.width as f32, image.height as f32);
    let factor = (room_x / w).min(room_y / h);
    let (drawn_w, drawn_h) = (w * factor, h * factor);
    let x = left + (width - drawn_w) * 0.5;
    let y = top + margin + (room_y - drawn_h) * 0.5;
    // The unit square carries an image with its top row at unit y = 1 (§8.9.4), so placing the
    // top row at the box's own top takes a flip — the same composition `render-raster`'s
    // presenter makes for a CPU raster.
    list.push(Command::Image {
        image: image.clone().into(),
        transform: Transform {
            a: drawn_w,
            b: 0.0,
            c: 0.0,
            d: -drawn_h,
            e: x,
            f: y + drawn_h,
        },
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
}

/// Table 153's `/View T` icon, drawn as this window's own ink.
///
/// The clause asks for "a small icon" and states nothing about what one looks like, so what is
/// drawn here is a choice: a page for a file and a tabbed box for a folder, with nought to three
/// bars inside naming the kind `viewer_host::panel::Icon` decided. Fills only, no strokes, for
/// the reason [`draw_marker`]'s switch gives — this module draws no strokes so that the two
/// backends' stroke rules never enter an interface's appearance. ADR 1215.
fn draw_tile(
    list: &mut DisplayList,
    picture: viewer_host::panel::Picture,
    centre: (f32, f32),
    scale: f32,
) {
    use viewer_host::panel::Icon;
    let icon = picture.kind();
    let (cx, cy) = centre;
    // §12.3.6 asks for three sizes of the same picture — "a small icon", "thumbnails", "a large
    // size preview" — and this window has one drawing for all of them, so the size is where they
    // differ. The multiples are this host's ink and not the clause's (ADR 1251).
    let grown = match picture {
        viewer_host::panel::Picture::Icon(_) => 1.0,
        viewer_host::panel::Picture::Thumbnail(_) => 2.0,
        viewer_host::panel::Picture::Preview(_) => 3.0,
    };
    let (half, edge) = (5.0 * scale * grown, scale);
    let (left, top, side) = (cx - half, cy - half, half * 2.0);
    if icon == Icon::Folder {
        // A tab above a box, which is what a folder is everywhere a folder is drawn.
        rectangle(list, (left, top, side * 0.45, edge * 2.0), EDGE);
        rectangle(
            list,
            (left, top + edge * 2.0, side, side - edge * 2.0),
            EDGE,
        );
        return;
    }
    // A page: four thin rectangles for its edge, so that what is inside it is legible.
    for border in [
        (left, top, side, edge),
        (left, top + side - edge, side, edge),
        (left, top, edge, side),
        (left + side - edge, top, edge, side),
    ] {
        rectangle(list, border, EDGE);
    }
    let bars: u8 = match icon {
        Icon::Image => 1,
        Icon::Audio => 2,
        Icon::Video => 3,
        Icon::Document => 4,
        // A file whose kind the document did not state is a page with nothing written on it,
        // which is the honest picture for a file nothing is known about.
        Icon::File | Icon::Folder => 0,
    };
    for bar in 0..bars {
        let step = f32::from(bar) * 2.0 * edge;
        rectangle(
            list,
            (
                left + 2.0 * edge,
                top + 2.0 * edge + step,
                side - 4.0 * edge,
                edge,
            ),
            EDGE,
        );
    }
}

fn draw_marker(list: &mut DisplayList, marker: Marker, centre: (f32, f32), scale: f32) {
    let (cx, cy) = centre;
    match marker {
        Marker::None => {}
        Marker::Disclosure { open, .. }
        | Marker::Line { open, .. }
        | Marker::Known { open, .. } => {
            let size = 7.0 * scale;
            let (half, reach) = (size * 0.5, size * 0.45);
            let corners = if open {
                [
                    (cx - half, cy - reach),
                    (cx + half, cy - reach),
                    (cx, cy + reach),
                ]
            } else {
                [
                    (cx - reach, cy - half),
                    (cx + reach, cy),
                    (cx - reach, cy + half),
                ]
            };
            outline_of(list, &corners, EDGE);
        }
        Marker::Picture(picture) => draw_tile(list, picture, centre, scale),
        Marker::Switch { on, locked } => {
            let half = 4.5 * scale;
            rectangle(
                list,
                (cx - half, cy - half, half * 2.0, half * 2.0),
                if locked { BACKGROUND } else { Color::WHITE },
            );
            // The box's edge, drawn as four thin rectangles rather than as a stroke: this module
            // draws fills only, so that the two backends' stroke rules (ADR 0028) never enter an
            // interface's appearance.
            let edge = scale;
            for side in [
                (cx - half, cy - half, half * 2.0, edge),
                (cx - half, cy + half - edge, half * 2.0, edge),
                (cx - half, cy - half, edge, half * 2.0),
                (cx + half - edge, cy - half, edge, half * 2.0),
            ] {
                rectangle(list, side, EDGE);
            }
            if on {
                rectangle(
                    list,
                    (
                        cx - half + 2.0 * scale,
                        cy - half + 2.0 * scale,
                        (half - 2.0 * scale) * 2.0,
                        (half - 2.0 * scale) * 2.0,
                    ),
                    if locked { DIMMED } else { Color::BLACK },
                );
            }
        }
    }
}

/// Every item in a subtree, including the ones a closed parent hides.
fn count(items: &[pdf_model::outline::Item], out: &mut usize) {
    for item in items {
        *out = out.saturating_add(1);
        count(&item.children, out);
    }
}

/// A label cut to the width available, with `…` where anything was dropped.
fn elide(chrome: &Chrome, label: &str, size: f32, style: Style, room: f32) -> String {
    // A row is one line: §12.3.3 states no wrapping, and a newline inside a `/Title` would
    // otherwise leave the rest of the row's text drawn on top of itself.
    let label = label.replace(['\n', '\r', '\t'], " ");
    if chrome.width(&label, size, style) <= room {
        return label;
    }
    let ellipsis = chrome.width("…", size, style);
    let mut kept = String::new();
    let mut used = 0.0;
    for character in label.chars() {
        let mut one = [0_u8; 4];
        let advance = chrome.width(character.encode_utf8(&mut one), size, style);
        if used + advance + ellipsis > room {
            break;
        }
        used += advance;
        kept.push(character);
    }
    // A letter measured alone is measured in its isolated form, and the joined forms the cut
    // label is drawn in can be wider (ADR 1417) — so the cut is checked as it will be drawn.
    while !kept.is_empty() && chrome.width(&format!("{kept}…"), size, style) > room {
        kept.pop();
    }
    kept.push('…');
    kept
}

/// The size the notice is set at, in logical pixels.
///
/// Chosen from the text rather than from taste: `/NOTICE` is wrapped to 98 columns, and 98 cells
/// of Courier's fixed 600-thousandths pitch at this size is 588 logical pixels — narrow enough
/// to fit a window a person has not maximised, and large enough to read.
const NOTICE_SIZE: f32 = 10.0;

/// The line spacing of the notice, as a multiple of its size.
const NOTICE_LEADING: f32 = 1.35;

/// How far the card sits inside the window, in logical pixels.
const NOTICE_MARGIN: f32 = 24.0;

/// How many letters a line of the notices' card has room for in a window `width` device pixels wide:
/// Courier's letters are 600 thousandths of their size.
#[must_use]
pub fn notice_columns(width: u32, scale: f32) -> usize {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a window's width in pixels, which is thousands, and at least twenty letters"
    )]
    let columns = ((width as f32 / scale.max(0.01) - 2.0 * (NOTICE_MARGIN + 16.0))
        / (NOTICE_SIZE * 0.6))
        .max(20.0) as usize;
    columns.min(98)
}

/// The `/NOTICE` this binary carries, shown over the page.
///
/// **This is a licence obligation with a surface.** Both licences covering the compiled-in standard
/// 14 fonts require a *binary* distribution to reproduce their notices "in the documentation and/or
/// other materials provided with the distribution"; `--licences` prints them (ADR 0133), and a
/// command-line flag is a poor answer for a person who is looking at a window. This is the other
/// half, and it is the About panel the project owner asked for.
///
/// Set in Courier and **not re-wrapped**: the file's own line breaks are what keep a BSD
/// licence's paragraphs and a font list's columns readable, and re-flowing text a licence
/// obliges this program to reproduce would be editing it.
#[derive(Debug, Default)]
pub struct About {
    /// Whether the card is over the page.
    pub shown: bool,
    /// How far down the text is scrolled, in logical pixels, never negative.
    scroll: f32,
}

impl About {
    /// Shows or hides the card.
    pub fn toggle(&mut self) {
        self.shown = !self.shown;
        self.scroll = 0.0;
    }

    /// Shows the card with the line of the text at `line` first.
    pub fn show_at(&mut self, line: usize) {
        self.shown = true;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a line of a text a person reads, which is thousands at most"
        )]
        let line = line as f32;
        self.scroll = line * NOTICE_SIZE * NOTICE_LEADING;
    }

    /// The line of the text that stands first on the card.
    #[must_use]
    pub fn first_line(&self) -> usize {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the scroll is never negative, and a text has thousands of lines at most"
        )]
        let line = (self.scroll / (NOTICE_SIZE * NOTICE_LEADING)).round() as usize;
        line
    }

    /// Scrolls the notice, of `lines` lines, by a number of **logical** pixels, clamped to its own ends.
    pub fn scroll(&mut self, by: f32, lines: usize, height: u32, scale: f32) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a line count and a window height, both thousands at most"
        )]
        let (lines, tall) = (lines as f32, height as f32 / scale.max(0.01));
        let content = lines * NOTICE_SIZE * NOTICE_LEADING;
        let furthest = (content - (tall - NOTICE_MARGIN * 4.0)).max(0.0);
        self.scroll = (self.scroll + by).clamp(0.0, furthest);
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        notice: &str,
        width: u32,
        height: u32,
        scale: f32,
    ) -> DisplayList {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let mut list = DisplayList::new(pdf_render::Size {
            width: wide,
            height: tall,
        });
        if !self.shown {
            return list;
        }
        // The page is still there and is still the document; dimming it says the card is over it
        // rather than instead of it, which is what a modal panel with no window manager behind
        // it has to say for itself.
        rectangle(
            &mut list,
            (0.0, 0.0, wide, tall),
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.45,
            },
        );
        let margin = NOTICE_MARGIN * scale;
        let card = (
            margin,
            margin,
            (wide - margin * 2.0).max(0.0),
            (tall - margin * 2.0).max(0.0),
        );
        rectangle(&mut list, card, Color::WHITE);

        let size = NOTICE_SIZE * scale;
        let leading = size * NOTICE_LEADING;
        let left = margin + 16.0 * scale;
        let first = margin + 16.0 * scale + size - self.scroll * scale;
        for (index, line) in notice.lines().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a line index, bounded by the notice's own length"
            )]
            let baseline = first + index as f32 * leading;
            // Bounded by the card rather than clipped: a line above or below it is not drawn at
            // all, which is cheaper than a clip and, for a list of whole lines, identical.
            if baseline < margin + size || baseline > tall - margin {
                continue;
            }
            chrome.mono_text(&mut list, line, (left, baseline), size);
        }
        list
    }
}

/// How tall the find bar is, in logical pixels.
///
/// **A choice, and every number below it is one**: the standard describes no find bar, so this is
/// this host's furniture in the same sense §12.5.6.14's popup window furniture is (ADR 0250). A
/// native host draws a `GtkSearchBar` or a `QToolBar` and never sees any of these.
const FIND_HEIGHT: f32 = 30.0;

/// The find bar's paper.
const FIND_BACKGROUND: Color = Color {
    r: 0.16,
    g: 0.16,
    b: 0.18,
    a: 0.96,
};

/// The box the typed string sits in.
const FIND_FIELD: Color = Color {
    r: 0.10,
    g: 0.10,
    b: 0.11,
    a: 1.0,
};

/// The caret after the typed string, and the text itself.
const FIND_INK: Color = Color {
    r: 0.93,
    g: 0.93,
    b: 0.95,
    a: 1.0,
};

/// The sentence to the right of the box: how many pages are left, or what was found.
const FIND_NOTE: Color = Color {
    r: 0.66,
    g: 0.68,
    b: 0.72,
    a: 1.0,
};

/// The find bar this host draws for itself.
///
/// **The counterpart of `viewer-gtk`'s `GtkSearchBar` and `viewer-qt`'s `QToolBar`, and the reason
/// it looks nothing like either is the point.** What crosses `viewer-core`'s boundary is the
/// vocabulary of a search — `Command::Find`, `Event::Searched` — and the *geometry* of the
/// matches; what a bar looks like is the host's, and this host has no toolkit to ask. So it draws
/// one in `pdf-font`'s compiled-in Helvetica, at an identity transform, exactly as the sidebar and
/// the About card are drawn. ADR 0250, and `doc/ui-boundary.md` is the rule.
#[derive(Debug, Default)]
pub struct FindBar {
    /// Whether the bar is over the page.
    pub shown: bool,
    /// What has been typed into it.
    pub needle: String,
    /// What the last [`viewer_core::Event::Searched`] said, already worded.
    pub note: String,
}

impl FindBar {
    /// Shows the bar, or hides it and forgets what was typed.
    ///
    /// Answers whether it is now shown, because closing it is what sends
    /// [`viewer_core::Find::Stop`] and the caller is the one holding the viewer.
    pub fn toggle(&mut self) -> bool {
        self.shown = !self.shown;
        if !self.shown {
            self.needle.clear();
            self.note.clear();
        }
        self.shown
    }

    /// Adds what a key press typed. Answers whether anything changed.
    pub fn typed(&mut self, text: &str) -> bool {
        let before = self.needle.len();
        self.needle.push_str(text);
        self.needle.len() != before
    }

    /// Removes the last character. Answers whether anything changed.
    pub fn backspace(&mut self) -> bool {
        self.needle.pop().is_some()
    }

    /// How much of the window's top the bar covers, in device pixels: nothing while it is hidden.
    #[must_use]
    pub fn covers(&self, scale: f32) -> f32 {
        if self.shown { FIND_HEIGHT * scale } else { 0.0 }
    }

    /// The bar, in device pixels of the window.
    ///
    /// At the top, across the whole width including the sidebar's — a find bar is about the
    /// document rather than about the page area, which is where both native hosts put theirs
    /// (a `GtkSearchBar` above the pane, a `QToolBar` under the title).
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, width: u32, scale: f32) -> Option<DisplayList> {
        self.draw_labelled(chrome, width, scale, "Find:")
    }

    /// The same bar with another word in front of the box.
    ///
    /// **One line a person types into, for two jobs**: the find bar's string, and the path Ctrl + O
    /// asks for where the two native windows put a file dialogue (ADR 1275). A typed line is the
    /// control this host has, and ADR 1240 section 4 is the argument that a path typed is the
    /// control a chooser is a convenience over rather than a lesser one.
    #[must_use]
    pub fn draw_labelled(
        &self,
        chrome: &Chrome,
        width: u32,
        scale: f32,
        label: &str,
    ) -> Option<DisplayList> {
        if !self.shown {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width in pixels, which is thousands"
        )]
        let wide = width as f32;
        let tall = FIND_HEIGHT * scale;
        let mut list = DisplayList::new(pdf_render::Size {
            width: wide,
            height: tall,
        });
        rectangle(&mut list, (0.0, 0.0, wide, tall), FIND_BACKGROUND);
        rectangle(&mut list, (0.0, tall - scale, wide, scale), EDGE);

        let size = TEXT_SIZE * scale;
        let baseline = f32::midpoint(tall, size * 0.72);
        let mut x = 10.0 * scale;
        x = chrome.text(
            &mut list,
            label,
            (x, baseline),
            size,
            Style::default(),
            FIND_NOTE,
        );
        x += 8.0 * scale;

        // The box is as wide as a third of the window, so that a phrase has room and the note to
        // its right still has some.
        let field = (wide / 3.0).max(120.0 * scale);
        rectangle(
            &mut list,
            (x, 4.0 * scale, field, tall - 8.0 * scale),
            FIND_FIELD,
        );
        chrome.text(
            &mut list,
            &self.needle,
            (x + 6.0 * scale, baseline),
            size,
            Style::default(),
            FIND_INK,
        );
        // A caret, because a box with a string in it and nothing after it does not look like a
        // place a person is typing. One rectangle: this host has no blink and needs none — ADR
        // 0211 says what a caret *looks* like is the host's, and this is the whole of that. It
        // stands where the next character typed will appear, which for a right-to-left string is
        // its left end (ADR 1417).
        let after =
            x + 6.0 * scale + chrome.caret(&self.needle, self.needle.len(), size, Style::default());
        rectangle(
            &mut list,
            (
                after + scale,
                7.0 * scale,
                scale.max(1.0),
                tall - 14.0 * scale,
            ),
            FIND_INK,
        );
        if !self.note.is_empty() {
            chrome.text(
                &mut list,
                &self.note,
                (x + field + 10.0 * scale, baseline),
                size,
                Style::default(),
                FIND_NOTE,
            );
        }
        Some(list)
    }
}

/// How tall the strip of open documents is, in logical pixels.
///
/// The find bar's height, because the two are the same kind of thing — a band of this host's own
/// chrome across the top of the window — and two bands of different heights would read as two
/// unrelated interfaces.
const DOCUMENTS_HEIGHT: f32 = FIND_HEIGHT;

/// The widest one tab is allowed to be, in logical pixels.
///
/// A choice, and written down as one: no clause states a tab strip. Wide enough for a file name,
/// narrow enough that two documents do not each take half a window.
const DOCUMENT_TAB: f32 = 220.0;

/// The strip of open documents this host draws for itself.
///
/// **The counterpart of `viewer-gtk`'s `GtkNotebook` and `viewer-qt`'s `QTabWidget`, and the
/// reason it looks like neither is the point**: what a tab strip *is* belongs to a platform, and
/// this host has no platform to ask. What is shared with the two native windows is
/// `viewer_host::Documents` — which names are open, what closing one does to the front — and this
/// is the picture of it. ADR 1264.
///
/// **Nothing is drawn for one document**, so a window that opened one file is the window it was.
///
/// **It lies over the top of the page rather than taking a band out of the viewport**, which is
/// [`FindBar`]'s own choice one band up and is made here for the same reason: the viewport this
/// host tells `viewer_core` about is what decides where a fitted page sits and what a pointer
/// lands on, and a second offset in that arithmetic is a second place for it to be wrong. The
/// cost is the top thirty logical pixels of a page while a second document is open, and it is
/// written down as a cost rather than left to be discovered.
#[derive(Debug, Default)]
pub struct DocumentStrip {
    /// What each tab says, in the order they are shown.
    pub labels: Vec<String>,
    /// Which of them is in front.
    pub focused: usize,
}

/// How tall the find bar is, in device pixels.
#[must_use]
pub fn find_height(scale: f32) -> f32 {
    FIND_HEIGHT * scale
}

impl DocumentStrip {
    /// How tall the strip is, in device pixels: nothing for a single document, which has none.
    #[must_use]
    pub fn height(&self, scale: f32) -> f32 {
        if self.labels.len() < 2 {
            0.0
        } else {
            DOCUMENTS_HEIGHT * scale
        }
    }

    /// How wide one tab is, in device pixels, for a window of this width.
    fn tab_width(&self, width: u32, scale: f32) -> f32 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width in pixels, which is thousands"
        )]
        let wide = width as f32;
        #[expect(
            clippy::cast_precision_loss,
            reason = "how many documents a person has open, which is units"
        )]
        let count = self.labels.len().max(1) as f32;
        (wide / count).min(DOCUMENT_TAB * scale)
    }

    /// Which tab a press landed on, or nothing for a press that missed the strip.
    ///
    /// `at` is in device pixels of the window, which is what every other hit test in this host
    /// takes (ADR 0118).
    #[must_use]
    pub fn tab_at(&self, at: (f32, f32), width: u32, scale: f32) -> Option<usize> {
        if self.labels.len() < 2 || at.1 < 0.0 || at.1 >= DOCUMENTS_HEIGHT * scale || at.0 < 0.0 {
            return None;
        }
        let each = self.tab_width(width, scale);
        if each <= 0.0 {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a non-negative quotient of two pixel counts, bounded by the test below"
        )]
        let index = (at.0 / each) as usize;
        (index < self.labels.len()).then_some(index)
    }

    /// The strip, in device pixels of the window.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, width: u32, scale: f32) -> Option<DisplayList> {
        if self.labels.len() < 2 {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width in pixels, which is thousands"
        )]
        let wide = width as f32;
        let tall = DOCUMENTS_HEIGHT * scale;
        let mut list = DisplayList::new(pdf_render::Size {
            width: wide,
            height: tall,
        });
        rectangle(&mut list, (0.0, 0.0, wide, tall), BACKGROUND);
        rectangle(&mut list, (0.0, tall - scale, wide, scale), EDGE);

        let each = self.tab_width(width, scale);
        let size = TEXT_SIZE * scale;
        let baseline = f32::midpoint(tall, size * 0.72);
        for (index, label) in self.labels.iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "how many documents a person has open, which is units"
            )]
            let left = each * index as f32;
            if index == self.focused {
                rectangle(&mut list, (left, 0.0, each, tall - scale), HOVER);
            }
            rectangle(
                &mut list,
                (left + each - scale, 3.0 * scale, scale, tall - 6.0 * scale),
                EDGE,
            );
            // Elided by drawing into the tab's own width rather than by measuring: the clipped
            // name is what a strip of tabs shows everywhere, and a name this host cannot fit is a
            // name it says as much of as there is room for.
            let room = each - 12.0 * scale;
            let mut shown = label.as_str();
            while chrome.width(shown, size, Style::default()) > room && !shown.is_empty() {
                // By characters rather than by bytes: a file name is UTF-8 and slicing one in the
                // middle of a code point would panic on a document nobody chose the name of.
                let keep = shown
                    .char_indices()
                    .next_back()
                    .map_or(0, |(index, _)| index);
                shown = &shown[..keep];
            }
            chrome.text(
                &mut list,
                shown,
                (left + 6.0 * scale, baseline),
                size,
                Style::default(),
                if index == self.focused {
                    Color::BLACK
                } else {
                    DIMMED
                },
            );
        }
        Some(list)
    }
}

/// How tall a popup window's title bar is, as a multiple of the text size.
///
/// §12.5.6.14 says a popup "displays text in a popup window" and describes no furniture at all,
/// so every number here is this host's. A native one draws a real window.
const POPUP_TITLE_HEIGHT: f32 = 1.6;

/// How far a popup window's text is inset from its `/Rect`, in logical pixels.
const POPUP_PADDING: f32 = 5.0;

/// The colour a popup's title bar takes where the annotation states no `/C`.
const POPUP_TITLE: Color = Color {
    r: 0.98,
    g: 0.92,
    b: 0.60,
    a: 1.0,
};

/// §12.5.6.14's windows, drawn over the page.
///
/// **A window is not page content**, which is the whole reason this is here rather than in
/// `pdf-model`: the clause says a popup "shall have no appearance stream", so there is nothing
/// for `crate::appearance` to construct and nothing for either backend to be compared on. What
/// crosses from the core is [`viewer_core::PopupWindow`] — a rectangle in the window's own pixels
/// and the strings the document states — and everything below decides what that *looks* like,
/// which is a host's business and is written down as a choice:
///
/// - a title bar in Table 166's `/C`, which is the one thing the standard does say about a
///   popup's appearance: "\[t]he title bar of the annotation's popup window";
/// - Table 172's `/T` in it, "\[t]he text label that shall be displayed in the title bar of the
///   annotation's popup window", with Table 166's `/M` after it where there is room;
/// - the `/Contents` under that, wrapped, with Table 172's own clause's paragraph rule applied
///   (ISO 32000-2 section 12.5.6.2): "\[w]hen
///   separating text into paragraphs, a CARRIAGE RETURN (0Dh) shall be used and not, for example,
///   a LINE FEED character (0Ah)" — so a carriage return starts a paragraph here, and a line feed
///   is accepted as one too, because a reader that obeyed the writer's rule as if it were its own
///   would show a paragraph break as a space. **Errata Collection 3 says whose rule it is**, Issue
///   #90, `/State` `Review` `Completed`: a caret inserts *providing the Contents key, if* after
///   the sentence's opening *When*, so the amended rule opens by naming the act of writing that
///   entry. The quotation keeps the published wording, and the reason for accepting a line feed
///   stops being an inference about who is addressed and becomes what the clause says.
///
/// **A character this interface's own font has no glyph for is counted and said out loud.**
/// [`Chrome::text`] draws a box for one (ADR 0195), which says *that* something is there and cannot
/// say how much: six of the corpus's seven open popups are in Chinese, and a window of boxes with
/// no count is this program showing a note it cannot read without saying so. Trap 5, in an
/// interface.
pub fn popup_windows(
    chrome: &Chrome,
    windows: &[viewer_core::PopupWindow],
    width: u32,
    height: u32,
    scale: f32,
) -> Option<DisplayList> {
    // **What each window says and where it goes is `viewer_host::popup`'s**, shared with the two
    // native hosts (ADR 0613), so that one clause is read once for three programs. This host draws
    // what that answers; the other two place widgets.
    let placed = viewer_host::popup::windows(windows);
    if placed.is_empty() {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "window dimensions are far below f32's exact integer range"
    )]
    let mut list = DisplayList::new(pdf_render::Size::new(width as f32, height as f32));
    for window in &placed {
        draw_popup(chrome, &mut list, window, scale);
    }
    Some(list)
}

/// One window: its paper, its title bar, and as much of its text as fits.
fn draw_popup(
    chrome: &Chrome,
    list: &mut DisplayList,
    window: &viewer_host::Window<'_>,
    scale: f32,
) {
    let (x, y, w, h) = window.place;
    let size = TEXT_SIZE * scale;
    let padding = POPUP_PADDING * scale;
    let bar = size * POPUP_TITLE_HEIGHT;
    // The paper and the edge are the three windows' one choice (ADR 1466); the bar is this one's.
    rectangle(list, (x, y, w, h), viewer_host::popup::EDGE);
    rectangle(
        list,
        (x + 1.0, y + 1.0, w - 2.0, h - 2.0),
        viewer_host::popup::PAPER,
    );
    rectangle(
        list,
        (x + 1.0, y + 1.0, w - 2.0, bar.min(h - 2.0)),
        window.colour.unwrap_or(POPUP_TITLE),
    );

    let room = w - 2.0 * padding;
    if room <= 0.0 {
        return;
    }
    let baseline = y + bar - size * 0.4;
    let used = chrome.text(
        list,
        &elide(
            chrome,
            window.title,
            size,
            Style {
                bold: true,
                italic: false,
            },
            room,
        ),
        (x + padding, baseline),
        size,
        Style {
            bold: true,
            italic: false,
        },
        Color::BLACK,
    );
    // Table 166's `/M`, in whatever format the file spells it — the table makes displaying it a
    // `shall` and puts no format on the string. Only where the title has left room for it.
    if let Some(stamp) = viewer_host::popup::modified(window) {
        let stamp_width = chrome.width(&stamp, size * 0.85, Style::default());
        let at = x + w - padding - stamp_width;
        if at > used + padding {
            chrome.text(
                list,
                &stamp,
                (at, baseline),
                size * 0.85,
                Style::default(),
                DIMMED,
            );
        }
    }

    let line = y + bar + size;
    let bottom = y + h - padding;
    let text = window.text;
    let line = draw_body(
        chrome,
        list,
        window,
        (x + padding, line, room, bottom),
        size,
        scale,
    );
    let line = draw_thread(
        chrome,
        list,
        window,
        (x + padding, line, room, bottom),
        size,
        scale,
    );
    if line > bottom {
        return;
    }
    // What the face could not set. Counted over the whole value rather than per line, because
    // the sentence is about the note and not about a row of it — and it is still worth saying
    // beside the boxes `Chrome::text` now draws, because a count is what a person needs to know
    // whether a word or a paragraph is missing.
    let missing = chrome.without_a_code(text, Style::default());
    if missing > 0 && line <= bottom {
        let note =
            format!("[{missing} characters this interface's font cannot set, shown as boxes]");
        chrome.text(
            list,
            &elide(chrome, &note, size * 0.85, Style::default(), room),
            (x + padding, line),
            size * 0.85,
            Style::default(),
            DIMMED,
        );
    }
}

/// §12.5.6.2's thread, under the text it replies to, and where the next line would go.
///
/// ISO 32000-2 §12.5.6.2, Table 172, the `/RT` value `R`:
///
/// > Interactive PDF processors shall not display replies to an annotation individually but
/// > together in the form of threaded comments.
///
/// `pdf_model::popup` has folded each reply's own window into this one (ADR 1090) and *threaded*
/// is the indent here. A reply's author heads its block, because the one thing a thread has that
/// a longer note does not is more than one person in it.
///
/// `box_` is `(left, line, room, bottom)` in the window's own pixels. The indent stops at four
/// levels: past that the text would be narrower than the depth is informative, and ISO 32000-2's
/// own PDF — the deepest thread anything here has measured — is four hops.
fn draw_thread(
    chrome: &Chrome,
    list: &mut DisplayList,
    window: &viewer_host::Window<'_>,
    box_: (f32, f32, f32, f32),
    size: f32,
    scale: f32,
) -> f32 {
    let (left, mut line, room, bottom) = box_;
    for reply in window.replies {
        let indent = f32::from(u8::try_from(reply.depth.min(4)).unwrap_or(4)) * size;
        let room = room - indent;
        if room <= 0.0 {
            continue;
        }
        let at = left + indent;
        if let Some(who) = reply.title.as_deref().filter(|who| !who.is_empty()) {
            if line > bottom {
                return line;
            }
            chrome.text(
                list,
                &elide(chrome, who, size * 0.85, Style::default(), room),
                (at, line),
                size * 0.85,
                Style::default(),
                DIMMED,
            );
            line += size * 1.25;
        }
        // A reply's own `/RC` is drawn as the window's is.
        if let Some(note) = reply.rich.as_ref() {
            line = rich::draw(
                chrome,
                list,
                note,
                (at, line - size, room, bottom),
                size,
                scale,
            );
            continue;
        }
        for (_, paragraph) in
            viewer_host::popup::paragraphs(reply.text.as_deref().unwrap_or_default())
        {
            for run in wrap(chrome, paragraph, size, room) {
                if line > bottom {
                    return line;
                }
                chrome.label(list, &run, (at, line), size, Style::default(), Color::BLACK);
                line += size * 1.25;
            }
        }
    }
    line
}

/// The window's text and where the next line goes: Table 172's `/RC`, with each run's formatting,
/// where the note states one this program reads, and the plain text otherwise — with what was not
/// drawn of a rich note said under it (ADRs 1642, 1654).
fn draw_body(
    chrome: &Chrome,
    list: &mut DisplayList,
    window: &viewer_host::Window<'_>,
    (left, mut line, room, bottom): (f32, f32, f32, f32),
    size: f32,
    scale: f32,
) -> f32 {
    let Some(note) = window.rich else {
        return draw_plain(chrome, list, window.text, (left, line, room, bottom), size);
    };
    line = rich::draw(
        chrome,
        list,
        note,
        (left, line - size, room, bottom),
        size,
        scale,
    );
    rich::say_what_was_not_drawn(chrome, list, note, (left, line, room, bottom), size)
}

/// Table 166's `/Contents` as the window's text: each of §12.5.6.2's paragraphs, as
/// `viewer_host::popup::paragraphs` splits them, wrapped to `room` and set in the window's own
/// face, from the baseline `line` down to `bottom`; the answer is where the next line would go,
/// past `bottom` where the text did not fit.
fn draw_plain(
    chrome: &Chrome,
    list: &mut DisplayList,
    text: &str,
    (left, mut line, room, bottom): (f32, f32, f32, f32),
    size: f32,
) -> f32 {
    for (_, paragraph) in viewer_host::popup::paragraphs(text) {
        for run in wrap(chrome, paragraph, size, room) {
            if line > bottom {
                return line;
            }
            chrome.label(
                list,
                &run,
                (left, line),
                size,
                Style::default(),
                Color::BLACK,
            );
            line += size * 1.25;
        }
    }
    line
}

/// Where a caret at byte `offset` of a note's window text stands, as the top and the bottom of a
/// line in the window's own pixels — or `None` where the window has no place for one or the place
/// is below the window's bottom edge.
///
/// **The same layout [`popup_windows`] draws**, read out of `popup_carets` rather than worked
/// out a second time, so that the caret cannot stand where the next character does not go (ADR
/// 1739): `draw_plain`'s lines for Table 166's `/Contents`, and `rich::draw`'s glyphs for a
/// window drawn from Table 172's `/RC`, each glyph's edges placed on the `/Contents` offsets its
/// characters are (ADR 1770). A white-space run the layout draws as one space has one place for a
/// caret each side of the space.
#[must_use]
pub fn popup_caret(
    chrome: &Chrome,
    window: &viewer_core::PopupWindow,
    offset: usize,
    scale: f32,
) -> Option<((f32, f32), (f32, f32))> {
    let carets = popup_carets(chrome, window, scale)?;
    let nearest = carets
        .iter()
        .min_by_key(|caret| caret.offset.abs_diff(offset))?;
    Some((
        (nearest.x, nearest.baseline - nearest.height),
        (nearest.x, nearest.baseline + nearest.height * 0.25),
    ))
}

/// The byte offset of a note's window text that a press at `at` puts the caret at: the nearest
/// place on the line under the press, or on the nearest line where the press is between lines —
/// [`popup_caret`]'s inverse, over the same places.
#[must_use]
pub fn popup_offset(
    chrome: &Chrome,
    window: &viewer_core::PopupWindow,
    at: (f32, f32),
    scale: f32,
) -> Option<usize> {
    let carets = popup_carets(chrome, window, scale)?;
    // The line whose band — the caret's own extent, `baseline - height` to
    // `baseline + height / 4` — is nearest the press, and the nearest place on it.
    let band = |caret: &PopupCaret| {
        let middle = caret.baseline - caret.height * 0.375;
        (at.1 - middle).abs()
    };
    let line = carets
        .iter()
        .min_by(|a, b| band(a).total_cmp(&band(b)))?
        .baseline;
    carets
        .iter()
        .filter(|caret| caret.baseline.total_cmp(&line).is_eq())
        .min_by(|a, b| (a.x - at.0).abs().total_cmp(&(b.x - at.0).abs()))
        .map(|caret| caret.offset)
}

/// One place a caret can stand in a note's window text.
struct PopupCaret {
    /// The byte offset into [`viewer_core::PopupWindow::text`].
    offset: usize,
    /// Where the caret stands across, in the window's pixels.
    x: f32,
    /// The baseline of its line.
    baseline: f32,
    /// How far its line reaches above the baseline: the text size for a plain line, the tallest
    /// em for a rich one.
    height: f32,
}

/// Every place a caret can stand in a note's window text, in the layout [`draw_popup`] gives it:
/// [`plain_carets`] for a window drawn from `/Contents`, [`rich_carets`] for one drawn from
/// `/RC`. `None` for a window too narrow to hold text.
fn popup_carets(
    chrome: &Chrome,
    popup: &viewer_core::PopupWindow,
    scale: f32,
) -> Option<Vec<PopupCaret>> {
    let placed = viewer_host::popup::windows(std::slice::from_ref(popup));
    let window = placed.first()?;
    let (x, y, w, h) = window.place;
    let size = TEXT_SIZE * scale;
    let padding = POPUP_PADDING * scale;
    let room = w - 2.0 * padding;
    if room <= 0.0 {
        return None;
    }
    let bottom = y + h - padding;
    let line = y + size * POPUP_TITLE_HEIGHT + size;
    let box_ = (x + padding, line, room, bottom);
    match window.rich {
        Some(note) => rich_carets(chrome, window.text, note, box_, scale),
        None => Some(plain_carets(chrome, window.text, box_, size)),
    }
}

/// The places of a window drawn from Table 172's `/RC`: each glyph `rich::draw` lays out above the
/// window's bottom edge has one at each edge of its stored characters, at the `/Contents` offsets
/// `viewer_host::popup::rich_offsets` aligns them to, and a line that draws nothing has one at its
/// start (ADR 1770). `None` where the note's characters are not `/Contents`' — `pdf_model::popup`
/// draws the plain text then, so a window reaching here with that is a disagreement nobody drew,
/// and it keeps the caret at the end, as a window with no layout does.
fn rich_carets(
    chrome: &Chrome,
    contents: &str,
    note: &pdf_model::popup::RichNote,
    (left, line, room, bottom): (f32, f32, f32, f32),
    scale: f32,
) -> Option<Vec<PopupCaret>> {
    let size = TEXT_SIZE * scale;
    let tables = viewer_host::popup::rich_offsets(contents, note)?;
    // The box `draw_body` hands `rich::draw`, whose top is where the first line's em begins.
    let glyphs = rich::placed(chrome, note, (left, line - size, room, bottom), size, scale);
    let mut carets = Vec::with_capacity(glyphs.len().saturating_mul(2));
    for glyph in glyphs {
        let Some(table) = tables.get(glyph.paragraph) else {
            continue;
        };
        for (byte, x) in [
            (glyph.stored.start, glyph.edges.0),
            (glyph.stored.end, glyph.edges.1),
        ] {
            if let Some(&offset) = table.get(byte) {
                carets.push(PopupCaret {
                    offset,
                    x,
                    baseline: glyph.baseline,
                    height: glyph.height,
                });
            }
        }
    }
    Some(carets)
}

/// The places of a window drawn from Table 166's `/Contents`: each paragraph split where
/// [`draw_plain`] splits it, collapsed and wrapped by [`Wrapped`], one place per character
/// boundary of each line drawn above the window's bottom edge.
fn plain_carets(
    chrome: &Chrome,
    text: &str,
    (left, mut line, room, bottom): (f32, f32, f32, f32),
    size: f32,
) -> Vec<PopupCaret> {
    let mut carets = Vec::new();
    for (start, paragraph) in viewer_host::popup::paragraphs(text) {
        let wrapped = Wrapped::new(chrome, paragraph, size, room);
        // Each word's place in the paragraph as written and in the collapsed text the lines are
        // cut from, which differ wherever the paragraph has a run of white space.
        let mut words = Vec::new();
        let mut collapsed = 0_usize;
        let mut rest = paragraph;
        let mut written = 0_usize;
        while let Some(skip) = rest.find(|c: char| !c.is_whitespace()) {
            let word_start = written.saturating_add(skip);
            let after = &rest[skip..];
            let length = after.find(char::is_whitespace).unwrap_or(after.len());
            words.push((collapsed, word_start, length));
            collapsed = collapsed.saturating_add(length).saturating_add(1);
            written = word_start.saturating_add(length);
            rest = &after[length..];
        }
        let written_at = |offset: usize| {
            words
                .iter()
                .rev()
                .find(|(from, _, _)| *from <= offset)
                .map_or(0, |(from, written, length)| {
                    written.saturating_add(offset.saturating_sub(*from).min(*length))
                })
        };
        for range in &wrapped.lines {
            if line > bottom {
                return carets;
            }
            let text = wrapped.text.get(range.clone()).unwrap_or_default();
            let boundaries = text
                .char_indices()
                .map(|(at, _)| at)
                .chain(std::iter::once(text.len()));
            for at in boundaries {
                carets.push(PopupCaret {
                    offset: start.saturating_add(written_at(range.start.saturating_add(at))),
                    x: left + chrome.caret(text, at, size, Style::default()),
                    baseline: line,
                    height: size,
                });
            }
            line += size * 1.25;
        }
    }
    carets
}

/// Breaks a paragraph into lines that fit `room`, at word boundaries where it can.
///
/// A word longer than the line is broken by character, because the alternative is a line that
/// runs out of the window — and the window is the document's rectangle rather than this host's,
/// so there is nowhere for it to go.
///
/// Each line comes back laid out by [`pdf_font::shaping::Label::line_of`], in the paragraph's
/// direction rather than its own, for [`Chrome::label`] to draw.
fn wrap(chrome: &Chrome, paragraph: &str, size: f32, room: f32) -> Vec<pdf_font::shaping::Label> {
    let wrapped = Wrapped::new(chrome, paragraph, size, room);
    wrapped
        .lines
        .iter()
        .map(|line| pdf_font::shaping::Label::line_of(&wrapped.text, line.clone()))
        .collect()
}

/// A paragraph broken into lines, kept as one paragraph so that each line can be laid out in the
/// paragraph's direction.
struct Wrapped {
    /// The paragraph with its white space collapsed to single spaces, which is what the lines are
    /// cut from and what UAX #9 resolves.
    text: String,
    /// Each line, a byte range of [`Self::text`]; the space a line was broken at is in neither.
    lines: Vec<Range<usize>>,
}

impl Wrapped {
    /// Breaks `paragraph` into lines that fit `room`, at word boundaries where it can.
    ///
    /// A word longer than the line is broken by character, because the alternative is a line that
    /// runs out of the window — and the window is the document's rectangle rather than this
    /// host's, so there is nowhere for it to go.
    fn new(chrome: &Chrome, paragraph: &str, size: f32, room: f32) -> Self {
        let text = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
        let fits = |range: Range<usize>| {
            chrome.width(text.get(range).unwrap_or_default(), size, Style::default()) <= room
        };
        let mut lines = Vec::new();
        let mut line: Option<Range<usize>> = None;
        let mut at: usize = 0;
        for word in text.split(' ') {
            let start = at;
            let end = start.saturating_add(word.len());
            at = end.saturating_add(1);
            let candidate = line.as_ref().map_or(start..end, |line| line.start..end);
            if fits(candidate.clone()) {
                line = Some(candidate);
                continue;
            }
            if let Some(full) = line.take() {
                lines.push(full);
            }
            // The word alone, broken where it stops fitting.
            let mut piece = start..start;
            for (offset, character) in word.char_indices() {
                let next = start
                    .saturating_add(offset)
                    .saturating_add(character.len_utf8());
                if piece.start < piece.end && !fits(piece.start..next) {
                    lines.push(piece.clone());
                    piece = piece.end..piece.end;
                }
                piece.end = next;
            }
            if piece.start < piece.end {
                line = Some(piece);
            }
        }
        if let Some(last) = line {
            lines.push(last);
        }
        if lines.is_empty() {
            lines.push(0..0);
        }
        Self { text, lines }
    }
}

/// How many of Table 234's options this host shows at once.
///
/// A choice and not a clause's: §12.7.5.4 calls a list box "scrollable" and states nothing about
/// how tall either control is. The number is what fits under a widget near the middle of an
/// ordinary window without covering the rest of the form, and the options past it are *counted*
/// rather than dropped in silence — a list that showed twelve of ninety with nothing saying so
/// would be this program hiding the document's own data.
const CHOICE_ROWS: usize = 12;

/// The paper §12.7.5.4's options are listed on.
const CHOICE_PAPER: Color = Color {
    r: 0.99,
    g: 0.99,
    b: 1.0,
    a: 1.0,
};

/// §12.7.5.4's options, listed where a tier-1 host would have put a widget.
///
/// **Why this exists at all, since a tier-2 host normally leaves the form to the page.** The two
/// native hosts place a real `GtkDropDown` or `QComboBox` over the widget and a person picks an
/// option out of it; this host draws the page's own appearance and had no way to *select* anything
/// — the only value it could give a choice field was characters typed into it, which Table 233 bit
/// 19 permits for one of the two combo boxes and forbids for the other and for every list box.
/// So the list is not chrome for its own sake: it is the control the clause's "drop-down list"
/// names, drawn rather than placed. ADR 0596.
///
/// **The geometry is computed once and used twice** — to draw the list and to say which option a
/// click landed on. Two derivations of one layout is how a control comes to show one row and act
/// on another, and neither the page nor the boundary could tell us it had happened.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceList {
    /// The whole list, in the window's device pixels: x, y, width, height.
    frame: (f32, f32, f32, f32),
    /// The rows on the screen, each with the index into Table 234's `/Opt` that it is.
    rows: Vec<(usize, (f32, f32, f32, f32))>,
    /// What each row says, elided to the width, in `rows`' order.
    labels: Vec<String>,
    /// Which of `rows` are selected, in `rows`' order.
    chosen: Vec<bool>,
    /// How many options are not on the screen.
    hidden: usize,
    /// The type size these rows are set at.
    size: f32,
    /// The option a multiple-selection list's arrows have reached, drawn as a ring.
    cursor: Option<usize>,
}

impl ChoiceList {
    /// Lays the options out under (or over) the widget they belong to.
    ///
    /// `over` is the widget's quadrilateral in the **window's** device pixels — `Query::Fields`
    /// answers in the page viewport's, so the caller has already added the sidebar's width, which
    /// is the one addition every overlay in this program makes. `first` is the option to start at:
    /// Table 234's `/TI` for a list box and the selected one for a drop-down, clamped so that a
    /// full window of rows is shown.
    ///
    /// `None` where there is nothing to list, which is a choice field whose `/Opt` is absent:
    /// Table 234 says "\[i]f this entry is not present, no choices should be presented to the
    /// user", so a list with no rows is not drawn at all rather than drawn empty.
    #[must_use]
    pub fn of(
        chrome: &Chrome,
        over: [f32; 8],
        options: &[String],
        selected: &[usize],
        first: usize,
        (width, height, scale): (u32, u32, f32),
    ) -> Option<Self> {
        if options.is_empty() {
            return None;
        }
        let size = TEXT_SIZE * scale;
        let row = size * ROW_HEIGHT;
        let padding = POPUP_PADDING * scale;
        let shown = options.len().min(CHOICE_ROWS);
        let hidden = options.len().saturating_sub(shown);
        let first = first.min(hidden);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window extent in pixels, far inside f32's exact integer range"
        )]
        let (window_width, window_height) = (width as f32, height as f32);
        #[expect(
            clippy::cast_precision_loss,
            reason = "at most CHOICE_ROWS rows plus the count of the rest"
        )]
        let rows_high = row * (shown as f32) + if hidden > 0 { size } else { 0.0 };
        let box_height = rows_high + 2.0 * padding;
        let widest = options
            .iter()
            .skip(first)
            .take(shown)
            .map(|label| chrome.width(label, size, Style::default()))
            .fold(0.0_f32, f32::max);
        let anchor_left = over[0].min(over[2]).min(over[4]).min(over[6]);
        let anchor_right = over[0].max(over[2]).max(over[4]).max(over[6]);
        let anchor_top = over[1].min(over[3]).min(over[5]).min(over[7]);
        let anchor_bottom = over[1].max(over[3]).max(over[5]).max(over[7]);
        let box_width = (widest + 2.0 * padding)
            .max(anchor_right - anchor_left)
            .min(window_width);
        let x = anchor_left.min(window_width - box_width).max(0.0);
        // Under the widget where there is room, and above it where there is not — which is what
        // every drop-down on every platform does and what a widget near the bottom of a page
        // needs. Clamped to the window last, so that a list taller than the window still starts
        // at the top of it rather than off the screen.
        let below = anchor_bottom;
        let y = if below + box_height <= window_height {
            below
        } else {
            (anchor_top - box_height).max(0.0)
        };
        let mut rows = Vec::with_capacity(shown);
        let mut labels = Vec::with_capacity(shown);
        let mut chosen = Vec::with_capacity(shown);
        for (nth, option) in (first..first.saturating_add(shown)).enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "at most CHOICE_ROWS, which is a dozen"
            )]
            let top = y + padding + row * (nth as f32);
            rows.push((option, (x + 1.0, top, box_width - 2.0, row)));
            labels.push(elide(
                chrome,
                &options[option],
                size,
                Style::default(),
                box_width - 2.0 * padding,
            ));
            chosen.push(selected.contains(&option));
        }
        Some(Self {
            frame: (x, y, box_width, box_height),
            rows,
            labels,
            chosen,
            hidden,
            size,
            cursor: None,
        })
    }

    /// The list with a ring round `cursor`'s row: the option a multiple-selection list's arrows
    /// have reached, which is apart from its selection (Table 233 bit 22).
    #[must_use]
    pub fn with_cursor(mut self, cursor: Option<usize>) -> Self {
        self.cursor = cursor;
        self
    }

    /// The first option to list so that `option` is among the rows [`Self::of`] shows: `first`
    /// where it already is, and otherwise the start that moves the list least.
    #[must_use]
    pub fn showing(first: usize, option: usize, count: usize) -> usize {
        let shown = count.clamp(1, CHOICE_ROWS);
        if option < first {
            option
        } else if option >= first.saturating_add(shown) {
            option.saturating_add(1).saturating_sub(shown)
        } else {
            first
        }
    }

    /// Which of Table 234's options a point landed on, if any.
    ///
    /// A point outside every row is `None`, which the caller reads as "not on the list" — the
    /// press that closes it.
    #[must_use]
    pub fn option_at(&self, at: (f32, f32)) -> Option<usize> {
        self.rows
            .iter()
            .find(|(_, (x, y, w, h))| at.0 >= *x && at.0 <= x + w && at.1 >= *y && at.1 <= y + h)
            .map(|(option, _)| *option)
    }

    /// The middle of the row an option is drawn on, where it is on the screen.
    ///
    /// [`Self::option_at`]'s inverse, and it exists for the same reason `Query::Offset` exists
    /// beside `Query::Caret`: something has to be able to *aim* at a row rather than hit-test one.
    /// An assistive technology asking `org.a11y.atspi.Action` for a click names an option and not
    /// a pixel (ADR 0425), and the test that the row drawn and the row picked are one row asks
    /// both questions of the same layout.
    #[must_use]
    pub fn row_middle(&self, option: usize) -> Option<(f32, f32)> {
        self.rows
            .iter()
            .find(|(held, _)| *held == option)
            .map(|(_, (x, y, w, h))| (x + w * 0.5, y + h * 0.5))
    }

    /// Whether a point is anywhere on the list at all.
    #[must_use]
    pub fn covers(&self, at: (f32, f32)) -> bool {
        let (x, y, w, h) = self.frame;
        at.0 >= x && at.0 <= x + w && at.1 >= y && at.1 <= y + h
    }

    /// The list as a display list in the window's own pixels.
    #[must_use]
    pub fn draw(&self, chrome: &Chrome, width: u32, height: u32) -> DisplayList {
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let mut list = DisplayList::new(pdf_render::Size::new(width as f32, height as f32));
        let (x, y, w, h) = self.frame;
        rectangle(&mut list, (x, y, w, h), EDGE);
        rectangle(
            &mut list,
            (x + 1.0, y + 1.0, w - 2.0, h - 2.0),
            CHOICE_PAPER,
        );
        let padding = self.size * (POPUP_PADDING / TEXT_SIZE);
        for (nth, (option, (row_x, row_y, row_w, row_h))) in self.rows.iter().enumerate() {
            if self.chosen.get(nth).copied().unwrap_or_default() {
                // §12.7.5.4 states no highlight for a selection and this host draws one, which is
                // ADR 0407's own reading: the *options* are the clause's and the mark over the
                // chosen one is the platform's, so it is drawn in this interface's colour exactly
                // as a text selection is.
                rectangle(&mut list, (*row_x, *row_y, *row_w, *row_h), HOVER);
            }
            if self.cursor == Some(*option) {
                // Four thin bars rather than a stroke, the way every shape here is a fill.
                let ring = 1.5 * self.size / TEXT_SIZE;
                for bar in [
                    (*row_x, *row_y, *row_w, ring),
                    (*row_x, row_y + row_h - ring, *row_w, ring),
                    (*row_x, *row_y, ring, *row_h),
                    (row_x + row_w - ring, *row_y, ring, *row_h),
                ] {
                    rectangle(&mut list, bar, EDGE);
                }
            }
            let baseline = row_y + row_h - (row_h - self.size) * 0.5 - self.size * 0.22;
            chrome.text(
                &mut list,
                self.labels.get(nth).map_or("", String::as_str),
                (row_x + padding, baseline),
                self.size,
                Style::default(),
                Color::BLACK,
            );
        }
        if self.hidden > 0 {
            let note = format!("{} more", self.hidden);
            let baseline = y + h - padding;
            chrome.text(
                &mut list,
                &note,
                (x + padding, baseline),
                self.size * 0.85,
                Style::default(),
                DIMMED,
            );
        }
        list
    }
}

/// How wide §7.6.4.1's password card is, in logical pixels.
///
/// **Every number under this heading is a choice, and the standard states none of them**: the
/// clause says an interactive processor *should* prompt and describes no window at all, exactly as
/// §12.5.6.14 describes no popup furniture (ADR 0250). A native host asks its toolkit for a
/// `gtk4::PasswordEntry` or a `QLineEdit`; this host has no toolkit and so states its own.
///
/// Wide enough for the clause citation the prompt carries on one line at [`TEXT_SIZE`], because a
/// question a person is answering under pressure should not wrap.
const PASSWORD_WIDTH: f32 = 420.0;

/// How tall it is, in logical pixels: two lines of prose, a box, and a line of instruction.
const PASSWORD_HEIGHT: f32 = 150.0;

/// How far a modal card's contents are inset from its own edge, in logical pixels.
///
/// Shared by all three of them — §7.6.4.1's password, `CLAUDE.md`'s question and its menu — for
/// this crate's standing reason: the second copy of a measurement is where two cards of one
/// program come to look like two programs.
const CARD_PADDING: f32 = 18.0;

/// A modal card's paper.
const CARD_PAPER: Color = Color {
    r: 0.99,
    g: 0.99,
    b: 1.0,
    a: 1.0,
};

/// The box the bullets sit in.
const PASSWORD_FIELD: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};

/// A modal card's own text, and the password card's bullets.
const CARD_INK: Color = Color {
    r: 0.10,
    g: 0.10,
    b: 0.12,
    a: 1.0,
};

/// Table 231 bit 14's echo, which §12.7.5.3 names by example.
///
/// > Characters typed from the keyboard shall instead be echoed in some unreadable form, such as
/// > asterisks or bullet characters.
///
/// That sentence is about a *form field* rather than about this card, and it is quoted here
/// because it is the only place the standard says what an unreadable echo looks like — so this
/// host takes the second of the two examples it gives rather than inventing a third. What a
/// password prompt echoes is stated nowhere at all.
const PASSWORD_ECHO: char = '\u{2022}';

/// What the password card's two keys do.
const PASSWORD_KEYS: &str = "Enter to open  ·  Escape to give up";

/// §7.6.4.1's prompt, drawn by the host that has no toolkit to ask for one.
///
/// **The counterpart of `viewer-gtk`'s `gtk4::PasswordEntry` and `viewer-qt`'s `QLineEdit` with
/// `QLineEdit::Password`**, and it exists because a prompt on `stderr` that reads `stdin` needs a
/// terminal — so a window opened from a desktop launcher could not open an encrypted document at
/// all (ADR 0545). ISO 32000-2 §7.6.4.1's NOTE 2 describes the processor that genuinely cannot ask
/// ("non-interactive PDF readers that do not have a person running them such as printing off-line
/// or on a server"), and a window on a screen is not one of them whatever it was launched from.
///
/// What is *not* here is the attempt policy: how many times to ask, what to say when the attempts
/// are used up, and that an empty entry is a decline rather than the default user password are all
/// [`viewer_host::password`]'s, shared with the other two hosts.
///
/// **The typed password never leaves this value except to [`viewer_core::Command::Open`]**, and it
/// is a [`viewer_core::Secret`] the whole way: the card draws `PASSWORD_ECHO` once per character
/// and never the characters, and no [`std::fmt::Debug`] anywhere in this host can print one.
///
/// [`viewer_host::password`]: https://docs.rs/viewer-host
#[derive(Debug, Default)]
pub struct PasswordCard {
    /// Whether the card is over the page.
    ///
    /// Public because whether a modal card is up decides which keys reach the page, and that
    /// ordering is the host's — the same shape [`About::shown`] and [`FindBar::shown`] have.
    pub shown: bool,
    /// What has been typed, echoed as bullets and read exactly once.
    typed: viewer_core::Secret,
    /// What the card says above the box, and the attempt line under it.
    ///
    /// [`viewer_host::password::prompt`]'s two sentences, unpacked because the card draws them at
    /// two sizes in two colours and every other field here is a thing to draw.
    ///
    /// [`viewer_host::password::prompt`]: https://docs.rs/viewer-host
    prompt: String,
    /// Which attempt this is, and how many there are.
    counted: String,
}

impl PasswordCard {
    /// Puts the card up for one attempt, with nothing typed into it.
    ///
    /// The words are [`viewer_host::password::prompt`]'s, which is what keeps the question this
    /// host asks the same as the two native ones'. The previous attempt's
    /// [`viewer_core::Secret`] is dropped here, which is what clears the buffer it was typed into.
    ///
    /// [`viewer_host::password::prompt`]: https://docs.rs/viewer-host
    pub fn ask(&mut self, words: viewer_host::Wording) {
        self.shown = true;
        self.typed = viewer_core::Secret::new();
        self.prompt = words.question;
        self.counted = words.counted;
    }

    /// Adds what a key press typed. Answers whether anything changed.
    pub fn typed(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        self.typed.push_str(text);
        true
    }

    /// Removes the last character. Answers whether there was one.
    pub fn backspace(&mut self) -> bool {
        self.typed.backspace()
    }

    /// Forgets what was typed without taking the card down.
    ///
    /// The old [`viewer_core::Secret`] is dropped here, which clears the buffer it was in.
    pub fn clear(&mut self) {
        self.typed = viewer_core::Secret::new();
    }

    /// Takes the card down and hands over what was typed.
    ///
    /// Whether an empty answer is a decline is [`viewer_host::password`]'s decision and not this
    /// card's, which is why this hands over the [`viewer_core::Secret`] rather than an `Option`:
    /// Escape and Enter-on-nothing are the same fact about the person, and one place decides what
    /// it means.
    #[must_use]
    pub fn take(&mut self) -> viewer_core::Secret {
        self.shown = false;
        self.prompt = String::new();
        self.counted = String::new();
        std::mem::take(&mut self.typed)
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<DisplayList> {
        if !self.shown {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let mut list = DisplayList::new(pdf_render::Size {
            width: wide,
            height: tall,
        });
        // The page is still there and is still the document, so it is dimmed rather than covered:
        // the same sentence `About::draw` is written under, and the same reason — a modal panel
        // with no window manager behind it has to say for itself that it is *over* something.
        rectangle(
            &mut list,
            (0.0, 0.0, wide, tall),
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.45,
            },
        );
        let (card_wide, card_tall) = (PASSWORD_WIDTH * scale, PASSWORD_HEIGHT * scale);
        let (left, top) = (
            (wide - card_wide).max(0.0) / 2.0,
            (tall - card_tall).max(0.0) / 2.0,
        );
        rectangle(&mut list, (left, top, card_wide, card_tall), CARD_PAPER);

        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let inner = (card_wide - pad * 2.0).max(0.0);
        let mut baseline = top + pad + size;
        for line in wrap(chrome, &self.prompt, size, inner) {
            chrome.label(
                &mut list,
                &line,
                (left + pad, baseline),
                size,
                Style::default(),
                CARD_INK,
            );
            baseline += size * 1.4;
        }
        chrome.text(
            &mut list,
            &self.counted,
            (left + pad, baseline),
            size,
            Style::default(),
            DIMMED,
        );

        // The box, with one bullet per character and a caret after them. Built from the count
        // rather than from the characters, which is the property this card exists to have:
        // `Secret::reveal` is called nowhere in this module.
        let box_top = top + card_tall - pad * 2.0 - size * 3.4;
        let box_tall = size * 1.9;
        rectangle(
            &mut list,
            (left + pad, box_top, inner, box_tall),
            PASSWORD_FIELD,
        );
        rectangle(&mut list, (left + pad, box_top, inner, scale), EDGE);
        rectangle(
            &mut list,
            (left + pad, box_top + box_tall - scale, inner, scale),
            EDGE,
        );
        let echoed: String = std::iter::repeat_n(PASSWORD_ECHO, self.typed.characters()).collect();
        let after = chrome.text(
            &mut list,
            &echoed,
            (
                left + pad + 6.0 * scale,
                box_top + f32::midpoint(box_tall, size * 0.72),
            ),
            size,
            Style::default(),
            CARD_INK,
        );
        rectangle(
            &mut list,
            (
                after + scale,
                box_top + 4.0 * scale,
                scale.max(1.0),
                box_tall - 8.0 * scale,
            ),
            CARD_INK,
        );

        // What the two keys do, because a card with no window manager behind it has no Cancel
        // button to point at. Escape is a *decline* here rather than the selection-clearing row
        // `viewer_host::keys` states, for the reason that module gives: a modal card takes the
        // keyboard before the page does.
        chrome.text(
            &mut list,
            PASSWORD_KEYS,
            (left + pad, top + card_tall - pad),
            size,
            Style::default(),
            DIMMED,
        );
        Some(list)
    }
}

/// How wide the question and the menu are, in logical pixels.
///
/// Wider than [`PASSWORD_WIDTH`] because both carry a document's own reasons, which are sentences
/// this program did not choose the length of.
const RESTRICTION_WIDTH: f32 = 560.0;

/// How the levels' rows are indented, in logical pixels per depth.
const RESTRICTION_INDENT: f32 = 18.0;

/// The row the keyboard is on.
const RESTRICTION_CURSOR: Color = Color {
    r: 0.84,
    g: 0.88,
    b: 0.98,
    a: 1.0,
};

/// The mark on the level that stands, and the one on the levels that do not.
///
/// Two characters rather than a colour, because a tick that was only a shade would say nothing to
/// a person who cannot see the shade — and this window draws its own chrome, so nothing else
/// would.
const RESTRICTION_MARKS: [char; 2] = ['\u{25cf}', '\u{25cb}'];

/// One row of the restrictions menu as the card draws it: its depth, its words and its note.
///
/// A heading is its label; a level is the label behind a filled or an empty mark, for the tick
/// every other toolkit draws. §12.7.6.2's group has the same three depths (ADR 1291).
fn row_words(row: &viewer_host::Row) -> (f32, String, &'static str) {
    let level =
        |chosen: bool, label: &str| format!("{} {label}", RESTRICTION_MARKS[usize::from(!chosen)]);
    match row {
        viewer_host::Row::Scope { label, note, .. } | viewer_host::Row::Machine { label, note } => {
            (0.0, (*label).to_owned(), *note)
        }
        viewer_host::Row::Operation { label, .. } => (1.0, (*label).to_owned(), ""),
        viewer_host::Row::Act { label, note } => (1.0, (*label).to_owned(), *note),
        viewer_host::Row::Level(entry) => (2.0, level(entry.chosen, entry.label), ""),
        viewer_host::Row::ActLevel(entry) => (2.0, level(entry.chosen, entry.label), ""),
    }
}

/// `CLAUDE.md`'s *ask* level, as a card this window draws for itself.
///
/// **The password card's shape, with the entry taken out.** Both hold something until a person
/// says a word, and this host answers both with keys rather than buttons for the reason
/// [`PasswordCard`] records: there is no window manager behind these cards and no Cancel button to
/// point at, so the two keys are named on the card itself. ADR 1145.
#[derive(Debug, Clone, Default)]
pub struct QuestionCard {
    /// Whether the card is over the page.
    ///
    /// Public for [`PasswordCard::shown`]'s reason: whether a modal card is up decides which keys
    /// reach the page, and that ordering is the host's.
    pub shown: bool,
    /// What the document asserts, as `viewer-core` worded it.
    reasons: String,
    /// What this reader set, and what the two answers do.
    choice: String,
    /// What a script asks, where the card holds a script's question rather than *ask*'s (ADR
    /// 1628): the title naming the document, the keys that answer it, and the entry an
    /// `app.response` is typed into.
    script: Option<ScriptAsked>,
    /// What the two keys do, where the question says so itself.
    answers: Option<viewer_host::restriction::Answers>,
}

/// A script's question as [`QuestionCard`] holds it.
#[derive(Debug, Clone, Default)]
struct ScriptAsked {
    /// [`viewer_host::script_asks::title`]'s line: which document asks.
    ///
    /// [`viewer_host::script_asks::title`]: https://docs.rs/viewer-host
    title: String,
    /// The line naming each key and the answer it gives.
    keys: String,
    /// The entry, where the question is answered by typing: what has been typed, and whether it
    /// is echoed as bullets.
    entry: Option<(String, bool)>,
}

impl QuestionCard {
    /// Puts the question up.
    ///
    /// The words are [`viewer_host::asked`]'s, which is what keeps the question this host puts the
    /// same as the two native ones'.
    ///
    /// [`viewer_host::asked`]: https://docs.rs/viewer-host
    pub fn ask(&mut self, words: &viewer_host::Question) {
        self.shown = true;
        self.reasons.clone_from(&words.reasons);
        self.choice.clone_from(&words.choice);
        self.answers = None;
    }

    /// [`Self::ask`], where the two keys do what `answers` say (ADR 11126, sentence 4).
    pub fn ask_with(
        &mut self,
        words: &viewer_host::Question,
        answers: viewer_host::restriction::Answers,
    ) {
        self.ask(words);
        self.answers = Some(answers);
    }

    /// Puts a script's question up: `app.alert`'s message with the keys for its buttons, or
    /// `app.response`'s question with an entry holding `entry`'s default (ADR 1628).
    ///
    /// The words are [`viewer_host::script_asks`]'s, as the two native windows' are.
    ///
    /// [`viewer_host::script_asks`]: https://docs.rs/viewer-host
    pub fn ask_script(
        &mut self,
        title: &str,
        text: &str,
        label: Option<&str>,
        keys: &str,
        entry: Option<(&str, bool)>,
    ) {
        self.shown = true;
        text.clone_into(&mut self.reasons);
        label.unwrap_or_default().clone_into(&mut self.choice);
        self.script = Some(ScriptAsked {
            title: title.to_owned(),
            keys: keys.to_owned(),
            entry: entry.map(|(default, password)| (default.to_owned(), password)),
        });
    }

    /// Adds what a key typed into a script's entry. Answers whether the card has one.
    pub fn type_into(&mut self, text: &str) -> bool {
        match self.entry() {
            Some(typed) => {
                typed.push_str(text);
                true
            }
            None => false,
        }
    }

    /// Takes the last character back out of a script's entry. Answers whether one was there.
    pub fn backspace(&mut self) -> bool {
        self.entry().is_some_and(|typed| typed.pop().is_some())
    }

    /// What a script's entry holds, where the card has one.
    #[must_use]
    pub fn typed(&self) -> Option<&str> {
        self.script
            .as_ref()
            .and_then(|asked| asked.entry.as_ref())
            .map(|(typed, _)| typed.as_str())
    }

    /// The entry's text, to be typed into.
    fn entry(&mut self) -> Option<&mut String> {
        self.script
            .as_mut()
            .and_then(|asked| asked.entry.as_mut())
            .map(|(typed, _)| typed)
    }

    /// Takes the card down, whatever the person answered.
    pub fn answered(&mut self) {
        self.shown = false;
        self.reasons = String::new();
        self.choice = String::new();
        self.script = None;
        self.answers = None;
    }

    /// The line that names each key and the answer it gives.
    fn keys(&self) -> String {
        if let Some(asked) = &self.script {
            return asked.keys.clone();
        }
        let answers = self
            .answers
            .unwrap_or(viewer_host::restriction::Answers::GO_AHEAD_OR_NOT); // not a repair: the card's usual two.
        format!("Enter — {}   ·   Escape — {}", answers.yes, answers.no)
    }

    /// The card's lines in a window `tall` device pixels high, each with whether it is this program's own,
    /// drawn dimmed.
    fn rows(
        &self,
        chrome: &Chrome,
        tall: f32,
        scale: f32,
    ) -> Vec<(pdf_font::shaping::Label, bool)> {
        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let inner = (RESTRICTION_WIDTH * scale - pad * 2.0).max(0.0);
        let blank = || pdf_font::shaping::Label::new("");
        let mut lines: Vec<(pdf_font::shaping::Label, bool)> = Vec::new();
        if let Some(asked) = &self.script {
            lines.extend(
                wrap(chrome, &asked.title, size, inner)
                    .into_iter()
                    .map(|line| (line, true)),
            );
            lines.push((blank(), true));
        }
        // A question's lines are this program's, and its first says what the rest is about: which host an
        // address goes to, or how much a print leaves out. A script's text is one paragraph.
        let mut above = lines.len();
        let paragraphs: Vec<&str> = if self.script.is_some() {
            vec![&self.reasons]
        } else {
            self.reasons.lines().collect()
        };
        for (index, paragraph) in paragraphs.iter().enumerate() {
            if index == 1 {
                above = lines.len();
            }
            lines.extend(
                wrap(chrome, paragraph, size, inner)
                    .into_iter()
                    .map(|line| (line, false)),
            );
        }
        let reasons = above..lines.len();
        lines.push((blank(), true));
        lines.extend(
            wrap(chrome, &self.choice, size, inner)
                .into_iter()
                .map(|line| (line, true)),
        );
        // A script's entry is a line of its own, with a caret after what is typed; a password's
        // is bullets, one per character, as the password card's is.
        if let Some((typed, password)) = self.script.as_ref().and_then(|asked| asked.entry.as_ref())
        {
            let shown: String = if *password {
                std::iter::repeat_n(PASSWORD_ECHO, typed.chars().count()).collect()
            } else {
                typed.clone()
            };
            lines.push((pdf_font::shaping::Label::new(&format!("> {shown}|")), false));
        }
        lines.push((blank(), true));
        lines.push((pdf_font::shaping::Label::new(&self.keys()), true));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of rows in a window, never negative"
        )]
        let fit = ((tall - pad * 2.0) / (size * 1.4)).max(0.0) as usize;
        shorten(&mut lines, reasons, fit);
        lines
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<DisplayList> {
        if !self.shown {
            return None;
        }
        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let card_wide = RESTRICTION_WIDTH * scale;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent, thousands at most"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let lines = self.rows(chrome, tall, scale);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a line count, thousands at most"
        )]
        let rows = lines.len() as f32;
        let card_tall = pad * 2.0 + rows * size * 1.4;
        let mut list = dimmed(wide, tall);
        let (left, top) = (
            (wide - card_wide).max(0.0) / 2.0,
            (tall - card_tall).max(0.0) / 2.0,
        );
        rectangle(&mut list, (left, top, card_wide, card_tall), CARD_PAPER);
        let mut baseline = top + pad + size;
        for (line, dim) in &lines {
            chrome.label(
                &mut list,
                line,
                (left + pad, baseline),
                size,
                Style::default(),
                if *dim { DIMMED } else { CARD_INK },
            );
            baseline += size * 1.4;
        }
        Some(list)
    }
}

/// Makes `lines` as many as `fit` in the window by leaving out the middle of its `reasons`, which are
/// the document's words, with a line that says how many went: this program's own words and the keys
/// that answer them come last, and no document may push them out of the window. The two ends stay,
/// because a path ends with which file it names; which host an address goes to stands above them, in a
/// line that is not among `reasons`.
fn shorten(lines: &mut Vec<(pdf_font::shaping::Label, bool)>, reasons: Range<usize>, fit: usize) {
    let over = lines.len().saturating_sub(fit);
    if over == 0 {
        return;
    }
    // One more than are over, for the line that says so.
    let gone = over.saturating_add(1).min(reasons.len());
    if gone < 2 {
        return;
    }
    let kept = reasons.len().saturating_sub(gone);
    let from = reasons.start.saturating_add(kept.div_ceil(2));
    let said = format!("… {gone} lines that do not fit in this window …");
    lines.splice(
        from..from.saturating_add(gone),
        [(pdf_font::shaping::Label::new(&said), true)],
    );
}

/// `CLAUDE.md`'s four levels, as the menu this window draws for itself.
///
/// **A menu without a menu bar, and driven by the keyboard**, which is what this window's chrome
/// is: the About card and the password card are answered by keys too, because there is no window
/// manager behind any of them. What it offers is `viewer_host::Restrictions::rows` unchanged —
/// the same list the `gtk4::MenuButton` and the `QMenuBar` nest, drawn flat because a card is a
/// list already (ADR 1145).
#[derive(Debug, Clone, Default)]
pub struct RestrictionsCard {
    /// Whether the card is over the page.
    pub shown: bool,
    /// The menu as `viewer-host` states it, taken when the card goes up.
    rows: Vec<viewer_host::Row>,
    /// Which row the keyboard is on — always a level, never a heading.
    at: usize,
}

impl RestrictionsCard {
    /// Puts the menu up, or takes it down, with the levels as they stand now.
    ///
    /// The rows are taken here rather than held, because what the menu says is a function of two
    /// policies that change while the window is up.
    pub fn toggle(&mut self, rows: Vec<viewer_host::Row>) {
        self.shown = !self.shown;
        self.rows = rows;
        if self.shown {
            self.at = self.next_level(0, 1).unwrap_or(0);
        }
    }

    /// Takes the rows again without moving the keyboard — what a choice leaves behind.
    ///
    /// Separate from [`Self::toggle`] because the menu stays up when a level is set: a person
    /// setting three of them should not have to open it three times, and the tick has to follow
    /// the choice.
    pub fn refill(&mut self, rows: Vec<viewer_host::Row>) {
        self.rows = rows;
    }

    /// Takes it down.
    pub fn hide(&mut self) {
        self.shown = false;
        self.rows = Vec::new();
    }

    /// Moves the keyboard to the next level in a direction, stepping over the headings.
    ///
    /// Answers whether it moved: a card at its last row redraws nothing rather than wrapping,
    /// which is what every other list in this window does.
    pub fn move_by(&mut self, by: isize) -> bool {
        let Some(at) = self.next_level(self.at.saturating_add_signed(by), by) else {
            return false;
        };
        let moved = at != self.at;
        self.at = at;
        moved
    }

    /// What choosing the row the keyboard is on would mean.
    #[must_use]
    pub fn chosen(&self) -> Option<viewer_host::Chose> {
        match self.rows.get(self.at) {
            Some(viewer_host::Row::Level(entry)) => Some(entry.chose),
            _ => None,
        }
    }

    /// The level of an act a document asks this machine to do that the keyboard is on, where it
    /// is on one — §12.7.6.2's submission or §O.2.1's `ef` (ADRs 1291, 1331).
    #[must_use]
    pub fn act_level(&self) -> Option<viewer_host::ActLevel> {
        match self.rows.get(self.at) {
            Some(viewer_host::Row::ActLevel(entry)) => Some(entry.level),
            _ => None,
        }
    }

    /// A press at `at`, in the window's device pixels: the row under it becomes the one the
    /// keyboard is on, and the answer is whether that row is one a person can choose.
    ///
    /// **The pointer answers the same rows the arrows do**, and choosing still goes through the
    /// one path Enter takes, so a click and a key cannot mean two things. A press on a heading, on
    /// the card's last line or beside the card chooses nothing and moves nothing.
    pub fn press(&mut self, at: (f32, f32), width: u32, height: u32, scale: f32) -> bool {
        if !self.shown {
            return false;
        }
        let layout = self.layout(width, height, scale);
        let (x, y) = at;
        let within = x >= layout.left && x < layout.left + layout.card_wide;
        let from_top = y - (layout.top + layout.pad);
        if !within || from_top < 0.0 {
            return false;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a non-negative distance in pixels divided by a line height: a small row count"
        )]
        let row = layout
            .first
            .saturating_add((from_top / layout.line) as usize);
        if row >= layout.beyond {
            return false;
        }
        match self.rows.get(row) {
            Some(viewer_host::Row::Level(_) | viewer_host::Row::ActLevel(_)) => {
                self.at = row;
                true
            }
            _ => false,
        }
    }

    /// Where the card and its rows are, for a window this size: [`Self::draw`] and
    /// [`Self::press`] read the one answer, so a row is pressed where it is drawn.
    fn layout(&self, width: u32, height: u32, scale: f32) -> CardLayout {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let line = size * 1.5;
        let card_wide = RESTRICTION_WIDTH * scale;
        // As many rows as the window has room for, and the keyboard's row kept inside them: a
        // whole menu is taller than most windows and the alternative to scrolling it is
        // a menu whose last operations cannot be reached.
        let room = ((tall - pad * 4.0 - line * 2.0) / line).floor().max(1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a row count derived from a window's height, bounded by the line above"
        )]
        let room = (room as usize).min(self.rows.len());
        let first = self.at.saturating_sub(room.saturating_sub(1));
        let beyond = first.saturating_add(room).min(self.rows.len());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row count bounded by the window's own height"
        )]
        let card_tall = pad * 2.0 + line * (beyond.saturating_sub(first) as f32 + 1.0);
        CardLayout {
            first,
            beyond,
            left: (wide - card_wide).max(0.0) / 2.0,
            top: (tall - card_tall).max(0.0) / 2.0,
            card_wide,
            card_tall,
            line,
            size,
            pad,
        }
    }

    /// The first row at or after `from` in a direction that a person can choose.
    fn next_level(&self, from: usize, by: isize) -> Option<usize> {
        let mut at = from;
        loop {
            match self.rows.get(at) {
                None => return None,
                Some(viewer_host::Row::Level(_) | viewer_host::Row::ActLevel(_)) => {
                    return Some(at);
                }
                Some(_) => at = at.checked_add_signed(if by < 0 { -1 } else { 1 })?,
            }
        }
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<DisplayList> {
        if !self.shown {
            return None;
        }
        let CardLayout {
            first,
            beyond,
            left,
            top,
            card_wide,
            card_tall,
            line,
            size,
            pad,
        } = self.layout(width, height, scale);
        let shown = &self.rows[first..beyond];
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let mut list = dimmed(width as f32, height as f32);
        rectangle(&mut list, (left, top, card_wide, card_tall), CARD_PAPER);
        let mut baseline = top + pad + size;
        for (index, row) in shown.iter().enumerate() {
            let on = first.saturating_add(index) == self.at;
            if on {
                rectangle(
                    &mut list,
                    (left, baseline - size, card_wide, line),
                    RESTRICTION_CURSOR,
                );
            }
            let (depth, text, note) = row_words(row);
            let ink = CARD_INK;
            let bold = depth < 1.5;
            let after = chrome.text(
                &mut list,
                &text,
                (left + pad + depth * RESTRICTION_INDENT * scale, baseline),
                size,
                Style {
                    bold,
                    italic: false,
                },
                ink,
            );
            if !note.is_empty() {
                chrome.text(
                    &mut list,
                    &format!("  {note}"),
                    (after, baseline),
                    size,
                    Style::default(),
                    DIMMED,
                );
            }
            baseline += line;
        }
        chrome.text(
            &mut list,
            "↑ ↓ to move   ·   Enter or a click to set   ·   Escape to close",
            (left + pad, baseline),
            size,
            Style::default(),
            DIMMED,
        );
        Some(list)
    }
}

/// Where [`RestrictionsCard`] puts itself and its rows, in the window's device pixels.
struct CardLayout {
    /// The first row shown.
    first: usize,
    /// One past the last row shown.
    beyond: usize,
    /// The card's left edge.
    left: f32,
    /// The card's top edge.
    top: f32,
    /// The card's width.
    card_wide: f32,
    /// The card's height.
    card_tall: f32,
    /// One row's height.
    line: f32,
    /// The text's size.
    size: f32,
    /// The card's padding.
    pad: f32,
}

/// A list the size of the window, with the page dimmed under it.
///
/// The page is still there and is still the document, so it is dimmed rather than covered — the
/// sentence all three modal cards are drawn under, in one place rather than three.
fn dimmed(wide: f32, tall: f32) -> DisplayList {
    let mut list = DisplayList::new(pdf_render::Size {
        width: wide,
        height: tall,
    });
    rectangle(
        &mut list,
        (0.0, 0.0, wide, tall),
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.45,
        },
    );
    list
}

/// The sentence a window says when there is no document to draw, and it stays on the screen.
///
/// **The window stays up rather than calling `std::process::exit(1)`**, on ADR 0545's argument: a
/// window that leaves the process has told a person who launched it from a desktop nothing at all,
/// and `viewer_core::Event::OpenFailed` and a document with no pages are exactly the two cases
/// where the *reason* is the only thing this program has to offer. The two native hosts print their
/// own line into a status bar and stay up too, which is what "all three hosts stay level" means
/// here (ADR 0564); the wording is [`viewer_host::cannot_open`] and [`viewer_host::no_pages`] so
/// that the three say one thing.
///
/// No keyboard, no buttons, and nothing to dismiss: there is no page behind it to get back to. It
/// is drawn over `pdf_render::SURROUND` by the `quorra` binary's `App::without_a_page`, the path
/// ADR 0545 built for a window that has not authenticated and which this is the second user of.
#[derive(Debug, Clone, Default)]
pub struct Refusal {
    /// What the window says, or nothing at all while there is a document.
    said: Option<String>,
}

impl Refusal {
    /// Puts the sentence on the window. Nothing takes it off.
    pub fn say(&mut self, sentence: String) {
        self.said = Some(sentence);
    }

    /// Whether a sentence is up, which is what decides that no key reaches the page.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.said.is_some()
    }

    /// The card, in device pixels of the window.
    #[must_use]
    pub fn draw(
        &self,
        chrome: &Chrome,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Option<DisplayList> {
        let said = self.said.as_deref()?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let mut list = DisplayList::new(pdf_render::Size {
            width: wide,
            height: tall,
        });
        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let card_wide = PASSWORD_WIDTH * scale;
        let inner = (card_wide - pad * 2.0).max(0.0);
        let lines = wrap(chrome, said, size, inner);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a wrapped sentence's line count, which is a handful"
        )]
        let card_tall = pad * 2.0 + size * 1.4 * lines.len() as f32;
        let (left, top) = (
            (wide - card_wide).max(0.0) / 2.0,
            (tall - card_tall).max(0.0) / 2.0,
        );
        rectangle(&mut list, (left, top, card_wide, card_tall), CARD_PAPER);
        // **A border, which §7.6.4.1's card does not need and this one does.** That card is drawn
        // over a page dimmed to 45% black and stands out against it; this one is drawn on a window
        // with no page at all, where the ground is whatever `software::surround` put there — and a
        // near-white card on a near-white ground is a sentence nobody can see.
        for edge in [
            (left, top, card_wide, scale),
            (left, top + card_tall - scale, card_wide, scale),
            (left, top, scale, card_tall),
            (left + card_wide - scale, top, scale, card_tall),
        ] {
            rectangle(&mut list, edge, EDGE);
        }
        let mut baseline = top + pad + size;
        for line in lines {
            chrome.label(
                &mut list,
                &line,
                (left + pad, baseline),
                size,
                Style::default(),
                CARD_INK,
            );
            baseline += size * 1.4;
        }
        Some(list)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CHOICE_ROWS, ChoiceList, Chrome, PASSWORD_ECHO, PasswordCard, RestrictionsCard, Set,
        Sidebar, Style,
    };
    use pdf_render::{Color, DisplayList};

    /// A document's words, however many, leave the question's own and the keys in the window: the
    /// middle of them goes, and a line says how many lines went.
    #[test]
    fn a_long_question_keeps_its_keys_in_the_window() {
        let line = |text: &str| (pdf_font::shaping::Label::new(text), false);
        let whole = |count: usize| -> Vec<_> { (0..count).map(|_| line("x")).collect() };
        let mut lines = whole(100);
        super::shorten(&mut lines, 2..90, 30);
        assert_eq!(lines.len(), 30);
        let mut lines = whole(30);
        super::shorten(&mut lines, 2..20, 30);
        assert_eq!(lines.len(), 30, "what fits is shown whole");
        // A window too small for this program's own words has nothing of the document's.
        let mut lines = whole(30);
        super::shorten(&mut lines, 2..20, 5);
        assert_eq!(lines.len(), 13);
    }

    /// Finding 3404-C05: a card too small for a long link still draws the line that names its host, which
    /// is what the card draws for the same question with nothing after that line.
    #[test]
    fn a_card_too_small_for_an_address_keeps_its_host() {
        let chrome = Chrome::new().expect("the faces of this build");
        let uri = format!(
            "https://www.bank.example:{}@evil.example/{}",
            "a".repeat(2_000),
            "a".repeat(2_000)
        );
        let words = viewer_host::asked_to_open(&uri, "the opener");
        let mut card = super::QuestionCard::default();
        card.ask(&words);
        let rows = |tall: f32| -> Vec<_> {
            let rows = card.rows(&chrome, tall, 1.0);
            rows.into_iter().map(|(line, _)| line).collect()
        };
        let wrapped = |line: &str| {
            let room = super::RESTRICTION_WIDTH - super::CARD_PADDING * 2.0;
            super::wrap(&chrome, line, super::TEXT_SIZE, room).remove(0)
        };
        let host = words.reasons.lines().next().expect("a first line");
        assert!(host.contains("evil.example"), "{host}");
        assert_eq!(rows(300.0)[0], wrapped(host));
        assert!(rows(300.0).len() < rows(6_000.0).len(), "the rest was cut");
    }

    /// ISO 32000-2 §12.3.3's items are named here by their place in one document's outline, so
    /// what a person opened, and how far they scrolled, leaves the panel with its document and
    /// comes back with it (ADR 9768).
    #[test]
    fn a_documents_places_leave_the_panel_and_come_back() {
        let mut panel = Sidebar::default();
        panel.toggled.insert(3);
        panel.scroll = [40.0; 6];
        panel.hovered = Some(2);
        let left = panel.take_places();
        assert!(panel.toggled.is_empty(), "the next document's outline");
        assert!(panel.scroll.iter().all(|at| *at <= 0.0), "from its top");
        assert_eq!(panel.hovered, None, "no row of it is under the pointer");
        panel.put_places(left);
        assert!(panel.toggled.contains(&3));
        assert!(panel.scroll.iter().all(|at| *at > 0.0));
    }

    /// An arrow moves one option from the selection's edge, is held at either end of `/Opt`, and
    /// starts at the first option where nothing is selected (ADR 1786).
    #[test]
    fn an_arrow_selects_the_next_option_and_holds_at_the_ends() {
        assert_eq!(viewer_host::stepped(&[1], 4, true), Some(2));
        assert_eq!(viewer_host::stepped(&[1], 4, false), Some(0));
        assert_eq!(viewer_host::stepped(&[3], 4, true), Some(3));
        assert_eq!(viewer_host::stepped(&[0], 4, false), Some(0));
        assert_eq!(viewer_host::stepped(&[], 4, true), Some(0));
        assert_eq!(viewer_host::stepped(&[], 4, false), Some(0));
        // Several selected: down from the last of them, up from the first.
        assert_eq!(viewer_host::stepped(&[1, 2], 4, true), Some(3));
        assert_eq!(viewer_host::stepped(&[1, 2], 4, false), Some(0));
        assert_eq!(viewer_host::stepped(&[], 0, true), None);
    }

    /// The list scrolls only where the arrow's option has left the rows on the screen.
    #[test]
    fn the_list_scrolls_to_keep_the_arrow_s_option_on_the_screen() {
        let count = CHOICE_ROWS + 8;
        assert_eq!(ChoiceList::showing(2, 5, count), 2);
        assert_eq!(ChoiceList::showing(2, 1, count), 1);
        assert_eq!(
            ChoiceList::showing(2, 2 + CHOICE_ROWS, count),
            3,
            "one row past the last shown moves the list one row"
        );
        assert_eq!(ChoiceList::showing(0, 3, 4), 0);
    }

    /// The fills a line of chrome draws, as text, for comparing two drawings of it.
    fn drawn(chrome: &Chrome, text: &str) -> String {
        let mut list = DisplayList::new(pdf_render::Size {
            width: 400.0,
            height: 40.0,
        });
        chrome.text(
            &mut list,
            text,
            (0.0, 20.0),
            12.0,
            Style::default(),
            Color::BLACK,
        );
        format!("{:?}", list.commands())
    }

    /// The pair of isolates a question puts round a document's string (ADR 8271) draws nothing and
    /// takes no room, in the faces compiled in and so before any search of the machine's (ADR
    /// 11119).
    #[test]
    fn an_isolated_name_is_drawn_as_the_name_alone() {
        let chrome = Chrome::compiled_in_only().expect("the compiled-in faces load");
        let isolated = "\u{2068}drive.pdf\u{2069}";
        assert_eq!(drawn(&chrome, isolated), drawn(&chrome, "drive.pdf"));
        assert_eq!(chrome.without_a_code(isolated, Style::default()), 0);
    }

    /// A Hebrew label is drawn right to left from its left edge (ADR 1417): the drawing of "שלום"
    /// is the drawing of its four letters set one after another in the reverse order, which is
    /// what UAX #9 displays a right-to-left paragraph as. The compiled-in face has no Hebrew, so
    /// the letters are the machine's; skips with a sentence where it offers none.
    #[test]
    fn a_hebrew_label_is_drawn_in_display_order() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let stored = "\u{5E9}\u{5DC}\u{5D5}\u{5DD}";
        let _ = chrome.width(stored, 12.0, Style::default());
        chrome.settle();
        if chrome.without_a_code(stored, Style::default()) > 0 {
            eprintln!("skipped: this machine offers no face for the label's Hebrew letters");
            return;
        }
        let mut list = DisplayList::new(pdf_render::Size {
            width: 400.0,
            height: 40.0,
        });
        let mut x = 0.0;
        for letter in stored.chars().rev() {
            x = chrome.text(
                &mut list,
                &letter.to_string(),
                (x, 20.0),
                12.0,
                Style::default(),
                Color::BLACK,
            );
        }
        assert_eq!(drawn(&chrome, stored), format!("{:?}", list.commands()));
    }

    /// The find bar's caret stands where the next character typed appears: after a Latin string,
    /// and at the left end of a right-to-left one (ADR 1413's convention, ADR 1417).
    #[test]
    fn the_caret_follows_the_display_order() {
        let chrome = Chrome::compiled_in_only().expect("the compiled-in faces load");
        let style = Style::default();
        let latin = "Find me";
        let width = chrome.width(latin, 12.0, style);
        assert!((chrome.caret(latin, latin.len(), 12.0, style) - width).abs() < 1e-3);
        let hebrew = "\u{5E9}\u{5DC}\u{5D5}\u{5DD}";
        assert!(chrome.caret(hebrew, hebrew.len(), 12.0, style).abs() < 1e-3);
        let width = chrome.width(hebrew, 12.0, style);
        assert!((chrome.caret(hebrew, 0, 12.0, style) - width).abs() < 1e-3);
    }

    /// An Arabic label is drawn in its joined forms from the machine's face, with no box, once the
    /// face has landed (ADRs 1406, 1414, 1417). Skips with a sentence where the machine offers no
    /// face for them, as ADR 1154's tests do.
    #[test]
    fn an_arabic_label_is_joined_and_drawn_from_the_machine() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let stored = "\u{633}\u{644}\u{627}\u{645}";
        let _ = chrome.width(stored, 12.0, Style::default());
        chrome.settle();
        let (label, sets) = chrome.laid_out(stored, Style::default());
        let drawn: Vec<char> = label.glyphs().iter().map(|glyph| glyph.character).collect();
        assert_eq!(drawn, ['\u{645}', '\u{FEFC}', '\u{FEB3}']);
        if sets.iter().any(|(set, _)| matches!(set, Set::Missing)) {
            eprintln!("skipped: this machine offers no face for the joined forms of the label");
            return;
        }
        assert!(sets.iter().all(|(set, _)| matches!(set, Set::Machine(..))));
    }

    /// A word the compiled-in faces lack is set in one machine face where the machine has one
    /// stating the whole word (ADR 1430).
    ///
    /// Urdu "کہانی" displays heh goal in its medial form U+FBA9 between a joined kaf and alef. A
    /// lam asked for first, as an earlier label would have, is answered by a face that — on a
    /// machine with Noto Arabic — states kaf's, alef's and noon's forms and lacks U+FBA9, and
    /// asking character by character then set the word in two faces. Skips with a sentence where
    /// the machine offers no face for the word.
    #[test]
    fn a_word_is_set_in_one_machine_face() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let _ = chrome.width("\u{644}", 12.0, Style::default());
        chrome.settle();
        let stored = "\u{6A9}\u{6C1}\u{627}\u{646}\u{6CC}";
        let _ = chrome.width(stored, 12.0, Style::default());
        chrome.settle();
        let (label, sets) = chrome.laid_out(stored, Style::default());
        let drawn: Vec<char> = label.glyphs().iter().map(|glyph| glyph.character).collect();
        assert!(
            drawn.contains(&'\u{FBA9}'),
            "heh goal is displayed in its medial form: {drawn:?}"
        );
        if sets.iter().any(|(set, _)| matches!(set, Set::Missing)) {
            eprintln!("skipped: this machine offers no single face for the word");
            return;
        }
        let faces: std::collections::BTreeSet<usize> = sets
            .iter()
            .filter_map(|(set, _)| match set {
                Set::Machine(index, _) => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(faces.len(), 1, "one face for the word {drawn:?}: {sets:?}");
    }

    /// A popup's paragraph is wrapped into lines that read in the paragraph's direction: the
    /// second line of "Introduction של עו." begins with Hebrew and keeps its full stop at the
    /// right, where a left-to-right paragraph ends, rather than at the left (UAX #9's P2 and P3
    /// are the paragraph's; ADR 1417's rule for a label is not a wrapped line's).
    #[test]
    fn a_wrapped_line_reads_in_its_paragraphs_direction() {
        let chrome = Chrome::compiled_in_only().expect("the compiled-in faces load");
        let paragraph = "Introduction \u{5E9}\u{5DC} \u{5E2}\u{5D5}.";
        let room = chrome.width("Introduction", 12.0, Style::default()) + 1.0;
        let lines = super::wrap(&chrome, paragraph, 12.0, room);
        assert_eq!(lines.len(), 2);
        let second: Vec<char> = lines[1]
            .glyphs()
            .iter()
            .map(|glyph| glyph.character)
            .collect();
        assert!(!lines[1].right_to_left());
        assert_eq!(
            second,
            ['\u{5D5}', '\u{5E2}', ' ', '\u{5DC}', '\u{5E9}', '.']
        );
        // And the drawing is that label's: the full stop's fill is the line's last.
        let mut list = DisplayList::new(pdf_render::Size {
            width: 400.0,
            height: 40.0,
        });
        let end = chrome.label(
            &mut list,
            &lines[1],
            (0.0, 20.0),
            12.0,
            Style::default(),
            Color::BLACK,
        );
        assert!(end > 0.0);
    }

    /// The words a prompt shows, so the card can be driven without a `viewer-host` in the test.
    fn words() -> viewer_host::Wording {
        viewer_host::password::prompt("locked.pdf", 1, 3)
    }

    /// What the card echoes is a count of bullets and never a character of the password.
    ///
    /// **The property the whole item is about**, and it is checkable without a window: the card
    /// holds a [`viewer_core::Secret`], its own [`std::fmt::Debug`] goes through that type's, and
    /// the only thing it draws is [`PASSWORD_ECHO`] repeated.
    #[test]
    fn the_card_never_holds_or_prints_what_was_typed() {
        let mut card = PasswordCard::default();
        card.ask(words());
        assert!(card.typed("hunter2"));
        let printed = format!("{card:?}");
        assert!(
            !printed.contains("hunter2"),
            "the card printed the password: {printed}"
        );
        assert!(printed.contains("7 character(s)"), "{printed}");
        assert_eq!(PASSWORD_ECHO, '\u{2022}', "§12.7.5.3's bullet");
    }

    /// Editing, and that taking the card down hands the password over exactly once.
    #[test]
    fn the_card_edits_and_hands_over_once() {
        let mut card = PasswordCard::default();
        card.ask(words());
        assert!(card.shown);
        assert!(
            !card.typed(""),
            "a key that produced no text changes nothing"
        );
        assert!(card.typed("abc"));
        assert!(card.backspace());
        let taken = card.take();
        assert_eq!(taken.reveal(), "ab");
        assert!(!card.shown, "taking the answer takes the card down");
        assert!(
            card.take().is_empty(),
            "a second take answers with nothing rather than with the same password again"
        );
    }

    /// Escape's route: the buffer is cleared, and what is handed over is then a decline.
    ///
    /// The decision that an empty answer *is* a decline is `viewer_host::password::supplied`'s and
    /// is tested there; what this checks is that this card reaches it with nothing.
    #[test]
    fn clearing_leaves_the_card_up_with_nothing_in_it() {
        let mut card = PasswordCard::default();
        card.ask(words());
        card.typed("wrong");
        card.clear();
        assert!(card.shown, "clearing is not the same as answering");
        assert!(card.take().is_empty());
    }

    /// The menu's keyboard steps over the headings, both ways, and stops at the ends.
    ///
    /// **A list with unreachable entries is the defect this asserts against.** Every operation's
    /// levels sit under two headings, so a cursor that did not skip them would land on a row that
    /// chooses nothing — and one that skipped them by counting rather than by kind would walk
    /// past the first level of every operation the day a heading gains a line.
    #[test]
    fn the_menus_keyboard_lands_only_on_levels() {
        let standing = viewer_host::Restrictions::new(viewer_core::RestrictionPolicy::default());
        let mut card = RestrictionsCard::default();
        card.toggle(standing.rows());
        assert!(card.shown);
        let (mut chosen, mut acts) = (Vec::new(), Vec::new());
        loop {
            match (card.chosen(), card.act_level()) {
                (Some(chose), None) => chosen.push(chose),
                (None, Some(level)) => acts.push(level),
                other => panic!("the cursor is on one level and nothing else: {other:?}"),
            }
            if !card.move_by(1) {
                break;
            }
        }
        // Every operation's four levels under the window's heading and five under the document's,
        // which is `viewer_host::Restrictions::entries`' own count. The number of operations is
        // `RestrictionPolicy::OPERATIONS`'s rather than a figure written here, because a policy
        // that grew an entry would otherwise leave this passing over a menu missing nine rows.
        let operations = viewer_core::RestrictionPolicy::OPERATIONS.len();
        assert_eq!(chosen.len(), operations * 4 + operations * 5);
        // And the machine's acts, last: §12.7.6.2's four, §O.2.1's, a document's scripts, a launched
        // document, a media clip, §12.7.6.4's import, Table 29's full screen, a print job's
        // losses, §12.6.4.8's link and §12.6.4.3's file beside (ADRs 1291, 1331, 1616, 2185, 3201,
        // 3991, 4829, 6693).
        let expected: Vec<viewer_host::ActLevel> = viewer_host::Submissions::ALL
            .map(viewer_host::ActLevel::Submissions)
            .into_iter()
            .chain(
                viewer_host::EmbeddedDocuments::ALL.map(viewer_host::ActLevel::EmbeddedDocuments),
            )
            .chain(viewer_host::Scripts::ALL.map(viewer_host::ActLevel::Scripts))
            .chain(
                viewer_host::LaunchedDocuments::ALL.map(viewer_host::ActLevel::LaunchedDocuments),
            )
            .chain(viewer_host::MediaFiles::ALL.map(viewer_host::ActLevel::MediaFiles))
            .chain(viewer_host::ImportedData::ALL.map(viewer_host::ActLevel::ImportedData))
            .chain(viewer_host::FullScreen::ALL.map(viewer_host::ActLevel::FullScreen))
            .chain(viewer_host::printing::PrintLosses::ALL.map(viewer_host::ActLevel::PrintLosses))
            .chain(viewer_host::Links::ALL.map(viewer_host::ActLevel::Links))
            .chain(viewer_host::RemoteDocuments::ALL.map(viewer_host::ActLevel::RemoteDocuments))
            .collect();
        assert_eq!(acts, expected);
        assert!(
            chosen.iter().any(|chose| chose.level.is_none()),
            "the document's way back to the window's level is reachable"
        );
        // Backwards to the top, and no further.
        while card.move_by(-1) {}
        assert_eq!(card.chosen(), chosen.first().copied());
        card.hide();
        assert!(!card.shown);
        assert_eq!(card.chosen(), None);
    }

    /// §O.2.1's act is on the card with its four levels, `ask` ticked, and choosing one through the
    /// card's own path moves the tick there and nowhere else (ADR 1331).
    #[test]
    fn the_card_offers_the_embedded_documents_levels_and_ticks_the_chosen_one() {
        let ticks = |restrictions: viewer_host::Restrictions| -> Vec<String> {
            restrictions
                .rows()
                .iter()
                .filter(|row| {
                    matches!(row, viewer_host::Row::ActLevel(entry)
                        if entry.level.act() == viewer_host::Act::OpeningEmbedded)
                })
                .map(|row| crate::chrome::row_words(row).1)
                .collect()
        };
        let mut restrictions =
            viewer_host::Restrictions::new(viewer_core::RestrictionPolicy::default());
        let marked = |chosen: bool, word: &str| {
            format!(
                "{} {word}",
                crate::chrome::RESTRICTION_MARKS[usize::from(!chosen)]
            )
        };
        assert_eq!(
            ticks(restrictions),
            [
                marked(false, "refuse"),
                marked(true, "ask"),
                marked(false, "warn"),
                marked(false, "open")
            ]
        );
        let heading = restrictions
            .rows()
            .iter()
            .map(crate::chrome::row_words)
            .find(|(_, label, _)| label == viewer_host::OPENING_EMBEDDED)
            .map(|(depth, _, note)| (depth, note));
        assert_eq!(
            heading,
            Some((
                1.0,
                "Opening a file carried inside the document, where the address of the \
                         document asks for it"
            )),
            "the act heads its levels at the operations' depth, with what it is"
        );
        let mut card = RestrictionsCard::default();
        card.toggle(restrictions.rows());
        let warn = viewer_host::ActLevel::EmbeddedDocuments(viewer_host::EmbeddedDocuments::Warn);
        while card.act_level() != Some(warn) {
            assert!(card.move_by(1), "the level is reachable by the keyboard");
        }
        let Some(level) = card.act_level() else {
            panic!("on a level");
        };
        restrictions.set(level);
        assert_eq!(
            restrictions.embedded_documents(),
            viewer_host::EmbeddedDocuments::Warn
        );
        assert_eq!(
            ticks(restrictions),
            [
                marked(false, "refuse"),
                marked(false, "ask"),
                marked(true, "warn"),
                marked(false, "open")
            ]
        );
    }

    /// A press lands on the row drawn under it, and only a level is taken.
    ///
    /// Row by row down the card as `layout` places it: every row the keyboard can reach is
    /// reachable by a press at its middle and answers what the keyboard answers there, and a press
    /// on a heading moves nothing. Beside the card, nothing.
    #[test]
    fn a_press_takes_the_level_drawn_under_it() {
        let (width, height, scale) = (800, 4000, 1.0);
        let standing = viewer_host::Restrictions::new(viewer_core::RestrictionPolicy::default());
        let mut card = RestrictionsCard::default();
        card.toggle(standing.rows());
        let layout = card.layout(width, height, scale);
        assert_eq!(
            (layout.first, layout.beyond),
            (0, standing.rows().len()),
            "a window this tall shows every row"
        );
        let middle = layout.left + layout.card_wide / 2.0;
        let mut levels = 0;
        for (index, row) in standing.rows().iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "a row index, which is dozens")]
            let y = layout.top + layout.pad + layout.line * (index as f32 + 0.5);
            let before = (card.chosen(), card.act_level());
            let took = card.press((middle, y), width, height, scale);
            match row {
                viewer_host::Row::Level(entry) => {
                    assert!(took, "row {index}");
                    assert_eq!(card.chosen(), Some(entry.chose), "row {index}");
                    levels += 1;
                }
                viewer_host::Row::ActLevel(entry) => {
                    assert!(took, "row {index}");
                    assert_eq!(card.act_level(), Some(entry.level), "row {index}");
                    levels += 1;
                }
                _ => {
                    assert!(!took, "row {index} is a heading");
                    assert_eq!((card.chosen(), card.act_level()), before, "row {index}");
                }
            }
        }
        assert!(levels > 0);
        assert!(!card.press(
            (layout.left - 1.0, layout.top + layout.pad),
            width,
            height,
            scale
        ));
    }

    /// A card that is not shown draws nothing at all, which is what keeps it off every frame.
    #[test]
    fn a_card_that_is_not_shown_is_not_a_display_list() {
        let card = PasswordCard::default();
        let Ok(chrome) = Chrome::new() else {
            // A build whose compiled-in faces will not parse cannot draw chrome at all, which the
            // host already reports; there is nothing for this test to say about it.
            return;
        };
        assert!(card.draw(&chrome, 800, 600, 1.0).is_none());
        let mut shown = PasswordCard::default();
        shown.ask(words());
        assert!(
            shown.draw(&chrome, 800, 600, 1.0).is_some(),
            "a card that is up has to reach the frame"
        );
    }
}
