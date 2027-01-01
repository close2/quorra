// The application entry and local image sink, declared without naming a Qt type.
//
// `#[cxx::bridge]`'s `include!` names this file, and the header cxx generates from the bridge
// includes it — so anything Qt in here would put Qt in front of the generated header and make the
// dependency circular. The Qt is in `window.h`, which only `window.cpp` includes.
//
// The forward declarations below are the bridge's own types. `Host` is the opaque Rust type;
// the five structs are the shared ones, defined in the generated header.
#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace quorra_qt {

struct Host;
struct Starting;
struct AList;
struct AnArchive;
struct QtRow;
struct QtFrame;
struct QtControl;
struct QtMeasure;
struct QtQuad;
struct QtUpdate;

// Defined only in window.cpp; a local value, never a host-owned cache.
class QtFrameSink;
void append_frame(QtFrameSink& sink, QtFrame frame, rust::Slice<const std::uint8_t> pixels);

/// Builds the window around `host`, shows it, and runs `QApplication::exec`.
///
/// `quit_after` is a millisecond count after which the application quits by itself, which is what
/// makes a run under `Xvfb` terminate; zero means never. Returns what `exec` returned.
std::int32_t run_qt_host(rust::Box<Host> host, std::int32_t quit_after);

/// Shows the window of a program started without a document until one is chosen in it or it is
/// closed, and leaves in `start` what was (ADR 11405). `quit_after` is `run_qt_host`'s.
void run_qt_start(Starting& start, std::int32_t quit_after);

/// Puts the document at `path` in KDE's list of files, or with `gone` takes it out, where the desktop
/// is KDE's (ADR 11406).
void tell_the_desktop(rust::Str path, bool gone);

/// Builds the window around `host` on Qt's offscreen platform and makes the checks only a running
/// `QApplication` can make: one sentence for each that failed, so an empty answer is a pass.
///
/// `chosen` is a file that exists, for the chooser to be answered with. Called by the crate's
/// tests and nothing else; it is compiled into the library because `build.rs` builds one C++ unit.
rust::Vec<rust::String> window_checks(rust::Box<Host> host, rust::Str chosen);

/// Builds the window around `host` on Qt's offscreen platform, applies its chrome, and answers
/// each heading on the menu bar as `"<title>: shown"` or `"<title>: hidden"`, in the bar's order:
/// what §12.2's `/HideMenubar` reached (ADR 6189). Called by the crate's tests and nothing else.
rust::Vec<rust::String> menu_bar_shown(rust::Box<Host> host);

/// Builds the window around `host` on Qt's offscreen platform and checks §12.7's controls in it, on
/// the form `host/tests/window_checks.rs` writes: one sentence for each check that failed. Called by
/// the crate's tests and nothing else.
rust::Vec<rust::String> form_checks(rust::Box<Host> host);

/// Builds the window around `host`, whose print is granted, on Qt's offscreen platform and holds the job
/// on its first page while the viewer has not answered for it, to the answer or to a `cancel` (ADR
/// 11567): one sentence for each check that failed. Called by the crate's tests and nothing else.
rust::Vec<rust::String> uncounted_print_checks(rust::Box<Host> host, bool cancel);

/// Builds the window around `host` on Qt's offscreen platform and checks the line above the page in it
/// (ADR 11213), on the damaged form `host/tests/window_checks.rs` writes: one sentence for each check
/// that failed. Called by the crate's tests and nothing else.
rust::Vec<rust::String> message_checks(rust::Box<Host> host);

/// The same of the strip beside the page (ADR 11427), on a document one person signed and one drew on.
rust::Vec<rust::String> strip_checks(rust::Box<Host> host);

} // namespace quorra_qt
