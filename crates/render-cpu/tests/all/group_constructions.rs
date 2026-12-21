//! The two group constructions ADR 0327 gives the oracle, each against the clause's own
//! arithmetic where the page's blend and averaging are concerned, and against the scene's
//! own sixteen-corner space where an absolute level is.
//!
//! `CLAUDE.md` keeps `render-cpu` as the correctness oracle, and neither construction is
//! drawn by the other two backends — both refuse each by name, and the refusals are tested
//! against these same scenes in their own suites — so the numbers here are established
//! against ISO 32000-2's formulas rather than against any renderer:
//!
//! - **§11.4.6 on the group's own backdrop.** "In a knockout group, each individual element
//!   shall be composited with the group's initial backdrop rather than with the stack of
//!   preceding elements in the group", and for a non-isolated group that backdrop is the
//!   page — "[a] non-isolated knockout group composites its topmost enclosing element with
//!   the group's backdrop."
//! - **§11.6.6's group blending colour space.** "all blending and compositing computations
//!   shall be done in that space" (§11.7.2), with the pair of element lists resolved
//!   through the space's grid before the group is painted.
//!
//! Each fixture keeps a **fractional-coverage** pixel beside the full-coverage ones,
//! because that is where a wrong construction hides (HANDOVER trap 2), and both tests were
//! confirmed to fail with the construction replaced: the knockout scene draws its first
//! element blue instead of black on the transparent-backdrop substitute, and the blending
//! scene draws 127 instead of 76 with the pair collapsed to one RGB list.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: explanatory panics are the intended failure mode, and the \
              arithmetic is on a 100-unit page and 0..=255 levels, where nothing overflows \
              and the truncating casts are the rounding"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Raster, Rasterizer, Size, TargetSpec,
    Transform,
};
use render_cpu::CpuRasterizer;

/// Pixel budget for a target; far above the 100×100 page.
const GENEROUS: u64 = 1 << 24;

fn render(list: &DisplayList) -> Raster {
    let target = TargetSpec::for_page(list, 1.0, GENEROUS).expect("a 100x100 target");
    CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the oracle draws both constructions")
}

fn pixel(raster: &Raster, x: u32, y: u32) -> [u8; 4] {
    let index = ((y as usize) * (raster.width as usize) + (x as usize)) * 4;
    let bytes = &raster.data[index..index + 4];
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

fn assert_close(what: &str, got: [u8; 4], want: [u8; 4], tolerance: i32) {
    assert!(
        got.iter()
            .zip(want)
            .all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= tolerance),
        "{what}: drew {got:?}, and the clause's arithmetic gives {want:?}"
    );
}

