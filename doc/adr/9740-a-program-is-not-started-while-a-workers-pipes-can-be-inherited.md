# 9740 — A program is not started while a worker's pipes can be inherited

Session 3221. Status: **accepted**, built in `crates/windows-sandbox/src/{lib,windows}.rs`, `crates/quorra-sound/src/client.rs` and
`crates/pdf-transform/src/executor.rs`. Context: review 3208's B21; ADRs 5285, 5309.

On Windows the three pipe ends a worker is given have to be inheritable when it is created, although its handle list names them.
The code allowed that on the ground that its process starts no other program meanwhile. That was so of the print program. In a
viewer, workers start from several threads and so does the sound helper, and the standard library's start gives a program every
inheritable handle. A helper that took a worker's end holds the pipe open after the worker is gone, and the reader waits for the
helper.

- **The flag is set, the worker created and the ends closed under one lock.** The lock is held for those calls and for no other
  part of a start.
- **A program that may outlive a worker is started by `spawn_apart`**, which takes the same lock on Windows and is the standard
  library's start elsewhere. The sound helper and the program a person names for `quorra-transform` are the two.

The URI handler and the desktop portal are started by names Windows does not have, and the one-shot tools `dism`, `icacls` and
`whoami` are started by programs that start no worker beside them, so those keep the plain start. The standard library's own lock
is not one another crate can take, which is why a start has to ask for this one by name.
