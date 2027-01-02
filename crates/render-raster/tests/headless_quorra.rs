//! The raster backend, verified headlessly against the CPU oracle.
//!
//! The same harness discipline as `render-gpu/tests/headless_gpu.rs`: both backends
//! consume the *same* `test_scenes` display list, so a difference cannot be blamed
//! on differing input — it is a backend defect. The thresholds are the measured
//! gates that suite established (an order of magnitude above observed noise, tight
//! enough that a missing shape cannot pass), reused unchanged so the two GPU
//! backends are held to one bar.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: an explanatory panic is the intended failure mode, and the \
              expects live in helpers the allow-expect-in-tests config cannot see"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{Rasterizer, TargetSpec};
use raster_compare::Comparison;
use render_cpu::CpuRasterizer;
use render_raster::QuorraRasterizer;

/// Pixel budget for a target; far above anything these tests request.
const GENEROUS: u64 = 1 << 30;

/// Broad-difference gate. Catches gamma, colour-space and inversion errors.
const MAX_MEAN_ERROR: f64 = 0.5;
/// Localised-difference gate. Catches missing or misplaced geometry.
const MAX_WORST_TILE_ERROR: f64 = 5.0;
/// At most this fraction of channels may differ noticeably.
const MAX_DIFFERING_FRACTION: f64 = 0.01;

/// Builds the raster backend, or explains why the whole suite should fail.
/// Deliberately does not skip (ADR 0004): CI installs a software Vulkan driver.
fn raster() -> QuorraRasterizer {
    gpu_lock_hook::install();
    match QuorraRasterizer::new_headless() {
        Ok(rasterizer) => rasterizer,
        Err(e) => panic!(
            "no adapter available for raster: {e}\n\
             Install a Vulkan driver (vulkan-radeon, or mesa-vulkan-drivers for a \
             software one). These tests do not skip, because a skipped suite \
             reports success while verifying nothing."
        ),
    }
}

fn compare(what: &str, list: &pdf_render::DisplayList) -> Comparison {
    compare_at(what, list, 1.0)
}

fn compare_at(what: &str, list: &pdf_render::DisplayList, scale: f32) -> Comparison {
    let target = TargetSpec::for_page(list, scale, GENEROUS).expect("target fits the budget");
    let cpu = CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the CPU oracle draws every fixture");
    let mut backend = raster();
    println!("adapter: {}", backend.adapter_description());
    let ours = backend
        .rasterize(list, target)
        .unwrap_or_else(|e| panic!("{what}: raster refused: {e}"));
    raster_compare::compare(&cpu, &ours).expect("same dimensions")
}

fn assert_within_tolerance(what: &str, c: Comparison) {
    assert_within(what, c, MAX_DIFFERING_FRACTION);
}

/// The same gate as the render-gpu suite, with only the boundary-heavy scenes
/// allowed a wider differing-channel fraction (that bound counts channels that
/// differ at all, so a scene that is mostly edge trips it on antialiasing alone).
fn assert_within(what: &str, c: Comparison, max_differing: f64) {
    assert!(
        c.mean_error < MAX_MEAN_ERROR,
        "{what}: mean error {:.4} exceeds {MAX_MEAN_ERROR}",
        c.mean_error
    );
    assert!(
        c.worst_tile_error < MAX_WORST_TILE_ERROR,
        "{what}: worst tile error {:.4} at {:?} exceeds {MAX_WORST_TILE_ERROR}",
        c.worst_tile_error,
        c.worst_tile_at
    );
    assert!(
        c.differing_fraction < max_differing,
        "{what}: {:.4}% of channels differ, exceeding {:.4}%",
        c.differing_fraction * 100.0,
        max_differing * 100.0
    );
}

#[test]
fn renders_without_a_window_or_display_server() {
    let list = test_scenes::basic();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("A4 target is valid");
    let raster = raster()
        .rasterize(&list, target)
        .expect("basic scene is supported");
    assert_eq!((raster.width, raster.height), (595, 842));
    assert_eq!(raster.data.len(), 595 * 842 * 4);
}

#[test]
fn cpu_and_quorra_agree_on_the_basic_scene() {
    assert_within_tolerance("basic", compare("basic", &test_scenes::basic()));
}

#[test]
fn cpu_and_quorra_agree_on_transparency_groups() {
    assert_within_tolerance(
        "transparency group",
        compare("transparency group", &test_scenes::transparency_group()),
    );
}

/// The third rasteriser tessellates §8.7.4.5.7's and §8.7.4.5.8's patches as the oracle does.
///
/// The patches travel to the backend and the backend derives the fineness (ADR 1217), so a
/// third backend is a third opportunity to derive it differently; `MeshRaster::build` is the one
/// implementation all three reach, and this is what says so of this one.
#[test]
fn cpu_and_quorra_agree_on_a_patch_mesh() {
    assert_within_tolerance(
        "patch mesh",
        compare("patch mesh", &test_scenes::patch_mesh()),
    );
}

#[test]
fn cpu_and_quorra_agree_on_knockout_groups() {
    assert_within_tolerance(
        "knockout group",
        compare("knockout group", &test_scenes::knockout_group()),
    );
}

