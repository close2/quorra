//! §7.10.4's stitching function: the k the clause does not bound, and the nesting it does not
//! forbid.
//!
//! Two defects, one clause, both found in a `SafeDocs` sample (ADR 0261) and both in
//! `Function::parse`'s bounds rather than in its arithmetic.
//!
//! # The k that is not a component count
//!
//! Table 41 makes `/Functions` "( Required ) An array of k , 1-input functions that shall make
//! up the stitching function", `/Bounds` "[a]n array of 𝑘 - 1 numbers" and `/Encode` "[a]n
//! array of 2 × 𝑘 numbers". The clause bounds k nowhere, and the only value it singles out is
//! the small one: "The value of k may be 1". A gradient of 256 stops is k = 255, which is
//! ordinary output, and `2750009.pdf` in the sample — corpus `cc-main-2021-31`, archive
//! `2750`, SHA-256 `58b30fccc67721da1d51cec8c5572c15b577fd909b022c63ea04b66492791e6a` — is
//! four shadings of exactly that shape. All four were refused whole, because the constant
//! being applied to k
//! was `MAX_VALUES`, whose own documentation says it bounds a function's *dimensionality*.
//! §7.10.4 settles that from the other side as well: for a type 3 function "Domain shall be of
//! size 2 (that is, 𝑚  =  1 )", so the quantity `MAX_VALUES` bounds is fixed at one here.
//!
//! # The nesting that had no floor
//!
//! A subfunction may itself be a stitching function, so `/Functions` naming its own object is
//! a cycle the parser followed until the stack was gone. The witness below is 720 bytes and
//! aborted every program in this tree — `CLAUDE.md` requires a crasher to become a permanent
//! regression test, and this is it. It is *generated* rather than committed, so it costs the
//! promotion budget nothing.
//!
//! # What a function costs to build and to evaluate
//!
//! Review 2495's L01 to L04, each run alone in a child process under a processor-time and a
//! counted memory bound (`hostile_shapes`, ADR 4325): an evaluation that walked 2^m corners for
//! an m Table 39 does not bound (ADR 5685), a tree charged by its count of functions and not by
//! what they hold (ADR 5686), a stream decoded to the document's gibibyte before the reader's own
//! bound (ADR 5687), and a function-based shading's lattice evaluated unpriced (ADR 5688).

#![expect(
    clippy::expect_used,
    reason = "test code: a malformed fixture should fail loudly"
)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::time::Duration;

use pdf_model::colour::ColourSpace;
use pdf_model::function::Function;
use pdf_model::refusal::{Fallback, Refusal, Refused};
use pdf_model::{Interpretation, Pages, Unsupported};
use pdf_render::{Grid, Patch, ShadingKind, Transform};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::counting_allocator;
use crate::hostile_shapes::{self, Bounds};

/// A one-page PDF whose object 5 is a shading and whose objects 6.. are `functions`.
///
/// Each entry of `functions` is written as its own indirect object, so a fixture can point one
/// at another — or at itself, which is the crasher.
fn document_of(functions: &[String]) -> Document {
    let mut body = String::from(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 50] \
         /Resources << /Shading << /Sh0 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 11 >>\nstream\n/Sh0 sh\n\nendstream\nendobj\n\
         5 0 obj\n<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 100 0] \
         /Function 6 0 R >>\nendobj\n",
    );
    for (index, function) in functions.iter().enumerate() {
        let number = index.saturating_add(6);
        let _ = write!(body, "{number} 0 obj\n{function}\nendobj\n");
    }

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// Object 6, which every fixture here makes the root function.
fn root() -> Object {
    Object::Reference(ObjectId {
        number: 6,
        generation: 0,
    })
}

/// A type 2 function that is the identity on `[0 1]`.
fn identity() -> String {
    "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >>".to_owned()
}

/// **The crasher.** A stitching function whose `/Functions` names its own object.
///
/// Nothing in ISO 32000-2 forbids it — a subfunction may be a stitching function, and §7.3.10
/// makes a reference a reader must follow — so the only answer is a bound, and the bound must
/// produce an error rather than a stack the operating system takes back.
#[test]
fn a_stitching_function_that_names_itself_is_refused_rather_than_followed() {
    let document = document_of(&[
        "<< /FunctionType 3 /Domain [0 1] /Functions [6 0 R] /Bounds [] /Encode [0 1] >>"
            .to_owned(),
    ]);
    let error = Function::parse(&document, &root()).expect_err("a cycle cannot be built");
    assert!(
        format!("{error}").contains("nested deeper than"),
        "the refusal should name the bound it hit, and said {error}"
    );
}

