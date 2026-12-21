//! Stamps this crate's confined protocol with the sources on both ends of its pipe, for its
//! greeting to carry (ADR 4123, `confined-transport/build_stamp.rs`) — this crate's own and
//! `pdf-script`'s `wire.rs`, whose script calls the viewer's protocol carries (ADR 9239) — and
//! delay-loads, for `pdf-view-worker` alone, the libraries the worker imports and never calls (ADR
//! 5437, `windows-sandbox/delay_load.rs`): its start is on the confined window's launch path.

#[path = "../confined-transport/build_stamp.rs"]
#[expect(
    dead_code,
    reason = "`emit` is the one-crate stamp; this crate's pipe carries another crate's encoding"
)]
mod build_stamp;

#[path = "../windows-sandbox/delay_load.rs"]
mod delay_load;

fn main() -> Result<(), String> {
    delay_load::delay_unused_imports("pdf-view-worker");
    build_stamp::emit_with(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        &["pdf-script/src/wire.rs"],
    )
}
