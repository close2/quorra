# 3208 — The confined workers audited: what they may ask, and what is believed

2026-12-22, worked in the worktree `pdf-viewer-audit3208`, on main at `d836292e2`. This is a read-only
audit of the line between the confined workers and the processes that start them, on Linux, macOS and
Windows: the transports, the sandbox layers, the script and media workers, the confined windows and
the mounted file systems. The worker was taken as hostile throughout.

Review: `doc/reviews/3208-the-confined-workers-and-what-they-may-ask-audit.md`. Findings:
`doc/reviews/3208-the-confined-workers-and-what-they-may-ask-audit/findings.json` (`3208-B01` to
`B22`: 0 high, 17 medium, 5 low). The ones to take first:

- a clip's stated duration aborts the window when it is played, with an honest worker (B17);
- a soft mask that names itself overflows the window's stack (B16);
- one number that is not finite from a script worker stops every later save of the document (B04);
- the image decoder's parent has no deadline on its writes, waits without a kill, and gives the worker
  the window's own standard error (B02, B03);
- `tgkill` is open to every process where the kernel has no Landlock signal scope (B01);
- a confined GTK tab puts a worker's text on the clipboard unasked (B05).

Two patterns: repairs made in `confined-transport` never reached `pdf-sandbox`'s own parent, and the
host rests in three places on a bound that only the worker keeps.

What holds: the framing and its counts, the pictures' sizes, the saves, the files a document names, a
script's reach, and the mounts' commits. The review lists the alarms that did not stand and what was
not read: the media decoders inside their worker, older code of four `pdf-sandbox` files, and parts of
the script engine's tables.

Findings of 2366, 2387, 3170 and 3174 that are still open were not filed again. No question was filed.
No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).
