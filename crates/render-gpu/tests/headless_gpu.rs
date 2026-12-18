//! Spike B: the GPU backend, verified headlessly.
//!
//! Everything here runs with no window and no display server, which is what lets it
//! run in CI on a software Vulkan implementation. Presenting to a window is the one
//! part that cannot be checked this way and is left to manual verification.
//!
//! # The cross-backend oracle
//!
//! The central test is [`cpu_and_gpu_agree_on_the_basic_scene`]. Both backends consume
//! the *same* [`test_scenes`] display list, so a difference cannot be blamed on
//! differing input — it is a backend defect. That is a far tighter check than
//! comparing against an external PDF viewer, where antialiasing, gamma and page-box
//! choices differ for entirely legitimate reasons.
//!
//! # Where the thresholds come from
//!
//! They were measured, not guessed. On this workstation (RADV, Radeon 890M) against
//! `tiny-skia`, the basic scene gives:
//!
//! ```text
//! mean error 0.0136/255   worst tile 0.44   differing channels 0.08%   max 28
//! ```
//!
//! The gates below sit an order of magnitude above those figures — loose enough not to
//! fail on driver or antialiasing noise, tight enough that a real defect cannot pass.
//! For scale, a single missing shape pushes the worst tile above 150.

#![expect(
    clippy::panic,
    reason = "test code: an explanatory panic is the intended failure mode when no GPU \
              adapter is present, since skipping would report success while verifying \
              nothing"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/written_images.rs"]
mod written_images;

use pdf_render::{Rasterizer, TargetSpec};
use raster_compare::Comparison;
use render_cpu::CpuRasterizer;
use render_gpu::{GpuContext, GpuRasterizer};

/// Pixel budget for a target; far above anything these tests request.
const GENEROUS: u64 = 1 << 30;

/// Broad-difference gate. Catches gamma, colour-space and inversion errors.
const MAX_MEAN_ERROR: f64 = 0.5;
/// Localised-difference gate. Catches missing or misplaced geometry.
const MAX_WORST_TILE_ERROR: f64 = 5.0;
/// At most this fraction of channels may differ noticeably.
const MAX_DIFFERING_FRACTION: f64 = 0.01;

/// Builds a GPU rasteriser, or explains why the whole suite should fail.
///
/// Deliberately does **not** skip when no adapter is present. A silently skipped GPU
/// suite is worse than a failing one: it reports success while testing nothing, and
/// this is exactly the environment-dependent failure that would go unnoticed. CI
/// installs `mesa-vulkan-drivers` so that a software adapter always exists.
fn gpu() -> GpuRasterizer {
    match GpuRasterizer::new_headless() {
        Ok(rasterizer) => rasterizer,
        Err(e) => panic!(
            "no GPU adapter available: {e}\n\
             Install a Vulkan driver (vulkan-radeon, or mesa-vulkan-drivers for a \
             software one). These tests do not skip, because a skipped GPU suite \
             reports success while verifying nothing."
        ),
    }
}

fn assert_within_tolerance(what: &str, c: Comparison) {
    assert_within(what, c, MAX_DIFFERING_FRACTION);
}

/// The same gate with the differing-channel bound named by the caller.
///
/// Only the third of the three thresholds is ever loosened, and only for a scene that is
/// mostly *boundary*: it counts channels that differ at all, so a page of large circles —
/// where every mark is edge — trips it on antialiasing alone, while the two thresholds that
/// catch a missing or misplaced mark stay where they are.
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
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::basic();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("A4 target is valid");

    let mut backend = gpu();
    // The adapter got, which is what says whether a run pinned to lavapipe stayed off the
    // hardware (ADR 2665).
    println!("adapter: {}", backend.context().adapter_description());
    let raster = backend
        .rasterize(&list, target)
        .expect("basic scene is supported");

    assert_eq!((raster.width, raster.height), (595, 842));
    assert_eq!(
        raster.data.len(),
        595 * 842 * 4,
        "four bytes per pixel, no row padding"
    );
}

/// The oracle: two independent rasterisers, identical input.
#[test]
fn cpu_and_gpu_agree_on_the_basic_scene() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::basic();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "basic scene",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// A diagonal edge is where the two rasterisers compute coverage differently, so this
/// sets the realistic floor for the tolerances above.
#[test]
fn cpu_and_gpu_agree_on_a_diagonal_stroke() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::diagonal_stroke();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "diagonal stroke",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// Curves are flattened independently by each backend, making this the scene most
/// likely to expose a genuine geometric disagreement rather than edge antialiasing.
#[test]
fn cpu_and_gpu_agree_on_curves() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::curves();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "curves",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// A transparency group is one object to both backends, or neither is the other's oracle.
///
/// ISO 32000-2 §11.4.1. `tiny-skia` composites the group into a buffer of its own and draws
/// that buffer once; Vello pushes a layer, which is the same construction expressed as a
/// stack. Those are different enough mechanisms that agreement is evidence rather than
/// tautology — and the failure mode this catches is the quiet one, a backend that applies the
/// group's alpha to each element and doubles the overlap.
#[test]
fn cpu_and_gpu_agree_on_a_transparency_group() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::transparency_group();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "transparency group",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// §11.4.6's knockout is the same rule on both backends.
///
/// The clause's rule is one sentence and each backend reaches it through its own library's
/// spelling of Porter-Duff Source: `tiny-skia` sets a per-draw blend mode, Vello has no such
/// parameter and composites a layer clipped to the element's shape with `peniko::Compose::Copy`.
/// Trap 2's question — what does every scene leave at its default — is what this answers for
/// the knockout flag, which every other scene leaves `false`.
#[test]
fn cpu_and_gpu_agree_on_a_knockout_group() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::knockout_group();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "knockout group",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// §11.4.6's *stated* shape is the same pair of operators on both backends.
///
/// The scene above leaves every element's shape equal to its coverage, which is the half of
/// the clause a single Porter-Duff Source expresses. This one states the shape separately —
/// `Command::Shaped` — so each backend draws the clause's two stages as two marks:
/// Destination-Out with the shape, then addition of the object. `tiny-skia` sets both as
/// per-draw modes; Vello has neither as a parameter and reaches them through two layers. Trap
/// 2 again: where one backend states a rule directly and the other builds it, the built one
/// needs a scene at the fractional coverage where the two constructions differ, which is what
/// the scene's wedge is for.
#[test]
fn cpu_and_gpu_agree_on_a_knockout_group_that_states_its_shape() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::knockout_stated_shape();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "knockout group with a stated shape",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// §11.4.4's non-isolated group is refused **by name** on this backend.
///
/// A Vello layer begins fully transparent — §11.4.5's initial backdrop — and a scene cannot
/// read what it has drawn so far, so there is no way to seed one with the page a
/// non-isolated group's elements have to composite onto. The frame goes to the CPU backend,
/// which is what `CLAUDE.md` keeps that backend for; drawing the isolated group it is not
/// would be a plausible wrong picture, and this fails if that ever becomes the answer.
#[test]
fn the_gpu_refuses_a_non_isolated_group() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::non_isolated_group();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("Vello has no layer seeded from its backdrop")
        .to_string();
    assert!(
        refusal.contains("§11.4.4") && refusal.contains("non-isolated"),
        "the refusal names the clause and what it needs: {refusal}"
    );
    // And the CPU backend draws it: §11.3.5.2's Multiply of blue over green leaves nothing
    // of the blue, so the group's half-alpha result over the green page is a darker green
    // rather than the teal an isolated group would give.
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the correctness oracle draws what the device refuses");
}

/// §11.4.7's four-component page is refused **by name** on this backend.
///
/// §11.3.4 applies the compositing formula per component, so a page whose blending colour
/// space has four of them is two rasters over one geometry — and a Vello scene renders one,
/// with no place in this backend to hold the second. Drawing the chromatic list alone would
/// paint the page in the complements of cyan, magenta and yellow with no black in it at all,
/// which is a plausible wrong picture rather than an obvious one, so the frame goes to the
/// CPU backend instead. `render-raster` draws it on two `Target::Readback` renders against one
/// device (ADR 0275); this fails if the refusal here ever becomes silent.
#[test]
fn the_gpu_refuses_a_four_component_page() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::four_component_page();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("a Vello scene renders one raster and this page is two")
        .to_string();
    assert!(
        refusal.contains("§11.4.7") && refusal.contains("four-component"),
        "the refusal names the clause and what it needs: {refusal}"
    );
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the correctness oracle draws what the device refuses");
}

/// §8.7.4.5.2's sampled shading is refused **by name** on this backend.
///
/// A function-based shading's colours resolve to a grid at the device's own resolution
/// (`Shading::sampled_at`), and a grid is not a brush any Vello gradient can express. The
/// sibling backends draw it their own way — a pattern on the CPU, an image clipped to the
/// path on raster, which is what the window presents with — and this backend reports, which
/// keeps the two honestly different: the comparison harness excludes a page a backend says
/// it cannot draw instead of blaming the difference on the GPU. This fails if the refusal
/// ever becomes silent, and the CPU draw beside it fails if the oracle stops covering what
/// the device refuses.
#[test]
fn the_gpu_refuses_a_sampled_shading_by_name() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::sampled_shading();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("a device-resolved grid is not a brush")
        .to_string();
    assert!(
        refusal.contains("Sampled"),
        "the refusal names the kind it cannot draw: {refusal}"
    );
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the correctness oracle draws what the device refuses");
}

