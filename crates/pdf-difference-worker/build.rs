//! Stamps this crate's confined protocol with the sources on both ends of its pipe, for its greeting
//! to carry (ADR 4123, `confined-transport/build_stamp.rs`): this crate's own, and `pdf-difference`'s
//! `wire.rs`, whose findings the protocol carries whole (ADR 11437).

#[path = "../confined-transport/build_stamp.rs"]
#[expect(
    dead_code,
    reason = "`emit` is the one-crate stamp; this crate's pipe carries another crate's encoding"
)]
mod build_stamp;

fn main() -> Result<(), String> {
    build_stamp::emit_with(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        &["pdf-difference/src/wire.rs"],
    )
}