/// §11.4.6's element whose shape is stated apart from its alpha, **drawn**.
///
/// Coverage-modulated source is precisely the assumption this element exists to contradict: it
/// reads the shape off the coverage. Writing `(1 − shape) × backdrop + object` needs
/// Porter-Duff Destination-Out and Plus inside a knockout group, which raster's ADRs 0032 and
/// 0033 provide (`doc/QUORRA_FEEDBACK.md` section 14.2 is the ask they answer), and this
/// backend states the two stages (ADR 0291).
///
/// # The pixel, not the tolerance
///
/// A tolerance says the two backends agree, not that they agree on the *clause*: the
/// coverage-modulated form agrees with the pair wherever an element is opaque, which is most
/// of any page. So one pixel is asserted against the arithmetic, where the two forms differ
/// most — inside the shaped element **and** inside the red rectangle it knocks out, with the
/// element at alpha ½ and its shape 1:
///
/// - Each element composites with the group's *initial* backdrop (§11.4.6), which for this
///   isolated group is transparent, and the accumulated result is weighted by `1 − shape`.
///   The shape here is 1, so the red is gone entirely and what is left is the object: blue
///   at alpha ½.
/// - The group is opaque and composites over the green page, so §11.3.6 gives
///   `½ × (0, 0, 255) + ½ × (0, 255, 0)` = **`(0, 127.5, 127.5)`**, and the red channel is
///   **0** exactly.
///
/// The two colour channels are a half level, which an eight-bit raster cannot hold: the
/// group's alpha is quantised to `128/255` on its way through the layer, so the deposit
/// rounds up and the backdrop it weights rounds down, and this asserts each channel within
/// one level of the arithmetic rather than pinning whichever neighbour this adapter happens
/// to produce. That is raster's stated unorm rounding — 0.77 of 255 in its ADR 0033 — and
/// pinning the byte would be pinning the rounding.
///
/// Drawing the element with `Compose::Src` instead would weight the backdrop by
/// `1 − shape × alpha` and leave half the red standing, which is 64 of 255 on the red
/// channel and is what this assertion is for.
#[test]
fn cpu_and_quorra_agree_on_a_knockout_element_that_states_its_shape() {
    let list = test_scenes::knockout_stated_shape();
    assert_within_tolerance(
        "knockout stated shape",
        compare("knockout stated shape", &list),
    );

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let ours = raster()
        .rasterize(&list, target)
        .expect("raster draws §11.4.6's two stages");
    // Page (200, 600): inside the shaped rectangle and inside the red one under it, well
    // away from every edge. The raster's rows run the other way (ADR 0064).
    let at = (((842 - 600) * ours.width + 200) * 4) as usize;
    let pixel = &ours.data[at..at + 4];
    assert_eq!(
        (pixel[0], pixel[3]),
        (0, 255),
        "the element's shape knocked the red out whole: {pixel:?}"
    );
    for (channel, component) in [("green", pixel[1]), ("blue", pixel[2])] {
        assert!(
            component.abs_diff(128) <= 1,
            "{channel} is {component}, and ½ × 255 rounds to 127 or 128"
        );
    }
}

/// The two constraints raster states on §11.4.6's staged pair, held against the vocabulary
/// itself.
///
/// Asserted directly against the builder with no display list in the way, because they are the
/// two things [`render_raster`]'s translation relies on being refused rather than approximated,
/// so that the test fails the day either restriction is lifted:
///
/// - **a staged mark or group may not also carry a blend mode.** §11.3.5 composites such a
///   mark through an implicit one-element group, which is the step the pair replaces.
/// - **a staged group must be isolated.** §11.4.4 seeds a non-isolated group's buffer with
///   its own backdrop, so the alpha the erase half reads as a shape would carry the
///   backdrop's too.
///
/// The first is why `pdf_model`'s shape half drops the blend mode, and the second is why a
/// staged half is emitted as an isolated group. A page that broke either would be drawn
/// wrongly rather than refused if these ever became silent, which is what makes them worth a
/// test in this tree as well as in raster's.
#[test]
fn quorra_states_what_it_will_not_stage() {
    let staged = |blend, isolated| raster_scene::GroupSpec {
        alpha: 1.0,
        blend,
        clip: None,
        knockout: false,
        mask: None,
        compose: raster_scene::Compose::DestOut,
        alpha_is_shape: false,
        isolated,
    };
    let refusal = raster_scene::SceneBuilder::new()
        .group(staged(raster_scene::BlendMode::Multiply, true), |_| Ok(()))
        .expect_err("a blend mode composites the group by §11.3.5");
    assert!(
        matches!(
            refusal,
            raster_scene::SceneError::GroupComposeUnsupported {
                reason: raster_scene::GroupComposeReason::BlendNotNormal,
                ..
            }
        ),
        "the vocabulary names what it will not take and why: {refusal:?}"
    );

    let refusal = raster_scene::SceneBuilder::new()
        .group(staged(raster_scene::BlendMode::Normal, false), |_| Ok(()))
        .expect_err("§11.4.4's backdrop would arrive inside the shape");
    assert!(
        matches!(
            refusal,
            raster_scene::SceneError::GroupComposeUnsupported {
                reason: raster_scene::GroupComposeReason::NonIsolated,
                ..
            }
        ),
        "the vocabulary names what it will not take and why: {refusal:?}"
    );
}

