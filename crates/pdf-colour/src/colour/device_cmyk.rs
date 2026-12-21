//! §10.4.2.5: `DeviceCMYK` to RGB, by the sixteen corners of the ink cube.

use pdf_render::Color;

/// Clamps a colour component to `0.0..=1.0`, treating `NaN` as zero.
///
/// `f32::clamp` *propagates* `NaN` rather than removing it, so clamping alone is not
/// enough. A `NaN` reaching a rasteriser is not a wrong colour, it is an undefined one:
/// it survives premultiplication and blending and can leave a pixel with no value at all.
/// Functions are the likely source, since a malformed one can produce anything.
pub(super) fn channel(value: f32) -> f32 {
    if value.is_nan() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

/// The sixteen corners of the CMYK cube, as sRGB, indexed by the bits `c m y k`.
///
/// # The standard states two answers and ranks them, and this is the higher one
///
/// §8.6.4.4 says of the components only that they "shall represent the concentrations of
/// these process colourants", and the standard does not stop there: **§10.4.2.5 states a
/// conversion outright** — each additive component is one minus the sum of its complementary
/// ink and the black, clamped at one — and §10.4.2.1 says what it is for: "a less-capable PDF
/// processor may choose to use the algorithms specified in the following subclauses 10.4.2.2 through 10.4.2.5. These
/// algorithms are, however, very simple and as perceived by a human viewer they produce only
/// crude approximations of the original colours." An ICC-enabled processor "should always
/// follow the provisions and recommendations provided in 10.3".
///
/// So the question is not unanswered; it is answered twice, in a stated order, and this tree
/// is on the higher branch. §10.3.2 is the sentence that authorises what this table *is*:
///
/// > A PDF processor should establish CIE-based colour specifications for device colour
/// > spaces ( DeviceGray , DeviceRGB , or DeviceCMYK ), and thus implicitly remap device
/// > colour spaces into CIE-based colour spaces, when those device colour spaces do not
/// > match that of the raster output device.
///
/// A display's native space is not CMYK, so the remapping is required of us — and the sentence
/// that licenses *what* we remap it to is §10.3.2's own NOTE:
///
/// > Establishing a CIE-based source colour space can happen based on a user-driven
/// > configuration, by assumptions made by the PDF processor software, by analysis of the
/// > colour values and other properties, or by other mechanisms.
///
/// Assuming standard process inks *is* such an assumption, made in the one place the clause
/// leaves for it.
///
/// **The NOTE this paragraph rests on is §10.3.2's, not §10.3.1's, and the two differ by one
/// word.** §10.3.1's is about establishing the CIE-based **destination** — what
/// the screen is — and §10.3.2's about the **source**, which is what a document's `DeviceCMYK`
/// means. This table is a claim about the source; the destination here is sRGB. Both NOTEs
/// contain "assumptions made by the PDF processor software", which is exactly how a citation one
/// subclause off survives being read. `CONTRADICTED_DEVICE_CMYK_CONVERSION` is the corpus
/// evidence that the source NOTE is the operative one: four renderers make four different source
/// assumptions on the same pages, three of them by loading a press profile, and the standard
/// licenses all four in that one sentence (ADR 0484).
///
/// What the specification does state is *which press to ask first*, and it names three
/// sources — `/DefaultCMYK` (§8.6.5.6, "shall be used"), an output intent's
/// `/DestOutputProfile` (§14.11.5, §8.6.5.7 NOTE 3), and an `ICCBased` space naming the
/// profile directly. All three are implemented and all three win over this table, which is
/// reached only when the document names no press at all.
///
/// # Where the sixteen numbers come from
///
/// **They are the shipped press, evaluated at its corners.** The standard names no press, since
/// §10.3.2's NOTE leaves the assumption to "the PDF processor software", so the press is a choice,
/// and it is the owner's (`doc/questions/A2260`): the CMYK output profile this program ships,
/// `data/icc/GRACoL2006_Coated1v2.icc`, `IDEAlliance`'s `GRACoL` 2006 coated condition, unaltered
/// (`data/icc/PROVENANCE.md`). A PDF/A conversion already assumes it for a `DeviceCMYK` file, so
/// the window and the converter assume one press. Each corner is that profile drawn through
/// `crate::icc` under the initial graphics state's rendering, Table 51's `RelativeColorimetric`
/// with black point compensation, which `/UseBlackPtComp /Default` leaves to this processor
/// (§8.6.5.9), and rounded to eight bits. That is what a page naming the profile as its
/// `/DefaultCMYK` draws for the same sixteen colours. Paper's white is the one corner the clause
/// alone would give, as the absence of ink, and the profile gives it too.
///
/// `cargo test -p pdf-colour --lib -- colour::device_cmyk --nocapture` evaluates the profile again
/// and prints the table in this form, and `the_corners_are_the_shipped_press_evaluated_at_them`
/// fails while the two differ (ADR 6517). The profile is not read at run time: a 2.7 MB profile
/// parsed on the first `DeviceCMYK` colour is the parsed data at startup that `CLAUDE.md`'s
/// startup rule keeps out. Between the corners the interpolation is this module's own, below, and
/// not the profile's grid, so only the sixteen corners are the press's.
///
/// # Why the table and not §10.4.2.5's formula: the clauses decide, the oracle only corroborates
///
/// The choice is made by the standard's own ranking. §10.4.2.1 offers §10.4.2.5's formula to "a
/// less-capable PDF processor" and calls what it produces "crude approximations of the original
/// colours", and says a processor that has the ICC route "should always follow the provisions and
/// recommendations provided in 10.3". This processor has that route (`crate::icc`), §10.3.2 asks
/// it to remap a device space into a CIE-based one, and its NOTE leaves the assumed source to the
/// processor. So the table is the higher branch of a ranking the clauses state, and the formula
/// is the lower one, kept in the standard for processors that cannot do better. The formula also
/// answers a different question from the table's: it is additive, off by up to 129 of 255 at
/// these corners, and renders process magenta as `#FF00FF`, a colour no ink produces, where
/// §8.6.4.4's components are "concentrations" of subtractive process colourants.
///
/// None of that rests on a count. The oracle agrees, which is corroboration of the reading and
/// not its criterion: over the whole oracle, switching these corners for §10.4.2.5's formula
/// moves 1034 agreeing and 47 contradicted pages to 1032 and 49 (ADR 7085), a difference of two
/// pages that would not have decided anything had it gone the other way. ADR 9215 records the
/// choice by clause.
#[rustfmt::skip]
pub(super) const CMYK_CORNERS: [[u8; 3]; 16] = [
    //  R    G    B      c m y k
    [255, 255, 255], // 0 0 0 0  paper
    [  0, 159, 228], // 1 0 0 0  process cyan
    [230,   0, 126], // 0 1 0 0  process magenta
    [ 35,  46, 132], // 1 1 0 0  blue
    [255, 238,   0], // 0 0 1 0  process yellow
    [  0, 152,  70], // 1 0 1 0  green
    [230,  14,  21], // 0 1 1 0  red
    [ 52,  51,  50], // 1 1 1 0  three-colour black
    [ 28,  27,  26], // 0 0 0 1  process black
    [  0,  11,  30], // 1 0 0 1
    [ 36,   0,   0], // 0 1 0 1
    [  7,   0,   5], // 1 1 0 1
    [ 25,  29,   0], // 0 0 1 1
    [  0,  19,   0], // 1 0 1 1
    [ 31,   0,   0], // 0 1 1 1
    [  0,   0,   0], // 1 1 1 1  registration
];

/// Converts `DeviceCMYK` to sRGB by interpolating between the cube's corners.
///
/// Multilinear: each of the four inks contributes independently, which is what makes the
/// result exact at the sixteen corners and continuous everywhere between them. It is the
/// interpolation an ICC lookup table uses over its own grid, so the fallback behaves like
/// the profiles it stands in for rather than like a different kind of thing.
///
pub(super) fn cmyk(c: f32, m: f32, y: f32, k: f32) -> Color {
    let (c, m, y, k) = (channel(c), channel(m), channel(y), channel(k));
    let weights = [1.0 - c, c];
    let weights_m = [1.0 - m, m];
    let weights_y = [1.0 - y, y];
    let weights_k = [1.0 - k, k];

    let mut rgb = [0.0f32; 3];
    for (index, corner) in CMYK_CORNERS.iter().enumerate() {
        // The index's bits select which side of each axis this corner sits on, in the
        // order c, m, y, k from the least significant bit.
        let weight = weights[index & 1]
            * weights_m[(index >> 1) & 1]
            * weights_y[(index >> 2) & 1]
            * weights_k[(index >> 3) & 1];
        if weight == 0.0 {
            continue;
        }
        for (channel, value) in rgb.iter_mut().zip(corner.iter()) {
            *channel += weight * f32::from(*value) / 255.0;
        }
    }
    Color::rgb(channel(rgb[0]), channel(rgb[1]), channel(rgb[2]))
}

#[cfg(test)]
mod tests {
    use super::CMYK_CORNERS;
    use crate::icc::{Profile, Rendering};

    /// The press [`CMYK_CORNERS`] is evaluated from: the CMYK output profile this program ships,
    /// which a PDF/A conversion assumes for a `DeviceCMYK` file (`data/icc/PROVENANCE.md`).
    const SHIPPED_PRESS: &[u8] = include_bytes!("../../../../data/icc/GRACoL2006_Coated1v2.icc");

    /// The sixteen corners of the ink cube as [`SHIPPED_PRESS`] draws them through `crate::icc`,
    /// in eight bits, indexed by the bits `c m y k` from the least significant.
    fn corners_of_the_shipped_press() -> [[u8; 3]; 16] {
        let press = Profile::parse(SHIPPED_PRESS).expect("the shipped CMYK profile builds");
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0.0..=1.0 before scaling, so the result is a valid byte"
        )]
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut corners = [[0u8; 3]; 16];
        for (index, corner) in corners.iter_mut().enumerate() {
            let ink = |bit: usize| if index & bit == 0 { 0.0 } else { 1.0 };
            let drawn = press.to_rgb_with(&[ink(1), ink(2), ink(4), ink(8)], Rendering::default());
            *corner = [byte(drawn.r), byte(drawn.g), byte(drawn.b)];
        }
        corners
    }

    /// The table is the shipped press evaluated at its corners, and this test is the command that
    /// regenerates it: run with `--nocapture`, it prints the evaluation in the table's own form.
    #[test]
    fn the_corners_are_the_shipped_press_evaluated_at_them() {
        let derived = corners_of_the_shipped_press();
        for (index, [r, g, b]) in derived.iter().enumerate() {
            let bit = |at: usize| (index >> at) & 1;
            let (c, m, y, k) = (bit(0), bit(1), bit(2), bit(3));
            println!("    [{r:>3}, {g:>3}, {b:>3}], // {c} {m} {y} {k}");
        }
        assert_eq!(derived, CMYK_CORNERS, "the table is not the shipped press");
    }
}
