//! `include/quorra.h`'s prototypes and structures against the library's, by type and by layout.
//!
//! `header_and_library_agree.rs` checks that every name is declared and every constant is the
//! library's number. This file checks what those leave open: that each prototype states the types
//! the Rust function takes, and that the C compiler lays out each `#[repr(C)]` structure as Rust
//! does (review 2342's H07, ADR 8760). How each check reads its two sides is
//! `support/abi_agreement.rs`'s, shared with `pdf-vfs-ffi`.

#![expect(
    clippy::expect_used,
    reason = "test code: a source file that cannot be read must fail loudly rather than pass by \
              doing nothing"
)]

#[path = "support/abi_agreement.rs"]
mod abi_agreement;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use viewer_ffi::abi::{
    PdfvFrame, PdfvGeometry, PdfvRichLeader, PdfvRichParagraph, PdfvRichRun, PdfvRichTab,
    PdfvRichTabs, PdfvViewing,
};
use viewer_ffi::{
    AccessibleElement, RibbonState, SignaturesLine, WindowChrome, WindowExtents, WindowPlacement,
    WindowTools,
};

/// Each `typedef` the header declares and the Rust type behind it: the opaque handles first, then
/// the eleven structures a caller lays out.
const TYPEDEFS: &[(&str, &str)] = &[
    ("quorra_viewer", "Session"),
    ("quorra_events", "Events"),
    ("quorra_render_request", "RenderRequest"),
    ("quorra_raster", "Drawn"),
    ("quorra_outline", "Outline"),
    ("quorra_panel", "Panel"),
    ("quorra_fields", "Form"),
    ("quorra_quads", "Quads"),
    ("quorra_matches", "Matches"),
    ("quorra_thumbnail", "Miniature"),
    ("quorra_popups", "Popups"),
    ("quorra_note_box", "NoteBox"),
    ("quorra_signature_strip", "Signatures"),
    ("quorra_signature_strip_line", "SignaturesLine"),
    ("quorra_accessible", "Accessible"),
    ("quorra_accessible_element", "AccessibleElement"),
    ("quorra_comments", "Comments"),
    ("quorra_comment", "Comment"),
    ("quorra_finds", "Finds"),
    ("quorra_find", "FoundRow"),
    ("quorra_structure", "Structure"),
    ("quorra_collection", "Collection"),
    ("quorra_preparation", "viewer_core::Preparation"),
    ("quorra_prepared", "viewer_core::Prepared"),
    ("quorra_settings", "Stated"),
    ("quorra_window", "Window"),
    ("quorra_owed", "Owing"),
    ("quorra_print_job", "PrintJob"),
    ("quorra_print_document", "PrintDocument"),
    ("quorra_print_loss_batch", "PrintLosses"),
    ("quorra_geometry", "PdfvGeometry"),
    ("quorra_frame", "PdfvFrame"),
    ("quorra_viewing", "PdfvViewing"),
    ("quorra_rich_tabs", "PdfvRichTabs"),
    ("quorra_rich_tab", "PdfvRichTab"),
    ("quorra_rich_leader", "PdfvRichLeader"),
    ("quorra_rich_paragraph", "PdfvRichParagraph"),
    ("quorra_rich_run", "PdfvRichRun"),
    ("quorra_window_chrome_state", "WindowChrome"),
    ("quorra_window_extents", "WindowExtents"),
    ("quorra_window_placement", "WindowPlacement"),
    ("quorra_window_tools", "WindowTools"),
    ("quorra_ribbon", "RibbonState"),
    ("quorra_commands", "FoundCommands"),
    ("quorra_list", "AskedList"),
    ("quorra_start", "Starting"),
    ("quorra_notice_list", "Notices"),
    ("quorra_smaller", "Smaller"),
];

/// The text of `src/abi.rs` and of every module under `src/abi/`, where the entry points are.
fn abi_source() -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut names: Vec<_> = std::fs::read_dir(src.join("abi"))
        .expect("this crate has an abi directory")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let mut text =
        std::fs::read_to_string(src.join("abi.rs")).expect("this crate has an abi module");
    for path in names {
        text.push_str(&std::fs::read_to_string(&path).expect("an abi child reads"));
    }
    text
}