/// Two objects naming each other is the same cycle with a longer period.
#[test]
fn two_stitching_functions_that_name_each_other_are_refused() {
    let document = document_of(&[
        "<< /FunctionType 3 /Domain [0 1] /Functions [7 0 R] /Bounds [] /Encode [0 1] >>"
            .to_owned(),
        "<< /FunctionType 3 /Domain [0 1] /Functions [6 0 R] /Bounds [] /Encode [0 1] >>"
            .to_owned(),
    ]);
    let error = Function::parse(&document, &root()).expect_err("a cycle cannot be built");
    assert!(
        format!("{error}").contains("nested deeper than"),
        "the refusal should name the bound it hit, and said {error}"
    );
}

/// A chain the bound admits is still built, so the guard is a ceiling and not a refusal.
///
/// Eight nested stitching functions with an identity at the bottom: each level wraps the one
/// below it in a k = 1 stitching function, which §7.10.4 allows outright — "The value of k may
/// be 1, in which case the Bounds array shall be empty".
#[test]
fn a_chain_of_stitching_functions_within_the_bound_is_built() {
    let mut functions: Vec<String> = (0..8)
        .map(|level| {
            let below = level + 7;
            format!(
                "<< /FunctionType 3 /Domain [0 1] /Functions [{below} 0 R] /Bounds [] \
                 /Encode [0 1] >>"
            )
        })
        .collect();
    functions.push(identity());
    let document = document_of(&functions);
    let function = Function::parse(&document, &root()).expect("eight levels are within the bound");
    let value = function.eval(&[0.25]);
    assert!(
        value.first().is_some_and(|out| (out - 0.25).abs() < 1e-4),
        "eight identities are the identity, and gave {value:?}"
    );
}

/// The witness's own shape: k = 255, which the clause permits and this tree refused.
///
/// `/Encode` is 2 × k numbers and every pair is `[1 0]`, so each subdomain is *reversed* —
/// §7.10.4's own EXAMPLE 2, "𝑔 (𝑥) =  𝑓 (1  -  𝑥)", applied 255 times. That is what makes this
/// test see the second half of the defect: `/Encode` is read through the same array reader as
/// `/Domain`, so a bound sized for a component count silently replaced a 510-number `/Encode`
/// with the identity, and an identity `/Encode` gives 0 where the file asks for 1.
#[test]
fn a_stitching_function_of_255_subfunctions_is_built_and_its_encode_is_read() {
    const K: usize = 255;

    let mut functions = vec![String::new()];
    let mut names = String::new();
    for index in 0..K {
        let number = index.saturating_add(7);
        let _ = write!(names, "{number} 0 R ");
        functions.push(identity());
    }
    let mut bounds = String::new();
    for index in 1..K {
        #[expect(
            clippy::cast_precision_loss,
            reason = "255 subdomain edges, each exactly representable"
        )]
        let at = index as f32 / K as f32;
        let _ = write!(bounds, "{at} ");
    }
    let encode = "1 0 ".repeat(K);
    functions[0] = format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{names}] /Bounds [{bounds}] \
         /Encode [{encode}] >>"
    );

    let document = document_of(&functions);
    let function = Function::parse(&document, &root()).expect("k = 255 is what a gradient is");
    let value = function.eval(&[0.0]);
    assert!(
        value.first().is_some_and(|out| (out - 1.0).abs() < 1e-4),
        "the first subdomain's /Encode is [1 0], so x = 0 maps to f(1) = 1, and gave {value:?}"
    );
}

/// Above the budget the refusal names the bound and the count, so a person can see what the file
/// asked for: the root and its 5000 members.
#[test]
fn more_subfunctions_than_the_budget_is_refused_by_count() {
    let mut names = String::new();
    for index in 0..5000 {
        let number = index + 7;
        let _ = write!(names, "{number} 0 R ");
    }
    let document = document_of(&[format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{names}] /Bounds [] /Encode [0 1] >>"
    )]);
    let error = Function::parse(&document, &root()).expect_err("5000 is above the budget");
    assert_eq!(
        error.bound(),
        Some("colour/function-tree-functions"),
        "{error}"
    );
    assert!(
        format!("{error}").contains("asked for 5001"),
        "the refusal should name the count, and said {error}"
    );
}

