//! Stamps this crate's confined protocol with the sources on both ends of its pipe, for its
//! greeting to carry (ADR 4123, `confined-transport/build_stamp.rs`): this crate's own, and
//! `pdf-script`'s `wire.rs`, whose requests and outcomes the protocol carries whole (ADR 9239).

#[path = "../confined-transport/build_stamp.rs"]
#[expect(
    dead_code,
    reason = "`emit` is the one-crate stamp; this crate's pipe carries another crate's encoding"
)]
mod build_stamp;

fn main() -> Result<(), String> {
    build_stamp::emit_with(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        &["pdf-script/src/wire.rs"],
    )
}
