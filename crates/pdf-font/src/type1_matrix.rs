//! A Type 1 program's `/FontMatrix` whose fourth element is zero, composed here around a read at a
//! plain scale (review 2345, T03; ADR 7662).
//!
//! # The reading
//!
//! ISO 32000-2 §9.6.2.1 NOTE 1 leaves the program's format to the Adobe Type 1 Font Format, whose
//! section 2.4 entry makes the `/FontMatrix` the transformation from character space to the space
//! the glyph is shown in, and states no element of it that has to be non-zero. The tree already
//! reads the matrix that way: an outline is the charstring's path carried through it, and a width
//! is the vector (`wx`, 0) carried through it (`Program::horizontal_scale`). A quarter turn,
//! `[0 0.001 -0.001 0 0 0]`, is such a transformation, and it has an inverse, so a glyph drawn
//! through it is drawn as the producer specified — turned. Nothing in either text sets it apart.
//!
//! `read-fonts` normalises a Type 1 matrix by its fourth element and refuses the program where
//! that element is zero, while its CFF reader, for the same matrix, normalises by the second
//! element instead. So where the dependency refuses such a program, the tree reads it again with
//! the matrix restated as the plain scale `[s 0 0 s 0 0]`, `s` the magnitude of the second element,
//! and carries every point of the outline through the stated matrix divided by `s` itself. The
//! units per em the dependency then reports is `1 / s`, so a caller's division by it gives the
//! outline the whole stated matrix, exactly as an ordinary matrix's normalisation does.
//!
//! # A matrix with no inverse
//!
//! A matrix whose determinant is zero collapses every glyph onto a line or a point. Neither the
//! dependency's Type 1 reader nor its CFF reader reads one, and the Adobe Type 1 Font Format is not
//! under `doc/` (review 2345, T11) for a reading of it to be quoted against; so it stays refused,
//! now by name, as [`super::Type1Error::SingularMatrix`]. That is a choice, recorded in ADR 7662
//! with what reopens it.

use skrifa::outline::OutlinePen;

/// The program's stated matrix divided by the scale it was read at: what the tree carries an
/// outline through after the dependency has drawn it at the plain scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Composed {
    /// `[a b c d e f]`, PostScript's order: `x' = a x + c y + e`, `y' = b x + d y + f`.
    elements: [f32; 6],
}

impl Composed {
    /// One point of an outline, in the units the plain-scale read drew it in, carried through.
    fn apply(self, x: f32, y: f32) -> (f32, f32) {
        let [xx, yx, xy, yy, tx, ty] = self.elements;
        (xx * x + xy * y + tx, yx * x + yy * y + ty)
    }

    /// The first element: how far one unit of a charstring's width moves the next glyph across,
    /// in the units the plain-scale read counts.
    pub(super) fn horizontal(self) -> f32 {
        self.elements[0]
    }
}

/// What a refused program's `/FontMatrix` says.
#[derive(Debug)]
pub(super) enum Reading {
    /// The fourth element is zero and the matrix has an inverse: the program restated at the
    /// plain scale, and the matrix the outline is carried through afterwards.
    Composed {
        /// The program with its `/FontMatrix` restated as `[s 0 0 s 0 0]`.
        restated: Vec<u8>,
        /// The stated matrix over `s`.
        composed: Composed,
    },
    /// The matrix has no inverse; the array as the program writes it.
    Singular(String),
    /// Neither: the dependency's refusal is about something else, and stands.
    Other,
}

/// Reads the cleartext `/FontMatrix` of a program the dependency refused, and says what follows.
pub(super) fn recompose(data: &[u8]) -> Reading {
    let Some(stated) = Stated::find(data) else {
        return Reading::Other;
    };
    let [xx, yx, xy, yy, tx, ty] = stated.values;
    if xx * yy - yx * xy == 0.0 {
        return Reading::Singular(stated.written(data));
    }
    if yy != 0.0 {
        return Reading::Other;
    }
    // The determinant is `-yx xy`, so the second element is not zero here, and neither is `scale`.
    let magnitude = stated.tokens[1].trim_start_matches(['-', '+']);
    let scale = yx.abs();
    let plain = format!("[{magnitude} 0 0 {magnitude} 0 0]");
    let Some(restated) = stated.replaced(data, plain.as_bytes()) else {
        return Reading::Other;
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font matrix's elements are a font's scale, read as f64 so the division is \
                  exact before the one rounding to the outline's f32"
    )]
    let composed = Composed {
        elements: [xx, yx, xy, yy, tx, ty].map(|value| (value / scale) as f32),
    };
    Reading::Composed { restated, composed }
}