/// The arithmetic the budget's documentation states, checked rather than recalled.
///
/// `MAX_FUNCTIONS` is priced in the module as "a `Function` is 128 bytes on this target, so
/// the ceiling is 512 KiB" — a claim about a type, which is the kind that decays.
#[test]
fn the_budgets_price_is_what_the_type_costs() {
    assert_eq!(
        size_of::<Function>(),
        128,
        "the module prices its budget at this size; correct the comment with the number"
    );
}

/// `processor` of processor time and `memory` bytes, counted.
fn bounds(processor: Duration, memory: usize) -> Bounds {
    Bounds::new(processor, memory).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// A file whose objects 3 onwards are `objects`, behind a catalog and an empty page tree.
fn file_of(objects: Vec<Vec<u8>>) -> Document {
    let mut all = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
    ];
    all.extend(objects);
    Document::open(hostile_shapes::file(&all, 1, "")).expect("the table is exact")
}

/// Object 3, the root of every fixture below.
fn object_3() -> Object {
    Object::Reference(ObjectId::new(3, 0))
}

/// `head`, then zeros to `total` bytes, under `FlateDecode`: a few hundred kilobytes that inflate
/// to `total`, written a mebibyte at a time so that the fixture never holds what it describes.
fn deflated(head: &[u8], total: usize) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(head).expect("a Vec takes every write");
    let zeros = vec![0u8; 1 << 20];
    let mut left = total.saturating_sub(head.len());
    while left > 0 {
        let take = left.min(zeros.len());
        encoder
            .write_all(zeros.get(..take).expect("take is at most the chunk"))
            .expect("a Vec takes every write");
        left = left.saturating_sub(take);
    }
    encoder.finish().expect("a Vec takes every write")
}

/// A type 3 function over `[0 1]` of `count` subfunctions, every one of them object 4.
fn stitching_of_object_4(count: u32) -> Vec<u8> {
    let bounds: Vec<String> = (1..count)
        .map(|at| format!("{:.6}", f64::from(at) / f64::from(count)))
        .collect();
    format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
        hostile_shapes::references(4, count as usize),
        bounds.join(" "),
        "0 1 ".repeat(count as usize)
    )
    .into_bytes()
}

/// **L01.** Table 39 admits a `/Size` of 1 — "an array of m positive integers" — and an input of
/// one sample has nothing to interpolate between. Forty of them walked 2^40 corners an evaluation;
/// they now walk one, and the one sample is the answer.
#[test]
fn forty_inputs_of_one_sample_each_are_evaluated_at_one_corner() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(2), 64 << 20), || {
        let function = hostile_shapes::stream(
            &format!(
                "/FunctionType 0 /Domain [{}] /Size [{}] /Range [0 1] /BitsPerSample 8",
                "0 1 ".repeat(40),
                "1 ".repeat(40)
            ),
            &[255],
        );
        let document = file_of(vec![function]);
        let function = Function::parse(&document, &object_3()).expect("Table 39 admits Size 1");
        assert_eq!(
            function.eval(&[0.5; 40]),
            vec![1.0],
            "the one sample, decoded"
        );
    })
    .assert_within_bounds();
}

/// **L01's bound.** Sixteen inputs interpolated are 2^16 corners and are built; seventeen are
/// refused by name rather than evaluated at 2^17 corners a call.
#[test]
fn more_interpolated_inputs_than_the_bound_are_refused_by_name() {
    let of = |inputs: usize| {
        hostile_shapes::stream(
            &format!(
                "/FunctionType 0 /Domain [{}] /Size [{}] /Range [0 1] /BitsPerSample 1",
                "0 1 ".repeat(inputs),
                "2 ".repeat(inputs)
            ),
            &vec![0u8; (1usize << inputs).div_ceil(8)],
        )
    };
    let sixteen = file_of(vec![of(16)]);
    let function = Function::parse(&sixteen, &object_3()).expect("sixteen are within the bound");
    assert_eq!(function.eval(&[0.5; 16]), vec![0.0]);

    let seventeen = file_of(vec![of(17)]);
    let error = Function::parse(&seventeen, &object_3()).expect_err("seventeen are past it");
    assert!(
        format!("{error}").contains("17 inputs interpolated"),
        "the refusal should name the count, and said {error}"
    );
}

