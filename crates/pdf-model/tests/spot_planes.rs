//! ISO 32000-2 §10.8.3 step a)'s separations, with a plane per spot colourant (ADR 1311).
//!
//! Under the reader's simulation a page naming a spot colourant is interpreted once per plane of
//! the simulated device, and each colour is resolved by §11.7.3's paragraph: "In effect, every
//! object paints every existing colour component, both process and spot. Where no value has been
//! explicitly specified for a given component in a given object, an additive value of 1.0 (or a
//! subtractive tint value of 0.0) shall be assumed." Every expected value below is that sentence,
//! §8.6.6.4's or §11.7.4.3's, applied by hand: a plane stores §11.3.4's additive complement, so a
//! tint `t` is `1 − t` in its channel and a component nothing names is 1.0.
#![expect(
    clippy::expect_used,
    reason = "test code: a malformed fixture should fail loudly"
)]
#![expect(
    clippy::doc_markdown,
    reason = "the tests quote §8.6.6.4, §11.7.3 and §11.7.4.3 verbatim, and a quotation may not \
              gain backticks"
)]

use std::fmt::Write as _;

use pdf_model::Interpretation;
use pdf_model::colour::Plane;
use pdf_model::colourants::{MAX_SPOT_COLOURANTS, Separation};
use pdf_render::{BlendMode, Color, Command, Paint};
use pdf_syntax::Document;

/// §8.6.6.4's EXAMPLE 2, object 12: the tint transform "maps tint values linearly into shades of a
/// CMYK colour value approximating the LogoGreen colour".
const LOGO_GREEN: &str = "[/Separation /LogoGreen /DeviceCMYK 5 0 R]";

/// Object 5: EXAMPLE 2's PostScript calculator function, byte for byte.
const LOGO_GREEN_TINT: &str = "<< /FunctionType 4 /Domain [0.0 1.0] \
     /Range [0.0 1.0 0.0 1.0 0.0 1.0 0.0 1.0] /Length 62 >>\nstream\n\
     {dup 0.84 mul exch 0.00 exch dup 0.44 mul exch 0.21 mul}\nendstream";

/// A tint transform into `DeviceCMYK` for the spaces whose alternate does not matter to a test:
/// §7.10.3's exponential function, the same for any number of inputs it is handed.
const TINT: &str = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 1 0] /N 1 >>";

/// A one-page file: `page` is extra page-dictionary entries, `resources` the resource dictionary's
/// body, and `extra` further objects numbered from 5.
fn file(page: &str, resources: &str, content: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20 20] /Resources << {resources} >> \
             /Contents 4 0 R {page} >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Page one of `bytes`, interpreted with §10.8.3's simulation on or off.
fn interpreted(bytes: Vec<u8>, simulate: bool) -> Interpretation {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.set_separation_simulation(simulate);
    pdf_model::content::interpret_with(&document, &page, &state)
}

/// A separated page: the model's record, and the display list that draws every plane.
struct Separated {
    record: Separation,
    list: pdf_render::DisplayList,
}

impl Separated {
    fn colourants(&self) -> &[pdf_syntax::Name] {
        self.record.colourants()
    }

    fn plane_count(&self) -> usize {
        self.record.plane_count()
    }

    fn without_a_plane(&self) -> &[pdf_syntax::Name] {
        self.record.without_a_plane()
    }

    fn plane(&self, plane: Plane) -> Option<&pdf_render::DisplayList> {
        pdf_model::colourants::plane(&self.list, plane)
    }
}

/// Page one's separation under the simulation, which the fixture must have.
fn separated(bytes: Vec<u8>) -> Separated {
    let interpretation = interpreted(bytes, true);
    Separated {
        record: interpretation
            .separation
            .expect("a page naming a spot colourant is separated under the simulation, and so is a page of process colours"),
        list: interpretation.display_list,
    }
}

/// The solid colours of the fills `commands` holds, groups entered, in drawing order.
fn fills(commands: &[Command]) -> Vec<Color> {
    let mut found = Vec::new();
    for command in commands {
        match command {
            Command::Fill {
                paint: Paint::Solid(colour),
                ..
            } => found.push(*colour),
            Command::Group { commands, .. } => found.extend(fills(commands)),
            _ => {}
        }
    }
    found
}

/// The fills of one plane of `separation`.
fn plane(separation: &Separated, plane: Plane) -> Vec<Color> {
    fills(
        separation
            .plane(plane)
            .expect("the device has this plane")
            .commands(),
    )
}

/// The blend modes of one plane's top-level fills.
fn blends(separation: &Separated, plane: Plane) -> Vec<BlendMode> {
    separation
        .plane(plane)
        .expect("the device has this plane")
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { blend, .. } => Some(*blend),
            _ => None,
        })
        .collect()
}

