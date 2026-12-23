# 9792 — A question names the program the window would use

Status: accepted. Session 3230. Review 3226 finding J09. Completes ADRs 3217 and 3280. Code:
`crates/viewer-host/src/native_window.rs` (`opener`, `media_opener`), `crates/viewer-host/src/policy.rs`,
`crates/viewer-ffi/src/window.rs`.

## Context

In a window of the C interface a link, a launched file and a clip go to the program hosting it. The
sentence after the act said so. The question before it named `xdg-open` or the desktop's portal, neither
of which a Windows host has.

## Decision

The questions and the warnings that name an opener take it as an argument. `NativeWindow` answers with
`URI_HANDLER` and `DESKTOP_PORTAL`, which the GTK and Qt windows use; the C interface's window answers with
the name its later sentence already used, `HOST_OPENER`. It is an argument and not a default inside the
sentence, so a caller cannot forget it.

## Tests

`a_question_names_the_opener_the_window_has` in `viewer-host`, and
`a_question_about_a_link_names_the_host_as_its_opener` in `viewer-ffi`.