/// `levels` type 3 functions from object `first`, each naming the next `width` times, and a type 2
/// function below the last: `levels + 1` objects whose tree is `width^levels` leaves.
fn doubled(first: u32, levels: u32, width: u32) -> Vec<Vec<u8>> {
    let mut objects: Vec<Vec<u8>> = (0..levels)
        .map(|level| {
            let next = first.saturating_add(level).saturating_add(1);
            format!(
                "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
                hostile_shapes::references(next, width as usize),
                "0.5 ".repeat(width.saturating_sub(1) as usize),
                "0 1 ".repeat(width as usize)
            )
            .into_bytes()
        })
        .collect();
    objects.push(identity().into_bytes());
    objects
}

/// **Review 3170's C03.** Eight stitching functions, each naming the next twenty times: 161
/// namings and a tree of 20^8 leaves, which every walk of the built function expanded. The tree is
/// what `MAX_FUNCTIONS` counts, so a member named again is charged every function its own tree
/// holds, and what it colours is reported under the bound's name.
#[test]
fn a_shared_member_is_charged_the_tree_it_stands_for() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(10), 64 << 20), || {
        let document = file_of(doubled(3, 8, 20));
        let error = Function::parse(&document, &object_3()).expect_err("20^8 leaves");
        assert_eq!(
            error.bound(),
            Some("colour/function-tree-functions"),
            "{error}"
        );

        // The same tree as a tint transform, under a `q` and a `Q`, which count what it holds.
        let interpretation = drawn_with(
            "[/Separation /Spot /DeviceGray 8 0 R]",
            "/Cs1 cs 0.5 scn q Q 0 0 5 5 re f",
            doubled(8, 8, 20),
        );
        let bounds: Vec<Option<&str>> = colour_space_notes(&interpretation)
            .into_iter()
            .map(|note| note.and_then(|refusal| refusal.bound))
            .collect();
        assert_eq!(bounds, [Some("colour/function-tree-functions")]);
    })
    .assert_within_bounds();
}

/// The other side of the same bound: seven levels of sharing whose whole tree is inside
/// `MAX_FUNCTIONS` are built, and every subdomain answers as the one member does.
#[test]
fn a_shared_tree_within_the_budget_is_built() {
    // 1 + 3 + 9 + … + 3^7 = 3280 functions, from eight objects.
    let document = file_of(doubled(3, 7, 3));
    let function = Function::parse(&document, &object_3()).expect("3280 functions");
    assert_eq!(function.eval(&[0.0]), vec![0.0], "the first member's start");
    assert_eq!(function.eval(&[1.0]), vec![1.0], "the last member's end");
}

/// **C03's second half.** Twenty functions under one root, each stitching the one before it: every
/// one is built at the shallowest depth, and the last is twenty levels tall. A shared member
/// brings its own height to where it is named, so the chain is refused where its nesting passes
/// the bound, as the same chain is when it is met from the top.
#[test]
fn a_chain_listed_as_siblings_is_refused_by_its_height() {
    let link = |below: u32| {
        format!(
            "<< /FunctionType 3 /Domain [0 1] /Functions [{below} 0 R] /Bounds [] /Encode [0 1] >>"
        )
        .into_bytes()
    };
    let siblings = |count: u32| {
        let names: Vec<String> = (0..count)
            .map(|at| format!("{} 0 R", at.saturating_add(5)))
            .collect();
        let mut objects = vec![
            format!(
                "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
                names.join(" "),
                "0.5 ".repeat(count.saturating_sub(1) as usize),
                "0 1 ".repeat(count as usize)
            )
            .into_bytes(),
            identity().into_bytes(),
        ];
        objects.extend((0..count).map(|at| link(at.saturating_add(4))));
        file_of(objects)
    };
    // The root and seven levels below it are the eight the bound admits, so eight below it is the
    // first chain refused.
    for below in [8, 20] {
        let error = Function::parse(&siblings(below), &object_3())
            .expect_err("a chain of more than eight levels");
        assert!(
            format!("{error}").contains("nested deeper than"),
            "{below} below the root: the refusal should name the bound it hit, and said {error}"
        );
    }
    let function = Function::parse(&siblings(7), &object_3()).expect("eight levels");
    assert_eq!(function.eval(&[1.0]), vec![1.0]);
}

