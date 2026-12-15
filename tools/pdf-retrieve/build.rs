//! Stamps `archive-check`'s confined protocol with the sources on both ends of its pipe, for its
//! greeting to carry (ADR 4123, `confined-transport/build_stamp.rs`).

#[path = "../../crates/confined-transport/build_stamp.rs"]
#[expect(
    dead_code,
    reason = "`emit` is the form for a crate under `crates/`; this one calls `emit_with`"
)]
mod build_stamp;

fn main() -> Result<(), String> {
    // `build_stamp` finds the transport's sources at `../confined-transport` beside the manifest
    // it is given, which is where a crate under `crates/` has them. This one is under `tools/`, so
    // it hands over the transport's own directory and names this crate's sources as the sibling:
    // the stamp covers the same two roots as every other protocol's, the transport's twice
    // (ADR 7597).
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    build_stamp::emit_with(
        &manifest.join("../../crates/confined-transport"),
        &["../tools/pdf-retrieve"],
    )
}
