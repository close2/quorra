//! The fonts that draw from one embedded program, and the advance each states for each glyph it
//! shows, read once for the whole conversion.
//!
//! [`super::restate_metrics`] restates a program in place only where no other font drawing from it
//! states an advance the restated ones contradict (`doc/adr/2640`). Asked font by font, that
//! question loads every other font of the program again for each font restated, so a file of `n`
//! fonts over one program cost `n²` loads of it. Here each program's fonts are read the first time
//! the program is asked about, and an answer is a look-up per restated glyph (`doc/adr/9774`).

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::SelectedFont;
use pdf_syntax::Document;
use pdf_syntax::object::ObjectId;

use super::{
    descriptor_dict, disagrees, embedded_program, holder_of, own_program, shown_heights,
    shown_widths,
};

/// One stated advance, ordered so that a set of them has a least and a greatest.
#[derive(Debug, Clone, Copy)]
struct Advance(f32);

impl PartialEq for Advance {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Advance {}

impl PartialOrd for Advance {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Advance {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// What one font states in one direction: an advance per shown glyph, or `None` where it states
/// two for one glyph or was not all read, so that whether a restatement breaks it is unknown.
type Statement = Option<BTreeMap<u16, f32>>;

/// The statements of several fonts in one direction, each removable again.
#[derive(Debug, Default)]
struct Direction {
    /// How many of the fonts state nothing that could be read.
    unknown: usize,
    /// For each glyph, each distinct advance stated and how many fonts state it.
    by_glyph: BTreeMap<u16, BTreeMap<Advance, usize>>,
}

impl Direction {
    /// Adds one font's statement.
    fn add(&mut self, statement: &Statement) {
        let Some(statement) = statement else {
            self.unknown = self.unknown.saturating_add(1);
            return;
        };
        for (glyph, stated) in statement {
            let held = self
                .by_glyph
                .entry(*glyph)
                .or_default()
                .entry(Advance(*stated))
                .or_default();
            *held = held.saturating_add(1);
        }
    }

    /// Takes one font's statement out again.
    fn remove(&mut self, statement: &Statement) {
        let Some(statement) = statement else {
            self.unknown = self.unknown.saturating_sub(1);
            return;
        };
        for (glyph, stated) in statement {
            let Some(advances) = self.by_glyph.get_mut(glyph) else {
                continue;
            };
            if let Some(held) = advances.get_mut(&Advance(*stated)) {
                *held = held.saturating_sub(1);
                if *held == 0 {
                    advances.remove(&Advance(*stated));
                }
            }
        }
    }