/// The two backends tessellate ISO 32000-2 §8.7.4.5.7's and §8.7.4.5.8's patches the same way.
///
/// A patch reaches a backend as a control net and four corner colours, and the backend decides
/// how finely to evaluate it — from §10.7.2's silhouette in device pixels and §10.7.3's colour
/// tolerance (ADR 1217). Two backends deciding that for themselves is two answers unless the
/// derivation is one piece of code, which is what this pins: the scene's boundaries are far off
/// their chords, so a backend that chose a different fineness would differ along every patch
/// edge.
#[test]
fn cpu_and_gpu_agree_on_a_patch_mesh() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::patch_mesh();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "patch mesh",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// §11.4.6's non-isolated knockout group is refused **by name** on this backend.
///
/// Each element composites with the group's *initial* backdrop — here the group's own,
/// since the group is non-isolated — which needs that backdrop retained beside the
/// accumulation and a scratch per element. A Vello layer begins transparent and a scene
/// cannot read what it has drawn so far, so the refusal is the same one
/// [`the_gpu_refuses_a_non_isolated_group`] pins, reached through the knockout shape of the
/// command; this fails if either backdrop is ever silently substituted for the other.
#[test]
fn the_gpu_refuses_a_knockout_group_on_its_own_backdrop() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::knockout_group_on_its_own_backdrop();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("Vello has no layer seeded from its backdrop")
        .to_string();
    assert!(
        refusal.contains("non-isolated"),
        "the refusal names what it needs: {refusal}"
    );
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the correctness oracle draws what the device refuses");
}

/// §11.6.6's group compositing in a four-component space is refused **by name** here.
///
/// The pair's colours are ink complements, resolved per pixel *after* the group
/// composites, and a scene under composition cannot be read back — the page-level
/// refusal of [`the_gpu_refuses_a_four_component_page`], one scope down. Drawing the
/// chromatic list alone would paint the group in the complements of cyan, magenta and
/// yellow with no black at all, which is a plausible wrong picture rather than an obvious
/// one, so this fails if the refusal ever becomes silent.
#[test]
fn the_gpu_refuses_a_group_in_its_own_blending_space() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::group_in_its_own_blending_space();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("a scene under composition cannot resolve a pair per pixel")
        .to_string();
    assert!(
        refusal.contains("§11.6.6") && refusal.contains("four components"),
        "the refusal names the clause and what it needs: {refusal}"
    );
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the correctness oracle draws what the device refuses");
}

/// And the one-component shape of the same clause is refused by the same name.
///
/// A curve resolves per pixel after the group composites exactly as the pair does, and a
/// group drawn without it would paint its components as light — a plausible wrong picture —
/// so this fails if the refusal ever becomes silent.
#[test]
fn the_gpu_refuses_a_group_in_a_one_component_blending_space() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::group_in_a_one_component_blending_space();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("a scene under composition cannot resolve a curve per pixel")
        .to_string();
    assert!(
        refusal.contains("§11.6.6") && refusal.contains("one component"),
        "the refusal names the clause and what it needs: {refusal}"
    );
}

/// And the three-component shape, for the same reason: a cube resolves per pixel after the
/// group composites, and a group drawn without it would paint a `CalRGB`'s components as
/// light.
#[test]
fn the_gpu_refuses_a_group_in_a_three_component_blending_space() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::group_in_a_three_component_blending_space();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let refusal = gpu()
        .rasterize(&list, target)
        .expect_err("a scene under composition cannot resolve a cube per pixel")
        .to_string();
    assert!(
        refusal.contains("§11.6.6") && refusal.contains("three CIE-based components"),
        "the refusal names the clause and what it needs: {refusal}"
    );
}

/// Every one of §11.3.5's sixteen blend modes is the same function on both backends, to
/// the channel.
///
/// # The scene that was missing
///
/// Every `Command` in every other scene here carries `BlendMode::Normal`, so without this one
/// the two backends' sixteen blend functions are never compared with each other, and trap 2
/// says what that means — a decision either backend can make alone is a decision neither has
/// made (ADR 0046).
///
/// Table 135's four are why it matters. Hue, Saturation, Color and Luminosity are
/// *non-separable*: each is defined over all three components at once through the clause's
/// `Lum`, `ClipColor`, `SetLum` and `SetSat` functions, so no per-component formula produces
/// them and one of them being wrong still draws a plausible picture.
///
/// # What it found, and why the closed form settled it
///
/// Twelve separable modes and `Saturation` agreed exactly at once. `Hue`, `Color` and
/// `Luminosity` differed by 113 of 255, and that was not a tie: §11.3.5.3's arithmetic says
/// which is right.
///
/// Take red painted over blue in `Hue`, which the clause defines as
/// `SetLum(SetSat(Cs, Sat(Cb)), Lum(Cb))`. `Sat(blue)` is 1 and `SetSat(red, 1)` is red;
/// `Lum(blue)` is 0.11 and `Lum(red)` is 0.30, so `SetLum` adds −0.19 to each component and
/// gives (0.81, −0.19, −0.19). `ClipColor` then applies, because a component fell below 0:
/// with `L` = 0.11 and `n` = −0.19 the red component becomes
/// `L + (C − L) × L ÷ (L − n)` = 0.11 + 0.70 × 0.11 ÷ 0.30 = **0.367**, which is 94 in eight
/// bits. Vello produced 94. `tiny-skia` produced 207, which is 0.81 — the value *before*
/// `ClipColor`.
///
/// The three are now `render-cpu`'s own arithmetic (ADR 0047) and the list of disagreements
/// is empty. It stays here as a list rather than a tolerance, ratcheted in both directions,
/// because that is what makes a fourth mode joining it a failure rather than a footnote —
/// and because two independent implementations of a clause's formula agreeing to the channel
/// is the strongest evidence this project can produce about arithmetic.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "requires the gates or release profile: tiny-skia uses wrapping SIMD arithmetic"
)]
fn cpu_and_gpu_agree_on_every_blend_mode() {
    /// The modes whose two implementations are known to differ; empty since ADR 0047.
    const DISAGREE: [pdf_render::BlendMode; 0] = [];
    /// Four by four tiles, in the order `test_scenes::ALL_BLEND_MODES` lists them.
    const ACROSS: u32 = 4;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    // Still a release-build test, and the reason is not the one this comment used to give.
    // `tiny-skia`'s `u16x16` lanes are *meant* to wrap — that is what the SIMD instruction
    // they stand in for does — so Rust's debug-build overflow check fires inside the library
    // on modes that are perfectly correct: with the three non-separable ones no longer
    // reaching it at all, `lowp::overlay` still panics in `wide/u16x16_t.rs`, and `Overlay`
    // agrees with Vello to the channel in release. So an overflow panic in a dependency
    // whose arithmetic is modular is not evidence of anything, and ADR 0046 leaned on it —
    // see ADR 0047. What settled these three was the clause's closed form.
    let list = test_scenes::blend_modes();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let mut backend = gpu();
    println!("adapter: {}", backend.context().adapter_description());
    let gpu = backend.rasterize(&list, target).expect("supported");
    assert_eq!((cpu.width, cpu.height), (gpu.width, gpu.height));

    let (tile_width, tile_height) = (cpu.width / ACROSS, cpu.height / ACROSS);
    let mut differing = Vec::new();
    for (index, mode) in test_scenes::ALL_BLEND_MODES.into_iter().enumerate() {
        let index = u32::try_from(index).expect("sixteen modes");
        let (column, row) = (index % ACROSS, index / ACROSS);
        let mut worst = 0u8;
        for y in row * tile_height..(row + 1) * tile_height {
            for x in column * tile_width..(column + 1) * tile_width {
                let at = ((y * cpu.width + x) * 4) as usize;
                for channel in 0..4 {
                    let (a, b) = (cpu.data[at + channel], gpu.data[at + channel]);
                    worst = worst.max(a.abs_diff(b));
                }
            }
        }
        if worst > 0 {
            differing.push((mode, worst));
        }
    }

    let named: Vec<pdf_render::BlendMode> = differing.iter().map(|(mode, _)| *mode).collect();
    assert_eq!(
        named,
        DISAGREE.to_vec(),
        "the set of blend modes the two backends disagree about has changed: {differing:?}"
    );
}

/// A soft mask is the same mask on both backends, values and all (§11.5).
///
/// The two mechanisms could hardly be less alike: `tiny-skia` builds an eight-bit coverage
/// mask and multiplies it into the clip, while Vello renders the mask's group to a texture
/// of its own and composites it back with `peniko::Compose::DestIn`. What they *share* is
/// `pdf_render::SoftMask::value`, which turns rendered pixels into mask values — and that is
/// the point of the scene: the derivation is one function, so a difference here is a
/// difference in how a mask is applied rather than in what it says.
///
/// `test_scenes::soft_mask` is coloured rather than grey on purpose. Both rasterisers offer
/// a luminance mask of their own — `tiny_skia::MaskType::Luminance` and Vello's
/// `push_luminance_mask_layer` — and both use coefficients that are not §11.5.3's. On grey
/// artwork every formula agrees; on the green square in this scene they are a fifth of the
/// mask's range apart, so reaching for either library's version fails this test.
#[test]
fn cpu_and_gpu_agree_on_a_soft_mask() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::soft_mask();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");

    assert_within_tolerance(
        "soft mask",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// Vello hands back straight alpha, and this backend must not convert it as if it were
/// premultiplied.
///
/// Onto an opaque background the difference is invisible: every pixel comes back with an alpha
/// of 255, and the conversion is the identity there. §11.4.7's page group is what makes it
/// visible — the page is drawn onto transparency and imposed on the medium afterwards, so a
/// partly covered pixel reaches the conversion with an alpha of its own.
///
/// A half-covered pixel of a 50% grey is the whole test: straight alpha is `[128, 0, 0, 128]`,
/// and dividing a colour by its own coverage gives `[255, 0, 0, 128]`. The CPU backend is the
/// oracle for the expected value, as it is for everything else here.
#[test]
fn vello_hands_back_straight_alpha() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Size,
        Transform,
    };

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut list = DisplayList::new(Size::new(20.0, 20.0));
    let mut path = Path::new();
    // The right edge falls at x = 10.5, so column 10 is covered exactly half.
    path.push(PathCommand::MoveTo(Point::new(2.0, 2.0)));
    path.push(PathCommand::LineTo(Point::new(10.5, 2.0)));
    path.push(PathCommand::LineTo(Point::new(10.5, 18.0)));
    path.push(PathCommand::LineTo(Point::new(2.0, 18.0)));
    path.push(PathCommand::Close);
    list.push(Command::Fill {
        path: std::sync::Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color::rgb(0.5, 0.0, 0.0)),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    // A transparent medium, because an opaque one hides exactly this: it takes every alpha
    // back to 255 before the raster leaves the backend.
    let raster = gpu()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    let cpu = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");

    let at = ((10 * 20 + 10) * 4) as usize;
    let edge = &raster.data[at..at + 4];
    assert_eq!(
        edge,
        &cpu.data[at..at + 4],
        "half-covered pixel: GPU {edge:?} against the CPU oracle"
    );
    assert_eq!(
        edge[3], 128,
        "the pixel must be half covered, or the test proves nothing"
    );
    assert_eq!(
        edge[0], 128,
        "the colour is the colour, not the colour over its own coverage"
    );
}

