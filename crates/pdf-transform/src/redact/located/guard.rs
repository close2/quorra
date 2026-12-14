//! A two-input calculator function guarded in its own input space (ISO 32000-2 §7.10.5,
//! §8.7.4.5.2; ADR 7358, the owner's `doc/questions/A2395`).
//!
//! §7.10.4's stitching function has one input, so nothing divides a function of two the way ADR
//! 2528 divides a one-input program. What a Type 4 program can do instead is test where its own
//! input lies: §7.10.5.2 gives it comparison, boolean and `ifelse` operators. So the function a
//! function-based shading names is written afresh as
//!
//! ```text
//! { 2 copy <inside any quadrilateral> { pop pop <the constant> } { <the producer's body> } ifelse }
//! ```
//!
//! with the producer's `/Domain` and `/Range`. The region, mapped back through each placement into
//! the function's `(x, y)` — §8.7.4.5.2's `/Matrix` "maps the domain rectangle" into the target
//! space — is a parallelogram there for each of the region's rectangles, and a point lies in one
//! where it is on the inner side of its four edges. Inside, ADR 1124's constant: zero for every
//! output, held to the `/Range` by §7.10.1. Outside, the producer's program text between its own
//! outer braces, byte for byte — §7.10.5.1's subset has "No procedures" and "No variables or names",
//! so a program cannot name the producer's object the way a stitching function does, and a copy of
//! its text is the producer's program evaluated at the producer's input. The guard decides only
//! whether the producer's marks are drawn there; it composes none (A2395 item 2).
//!
//! Not exact on an edge: the reader evaluates the test in its own arithmetic, so a point within its
//! rounding of a quadrilateral's side may go either way, a set of no area, as ADR 2528's `/Bounds`
//! do on their own scale.

use std::fmt::Write as _;

use pdf_render::Transform;

/// The most quadrilaterals one guard tests: the region's rectangles times the placements of one
/// shading. Each holds one boolean on the operand stack until they are `or`ed, beside the two
/// inputs, their two copies and a half-plane test's seven, so 64 keeps the guard's deepest stack
/// at 73, inside the 100 §7.10.5 requires every reader to provide ("Implementations of Type 4
/// functions shall provide a stack with room for at least 100 entries").
pub(super) const MAX_GUARDED_QUADRILATERALS: usize = 64;

/// The most bytes the guarded program may hold: the viewer's function reader decodes no Type 4
/// program past a mebibyte (`pdf-colour`'s `MAX_PROGRAM_BYTES`), so a longer one would draw
/// nowhere, outside the region too.
const MAX_PROGRAM_BYTES: usize = 1 << 20;

/// The most tokens the guarded program may hold: the reader compiles a program to at most 2^16
/// instructions (`pdf-colour`'s `MAX_INSTRUCTIONS`), and no token compiles to more than one.
const MAX_PROGRAM_TOKENS: usize = 1 << 16;

/// A point of the function's input space.
pub(super) type InputPoint = (f64, f64);

/// The region's rectangles, each mapped back through each placement into the function's input
/// space, keeping those that meet `domain` (`[x0, x1, y0, y1]`, Table 78's order) and have area.
///
/// `to_display` maps the function's input space into the space the regions are stated in, one map
/// a placement, as [`super::Walk`] builds them.
///
/// # Errors
///
/// A refusal by name where a placement collapses the domain to a line, which has no input space to
/// map back into, or where the quadrilaterals pass [`MAX_GUARDED_QUADRILATERALS`].
pub(super) fn quadrilaterals(
    regions: &[[f64; 4]],
    to_display: &[Transform],
    domain: [f64; 4],
) -> Result<Vec<[InputPoint; 4]>, String> {
    let mut quads = Vec::new();
    for to in to_display {
        let back = inverse(to).ok_or_else(|| {
            unguarded(
                "is placed by a matrix with no inverse, so the region has no place in its input",
            )
        })?;
        for region in regions {
            let [x0, y0, x1, y1] = *region;
            let quad = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(&back);
            let (low_x, high_x, low_y, high_y) = quad.iter().fold(
                (
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ),
                |(lx, hx, ly, hy), (x, y)| (lx.min(*x), hx.max(*x), ly.min(*y), hy.max(*y)),
            );
            let meets = low_x <= domain[1]
                && high_x >= domain[0]
                && low_y <= domain[3]
                && high_y >= domain[2];
            if meets && signed_area(&quad) != 0.0 {
                quads.push(quad);
            }
        }
    }
    if quads.len() > MAX_GUARDED_QUADRILATERALS {
        return Err(unguarded(
            "would test more than sixty-four quadrilaterals, past the 100-entry stack §7.10.5 \
             asks of every reader",
        ));
    }
    Ok(quads)
}

