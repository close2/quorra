//! The strip beside the page and what ties it to the page, as this window hands them to Qt (ADRs 11102,
//! 11106 and 11427).
//!
//! What stands in it is [`viewer_host::signature_strip`]'s; the widgets are `cpp/signature_strip.cpp`'s.

use viewer_host::signature_strip::{self, NAME, Shape, Tone};

use crate::bridge::ffi::{QtOver, QtPlate, QtStrip, QtStroke};

use super::Host;

/// Points as the bridge has them: x and y in turn.
fn flat(points: &[(f32, f32)]) -> Vec<f32> {
    points.iter().flat_map(|&(x, y)| [x, y]).collect()
}

/// The lines of `shape` in a square of one by one, in the colour of `tone`.
fn picture(shape: Shape, tone: Tone, dark: bool) -> Vec<QtStroke> {
    let [red, green, blue] = tone.colour(dark);
    shape
        .lines()
        .iter()
        .map(|line| QtStroke {
            points: flat(&line.points),
            closed: line.closed,
            dash: 0.0,
            width: 0.09,
            red,
            green,
            blue,
        })
        .collect()
}

impl Host {
    /// The strip as it is now, for a light window or a `dark` one; no width where there is none.
    pub(crate) fn strip(&self, dark: bool) -> QtStrip {
        let Some(shown) = self.state.strip.shown() else {
            return QtStrip::default();
        };
        QtStrip {
            width: shown.width,
            wide: shown.wide,
            name: NAME.to_owned(),
            plates: shown
                .plates
                .iter()
                .map(|plate| QtPlate {
                    top: plate.top,
                    height: plate.height,
                    picture: picture(plate.shape, plate.tone, dark),
                    dashed: plate.dashed,
                    flag: plate.of.is_a_flag(),
                    heading: plate.heading.clone(),
                    under: plate.under.clone(),
                    sentence: plate.sentence.clone(),
                })
                .collect(),
        }
    }

    /// What of the strip a screen reader is to say now; nothing for most calls.
    pub(crate) fn strip_news(&mut self) -> String {
        self.state.strip.take_news().unwrap_or_default()
    }

    /// What lies over the page: the frames and leaders, and the shade while a card is open.
    pub(crate) fn over_the_page(&self) -> QtOver {
        let over = self.state.strip.over(self.state.showing.noting.told());
        QtOver {
            strokes: over
                .strokes
                .iter()
                .map(|stroke| QtStroke {
                    points: flat(&stroke.points),
                    closed: stroke.closed,
                    dash: if stroke.dashed { stroke.dash } else { 0.0 },
                    width: stroke.width,
                    red: stroke.colour[0],
                    green: stroke.colour[1],
                    blue: stroke.colour[2],
                })
                .collect(),
            shade: over.shade.map_or(0, |(dark, _)| dark),
            light: over
                .shade
                .and_then(|(_, light)| light)
                .map(super::quad)
                .into_iter()
                .collect(),
        }
    }

    /// The plate at `index` of the strip as Qt has it was pressed.
    pub(crate) fn press_a_plate(&mut self, index: usize) {
        let of = self
            .state
            .strip
            .shown()
            .and_then(|shown| shown.plates.get(index))
            .map(|plate| plate.of);
        if let Some(of) = of {
            signature_strip::pressed(self, of);
            self.mind_the_popups();
        }
    }

    /// A key was let go, or the window lost the keyboard: what was signed is seen no longer.
    pub(crate) fn let_go(&mut self) {
        if self.state.strip.is_held() {
            self.about_the_signatures(viewer_host::WindowAct::AsSigned(viewer_host::Hold::LetGo));
        }
    }

    /// One of the commands about the signatures was chosen, or its key pressed.
    pub(super) fn about_the_signatures(&mut self, act: viewer_host::WindowAct) {
        signature_strip::named(self, act);
        self.mind_the_popups();
    }
}