/// §11.4.6's two stages per element, against the group's own backdrop.
///
/// # The arithmetic, from the clause
///
/// [`test_scenes::knockout_group_on_its_own_backdrop`] carries the geometry. The page is
/// opaque red, `B = (1, 0, 0)`. Element 1 is an opaque **blue** fill under `Multiply`;
/// §11.3.5.2's Multiply is the componentwise product, so its stage-a) composite is
/// `E₁ = B × blue = (0, 0, 0)` — black, which only exists because the element blends with
/// the *page* and not with §11.4.5's transparency. Element 2 is **green at opacity 0.3**
/// under Normal, so `E₂ = 0.7 × B + 0.3 × green = (0.7, 0.3, 0)` — `(178.5, 76.5, 0)` in
/// eight bits. Stage b) weights by each element's shape:
///
/// ```text
/// P₁ = (1 − f₁) × B  + f₁ × E₁      →  black inside element 1, red outside
/// P₂ = (1 − f₂) × P₁ + f₂ × E₂      →  E₂ wherever element 2's shape is 1,
///                                       *including* over element 1's black
/// ```
///
/// The knockout is the second line: within its shape, element 2 replaces what element 1
/// left — even though element 2 is translucent, its stage-a) composite against `B` is what
/// lands, not a blend with the accumulation.
///
/// # The half-covered pixel, where wrong constructions agree with none of this
///
/// Element 2's left edge sits at x = 30.5, so device column 30 has shape `f₂ = ½` over
/// element 1's black: `P' = ½ × (0,0,0) + ½ × (178.5, 76.5, 0) = (89, 38, 0)`. Ordinary
/// source-over of the object onto the accumulation gives `(0, 38, 0)` there — no red at
/// all, 89 of 255 away — and the transparent-backdrop staged pair (`DestOut` then `Plus`,
/// right for an *isolated* knockout group) has no `B` term anywhere, so element 1 would
/// come out blue rather than black. Both failures were confirmed by substituting each
/// construction in turn.
#[test]
fn a_knockout_groups_element_composites_with_the_groups_own_backdrop() {
    let raster = render(&test_scenes::knockout_group_on_its_own_backdrop());

    // Device y = 100 − page y. Element 1 covers device rows 40..90, element 2 rows 20..70.
    assert_close(
        "element 1 alone: Multiply against the page, not against transparency",
        pixel(&raster, 15, 85),
        [0, 0, 0, 255],
        1,
    );
    assert_close(
        "the overlap: element 2's composite with B replaces element 1's",
        pixel(&raster, 45, 55),
        [178, 76, 0, 255],
        1,
    );
    assert_close(
        "element 2 alone: the same stage-a) composite",
        pixel(&raster, 70, 30),
        [178, 76, 0, 255],
        1,
    );
    assert_close(
        "outside both, the page is untouched",
        pixel(&raster, 5, 5),
        [255, 0, 0, 255],
        0,
    );
    assert_close(
        "half a shape keeps half the accumulation and takes half of E₂",
        pixel(&raster, 30, 55),
        [89, 38, 0, 255],
        2,
    );
}