/// The guarded program for `quads`, around the producer's `program` (its decoded stream data),
/// serving `outputs` zeros inside them.
///
/// # Errors
///
/// A refusal by name where `program` is not one braced procedure, or where the guarded program
/// would pass the reader's budget for a program.
pub(super) fn program(
    program: &[u8],
    quads: &[[InputPoint; 4]],
    outputs: usize,
) -> Result<Vec<u8>, String> {
    let body = body(program).ok_or_else(|| {
        unguarded("is not one procedure in braces (§7.10.5.1), so it has no body to carry")
    })?;
    let mut test = String::from("2 copy\n");
    for quad in quads {
        for (a, b, c) in half_planes(quad) {
            // `X Y` on top: `a X + b Y + c ≥ 0`, the boolean rolled beneath the two copies.
            let _ = writeln!(
                test,
                "2 copy {} mul exch {} mul add {} add 0 ge 3 1 roll",
                real(b),
                real(a),
                real(c)
            );
        }
        // The four booleans brought above the copies and joined; the quadrilateral's own
        // answer rolled beneath them.
        test.push_str("6 2 roll and and and 3 1 roll\n");
    }
    test.push_str("pop pop");
    for _ in 1..quads.len() {
        test.push_str(" or");
    }
    let constant = vec!["0"; outputs].join(" ");
    let mut out = Vec::with_capacity(program.len().saturating_add(test.len()).saturating_add(64));
    out.extend_from_slice(b"{\n");
    out.extend_from_slice(test.as_bytes());
    out.extend_from_slice(format!("\n{{ pop pop {constant} }}\n{{").as_bytes());
    out.extend_from_slice(body);
    // A comment the body ends on is closed before the brace that closes the procedure.
    out.extend_from_slice(b"\n} ifelse\n}");
    if out.len() > MAX_PROGRAM_BYTES || tokens(&out) > MAX_PROGRAM_TOKENS {
        return Err(unguarded(
            "would grow past the budget the viewer's function reader reads a program under",
        ));
    }
    Ok(out)
}

/// The refusal for a two-input calculator function the region meets that cannot be guarded.
pub(super) fn unguarded(why: &str) -> String {
    format!(
        "§7.10.5: a function-based shading's two-input calculator function serves a domain the \
         region meets, and one that {why} cannot have the region's values guarded out of it; \
         the page is refused"
    )
}

/// The text between a program's own outer braces, or `None` where the program is not one braced
/// procedure with nothing but white space and comments around it.
///
/// §7.10.5.1's subset has no strings, so a PERCENT SIGN anywhere is a comment to the end of its
/// line (§7.2.4), and a brace inside one is not a brace.
fn body(program: &[u8]) -> Option<&[u8]> {
    let mut depth = 0usize;
    let mut open = None;
    let mut close = None;
    let mut comment = false;
    for (at, byte) in program.iter().enumerate() {
        if comment {
            comment = !matches!(byte, b'\r' | b'\n');
            continue;
        }
        match byte {
            b'%' => comment = true,
            b'{' if close.is_none() => {
                if depth == 0 {
                    open = Some(at);
                }
                depth = depth.checked_add(1)?;
            }
            b'}' if close.is_none() => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    close = Some(at);
                }
            }
            byte if pdf_syntax::lexer::is_whitespace(*byte) => {}
            // Before the first brace, or after the last: not white space, so not one procedure.
            _ if depth == 0 => return None,
            _ => {}
        }
    }
    program.get(open?.checked_add(1)?..close?)
}

/// The tokens a program holds, counted as the reader splits them: comments cut, white space and
/// the two braces apart.
fn tokens(program: &[u8]) -> usize {
    let mut count = 0usize;
    let mut inside = false;
    let mut comment = false;
    for byte in program {
        if comment {
            comment = !matches!(byte, b'\r' | b'\n');
            continue;
        }
        match byte {
            b'%' => {
                comment = true;
                inside = false;
            }
            b'{' | b'}' => {
                count = count.saturating_add(1);
                inside = false;
            }
            byte if pdf_syntax::lexer::is_whitespace(*byte) => inside = false,
            _ => {
                if !inside {
                    count = count.saturating_add(1);
                }
                inside = true;
            }
        }
    }
    count
}