/// §11.4.4's non-isolated group, drawn — the two backends agree on the *other* initial
/// backdrop.
///
/// `GroupSpec` carries Table 145's `/I` (raster's ADR 0019,
/// `doc/QUORRA_NON_ISOLATED_GROUPS.md`; ADR 0274), so the group's buffer can begin as a copy
/// of what is under it and the composite back is the interpolation ADR 0237 derived —
/// `result = (1 − w) × B + w × E(B)`. Two independent transcriptions of the clause, one per
/// backend, and this scene is where they meet: the element blends `Multiply` against a green
/// page, which is the only thing §11.4.4's NOTE 2 says the two kinds of group differ about.
///
/// The same group under a blend mode of its own is
/// `cpu_and_quorra_agree_on_a_non_isolated_group_that_blends` below.
///
/// # The pixel, not the tolerance
///
/// A tolerance says the two backends agree; it does not say they agree on the *clause*, and
/// two backends that both substitute §11.4.5's transparent backdrop agree with each other.
/// So the colour inside the group is asserted against the arithmetic. Opaque green page,
/// opaque blue element under `Multiply`, group alpha ½:
///
/// - non-isolated, which is this scene — the element composites onto the backdrop, so
///   §11.3.5.2's Table 134 gives Multiply as `B(cb, cs) = cb × cs`, here
///   `(0,1,0) × (0,0,1) = (0,0,0)`, and `result = (1 − ½) × green + ½ × black` is
///   **`(0, 128, 0)`**;
/// - isolated, the picture this used to be refused rather than draw — the element blends
///   against §11.4.5's transparent initial backdrop, and §11.3.6 says what that does to a
///   blend mode: "[a]n alpha value of αs = 0.0 or αb = 0.0 results in no blend mode effect".
///   The blue survives whole and the composite is `(0, 128, 128)`.
///
/// A byte on one channel apart, and it is the whole of §11.4.4.
#[test]
fn cpu_and_quorra_agree_on_a_non_isolated_group() {
    let list = test_scenes::non_isolated_group();
    assert_within_tolerance("non-isolated group", compare("non-isolated group", &list));

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let ours = raster()
        .rasterize(&list, target)
        .expect("raster draws a non-isolated group whose composite is Normal");
    // (300, 400) is inside the group's rectangle, well away from every edge.
    let at = ((400 * ours.width + 300) * 4) as usize;
    assert_eq!(
        &ours.data[at..at + 4],
        &[0, 128, 0, 255],
        "the element blended against the page, not against transparency"
    );
}

/// A non-isolated group whose *own* blend is not Normal, drawn — and the two backends meet on
/// it (ADR 1307).
///
/// The cancellation ADR 0237 derives is the composite back under **Normal**; under any other
/// blend the group's own colour is needed as §11.4.4's Result step states it, and with it
/// Table 140's group alpha, which raster keeps as NOTE 4's second set of accumulators ("For
/// shape and alpha, backdrop removal can be accomplished by maintaining two sets of variables
/// to hold the accumulated values."). `pdf-model` builds this group for §11.7.4.3's last
/// paragraph; the display list is built here by hand so the arithmetic is the fixture's own.
///
/// # The pixel, from the clause
///
/// Opaque green page, opaque blue element under `Multiply`, group alpha ½, group blend `Hue`:
///
/// - the element composites onto the page, `B(cb, cs) = cb × cs = (0, 0, 0)`, so `Cn` is black
///   with `αg = 1`, and the Result step's `(α0/αgn − α0)` is zero: the group's colour is black;
/// - §11.3.5.3's `Hue` is `SetLum(SetSat(Cs, Sat(Cb)), Lum(Cb))`, and `SetSat` of black is
///   black, so `B = SetLum(0, 0.59) = (0.59, 0.59, 0.59)`;
/// - §11.3.6 with `αs = ½` and `αb = 1` is `½ × green + ½ × B` = **`(75, 203, 75)`**.
///
/// ADR 0237's interpolation would give `(0, 128, 0)` here, and the isolated group — whose
/// element keeps its blue — about `(69, 196, 128)`, so the pixel names the construction.
#[test]
fn cpu_and_quorra_agree_on_a_non_isolated_group_that_blends() {
    let list = a_non_isolated_group_composited_with(pdf_render::BlendMode::Hue);
    assert_within_tolerance(
        "non-isolated group under Hue",
        compare("non-isolated group under Hue", &list),
    );

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let ours = raster()
        .rasterize(&list, target)
        .expect("raster draws a non-isolated group under a blend mode of its own");
    // (300, 400) is inside the group's rectangle, well away from every edge.
    let at = ((400 * ours.width + 300) * 4) as usize;
    let want = [75_u8, 203, 75, 255];
    for (ch, (&got, &want)) in ours.data[at..at + 4].iter().zip(&want).enumerate() {
        assert!(
            got.abs_diff(want) <= 2,
            "channel {ch}: {got} against §11.4.4 then §11.3.6's {want}"
        );
    }
}

/// §11.4.6's non-isolated knockout group is refused **by name** on this backend.
///
/// Each element composites with the group's *initial* backdrop — the group's own, since
/// the group is non-isolated — which needs that backdrop retained beside the accumulation
/// and a scratch per element. `GroupSpec` carries both of Table 145's flags, but raster's
/// staged `DestOut`/`Plus` pair is written on the transparent start §11.4.5 gives (its
/// ADRs 0025, 0032), and a scene states no per-element backdrop; passing the flags through
/// would substitute one backdrop for the other in silence, so this backend refuses before
/// building the spec. The frame goes to the CPU backend, whose `group_constructions.rs`
/// pins the pixels.
#[test]
fn quorra_refuses_a_knockout_group_on_its_own_backdrop() {
    let list = test_scenes::knockout_group_on_its_own_backdrop();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let refusal = raster()
        .rasterize(&list, target)
        .expect_err("a scene cannot retain the initial backdrop beside the accumulation")
        .to_string();
    assert!(
        refusal.contains("§11.4.6") && refusal.contains("initial backdrop"),
        "the refusal names the clause and what it needs: {refusal}"
    );
}

// A group in a blending colour space of its own is drawn, not refused: `own_space_groups.rs`
// holds it to the clause's closed form (ADR 1471).