/// Colours compared to a sixteenth of an eight-bit level: what is stored is an `f32` complement.
fn close(found: Color, expected: [f32; 3]) -> bool {
    [found.r, found.g, found.b]
        .iter()
        .zip(expected)
        .all(|(found, expected)| (found - expected).abs() < 1.0 / 4096.0)
}

/// Asserts one fill's three channels.
#[track_caller]
fn assert_colour(found: Color, expected: [f32; 3], what: &str) {
    assert!(
        close(found, expected),
        "{what}: {found:?}, expected {expected:?}"
    );
}

/// No ink on a plane, in the additive form every plane stores.
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// The LogoGreen page, with `page` its extra entries.
fn logo_green(page: &str, content: &str) -> Vec<u8> {
    file(
        page,
        &format!("/ColorSpace << /LG {LOGO_GREEN} >>"),
        content,
        &[LOGO_GREEN_TINT],
    )
}

/// §8.6.6.4: where "the device has an available colourant corresponding to the name of the
/// requested space … the PDF processor shall ignore the alternateSpace and tintTransform
/// parameters; subsequent painting operations within the space shall apply the designated
/// colourant directly, according to the tint values supplied." And §11.7.3: "when painting an
/// object with a colour specified in a Separation colour space, the named spot colour shall be
/// painted as specified and all other components (both process colours and other spot colours)
/// shall be painted with an additive value of 1.0."
///
/// So EXAMPLE 2's LogoGreen at 0.5 is 0.5 on its own plane and no ink on either process plane —
/// on a page drawn on the device, whose separation is made on the simulated device's press, and
/// on a page whose group composites in `DeviceCMYK`.
#[test]
fn logo_green_paints_its_own_plane_and_no_process_ink() {
    for page in ["", "/Group << /S /Transparency /CS /DeviceCMYK >>"] {
        let separation = separated(logo_green(page, "/LG cs 0.5 scn 0 0 20 20 re f"));
        let names: Vec<&[u8]> = separation
            .colourants()
            .iter()
            .map(pdf_syntax::Name::as_bytes)
            .collect();
        assert_eq!(names, [b"LogoGreen".as_slice()], "{page}");
        assert_eq!(
            separation.plane_count(),
            3,
            "two process planes and one spot plane"
        );
        assert_colour(plane(&separation, Plane::Spot(0))[0], [0.5, 1.0, 1.0], page);
        assert_colour(plane(&separation, Plane::Chromatic)[0], WHITE, page);
        assert_colour(plane(&separation, Plane::Black)[0], WHITE, page);
        assert_eq!(separation.without_a_plane(), [] as [pdf_syntax::Name; 0]);
    }
}

/// Under the simulation the separation is the page a backend draws — step d)'s "output it" — and
/// with the simulation off there is none at all, on the model's record or on the list.
#[test]
fn the_separation_is_the_drawn_page_and_off_makes_none() {
    let bytes = logo_green("", "/LG cs 0.5 scn 0 0 20 20 re f");
    let off = interpreted(bytes.clone(), false);
    let on = interpreted(bytes, true);
    assert!(
        off.separation.is_none() && off.display_list.separation().is_none(),
        "no separation without the reader's request"
    );
    assert!(on.separation.is_some());
    let spots = on
        .display_list
        .separation()
        .expect("the drawn list carries the spot planes");
    assert_eq!(spots.planes().len(), 1);
    assert_eq!(spots.colourants()[0].name(), b"LogoGreen");
    assert!(
        on.display_list.blending().is_some() && on.display_list.black().is_some(),
        "and the process pair beside them"
    );
}

/// §10.8.3 step b) for EXAMPLE 2's LogoGreen: its separation is the colour its tint transform
/// states, on the matte where the tint is zero. At a tint of 1 the calculator function gives CMYK
/// `[0.84 0.0 0.44 0.21]` — `1 dup 0.84 mul` is 0.84, `exch 0.00 exch` puts 0 under the tint, and
/// `dup 0.44 mul exch 0.21 mul` gives 0.44 and 0.21 — and the curve's last sample is that CMYK's
/// flat XYZ over D50, which `ColourSpace::flat_ratio` answers for the same space at the same tint.
#[test]
fn a_spot_colourants_curve_is_its_separations_flat_xyz() {
    let separation = separated(logo_green("", "/LG cs 0.5 scn 0 0 20 20 re f"));
    let spots = separation.list.separation().expect("separated");
    let flat = spots.colourants()[0].flat();
    assert_eq!(flat.len(), pdf_model::colourants::FLAT_SAMPLES);
    for (axis, value) in flat[0].iter().enumerate() {
        assert!(
            (value - 1.0).abs() < 1.0e-3,
            "no tint is the matte's white on axis {axis}: {value}"
        );
    }
    let cmyk = pdf_model::colour::ColourSpace::Cmyk;
    let expected = cmyk.flat_ratio(
        &[0.84, 0.0, 0.44, 0.21],
        pdf_model::icc::Rendering::compensating(),
    );
    let last = flat[flat.len() - 1];
    for axis in 0..3 {
        assert!(
            (last[axis] - expected[axis]).abs() < 1.0e-4,
            "full LogoGreen on axis {axis}: {last:?} against {expected:?}"
        );
    }
}

