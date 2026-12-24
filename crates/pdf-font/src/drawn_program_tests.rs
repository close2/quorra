//! A program written from outlines, read back by the reader the window draws a `CIDFontType0C` with.
//!
//! The expected values are the outlines and widths given: Adobe Technical Note #5177 section 3.1
//! states a glyph's width as its charstring's first operand less `nominalWidthX`, which this writer
//! states as 0, and section 4.1 closes a subpath where the next one begins or the glyph ends.

use super::*;

fn path(commands: &[PathCommand]) -> Arc<Path> {
    let mut path = Path::new();
    for command in commands {
        path.push(*command);
    }
    Arc::new(path)
}

fn identity() -> SystemInfo {
    SystemInfo {
        registry: b"Adobe".to_vec(),
        ordering: b"Identity".to_vec(),
        supplement: 0,
    }
}

/// A triangle and a curve, and after its close a segment whose start only the close states.
fn drawn() -> Arc<Path> {
    path(&[
        PathCommand::MoveTo(Point::new(0.1, 0.0)),
        PathCommand::LineTo(Point::new(0.5, 0.75)),
        PathCommand::CurveTo(
            Point::new(0.6, 0.7),
            Point::new(0.7, 0.5),
            Point::new(0.333_333, -0.2),
        ),
        PathCommand::Close,
        PathCommand::LineTo(Point::new(0.3, 0.3)),
        PathCommand::LineTo(Point::new(0.4, 0.1)),
        PathCommand::Close,
    ])
}

/// What one glyph of a program draws, in thousandths of the em.
#[derive(Default)]
struct Recorded(Vec<(char, Vec<f64>)>);

impl skrifa::raw::ps::cs::CommandSink for Recorded {
    fn move_to(&mut self, x: Fixed, y: Fixed) {
        self.0.push(('m', vec![x.to_f64(), y.to_f64()]));
    }
    fn line_to(&mut self, x: Fixed, y: Fixed) {
        self.0.push(('l', vec![x.to_f64(), y.to_f64()]));
    }
    fn curve_to(&mut self, x1: Fixed, y1: Fixed, x2: Fixed, y2: Fixed, x: Fixed, y: Fixed) {
        self.0
            .push(('c', [x1, y1, x2, y2, x, y].map(Fixed::to_f64).to_vec()));
    }
    fn close(&mut self) {}
}

fn recorded(program: &[u8], glyph: u32) -> Recorded {
    let font = skrifa::raw::ps::cff::CffFontRef::new_cff(program, 0, None).expect("it parses");
    let subfont = font.subfont(0, &[]).expect("its one Font DICT");
    let mut out = Recorded::default();
    font.evaluate_charstring(&subfont, skrifa::GlyphId::new(glyph), &[], &mut out)
        .expect("its charstring runs");
    out
}

#[test]
fn each_glyph_draws_the_outline_it_was_given_at_its_cid() {
    let glyphs = [
        DrawnGlyph {
            outline: Some(drawn()),
            width: 0.667,
        },
        DrawnGlyph {
            outline: None,
            width: 0.25,
        },
    ];
    let program = cid_keyed_program(b"ABCDEF+Test", &identity(), &glyphs).expect("it is written");
    let expected: [(char, &[f64]); 6] = [
        ('m', &[100.0, 0.0]),
        ('l', &[500.0, 750.0]),
        ('c', &[600.0, 700.0, 700.0, 500.0, 333.333, -200.0]),
        // The close left the point at the subpath's start, and an `rmoveto` states it.
        ('m', &[100.0, 0.0]),
        ('l', &[300.0, 300.0]),
        ('l', &[400.0, 100.0]),
    ];
    let Recorded(first) = recorded(&program, 1);
    assert_eq!(first.len(), expected.len(), "{first:?}");
    for ((operator, points), (asked, at)) in first.iter().zip(expected) {
        assert_eq!(*operator, asked);
        for (point, wanted) in points.iter().zip(at) {
            assert!((point - wanted).abs() < 1e-4, "{point} for {wanted}");
        }
    }
    assert!(
        recorded(&program, 2).0.is_empty(),
        "nothing was drawn for it"
    );
    assert!(recorded(&program, 0).0.is_empty(), ".notdef is empty");
}

#[test]
fn a_point_no_operand_states_refuses_the_glyph_by_its_number() {
    // A 16.16 number stops short of 32 768, and thirty-three ems are 33 000 thousandths.
    let far = path(&[
        PathCommand::MoveTo(Point::new(0.0, 0.0)),
        PathCommand::LineTo(Point::new(33.0, 0.0)),
    ]);
    let glyphs = [
        DrawnGlyph {
            outline: None,
            width: 0.5,
        },
        DrawnGlyph {
            outline: Some(far),
            width: 0.5,
        },
    ];
    assert_eq!(
        cid_keyed_program(b"Test", &identity(), &glyphs),
        Err(NotDrawn::OutOfRange(2))
    );
    let wide = [DrawnGlyph {
        outline: None,
        width: f32::NAN,
    }];
    assert_eq!(
        cid_keyed_program(b"Test", &identity(), &wide),
        Err(NotDrawn::OutOfRange(1))
    );
}

#[test]
fn more_glyphs_than_a_cff_numbers_are_refused_before_one_is_written() {
    let glyph = DrawnGlyph {
        outline: None,
        width: 0.5,
    };
    let most = vec![glyph.clone(); MOST_DRAWN_GLYPHS];
    assert!(cid_keyed_program(b"Test", &identity(), &most).is_ok());
    let past = vec![glyph; MOST_DRAWN_GLYPHS + 1];
    assert_eq!(
        cid_keyed_program(b"Test", &identity(), &past),
        Err(NotDrawn::TooManyGlyphs(65_535))
    );
}

#[test]
fn outlines_past_the_bytes_of_one_program_are_refused() {
    // One outline of 40 000 segments with fractional points is ten bytes and an operator a
    // segment, and two hundred of them pass 64 MiB.
    let mut commands = vec![PathCommand::MoveTo(Point::new(0.0, 0.0))];
    for step in 0..40_000_u16 {
        let x = f32::from(step % 2) * 0.012_345;
        commands.push(PathCommand::LineTo(Point::new(x, 0.000_123 + x)));
    }
    let glyphs = vec![
        DrawnGlyph {
            outline: Some(path(&commands)),
            width: 0.5,
        };
        200
    ];
    assert_eq!(
        cid_keyed_program(b"Test", &identity(), &glyphs),
        Err(NotDrawn::TooLarge)
    );
}