/// One non-isolated group over a page, composited under `blend` — the geometry of
/// [`test_scenes::non_isolated_group`] with the group's own blend mode made a parameter.
fn a_non_isolated_group_composited_with(blend: pdf_render::BlendMode) -> pdf_render::DisplayList {
    use std::sync::Arc;

    use pdf_render::{BlendMode, Command, DisplayList, FillRule, Paint, Transform};
    use test_scenes::{A4, BLUE, GREEN, rect};

    let mut list = DisplayList::new(A4);
    list.push(Command::Fill {
        path: Arc::new(rect(40.0, 100.0, 555.0, 750.0)),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(GREEN),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list.push(Command::Group {
        commands: vec![Command::Fill {
            path: Arc::new(rect(100.0, 200.0, 450.0, 600.0)),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(BLUE),
            clip: None,
            mask: None,
            blend: BlendMode::Multiply,
        }],
        alpha: 0.5,
        clip: None,
        mask: None,
        blend,
        isolated: false,
        knockout: false,
        // One opaque fill, so §11.3.7.1's opacity is 1.0 and the group's alpha is its shape.
        // It changes no pixel here: the group states no clip for §8.5.4 to intersect with.
        alpha_is_shape: true,
        blending: None,
    });
    list
}

/// §11.4.7's page in a four-component blending colour space, drawn — two rasters of one page
/// against one device.
///
/// > All page-level compositing shall be done in the default blending colour space of the
/// > page, and the entire result shall then, if the colour spaces are not equivalent, be
/// > converted to the native colour space of the output device before being composited with
/// > the context-dependent backdrop.
///
/// §11.3.4 applies the compositing formula per component, so four components are three plus
/// one and the page is drawn twice with a different three loaded: two `Target::Readback`
/// renders against one device, which `doc/QUORRA_FEEDBACK.md` section 17 confirmed are possible
/// (ADR 0275).
///
/// # The pixels, not the tolerance
///
/// A tolerance says the two backends agree; it does not say they agree with the clause, and
/// two backends could agree by both drawing the chromatic half alone. So two pixels are
/// asserted, and [`test_scenes::four_component_page`] says what each is for:
///
/// - **half of registration black over paper** is ½ of each of the four inks per component,
///   which the cube interpolates to (76, 66, 64) — against the (128, 128, 128) that averaging
///   the two *converted* colours gives, 51 of 255 away;
/// - **the black component alone** is white in the chromatic raster, so (35, 31, 32) is only
///   reachable if the second render happened;
/// - **§11.3.5.3's `Hue` over four components** is (12, 88, 90), whose K is the *backdrop's*
///   and whose chromatic half is the clause's own `SetLum(SetSat(…))`. It is the third
///   because the black raster is neutral and the clause's four functions return the K rule on
///   a neutral pair — an identity this backend's shader has to have as much as the oracle's
///   arithmetic does, and this is where it is asked (ADR 0277).
///
/// `render-cpu`'s `four_component_page.rs` derives all three from the clause; this asserts the
/// same three on the graphics device.
#[test]
fn cpu_and_quorra_agree_on_a_four_component_page() {
    let list = test_scenes::four_component_page();
    assert_within_tolerance("four-component page", compare("four-component page", &list));

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let ours = raster()
        .rasterize(&list, target)
        .expect("raster draws a page whose blending space has four components");
    let at = |x: u32, y: u32| {
        let index = ((y * ours.width + x) * 4) as usize;
        let p = &ours.data[index..index + 4];
        [p[0], p[1], p[2], p[3]]
    };
    let close = |got: [u8; 4], want: [u8; 4]| {
        got.iter()
            .zip(want)
            .all(|(&g, w)| i32::from(g).abs_diff(i32::from(w)) <= 1)
    };
    let composited = at(190, 242);
    assert!(
        close(composited, [76, 66, 64, 255]),
        "half registration black over paper composites in ink: {composited:?}"
    );
    let black = at(430, 242);
    assert!(
        close(black, [35, 31, 32, 255]),
        "the fourth component was drawn: {black:?}"
    );
    let blended = at(430, 562);
    assert!(
        close(blended, [12, 88, 90, 255]),
        "§11.3.5.3's Hue over four components, with the backdrop's black: {blended:?}"
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "requires the gates or release profile: tiny-skia uses wrapping SIMD arithmetic"
)]
fn cpu_and_quorra_agree_on_all_sixteen_blend_modes() {
    // Release only, for the reason `cpu_and_gpu_agree_on_every_blend_mode` records:
    // `tiny-skia`'s u16 SIMD lanes wrap on purpose, so debug overflow checks fire
    // *inside the oracle* on modes that are perfectly correct in release.
    assert_within_tolerance(
        "blend modes",
        compare("blend modes", &test_scenes::blend_modes()),
    );
}

#[test]
fn cpu_and_quorra_agree_on_soft_masks() {
    assert_within_tolerance("soft mask", compare("soft mask", &test_scenes::soft_mask()));
}

#[test]
fn cpu_and_quorra_agree_on_diagonal_strokes() {
    // A diagonal stroke is almost entirely boundary, so the channel count runs on
    // antialiasing differences; the two structural gates stay at the shared bar.
    assert_within(
        "diagonal stroke",
        compare("diagonal stroke", &test_scenes::diagonal_stroke()),
        0.06,
    );
}

/// §8.7.4.5.4's cone, the one radial where the clause and a gradient disagree.
///
/// `test_scenes::radial_cone` has the geometry. raster has its own radial primitive, and it is
/// a two-point conical like everybody else's, so this scene is the one that would catch the
/// third backend keeping it: all three upload `pdf_render::RadialRaster`'s bytes instead —
/// raster through its mesh paint, which is exactly "an RGBA raster already at device
/// resolution, placed at (left, top)".
#[test]
fn cpu_and_quorra_agree_on_a_radial_cone() {
    assert_within_tolerance(
        "radial cone",
        compare("radial cone", &test_scenes::radial_cone()),
    );
}

/// A page of `side` units covered by a radial blend from black to white between two circles, each
/// `(x, y, radius)`, extended both ways; `units` device units to one of the shading's.
fn black_to_white(
    side: f32,
    start: (f32, f32, f32),
    end: (f32, f32, f32),
    units: f32,
) -> pdf_render::DisplayList {
    let mut list = pdf_render::DisplayList::new(pdf_render::Size::new(side, side));
    let mut path = pdf_render::Path::new();
    path.push(pdf_render::PathCommand::MoveTo(pdf_render::Point::new(
        0.0, 0.0,
    )));
    path.push(pdf_render::PathCommand::LineTo(pdf_render::Point::new(
        side, 0.0,
    )));
    path.push(pdf_render::PathCommand::LineTo(pdf_render::Point::new(
        side, side,
    )));
    path.push(pdf_render::PathCommand::LineTo(pdf_render::Point::new(
        0.0, side,
    )));
    path.push(pdf_render::PathCommand::Close);
    list.push(pdf_render::Command::Fill {
        path: Arc::new(path),
        transform: pdf_render::Transform::IDENTITY,
        fill_rule: pdf_render::FillRule::NonZero,
        paint: pdf_render::Paint::Shading(Arc::new(pdf_render::Shading {
            background: None,
            anti_alias: false,
            kind: Arc::new(pdf_render::ShadingKind::Radial {
                start: pdf_render::Point::new(start.0, start.1),
                start_radius: start.2,
                end: pdf_render::Point::new(end.0, end.1),
                end_radius: end.2,
                ramp: pdf_render::Ramp::sample(|t| pdf_render::Color::rgb(t, t, t)),
                extend: (true, true),
            }),
            transform: pdf_render::Transform::scale(units, units),
        })),
        clip: None,
        mask: None,
        blend: pdf_render::BlendMode::Normal,
    });
    list
}

/// §8.7.4.5.4's blend between circles that touch from inside, on the device and on the processor.
///
/// One root of the circle through a point has then gone to infinity and the other is a small
/// difference unless it is taken the stable way (ADR 9947). The levels are the clause's: with both
/// centres on a horizontal line the blend circle of parameter `s` crosses it at the point all of them
/// share and at one other, which moves linearly with `s`. The second and third pairs are written with
/// two decimals whose rounding to `f32` leaves the circles a little apart and a little nested.
#[test]
fn a_blend_between_touching_circles_is_smooth_on_the_device() {
    for (start, end) in [
        ((300.1, 300.0, 100.3), (400.4, 300.0, 0.0)),
        ((378.68, 300.0, 0.06), (443.22, 300.0, 64.6)),
        ((400.4, 300.0, 0.0), (300.1, 300.0, 100.3)),
    ] {
        let list = black_to_white(600.0, start, end, 1.0);
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("a small page");
        let on_the_device = raster().rasterize(&list, target).expect("it is drawn");
        let on_the_processor = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("it is drawn");
        // Away from the shared point, which every circle passes through.
        let towards = if (end.0 - start.0) * (end.2 - start.2) > 0.0 {
            1.0
        } else {
            -1.0
        };
        for s in [0.10_f32, 0.25, 0.40, 0.60, 0.75, 0.90] {
            let centre = start.0 + s * (end.0 - start.0);
            let radius = start.2 + s * (end.2 - start.2);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a pixel of a page of six hundred"
            )]
            let x = (centre + towards * radius).floor() as usize;
            let expected = s * 255.0;
            let level = |raster: &pdf_render::Raster| {
                f32::from(raster.data[(300 * raster.width as usize + x) * 4])
            };
            let (device, processor) = (level(&on_the_device), level(&on_the_processor));
            // A pixel is at most a hundredth of the narrowest blend, under three levels.
            assert!(
                (device - expected).abs() <= 5.0 && (processor - expected).abs() <= 5.0,
                "{start:?} to {end:?} at {s}, x = {x}: {expected} stated, {device} on the device, \
                 {processor} on the processor"
            );
        }
        assert_within_tolerance("touching circles", compare("touching circles", &list));
    }
}