/// A width, a signedness, a pointer's depth or its constness stated one way in the header and
/// another in the library is a caller reading the wrong bytes through a prototype that compiles.
#[test]
fn every_prototype_states_the_types_the_library_takes() {
    let header =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("include/quorra.h"))
            .expect("this crate has a header");
    let typedefs: BTreeMap<&str, &str> = TYPEDEFS.iter().copied().collect();
    let declared = abi_agreement::prototypes(&header, "quorra_", &typedefs);
    let defined = abi_agreement::exported_signatures(&abi_source());
    // Every export is declared, which `header_and_library_agree.rs` asserts; here the count only
    // shows that this reader found them all rather than a convenient few.
    assert_eq!(
        declared.len(),
        defined.len(),
        "both readers find every function"
    );
    let differing = abi_agreement::disagreements(&declared, &defined);
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

/// The first of `$CC`, `cc` and `gcc` that answers `--version`.
fn compiler() -> Option<String> {
    let named = std::env::var("CC").ok();
    named
        .iter()
        .map(String::as_str)
        .chain(["cc", "gcc"])
        .find(|candidate| {
            Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|output| output.status.success())
        })
        .map(str::to_owned)
}

/// A field reordered, widened or added on one side is a structure the other side reads at the
/// wrong offsets; only the C compiler can say where the header puts them.
#[test]
fn every_structure_is_laid_out_by_the_compiler_as_rust_lays_it_out() {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let layouts: Vec<_> = placement_layouts()
        .into_iter()
        .chain(rich_text_layouts())
        .collect();
    let private = tempfile::tempdir().expect("a private directory");
    let compiled = abi_agreement::compiled_lines(
        &cc,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("include"),
        "quorra.h",
        &layouts,
        private.path(),
    );
    abi_agreement::assert_layouts_agree(&compiled, &layouts);
}

/// The viewport's three structures and the window's three.
fn placement_layouts() -> Vec<abi_agreement::Layout> {
    vec![
        layout!(
            "quorra_geometry",
            PdfvGeometry,
            [
                page_width,
                page_height,
                scale,
                width,
                height,
                origin_x,
                origin_y
            ]
        ),
        layout!(
            "quorra_frame",
            PdfvFrame,
            [page, width, height, format, bytes, origin_x, origin_y]
        ),
        layout!(
            "quorra_viewing",
            PdfvViewing,
            [page, zoom, scale, scroll_x, scroll_y, turned]
        ),
        layout!(
            "quorra_window_chrome_state",
            WindowChrome,
            [menu_bar, tool_bar, window_ui, other_windows]
        ),
        layout!(
            "quorra_window_extents",
            WindowExtents,
            [
                window_width,
                window_height,
                frame_width,
                frame_height,
                screen_left,
                screen_top,
                screen_width,
                screen_height,
                positions
            ]
        ),
        layout!(
            "quorra_window_placement",
            WindowPlacement,
            [resize, width, height, move_to, x, y]
        ),
        layout!(
            "quorra_window_tools",
            WindowTools,
            [task, hidden, hand, aim, size]
        ),
        layout!("quorra_ribbon", RibbonState, [form, tab, body]),
        layout!(
            "quorra_signature_strip_line",
            SignaturesLine,
            [points, width, dash, colour, closed]
        ),
        layout!(
            "quorra_accessible_element",
            AccessibleElement,
            [
                id,
                parent,
                kind,
                flags,
                level,
                number,
                generation,
                bounds,
                text_from,
                text_to,
                table,
                row,
                column,
                row_span,
                column_span
            ]
        ),
    ]
}

/// The five structures a popup's rich note is read through.
fn rich_text_layouts() -> Vec<abi_agreement::Layout> {
    vec![
        layout!(
            "quorra_rich_tabs",
            PdfvRichTabs,
            [stops, has_interval, interval_per_base, interval_points]
        ),
        layout!(
            "quorra_rich_tab",
            PdfvRichTab,
            [align, at_per_base, at_points]
        ),
        layout!(
            "quorra_rich_leader",
            PdfvRichLeader,
            [
                pattern,
                rule_style,
                has_thickness,
                thickness_per_base,
                thickness_points,
                has_width,
                width_per_base,
                width_points
            ]
        ),
        layout!(
            "quorra_rich_paragraph",
            PdfvRichParagraph,
            [align, level, has_tag, pieces]
        ),
        layout!(
            "quorra_rich_run",
            PdfvRichRun,
            [
                tag,
                bold,
                italic,
                has_colour,
                colour,
                size_per_base,
                size_points,
                rise_per_base,
                rise_points,
                spacing_per_base,
                spacing_points,
                spacing_of_space,
                horizontal_scale,
                vertical_scale,
                underlines,
                underline_by_word,
                line_through,
                families
            ]
        ),
    ]
}
