# Confinement on macOS and Windows

Status: **open for the Windows face's writes and a person at the notebook; macOS is done (ADR 4521).**
`pdf-vfs`'s Windows face is Windows' Projected File System, `pdf-projfs` over `windows-projection`,
its worker started under `Profile::Interpreter`'s layers (ADR 5477). The viewer builds and ships
on all three platforms (ADR 0194). The printer's worker reads every document `quorra-print` prints
on Windows, in an AppContainer, a job object, with win32k refused and under a restricted token
(ADRs 5077 to 5081, 5157, 5159, 5197 to 5199, 5221), the image decoder's worker is started under
the same layers (ADRs 5285 to 5289), and so are the script's, the media's, the transform's, the
confined window's page worker and the archiving runner's, each in its profile's container at its
profile's ceiling (ADRs 5309, 5350); the transform suite's worker runs the program on Windows over
the pipe, its documents crossing as bytes (ADR 5389), and the media worker's ring is a section the
host writes into the worker's handle table (ADR 5390).
Priority: 35 — capability. Nothing is wrong here; something does not exist.
Corpus: — (this is not a question about any document)
Clauses: none. Principle 3, not the standard.
Code: `crates/print-windows/src/confined/`, `crates/print-windows/src/abi/confine.rs`,
`crates/windows-sandbox`, `crates/windows-projection`, `crates/pdf-projfs`,
`crates/pdf-sandbox/src/windows_start.rs`,
`crates/confined-transport/src/host.rs`,
`crates/pdf-sandbox/src/lockdown_windows.rs`,
`crates/pdf-sandbox/src/lockdown.rs`, `crates/pdf-sandbox/src/lockdown_linux.rs`,
`crates/pdf-sandbox/src/lockdown_macos.rs`, `crates/pdf-sandbox/src/watch.rs`, `crates/darwin-sandbox`,
`.github/workflows/ci.yml`'s `platforms` and `snapshot` jobs.

**Read [`_image-codecs-and-the-sandbox.md`](_image-codecs-and-the-sandbox.md) first if the
thought is "remove the codecs and the problem goes away".** It does not: all three decoders are
already pure safe Rust with no dependencies and compile on every platform, and the sandbox exists
for resource exhaustion and panic isolation, which are as true off Linux as on it.

## What is true today

`pdf-sandbox` compiles everywhere. On Linux it confines the worker with seccomp-BPF, Landlock and
`RLIMIT_AS`. On macOS the worker enters a Seatbelt profile of `(deny default)` and the process that
started it holds its ceiling by watching its footprint (ADR 4521). On Windows the decoder's worker
is created by `windows-sandbox` (ADR 5285) suspended, with win32k's system calls refused, under a
restricted token, in the AppContainer `quorra-sandbox-worker` where its program's folder grants one
(ADR 5197), and held in a job object at its profile's ceiling before it runs; it reads each layer
back and greets with `SystemCalls::Windows` (ADR 5286), and `Confinement::shortfall` names each
layer that did not hold. A process in a container can make no pipe and so start no worker; the
print worker decodes its images in itself (ADR 5289). `tests/confinement_windows.rs` holds a probe pair per refused thing,
and `examples/worker_start.rs` measures the start (ADR 5287). The other workers are started the same
way by `confined-transport`'s `Host::start_under`, which names the worker's profile so that its job
holds that profile's ceiling before the worker runs, each profile in a container of its own
(`lockdown::container_for`, ADR 5309): the script's (`Profile::Script`), the media's
(`Profile::Media`), and the confined window's `pdf-view-worker`, the archiving runner's and
`quorra-transform`'s `quorra-transform-worker` (`Profile::Interpreter`, ADRs 5350, 5389). The media
worker's ring is an unnamed section backed by the paging file, which the host maps read-only and
writes into the worker's handle table with the rights to map it and no other (ADR 5390). `confinement_windows` asks
each profile's layers the same pairs, and a commit of half its ceiling they must allow. `quorra`'s
first line on Windows names the workers that get the layers and the grant the container needs.

What a Windows worker with no layers still gets — one started by `Host::start` rather than
`start_under`, which is `pdf-vfs`'s alone — and it is not nothing:

- **The worker process**, so a decoder panic costs one image rather than the viewer — release
  builds are `panic = "abort"`, and this is the reason that matters most in practice.
- **The request deadline**, which on Windows is a reader thread and a channel timeout because
  `poll` is POSIX. On a platform with no address-space ceiling this is the *only* bound left on a
  hostile file's decode, which is why it was worth the thread.
- **`decode.rs`'s `MAX_PIXELS` and `MAX_SAMPLES`**, which are a discipline rather than a fact.

What it does not get: a system-call filter, so the worker's filesystem and network are the
process's own; and an address-space ceiling, so a decompression bomb is bounded only by the
machine.