/// The text-space length of one charstring unit along the axis the dependency normalises the
/// matrix by: the magnitude of the fourth element, or of the second where the fourth is zero and the
/// program was read again at the plain scale ([`recompose`]). `None` where the cleartext states no
/// `/FontMatrix` this reads, or one whose element is zero or not finite.
///
/// The dependency reports units per em as an integer, `1 / s` rounded, while the outline it draws
/// is in charstring units; the stated `s` is what carries those units to an em (ADR 7710).
pub(super) fn stated_scale(data: &[u8]) -> Option<f64> {
    let stated = Stated::find(data)?;
    let [_, yx, _, yy, _, _] = stated.values;
    let scale = if yy == 0.0 { yx.abs() } else { yy.abs() };
    (scale.is_finite() && scale > 0.0).then_some(scale)
}

/// The `/FontMatrix` array as the cleartext writes it.
#[derive(Debug)]
struct Stated<'a> {
    /// Where the array begins and ends in the program's bytes, brackets included.
    span: (usize, usize),
    /// The six elements as written.
    tokens: [&'a str; 6],
    /// The six elements' values.
    values: [f64; 6],
}

impl<'a> Stated<'a> {
    /// The first `/FontMatrix` of the cleartext section not on a comment line, and its array.
    ///
    /// The cleartext is a PFB file's first segment, or a PFA program's bytes up to `eexec`; the
    /// key is read only there, because the `eexec` section is the private dictionary, which states
    /// no matrix.
    fn find(data: &'a [u8]) -> Option<Self> {
        let (start, end) = cleartext(data)?;
        let text = data.get(start..end)?;
        let key = b"/FontMatrix";
        let mut from = 0usize;
        loop {
            let at = from.checked_add(
                text.get(from..)?
                    .windows(key.len())
                    .position(|window| window == key)?,
            )?;
            let line = text
                .get(..at)?
                .iter()
                .rposition(|&byte| byte == b'\n' || byte == b'\r')
                .map_or(0, |newline| newline.saturating_add(1));
            if text.get(line..at)?.contains(&b'%') {
                from = at.checked_add(key.len())?;
                continue;
            }
            let array = at.checked_add(key.len())?;
            let (open, close, tokens) = array_after(text, array)?;
            // not a repair: an element that is not a number means no matrix is read, and the dependency's own refusal of the program stands.
            let values = tokens.map(|token| token.parse::<f64>().ok());
            let values = [
                values[0]?, values[1]?, values[2]?, values[3]?, values[4]?, values[5]?,
            ];
            return Some(Self {
                span: (start.checked_add(open)?, start.checked_add(close)?),
                tokens,
                values,
            });
        }
    }

    /// The array as the program writes it, for a refusal to name.
    fn written(&self, data: &[u8]) -> String {
        data.get(self.span.0..self.span.1)
            .map_or_else(String::new, |bytes| {
                String::from_utf8_lossy(bytes).into_owned()
            })
    }

    /// The program with the array replaced by `array`, a PFB first segment's length restated.
    fn replaced(&self, data: &[u8], array: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(data.len());
        out.extend_from_slice(data.get(..self.span.0)?);
        out.extend_from_slice(array);
        out.extend_from_slice(data.get(self.span.1..)?);
        if is_pfb(data) {
            let old = self.span.1.checked_sub(self.span.0)?;
            // not a repair: a segment header that does not read means no matrix is read, and the dependency's own refusal of the program stands.
            let length = u32::from_le_bytes(data.get(2..6)?.try_into().ok()?);
            let length = usize::try_from(length)
                .ok()?
                .checked_sub(old)?
                .checked_add(array.len())?;
            // not a repair: a length past 32 bits means no matrix is read, and the dependency's own refusal of the program stands.
            out.get_mut(2..6)?
                .copy_from_slice(&u32::try_from(length).ok()?.to_le_bytes());
        }
        Some(out)
    }
}

