# 9739 — A Windows worker is its job's only process

Session 3221. Status: **accepted**, built in `crates/windows-sandbox/src/windows.rs` and
`crates/pdf-sandbox/src/{lockdown,lockdown_windows}.rs`. Context: review 3208's B18; ADRs 5078, 5079, 5285, 5289, 5309.

On Linux a worker's filter leaves it no call that starts a program. On Windows its job object limited each process's memory and
not how many there were, so a worker taken over could start any program its token may run, each with the whole ceiling again. The
limit was left open for a decoder that a print worker started, and ADR 5289 ended that: no worker starts a process.

- **The job admits one process**, and the worker is it. The limit holds whether or not the container was granted.
- **The child-process policy is the second layer**, given at creation beside win32k's.
- **The worker has no console.** A console program started by a program without one is given one, and its host is a second
  process. One that shares its starter's console holds a handle to what a person types there. A worker's three streams are pipes,
  so it needs neither.
- **The limit is read back** from inside, as every layer is, and carried in the greeting's byte beside the other three. A worker
  without it says so through `shortfall`. A reader of the older byte refuses the new one, and both ends are built from one tree.