/// **L02.** A type 3 function naming one type 0 stream of 2^22 samples 4095 times built 4095
/// copies of its table, 64 GiB; the member is built once and shared, inside a quarter gibibyte.
#[test]
fn a_member_named_many_times_is_built_once() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(20), 256 << 20), || {
        let member = hostile_shapes::stream(
            "/FunctionType 0 /Domain [0 1 0 1] /Size [4096 1024] /Range [0 1] \
             /BitsPerSample 8 /Filter /FlateDecode",
            &deflated(&[], 1 << 22),
        );
        let document = file_of(vec![stitching_of_object_4(4095), member]);
        let function = Function::parse(&document, &object_3()).expect("one table is in bounds");
        assert_eq!(function.eval(&[0.5]), vec![0.0], "every sample is zero");
    })
    .assert_within_bounds();
}

/// **L02's bound.** Distinct members are charged what they hold: three tables of 2^22 samples
/// each pass `MAX_HELD_VALUES`, and the tree is refused by name before the third is reserved.
#[test]
fn a_tree_holding_more_than_the_bound_is_refused_by_name() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(20), 256 << 20), || {
        let member = hostile_shapes::stream(
            "/FunctionType 0 /Domain [0 1 0 1] /Size [4096 1024] /Range [0 1] \
             /BitsPerSample 8 /Filter /FlateDecode",
            &deflated(&[], 1 << 22),
        );
        let root = b"<< /FunctionType 3 /Domain [0 1] /Functions [4 0 R 5 0 R 6 0 R] \
                     /Bounds [0.3 0.6] /Encode [0 1 0 1 0 1] >>"
            .to_vec();
        let document = file_of(vec![root, member.clone(), member.clone(), member]);
        let error = Function::parse(&document, &object_3()).expect_err("three tables are past it");
        assert_eq!(
            error.bound(),
            Some("colour/function-tree-values"),
            "the refusal should name the bound, and said {error}"
        );
    })
    .assert_within_bounds();
}

/// **L03.** §7.10.2 sets a type 0 stream a floor — "long enough to contain the entire sample
/// array" — and no ceiling, so a stream inflating to a quarter gibibyte past a two-byte array is
/// valid. Only the array is decoded: the function is the two samples it states, and the bytes
/// past them are never inflated.
#[test]
fn a_sample_stream_is_decoded_only_as_far_as_its_array() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(10), 64 << 20), || {
        let member = hostile_shapes::stream(
            "/FunctionType 0 /Domain [0 1] /Size [2] /Range [0 1] /BitsPerSample 8 \
             /Filter /FlateDecode",
            &deflated(&[0, 255], 1 << 28),
        );
        let document = file_of(vec![stitching_of_object_4(4095), member]);
        let function = Function::parse(&document, &object_3()).expect("the array is whole");
        assert_eq!(function.eval(&[0.0]), vec![0.0], "the first sample");
        assert_eq!(function.eval(&[1.0]), vec![1.0], "the second sample");
    })
    .assert_within_bounds();
}

/// **L03, the profile.** An `ICCBased` stream inflating to a quarter gibibyte is decoded no
/// further than the largest profile the parser reads, and the space falls to its `/Alternate`.
#[test]
fn a_profile_stream_is_decoded_no_further_than_the_largest_profile() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(10), 64 << 20), || {
        let profile = hostile_shapes::stream(
            "/N 3 /Alternate /DeviceRGB /Filter /FlateDecode",
            &deflated(&[], 1 << 28),
        );
        let document = file_of(vec![b"[/ICCBased 4 0 R]".to_vec(), profile]);
        let space = ColourSpace::parse(&document, &object_3(), &Dictionary::default())
            .expect("the alternate stands in");
        assert_eq!(
            space.components(),
            3,
            "the space keeps its three components"
        );
    })
    .assert_within_bounds();
}

