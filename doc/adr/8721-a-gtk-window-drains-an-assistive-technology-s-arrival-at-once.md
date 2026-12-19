# 8721 — A GTK window drains an assistive technology's arrival at once

Session 3065. Status: **accepted**. Context: ADR 8568 (nothing built until attended; "the two toolkit
windows publish at their next drain, at most `LISTEN_MILLIS` (two seconds) later"), ADR 0623 (why the
toolkit hosts poll), CLAUDE.md principle 2 ("Nothing eager").

`Bridge::new`'s `wake` is called on the adapter's thread when a client first asks for the tree and for each
request after. `quorra` wakes its loop with winit's proxy; the GTK windows only set an atomic and waited for
their listening timer, so a screen reader started after the window waited up to two seconds for the page.

**The GTK windows now drain at once.** ADR 0623's premise for GTK was that no `Weak<RefCell<Host>>` can
cross a thread; nothing needs to. The `wake` also sends on an `async-channel` (already in the graph through
`accesskit_unix`'s `zbus`; `viewer-gtk` alone names it), and a future spawned with
`glib::MainContext::spawn_local` when the bridge comes up awaits the receiver on the main loop and drains as
the timer does: `Host::act` and `Host::attend` in-process, `ConfinedWindow::drain` in the confined window.
Nothing is eager: the future is made where the bridge already is, after the first frame, and awaits without
a wakeup while nobody is there; it ends with the bridge's closure, the only sender. The timer stays as the
fallback for a wake whose borrow was refused.

**Qt stays on the poll.** Reaching `QApplication` from the adapter's thread needs a second hand-written
`unsafe` token through the cxx bridge (ADR 0623), which is a decision about `viewer-qt`'s narrow `unsafe`
and not taken here. In this environment Qt's own AT-SPI bridge stirs the window when the bus is enabled, so
its figure below is under the two seconds, but nothing in this tree promises that.

## Measured

Under `xvfb-run -a` and `dbus-run-session`, with `at-spi-bus-launcher` and `at-spi2-registryd` started
and `IsEnabled` false, a debug build opening `doc/pdf.js/test/pdfs/basicapi.pdf`: the window up for eight
seconds, then `org.a11y.Status.IsEnabled` set true, then the time
until AccessKit's application (`ToolkitName`) has a window with children on the accessibility bus — what a
client can first read. Five runs each, milliseconds:

| window | before | after |
|---|---|---|
| `quorra-gtk` | 504, 530, 546, 639, 946 | 117, 159, 159, 190, 290 |
| `quorra-gtk --confined` | 279, 375, 406, 447, 856 | 136, 139, 203, 282, 362 |
| `quorra-qt` (unchanged) | 273, 492, 526, 594, 673 | — |

Medians 546 → 159 ms in-process and 406 → 203 ms confined. Neither "before" reached two seconds: GTK's
own accessibility bridge wakes the window when the bus is enabled, much as Qt's does, which is luck the
change no longer rests on. What remains after it is AccessKit's own activation and the first publish.

No test: the wake crosses a thread only under a real AT-SPI adapter, which no test here brings up; the
figures are the evidence.