/// Row padding in the GPU readback, which is invisible in ordinary sizes.
///
/// A width of 101 pixels is 404 bytes per row, padded to 512. A backend that fails to
/// strip the padding produces a progressively sheared image, so a uniform fill makes
/// the defect unmissable: every pixel must be exactly the fill colour.
#[test]
fn readback_strips_row_padding_at_an_unaligned_width() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::unaligned_full_bleed();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    assert_eq!(
        target.width, 101,
        "the scene must exercise an unaligned row length"
    );

    let raster = gpu().rasterize(&list, target).expect("supported");

    assert_eq!(
        raster.data.len(),
        (101 * 37 * 4) as usize,
        "padding must not survive"
    );

    // Interior pixels only: page-edge pixels are antialiased against the boundary.
    for y in 1..36u32 {
        for x in 1..100u32 {
            let index = ((y * 101 + x) * 4) as usize;
            let pixel = &raster.data[index..index + 4];
            assert_eq!(
                pixel,
                [255, 0, 0, 255],
                "pixel ({x},{y}) is {pixel:?}, not the fill colour — rows are misaligned"
            );
        }
    }
}

/// Hardware and software Vulkan produced byte-identical output when this was written,
/// because Vello's compute pipeline has no driver-dependent fixed-function
/// rasterisation. That is worth pinning: it means a CI diff on `lavapipe` is
/// reproducible on a workstation GPU, and that goldens need not be per-backend.
///
/// If this ever fails, the conclusion is not that the code is broken but that the
/// assumption no longer holds and goldens must become per-adapter.
#[test]
fn hardware_and_software_adapters_agree_exactly() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let software = match GpuContext::new_headless_software() {
        Ok(context) => context,
        Err(e) => panic!(
            "no software Vulkan adapter: {e}\n\
             Install vulkan-swrast (Arch) or mesa-vulkan-drivers (Debian/Ubuntu)."
        ),
    };

    let hardware = gpu();
    if hardware.context().is_software() {
        // Both adapters are the same software implementation, so this would compare a
        // render against itself and prove nothing. Say so rather than passing quietly.
        println!("only a software adapter is present; comparison skipped as vacuous");
        return;
    }

    let list = test_scenes::basic();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let mut software = GpuRasterizer::with_context(software);
    let mut hardware = hardware;
    let sw = software.rasterize(&list, target).expect("supported");
    let hw = hardware.rasterize(&list, target).expect("supported");

    let comparison = raster_compare::compare(&sw, &hw).expect("same size");
    assert_eq!(
        comparison.max_error,
        0,
        "hardware ({}) and software ({}) diverged by up to {} levels; \
         goldens can no longer be shared between adapters",
        hardware.context().adapter_description(),
        software.context().adapter_description(),
        comparison.max_error
    );
}