    /// Whether a font states an advance one of `restated` contradicts, or could not be asked.
    ///
    /// The least and the greatest advance stated for a glyph answer for every one between them:
    /// [`disagrees`]'s margin grows by a few `f32` epsilons per unit where the distance grows by
    /// one, so of the advances on one side of the restated one the furthest disagrees first.
    fn contradicts(&self, restated: &BTreeMap<u16, f32>) -> bool {
        if restated.is_empty() {
            return false;
        }
        self.unknown > 0
            || restated.iter().any(|(glyph, restated)| {
                self.by_glyph.get(glyph).is_some_and(|advances| {
                    [advances.first_key_value(), advances.last_key_value()]
                        .into_iter()
                        .flatten()
                        .any(|(stated, _)| disagrees(stated.0, *restated))
                })
            })
    }
}

/// What the fonts of one program state, each font's share kept so that it can be taken out.
#[derive(Debug, Default)]
struct Program {
    /// The fonts still drawing from the program, by their position in the survey's list: each
    /// one's widths and heights, or `None` for a font that could not be read.
    fonts: BTreeMap<usize, Option<(Statement, Statement)>>,
    /// How many of them could not be read.
    unread: usize,
    /// Their widths.
    widths: Direction,
    /// Their vertical displacements.
    heights: Direction,
}

impl Program {
    /// Takes one font out: it no longer draws from the program, or it is the font asking.
    fn leave(&mut self, font: usize) {
        match self.fonts.remove(&font) {
            Some(Some((widths, heights))) => {
                self.widths.remove(&widths);
                self.heights.remove(&heights);
            }
            Some(None) => self.unread = self.unread.saturating_sub(1),
            None => {}
        }
    }
}

/// The fonts of one document by the program each draws from.
pub(super) struct Sharers<'a> {
    /// The document they are read from.
    document: &'a Document,
    /// Every font of the survey, each once.
    fonts: &'a [Cow<'a, SelectedFont>],
    /// The positions of the fonts whose descriptor names each program.
    by_program: BTreeMap<ObjectId, Vec<usize>>,
    /// The positions of the fonts one dictionary names the descriptor of ([`holder_of`]), each
    /// with the program that descriptor names.
    by_holder: BTreeMap<ObjectId, Vec<(usize, ObjectId)>>,
    /// The fonts whose descriptor is now a copy, so that they draw from their program no more.
    redirected: BTreeSet<usize>,
    /// The programs asked about so far.
    read: BTreeMap<ObjectId, Program>,
}

impl<'a> Sharers<'a> {
    /// The fonts of `fonts` by program. No program is read here.
    pub(super) fn new(document: &'a Document, fonts: &'a [Cow<'a, SelectedFont>]) -> Self {
        let mut by_program: BTreeMap<ObjectId, Vec<usize>> = BTreeMap::new();
        let mut by_holder: BTreeMap<ObjectId, Vec<(usize, ObjectId)>> = BTreeMap::new();
        for (position, font) in fonts.iter().enumerate() {
            let Some(program) = descriptor_dict(document, font)
                .and_then(|descriptor| embedded_program(document, &descriptor))
            else {
                continue;
            };
            by_program.entry(program.at).or_default().push(position);
            if let Some(holder) = holder_of(document, font) {
                by_holder
                    .entry(holder)
                    .or_default()
                    .push((position, program.at));
            }
        }
        Self {
            document,
            fonts,
            by_program,
            by_holder,
            redirected: BTreeSet::new(),
            read: BTreeMap::new(),
        }
    }

    /// Whether a font other than the one at `asking` draws from `program` and states, for a glyph
    /// it shows, an advance the restated `widths` or `heights` contradict.
    ///
    /// A font that cannot be read is counted as one that differs: whether restating the program
    /// in place would break it is then unknown, and the copy costs two objects where the guess
    /// could cost the other font its agreement.
    ///
    /// The font asking is taken out of the program's for good. Either it is given a copy and
    /// draws from the program no more, or the program is restated in place, after which every
    /// other font that restates it takes a copy without asking.
    pub(super) fn another_differs(
        &mut self,
        program: ObjectId,
        asking: usize,
        widths: &BTreeMap<u16, f32>,
        heights: &BTreeMap<u16, f32>,
    ) -> bool {
        if !self.read.contains_key(&program) {
            let read = self.statements(program, asking);
            self.read.insert(program, read);
        }
        let Some(read) = self.read.get_mut(&program) else {
            return false;
        };
        read.leave(asking);
        read.unread > 0 || read.widths.contradicts(widths) || read.heights.contradicts(heights)
    }

    /// The dictionary `holder` now names a copy of its descriptor, so no font it is the holder of
    /// draws from the program it drew from.
    pub(super) fn redirect(&mut self, holder: ObjectId) {
        for (font, program) in self.by_holder.remove(&holder).into_iter().flatten() {
            self.redirected.insert(font);
            if let Some(read) = self.read.get_mut(&program) {
                read.leave(font);
            }
        }
    }

    /// Reads what every font still drawing from `program` states, the one asking left out.
    fn statements(&self, program: ObjectId, asking: usize) -> Program {
        let mut out = Program::default();
        for &position in self.by_program.get(&program).into_iter().flatten() {
            if position == asking || self.redirected.contains(&position) {
                continue;
            }
            let Some(font) = self.fonts.get(position) else {
                continue;
            };
            let Some((loaded, _)) = own_program(self.document, font) else {
                out.unread = out.unread.saturating_add(1);
                out.fonts.insert(position, None);
                continue;
            };
            let stated = |found: BTreeMap<u16, (f32, Option<f32>)>| {
                found
                    .into_iter()
                    .map(|(glyph, (stated, _))| (glyph, stated))
                    .collect::<BTreeMap<u16, f32>>()
            };
            let widths = shown_widths(&loaded, font, &[]).ok().map(stated);
            // A font set horizontally states no vertical displacement to contradict (§9.7.4.3).
            let heights = if loaded.is_vertical() {
                shown_heights(&loaded, font).ok().map(stated)
            } else {
                Some(BTreeMap::new())
            };
            out.widths.add(&widths);
            out.heights.add(&heights);
            out.fonts.insert(position, Some((widths, heights)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_archive::survey::Survey;
    use pdf_syntax::Document;

    use super::super::{Directions, Metrics, restate_metrics};
    use crate::counted::{Work, during, file_of, stream_of};
    use crate::decision::Because;
    use crate::prepare::Spare;

    /// The embedded program, whose `A` is 1366 units of 2048 wide.
    const PROGRAM: &[u8] =
        include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");

    /// A page showing one letter in each of `widths.len()` fonts that share one descriptor and one
    /// program, each stating its own width for it.
    fn sharing(widths: &[u32]) -> Document {
        let mut names = String::new();
        let mut shown = String::from("BT ");
        let mut fonts: Vec<Vec<u8>> = Vec::new();
        for (id, width) in (7_u32..).zip(widths) {
            write!(names, "/F{id} {id} 0 R ").expect("a string takes text");
            write!(shown, "/F{id} 12 Tf (A) Tj ").expect("a string takes text");
            fonts.push(
                format!(
                    "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
                     /LastChar 65 /Widths [{width}] /Encoding /WinAnsiEncoding \
                     /FontDescriptor 5 0 R >>"
                )
                .into_bytes(),
            );
        }
        shown.push_str("ET");
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Contents 4 0 R \
                 /Resources << /Font << {names} >> >> >>"
            )
            .into_bytes(),
            stream_of("", shown.as_bytes()),
            b"<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox \
              [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
              /StemV 80 /FontFile2 6 0 R >>"
                .to_vec(),
            stream_of(&format!("/Length1 {}", PROGRAM.len()), PROGRAM),
        ];
        objects.extend(fonts);
        file_of(&objects)
    }

    /// The programs restated for fonts stating `widths`, and how often a program was loaded.
    fn restated(widths: &[u32]) -> (Result<Metrics, Because>, usize) {
        let document = sharing(widths);
        let survey = Survey::of(&document);
        let mut spare = Spare { next: 10_000 };
        let wants = Directions {
            widths: true,
            vertical: false,
        };
        let target = pdf_archive::Target::Two(pdf_archive::Level::B);
        during(Work::ProgramLoaded, || {
            restate_metrics(&document, &survey, wants, target, &mut spare)
        })
    }

    /// Sixty-four fonts over one program, each restating it: each font is loaded a fixed number of
    /// times, and not once for every other font.
    #[test]
    fn a_programs_fonts_are_read_once_however_many_of_them_restate_it() {
        // Only the last font agrees with the program, so whether it may be restated in place is
        // answered by the last font asked.
        let mut widths = vec![700; 63];
        widths.push(667);
        let (metrics, loaded) = restated(&widths);
        let metrics = metrics.expect("the first sixty-three are restated");
        assert_eq!(metrics.done.len(), 63);
        assert!(loaded <= 4 * 64, "{loaded} loads for 64 fonts");
    }

    /// Fonts that ask one program for the same advances draw from one restated copy: here the
    /// program stays as the first font's 667 needs it, and the thirty others share the copy at 700.
    #[test]
    fn fonts_restating_a_program_alike_share_the_copy() {
        let mut widths = vec![667];
        widths.extend([700; 30]);
        let (metrics, _) = restated(&widths);
        let metrics = metrics.expect("the thirty fonts are restated");
        assert_eq!(metrics.done.len(), 30);
        assert!(metrics.at.is_empty(), "the producer's program stays");
        assert_eq!(metrics.restated.len(), 1, "one program is written");
    }
}