/// §11.7.4.2: "If the specified blend mode is not separable or not white-preserving, it shall apply
/// only to process colour components, and the Normal blend mode shall be substituted for spot
/// colours." `Difference` is not white-preserving and `Hue` is not separable; `Multiply` is both.
#[test]
fn a_spot_plane_substitutes_normal_for_a_mode_the_clause_names() {
    for (mode, process, spot) in [
        ("Difference", BlendMode::Difference, BlendMode::Normal),
        ("Hue", BlendMode::Hue, BlendMode::Normal),
        ("Multiply", BlendMode::Multiply, BlendMode::Multiply),
    ] {
        let separation = separated(file(
            "",
            &format!("/ColorSpace << /LG {LOGO_GREEN} >> /ExtGState << /B << /BM /{mode} >> >>"),
            "/B gs /LG cs 0.5 scn 0 0 20 20 re f",
            &[LOGO_GREEN_TINT],
        ));
        assert_eq!(blends(&separation, Plane::Chromatic), [process], "{mode}");
        assert_eq!(blends(&separation, Plane::Black), [process], "{mode}");
        assert_eq!(blends(&separation, Plane::Spot(0)), [spot], "{mode}");
    }
}

/// §10.8.3 step a)'s device "supports subtractive process colourants and possibly spot colours":
/// the process plates are the device's whether or not a spot colourant joins them, so a page
/// naming none is still separated under the simulation — into the process pair alone — and is
/// not separated without it (ADR 2736).
#[test]
fn a_page_of_process_colours_is_separated_into_its_process_plates() {
    let content = "0 0 1 0 k 0 0 20 20 re f";
    assert!(
        interpreted(file("", "", content, &[]), false)
            .separation
            .is_none()
    );
    let separation = separated(file("", "", content, &[]));
    assert!(separation.colourants().is_empty(), "no spot colourant");
    assert_eq!(separation.plane_count(), 2, "the process pair");
    assert!(separation.list.separation().is_none(), "no spot plane");
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [1.0, 1.0, 0.0],
        "yellow alone",
    );
    assert_colour(plane(&separation, Plane::Black)[0], WHITE, "no black");
}

/// Which channels of `plane` each top-level fill leaves to the backdrop: all of them under a
/// blend mode other than §11.7.4.3's special one is no channel kept.
fn kept(separation: &Separated, plane: Plane) -> Vec<[bool; 3]> {
    blends(separation, plane)
        .into_iter()
        .map(|blend| match blend {
            BlendMode::Overprint(overprint) => overprint.kept(),
            _ => [false; 3],
        })
        .collect()
}

/// §10.8.2's own example, on a page naming no spot colourant: "if two separate painting
/// operations are performed on the same area of the page with the overprinting controls turned
/// on, one using a Cyan Separation colour space and the second using a Yellow Separation colour
/// space, then that area will appear green when produced using separations". §8.6.7: "If the
/// overprint parameter is true and the output device supports overprinting, erasing actions shall
/// not be performed", and a `Separation`
/// named `Yellow` specifies the yellow plate alone, so the second mark keeps the cyan and
/// magenta channels and the black plate. Without the simulation the overprint parameter is
/// ignored and nothing is kept.
#[test]
fn a_yellow_separation_overprints_cyan_on_a_process_only_press() {
    let bytes = || {
        file(
            "",
            &format!(
                "/ColorSpace << /C [/Separation /Cyan /DeviceCMYK {TINT}] \
                 /Y [/Separation /Yellow /DeviceCMYK {TINT}] >> \
                 /ExtGState << /O << /OP true /op true >> >>"
            ),
            "/O gs /C cs 1 scn 0 0 20 20 re f /Y cs 1 scn 0 0 20 20 re f",
            &[],
        )
    };
    let separation = separated(bytes());
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [0.0, 1.0, 1.0],
        "cyan",
    );
    assert_colour(
        plane(&separation, Plane::Chromatic)[1],
        [1.0, 1.0, 0.0],
        "yellow",
    );
    assert_eq!(
        kept(&separation, Plane::Chromatic)[1],
        [true, true, false],
        "the yellow mark leaves the cyan beneath it"
    );
    assert_eq!(
        kept(&separation, Plane::Black)[1],
        [true; 3],
        "and the black plate"
    );
    let screen = interpreted(bytes(), false);
    assert!(
        screen
            .display_list
            .commands()
            .iter()
            .all(|command| !matches!(
                command,
                Command::Fill {
                    blend: BlendMode::Overprint(_),
                    ..
                }
            )),
        "§8.6.7 NOTE 1 ignores the parameter on a device that does not overprint"
    );
}