/// Whether the program is in the PFB shape: segments, each behind a six-byte header that opens
/// with 128 and its type, 1 for the cleartext.
fn is_pfb(data: &[u8]) -> bool {
    data.get(..2) == Some(&[0x80, 0x01])
}

/// Where the cleartext section lies in the program's bytes.
fn cleartext(data: &[u8]) -> Option<(usize, usize)> {
    if is_pfb(data) {
        // not a repair: a segment header that does not read means no matrix is read, and the dependency's own refusal of the program stands.
        let length = u32::from_le_bytes(data.get(2..6)?.try_into().ok()?);
        let end = 6usize.checked_add(usize::try_from(length).ok()?)?;
        return (end <= data.len()).then_some((6, end));
    }
    let eexec = data.windows(5).position(|window| window == b"eexec")?;
    Some((0, eexec))
}

/// The six numbers of the array that follows `at`, bracketed by `[` and `]` or `{` and `}`: where
/// the array opens and where it ends, and its elements as written.
fn array_after(text: &[u8], at: usize) -> Option<(usize, usize, [&str; 6])> {
    let rest = text.get(at..)?;
    let open = at.checked_add(rest.iter().position(|byte| !byte.is_ascii_whitespace())?)?;
    let closing = match text.get(open)? {
        b'[' => b']',
        b'{' => b'}',
        _ => return None,
    };
    let inner = open.checked_add(1)?;
    let close = inner.checked_add(text.get(inner..)?.iter().position(|&b| b == closing)?)?;
    // not a repair: an array that is not text means no matrix is read, and the dependency's own refusal of the program stands.
    let body = std::str::from_utf8(text.get(inner..close)?).ok()?;
    let mut tokens = body.split_ascii_whitespace();
    let elements = [
        tokens.next()?,
        tokens.next()?,
        tokens.next()?,
        tokens.next()?,
        tokens.next()?,
        tokens.next()?,
    ];
    if tokens.next().is_some() {
        return None;
    }
    Some((open, close.checked_add(1)?, elements))
}

/// A pen that carries every point through [`Composed`] before handing it on.
pub(super) struct ComposedPen<'a, P> {
    /// The caller's pen.
    pub(super) pen: &'a mut P,
    /// The matrix the points are carried through.
    pub(super) composed: Composed,
}

impl<P: OutlinePen> OutlinePen for ComposedPen<'_, P> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.composed.apply(x, y);
        self.pen.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.composed.apply(x, y);
        self.pen.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (cx0, cy0) = self.composed.apply(cx0, cy0);
        let (x, y) = self.composed.apply(x, y);
        self.pen.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (cx0, cy0) = self.composed.apply(cx0, cy0);
        let (cx1, cy1) = self.composed.apply(cx1, cy1);
        let (x, y) = self.composed.apply(x, y);
        self.pen.curve_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.pen.close();
    }
}

#[cfg(test)]
mod tests {
    //! Each expected point is the charstring's point carried through the stated matrix in
    //! PostScript's order (`x' = a x + c y + e`, `y' = b x + d y + f`), in the units per em the
    //! program reports: the Adobe Type 1 Font Format's `/FontMatrix`, as the module comment reads it.

    use skrifa::outline::OutlinePen;

    use crate::embed::SystemInfo;
    use crate::type1::tests::{ENDCHAR, HSBW, number, plain_glyph, program};
    use crate::type1::{Program, Type1Error, as_cid_keyed_cff};

    /// Adobe Type 1 Font Format section 6.4's `rmoveto` and `rlineto`, and `closepath`.
    const RMOVETO: u8 = 21;
    const RLINETO: u8 = 5;
    const CLOSEPATH: u8 = 9;

    /// `0 500 hsbw 100 0 rmoveto 0 100 rlineto closepath endchar`: a move to (100, 0) and a line
    /// to (100, 100), in charstring units.
    fn stroke() -> Vec<u8> {
        let mut body = number(0);
        body.extend(number(500));
        body.push(HSBW);
        body.extend(number(100));
        body.extend(number(0));
        body.push(RMOVETO);
        body.extend(number(0));
        body.extend(number(100));
        body.push(RLINETO);
        body.extend([CLOSEPATH, ENDCHAR]);
        body
    }

