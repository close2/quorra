//! Finds Qt 6, generates the bridge, runs `moc`, and compiles the host's C++.
//!
//! This is the whole of what `doc/todo/30` meant by "Qt costs a C++ bridge and a build step",
//! and it is worth reading as the cost itself. `cxx-qt-build` locates Qt through `qmake6` on
//! `PATH`, hands `cxx` the bridge module to generate `extern "C"` shims from, runs `moc` over
//! every header named here — `cpp/window.h` declares four `Q_OBJECT` classes and moc is what
//! makes their metaobjects — compiles the C++, and links `QtCore`, `QtGui` and `QtWidgets`.
//!
//! **A machine without Qt 6's development files cannot build this crate**, exactly as a machine
//! without GTK 4's cannot build `viewer-gtk`. That is a host binding a platform rather than a
//! defect: ADR 0246 records where it is excluded (the three cross-target checks) and where it is
//! installed (CI's two jobs, beside GTK's).
//!
//! `cc_builder` is deliberately not used. It is an `unsafe fn` in `cxx-qt-build` 0.9, and
//! `include_dir` plus `cpp_file` reach the same result through the safe interface — which
//! matters here more than usual, because this crate's `unsafe` position is one of the things the
//! round exists to establish.

// A build script's job is to abort the build when its environment is not what Cargo promises,
// and the panic message is the diagnostic a developer reads — the same argument
// `pdf-font/build.rs` and `pdf-spec/build.rs` make.
#![expect(
    clippy::expect_used,
    reason = "aborting the build is the intended and only useful failure mode here"
)]

/// Forces the linker to want `cxx-qt`'s initializer *before* it reads the archive that has it.
///
/// **This is a workaround for somebody else's ordering, and it is here because the alternative
/// is a machine requirement made silently.** `cxx-qt-build` puts the *call* to the crate
/// initializer in its own static library linked `+whole-archive`, and `rustc` places that
/// library **after** the rlib whose bundled C++ object *defines* the initializer. A linker that
/// resolves archives in one left-to-right pass has already walked past the definition by the
/// time it meets the reference, so it reports
///
/// ```text
/// call-initializers.cpp:2: error: undefined reference to 'cxx_qt_init_crate_viewer_qt'
/// ```
///
/// `lld` does not, because it keeps every archive member as a lazy symbol for the whole link and
/// fetches one when a later reference needs it — which is why this never appeared on a machine
/// that has `lld` and appeared on every GitHub runner, which does not. `qt-build-utils` picks
/// the first of `lld`, `ld.gold`, `mold` that it can run (`QtPlatformLinker::init`), so the
/// runner gets `gold` and this tree got a link error in `test` while `check` passed — `clippy`
/// links no binaries. ADR 0463 reproduced it here by removing `lld` from `PATH`.
///
/// `-u SYMBOL` enters the symbol as undefined at the start of the link, so the definition is
/// pulled out of the rlib when it is read rather than skipped. It is a no-op under `lld`, where
/// the symbol is resolved anyway, and it costs one linker argument.
///
/// **One property worth knowing before an upgrade**: `-u` on a symbol nothing defines fails the
/// link. So if `cxx-qt-build` ever renames its initializer, this says so at once, by name, rather
/// than quietly leaving the initializer uncalled — which is the direction to fail in.
///
/// Linux only, because the linker choice this repairs is Linux's: `-Wl,` is not Windows' spelling
/// and Mach-O prefixes an underscore to the symbol.
fn want_the_initializer_before_the_archive_is_read() {
    if std::env::var_os("CARGO_CFG_TARGET_OS").as_deref() != Some("linux".as_ref()) {
        return;
    }
    // `cxx-qt-build`'s own `crate_init_key`: `crate_` and the package name, hyphens replaced.
    let package =
        std::env::var("CARGO_PKG_NAME").expect("cargo sets CARGO_PKG_NAME for a build script");
    println!(
        "cargo::rustc-link-arg=-Wl,-u,cxx_qt_init_crate_{}",
        package.replace('-', "_")
    );
}

/// Whether this machine has `QtPrintSupport`'s development files.
///
/// **The one Qt module this crate asks for conditionally, and the reason is that it is the one it
/// can do without.** `QPrinter` and `QPrintDialog` are what RFC 0004 §5 wants of a Qt host, and a
/// machine that has Qt 6 Widgets and not `QtPrintSupport` is a real configuration — the module ships
/// in its own package on several distributions. Asking for it unconditionally would turn a window
/// that cannot print into a crate that cannot build, which is a worse answer than a window whose
/// print key shows what would print and says it has no printer.
///
/// `qmake6 -query QT_INSTALL_HEADERS` is how `cxx-qt-build` finds Qt itself, so a header under the
/// directory it names is the same question asked the same way. The C++ asks it a second time, as
/// `__has_include(<QtPrintSupport/QPrintDialog>)`, rather than being told the answer through a
/// preprocessor definition: `cc_builder` is an `unsafe fn` in `cxx-qt-build` 0.9 and this crate's
/// whole `unsafe` position is one hand-written token in `src/bridge.rs`. The two questions have
/// one answer because they are the same question about the same directory. ADR 1203.
fn has_print_support() -> bool {
    let Ok(output) = std::process::Command::new("qmake6")
        .args(["-query", "QT_INSTALL_HEADERS"])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let headers = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    !headers.is_empty()
        && std::path::Path::new(&headers)
            .join("QtPrintSupport")
            .join("QPrinter")
            .exists()
}