/// §8.6.7's nonzero overprint mode on a page drawn on the device and naming no spot colourant,
/// which the simulated press composites in its native `DeviceCMYK`: "a tint value of 0.0 for a
/// source colour component shall leave the corresponding component of the previously painted
/// colour unchanged". The cyan mark
/// keeps magenta, yellow and black; the yellow mark over it keeps cyan, magenta and black.
#[test]
fn overprint_mode_one_keeps_zero_components_on_a_process_only_press() {
    let separation = separated(file(
        "",
        "/ExtGState << /O << /OP true /op true /OPM 1 >> >>",
        "/O gs 1 0 0 0 k 0 0 20 20 re f 0 0 1 0 k 0 0 20 20 re f",
        &[],
    ));
    assert_eq!(
        kept(&separation, Plane::Chromatic),
        [[false, true, true], [true, true, false]]
    );
    assert_eq!(kept(&separation, Plane::Black), [[true; 3], [true; 3]]);
}

/// §8.6.6.5's `DeviceN` "may contain an arbitrary number of colour components", and five spot
/// colourants are two spot planes: the first three in the first, the last two in the second and
/// its third channel empty.
#[test]
fn a_devicen_of_five_colourants_paints_two_spot_planes() {
    let separation = separated(file(
        "",
        &format!(
            "/ColorSpace << /Five [/DeviceN [/Orange /Green /Violet /Gold /Silver] /DeviceCMYK \
             {TINT}] >>"
        ),
        "/Five cs 0.1 0.2 0.3 0.4 0.5 scn 0 0 20 20 re f",
        &[],
    ));
    assert_eq!(separation.plane_count(), 4);
    assert_colour(
        plane(&separation, Plane::Spot(0))[0],
        [0.9, 0.8, 0.7],
        "first",
    );
    assert_colour(
        plane(&separation, Plane::Spot(1))[0],
        [0.6, 0.5, 1.0],
        "second",
    );
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        WHITE,
        "no process ink",
    );
    assert_colour(plane(&separation, Plane::Black)[0], WHITE, "no process ink");
}

/// §8.6.6.4: "The special colourant name All shall refer collectively to all colourants available
/// on an output device, including those for the standard process colourants. When a Separation
/// space with this colourant name is the current colour space, painting operators shall apply tint
/// values to all available colourants at once." So 0.25 of `All` is 0.25 on every process
/// component and every spot colourant with a plane, and nothing in a channel no colourant fills.
#[test]
fn all_paints_every_plane() {
    let separation = separated(file(
        "",
        &format!(
            "/ColorSpace << /A [/Separation /Orange /DeviceCMYK {TINT}] \
             /B [/Separation /Green /DeviceCMYK {TINT}] /R [/Separation /All /DeviceCMYK {TINT}] >>"
        ),
        "/R cs 0.25 scn 0 0 20 20 re f",
        &[],
    ));
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [0.75; 3],
        "process",
    );
    assert_colour(plane(&separation, Plane::Black)[0], [0.75; 3], "black");
    assert_colour(
        plane(&separation, Plane::Spot(0))[0],
        [0.75, 0.75, 1.0],
        "two spot colourants and an empty channel",
    );
}

/// §8.6.6.4 reserves "Cyan , Magenta , Yellow and Black … to name the process colourants of a
/// CMYK device", which §10.8.3's simulated device is, so a `Separation` named `Cyan` has an
/// available colourant and ignores its tint transform — here one that would paint magenta.
#[test]
fn a_process_named_separation_paints_the_process_plane_directly() {
    let separation = separated(file(
        "",
        &format!("/ColorSpace << /C [/Separation /Cyan /DeviceCMYK {TINT}] /LG {LOGO_GREEN} >>"),
        "/C cs 0.6 scn 0 0 20 20 re f",
        &[LOGO_GREEN_TINT],
    ));
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [0.4, 1.0, 1.0],
        "cyan's tint alone, not the transform's magenta and yellow",
    );
    assert_colour(plane(&separation, Plane::Black)[0], WHITE, "no black");
    assert_colour(plane(&separation, Plane::Spot(0))[0], WHITE, "no LogoGreen");
}

/// §11.7.3 paints a process colour the same way from the other side: "when painting an object with
/// a colour specified in a DeviceCMYK or ICCBased colour space, the process colour components
/// shall be painted as specified and the spot colour components shall be painted with an additive
/// value of 1.0".
#[test]
fn a_process_colour_paints_no_spot_ink() {
    let separation = separated(logo_green("", "0.2 0.3 0.4 0.5 k 0 0 20 20 re f"));
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [0.8, 0.7, 0.6],
        "CMY",
    );
    assert_colour(plane(&separation, Plane::Black)[0], [0.5; 3], "K");
    assert_colour(plane(&separation, Plane::Spot(0))[0], WHITE, "no LogoGreen");
}