/// A solid fill of an axis-aligned rectangle, at the given colour and constant alpha.
fn fill(bounds: [f32; 4], colour: Color) -> Command {
    Command::Fill {
        path: Arc::new(test_scenes::rect(
            bounds[0], bounds[1], bounds[2], bounds[3],
        )),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// §11.4.6's knockout rule under the Normal blend function, calibrated against §11.3.3: a
/// translucent element of a knockout group shows the group's *initial* backdrop through it,
/// not the element it overlaps.
///
/// # Why this group is drawn as an isolated one
///
/// A `/K true` group all of whose elements paint Normal is §11.4.4 NOTE 3's collapse — the
/// backdrop is composited in and removed again exactly — so `pdf-model` emits it as
/// §11.4.5's isolated group with `knockout` set (`transparency::knockout::knockout_construction`), and
/// the final composite over the page is `(1 − w) × P + w × buffer`. Under `ca = 1` composited
/// back onto its own backdrop that is identical to §11.4.6's own-backdrop form for the same
/// page, which is why the reachable knockout member is drawn on three backends rather than
/// on the oracle alone. This fixture is that group built by hand — `isolated: true,
/// knockout: true`, two bare fills — over an opaque **green** page `P = (0, 255, 0)`.
///
/// # The arithmetic, from the clause
///
/// The lower element is opaque **red** on `x ∈ [0, 60]`, the upper is **blue at ca ½** on
/// `x ∈ [40, 100]`, both under Normal. §11.4.6 composites each element with the group's
/// initial backdrop "rather than with the stack of preceding elements in the group", so
/// where the upper's shape is 1.0 it **knocks the lower out entirely**: the overlap holds
/// the upper's stage-a) composite `½ × blue + ½ × P`, the same value it holds where there is
/// no lower element at all.
///
/// ```text
/// lower only : red                       = (255,   0,   0)
/// upper only : ½ blue + ½ green over P   = (  0, 127, 127)
/// overlap    : ½ blue + ½ green          = (  0, 127, 127)   ← the page, not the red
/// ```
///
/// # Where a non-knockout construction disagrees (HANDOVER trap 2)
///
/// Ordinary source-over — the upper composited onto the **accumulation** rather than the
/// initial backdrop — reads the lower through at the overlap: `½ × blue + ½ × red =
/// (127, 0, 127)`, red where the clause has none and no green at all. The overlap is the
/// pixel that discriminates the two models, and it was confirmed to fail with `knockout`
/// cleared: the overlap then draws `(127, 0, 127)`.
#[test]
fn a_translucent_knockout_element_shows_the_initial_backdrop_not_the_element_below() {
    let green = Color {
        r: 0.0,
        g: 1.0,
        b: 0.0,
        a: 1.0,
    };
    let red = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let blue_half = Color {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 0.5,
    };

    let mut list = DisplayList::new(Size {
        width: 100.0,
        height: 100.0,
    });
    list.push(fill([0.0, 0.0, 100.0, 100.0], green));
    list.push(Command::Group {
        commands: vec![
            fill([0.0, 0.0, 60.0, 100.0], red),
            fill([40.0, 0.0, 100.0, 100.0], blue_half),
        ],
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
        isolated: true,
        knockout: true,
        alpha_is_shape: false,
        blending: None,
    });
    let raster = render(&list);

    assert_close(
        "the lower element alone: opaque red",
        pixel(&raster, 20, 50),
        [255, 0, 0, 255],
        1,
    );
    assert_close(
        "the upper element alone: half its blue over the green page",
        pixel(&raster, 80, 50),
        [0, 127, 127, 255],
        2,
    );
    assert_close(
        "the overlap: the upper knocks the lower out and composites with the page, \
         not with the red below it",
        pixel(&raster, 50, 50),
        [0, 127, 127, 255],
        2,
    );
}

/// A bare knockout element whose clip cuts it replaces the accumulation within its clip and
/// nowhere else (ISO 32000-2 §11.4.6, §8.5.4).
///
/// §11.4.6: "each individual element shall be composited with the group's initial backdrop
/// rather than with the stack of preceding elements in the group", and §8.5.4 makes the clip
/// part of what the element's shape is. Two fills of the whole page at red ½, the first
/// clipped to `x ∈ [15.5, 21.1]` and the second to `x ∈ [18.5, 24.1]`, over white: where the
/// second's clip admits it, the first is knocked out and the pixel is one layer of red ½,
/// `(255, 128, 128)`; where only the first's does, the first stands at the same value.
///
/// Column 17 is the discriminating pixel: inside the first clip and outside the second, and
/// within a pixel and a half of the second's edge. Drawn as Porter-Duff Source through the
/// clip mask, the second element scaled its source by the mask there instead of interpolating
/// by it, and cleared the first to the white page underneath — `(255, 255, 255)`.
#[test]
fn a_clipped_knockout_element_replaces_nothing_outside_its_clip() {
    let white = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    let red_half = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 0.5,
    };
    let mut list = DisplayList::new(Size {
        width: 100.0,
        height: 100.0,
    });
    list.push(fill([0.0, 0.0, 100.0, 100.0], white));
    let mut clipped = |x0: f32, x1: f32| {
        let clip = list
            .add_clip(pdf_render::display_list::Clip {
                path: test_scenes::rect(x0, 30.0, x1, 71.0),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("two clips fit");
        let mut element = fill([0.0, 0.0, 100.0, 100.0], red_half);
        element.set_clip(Some(clip));
        element
    };
    let elements = vec![clipped(15.5, 21.1), clipped(18.5, 24.1)];
    list.push(Command::Group {
        commands: elements,
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
        isolated: true,
        knockout: true,
        alpha_is_shape: false,
        blending: None,
    });
    let raster = render(&list);
    assert_close(
        "the first element where the second's clip does not reach",
        pixel(&raster, 17, 50),
        [255, 128, 128, 255],
        2,
    );
    assert_close(
        "the second element, which knocks the first out",
        pixel(&raster, 20, 50),
        [255, 128, 128, 255],
        2,
    );
    assert_close(
        "outside both clips",
        pixel(&raster, 30, 50),
        [255, 255, 255, 255],
        1,
    );
}

/// §11.6.6's group blending colour space: the pair composites in ink and resolves once.
///
/// # The arithmetic
///
/// [`test_scenes::group_in_its_own_blending_space`] carries the geometry: paper, and
/// registration black at constant alpha ½ over it, inside a group whose space is the
/// sixteen-corner process-ink cube, on a page that states no space at all. Per §11.3.4 the
/// composite happens per component **in the group's space**, so the covered pixels hold
/// half of each of the four inks, and the conversion out — the multilinear cube at
/// `(½, ½, ½, ½)` — is the mean of its sixteen corners: `(76.0, 66.1, 63.9)` of 255.
/// Converting each colour first and compositing on the device gives `127.5` instead, which
/// is ADR 0251's 51-of-255 gap and what this pixel fails with when the pair is drawn as
/// one RGB list.
///
/// # The half-covered pixel
///
/// The inner fill's right edge sits at x = 80.5, so device column 80 has coverage ½ and
/// carries a quarter of each ink; the expectation is the same grid evaluated at
/// `(¼, ¼, ¼, ¼)`, computed from the scene's own space rather than copied from any output.
/// That is the conversion the backend resolves through, so the pixel is also held to a figure
/// derived by hand, as the half-ink pixel is held to ADR 0251's 76.0.
///
/// # The quarter-ink figure, by hand
///
/// The multilinear cube weights a corner holding *n* of the four inks by `(¼)ⁿ(¾)⁴⁻ⁿ`:
/// 81, 27, 9, 3 and 1 of 256 for *n* = 0 to 4. The scene's corners
/// (`test_scenes`' `PROCESS_INKS`, the fixture's own press) sum by *n* to paper's
/// `(255, 255, 255)`, the four single inks' `(526, 446, 411)`, the six pairs' `(347, 284, 298)`,
/// the four triples' `(88, 73, 59)` and registration's `(0, 0, 0)`. So red is
/// `(81·255 + 27·526 + 9·347 + 3·88) / 256` = 38 244 / 256 = 149.4, green 35 472 / 256 =
/// 138.6 and blue 34 611 / 256 = 135.2: `(149, 139, 135)` of 255. These move if the press's
/// corners do, and with nothing else.
#[test]
fn a_group_with_its_own_blending_space_composites_in_it() {
    let list = test_scenes::group_in_its_own_blending_space();
    // The space the scene itself states, read back off the display list so the expected
    // values below are the same grid the backend resolves through.
    let space = list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Group {
                blending: Some(pair),
                ..
            } => match pair.as_ref() {
                pdf_render::GroupBlending::FourComponents { space, .. } => Some(space.clone()),
                pdf_render::GroupBlending::OneComponent { .. }
                | pdf_render::GroupBlending::ThreeComponents { .. } => None,
            },
            _ => None,
        })
        .expect("the scene states a group blending space");
    let raster = render(&list);

    let level = |value: f32| (value * 255.0 + 0.5) as u8;
    let half = space.convert(0.5, 0.5, 0.5, 0.5);
    assert_close(
        "half of registration black over paper is the cube's mean, not 127.5",
        pixel(&raster, 50, 50),
        [level(half[0]), level(half[1]), level(half[2]), 255],
        1,
    );
    assert!(
        (75..=77).contains(&pixel(&raster, 50, 50)[0]),
        "and that mean is ADR 0251's 76.0 of 255: {:?}",
        pixel(&raster, 50, 50)
    );
    assert_close(
        "paper alone converts to white",
        pixel(&raster, 15, 50),
        [255, 255, 255, 255],
        1,
    );
    let quarter = space.convert(0.25, 0.25, 0.25, 0.25);
    assert_close(
        "a half-covered pixel carries a quarter of each ink through the same grid",
        pixel(&raster, 80, 50),
        [level(quarter[0]), level(quarter[1]), level(quarter[2]), 255],
        2,
    );
    assert_close(
        "and that grid's quarter is the hand-derived (149.4, 138.6, 135.2) of 255",
        pixel(&raster, 80, 50),
        [149, 139, 135, 255],
        2,
    );
}

/// §11.6.6's group blending colour space of one component: the component composites and
/// the curve resolves once (ISO 32000-2 §11.3.4, §11.7.2, §8.6.5.2).
///
/// [`test_scenes::group_in_a_one_component_blending_space`] carries the geometry and the
/// curve; the expectation is the scene's own curve evaluated at the composited component,
/// which for half of black over paper is ½ — sRGB's 188 of 255 rather than device grey's
/// 128 — and for the half-covered column ¾.
#[test]
fn a_group_in_a_one_component_blending_space_composites_its_component() {
    let list = test_scenes::group_in_a_one_component_blending_space();
    let curve = list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Group {
                blending: Some(pair),
                ..
            } => match pair.as_ref() {
                pdf_render::GroupBlending::OneComponent { curve } => Some(curve.clone()),
                pdf_render::GroupBlending::FourComponents { .. }
                | pdf_render::GroupBlending::ThreeComponents { .. } => None,
            },
            _ => None,
        })
        .expect("the scene states a one-component group blending space");
    let raster = render(&list);

    let level = |value: f32| (value * 255.0 + 0.5) as u8;
    let half = curve.convert(0.5);
    assert_close(
        "half of black over paper composites to ½ and leaves by the curve",
        pixel(&raster, 50, 50),
        [level(half[0]), level(half[1]), level(half[2]), 255],
        1,
    );
    assert!(
        (187..=189).contains(&pixel(&raster, 50, 50)[0]),
        "and that is sRGB's 188 of 255, not device grey's 128: {:?}",
        pixel(&raster, 50, 50)
    );
    assert_close(
        "paper alone leaves as white",
        pixel(&raster, 15, 50),
        [255, 255, 255, 255],
        1,
    );
    let three_quarters = curve.convert(0.75);
    assert_close(
        "a half-covered pixel holds three quarters and leaves through the same curve",
        pixel(&raster, 80, 50),
        [
            level(three_quarters[0]),
            level(three_quarters[1]),
            level(three_quarters[2]),
            255,
        ],
        2,
    );
}