/// Builds a page-sized display list whose only content is one shading.
fn shaded_page(kind: pdf_render::ShadingKind) -> pdf_render::DisplayList {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Shading,
        Size, Transform,
    };

    let size = Size::new(200.0, 200.0);
    let mut list = DisplayList::new(size);

    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(10.0, 10.0)));
    path.push(PathCommand::LineTo(Point::new(190.0, 10.0)));
    path.push(PathCommand::LineTo(Point::new(190.0, 190.0)));
    path.push(PathCommand::LineTo(Point::new(10.0, 190.0)));
    path.push(PathCommand::Close);

    let _ = Color::BLACK;
    list.push(Command::Fill {
        path: std::sync::Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Shading(std::sync::Arc::new(Shading {
            background: None,
            anti_alias: false,
            kind: std::sync::Arc::new(kind),
            transform: Transform::IDENTITY,
        })),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

/// A red-to-blue ramp, shared by the gradient scenes below.
fn ramp() -> pdf_render::Ramp {
    pdf_render::Ramp::sample(|t| pdf_render::Color::rgb(1.0 - t, 0.0, t))
}

/// Both backends implement axial shadings natively, so they must agree on one.
///
/// This is what makes the GPU shading work checkable at all: the CPU backend's colours
/// have already been pinned against values derived from the specification, so agreement here
/// carries that verification across.
#[test]
fn cpu_and_gpu_agree_on_an_axial_shading() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = shaded_page(pdf_render::ShadingKind::Axial {
        start: pdf_render::Point::new(10.0, 0.0),
        end: pdf_render::Point::new(190.0, 0.0),
        ramp: ramp(),
        extend: (true, true),
    });
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "axial shading",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// Table 79's coincident axis and Table 80's two zero radii and one circle twice paint nothing,
/// filled or stroked: the device draws the page as it draws one with no mark on it, as the
/// processor backend does (`pdf_render::Shading::paints_nothing`).
#[test]
fn a_shading_the_tables_say_paints_nothing_paints_nothing_on_the_device() {
    use pdf_render::{Command, Point, ShadingKind, Stroke};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let centre = Point::new(100.0, 100.0);
    let degenerate = [
        ShadingKind::Axial {
            start: centre,
            end: centre,
            ramp: ramp(),
            extend: (true, true),
        },
        ShadingKind::Radial {
            start: Point::new(60.0, 60.0),
            start_radius: 0.0,
            end: Point::new(140.0, 140.0),
            end_radius: 0.0,
            ramp: ramp(),
            extend: (true, true),
        },
        ShadingKind::Radial {
            start: centre,
            start_radius: 40.0,
            end: centre,
            end_radius: 40.0,
            ramp: ramp(),
            extend: (true, true),
        },
    ];
    let blank = shaded_page(ShadingKind::Axial {
        start: Point::new(10.0, 0.0),
        end: Point::new(190.0, 0.0),
        ramp: ramp(),
        extend: (true, true),
    });
    let blank = pdf_render::DisplayList::new(blank.page_size);
    let target = TargetSpec::for_page(&blank, 1.0, GENEROUS).expect("valid target");
    let empty = gpu().rasterize(&blank, target).expect("supported");
    for kind in degenerate {
        let filled = shaded_page(kind);
        let mut stroked = pdf_render::DisplayList::new(filled.page_size);
        for command in filled.commands() {
            if let Command::Fill {
                path,
                transform,
                paint,
                clip,
                mask,
                blend,
                ..
            } = command
            {
                stroked.push(Command::Stroke {
                    path: path.clone(),
                    transform: *transform,
                    stroke: Stroke {
                        width: 12.0,
                        ..Stroke::default()
                    },
                    paint: paint.clone(),
                    clip: *clip,
                    mask: *mask,
                    blend: *blend,
                });
            }
        }
        for (how, list) in [("filled", &filled), ("stroked", &stroked)] {
            let drawn = gpu().rasterize(list, target).expect("supported");
            let painted = drawn
                .data
                .iter()
                .zip(&empty.data)
                .filter(|(one, other)| one != other)
                .count();
            assert_eq!(painted, 0, "{how}: {painted} channels painted");
        }
    }
}

/// An image, which no other scene here draws.
///
/// The gap that let the CPU backend compose the device transform into an image's pattern
/// as well as into the path it fills — drawing a whole photograph as one flat colour —
/// while this suite stayed green. Vello takes a single transform for an image and had it
/// right, so the two backends could have been compared at any point and would have
/// disagreed immediately.
#[test]
fn cpu_and_gpu_agree_on_an_image() {
    use pdf_render::{BlendMode, Command, DisplayList, Image, Size, Transform};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    // A 4×4 checkerboard of distinguishable colours: a placement error that survives a
    // flat image does not survive this one.
    let mut data = Vec::with_capacity(4 * 4 * 4);
    for row in 0..4_u8 {
        for column in 0..4_u8 {
            data.extend_from_slice(&[row * 60, column * 60, 255 - row * 40, 255]);
        }
    }

    let mut list = DisplayList::new(Size::new(200.0, 200.0));
    list.push(Command::Image {
        image: Image {
            width: 4,
            height: 4,
            data: data.into(),
            // The default of §8.9.5.3, so this scene also holds the two backends to the
            // same *sampler*: sixteen samples over 120x80 pixels is magnification, where
            // one backend filtering and the other not would be visible everywhere.
            interpolate: false,
            // Opaque samples under no mask: §11.6.4.2's image rectangle, which is `Shape`.
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        }
        .into(),
        // Deliberately not the whole page, and not square, so that an inverted or
        // transposed mapping moves colours rather than merely permuting a symmetry.
        transform: Transform::scale(120.0, 80.0).then(Transform::translate(40.0, 60.0)),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });

    for scale in [1.0, 2.0] {
        let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        assert_within_tolerance(
            &format!("image at scale {scale}"),
            raster_compare::compare(&cpu, &gpu).expect("same size"),
        );
    }
}

/// **A raster held one byte a sample draws on the GPU as its four-byte twin does, to the byte**
/// (ADR 6453): grey, and a stencil's coverage under a paint whose alpha is partial, each beside the
/// twin the layout's own statement builds, magnified under both samplers and reduced past the
/// area average, at two scales. vello takes RGBA8 and nothing else, so this backend expands a
/// one-byte raster where it uploads it; handed on as it lies, the blob would hold a quarter of the
/// bytes its width and height promise.
#[test]
fn the_gpu_draws_a_one_byte_image_as_its_twin() {
    use pdf_render::{BlendMode, Command, DisplayList, Image, SampleLayout, Size, Transform};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = |image: &Image, transform: Transform| {
        let mut list = DisplayList::new(Size::new(200.0, 200.0));
        list.push(Command::Image {
            image: image.clone().into(),
            transform,
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };
    let magnified = Transform::scale(120.0, 80.0).then(Transform::translate(40.0, 60.0));
    let reduced = Transform::scale(30.0, 26.0).then(Transform::translate(10.0, 10.0));
    let mut gpu = gpu();
    for layout in [
        SampleLayout::Grey,
        SampleLayout::Coverage {
            paint: [200, 30, 90, 180],
        },
    ] {
        for (width, height, interpolate, transform) in [
            (5, 4, false, magnified),
            (5, 4, true, magnified),
            (300, 260, false, reduced),
        ] {
            // Beginning with 0 and 255, so that a coverage meets transparent black and its paint
            // whole.
            let held: Vec<u8> = (0..width * height)
                .map(|index| match index {
                    0 => 0,
                    1 => u8::MAX,
                    _ => u8::try_from((index * 53 + 11) % 256).expect("under 256"),
                })
                .collect();
            let one_byte = Image {
                width,
                height,
                data: held.into(),
                interpolate,
                sample_alpha: pdf_render::SampleAlpha::Shape,
                layout,
            };
            let twin = Image {
                data: one_byte.rgba_samples().into_owned().into(),
                layout: SampleLayout::Rgba,
                ..one_byte.clone()
            };
            for scale in [1.0, 2.0] {
                let what = format!(
                    "{layout:?} {width}x{height}, interpolate {interpolate}, at scale {scale}"
                );
                let target = TargetSpec::for_page(&page(&twin, transform), scale, GENEROUS)
                    .expect("valid target");
                let wanted = gpu
                    .rasterize(&page(&twin, transform), target)
                    .expect("supported");
                let drawn = gpu
                    .rasterize(&page(&one_byte, transform), target)
                    .unwrap_or_else(|error| panic!("{what}: {error}"));
                let comparison = raster_compare::compare(&wanted, &drawn).expect("same size");
                assert_eq!(
                    comparison.max_error, 0,
                    "{what}: the one-byte raster drew up to {} levels from its twin",
                    comparison.max_error
                );
            }
        }
    }
}

/// **An image `pdf-model` wrote one byte a sample draws on the GPU as its twin does** (ADR 6605):
/// the decoder's own `Grey` raster of a `DeviceGray` image and `Coverage` of a stencil mask, which
/// this backend expands where it uploads them, magnified under both samplers and reduced past the
/// area average, at two scales.
#[test]
fn the_gpu_draws_a_written_grey_and_coverage_as_their_twins() {
    use pdf_render::{BlendMode, Command, DisplayList, Image, Size, Transform};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = |image: &Image, transform: Transform| {
        let mut list = DisplayList::new(Size::new(200.0, 200.0));
        list.push(Command::Image {
            image: image.clone().into(),
            transform,
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };
    let magnified = Transform::scale(120.0, 80.0).then(Transform::translate(40.0, 60.0));
    let reduced = Transform::scale(30.0, 26.0).then(Transform::translate(10.0, 10.0));
    let mut gpu = gpu();
    for (width, height, interpolate, transform) in [
        (5, 4, false, magnified),
        (5, 4, true, magnified),
        (300, 260, false, reduced),
    ] {
        let (grey, coverage) = written_images::written(width, height);
        for written in [grey, coverage] {
            let one_byte = Image {
                interpolate,
                ..written
            };
            let twin = written_images::twin(&one_byte);
            for scale in [1.0, 2.0] {
                let what = format!(
                    "written {:?} {width}x{height}, interpolate {interpolate}, at scale {scale}",
                    one_byte.layout
                );
                let target = TargetSpec::for_page(&page(&twin, transform), scale, GENEROUS)
                    .expect("valid target");
                let wanted = gpu
                    .rasterize(&page(&twin, transform), target)
                    .expect("the GPU draws the twin");
                let drawn = gpu
                    .rasterize(&page(&one_byte, transform), target)
                    .unwrap_or_else(|error| panic!("{what}: {error}"));
                let comparison = raster_compare::compare(&wanted, &drawn).expect("same size");
                assert_eq!(
                    comparison.max_error, 0,
                    "{what}: the written raster drew up to {} levels from its twin",
                    comparison.max_error
                );
            }
        }
    }
}

/// The same axial shading, running up the page instead of across it, at two scales.
///
/// Every shading scene above runs its gradient along x, and both backends once applied
/// the device transform to a paint twice — which at a scale of 1.0 is exactly a mirror
/// about the page's horizontal centre and therefore invisible to a gradient that does
/// not vary in y. Both were wrong, so both agreed, and this suite passed throughout.
///
/// Agreement is evidence only where the two can fail independently. This scene varies in
/// the axis the shared defect moved, at a scale where the double application does not
/// cancel; `render-cpu`'s `shading_placement.rs` pins the same geometry against the
/// clause, so the pair together says both *agree* and are *right*.
#[test]
fn cpu_and_gpu_agree_on_a_vertical_axial_shading() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = shaded_page(pdf_render::ShadingKind::Axial {
        start: pdf_render::Point::new(0.0, 10.0),
        end: pdf_render::Point::new(0.0, 190.0),
        ramp: ramp(),
        extend: (true, true),
    });

    for scale in [1.0, 2.0] {
        let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        assert_within_tolerance(
            &format!("vertical axial shading at scale {scale}"),
            raster_compare::compare(&cpu, &gpu).expect("same size"),
        );
    }
}

/// A two-circle radial, which is PDF's general case and which both rasterisers take
/// directly rather than as a single-circle approximation.
#[test]
fn cpu_and_gpu_agree_on_a_radial_shading() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = shaded_page(pdf_render::ShadingKind::Radial {
        start: pdf_render::Point::new(100.0, 100.0),
        start_radius: 10.0,
        end: pdf_render::Point::new(100.0, 100.0),
        end_radius: 85.0,
        ramp: ramp(),
        extend: (true, true),
    });
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "radial shading",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// §8.7.4.5.4's cone, where the clause and every two-point conical gradient part company.
///
/// `test_scenes::radial_cone` has the geometry and why it is the one radial worth a scene of
/// its own: a point on it lies on two blend circles, the greater root is one `/Extend` refuses,
/// and the clause's "greatest value of s" is therefore the *lesser* one. Both backends leave
/// their gradient and draw `pdf_render::RadialRaster`'s bytes, so agreement here is agreement
/// about an evaluation rather than about two libraries' shaders.
#[test]
fn cpu_and_gpu_agree_on_a_radial_cone() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::radial_cone();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "radial cone",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );

    // And agreement about a blank page would be agreement about nothing, so the CPU raster is
    // checked against the clause's own answer at the point the arithmetic was done for. Device
    // (70, 100) is the ending circle's centre; the admissible root there is s = 5775/12075 =
    // 0.478261 and the ramp is `rgb(1 - t, 0, t)`, so the pixel is 133, 0, 122 — the *lesser*
    // root's colour, which a gradient never reaches.
    let at = (100 * cpu.width as usize + 70) * 4;
    let pixel = &cpu.data[at..at + 4];
    assert_eq!(
        pixel[3], 255,
        "the cone's interior is painted, not left clear"
    );
    assert!(
        pixel[0].abs_diff(133) <= 2 && pixel[1] == 0 && pixel[2].abs_diff(122) <= 2,
        "§8.7.4.5.4's colour at s = 0.478 is 133, 0, 122; the raster says {pixel:?}"
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/Background`, on all four shading kinds at once.
///
/// `test_scenes::shading_background` has the geometry. §11.6.7 puts the wash inside the
/// pattern's implicit transparency group, so it and the shading are one painting operation —
/// and the only way three backends agree about that is by drawing one
/// `pdf_render::ShadingRaster`. The nested-circle quadrant is the one that would catch a
/// backend keeping its own gradient, because that is the radial geometry a gradient *can*
/// express.
///
/// It also widens what this backend draws: a sampled shading has no Vello brush and is refused
/// by name (`the_gpu_refuses_a_sampled_shading_by_name`), but one carrying a background needs
/// no brush at all, so the fourth quadrant draws here.
#[test]
fn cpu_and_gpu_agree_on_a_shadings_background() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::shading_background();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "shading background",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );

    // Agreement about a page with no wash on it would be agreement about nothing, so the CPU
    // raster is checked against the clause where the wash is the only thing that can be. Page
    // Device pixel (15, 15) is page (15, 185), inside the top-left quadrant's fill and left of
    // the mesh's first vertex at x = 20.5, a point no triangle reaches, which Table 77's
    // `/Background` paints and nothing else would.
    let at = (15 * cpu.width as usize + 15) * 4;
    let pixel = &cpu.data[at..at + 4];
    // `WASH` is rgb(0, 0.6, 0.6): a red of nothing, a green and blue of 153 to a level.
    assert_eq!(
        (pixel[0], pixel[1].abs_diff(153) <= 1, pixel[3]),
        (0, true, 255),
        "outside the band the wash paints: {pixel:?}"
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias` (ADR 3024): a step through a pixel's centre is
/// grey on Vello where the shading asks for the filter, and the filtered page agrees with the
/// oracle. Handing a filtered shading to a Vello gradient — ignoring the flag — leaves the step's
/// pixel black or white and fails.
#[test]
fn the_gpu_filters_a_shading_that_asks_for_anti_aliasing() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut backend = gpu();
    for anti_alias in [true, false] {
        let list = test_scenes::shading_anti_alias(anti_alias);
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
        let ours = backend.rasterize(&list, target).expect("supported");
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
        if anti_alias {
            let cpu = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("supported");
            assert_within_tolerance(
                "shading anti-alias",
                raster_compare::compare(&cpu, &ours).expect("same size"),
            );
        }
    }
}

/// The same filter where the shadings paint strokes, which §8.7.4.1 lets a shading pattern paint as
/// it paints fills (ADR 3074): the step's pixel inside each stroke is grey on Vello, and the
/// stroked page agrees with the oracle. Handing a flagged shading to a Vello brush refuses the
/// paint, and drawing it unfiltered leaves the step's pixel black or white; either fails.
#[test]
fn the_gpu_filters_a_stroke_whose_shading_asks_for_anti_aliasing() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut backend = gpu();
    let list = test_scenes::shading_anti_alias_stroked(true);
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let ours = backend.rasterize(&list, target).expect("supported");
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
    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    assert_within_tolerance(
        "stroked shading anti-alias",
        raster_compare::compare(&cpu, &ours).expect("same size"),
    );
}

/// ISO 32000-2 §8.7.4.3 Table 77's `/Background` where the shadings paint strokes (ADR 3094): the
/// wash fills "the area to be painted", which for `S` is the stroke's outline, so each stroke's ends
/// beside its shading are the wash here and the stroked page agrees with the oracle. A stroke that
/// handed the shading to a Vello brush would lose the wash, and refuse the sampled quadrant.
#[test]
fn the_gpu_washes_a_stroke_whose_shading_states_a_background() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::shading_background_stroked();
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let ours = gpu().rasterize(&list, target).expect("supported");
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
    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    assert_within_tolerance(
        "stroked shading background",
        raster_compare::compare(&cpu, &ours).expect("same size"),
    );
}

/// A stroke of a mesh that does not ask for the filter (ADR 3095): Vello has no brush for a mesh,
/// so the stroke draws the mesh's raster inside a layer clipped to its outline, as a fill draws it
/// inside the shape, and agrees with the oracle, which strokes it with the same raster.
#[test]
fn the_gpu_draws_an_unfiltered_mesh_stroke() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let list = test_scenes::shading_anti_alias_stroked(false);
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let ours = gpu().rasterize(&list, target).expect("supported");
    let red = |(column, row): (u32, u32)| {
        ours.data[((row as usize) * (ours.width as usize) + column as usize) * 4]
    };
    let [_, black, white] = test_scenes::ANTI_ALIAS_EDGES[2];
    assert!(
        red(black) <= 2 && red(white) >= 253,
        "the mesh's own colours inside the stroke: {black:?} and {white:?}"
    );
    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    assert_within_tolerance(
        "unfiltered stroked shadings",
        raster_compare::compare(&cpu, &ours).expect("same size"),
    );
}

/// A mesh, which neither rasteriser can shade natively and which both therefore draw as the
/// one raster `pdf_render::MeshRaster` builds.
///
/// The colours are shared and the *placement* is not, so what this scene can still catch is
/// the raster being put in the wrong place or sampled with a filter on one backend.
#[test]
fn cpu_and_gpu_agree_on_a_mesh_shading() {
    use pdf_render::{Color, Corners, Point, Triangle};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let triangles = vec![
        Triangle {
            points: [
                Point::new(20.0, 20.0),
                Point::new(180.0, 20.0),
                Point::new(20.0, 180.0),
            ],
            corners: Corners::Colours([
                Color::rgb(1.0, 0.0, 0.0),
                Color::rgb(0.0, 1.0, 0.0),
                Color::rgb(0.0, 0.0, 1.0),
            ]),
        },
        Triangle {
            points: [
                Point::new(180.0, 20.0),
                Point::new(180.0, 180.0),
                Point::new(20.0, 180.0),
            ],
            corners: Corners::Colours([
                Color::rgb(0.0, 1.0, 0.0),
                Color::rgb(1.0, 1.0, 0.0),
                Color::rgb(0.0, 0.0, 1.0),
            ]),
        },
    ];

    let list = shaded_page(pdf_render::ShadingKind::Mesh {
        triangles: triangles.into(),
        patches: None,
        ramp: None,
    });
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "mesh shading",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// The same mesh with ISO 32000-2 §8.7.4.5.5's *parametric* corners, which the scene above
/// leaves at their default.
///
/// A mesh with a `/Function` carries one value per corner and a ramp beside the triangles, so
/// the colours a backend draws depend on something the coloured scene never hands it. Trap 2's
/// rule about a suite's defaults, one field over.
#[test]
fn cpu_and_gpu_agree_on_a_parametric_mesh_shading() {
    use pdf_render::{Color, Corners, Point, Ramp, Triangle};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let triangles = vec![Triangle {
        points: [
            Point::new(20.0, 20.0),
            Point::new(180.0, 20.0),
            Point::new(20.0, 180.0),
        ],
        corners: Corners::Parameters([0.0, 1.0, 0.5]),
    }];
    // A square law, so that a backend interpolating the colours rather than the parameter
    // would differ by a quarter of full scale in the middle of an edge.
    let ramp = Ramp::sample(|t| Color::rgb(t * t, 0.25, 1.0 - t * t));

    let list = shaded_page(pdf_render::ShadingKind::Mesh {
        triangles: triangles.into(),
        patches: None,
        ramp: Some(ramp),
    });
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");

    let cpu = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu().rasterize(&list, target).expect("supported");
    assert_within_tolerance(
        "parametric mesh shading",
        raster_compare::compare(&cpu, &gpu).expect("same size"),
    );
}

/// A deeply reduced image, where the two backends' own filters read different taps.
///
/// The scene the ninth image test could not be: `cpu_and_gpu_agree_on_an_image`
/// *magnifies* sixteen samples, and magnification is the one direction where
/// `tiny-skia`'s and Vello's samplers are held to the same answer by
/// `Image::is_smoothed` alone. Under reduction they are not — a four-tap bilinear and
/// whatever Vello's `Medium` does read different neighbourhoods of a grid eight times
/// finer than the pixels — so an area average applied in only one of them, or applied
/// with different block boundaries, separates them here and nowhere else. That is trap
/// 2's other half: a scene that cannot fail in the direction the change moves is not a
/// test of it. ADR 0025.
#[test]
fn cpu_and_gpu_agree_on_a_deeply_reduced_image() {
    use pdf_render::{BlendMode, Command, DisplayList, Image, Size, Transform};

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    // Fine detail at the sample grid — a pattern no reduction can resolve, so any
    // disagreement about *which* samples are read shows as a different average.
    //
    // The image has to be large and cover most of the page, not merely be reduced: the
    // first draft of this scene shrank 64x64 into an 8x4 corner, which differs on 32
    // pixels of 40 000 and passes `MAX_DIFFERING_FRACTION` with the GPU filter removed
    // altogether. A test of a filter has to put the filtered pixels where the tolerance
    // can see them.
    let (width, height) = (800u32, 800u32);
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        for column in 0..width {
            let on = (row % 2 == 0) ^ (column % 3 == 0);
            let value = if on { 255 } else { 0 };
            data.extend_from_slice(&[value, u8::try_from(column % 256).unwrap_or(255), 128, 255]);
        }
    }

    let mut list = DisplayList::new(Size::new(200.0, 200.0));
    list.push(Command::Image {
        image: Image {
            width,
            height,
            data: data.into(),
            interpolate: false,
            // Opaque samples under no mask: §11.6.4.2's image rectangle, which is `Shape`.
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        }
        .into(),
        // Five samples per pixel across and ten down, so the two axes reduce by different
        // factors and a filter that used one factor for both would show.
        transform: Transform::scale(160.0, 80.0).then(Transform::translate(20.0, 60.0)),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });

    for scale in [1.0, 2.0] {
        let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        assert_within_tolerance(
            &format!("reduced image at scale {scale}"),
            raster_compare::compare(&cpu, &gpu).expect("same size"),
        );
    }
}

/// The two backends agree on the thinnest line the device can draw.
///
/// ISO 32000-2 §8.4.3.2 makes a zero width
/// "the thinnest line that can be rendered at device resolution: 1 device pixel wide", and
/// `tiny-skia` implements that as its hairline mode while `kurbo` expands a zero-width stroke
/// into an **empty outline** — so without this scene the GPU could draw nothing at all on every
/// `0 w` line in every document while every other scene, stroking a width the document states,
/// passed (ADR 0028).
/// A backend-specific convention that one of two backends happens to share with PDF is not a
/// reading of the clause; `Stroke::device_width` is where the rule lives now.
///
/// §10.7.5's stroke adjustment is the same substitution on a different condition, so it is in
/// the same scene: a 0.2-unit line under `/SA` is a fifth of a pixel at scale 1.0 and must
/// come out as a whole one on both backends.
///
/// Two scales, because the substituted width is a *reciprocal* of the scale and one scale
/// cannot tell a reciprocal from a constant.
#[test]
fn cpu_and_gpu_agree_on_the_thinnest_line_the_device_draws() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, Paint, Path, PathCommand, Point, Size, Stroke,
        Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    // Both a horizontal and a diagonal line: a horizontal one at a half-integer y covers
    // exactly one row, which is where a wrong width shows as a wrong ink level, and a
    // diagonal one is where the two rasterisers' coverage differs and sets the floor for
    // these tolerances.
    let scene = |stroke: Stroke| {
        let mut list = DisplayList::new(Size::new(200.0, 200.0));
        for (from, to) in [
            (Point::new(20.0, 100.5), Point::new(180.0, 100.5)),
            (Point::new(20.0, 20.0), Point::new(180.0, 80.0)),
        ] {
            let mut path = Path::new();
            path.push(PathCommand::MoveTo(from));
            path.push(PathCommand::LineTo(to));
            list.push(Command::Stroke {
                path: Arc::new(path),
                transform: Transform::IDENTITY,
                stroke: stroke.clone(),
                paint: Paint::Solid(Color::BLACK),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        list
    };

    let cases = [
        (
            "a zero-width stroke",
            Stroke {
                width: 0.0,
                ..Stroke::default()
            },
        ),
        (
            "a stroke-adjusted hairline",
            Stroke {
                width: 0.2,
                adjust: true,
                ..Stroke::default()
            },
        ),
    ];
    for (what, stroke) in cases {
        let list = scene(stroke);
        for scale in [1.0, 2.5] {
            let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
            let cpu = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("supported");
            let gpu = gpu().rasterize(&list, target).expect("supported");
            // Three times the usual differing-channel bound, and nothing else loosened.
            // Six discs 20 units across on a 200-unit page are almost entirely antialiased
            // edge, where the two rasterisers legitimately differ by a level or two: this
            // scene measures 1.36% where the basic scene measures 0.08%. The mean and the
            // worst tile are what catch a mark that is missing or in the wrong place, and
            // deleting either backend's handling of §8.5.3.2 fails this on the *mean*: 17.91
            // against 0.5 for the dotted line, and 1.49 for a single dot.
            assert_within(
                &format!("{what} at scale {scale}"),
                raster_compare::compare(&cpu, &gpu).expect("same size"),
                MAX_DIFFERING_FRACTION * 3.0,
            );
        }
    }
}

/// ISO 32000-2 §10.7.5's first requirement draws alike on both backends, at every width:
///
/// > When stroke adjustment is enabled, the line width and the coordinates of a stroke shall
/// > automatically be adjusted as necessary to produce lines of uniform thickness.
///
/// A horizontal rule under `/SA` 0.6, 2 and 2.7 device pixels wide, at eight placements an eighth
/// of a pixel apart, is the nearest whole number of fully covered rows — one, two, three — on each
/// backend, the same rows on both, because both stroke `pdf_render::grid_fit`'s fitted path
/// (ADRs 2530 and 3729). The audit fixture's two-pixel rule at y 50.25 is among them.
#[test]
fn cpu_and_gpu_draw_a_stroke_adjusted_rule_as_whole_rows_at_every_placement() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, Paint, Path, PathCommand, Point, Raster, Size,
        Stroke, Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let rule = |y: f32, width: f32| {
        let mut list = DisplayList::new(Size::new(100.0, 100.0));
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(10.0, y)));
        path.push(PathCommand::LineTo(Point::new(90.0, y)));
        list.push(Command::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width,
                adjust: true,
                ..Stroke::default()
            },
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };
    // The red level of column 50, every row: the rule's interior column.
    let column = |raster: &Raster| -> Vec<u8> {
        let width = raster.width as usize;
        (0..raster.height as usize)
            .map(|row| raster.data[(row * width + 50) * 4])
            .collect()
    };
    let mut gpu_rasterizer = gpu();
    for (width, rows) in [(0.6_f32, 1_usize), (2.0, 2), (2.7, 3)] {
        for eighth in 0_u8..8 {
            let y = 50.0 + f32::from(eighth) / 8.0;
            let list = rule(y, width);
            let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
            let cpu = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("supported");
            let gpu = gpu_rasterizer.rasterize(&list, target).expect("supported");
            for (name, drawn) in [("cpu", column(&cpu)), ("gpu", column(&gpu))] {
                let inked: Vec<u8> = drawn.iter().copied().filter(|&l| l < 255).collect();
                assert!(
                    inked.len() == rows && inked.iter().all(|&l| l == 0),
                    "{name}: a rule {width} wide at y {y} is {rows} whole rows, not {inked:?}"
                );
            }
            assert_eq!(
                column(&cpu),
                column(&gpu),
                "a rule {width} wide at y {y}: the backends ink different rows"
            );
        }
    }
}