/// A spot colourant inside a knockout group: §11.7.3's first bullet has the group "maintain a
/// separate colour value for each spot colour component, independently of the group's colour
/// space", so the spot plane holds the group with its two LogoGreen elements at their tints, and
/// the process planes hold the same group painting no ink.
#[test]
fn a_spot_mark_in_a_knockout_group_keeps_its_plane() {
    let separation = separated(file(
        "",
        &format!("/ColorSpace << /LG {LOGO_GREEN} >> /XObject << /K 6 0 R >>"),
        "/K Do",
        &[
            LOGO_GREEN_TINT,
            &format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
                 /Group << /S /Transparency /K true >> \
                 /Resources << /ColorSpace << /LG {LOGO_GREEN} >> >> /Length 50 >>\nstream\n\
                 /LG cs 1 scn 0 0 10 10 re f 0.5 scn 5 5 10 10 re f\nendstream"
            ),
        ],
    ));
    let spot = separation.plane(Plane::Spot(0)).expect("the spot plane");
    let Some(Command::Group {
        knockout, commands, ..
    }) = spot.commands().first()
    else {
        panic!("the spot plane holds the group: {:?}", spot.commands());
    };
    assert!(*knockout, "§11.4.6's knockout attribute is the plane's too");
    let inside = fills(commands);
    assert_colour(inside[0], [0.0, 1.0, 1.0], "full LogoGreen");
    assert_colour(inside[1], [0.5, 1.0, 1.0], "half LogoGreen");
    for colour in plane(&separation, Plane::Chromatic) {
        assert_colour(colour, WHITE, "no process ink in the group");
    }
}

/// §11.7.4.3's first bullet under `/OP true /OPM 1`, on a `DeviceCMYK` page group: "process colour
/// components with nonzero values shall replace the corresponding component values of the
/// backdrop; components with zero values leave the existing backdrop value unchanged … For spot
/// colour components, the value shall always be 𝐶𝑏 ." And its second, for the `Separation` mark
/// under the same state: "𝐶𝑠 for all colour components specified in the current colour space,
/// otherwise 𝐶𝑏" — LogoGreen replaced, everything else kept.
#[test]
fn overprint_mode_one_leaves_the_spot_backdrop() {
    let separation = separated(file(
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        &format!(
            "/ColorSpace << /LG {LOGO_GREEN} >> /ExtGState << /O << /OP true /op true /OPM 1 >> >>"
        ),
        "/O gs /LG cs 1 scn 0 0 20 20 re f 0 0 1 0 k 0 0 20 20 re f",
        &[LOGO_GREEN_TINT],
    ));
    let kept = |plane| -> Vec<[bool; 3]> {
        blends(&separation, plane)
            .into_iter()
            .map(|blend| match blend {
                BlendMode::Overprint(overprint) => overprint.kept(),
                other => panic!("the special mode, not {other:?}"),
            })
            .collect()
    };
    assert_eq!(
        kept(Plane::Spot(0)),
        [[false, true, true], [true, true, true]],
        "LogoGreen replaced by its own mark and kept under the CMYK one"
    );
    assert_eq!(
        kept(Plane::Chromatic),
        [[true, true, true], [true, true, false]],
        "the Separation specifies no process component; the CMYK mark's zero cyan and magenta \
         keep the backdrop"
    );
    assert_eq!(
        kept(Plane::Black),
        [[true; 3], [true; 3]],
        "black is zero in both"
    );
}

/// `count` colourant names, `/Ink00` onwards, for a `DeviceN` names array.
fn inks(count: usize) -> String {
    (0..count).fold(String::new(), |mut names, index| {
        let _ = write!(names, "/Ink{index:02} ");
        names
    })
}

/// A page naming more spot colourants than the planes carry: the first
/// [`MAX_SPOT_COLOURANTS`] have planes, and a mark in the next one reverts — §11.7.3's second
/// bullet, "[t]he spot colour shall be converted to its alternate colour space" — and is named.
/// On the process planes it is EXAMPLE 2's tint transform at 0.5, worked by hand: `0.5 dup 0.84
/// mul` leaves 0.42 under the tint, `exch 0.00 exch` puts 0.0 beneath it, `dup 0.44 mul exch 0.21
/// mul` gives 0.22 and 0.105 — CMYK `[0.42 0.0 0.22 0.105]`.
#[test]
fn a_colourant_past_the_bound_reverts_and_is_named() {
    let many = inks(MAX_SPOT_COLOURANTS);
    let separation = separated(file(
        "",
        &format!("/ColorSpace << /A [/DeviceN [{many}] /DeviceCMYK {TINT}] /LG {LOGO_GREEN} >>"),
        "/LG cs 0.5 scn 0 0 20 20 re f",
        &[LOGO_GREEN_TINT],
    ));
    assert_eq!(separation.colourants().len(), MAX_SPOT_COLOURANTS);
    let named: Vec<&[u8]> = separation
        .without_a_plane()
        .iter()
        .map(pdf_syntax::Name::as_bytes)
        .collect();
    assert_eq!(
        named,
        [b"LogoGreen".as_slice()],
        "named by the mark that painted it"
    );
    assert_colour(
        plane(&separation, Plane::Chromatic)[0],
        [0.58, 1.0, 0.78],
        "the tint transform's cyan, magenta and yellow",
    );
    assert_colour(plane(&separation, Plane::Black)[0], [0.895; 3], "its black");
    assert_colour(plane(&separation, Plane::Spot(0))[0], WHITE, "no spot ink");
}