/// **L03, the program.** A type 4 stream inflating to a quarter gibibyte is refused at the
/// program bound, since a prefix of a program is another program.
#[test]
fn a_program_stream_past_its_bound_is_refused_before_it_is_inflated() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(10), 64 << 20), || {
        let program = hostile_shapes::stream(
            "/FunctionType 4 /Domain [0 1] /Range [0 1] /Filter /FlateDecode",
            &deflated(b"{ ", 1 << 28),
        );
        let document = file_of(vec![program]);
        let error = Function::parse(&document, &object_3()).expect_err("past the bound");
        assert_eq!(
            error.bound(),
            Some("colour/function-program-bytes"),
            "the refusal names the bound, and said {error}"
        );
    })
    .assert_within_bounds();
}

/// **L05's bound, named.** A type 4 program of one instruction more than 2^16 is refused at the
/// instruction bound as a cut of this reader's, by its class and on the document's channel, as the
/// function tree's own bounds are, rather than as a malformed program (ADR 6010).
#[test]
fn a_program_past_the_instruction_bound_is_a_named_cut() {
    let mut text = b"{ ".to_vec();
    for _ in 0..=(1 << 16) {
        text.extend_from_slice(b"0 ");
    }
    text.extend_from_slice(b"}");
    let program = hostile_shapes::stream("/FunctionType 4 /Domain [0 1] /Range [0 1]", &text);
    let document = file_of(vec![program]);
    let error = Function::parse(&document, &object_3()).expect_err("past the bound");
    assert_eq!(
        error.bound(),
        Some("colour/function-program-instructions"),
        "said {error}"
    );
    let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["colour/function-program-instructions"]);
}

/// **L04.** A function-based shading whose program rolls a 998-deep stack 21 000 times costs
/// about 2 × 10^7 slot moves a cell, and 2^22 cells of it were hours. The lattice is priced and
/// coarsened, §10.7.3's "internal limits", and a 2048 × 2048 request answers in seconds.
#[test]
fn a_costly_function_based_shading_is_answered_on_a_coarser_lattice() {
    hostile_shapes::in_a_child(bounds(Duration::from_secs(5), 512 << 20), || {
        let mut program = String::from("{ ");
        program.push_str(&"0 ".repeat(996));
        program.push_str(&"998 1 roll ".repeat(21_000));
        program.push_str(&"pop ".repeat(997));
        program.push('}');
        let shading = b"<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] \
                        /Function 4 0 R >>"
            .to_vec();
        let function = hostile_shapes::stream(
            "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]",
            program.as_bytes(),
        );
        let document = file_of(vec![shading, function]);
        let shaded = pdf_model::shading::build(
            &document,
            &object_3(),
            &Dictionary::default(),
            Transform::IDENTITY,
        )
        .expect("the program is a valid type 4 function");
        let ShadingKind::Sampled { source, .. } = shaded.shading.kind.as_ref() else {
            panic!("a type 1 shading is sampled");
        };
        let grid = source.colours(Patch::whole(Grid {
            width: 2048,
            height: 2048,
        }));
        assert!(
            grid.width < 2048 && grid.height < 2048,
            "the lattice is coarsened, to {} by {}",
            grid.width,
            grid.height
        );
    })
    .assert_within_bounds();
}

/// A one-page file whose page names `space` as `/Cs1` and paints with it under `paint`, with
/// `rest` as objects 6 onwards; what the interpreter reports of it, and the document.
fn painted_with(space: &str, paint: &str, rest: Vec<Vec<u8>>) -> (Document, Interpretation) {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
          /Resources << /ColorSpace << /Cs1 5 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        hostile_shapes::stream("", format!("/Cs1 cs {paint} sc 0 0 10 10 re f").as_bytes()),
        space.as_bytes().to_vec(),
    ];
    objects.extend(rest);
    let document =
        Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact");
    let page = Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    (document, interpretation)
}

/// What the report says of `/Cs1`.
fn colour_space_notes(interpretation: &Interpretation) -> Vec<Option<Refusal>> {
    assert!(
        !interpretation
            .unsupported
            .iter()
            .any(|note| matches!(note, Unsupported::Shading { .. })),
        "a colour space reported as a shading: {:?}",
        interpretation.unsupported
    );
    interpretation
        .unsupported
        .iter()
        .filter_map(|note| match note {
            Unsupported::ColourSpace { name, refusal } if name == "/Cs1" => Some(*refusal),
            _ => None,
        })
        .collect()
}

