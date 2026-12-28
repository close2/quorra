# 3457 — One thread for the windows, and a look that is held

2026-12-28, `pdf-viewer-lane3`, `round-3457` at `2d9f2f123`. Two tests of the joined tree that failed on CI (run 52220106898) and passed
here. No code of the program changed.

- **The Qt window's checks run on one thread.** Qt takes the first thread that uses it for the main one, for the life of the process, and
  asks the application's event filters only there (`QCoreApplicationPrivate::notify_helper` and `theMainThread`, the same in 6.4.2 and 6.8.2).
  `cargo test` gives each test a thread of its own, so a window built by the second test had filters nobody asked: Qt said "QApplication was
  not created in the main() thread". It failed here too as soon as `cargo test` ran it. The program cannot be in that state: `viewer_qt::run` is
  its one call into Qt and `main` makes it. The three tests that build a window now do it on one thread they share, which
  also replaces the lock that kept them apart. What they ask is unchanged.
- **The first look is held, not raced.** The page's own read is handed out in the tick that lands the look, and where the window's thread stands
  still for a moment in that tick, the whole page lands before the tick ends. A pause of 300 ms put there gave CI's answer: page one
  coarse, page two not. The reader then has the page whole at once, which is right, so the test asked too much. It now holds the page's own read out
  until it has seen the look, with the switch the file's other tests use, and also asks that the read is out.
- **A missing decoder is named.** Without `pdf-sandbox-worker` in the target directory the same test failed on page one with the same sentence. It
  asks for the worker first now, as the tests of a clip do.
- **Question.** None. ADRs 10743 to 10745 are unused.
- **Seen and left.** `send_refuses_a_location_on_this_machine_by_name` takes a fixed port, so two copies of the `viewer-ffi` binary at once can
  meet there.

**Gates.** On the round's tree under `xvfb-run`. `cargo test -p viewer-qt -p viewer-ffi`: exit 0; nextest over the same two, twice: 396 passed, 1 skipped. The
library binary of `viewer-qt` 50 times (24 of them four at once on four processors, 6 on one test thread), its window checks 60 times eight at
once on two processors, `viewer-ffi`'s 12 times on four, and the first look 200 times sixteen at once on two: 0 failed. Strict clippy over both
crates, all targets: exit 0. Conformance: 611 of 612 passed; the one is
the teaching stamps, which the joined tree already owed and no file of this round is named in. No walk was run.