/// A colourant the page names past the bound and no mark paints is not named: the report is the
/// mark's, never the page's.
#[test]
fn an_unpainted_colourant_past_the_bound_is_not_named() {
    let many = inks(MAX_SPOT_COLOURANTS + 1);
    let separation = separated(file(
        "",
        &format!("/ColorSpace << /A [/DeviceN [{many}] /DeviceCMYK {TINT}] >>"),
        "0 0 0 1 k 0 0 20 20 re f",
        &[],
    ));
    assert_eq!(separation.without_a_plane(), [] as [pdf_syntax::Name; 0]);
}

/// The colourant past the bound reaches the page's report, because the separated page is the page
/// a person sees and a mark on it was printed in its alternate: named by the colourant, and raised
/// by the mark that painted it (trap 11).
#[test]
fn a_colourant_without_a_plane_is_in_the_pages_report() {
    let many = inks(MAX_SPOT_COLOURANTS);
    let resources =
        format!("/ColorSpace << /A [/DeviceN [{many}] /DeviceCMYK {TINT}] /LG {LOGO_GREEN} >>");
    let painted = interpreted(
        file(
            "",
            &resources,
            "/LG cs 0.5 scn 0 0 20 20 re f",
            &[LOGO_GREEN_TINT],
        ),
        true,
    );
    assert!(
        painted
            .unsupported
            .contains(&pdf_model::Unsupported::SpotColourantsWithoutAPlane {
                colourants: "LogoGreen".to_owned()
            }),
        "{:?}",
        painted.unsupported
    );
    let unpainted = interpreted(
        file(
            "",
            &resources,
            "0 0 0 1 k 0 0 20 20 re f",
            &[LOGO_GREEN_TINT],
        ),
        true,
    );
    assert!(
        !unpainted.unsupported.iter().any(|item| matches!(
            item,
            pdf_model::Unsupported::SpotColourantsWithoutAPlane { .. }
        )),
        "{:?}",
        unpainted.unsupported
    );
}

/// The colourants of a page with [`MAX_SPOT_COLOURANTS`] inks named before LogoGreen, so that
/// LogoGreen has no plane, with `resources` beside them and the content drawing `content`.
fn past_the_planes(resources: &str, content: &str, extra: &[&str]) -> Vec<String> {
    let many = inks(MAX_SPOT_COLOURANTS);
    let mut objects = vec![LOGO_GREEN_TINT];
    objects.extend_from_slice(extra);
    separated(file(
        "",
        &format!(
            "/ColorSpace << /A [/DeviceN [{many}] /DeviceCMYK {TINT}] /LG {LOGO_GREEN} >> \
             {resources}"
        ),
        content,
        &objects,
    ))
    .without_a_plane()
    .iter()
    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
    .collect()
}

/// An image, a shading painted by `sh`, a path filled with a shading pattern and a stencil mask,
/// each in LogoGreen past the planes, name it as a path's fill does.
///
/// An image's colours are in its own Table 87 `/ColorSpace` and a shading's in its own Table 77
/// `/ColorSpace` — neither is the graphics state's — and §11.7.3's second bullet reverts a spot
/// colour with no plane in them as in any other mark: "The spot colour shall be converted to its
/// alternate colour space". A stencil "does not specify colours" (§8.9.6.2), so its colourant is the
/// fill colour's. ADR 8038.
#[test]
fn an_image_a_shading_and_a_stencil_past_the_planes_name_their_colourant() {
    let image = format!(
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace {LOGO_GREEN} /Length 1 >>\nstream\n@\nendstream"
    );
    let shading = format!(
        "<< /ShadingType 2 /ColorSpace {LOGO_GREEN} /Coords [0 0 20 0] /Extend [true true] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>"
    );
    let stencil = "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ImageMask true \
                   /Length 1 >>\nstream\n\0\nendstream";
    let cases: [(&str, &str, &str); 4] = [
        (
            "an image",
            "/XObject << /Im0 6 0 R >>",
            "20 0 0 20 0 0 cm /Im0 Do",
        ),
        ("sh", "/Shading << /Sh0 6 0 R >>", "/Sh0 sh"),
        (
            "a shading pattern",
            "/Pattern << /P0 << /PatternType 2 /Shading 6 0 R >> >>",
            "/Pattern cs /P0 scn 0 0 20 20 re f",
        ),
        (
            "a stencil",
            "/XObject << /Im0 6 0 R >>",
            "/LG cs 0.5 scn 20 0 0 20 0 0 cm /Im0 Do",
        ),
    ];
    for (what, resources, content) in cases {
        let object = match what {
            "an image" => image.as_str(),
            "a stencil" => stencil,
            _ => shading.as_str(),
        };
        assert_eq!(
            past_the_planes(resources, content, &[object]),
            ["LogoGreen"],
            "{what}"
        );
    }
    // And one that paints in a colourant with a plane names nothing.
    assert_eq!(
        past_the_planes(
            "/Shading << /Sh0 6 0 R >>",
            "/Sh0 sh",
            &[&shading.replace("/LogoGreen", "/Ink00")]
        ),
        [] as [String; 0]
    );
}

