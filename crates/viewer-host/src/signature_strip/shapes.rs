//! The shapes that say how a signature stands, so that no meaning is told by colour alone.
//!
//! One set of outlines for every window. Each stands in a square of one by one, its corner at the top
//! left; a window scales the points and draws the lines.

use viewer_core::{FindingAbout, Outcome, SignedBy};

use super::Tone;

/// The shape on a plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A seal with a tick: the signature holds, and somebody trusted vouches for who made it.
    Tick,
    /// A triangle with a stroke and a dot: something came after it.
    Changed,
    /// A diamond with a question mark's bow and dot: it cannot be confirmed.
    Unknown,
    /// An octagon with a cross: not to be relied on.
    DoNotRely,
    /// An empty ring, dashed: no signature.
    Drawn,
    /// Three dots: more than there is room for.
    More,
    /// A flag with a stroke and a dot: a place is not as it was signed.
    LoudChange,
    /// A square with an i: a change to know of.
    ToldChange,
    /// A small ring with two level strokes: a change nobody is warned of.
    QuietChange,
}

impl Shape {
    /// How a change of this grade is shown.
    pub(super) const fn of_a_change(grade: pdf_difference::Grade) -> (Self, Tone) {
        match grade {
            pdf_difference::Grade::Loud => (Self::LoudChange, Tone::Look),
            pdf_difference::Grade::Told => (Self::ToldChange, Tone::Told),
            pdf_difference::Grade::Quiet => (Self::QuietChange, Tone::Quiet),
        }
    }
}

/// A line of a shape, from corner to corner of the unit square.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Its points.
    pub points: Vec<(f32, f32)>,
    /// Whether the last is joined to the first.
    pub closed: bool,
}

/// How a signature is shown.
#[must_use]
pub(super) fn of(by: &SignedBy) -> (Shape, Tone) {
    match (by.outcome(), by.gravest().map(viewer_core::Finding::about)) {
        (Outcome::DoNotRely, _) => (Shape::DoNotRely, Tone::Bad),
        (Outcome::Confirmed, _) => (Shape::Tick, Tone::Good),
        (_, Some(FindingAbout::WhatCameAfter)) => (Shape::Changed, Tone::Look),
        _ => (Shape::Unknown, Tone::Look),
    }
}

/// A regular outline of `corners` corners about the middle, its first corner turned by `turn` of a whole
/// turn from the right.
fn regular(middle: (f32, f32), radius: f32, corners: u8, turn: f32) -> Line {
    Line {
        points: (0..corners)
            .map(|at| {
                let angle =
                    (f32::from(at) / f32::from(corners.max(1)) + turn) * std::f32::consts::TAU;
                (
                    radius.mul_add(angle.cos(), middle.0),
                    radius.mul_add(angle.sin(), middle.1),
                )
            })
            .collect(),
        closed: true,
    }
}

/// A round dot.
fn dot(x: f32, y: f32) -> Line {
    regular((x, y), 0.035, 8, 0.0)
}

/// A line through points.
fn open(points: &[(f32, f32)]) -> Line {
    Line {
        points: points.to_vec(),
        closed: false,
    }
}

impl Shape {
    /// The lines the shape is drawn with, each as thick as a tenth of the square at least.
    #[must_use]
    pub fn lines(self) -> Vec<Line> {
        const MIDDLE: (f32, f32) = (0.5, 0.5);
        match self {
            Self::Tick => vec![
                regular(MIDDLE, 0.42, 24, 0.0),
                open(&[(0.3, 0.52), (0.45, 0.67), (0.71, 0.36)]),
            ],
            Self::Changed => vec![
                Line {
                    points: vec![(0.5, 0.1), (0.94, 0.88), (0.06, 0.88)],
                    closed: true,
                },
                open(&[(0.5, 0.38), (0.5, 0.62)]),
                dot(0.5, 0.75),
            ],
            Self::Unknown => vec![
                regular(MIDDLE, 0.47, 4, 0.0),
                open(&[
                    (0.4, 0.4),
                    (0.43, 0.33),
                    (0.5, 0.3),
                    (0.58, 0.33),
                    (0.61, 0.4),
                    (0.57, 0.47),
                    (0.5, 0.52),
                    (0.5, 0.59),
                ]),
                dot(0.5, 0.7),
            ],
            Self::DoNotRely => vec![
                regular(MIDDLE, 0.45, 8, 1.0 / 16.0),
                open(&[(0.35, 0.35), (0.65, 0.65)]),
                open(&[(0.65, 0.35), (0.35, 0.65)]),
            ],
            // Every other piece of a ring.
            Self::Drawn => {
                let ring = regular(MIDDLE, 0.42, 24, 0.0).points;
                ring.chunks(3)
                    .map(|piece| Line {
                        points: piece.to_vec(),
                        closed: false,
                    })
                    .collect()
            }
            Self::LoudChange => vec![
                open(&[(0.12, 0.96), (0.12, 0.06)]),
                Line {
                    points: vec![
                        (0.12, 0.08),
                        (0.92, 0.08),
                        (0.74, 0.36),
                        (0.92, 0.64),
                        (0.12, 0.64),
                    ],
                    closed: true,
                },
                open(&[(0.45, 0.18), (0.45, 0.37)]),
                dot(0.45, 0.51),
            ],
            Self::ToldChange => vec![
                Line {
                    points: vec![(0.12, 0.12), (0.88, 0.12), (0.88, 0.88), (0.12, 0.88)],
                    closed: true,
                },
                dot(0.5, 0.3),
                open(&[(0.5, 0.46), (0.5, 0.72)]),
            ],
            Self::QuietChange => vec![
                regular(MIDDLE, 0.34, 24, 0.0),
                open(&[(0.36, 0.43), (0.64, 0.43)]),
                open(&[(0.36, 0.57), (0.64, 0.57)]),
            ],
            Self::More => vec![dot(0.2, 0.5), dot(0.5, 0.5), dot(0.8, 0.5)],
        }
    }
}