/// A radial shading stated in units far below one is the same blend under its matrix as one stated
/// in the page's own (§8.7.4.5.4 states the circles in the shading's space, whatever its scale).
#[test]
fn a_radial_blend_in_small_units_is_painted_on_the_device() {
    let small = black_to_white(
        200.0,
        (0.001, 0.001, 0.0),
        (0.001, 0.001, 0.000_8),
        100_000.0,
    );
    assert_within_tolerance("small units", compare("small units", &small));
    let target = TargetSpec::for_page(&small, 1.0, GENEROUS).expect("a small page");
    let drawn = raster().rasterize(&small, target).expect("it is drawn");
    // Forty units from the centre is half the way to the circle of eighty.
    let level = drawn.data[(100 * 200 + 140) * 4];
    assert!(level.abs_diff(128) <= 4, "{level}");
    assert_eq!(
        drawn.data[(100 * 200 + 140) * 4 + 3],
        255,
        "the page is covered"
    );
}

/// §8.7.4.5.2's sampled shading, resolved at the device grid by two constructions.
///
/// `test_scenes::sampled_shading` has the geometry: a function with detail a fixed grid
/// loses, filled through a shape ending in a diagonal edge. The two backends build the
/// draw differently — the CPU stretches the grid as a padded `tiny-skia` pattern, raster
/// uploads it as an image clipped to the path — so this is trap 2's scene at both the
/// magnitude and the fractional coverage where those constructions can part. What holds
/// them together is `Shading::sampled_at`: one derivation of the grid, in `pdf-render`,
/// which is the only reason a comparison here is evidence about the drawing rather than
/// about two resolutions.
///
/// At two scales, because the grid is the device's: a backend resolving at a frozen grid
/// draws the same wrong picture at every zoom, and the 4× run is where it parts from one
/// that re-resolves — the exact values are pinned against the closed form in
/// `render-cpu/tests/all/sampled_shading.rs`, so what this adds is the second construction.
#[test]
fn cpu_and_quorra_agree_on_a_sampled_shading() {
    let list = test_scenes::sampled_shading();
    // Edge-heavy at the diagonal, so the boundary scenes' wider differing-channel bound.
    assert_within("sampled shading", compare("sampled shading", &list), 0.06);
    assert_within(
        "sampled shading at 4x",
        compare_at("sampled shading at 4x", &list, 4.0),
        0.06,
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/Background`, on all four shading kinds at once.
///
/// `test_scenes::shading_background` has the geometry and why the four are in one scene. What
/// makes it worth a cross-backend gate rather than a `render-cpu` fixture is §11.6.7: the wash
/// goes *inside* the pattern's implicit transparency group, so it and the shading are one
/// painting operation with one coverage and one alpha — which means the only way all three
/// backends can agree about it is by drawing one `pdf_render::ShadingRaster`. A backend that
/// kept its own gradient and added the wash some other way would part here, and the radial
/// quadrant is nested circles precisely so that keeping the gradient is a *possible* mistake.
///
/// At two scales, because the raster is the device's: the shading is evaluated at each device
/// pixel's centre, so a backend resolving it anywhere else draws the same picture at 1× and a
/// different one at 4×.
#[test]
fn cpu_and_quorra_agree_on_a_shadings_background() {
    let list = test_scenes::shading_background();
    assert_within(
        "shading background",
        compare("shading background", &list),
        0.06,
    );
    assert_within(
        "shading background at 4x",
        compare_at("shading background at 4x", &list, 4.0),
        0.06,
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias` (ADR 3024): a step through a pixel's centre is
/// grey on this device where the shading asks for the filter, and the filtered page agrees with
/// the oracle. Drawing a filtered shading with raster's own gradient or mesh paint — ignoring the
/// flag — leaves the step's pixel black or white and fails.
#[test]
fn quorra_filters_a_shading_that_asks_for_anti_aliasing() {
    let mut backend = raster();
    for anti_alias in [true, false] {
        let list = test_scenes::shading_anti_alias(anti_alias);
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
        let ours = backend.rasterize(&list, target).expect("draws");
        let red = |(column, row): (u32, u32)| {
            ours.data[((row as usize) * (ours.width as usize) + column as usize) * 4]
        };
        for [edge, black, white] in test_scenes::ANTI_ALIAS_EDGES {
            let value = red(edge);
            // Unfiltered, the step's pixel is this device's own gradient, whose table of stops
            // may round a step through a pixel centre either way; only the filter is asserted.
            if anti_alias {
                assert!(
                    (96..=160).contains(&value),
                    "{edge:?} straddles the step and is filtered: {value}"
                );
            }
            assert!(
                red(black) <= 2 && red(white) >= 253,
                "{black:?} and {white:?}"
            );
        }
    }
    assert_within(
        "shading anti-alias",
        compare("shading anti-alias", &test_scenes::shading_anti_alias(true)),
        0.06,
    );
}

/// The same filter where the shadings paint strokes, which §8.7.4.1 lets a shading pattern paint as
/// it paints fills (ADR 3074): the step's pixel inside each stroke is grey on this device, and the
/// stroked page agrees with the oracle. Stroking a flagged shading with raster's own gradient or
/// mesh paint leaves the step's pixel black or white and fails.
#[test]
fn quorra_filters_a_stroke_whose_shading_asks_for_anti_aliasing() {
    let mut backend = raster();
    let list = test_scenes::shading_anti_alias_stroked(true);
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let ours = backend.rasterize(&list, target).expect("draws");
    let red = |(column, row): (u32, u32)| {
        ours.data[((row as usize) * (ours.width as usize) + column as usize) * 4]
    };
    for [edge, black, white] in test_scenes::ANTI_ALIAS_EDGES {
        let value = red(edge);
        assert!(
            (96..=160).contains(&value),
            "{edge:?} straddles the step inside the stroke and is filtered: {value}"
        );
        assert!(
            red(black) <= 2 && red(white) >= 253,
            "{black:?} and {white:?}"
        );
    }
    assert_within(
        "stroked shading anti-alias",
        compare("stroked shading anti-alias", &list),
        0.06,
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/Background` where the shadings paint strokes (ADR 3094): the
/// wash fills "the area to be painted", which for `S` is the stroke's outline, so each stroke's ends
/// beside its shading are the wash on this device and the stroked page agrees with the oracle.
#[test]
fn quorra_washes_a_stroke_whose_shading_states_a_background() {
    let list = test_scenes::shading_background_stroked();
    let mut backend = raster();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let ours = backend.rasterize(&list, target).expect("draws");
    // Left of the axial band and of the mesh, outside the radial's disc and the sampled domain.
    for (column, middle) in [(15_u32, 0), (110, 0), (15, 1), (110, 1)] {
        let row = test_scenes::BACKGROUND_STROKES[middle];
        let at = ((row as usize) * (ours.width as usize) + column as usize) * 4;
        assert_eq!(
            ours.data[at..at + 3],
            test_scenes::WASH_RGB8,
            "({column}, {row})"
        );
    }
    assert_within(
        "stroked shading background",
        compare("stroked shading background", &list),
        0.06,
    );
    assert_within(
        "stroked shading background at 4x",
        compare_at("stroked shading background at 4x", &list, 4.0),
        0.06,
    );
}

/// A stroke of a mesh that does not ask for the filter (ADR 3095): this device strokes it with the
/// mesh's raster, and the oracle now draws it too, so the two agree where the oracle refused.
#[test]
fn cpu_and_quorra_agree_on_an_unfiltered_mesh_stroke() {
    assert_within(
        "unfiltered stroked shadings",
        compare(
            "unfiltered stroked shadings",
            &test_scenes::shading_anti_alias_stroked(false),
        ),
        0.06,
    );
}

#[test]
fn cpu_and_quorra_agree_on_curves() {
    // As with strokes: curves are boundary-dominated fixtures.
    assert_within("curves", compare("curves", &test_scenes::curves()), 0.06);
}

#[test]
fn cpu_and_quorra_agree_on_unaligned_full_bleed() {
    assert_within_tolerance(
        "unaligned full bleed",
        compare("unaligned full bleed", &test_scenes::unaligned_full_bleed()),
    );
}

/// The determinism half of the contract (`RENDER_LIBRARY.md` section 4.6): the same
/// list at the same target renders byte-identically on the same adapter.
#[test]
fn quorra_frames_are_deterministic() {
    let list = test_scenes::blend_modes();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let mut backend = raster();
    let first = backend.rasterize(&list, target).expect("draws");
    let second = backend.rasterize(&list, target).expect("draws");
    assert_eq!(first, second, "same adapter, same list, same bytes");
}

/// A one-page document whose whole content is a §8.7.4.5.2 type 1 shading, as bytes.
///
/// `program` is the type 4 source, `space` the shading's colour space and `range` its
/// `/Range` — the three things ADR 0376's conditions turn on. The matrix carries the unit
/// domain across the whole 200-unit page, so every device pixel is inside the domain and the
/// two paths are compared everywhere rather than at a swatch.
fn function_shading_pdf(program: &str, space: &str, range: &str) -> Vec<u8> {
    let function = format!(
        "<< /FunctionType 4 /Domain [0 1 0 1] /Range [{range}] /Length {} >>\nstream\n{program}\nendstream",
        program.len()
    );
    let objects: [String; 6] = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
          /Resources << /Shading << /Sh0 5 0 R >> >> >>"
            .to_owned(),
        "<< /Length 8 >>\nstream\n/Sh0 sh\nendstream".to_owned(),
        format!(
            "<< /ShadingType 1 /ColorSpace {space} /Domain [0 1 0 1] \
             /Matrix [200 0 0 200 0 0] /Function 6 0 R >>"
        ),
        function,
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    for offset in &offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    bytes
}

/// The display list of `bytes`'s first page.
fn first_page(bytes: Vec<u8>) -> pdf_render::DisplayList {
    let document = pdf_syntax::Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    pdf_model::content::interpret(&document, &page).display_list
}

/// Whether any fill of `list` paints with a shading the device could evaluate.
fn carries_a_program(list: &pdf_render::DisplayList) -> bool {
    list.commands().iter().any(|command| {
        matches!(
            command,
            pdf_render::Command::Fill {
                paint: pdf_render::Paint::Shading(shading),
                ..
            } if shading.device_program().is_some()
        )
    })
}

/// ADR 0376: the device evaluates §8.7.4.5.2's program, and draws what the grid draws.
///
/// **This is trap 2's scene for the new construction**, and it is the only one there can be:
/// the two paths are not two ways of drawing one raster but two *evaluations of one
/// mathematics* — the processor's `f32`, and a generated WGSL shader whose licence to
/// reassociate and fuse (WGSL 15.7.5) is what made raster withdraw an exactness claim over it. So the
/// comparison is the whole point rather than a formality.
///
/// The program is `{ pop 0.5 lt { 1 0 0 } { 0 0 1 } ifelse }` — the discontinuity §8.7.4.5.2
/// licenses by name, red below the step and blue at and above it, across 200 device pixels.
/// It is chosen for what it *is not*: the comparison reads the shading's own input, which
/// carries no inexact operator's value, so raster's `Agreement::Bounded` holds and the
/// difference between the two evaluations stays a difference of colour. A program whose `div`
/// reaches its `truncate` — which is both of this project's own witnesses — is refused at the
/// upload and takes the test below.
#[test]
fn cpu_and_quorra_agree_on_a_device_evaluated_function_shading() {
    let list = first_page(function_shading_pdf(
        "{ pop 0.5 lt { 1 0 0 } { 0 0 1 } ifelse }",
        "/DeviceRGB",
        "0 1 0 1 0 1",
    ));
    assert!(
        carries_a_program(&list),
        "the display list must carry the program, or this compares one path with itself"
    );
    // One vertical step across the page, so the channels that differ are the column the step
    // falls in — the same allowance every other boundary-dominated scene here takes.
    assert_within(
        "device-evaluated function shading",
        compare("device-evaluated function shading", &list),
        0.06,
    );
    assert_within(
        "device-evaluated function shading at 4x",
        compare_at("device-evaluated function shading at 4x", &list, 4.0),
        0.06,
    );
}

/// The witness page whose program the device used to refuse, drawn on both paths.
///
/// `doc/corpora-own/pi_seven_segment.pdf` computes π by the BBP series and draws its first four
/// digits on a seven-segment display. The `div` in that series reaches the `truncate` that turns
/// the sum into digits, which raster's `Agreement::Unbounded` refuses, so evaluated at run time
/// the page would be drawn from the grid, one processor evaluation per device pixel. Every
/// operand of every one of those operators is a *literal*: the series is a constant, and
/// `pdf_model::function::fold_constants` computes it once at compile time. ADR 0406.
///
/// **What this asserts is the pair, because either half alone would be worth little.** That the
/// device takes the program is the whole performance claim; that the two rasters agree is what
/// says the digits are still π's. A page of digits is exactly where a difference of *branch*
/// rather than of colour would show, which is why this is a real document and not a fixture.
#[test]
fn cpu_and_quorra_agree_on_the_witness_pages_folded_program() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/corpora-own/pi_seven_segment.pdf");
    let bytes = std::fs::read(&path).expect("the witness is in the repository");
    let document = pdf_syntax::Document::open(bytes).expect("opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("has a page");
    let list = pdf_model::content::interpret(&document, &page).display_list;
    assert!(
        carries_a_program(&list),
        "this tree offers the program; the assertion below is that the device now takes it"
    );

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let mut ours = raster();
    let drawn = ours
        .rasterize(&list, target)
        .expect("raster draws the page");
    let paints = ours.last_function_paints();
    assert_eq!(
        paints.refusals(),
        &[] as &[String],
        "the folded program carries no operator WGSL 15.7.4.1 gives an error budget"
    );
    assert_eq!(paints.evaluated(), 1, "the device evaluated the shading");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the CPU oracle draws every fixture");
    let comparison = raster_compare::compare(&cpu, &drawn).expect("same dimensions");
    // Seven-segment digits are all edge, so the differing-channel fraction is the boundary
    // allowance every other step-function scene here takes.
    assert_within("the witness page's folded program", comparison, 0.06);
}

/// A program the device will not bound is refused **by name**, and the page still draws.
///
/// This is the fallback ADR 0376 rests on, asserted rather than assumed: `2 div` is inexact
/// under WGSL 15.7.4.1 and `truncate` turns a last-bit difference into a whole unit, so
/// raster's `Agreement::Unbounded` refuses the program at the upload — while a scene still
/// exists to fall back inside — and the grid `pdf_render::Shading::sampled_at` produces draws
/// the page. Both halves are checked: the ground is carried out by name, and the picture is
/// the oracle's.
#[test]
fn quorra_names_the_program_it_will_not_bound_and_draws_the_grid() {
    // x/2, truncated to 0 or 1, chooses the colour: an inexact operator into an amplifier.
    let list = first_page(function_shading_pdf(
        "{ pop 2 div truncate 0 eq { 1 0 0 } { 0 0 1 } ifelse }",
        "/DeviceRGB",
        "0 1 0 1 0 1",
    ));
    assert!(
        carries_a_program(&list),
        "this tree offers the program; it is the device that declines it"
    );
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("target fits the budget");
    let mut ours = raster();
    let drawn = ours
        .rasterize(&list, target)
        .expect("a refused program falls back to the grid rather than refusing the frame");
    let paints = ours.last_function_paints();
    assert_eq!(
        paints.evaluated(),
        0,
        "no shading of this page may reach the device's evaluator"
    );
    let ground = paints
        .refusals()
        .first()
        .expect("the refusal is reported by name, never silently");
    assert!(
        ground.contains("div") && ground.contains("truncate"),
        "the ground names the composition it refused, not merely that it refused: {ground}"
    );
    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the CPU oracle draws every fixture");
    let comparison = raster_compare::compare(&cpu, &drawn).expect("same dimensions");
    assert_within("refused function shading", comparison, 0.06);
}

/// ISO 32000-2 §7.10.5.3's run-time errors on the device route: a program some input makes fault
/// is never handed to the device, and the grid the processor draws instead is what says the fault.
///
/// > It shall be an error for the number of remaining operands to differ from the number of
/// > output variables specified by Range or for any of them to be objects other than numbers.
///
/// The program leaves two outputs for x above 0.5 and three at or below it, which the parser's
/// walk cannot refuse (it holds on half the domain) and `Function::may_fault` cannot clear, so
/// `device_program` offers nothing, the device evaluates no program, and the page is the oracle's
/// picture. The corner the interpreter samples for opacity is x = 0, where the program conforms, so
/// the interpretation says nothing; asked after quorra drew, as a host asks it (ADR 2946), it says
/// the fault, which a shader evaluating the program would have drawn and said nowhere (ADR 2940).
#[test]
fn quorra_draws_a_program_some_input_makes_fault_from_the_grid_and_the_fault_is_said() {
    let bytes = function_shading_pdf(
        "{ pop dup 0.5 gt { pop 0 0 } { pop 1 0 0 } ifelse }",
        "/DeviceRGB",
        "0 1 0 1 0 1",
    );
    let document = pdf_syntax::Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::content::interpret(&document, &page);
    let list = &interpretation.display_list;
    assert!(
        !carries_a_program(list),
        "a program some input makes fault is not offered to a device"
    );
    assert_eq!(
        interpretation.function_faults_after_drawing(),
        [],
        "nothing has drawn the grid yet"
    );

    let target = TargetSpec::for_page(list, 1.0, GENEROUS).expect("target fits the budget");
    let mut ours = raster();
    let drawn = ours.rasterize(list, target).expect("raster draws the page");
    assert_eq!(
        ours.last_function_paints().evaluated(),
        0,
        "the device evaluated no program"
    );
    assert_eq!(
        interpretation.function_faults_after_drawing(),
        [pdf_model::Unsupported::FunctionEvaluation {
            fault: pdf_model::function::EvaluationFault::OutputCount
        }],
        "the grid quorra drew asked the function, and the fault is said"
    );

    let cpu = CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the CPU oracle draws every fixture");
    let comparison = raster_compare::compare(&cpu, &drawn).expect("same dimensions");
    assert_within("a program some input makes fault", comparison, 0.06);
}

/// The conditions in `pdf_model::shading` are what keep the two paths one answer.
///
/// Each of these draws — the grid answers every one of them — and each is a shading the
/// device is deliberately never offered, because the colour it would produce is not the
/// colour this tree's own conversion produces. A round that widened one of these without
/// widening the conversion beside it would move pixels silently, which is what this pins.
#[test]
fn a_shading_the_device_could_not_colour_carries_no_program() {
    for (program, space, range, why) in [
        (
            "{ pop pop 0 0 0 1 }",
            "/DeviceCMYK",
            "0 1 0 1 0 1 0 1",
            "DeviceCMYK is §10.4.2.5's conversion, not a device component",
        ),
        (
            "{ pop 0.5 lt { 1 } { 0 } ifelse }",
            "[/CalGray << /WhitePoint [0.9505 1 1.089] >>]",
            "0 1",
            "a calibrated space is §8.6.5.2's transformation, not a device component",
        ),
    ] {
        let list = first_page(function_shading_pdf(program, space, range));
        assert!(
            !carries_a_program(&list),
            "a shading in {space} must carry no program: {why}"
        );
    }
}

/// A page interpreted from an actual PDF, through `pdf-model`, so the adapter sees
/// display lists as the interpreter really builds them — not only hand-made ones.
#[test]
fn cpu_and_quorra_agree_on_an_interpreted_pdf() {
    let bytes = test_scenes::basic_pdf();
    let document = pdf_syntax::Document::open(bytes).expect("well-formed fixture");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("has a page");
    let list = pdf_model::content::interpret(&document, &page).display_list;
    assert_within_tolerance("interpreted pdf", compare("interpreted pdf", &list));
}