/// The four inner half-planes of a quadrilateral with area, each `(a, b, c)` with `a x + b y + c`
/// at least zero on the inner side, normalised so `c` is a distance in the input space.
fn half_planes(quad: &[InputPoint; 4]) -> [(f64, f64, f64); 4] {
    let turn = signed_area(quad).signum();
    let [p0, p1, p2, p3] = *quad;
    [(p0, p1), (p1, p2), (p2, p3), (p3, p0)].map(|((px, py), (qx, qy))| {
        let (dx, dy) = (qx - px, qy - py);
        let length = dx.hypot(dy);
        let scale = if length > 0.0 { turn / length } else { 0.0 };
        let (a, b) = (-dy * scale, dx * scale);
        (a, b, -(a * px + b * py))
    })
}

/// Twice the signed area of a quadrilateral, positive where its corners turn anticlockwise.
fn signed_area(quad: &[InputPoint; 4]) -> f64 {
    let [(x0, y0), (x1, y1), (x2, y2), (x3, y3)] = *quad;
    (x0 * y1 - x1 * y0) + (x1 * y2 - x2 * y1) + (x2 * y3 - x3 * y2) + (x3 * y0 - x0 * y3)
}

/// The map back from the regions' space into the function's input space, in `f64`: `to` maps a
/// point `(x, y)` to `(a x + c y + e, b x + d y + f)` (§8.3.3), so the inverse solves those two
/// (`xx` is `a`, `xy` is `b`, `yx` is `c`, `yy` is `d`, and `e`, `f` the offset).
fn inverse(to: &Transform) -> Option<impl Fn(InputPoint) -> InputPoint> {
    let [xx, xy, yx, yy, dx, dy] = [to.a, to.b, to.c, to.d, to.e, to.f].map(f64::from);
    let determinant = xx * yy - xy * yx;
    (determinant.is_finite() && determinant != 0.0).then_some(move |(x, y): InputPoint| {
        let (along, up) = (x - dx, y - dy);
        (
            (yy * along - yx * up) / determinant,
            (xx * up - xy * along) / determinant,
        )
    })
}

/// A real number as a Type 4 program writes it: decimal, no exponent (§7.3.3 has none), nine
/// places, trailing zeros cut.
fn real(value: f64) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    let text = format!("{value:.9}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        "" | "-" | "-0" => "0".to_owned(),
        text => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{body, half_planes, real, tokens};

    #[test]
    fn the_body_is_the_text_between_the_outer_braces() {
        assert_eq!(body(b"{ add 2 div }"), Some(&b" add 2 div "[..]));
        assert_eq!(
            body(b" % lead {\n{ 1 { 2 } if } % tail }\n"),
            Some(&b" 1 { 2 } if "[..])
        );
        assert_eq!(
            body(b"{ add % a } in a comment\n}"),
            Some(&b" add % a } in a comment\n"[..])
        );
    }

    #[test]
    fn a_program_that_is_not_one_procedure_has_no_body() {
        for program in [
            &b"add"[..],
            b"{ add } 1",
            b"1 { add }",
            b"{ add",
            b"add }",
            b"",
            b"{ } { }",
        ] {
            assert_eq!(body(program), None, "{}", String::from_utf8_lossy(program));
        }
    }

    #[test]
    fn tokens_are_counted_as_the_reader_splits_them() {
        assert_eq!(tokens(b"{2 mul}"), 4);
        assert_eq!(tokens(b"{ 1 % two three\n4 }"), 4);
    }

    /// The unit square's inner half-planes hold every interior point and none outside, whichever
    /// way its corners turn.
    #[test]
    fn a_quadrilaterals_half_planes_hold_its_inside() {
        let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let mut reversed = square;
        reversed.reverse();
        for quad in [square, reversed] {
            let inside = |x: f64, y: f64| {
                half_planes(&quad)
                    .iter()
                    .all(|(a, b, c)| a.mul_add(x, b * y) + c >= 0.0)
            };
            assert!(inside(0.5, 0.5) && inside(0.0, 0.0) && inside(1.0, 0.25));
            assert!(!inside(1.5, 0.5) && !inside(0.5, -0.1) && !inside(-0.01, 0.5));
        }
    }

    #[test]
    fn a_real_is_written_without_an_exponent() {
        assert_eq!(real(1e-12), "0");
        assert_eq!(real(-0.25), "-0.25");
        assert_eq!(real(3.0), "3");
        assert_eq!(real(1e12), "1000000000000");
    }
}
