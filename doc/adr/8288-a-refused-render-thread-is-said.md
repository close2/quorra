# 8288 — A render thread the machine refuses is said, once

Session 3010. Status: **accepted**. Finding 2479-K09. Context: CLAUDE.md principle 1, trap 5,
`crates/viewer-device/src/renderer/thread.rs` (`spawn`, `spawn_with`), `renderer/window.rs` (`thread_refused`),
`crates/viewer-ui/src/bin/quorra/surface/device_frame.rs` (`put_up`).

## What was wrong

`spawn` turned a refused `std::thread::Builder::spawn` into `thread: None` with `.ok()`. The renderer went with the
closure that never ran, every `ask` was answered by nothing, and the window drew no page on either lane and said nothing.

## Decision

`spawn` returns `Result<Link, String>`, the sentence "the page renderer's thread was refused: …", in the words
`read_back` already uses for its own thread. The window keeps it and hands it out once through
`Window::thread_refused`; quorra's `put_up` takes it, says it on the terminal in `swapchain_refused`'s words (this window
cannot present again until it is restarted; `--cpu` draws every page on the processor) and returns
`Rendered::Failed`, which marks the page and stops the scheduler asking. The spawn goes through `spawn_with`, a seam a test
refuses it through.

## Tests

`thread::tests::a_refused_render_thread_is_said`: a spawner that answers "no thread to spare" yields exactly that sentence.
