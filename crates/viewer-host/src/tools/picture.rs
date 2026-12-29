//! The picture of a command, as the shape a toolkit fills in the colour of the words beside it.
//!
//! **One function, so that the family of ADR 11128 is asked for in one place.** Until that family
//! is in the tree the shapes are plain ones drawn here, and only for the commands whose button has
//! no words ([`super::stands_without_words`]): every other button says what it is without one.

use pdf_render::{Path, PathCommand, Point};

/// The side of the square a picture is drawn in, in logical pixels: the size of a row (ADR 11128
/// point 4).
pub const EXTENT: f32 = 20.0;

/// The picture of the command called `label`, filled by the nonzero rule in a square of [`EXTENT`]
/// with its origin at the top left; or nothing, where the command stands with its words.
///
/// `right_to_left` is the direction the window's language is read in: a picture whose meaning
/// turns with it is mirrored.
#[must_use]
pub fn picture(label: &str, right_to_left: bool) -> Option<Path> {
    let lines = lines(label)?;
    let mirrored =
        right_to_left && matches!(label, "Side Panel" | "Back" | "Forward" | "Undo" | "Redo");
    let mut path = Path::new();
    for line in lines {
        for ends in line.windows(2) {
            stroke(&mut path, ends[0], ends[1], mirrored);
        }
    }
    Some(path)
}

/// The strokes a picture is made of, each through its points.
#[expect(
    clippy::too_many_lines,
    reason = "a table of points, which reads worse in two halves"
)]
fn lines(label: &str) -> Option<&'static [&'static [(f32, f32)]]> {
    Some(match label {
        "Side Panel" => &[
            &[
                (3.0, 4.0),
                (17.0, 4.0),
                (17.0, 16.0),
                (3.0, 16.0),
                (3.0, 4.0),
            ],
            &[(8.0, 4.0), (8.0, 16.0)],
        ],
        "Back" => &[
            &[(17.0, 10.0), (3.5, 10.0)],
            &[(9.0, 4.5), (3.5, 10.0), (9.0, 15.5)],
        ],
        "Forward" => &[
            &[(3.0, 10.0), (16.5, 10.0)],
            &[(11.0, 4.5), (16.5, 10.0), (11.0, 15.5)],
        ],
        "Previous Page" => &[&[(4.5, 12.5), (10.0, 7.0), (15.5, 12.5)]],
        "Next Page" => &[&[(4.5, 7.5), (10.0, 13.0), (15.5, 7.5)]],
        "Zoom Out" => &[&[(4.0, 10.0), (16.0, 10.0)]],
        "Zoom In" => &[&[(4.0, 10.0), (16.0, 10.0)], &[(10.0, 4.0), (10.0, 16.0)]],
        "Find…" => &[
            &[
                (13.0, 8.5),
                (11.7, 11.7),
                (8.5, 13.0),
                (5.3, 11.7),
                (4.0, 8.5),
                (5.3, 5.3),
                (8.5, 4.0),
                (11.7, 5.3),
                (13.0, 8.5),
            ],
            &[(11.7, 11.7), (16.5, 16.5)],
        ],
        "Save" => &[
            &[
                (4.0, 4.0),
                (13.5, 4.0),
                (16.0, 6.5),
                (16.0, 16.0),
                (4.0, 16.0),
                (4.0, 4.0),
            ],
            &[(6.5, 16.0), (6.5, 11.0), (13.5, 11.0), (13.5, 16.0)],
            &[(7.0, 4.0), (7.0, 7.5), (12.0, 7.5), (12.0, 4.0)],
        ],
        "Print…" => &[
            &[(6.0, 8.0), (6.0, 3.5), (14.0, 3.5), (14.0, 8.0)],
            &[
                (6.0, 13.5),
                (3.5, 13.5),
                (3.5, 8.0),
                (16.5, 8.0),
                (16.5, 13.5),
                (14.0, 13.5),
            ],
            &[
                (6.0, 11.5),
                (14.0, 11.5),
                (14.0, 16.5),
                (6.0, 16.5),
                (6.0, 11.5),
            ],
        ],
        "Highlight" => &[
            &[
                (6.5, 8.0),
                (13.5, 8.0),
                (13.5, 11.0),
                (12.0, 13.0),
                (8.0, 13.0),
                (6.5, 11.0),
                (6.5, 8.0),
            ],
            &[(7.5, 8.0), (7.5, 3.5), (12.5, 3.5), (12.5, 8.0)],
            &[(4.0, 16.5), (16.0, 16.5)],
        ],
        "Text Box" => &[
            &[
                (3.5, 3.5),
                (16.5, 3.5),
                (16.5, 16.5),
                (3.5, 16.5),
                (3.5, 3.5),
            ],
            &[(7.0, 7.0), (13.0, 7.0)],
            &[(10.0, 7.0), (10.0, 13.5)],
        ],
        "Undo" => &[
            &[(8.0, 4.0), (4.0, 8.0), (8.0, 12.0)],
            &[
                (4.0, 8.0),
                (12.0, 8.0),
                (15.5, 11.5),
                (12.0, 15.5),
                (9.0, 15.5),
            ],
        ],
        "Redo" => &[
            &[(12.0, 4.0), (16.0, 8.0), (12.0, 12.0)],
            &[
                (16.0, 8.0),
                (8.0, 8.0),
                (4.5, 11.5),
                (8.0, 15.5),
                (11.0, 15.5),
            ],
        ],
        "More" => &[
            &[(3.5, 10.0), (5.5, 10.0)],
            &[(9.0, 10.0), (11.0, 10.0)],
            &[(14.5, 10.0), (16.5, 10.0)],
        ],
        _ => return None,
    })
}

/// Half the width of a line.
const HALF: f32 = 0.7;

/// One straight line as the box around it, longer by half its width at each end so that two
/// meeting at a corner close it. Every box runs the same way round, so boxes that overlap fill.
fn stroke(path: &mut Path, from: (f32, f32), to: (f32, f32), mirrored: bool) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx.hypot(dy);
    let (dx, dy) = (dx / length * HALF, dy / length * HALF);
    let corner = |x: f32, y: f32| Point {
        x: if mirrored { EXTENT - x } else { x },
        y,
    };
    path.push(PathCommand::MoveTo(corner(
        from.0 - dx - dy,
        from.1 - dy + dx,
    )));
    path.push(PathCommand::LineTo(corner(
        from.0 - dx + dy,
        from.1 - dy - dx,
    )));
    path.push(PathCommand::LineTo(corner(to.0 + dx + dy, to.1 + dy - dx)));
    path.push(PathCommand::LineTo(corner(to.0 + dx - dy, to.1 + dy + dx)));
    path.push(PathCommand::Close);
}