**The printer, on Windows** (RFC 0017 section 4.4's phase 4): `quorra-print` reads,
interprets and writes each document in a worker — `quorra-print-worker`, a program of its own that
imports neither `user32.dll` nor `gdi32.dll` — which its broker creates suspended with win32k's
system calls refused from creation (ADR 5157), in the AppContainer `quorra-print-worker` with no
capability (ADR 5159) and under a restricted token made one with the container's (ADR 5221), and
holds in a job object (5 GiB of committed memory per process, ended with
the broker, ADR 5078, and a budget of processor time that grows with the pages, which no other
worker has, ADR 10610) before it runs, with an environment and a directory of the system's own as
every Windows worker has, and `LOCALAPPDATA` beside them for the container (ADRs 10614, 10690); the
worker reads the policy and its token back (ADR 5079)
and every call into the print system is the broker's (ADR 5077), which holds the worker to what
the person asked, step by step: the table and its rules are `confined/policy.rs`'s (ADR 10611). A job
the queue took is reported as sent whatever becomes of the worker (ADR 10613), and what the print
system answered is the result whatever a living worker reports (ADR 10687). The report's line names each
layer that holds and each that does not. It is the default (ADR 5199): `--unconfined` reads in the
process and says so; `--choose`'s dialog is the broker's, its answer carried into the worker
(ADR 5238). The container runs only
what `ALL APPLICATION PACKAGES` may read and execute, which `quorra-print --install` grants on each
shipped worker beside it, by name from `confined/shipped-workers.txt`, once after each unpacking, and
which the broker reads before it starts a worker, refusing by name (ADRs 5197, 10612). A print worker
that any of its layers is missing from is not used (ADR 10616). A warm
start costs about 21 ms over the in-process job on a two-core notebook (ADR 5198), and each
stage is held to its machine's band in `doc/checks/print-start.toml` (ADR 5223), CI's row taken
over the fourteen warm starts of seven runs and judged by the median of a run's two (ADR 6190). The worker delay-loads the three libraries only a decoder's start names,
which cost its `hello` 2.4 ms on the notebook once it decoded in itself (ADR 5349). The C ABI's job is held in the same worker and driven a step at a time, its settings
sent with each step and its state read back (ADR 5254): `quorra_print_job_open` is confined on
Windows with the worker beside the host's program, `quorra_print_job_open_in` names another or
reads in the caller's process, and `quorra_print_job_confinement` says which. CI's `print-windows` job checks the worker's imports,
tries each layer (`examples/confinement_probe.rs`, `examples/confinement_worker.rs`) and prints
through the worker.

## The printer's worker: what is left, in order

1. **A person at the notebook** to answer the brokered dialog and a confined C job's question,
   which no session without one can (ADRs 5238, 5254).

## What is owed: option 1, per platform

The three ways out are in ADR 0194's context; option 3 was taken. Option 1 is what closes this
file. macOS's half is built (ADR 4521); Windows' decoder and print worker are built (ADRs 5285 to
5289), the script's and the media's (ADR 5309), the page worker's (ADR 5350), the transform
suite's (ADR 5389), the media worker's ring (ADR 5390) and `pdf-vfs`'s Windows face, whose worker
is started under `Profile::Interpreter` (ADR 5477). What is left:

1. **The Windows face's remaining writes.** A page's delete, a copy into `pages/` under a new
   name, and a copy into `attachments/` and its delete reach the core (ADR 6749), and so do a copy
   onto an existing page's name, A1532's replacement, and an overwrite of `meta/info.json`
   (ADR 6781), and a name spelled in another case past the pages the document now holds is
   found, `Vfs::names` naming what a binding holds (ADR 6789). A replacement the core refuses
   at its close is discarded from the folder at once, so the name reads its page again rather
   than shadowing it until `clear` (ADR 6829).
2. **`Client-ProjFS` is the face's one install step** (A2160): `quorrafs-projected --install`
   turns it on as an administrator, the first run's refusal names it, the Windows snapshot ships
   the program with `pdf-vfs-worker` and its README says the step, and CI's Windows job takes the
   same step before `pdf-projfs`'s `projected` tests (ADR 6790). Left: a Windows with the feature
   off, which the notebook is not to be left as, has not run `--install` end to end; nor has a
   token without elevation, which `runas /trustlevel:0x20000` from the notebook's session does
   not give (it keeps the High label).
3. **`pdf-vfs`'s `a_identity` on Windows** passes: a commit that waited on the lock of a file a
   first commit renamed away compares that file's length and times with the file the path names
   now, and is `ESTALE` where they differ (ADR 6813); CI's Windows job runs `a_identity`. Left:
   a file identity (volume and file index) in place of the attributes, which needs a Windows call
   the standard library does not yet state and `pdf-vfs` may not make.

**Windows.** A *job object* gives the ceiling (`JOB_OBJECT_LIMIT_PROCESS_MEMORY`), and the
AppContainer, win32k's refusal and a restricted token give the rest. `#![forbid(unsafe_code)]` was
settled as macOS settled it: the raw calls are `windows-sandbox`'s, a crate that reads no PDF byte,
and every crate that does keeps its `forbid` (ADR 5285).

**macOS** is built, and ADR 4521 has the measurements: `setrlimit(RLIMIT_AS)` is refused there and
does not bound an allocation, so the ceiling is held from outside; `sandbox_init` in the worker, the
place Linux installs seccomp, carries no filesystem and no network; the App Sandbox's entitlements
attach to a signed bundle and cannot confine a helper started with a pipe.

## What a round taking either owes

- A test that fails on a kernel that should confine and cannot, in the shape
  `a_confined_process_cannot_open_a_file` already has. The four Linux tests are
  `cfg(target_os = "linux")` and each new platform adds its own rather than widening those: the
  question "does the *kernel* refuse this" is asked differently everywhere.
- A `SystemCalls` variant or a wider `Confinement`, so that "confined by a job object" is not
  reported as "confined by seccomp". The vocabulary is deliberately small today because there is
  one mechanism.
- The startup sentence in `quorra` narrows or goes away, and it is the visible half: a person
  running the Windows build is told what this build cannot enforce, and that sentence is a promise
  to keep accurate.