/// An `RGB ` display profile whose `A2B0` is an `mft2` of three inputs at 255 grid points: 255^3
/// x 3 entries, past `MAX_CLUT`'s 2^22.
fn profile_past_the_clut_bound() -> Vec<u8> {
    let mut tag = b"mft2\0\0\0\0".to_vec();
    tag.extend([3, 3, 255, 0]);
    for index in 0..9 {
        let entry: i32 = if index % 4 == 0 { 0x0001_0000 } else { 0 };
        tag.extend(entry.to_be_bytes());
    }
    tag.extend(2u16.to_be_bytes());
    tag.extend(2u16.to_be_bytes());
    for _ in 0..3 {
        tag.extend(0u16.to_be_bytes());
        tag.extend(u16::MAX.to_be_bytes());
    }
    let tag_at: u32 = 128 + 4 + 12;
    let length = u32::try_from(tag.len()).expect("a short tag");
    let mut data = tag_at.saturating_add(length).to_be_bytes().to_vec();
    data.extend([0, 0, 0, 0, 2, 0, 0, 0]);
    data.extend(b"mntrRGB XYZ ");
    data.extend([0u8; 12]);
    data.extend(b"acsp");
    data.resize(128, 0);
    data.extend(1u32.to_be_bytes());
    data.extend(b"A2B0");
    data.extend(tag_at.to_be_bytes());
    data.extend(length.to_be_bytes());
    data.extend(tag);
    data
}

/// **L08, the profile.** A profile refused at `MAX_CLUT` falls to Table 65's `/Alternate`
/// (§8.6.5.5), and the page's report names the bound and the fallback, once, where it was
/// silent; the cut is on the document's channel at the profile's stream (ADR 5958).
#[test]
fn a_profile_refused_at_its_table_bound_is_reported_with_its_alternate() {
    let profile =
        hostile_shapes::stream("/N 3 /Alternate /DeviceRGB", &profile_past_the_clut_bound());
    let (document, interpretation) =
        painted_with("[/ICCBased 6 0 R]", "0.5 0.5 0.5", vec![profile]);
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::Profile,
            bound: Some("colour/icc-clut-entries"),
            fallback: Fallback::Alternate,
        })]
    );
    let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["colour/icc-clut-entries"]);
}

/// **Review 3170's C22.** An `ICCBased` stream that inflates past `MAX_PROFILE` is refused by the
/// filter before the profile parser sees it, and that is the same bound reached: the page names it
/// with the `/Alternate` that stands in, and the cut is on the document's channel.
#[test]
fn a_profile_refused_while_it_inflates_is_reported_with_its_alternate() {
    let profile = hostile_shapes::stream(
        "/N 3 /Alternate /DeviceRGB /Filter /FlateDecode",
        &deflated(&[], (1 << 24) + 1),
    );
    let (document, interpretation) =
        painted_with("[/ICCBased 6 0 R]", "0.5 0.5 0.5", vec![profile]);
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::Profile,
            bound: Some("colour/icc-profile-bytes"),
            fallback: Fallback::Alternate,
        })]
    );
    let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["colour/icc-profile-bytes"]);
}

/// A one-page file whose page names `space` as `/Cs1` and draws `content`, with `/Im1` and
/// `/Sh1` as objects 6 and 7 and `rest` from 8 onwards; what the interpreter reports of it.
fn drawn_with(space: &str, content: &str, rest: Vec<Vec<u8>>) -> Interpretation {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << \
          /ColorSpace << /Cs1 5 0 R >> /XObject << /Im1 6 0 R >> /Shading << /Sh1 7 0 R >> \
          >> /Contents 4 0 R >>"
            .to_vec(),
        hostile_shapes::stream("", content.as_bytes()),
        space.as_bytes().to_vec(),
        hostile_shapes::stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /Cs1",
            &[0x80, 0x80, 0x80],
        ),
        b"<< /ShadingType 2 /ColorSpace /Cs1 /Coords [0 0 10 0] \
          /Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >> >>"
            .to_vec(),
    ];
    objects.extend(rest);
    let document =
        Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact");
    let page = Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
}

/// **L08's leftover, the image.** An image `XObject` whose `/ColorSpace` is a profile refused at
/// `MAX_CLUT` is reported as a `cs` of the same space is: the bound and the `/Alternate` that
/// stood in, where its refusal was left as a cut alone (§8.9.5.1, ADR 6009).
#[test]
fn an_images_profile_refused_at_its_bound_is_reported_with_its_alternate() {
    let profile =
        hostile_shapes::stream("/N 3 /Alternate /DeviceRGB", &profile_past_the_clut_bound());
    let interpretation = drawn_with(
        "[/ICCBased 8 0 R]",
        "q 10 0 0 10 0 0 cm /Im1 Do Q",
        vec![profile],
    );
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::Profile,
            bound: Some("colour/icc-clut-entries"),
            fallback: Fallback::Alternate,
        })]
    );
}