fn main() {
    println!("cargo::rustc-check-cfg=cfg(qt_print_support)");
    let printing = has_print_support();
    if printing {
        println!("cargo::rustc-cfg=qt_print_support");
    }
    let mut builder = cxx_qt_build::CxxQtBuilder::new();
    if printing {
        // RFC 0004 §5's `QPrintDialog` and `QPrinter`, which `cxx-qt-lib` binds no type of — so
        // they are named in `cpp/window.cpp` and nowhere else, and this is the module that
        // resolves and links them.
        builder = builder.qt_module("PrintSupport");
    }
    builder
        // Three modules, named one by one: `qt_module` adds an include directory per module and
        // does not follow Qt's own dependencies, so asking for Widgets alone finds `QWidget` and
        // not `QImage`. Qt Quick is deliberately absent — this is a widget host, and §12.7's
        // controls are `QLineEdit` and `QCheckBox` rather than QML items.
        .qt_module("Core")
        .qt_module("Gui")
        .qt_module("Widgets")
        .file("src/bridge.rs")
        // `cpp/` so that the bridge's own `include!("viewer-qt/host.h")` and the C++'s
        // `#include "window.h"` both resolve.
        .include_dir("cpp")
        // A header, so `cxx-qt-build` runs `moc` over it and compiles what moc writes.
        .cpp_file("cpp/window.h")
        .cpp_file("cpp/context_menu.cpp")
        .cpp_file("cpp/dialogues.cpp")
        .cpp_file("cpp/early_keys.cpp")
        .cpp_file("cpp/message_line.cpp")
        .cpp_file("cpp/comments.cpp")
        .cpp_file("cpp/errands.cpp")
        .cpp_file("cpp/finds.cpp")
        .cpp_file("cpp/page_list.cpp")
        .cpp_file("cpp/noting.cpp")
        .cpp_file("cpp/recent.cpp")
        .cpp_file("cpp/ribbon.cpp")
        .cpp_file("cpp/settings.cpp")
        .cpp_file("cpp/smaller.cpp")
        .cpp_file("cpp/signature_strip.cpp")
        .cpp_file("cpp/start.cpp")
        .cpp_file("cpp/tools.cpp")
        .cpp_file("cpp/window.cpp")
        .build();
    println!("cargo::rerun-if-changed=cpp/context_menu.cpp");
    println!("cargo::rerun-if-changed=cpp/dialogues.cpp");
    println!("cargo::rerun-if-changed=cpp/dialogues.h");
    println!("cargo::rerun-if-changed=cpp/early_keys.cpp");
    println!("cargo::rerun-if-changed=cpp/early_keys.h");
    println!("cargo::rerun-if-changed=cpp/message_line.cpp");
    println!("cargo::rerun-if-changed=cpp/message_line.h");
    println!("cargo::rerun-if-changed=cpp/comments.cpp");
    println!("cargo::rerun-if-changed=cpp/comments.h");
    println!("cargo::rerun-if-changed=cpp/errands.cpp");
    println!("cargo::rerun-if-changed=cpp/errands.h");
    println!("cargo::rerun-if-changed=cpp/finds.cpp");
    println!("cargo::rerun-if-changed=cpp/finds.h");
    println!("cargo::rerun-if-changed=cpp/page_list.cpp");
    println!("cargo::rerun-if-changed=cpp/page_list.h");
    println!("cargo::rerun-if-changed=cpp/noting.cpp");
    println!("cargo::rerun-if-changed=cpp/noting.h");
    println!("cargo::rerun-if-changed=cpp/parts.h");
    println!("cargo::rerun-if-changed=cpp/pressed_at.h");
    println!("cargo::rerun-if-changed=cpp/recent.cpp");
    println!("cargo::rerun-if-changed=cpp/recent.h");
    println!("cargo::rerun-if-changed=cpp/ribbon.cpp");
    println!("cargo::rerun-if-changed=cpp/ribbon.h");
    println!("cargo::rerun-if-changed=cpp/settings.cpp");
    println!("cargo::rerun-if-changed=cpp/settings.h");
    println!("cargo::rerun-if-changed=cpp/smaller.cpp");
    println!("cargo::rerun-if-changed=cpp/smaller.h");
    println!("cargo::rerun-if-changed=cpp/signature_strip.cpp");
    println!("cargo::rerun-if-changed=cpp/signature_strip.h");
    println!("cargo::rerun-if-changed=cpp/start.cpp");
    println!("cargo::rerun-if-changed=cpp/tools.cpp");
    println!("cargo::rerun-if-changed=cpp/tools.h");
    println!("cargo::rerun-if-changed=cpp/window.cpp");
    println!("cargo::rerun-if-changed=cpp/window.h");

    // After `build()`, so that this argument is the last word on the subject.
    want_the_initializer_before_the_archive_is_read();
}
