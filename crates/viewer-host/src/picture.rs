//! The picture beside each command (ADR 11128): one family, Microsoft's Fluent UI System Icons,
//! and a few drawings of this project's own where the family has none.
//!
//! The outlines are compiled in as a `static` table that `tools/icons/make.py` writes from the
//! family's files and `doc/products/ribbon.md`'s names, so nothing is read or parsed at launch and
//! a [`Path`] is built only when a picture is first shown. The family's licence is in `NOTICE`.
//!
//! A picture takes the colour of the text beside it (ADR 11128 point 5), so this module states
//! shapes and never a colour. The one exception is [`Shapes::destructive`]: what is destroyed for
//! good (*Black Out…*) has a part the window paints red.

use pdf_render::{Path, PathCommand, Point};

#[rustfmt::skip]
#[path = "pictures/table.rs"]
mod table;

/// The three places a picture stands, and so the three sizes it is drawn at (ADR 11128 point 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureSize {
    /// 16, in a menu.
    Menu,
    /// 20, in the plain row and beside words.
    Row,
    /// 32, above words in the ribbon.
    Ribbon,
}

impl PictureSize {
    /// The side of the square the picture is drawn in, in device-independent units.
    #[must_use]
    pub const fn extent(self) -> f32 {
        match self {
            Self::Menu => 16.0,
            Self::Row => 20.0,
            Self::Ribbon => 32.0,
        }
    }
}

/// One drawing on one grid, as the table holds it: a stream of an opcode and its coordinates in
/// 1/256 of a grid unit, filled under the nonzero rule, the y axis downwards.
#[derive(Debug)]
struct Outline {
    /// The side of the square the coordinates are written in.
    grid: u8,
    /// What takes the colour of the words.
    ink: &'static [i16],
    /// What is painted red, empty in all but the destructive pictures.
    destructive: &'static [i16],
}

/// One command's picture.
#[derive(Debug)]
pub struct Picture {
    command: &'static str,
    mirrored: bool,
    menu: &'static Outline,
    row: &'static Outline,
    /// Drawn only for a command the ribbon shows large; a small one is the row's, drawn larger.
    ribbon: Option<&'static Outline>,
}

/// A picture's filled outlines at one size, in a square of [`PictureSize::extent`] whose origin is
/// its top left corner, the y axis downwards.
#[derive(Debug)]
pub struct Shapes {
    /// Filled, nonzero, in the colour of the text beside the picture.
    pub ink: Path,
    /// Filled, nonzero, in red; `None` in all but the destructive pictures.
    pub destructive: Option<Path>,
}

impl Picture {
    /// The command's name, as `doc/products/ribbon.md` writes it.
    #[must_use]
    pub const fn command(&self) -> &'static str {
        self.command
    }

    /// The outlines at `size`, mirrored if the language runs from right to left and the picture's
    /// meaning turns with it (ADR 11128 point 8).
    #[must_use]
    pub fn shapes(&self, size: PictureSize, right_to_left: bool) -> Shapes {
        let outline = match size {
            PictureSize::Menu => self.menu,
            PictureSize::Row => self.row,
            PictureSize::Ribbon => self.ribbon.unwrap_or(self.row),
        };
        let extent = size.extent();
        let scale = extent / f32::from(outline.grid) / 256.0;
        let mirror = (right_to_left && self.mirrored).then_some(extent);
        Shapes {
            ink: path(outline.ink, scale, mirror),
            destructive: (!outline.destructive.is_empty())
                .then(|| path(outline.destructive, scale, mirror)),
        }
    }
}

/// The path an opcode stream states, each coordinate times `scale`, and reflected in `mirror`'s
/// width where given. Reflection turns every subpath's winding alike, so nonzero fills the same.
fn path(data: &[i16], scale: f32, mirror: Option<f32>) -> Path {
    let point = |x: i16, y: i16| {
        let x = f32::from(x) * scale;
        Point {
            x: mirror.map_or(x, |width| width - x),
            y: f32::from(y) * scale,
        }
    };
    let mut path = Path::new();
    let mut rest = data;
    while let Some((&operator, after)) = rest.split_first() {
        let (command, taken) = match (operator, after) {
            (0, &[x, y, ..]) => (PathCommand::MoveTo(point(x, y)), 2),
            (1, &[x, y, ..]) => (PathCommand::LineTo(point(x, y)), 2),
            (2, &[x1, y1, x2, y2, x3, y3, ..]) => (
                PathCommand::CurveTo(point(x1, y1), point(x2, y2), point(x3, y3)),
                6,
            ),
            (3, _) => (PathCommand::Close, 0),
            // The table is written by one program from four opcodes, and the tests read every
            // entry of it, so no other stream exists; a malformed one draws what it stated so far.
            _ => break,
        };
        path.push(command);
        rest = &after[taken..];
    }
    path
}

/// The picture of the command named `command`, or `None` where it stands with its words alone.
#[must_use]
pub fn picture(command: &str) -> Option<&'static Picture> {
    table::TABLE
        .binary_search_by_key(&command, |picture| picture.command)
        .ok()
        .map(|index| &table::TABLE[index])
}