/// A stroke with no length draws the same on both backends: ISO 32000-2 §8.5.3.2.
///
/// The second instance of the defect the previous scene guards against, and the reason both
/// live here. `tiny-skia` painted a projecting square cap where the clause asks for no
/// output; `kurbo` dropped a contour that expanded to nothing, so a dot drew nothing at all
/// and `[0 6] 0 d 1 J` — a dotted line — drew nothing at all either. Two rasterisers, two
/// different wrong answers, and a cross-backend comparison that could not see either until a
/// scene stroked a subpath with no length.
///
/// The four shapes are the four sentences: a single-point closed path is a disc under round
/// caps and nothing under the others, a lone `m` is nothing under all three, and a
/// zero-length *dash* is the opposite rule — every cap painted, including the square one.
#[test]
fn cpu_and_gpu_agree_on_a_stroke_with_no_length() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, LineCap, Paint, Path, PathCommand, Point, Size,
        Stroke, Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let scene = |commands: &[PathCommand], stroke: Stroke| {
        let mut list = DisplayList::new(Size::new(200.0, 200.0));
        let mut path = Path::new();
        for command in commands {
            path.push(*command);
        }
        list.push(Command::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke,
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };

    let dot = [
        PathCommand::MoveTo(Point::new(100.0, 100.0)),
        PathCommand::Close,
    ];
    let stray = [PathCommand::MoveTo(Point::new(100.0, 100.0))];
    // Diagonal, so that a square cap's orientation is visible: an axis-aligned square and a
    // square turned to face the path cover different pixels, and a horizontal dotted line
    // could not tell them apart.
    let dashed_line = [
        PathCommand::MoveTo(Point::new(20.0, 20.0)),
        PathCommand::LineTo(Point::new(180.0, 180.0)),
    ];

    let mut cases = Vec::new();
    for cap in [LineCap::Butt, LineCap::Round, LineCap::Square] {
        let wide = Stroke {
            width: 20.0,
            cap,
            ..Stroke::default()
        };
        cases.push((
            format!("a single-point closed path, {cap:?}"),
            &dot[..],
            wide.clone(),
        ));
        cases.push((format!("a lone m, {cap:?}"), &stray[..], wide.clone()));
        cases.push((
            format!("a dotted line, {cap:?}"),
            &dashed_line[..],
            Stroke {
                dash_array: vec![0.0, 20.0],
                ..wide
            },
        ));
    }

    for (what, commands, stroke) in cases {
        let list = scene(commands, stroke);
        // Two scales: a dot's diameter is a width, and a width is resolved against the
        // device, so one scale cannot tell a constant from something that tracks it.
        for scale in [1.0, 2.5] {
            let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
            let cpu = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("supported");
            let gpu = gpu().rasterize(&list, target).expect("supported");
            // Three times the usual differing-channel bound, and nothing else loosened.
            // Six discs 20 units across on a 200-unit page are almost entirely antialiased
            // edge, where the two rasterisers legitimately differ by a level or two: this
            // scene measures 1.36% where the basic scene measures 0.08%. The mean and the
            // worst tile are what catch a mark that is missing or in the wrong place, and
            // deleting either backend's handling of §8.5.3.2 fails this on the *mean*: 17.91
            // against 0.5 for the dotted line, and 1.49 for a single dot.
            assert_within(
                &format!("{what} at scale {scale}"),
                raster_compare::compare(&cpu, &gpu).expect("same size"),
                MAX_DIFFERING_FRACTION * 3.0,
            );
        }
    }
}

