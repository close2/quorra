#!/usr/bin/env bash
# Compile the portable shipped surfaces and their tests under the same package selection locally
# and in CI. Native toolkit hosts are checked on Linux, where their development files exist.
#
# `x86_64-pc-windows-gnu` is Windows for a Linux machine: the same packages as CI's MSVC target, on
# the toolchain mingw gives this machine, because `check` links nothing and MSVC's build tools exist
# only on Windows. `--lint` runs Clippy where `check` would run, so that the lints the round's tier 1
# holds on Linux are held on the other platforms' `cfg` too (ADR 4537), and it documents the crates
# that are the target's alone, which no Linux rustdoc reads (ADR 5438). On Windows it reads every
# workspace member but the four that are Linux's alone, each with every target it has (ADR 5525).
set -euo pipefail

usage() {
    echo 'usage: tools/platform-check.sh [--packages | --lint] <x86_64-pc-windows-msvc|x86_64-pc-windows-gnu|aarch64-apple-darwin>' >&2
    exit 64
}
list=false
command=check
featured_list=false
case "${1:-}" in
    --packages) list=true; shift ;;
    --featured) featured_list=true; shift ;;
    --lint) command=clippy; shift ;;
esac
[ "$#" -eq 1 ] || usage
target=$1
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"
documented=()
packages=(pdf-sandbox pdf-render viewer-confined viewer-ui viewer-ffi pdf-transform pdf-archive-convert quorra-transform pdf-retrieve)
# macOS's selection; Windows reads the whole workspace below. A dependency is compiled as a
# library only, so its own tests are compiled for no other target unless it is named:
# `confined-transport`'s Windows test code carried two unused imports past this gate (ADR 5310).
# Named here is every workspace crate the shipped ones depend on whose source names a platform
# `cfg` — a crate with none compiles the same everywhere, and Linux's tier 1 holds it.
packages+=(confined-transport inherited-descriptors pdf-difference-worker pdf-media-worker pdf-model pdf-script
    pdf-script-worker pdf-syntax quorra-sound render-raster viewer-accessibility
    viewer-display-link viewer-host)
case "$target" in
    x86_64-pc-windows-msvc | x86_64-pc-windows-gnu)
        # Every workspace member, the root `Cargo.toml`'s three globs read as Cargo reads them, but
        # these four (ADR 5525): a list of the crates that name a platform `cfg` is kept in step
        # by hand and misses what it does not name (ADR 5310). Each crate left out is named once,
        # with why:
        # - `conformance` is the tree's own gates, run on the Linux machine they read, and three of
        #   its suites call `std::os::unix`;
        # - `pdf-fuse` is RFC 0003's Linux face, over `fuser`, whose build script asks for FUSE;
        # - `viewer-gtk` and `viewer-qt` are the toolkit hosts, checked on Linux, where their
        #   development files exist.
        # `print-windows` (ADR 5197), `windows-sandbox` (ADR 5285), and RFC 0003's Windows face
        # `pdf-projfs` over `windows-projection` (ADR 5477) are among those read.
        linux_only=" conformance pdf-fuse viewer-gtk viewer-qt "
        packages=()
        for manifest in crates/*/Cargo.toml tools/*/Cargo.toml raster/crates/*/Cargo.toml; do
            # A member's first `name` line is its `[package]`'s; its targets' come after it.
            package=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
            [ -n "$package" ] || { echo "no package name in $manifest" >&2; exit 1; }
            case "$linux_only" in *" $package "*) continue ;; esac
            packages+=("$package")
        done
        # On Linux these are empty crates, or their types alone, so the rounds' rustdoc reads none
        # of their Windows source; `--lint` documents them here, public and private, where they
        # compile (ADR 5438), as it does `darwin-sandbox` for macOS.
        documented=(print-windows windows-sandbox windows-projection)
        ;;
    aarch64-apple-darwin)
        packages+=(pdf-vfs pdf-vfs-ffi darwin-sandbox quorra-draw)
        documented=(darwin-sandbox)
        ;;
    *) usage ;;
esac
# A shipped program behind a feature — `tools/batch.sh`'s `install_featured` — is checked with that
# feature, in a run of its own package as it is built: `--all-targets` leaves out a binary whose
# `required-features` are off, so the run above would say nothing of the script worker (ADR 7735).
featured=(pdf-script-worker:engine quorra-sound:device)
if "$list"; then
    printf '%s\n' "${packages[@]}"
    exit 0
fi
if "$featured_list"; then
    printf '%s\n' "${featured[@]}"
    exit 0
fi
args=("$command" --all-targets --target "$target")
for package in "${packages[@]}"; do args+=(-p "$package"); done
# Encoded flags take precedence over RUSTFLAGS in Cargo. Preserve either form of caller flags,
# then append the mandatory warning policy to the form Cargo will actually use. `RUSTDOCFLAGS` and
# `CARGO_ENCODED_RUSTDOCFLAGS` are the same pair for rustdoc.
deny_warnings() {
    local plain=$1 encoded=$2
    if [ "${!encoded+x}" ]; then
        local separator=$'\x1f'
        export "$encoded=${!encoded}${!encoded:+$separator}-D${separator}warnings"
    else
        export "$plain=${!plain:+${!plain} }-D warnings"
    fi
}
deny_warnings RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
cargo "${args[@]}" || exit
for entry in "${featured[@]}"; do
    cargo "$command" --all-targets --target "$target" -p "${entry%%:*}" --features "${entry#*:}" || exit
done
if [ "$command" = check ] || [ "${#documented[@]}" -eq 0 ]; then
    exit 0
fi
# The public documentation is where a link to a private item fails; the private documentation is
# where a broken link in a private item's comment does. Both, as the rounds' rustdoc and the
# merge's `state.sh docs` hold them on Linux.
deny_warnings RUSTDOCFLAGS CARGO_ENCODED_RUSTDOCFLAGS
doc=(doc --no-deps --target "$target")
for package in "${documented[@]}"; do doc+=(-p "$package"); done
cargo "${doc[@]}"
cargo "${doc[@]}" --document-private-items