/// A page whose group composites in one or three components is separated into one process plane
/// in that space and the spot planes beside it, and LogoGreen passes through the page group —
/// §11.7.3: "A spot colour retains its own identity; it shall not be subject to conversion to or
/// from the colour space of the enclosing transparency group or page." So at 0.5 it is 0.5 on its
/// own plane and "an additive value of 1.0", white, on the process plane, in every such space
/// (ADR 1329).
#[test]
fn a_page_in_one_or_three_components_has_one_process_plane() {
    for page in [
        "/Group << /S /Transparency /CS /DeviceRGB >>",
        "/Group << /S /Transparency /CS /DeviceGray >>",
    ] {
        let separation = separated(logo_green(page, "/LG cs 0.5 scn 0 0 20 20 re f"));
        assert_eq!(
            separation.plane_count(),
            2,
            "one process plane and one spot plane: {page}"
        );
        assert!(separation.plane(Plane::Black).is_none(), "{page}");
        assert_colour(plane(&separation, Plane::Chromatic)[0], WHITE, page);
        assert_colour(plane(&separation, Plane::Spot(0))[0], [0.5, 1.0, 1.0], page);
    }
}

/// A `DeviceN` naming a process colourant beside a spot colourant reverts whole on a page whose
/// group is not the device's four components — §11.7.3: "If any other colour space has been
/// specified for the group, the Separation or DeviceN colour space shall be converted to its
/// alternate colour space" — and §8.6.6.5 reverts a `DeviceN` where "at least one colour
/// component (other than None ) is specified and is not available on the device". So the spot
/// plane carries no ink and the process plane the alternate's colour, and the two planes agree:
/// the spot component is not painted twice.
#[test]
fn a_devicen_naming_cyan_reverts_on_every_plane_of_an_rgb_page() {
    let separation = separated(file(
        "/Group << /S /Transparency /CS /DeviceRGB >>",
        &format!(
            "/ColorSpace << /LG {LOGO_GREEN} \
             /DN [/DeviceN [/Cyan /LogoGreen] /DeviceCMYK 6 0 R] >>"
        ),
        "/DN cs 1 1 scn 0 0 20 20 re f",
        &[LOGO_GREEN_TINT, TINT],
    ));
    assert_colour(
        plane(&separation, Plane::Spot(0))[0],
        WHITE,
        "no LogoGreen ink from a space that reverted",
    );
    let process = plane(&separation, Plane::Chromatic)[0];
    assert!(
        !close(process, WHITE),
        "the process plane carries the alternate's colour: {process:?}"
    );
}

/// The blend modes of one plane's top-level images, in drawing order.
fn image_blends(separation: &Separated, plane: Plane) -> Vec<BlendMode> {
    separation
        .plane(plane)
        .expect("the device has this plane")
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Image { blend, .. } => Some(*blend),
            _ => None,
        })
        .collect()
}

/// A one-sample image in `space`, as object 5.
fn image_in(space: &str) -> String {
    format!(
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace {space} /Length 1 >>\nstream\nz\nendstream"
    )
}