/// §8.5.3.2's dot marks this rasteriser too, at a width no rasteriser can measure.
///
/// The scene above draws its discs 20 units across, where every backend can see them. What
/// none of them could see is the same mark under a device pixel: its area goes as the
/// *square* of the width, so at a tenth of a pixel it is eight thousandths of one, and
/// §10.7.4 forbids the outcome by name.
///
/// > This ensures that no shape ever disappears as a result of unfavourable placement relative
/// > to the device pixel grid, as might happen with other possible scan conversion rules.
///
/// **A cross-backend comparison cannot gate this and that is why the assertion is absolute.**
/// One lost pixel out of forty thousand moves no differing-channel fraction, so the quantity
/// checked here is the raster's own ink against the mark's own area — the same reading
/// `render-raster/tests/sub_pixel_coverage.rs` takes of the other two rasterisers.
///
/// The mark lands in one device pixel (`pdf_render::point_mark`), so what an eight-bit raster
/// can hold is the mark's area quantised to a level, and the least it can hold at all is one
/// level: below a width of `0.0707` the area is under that and the ink stops tracking it.
#[test]
fn a_sub_pixel_dot_marks_the_devices_raster() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, LineCap, Paint, Path, PathCommand, Point, Size,
        Stroke, Transform,
    };
    use std::sync::Arc;

    /// One level of an eight-bit raster, which is what a mark stated in one pixel is held to.
    const ONE_LEVEL: f32 = 1.0 / 255.0;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    for width in [0.2_f32, 0.1, 0.05, 0.01] {
        let mut path = Path::new();
        // A whole number at scale 1 is a device pixel's *corner*, which is the placement the
        // clause names and the one this mark used to be lost at.
        path.push(PathCommand::MoveTo(Point::new(100.0, 100.0)));
        path.push(PathCommand::Close);
        let mut list = DisplayList::new(Size::new(200.0, 200.0));
        list.push(Command::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width,
                cap: LineCap::Round,
                ..Stroke::default()
            },
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
        let raster = gpu().rasterize(&list, target).expect("supported");
        let ink: f32 = raster
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| f32::from(255 - pixel[0]) / 255.0)
            .sum();
        assert!(
            ink > 0.0,
            "§10.7.4: no shape ever disappears, and a {width}-unit dot did on the device"
        );
        let area = core::f32::consts::PI * width * width / 4.0;
        let expected = area.max(ONE_LEVEL);
        assert!(
            (ink - expected).abs() <= ONE_LEVEL,
            "a {width}-unit dot drew {ink:.5} of ink where its own area is {area:.5}, which is \
             more than one level of 255 from the {expected:.5} a raster can state"
        );
    }
}