/// **L08's leftover, the inline image.** An inline image whose `/CS` names a resource space that is
/// a profile refused at `MAX_CLUT` is reported as the image `XObject` above is, under the resource's
/// name: §8.9.7 lets `/CS` name an entry of the resources' `/ColorSpace` subdictionary, and that
/// name is what the page's report can point at (ADR 6174).
#[test]
fn an_inline_images_profile_refused_at_its_bound_is_reported_with_its_alternate() {
    let profile =
        hostile_shapes::stream("/N 3 /Alternate /DeviceRGB", &profile_past_the_clut_bound());
    let interpretation = drawn_with(
        "[/ICCBased 8 0 R]",
        "q 10 0 0 10 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /Cs1 ID \x7f\x7f\x7f EI Q",
        vec![profile],
    );
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::Profile,
            bound: Some("colour/icc-clut-entries"),
            fallback: Fallback::Alternate,
        })],
        "{:?}",
        interpretation.unsupported
    );
}

/// **L08's leftover, the shading.** A `sh` whose shading's `/ColorSpace` is a profile refused at
/// `MAX_CLUT` is reported with its bound and its `/Alternate` (Table 77, ADR 6009).
#[test]
fn a_shadings_profile_refused_at_its_bound_is_reported_with_its_alternate() {
    let profile =
        hostile_shapes::stream("/N 3 /Alternate /DeviceRGB", &profile_past_the_clut_bound());
    let interpretation = drawn_with("[/ICCBased 8 0 R]", "/Sh1 sh", vec![profile]);
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::Profile,
            bound: Some("colour/icc-clut-entries"),
            fallback: Fallback::Alternate,
        })]
    );
}

/// **L08's leftover, a shading refused whole.** A `sh` whose `/ColorSpace` is a `Separation`
/// whose tint transform passes the function budget is the space refused whole: reported as a
/// colour space by its bound, not as a shading naming neither (§8.6.6.4, ADR 6009).
#[test]
fn a_shading_whose_space_is_refused_whole_is_reported_as_a_colour_space() {
    let members = 4097;
    let stitching = format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
        hostile_shapes::references(9, members),
        (1..members)
            .map(|at| format!(
                "{:.6}",
                f64::from(u32::try_from(at).expect("small")) / 4097.0
            ))
            .collect::<Vec<_>>()
            .join(" "),
        "0 1 ".repeat(members)
    );
    let member = b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>".to_vec();
    let interpretation = drawn_with(
        "[/Separation /Spot /DeviceRGB 8 0 R]",
        "/Sh1 sh",
        vec![stitching.into_bytes(), member],
    );
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::TintTransform,
            bound: Some("colour/function-tree-functions"),
            fallback: Fallback::Refused,
        })]
    );
}

/// **L08, the tint transform.** A `Separation` whose tint transform is a type 3 function of 4 097
/// members passes `MAX_FUNCTIONS`, and the report names the function budget and the space
/// refused whole — not `Unsupported::Shading`, which named neither (§8.6.6.4, ADR 5958).
#[test]
fn a_tint_transform_refused_at_the_function_budget_is_reported_by_its_bound() {
    let members = 4097;
    let stitching = format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
        hostile_shapes::references(7, members),
        (1..members)
            .map(|at| format!(
                "{:.6}",
                f64::from(u32::try_from(at).expect("small")) / 4097.0
            ))
            .collect::<Vec<_>>()
            .join(" "),
        "0 1 ".repeat(members)
    );
    let member = b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >>".to_vec();
    let (_, interpretation) = painted_with(
        "[/Separation /Spot /DeviceRGB 6 0 R]",
        "1",
        vec![stitching.into_bytes(), member],
    );
    assert_eq!(
        colour_space_notes(&interpretation),
        [Some(Refusal {
            refused: Refused::TintTransform,
            bound: Some("colour/function-tree-functions"),
            fallback: Fallback::Refused,
        })]
    );
}