/// §11.6.6's group blending colour space of three CIE-based components: the components
/// composite and the cube resolves once (ISO 32000-2 §11.3.4, §11.7.2, §8.6.5.3).
///
/// [`test_scenes::group_in_a_three_component_blending_space`] carries the geometry and the
/// cube; the expectation is the scene's own cube evaluated at the composited components,
/// which for half of black over paper is ½ on each — sRGB's 188 of 255 rather than the
/// device's 128 — and for the half-covered column ¾.
#[test]
fn a_group_in_a_three_component_blending_space_composites_its_components() {
    let list = test_scenes::group_in_a_three_component_blending_space();
    let cube = list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Group {
                blending: Some(pair),
                ..
            } => match pair.as_ref() {
                pdf_render::GroupBlending::ThreeComponents { cube } => Some(cube.clone()),
                pdf_render::GroupBlending::FourComponents { .. }
                | pdf_render::GroupBlending::OneComponent { .. } => None,
            },
            _ => None,
        })
        .expect("the scene states a three-component group blending space");
    let raster = render(&list);

    let level = |value: f32| (value * 255.0 + 0.5) as u8;
    let half = cube.convert([0.5; 3]);
    assert_close(
        "half of black over paper composites to ½ on each component and leaves by the cube",
        pixel(&raster, 50, 50),
        [level(half[0]), level(half[1]), level(half[2]), 255],
        1,
    );
    assert!(
        (187..=189).contains(&pixel(&raster, 50, 50)[0]),
        "and that is sRGB's 188 of 255, not the device's 128: {:?}",
        pixel(&raster, 50, 50)
    );
    assert_close(
        "paper alone leaves as white",
        pixel(&raster, 15, 50),
        [255, 255, 255, 255],
        1,
    );
    let quarter = cube.convert([0.75; 3]);
    assert_close(
        "a half-covered pixel holds ¾ and leaves through the same cube",
        pixel(&raster, 80, 50),
        [level(quarter[0]), level(quarter[1]), level(quarter[2]), 255],
        2,
    );
}