    /// The fixture program, its `/FontMatrix` written as `matrix`.
    fn stating(matrix: &str) -> Vec<u8> {
        let data = program(&plain_glyph(250), &stroke(), &[]);
        let plain = b"[0.001 0 0 0.001 0 0]";
        let at = data
            .windows(plain.len())
            .position(|window| window == plain)
            .expect("the fixture states its matrix");
        [
            data.get(..at).expect("before the matrix"),
            matrix.as_bytes(),
            data.get(at.saturating_add(plain.len())..)
                .expect("after the matrix"),
        ]
        .concat()
    }

    /// The PFB shape of a PFA program: the cleartext through `eexec` and its line end as segment
    /// 1, the binary section as segment 2, and the end-of-file mark.
    fn as_pfb(pfa: &[u8]) -> Vec<u8> {
        let end = pfa
            .windows(6)
            .position(|window| window == b"eexec\n")
            .expect("the fixture has its eexec")
            .saturating_add(6);
        let (clear, binary) = pfa.split_at(end);
        let mut out = Vec::new();
        for (kind, segment) in [(1u8, clear), (2, binary)] {
            out.extend([0x80, kind]);
            out.extend(
                u32::try_from(segment.len())
                    .expect("a fixture's segment")
                    .to_le_bytes(),
            );
            out.extend_from_slice(segment);
        }
        out.extend([0x80, 0x03]);
        out
    }

    /// Every point a glyph's outline visits, in order.
    #[derive(Default)]
    struct Points(Vec<(f32, f32)>);

    impl OutlinePen for Points {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn quad_to(&mut self, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn close(&mut self) {}
    }

    /// Glyph `A`'s points over the program's units per em.
    fn drawn(data: &[u8]) -> (f32, Vec<(f32, f32)>) {
        let program = Program::parse(data).expect("the program reads");
        let a = program
            .glyph_names()
            .iter()
            .position(|name| name == "A")
            .and_then(|glyph| u16::try_from(glyph).ok())
            .expect("the program holds A");
        let mut points = Points::default();
        program.draw(a, &mut points).expect("A draws");
        (program.units_per_em().expect("a scale"), points.0)
    }

    #[test]
    fn the_plain_matrix_draws_the_charstrings_points() {
        assert_eq!(
            drawn(&stating("[0.001 0 0 0.001 0 0]")),
            (1000.0, vec![(100.0, 0.0), (100.0, 100.0)])
        );
    }

    #[test]
    fn a_quarter_turn_draws_every_point_turned() {
        // (100, 0) to (0, 100) and (100, 100) to (-100, 100): a quarter turn anticlockwise.
        let data = stating("[0 0.001 -0.001 0 0 0]");
        assert_eq!(drawn(&data), (1000.0, vec![(0.0, 100.0), (-100.0, 100.0)]));
        let program = Program::parse(&data).expect("reads");
        assert_eq!(
            program.horizontal_scale(),
            None,
            "the width vector (wx, 0) turns to (0, wx), which has no horizontal component"
        );
        assert!(!program.has_default_matrix());
    }

    #[test]
    fn a_quarter_turn_at_another_scale_keeps_that_scale() {
        // 0.002 is two thousandths of text space a unit: 500 units per em, the same points.
        assert_eq!(
            drawn(&stating("[0 -0.002 0.002 0 0 0]")),
            (500.0, vec![(0.0, -100.0), (100.0, -100.0)])
        );
    }

    /// The units per em `1 / scale` states, as the tree narrows it.
    fn units_of(scale: f64) -> f32 {
        crate::metrics::narrow(scale.recip())
    }

    #[test]
    fn a_scale_that_is_no_integers_reciprocal_keeps_its_fraction() {
        // 0.0015 of text space a unit is 666⅔ units per em; the dependency's integer is 667.
        let (units, points) = drawn(&stating("[0.0015 0 0 0.0015 0 0]"));
        assert_eq!(units.to_bits(), units_of(0.0015).to_bits(), "{units}");
        assert_ne!(units.to_bits(), 667.0_f32.to_bits());
        assert_eq!(points, vec![(100.0, 0.0), (100.0, 100.0)]);
    }