/// §8.6.7's overprint parameter governs "any painting operation", and an image marks the
/// colourants of its own colour space — "In a Separation or DeviceN colour space, the colourants
/// to be marked shall be specified explicitly" — so a `Separation` `Yellow` image under `op`
/// leaves the cyan beneath it, on a page naming no spot colourant, and a `DeviceCMYK` image under
/// the same state replaces every process colourant, because the nonzero overprint mode "shall
/// not, however, apply to the painting of images or shadings" (ADR 2737).
#[test]
fn an_image_overprints_by_its_own_colour_space() {
    let page = |space: &str| {
        separated(file(
            "",
            &format!(
                "/ColorSpace << /C [/Separation /Cyan /DeviceCMYK {TINT}] >> \
                 /XObject << /Im 5 0 R >> \
                 /ExtGState << /O << /OP true /op true /OPM 1 >> >>"
            ),
            "/O gs /C cs 1 scn 0 0 20 20 re f q 20 0 0 20 0 0 cm /Im Do Q",
            &[&image_in(space)],
        ))
    };
    let yellow = page(&format!("[/Separation /Yellow /DeviceCMYK {TINT}]"));
    let kept = |separation: &Separated, plane| -> Vec<[bool; 3]> {
        image_blends(separation, plane)
            .into_iter()
            .map(|blend| match blend {
                BlendMode::Overprint(overprint) => overprint.kept(),
                _ => [false; 3],
            })
            .collect()
    };
    assert_eq!(kept(&yellow, Plane::Chromatic), [[true, true, false]]);
    assert_eq!(kept(&yellow, Plane::Black), [[true; 3]]);
    let process = page("/DeviceCMYK");
    assert_eq!(
        image_blends(&process, Plane::Chromatic),
        [BlendMode::Normal],
        "a process image specifies every process colourant, zero or not"
    );
}

/// The same reading for `sh` (§8.7.4.2): an axial shading in a `Separation` `Yellow` space under
/// `op` marks the yellow colourant alone and leaves the cyan beneath it (ADR 2737).
#[test]
fn a_shading_overprints_by_its_own_colour_space() {
    let separation = separated(file(
        "",
        &format!(
            "/ColorSpace << /C [/Separation /Cyan /DeviceCMYK {TINT}] >> \
             /Shading << /Sh 5 0 R >> /ExtGState << /O << /OP true /op true >> >>"
        ),
        "/O gs /C cs 1 scn 0 0 20 20 re f /Sh sh",
        &[&format!(
            "<< /ShadingType 2 /ColorSpace [/Separation /Yellow /DeviceCMYK {TINT}] \
             /Coords [0 0 20 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] \
             /N 1 >> >>"
        )],
    ));
    assert_eq!(
        kept(&separation, Plane::Chromatic),
        [[false, true, true], [true, true, false]],
        "each mark replaces its own colourant and keeps the others"
    );
    assert_eq!(kept(&separation, Plane::Black), [[true; 3], [true; 3]]);
}

/// §11.7.4.3's second bullet on a page with a spot plane: "𝐶𝑠 for all colour components specified
/// in the current colour space, otherwise 𝐶𝑏" — a `DeviceCMYK` image specifies the process
/// colourants and not LogoGreen, so under `op` the LogoGreen beneath it is kept (ADR 2737).
#[test]
fn a_process_image_leaves_the_spot_plane_beneath_it() {
    let separation = separated(file(
        "",
        &format!(
            "/ColorSpace << /LG {LOGO_GREEN} >> /XObject << /Im 6 0 R >> \
             /ExtGState << /O << /OP true /op true >> >>"
        ),
        "/O gs /LG cs 1 scn 0 0 20 20 re f q 20 0 0 20 0 0 cm /Im Do Q",
        &[LOGO_GREEN_TINT, &image_in("/DeviceCMYK")],
    ));
    let blends = image_blends(&separation, Plane::Spot(0));
    assert!(
        matches!(blends.as_slice(), [BlendMode::Overprint(overprint)] if overprint.kept() == [true; 3]),
        "LogoGreen kept under the image: {blends:?}"
    );
    assert!(
        matches!(
            image_blends(&separation, Plane::Chromatic).as_slice(),
            [BlendMode::Overprint(overprint)] if overprint.kept() == [false; 3]
        ),
        "the process colourants replaced"
    );
}

/// A stencil mask marks the current non-stroking colour's colourants (§8.9.6.2) and is an image,
/// so §8.6.7's reading for images holds of it: a `DeviceCMYK` stencil under `op` specifies the
/// process colourants and keeps the LogoGreen beneath it (ADR 2737).
#[test]
fn a_stencil_mask_leaves_the_spot_plane_beneath_it() {
    let separation = separated(file(
        "",
        &format!(
            "/ColorSpace << /LG {LOGO_GREEN} >> /XObject << /Im 6 0 R >> \
             /ExtGState << /O << /OP true /op true >> >>"
        ),
        "/O gs /LG cs 1 scn 0 0 20 20 re f 0 0 1 0 k q 20 0 0 20 0 0 cm /Im Do Q",
        &[
            LOGO_GREEN_TINT,
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ImageMask true \
             /BitsPerComponent 1 /Length 1 >>\nstream\n\u{0}\nendstream",
        ],
    ));
    let blends = image_blends(&separation, Plane::Spot(0));
    assert!(
        matches!(blends.as_slice(), [BlendMode::Overprint(overprint)] if overprint.kept() == [true; 3]),
        "LogoGreen kept under the stencil: {blends:?}"
    );
}