/// A clip that admits nothing admits nothing on both backends: ISO 32000-2 §8.5.4.
///
/// The empty clipping path is the third shape in this file that each rasteriser answers for
/// itself and answers differently: `tiny-skia` refuses an empty path outright, where `kurbo`
/// clips to an empty region. Both are conventions, and only one of them is §8.5.4's answer —
/// the region a clip admits is "the same area that would be filled by the f operator", which
/// for a path §8.5.3.3.1 has disregarded down to nothing is no area at all.
///
/// The scene pairs the empty clip with an ordinary one covering a quarter of the page, so
/// that a backend which dropped *every* clipped command would pass the first half and fail
/// the second. `render-cpu/tests/all/empty_clip.rs` pins the absolute answer, ink 0 against 2500;
/// this pins the two backends to the same one.
#[test]
fn cpu_and_gpu_agree_on_a_clip_that_admits_nothing() {
    use pdf_render::{
        BlendMode, Clip, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Size, Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = 200.0_f32;
    let rectangle = |from: Point, to: Point| {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(from));
        path.push(PathCommand::LineTo(Point::new(to.x, from.y)));
        path.push(PathCommand::LineTo(to));
        path.push(PathCommand::LineTo(Point::new(from.x, to.y)));
        path.push(PathCommand::Close);
        path
    };

    let scene = |clip_path: Path| {
        let mut list = DisplayList::new(Size::new(page, page));
        let clip = list
            .add_clip(Clip {
                path: clip_path,
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("one clip is within the limit");
        list.push(Command::Fill {
            path: Arc::new(rectangle(Point::new(0.0, 0.0), Point::new(page, page))),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::BLACK),
            clip: Some(clip),
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };

    let quarter = rectangle(Point::new(0.0, 0.0), Point::new(page / 2.0, page / 2.0));
    for (what, list) in [
        ("an empty clip", scene(Path::new())),
        ("a clip that admits a quarter of the page", scene(quarter)),
    ] {
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        assert_within_tolerance(
            what,
            raster_compare::compare(&cpu, &gpu).expect("same size"),
        );
    }
}

/// A fill with no area draws the same on both backends: ISO 32000-2 §10.7.4.
///
/// The third instance of the shape the two scenes above guard, and the reason it is here
/// rather than only in `render-cpu`'s pixel test. "A shape shall be scan-converted by painting
/// any pixel whose half-open square region intersects the shape … This ensures that no shape
/// ever disappears", and a subpath with no extent along one axis has zero area, so *both*
/// rasterisers compute zero coverage for it and both drew nothing — a page of ruling lines
/// written as `848 1085 10159 0 re f` came out blank on either backend, and a cross-backend
/// comparison agreeing about nothing is what trap 2 is for.
///
/// `pdf_render::collapsed` builds the mark, so what this checks is that both backends *ask*:
/// the geometry is shared and the width is `thinnest_line`'s, so a difference here can only be
/// one backend skipping the rule. Two scales, because the mark's width is a reciprocal of the
/// scale and one scale cannot tell a reciprocal from a constant.
#[test]
fn cpu_and_gpu_agree_on_a_fill_with_no_area() {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Size,
        Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = 200.0_f32;
    let mut list = DisplayList::new(Size::new(page, page));
    // A grid: horizontal rules written as zero-height rectangles and vertical ones as
    // zero-width, so that both axes of the rule are drawn and a backend implementing one of
    // them shows up as a half-drawn page.
    for step in 1..8 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "test code: the loop counter is under ten"
        )]
        let at = step as f32 * 25.0;
        let mut row = Path::new();
        row.push(PathCommand::MoveTo(Point::new(20.0, at)));
        row.push(PathCommand::LineTo(Point::new(180.0, at)));
        row.push(PathCommand::Close);
        let mut column = Path::new();
        column.push(PathCommand::MoveTo(Point::new(at, 20.0)));
        column.push(PathCommand::LineTo(Point::new(at, 180.0)));
        column.push(PathCommand::Close);
        for path in [row, column] {
            list.push(Command::Fill {
                path: Arc::new(path),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::BLACK),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
    }

    for scale in [1.0, 2.5] {
        let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        // A page of nothing but one-pixel marks is a page of nothing but antialiased edge,
        // which is what the loosened differing-channel bound is for — and it is the same
        // three-fold loosening `cpu_and_gpu_agree_on_the_thinnest_line_the_device_draws`
        // takes for the same reason. Deleting either backend's call to the rule fails this
        // on the *mean*, which is the threshold that catches a mark that is not there.
        assert_within(
            &format!("a grid of flat fills at scale {scale}"),
            raster_compare::compare(&cpu, &gpu).expect("same size"),
            MAX_DIFFERING_FRACTION * 3.0,
        );
    }
}

/// A *clip* with no area admits the same pixels on both backends: ISO 32000-2 §10.7.4.
///
/// The test above is the fill; this is the clause's other half — "For clipping, the clipping
/// region consists of the set of pixels that would be included by a fill operation" — and the
/// two were answered differently for the whole of this tree's life: the fill painted its row
/// and the clip of the same rectangle admitted nothing (ADR 1060, ADR 1064). Each backend
/// builds the region from `pdf_render::clip_region`, so what this checks is that both of them
/// *ask*, on geometry neither of them decides.
///
/// The grid is the fill test's, clipped instead of filled, so the two pages are the same
/// picture reached two ways and a backend skipping the rule comes out blank rather than
/// slightly different. Two scales, for the reason the fill test gives.
#[test]
fn cpu_and_gpu_agree_on_a_clip_with_no_area() {
    use pdf_render::{
        BlendMode, Clip, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Size, Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = 200.0_f32;
    let whole = {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        path.push(PathCommand::LineTo(Point::new(page, 0.0)));
        path.push(PathCommand::LineTo(Point::new(page, page)));
        path.push(PathCommand::LineTo(Point::new(0.0, page)));
        path.push(PathCommand::Close);
        Arc::new(path)
    };
    let mut list = DisplayList::new(Size::new(page, page));
    for step in 1..8 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "test code: the loop counter is under ten"
        )]
        let at = step as f32 * 25.0;
        let mut rules = Path::new();
        rules.push(PathCommand::MoveTo(Point::new(20.0, at)));
        rules.push(PathCommand::LineTo(Point::new(180.0, at)));
        rules.push(PathCommand::Close);
        rules.push(PathCommand::MoveTo(Point::new(at, 20.0)));
        rules.push(PathCommand::LineTo(Point::new(at, 180.0)));
        rules.push(PathCommand::Close);
        let clip = list
            .add_clip(Clip {
                path: rules,
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("a clip");
        list.push(Command::Fill {
            path: Arc::clone(&whole),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::BLACK),
            clip: Some(clip),
            mask: None,
            blend: BlendMode::Normal,
        });
    }

    for scale in [1.0, 2.5] {
        let target = TargetSpec::for_page(&list, scale, GENEROUS).expect("valid target");
        let cpu = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");
        let gpu = gpu().rasterize(&list, target).expect("supported");
        // The same loosening the fill test takes, for the same reason: a page of nothing but
        // one-pixel marks is a page of nothing but antialiased edge.
        assert_within(
            &format!("a grid of flat clips at scale {scale}"),
            raster_compare::compare(&cpu, &gpu).expect("same size"),
            MAX_DIFFERING_FRACTION * 3.0,
        );
    }
}

/// A clipping region that is the **union** of two fills is refused here, by name.
///
/// §10.7.4 defines the region by the fill — "For clipping, the clipping region consists of the
/// set of pixels that would be included by a fill operation" — and §8.5.4 says the same from the
/// operator's side. A path that encloses an area *and* rules a line is filled as both, under two
/// different rules, so its region is a union; `push_clip_layer` takes one path and one rule, and
/// compositing a second layer `DestIn` needs the layer read back, which a scene under composition
/// cannot do. `render-cpu` composes the union into its own mask and this backend says what it
/// cannot state, so the frame falls back rather than admitting the square without its whiskers
/// (ADR 1231).
///
/// The control is the same square with the rule taken out, which this backend draws.
#[test]
fn a_clip_whose_region_is_a_union_of_two_fills_is_refused_and_the_square_alone_is_drawn() {
    use pdf_render::{
        BlendMode, Clip, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
        Size, Transform,
    };
    use std::sync::Arc;

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let page = 64.0_f32;
    let scene = |with_a_rule: bool| {
        let mut clip_path = Path::new();
        for command in [
            PathCommand::MoveTo(Point::new(10.0, 10.0)),
            PathCommand::LineTo(Point::new(40.0, 10.0)),
            PathCommand::LineTo(Point::new(40.0, 40.0)),
            PathCommand::LineTo(Point::new(10.0, 40.0)),
            PathCommand::Close,
        ] {
            clip_path.push(command);
        }
        if with_a_rule {
            for command in [
                PathCommand::MoveTo(Point::new(5.0, 20.5)),
                PathCommand::LineTo(Point::new(60.0, 20.5)),
                PathCommand::LineTo(Point::new(60.0, 20.5)),
                PathCommand::LineTo(Point::new(5.0, 20.5)),
                PathCommand::Close,
            ] {
                clip_path.push(command);
            }
        }
        let mut list = DisplayList::new(Size::new(page, page));
        let clip = list
            .add_clip(Clip {
                path: clip_path,
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("a clip");
        let mut whole = Path::new();
        for command in [
            PathCommand::MoveTo(Point::new(0.0, 0.0)),
            PathCommand::LineTo(Point::new(page, 0.0)),
            PathCommand::LineTo(Point::new(page, page)),
            PathCommand::LineTo(Point::new(0.0, page)),
            PathCommand::Close,
        ] {
            whole.push(command);
        }
        list.push(Command::Fill {
            path: Arc::new(whole),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::BLACK),
            clip: Some(clip),
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };

    let refused = scene(true);
    let target = TargetSpec::for_page(&refused, 1.0, GENEROUS).expect("valid target");
    let error = gpu()
        .rasterize(&refused, target)
        .expect_err("a clipping region that is a union of two fills is refused");
    assert!(
        format!("{error}").contains("union of two fills"),
        "the refusal names what it refused, was: {error}"
    );

    let drawn = scene(false);
    let target = TargetSpec::for_page(&drawn, 1.0, GENEROUS).expect("valid target");
    gpu()
        .rasterize(&drawn, target)
        .expect("an ordinary clip is drawn");
}

/// A stencil's edges smooth without pulling the painted colour towards black.
///
/// ISO 32000-2 §8.9.6.2's last sentence, which is a `shall` and is about a different noun
/// from the one it is easy to read it as:
///
/// > If image interpolation (see 8.9.5.3, "Image interpolation") is requested during stencil
/// > masking, the effect shall be to smooth the edges of the mask, not to interpolate the
/// > painted colour values.
///
/// A stencil decodes to the fill colour where its bits mark and `[0, 0, 0, 0]` where they do
/// not, so what a filter does with those four components decides which of the two the clause
/// names happens. Premultiplied, the cleared samples contribute nothing but their zero
/// coverage and every partly covered pixel carries the painted colour exactly; straight, the
/// black those samples are stored with is averaged into the colour and the whole edge comes
/// out half dark. `pdf_render::Image::average_block` states the same rule for the reduction
/// this crate performs itself.
///
/// **This scene exists because every other image in this suite is opaque**, and on an opaque
/// raster the two filters are the same arithmetic — so the rule had nothing holding it in any
/// backend. `render-raster`'s `filtered_edge_colour` example prints this scene's partly covered
/// pixels for all three rasterisers (ADR 0697), and `render-raster/tests/masked_image_edge.rs`
/// holds the third to the same answer through the whole pipeline (ADR 1287).
#[test]
fn cpu_and_gpu_smooth_a_stencils_edges_without_darkening_its_colour() {
    use pdf_render::{BlendMode, Command, DisplayList, Image, Size, Transform};

    /// The colour the marked samples carry, and the one every partly covered pixel owes back.
    const PAINTED: [u8; 4] = [255, 0, 0, 255];

    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut data = Vec::with_capacity(4 * 4 * 4);
    for row in 0..4u32 {
        for column in 0..4u32 {
            if (row + column) % 2 == 0 {
                data.extend_from_slice(&PAINTED);
            } else {
                data.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    let mut list = DisplayList::new(Size::new(200.0, 200.0));
    list.push(Command::Image {
        image: Image {
            width: 4,
            height: 4,
            data: data.into(),
            // §8.9.5.3's entry, which is the condition the sentence above is stated under.
            interpolate: true,
            // §11.6.4.2: a stencil's alpha is its shape, "1.0 for painted areas and 0.0 for
            // masked areas", which is what this fixture's alternating samples are.
            sample_alpha: pdf_render::SampleAlpha::Shape,
            layout: pdf_render::SampleLayout::Rgba,
        }
        .into(),
        transform: Transform::scale(160.0, 160.0).then(Transform::translate(20.0, 20.0)),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });

    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    // `Medium::NONE` on both, so what is read back is the mark's own colour rather than the
    // mark composited over a background, which would hide the difference inside the blend.
    let cpu = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    let gpu = gpu()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");

    for (name, raster) in [("cpu", &cpu), ("gpu", &gpu)] {
        let mut partly_covered = 0u32;
        for row in 20..180u32 {
            for x in 20..180u32 {
                let at = ((row * raster.width + x) * 4) as usize;
                let pixel = [
                    raster.data[at],
                    raster.data[at + 1],
                    raster.data[at + 2],
                    raster.data[at + 3],
                ];
                // A fully covered or fully clear pixel says nothing about the filter.
                if pixel[3] <= 24 || pixel[3] >= 232 {
                    continue;
                }
                partly_covered += 1;
                assert!(
                    pixel[0] >= 250 && pixel[1] <= 4 && pixel[2] <= 4,
                    "{name}: a smoothed stencil edge at ({x}, {row}) is the painted colour at \
                     partial coverage, not {pixel:?}"
                );
            }
        }
        // A backend that filtered nothing at all would have no partly covered pixel to check,
        // and would pass the loop above vacuously.
        assert!(
            partly_covered > 1000,
            "{name}: the scene has to be filtered for this test to measure anything, and only \
             {partly_covered} pixels came out partly covered"
        );
    }
}

/// `issue10572.pdf`'s stripes, reduced to one column: an axis 1 800 units long under a flipping
/// pattern matrix, `/Domain [-6 6]` as twenty-four hard stripes, a rectangle showing `t` from 0
/// to 3. `render-cpu`'s `stripe_rows.rs` holds the CPU oracle to the exact rows on the same shape.
fn stripe_column(axis: (f32, f32), extend: (bool, bool)) -> pdf_render::DisplayList {
    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Ramp,
        Shading, ShadingKind, Size, Transform,
    };
    let mut list = DisplayList::new(Size::new(20.0, 470.0));
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(2.0, 10.0)));
    path.push(PathCommand::LineTo(Point::new(18.0, 10.0)));
    path.push(PathCommand::LineTo(Point::new(18.0, 460.0)));
    path.push(PathCommand::LineTo(Point::new(2.0, 460.0)));
    path.push(PathCommand::Close);
    let breaks: Vec<f32> = (1..24_u8).map(|k| f32::from(k) / 24.0).collect();
    // The last stripe owns the domain's top: §7.10.4 closes a stitching function's last
    // subdomain on the right.
    let ramp = Ramp::sample_across(&breaks, |at| {
        let stripe = (1..24_u8).filter(|k| at >= f32::from(*k) / 24.0).count();
        if stripe % 2 == 0 {
            Color::rgb(0.0, 1.0, 0.0)
        } else {
            Color::rgb(0.0, 0.0, 1.0)
        }
    });
    list.push(Command::Fill {
        path: std::sync::Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Shading(std::sync::Arc::new(Shading {
            background: None,
            anti_alias: false,
            kind: std::sync::Arc::new(ShadingKind::Axial {
                start: Point::new(0.0, axis.0),
                end: Point::new(0.0, axis.1),
                ramp,
                extend,
            }),
            transform: Transform::new(1.0, 0.0, 0.0, -1.0, 2.0, 460.0),
        })),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

/// The rows of the column's middle where the colour changes between green and blue.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "row and column indices of a raster at most 160 by 3 760 pixels"
)]
fn stripe_boundaries(raster: &pdf_render::Raster, scale: u32) -> Vec<u32> {
    let x = 10 * scale;
    let green = |row: u32| {
        let at = ((row * raster.width + x) * 4) as usize;
        raster.data[at + 1] > raster.data[at + 2]
    };
    // Two rows in from the rectangle's edges, where its own antialiasing lives.
    ((10 * scale + 3)..(460 * scale - 2))
        .filter(|row| green(*row) != green(row - 1))
        .collect()
}

/// §8.7.4.5.3's `/Extend` says what is painted *past* an end and nothing about the colours
/// between, so the stripes of a shading land on the same rows whichever pair it states — and
/// within half of Vello's ramp texel of the rows the file gives (ADR 1387).
///
/// Vello bakes a gradient into 512 texels and reads texel `round(t · 511)`, so a boundary here
/// can be up to half a texel — 1 800 / 1 022 units of this axis, 14 rows at 8× — from the row
/// exact arithmetic gives: that is the bound, and the CPU oracle is held to the row itself. A
/// ramp compressed at a non-extended end moved boundaries across a texel, so the four pairs
/// disagreed at every scale and one boundary sat 16 rows off at 8×.
#[test]
fn a_stripe_boundary_is_where_the_file_puts_it_whatever_extend_says() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut rasterizer = gpu();
    for scale in [1_u32, 2, 4, 8] {
        // Rows 85, 160, 235, 310 and 385 at 1×: t = 0.5, 1.0, …, 2.5, from the file's numbers.
        let exact: Vec<u32> = (13..18_u32).map(|k| (75 * k - 890) * scale).collect();
        let half_texel = 1800.0 / 1022.0 * f64::from(scale);
        let mut first: Option<Vec<u32>> = None;
        for extend in [(true, true), (false, false), (false, true), (true, false)] {
            let list = stripe_column((-900.0, 900.0), extend);
            let target =
                TargetSpec::for_page(&list, scale_of(scale), GENEROUS).expect("valid target");
            let raster = rasterizer.rasterize(&list, target).expect("supported");
            let found = stripe_boundaries(&raster, scale);
            assert_eq!(
                found.len(),
                exact.len(),
                "{extend:?} at {scale}×: {found:?}"
            );
            for (row, wanted) in found.iter().zip(&exact) {
                let off = (f64::from(*row) - f64::from(*wanted)).abs();
                assert!(
                    off <= half_texel + 1.0,
                    "{extend:?} at {scale}×: a boundary at row {row} is {off} rows from {wanted}, \
                     past half a ramp texel ({half_texel:.2})"
                );
            }
            match &first {
                None => first = Some(found),
                Some(rows) => assert_eq!(
                    &found, rows,
                    "{extend:?} at {scale}×: /Extend moved the stripes between the ends"
                ),
            }
        }
    }
}

/// Both of a shortened axis's non-extended ends are cut, each within half a ramp texel of its
/// row, and nothing past either is painted — the far end being the one a hard stop at 1 cannot
/// express in Vello's ramp, which is why `render_gpu::shading` places that pair just below 1.
#[test]
fn both_non_extended_ends_are_cut_on_the_gpu() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut rasterizer = gpu();
    // Pattern y 150..300 is page y 310..160, so device rows 160·s and 310·s.
    let list = stripe_column((150.0, 300.0), (false, false));
    for scale in [1_u32, 2, 4, 8] {
        let target = TargetSpec::for_page(&list, scale_of(scale), GENEROUS).expect("valid target");
        let raster = rasterizer.rasterize(&list, target).expect("supported");
        let x = 10 * scale;
        let painted = |row: u32| {
            let at = ((row * raster.width + x) * 4) as usize;
            !(raster.data[at] == raster.data[at + 1] && raster.data[at + 1] == raster.data[at + 2])
        };
        let first = (0..raster.height)
            .find(|row| painted(*row))
            .expect("a painted row");
        let past = (0..raster.height)
            .rev()
            .find(|row| painted(*row))
            .expect("a painted row")
            + 1;
        // 150 units of axis over 512 texels: half a texel is 150 / 1022 units.
        let half_texel = 150.0 / 1022.0 * f64::from(scale) + 1.0;
        for (what, row, wanted) in [("start", first, 160 * scale), ("end", past, 310 * scale)] {
            let off = (f64::from(row) - f64::from(wanted)).abs();
            assert!(
                off <= half_texel,
                "{what} at {scale}×: cut at row {row}, {off} rows from {wanted}"
            );
        }
    }
}

/// A small integer scale as the `f32` a target takes; exact for every scale these tests use.
#[expect(
    clippy::expect_used,
    reason = "test code: a scale past u16 is a mistake in the test itself"
)]
fn scale_of(scale: u32) -> f32 {
    f32::from(u16::try_from(scale).expect("a small scale"))
}

/// **A target past the adapter's side is refused by name, before the device is asked to make it**
/// (review 2479, K07; ADR 8286). wgpu answers a texture past `max_texture_dimension_2d` with a validation
/// error, and its default handler for one panics inside the device call; the expected value is
/// the device's own limit, read from the context this test draws with.
#[test]
fn a_target_past_the_adapter_s_side_is_refused_by_name() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut backend = gpu();
    let side = backend.context().max_texture_side();
    let list = test_scenes::basic();
    let mut target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("A4 target is valid");
    target.width = side + 1;
    target.height = 1;
    let refused = backend.rasterize(&list, target);
    assert_eq!(
        refused.err(),
        Some(render_gpu::GpuRasterError::PastTheDevice {
            width: side + 1,
            height: 1,
            limit: "max_texture_dimension_2d",
            allowed: u64::from(side),
        })
    );
    assert_eq!(
        backend.context().take_uncaptured(),
        None,
        "the device was never asked"
    );
}