/// Every picture, sorted by its command's name.
#[must_use]
pub fn pictures() -> &'static [Picture] {
    &table::TABLE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names `doc/products/ribbon.md` states, with what stands beside each, read independently
    /// of the program that writes the table. When the list moves into the command table and the
    /// page goes, this reads that table instead.
    fn stated() -> Vec<(String, String)> {
        let page = include_str!("../../../doc/products/ribbon.md");
        let tabs = &page[page.find("## The tabs").expect("the tabs' heading")
            ..page.find("## Counted").expect("the counting heading")];
        let cells = tabs
            .lines()
            .filter(|line| {
                line.starts_with('|') && !line.starts_with("|---") && !line.starts_with("| group")
            })
            .flat_map(|line| line.trim_matches('|').split('|').skip(1));
        let menu = tabs
            .split_once("small pictures:")
            .and_then(|(_, after)| after.lines().next())
            .expect("the File menu's paragraph");
        cells
            .chain([menu])
            .flat_map(|cell| cell.split(')'))
            .filter_map(|piece| piece.rsplit_once(" ("))
            .map(|(label, family)| {
                let label = label.trim_start_matches([',', ' ']).trim().to_owned();
                (label, family.to_owned())
            })
            .collect()
    }

    #[test]
    fn every_name_of_the_page_has_a_picture_or_stands_with_words_alone() {
        let stated = stated();
        assert!(
            stated.len() > 100,
            "the page's names were not read: {stated:?}"
        );
        for (command, family) in &stated {
            assert_eq!(
                picture(command).is_some(),
                family != "words",
                "{command} ({family})"
            );
        }
    }

    #[test]
    fn the_table_is_sorted_and_names_no_command_twice() {
        assert!(
            pictures()
                .windows(2)
                .all(|two| two[0].command < two[1].command)
        );
    }

    /// The table of commands and the page name the same picture for a command, so that the picture a
    /// window shows is the one the table states.
    #[test]
    fn the_command_table_and_the_page_name_one_picture() {
        use crate::menu::{ENTRIES, Picture as Named};
        for (command, family) in stated() {
            let Some(entry) = ENTRIES.iter().find(|entry| entry.label == command) else {
                continue;
            };
            let named = match entry.picture {
                Named::Family(name) => name,
                Named::Own(_) => "own",
                Named::Words => "words",
            };
            assert_eq!(named, family, "{command}");
        }
    }

    /// Every point of every picture, at each size and both ways of reading, lies in its square.
    #[test]
    fn nothing_is_cut_at_the_edge() {
        for picture in pictures() {
            for size in [PictureSize::Menu, PictureSize::Row, PictureSize::Ribbon] {
                for right_to_left in [false, true] {
                    let shapes = picture.shapes(size, right_to_left);
                    for path in std::iter::once(&shapes.ink).chain(&shapes.destructive) {
                        let bounds = path.bounds(pdf_render::Transform::IDENTITY);
                        let bounds = bounds.expect("a picture has a path");
                        // Two of the family's 16s overshoot their square, by 0.19 of a unit at most
                        // (*Place to Sign…*, *Find in a Folder…*): a window does not clip to it.
                        let edge = size.extent() + 0.2;
                        assert!(
                            bounds.min.x >= 0.0
                                && bounds.min.y >= 0.0
                                && bounds.max.x <= edge
                                && bounds.max.y <= edge,
                            "{} at {size:?}: {bounds:?}",
                            picture.command
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_picture_puts_ink_on_the_page_at_each_size() {
        for picture in pictures() {
            for size in [PictureSize::Menu, PictureSize::Row, PictureSize::Ribbon] {
                let raster = raster(picture, size);
                let inked = raster
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|pixel| pixel[0] < 128)
                    .count();
                assert!(
                    inked >= 8,
                    "{} at {size:?}: {inked} pixels",
                    picture.command
                );
            }
        }
    }

    /// The picture in black on white, one unit to a pixel.
    fn raster(picture: &Picture, size: PictureSize) -> pdf_render::Raster {
        use pdf_render::{
            BlendMode, Color, Command, DisplayList, FillRule, Paint, Rasterizer as _, Size,
            TargetSpec, Transform,
        };

        let extent = size.extent();
        // The page's y axis runs upwards and the picture's downwards.
        let flip = Transform {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: -1.0,
            e: 0.0,
            f: extent,
        };
        let mut list = DisplayList::new(Size {
            width: extent,
            height: extent,
        });
        let shapes = picture.shapes(size, false);
        for path in std::iter::once(shapes.ink).chain(shapes.destructive) {
            list.push(Command::Fill {
                path: std::sync::Arc::new(path),
                transform: flip,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::BLACK),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        let pixels = match size {
            PictureSize::Menu => 16,
            PictureSize::Row => 20,
            PictureSize::Ribbon => 32,
        };
        let target = TargetSpec {
            width: pixels,
            height: pixels,
            transform: flip,
        };
        render_cpu::CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("a picture is within every budget")
    }

    /// The table is compiled into every window: its coordinates are held to what they are, with
    /// room for a few more commands.
    #[test]
    fn the_table_stays_within_its_bound() {
        let bytes: usize = {
            let mut outlines: Vec<&Outline> = pictures()
                .iter()
                .flat_map(|p| [Some(p.menu), Some(p.row), p.ribbon])
                .flatten()
                .collect();
            outlines.sort_by_key(|o| std::ptr::from_ref(*o).addr());
            outlines.dedup_by_key(|o| std::ptr::from_ref(*o).addr());
            outlines
                .iter()
                .map(|o| (o.ink.len() + o.destructive.len()) * size_of::<i16>())
                .sum()
        };
        assert!(bytes <= 128 * 1024, "{bytes} bytes of coordinates");
    }
}