    #[test]
    fn a_quarter_turn_at_a_fractional_scale_keeps_its_fraction() {
        // Read again at `[0.0015 0 0 0.0015 0 0]` and turned: the same 666⅔ units per em.
        let (units, points) = drawn(&stating("[0 0.0015 -0.0015 0 0 0]"));
        assert_eq!(units.to_bits(), units_of(0.0015).to_bits(), "{units}");
        assert_eq!(points, vec![(0.0, 100.0), (-100.0, 100.0)]);
    }

    #[test]
    fn an_advance_in_ems_is_the_width_times_the_stated_scale() {
        // `hsbw`'s 500 units at 0.0015 of text space each: three quarters of an em, where the
        // integer 667 would give 0.7496.
        let data = stating("[0.0015 0 0 0.0015 0 0]");
        let program = Program::parse(&data).expect("reads");
        let a = program
            .glyph_names()
            .iter()
            .position(|name| name == "A")
            .and_then(|glyph| u16::try_from(glyph).ok())
            .expect("the program holds A");
        let em = crate::restate::type1_advance(&data, a).expect("an advance");
        assert!((em - 0.75).abs() < 1e-6, "{em}");
    }

    #[test]
    fn a_matrix_that_rounds_to_the_default_is_not_the_default() {
        // 0.0010004 is 999.6 units per em, which the dependency rounds to 1000; the CFF writer's
        // default matrix would state 0.001, so the program is not written under it.
        let program = Program::parse(&stating("[0.0010004 0 0 0.0010004 0 0]")).expect("reads");
        assert_eq!(
            program.units_per_em().expect("a scale").to_bits(),
            units_of(0.001_000_4).to_bits()
        );
        assert!(!program.has_default_matrix());
        assert!(
            Program::parse(&stating("[0.001 0 0 0.001 0 0]"))
                .expect("reads")
                .has_default_matrix()
        );
    }

    #[test]
    fn a_skew_with_no_vertical_scale_keeps_its_horizontal_one() {
        // (100, 0) to (100, 100); (100, 100) to (100 - 100, 100) = (0, 100); a width unit moves
        // the next glyph one unit across, so the horizontal scale is 1.
        let data = stating("[0.001 0.001 -0.001 0 0 0]");
        assert_eq!(drawn(&data), (1000.0, vec![(100.0, 100.0), (0.0, 100.0)]));
        assert_eq!(
            Program::parse(&data).expect("reads").horizontal_scale(),
            Some(1.0)
        );
    }

    #[test]
    fn a_translation_is_carried_in_the_programs_units() {
        // e = 0.05 and f = 0.02 of text space are 50 and 20 units at 1000 units per em.
        let (upem, points) = drawn(&stating("[0 0.001 -0.001 0 0.05 0.02]"));
        assert_eq!(upem, 1000.0);
        for ((x, y), (want_x, want_y)) in points.into_iter().zip([(50.0, 120.0), (-50.0, 120.0)]) {
            assert!(
                (x - want_x).abs() < 1e-3 && (y - want_y).abs() < 1e-3,
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn a_quarter_turn_reads_in_the_pfb_shape_too() {
        let pfa = stating("[0 0.001 -0.001 0 0 0]");
        assert_eq!(drawn(&as_pfb(&pfa)), drawn(&pfa));
    }

    #[test]
    fn a_matrix_with_no_inverse_is_refused_by_name() {
        for singular in ["[0.001 0 0 0 0 0]", "[0.001 0.001 0.001 0.001 0 0]"] {
            assert_eq!(
                Program::parse(&stating(singular)).map(|_| ()),
                Err(Type1Error::SingularMatrix {
                    matrix: singular.to_owned()
                }),
                "{singular}"
            );
        }
    }

    #[test]
    fn a_quarter_turn_is_not_written_as_a_cff_of_the_default_matrix() {
        // The written CFF states no FontMatrix, so it would draw the glyph unturned.
        let identity = SystemInfo {
            registry: b"Adobe".to_vec(),
            ordering: b"Identity".to_vec(),
            supplement: 0,
        };
        assert!(matches!(
            as_cid_keyed_cff(&stating("[0 0.001 -0.001 0 0 0]"), &identity),
            Err(Type1Error::NotWritten { detail }) if detail.contains("FontMatrix")
        ));
    }
}
