# The environment, and the agreements that go with it

Moved here so that `CLAUDE.md` holds only principles and `doc/HANDOVER.md` only an index.
**Read this before running anything**: the machine, the user the agent runs as, what it
can and cannot open a window on, and where the build lands.

## The rules, one line each — the part of this file every round reads

Every rule below is an incident with an argument, and the argument is in the section the rule
names; a round reads this block, and opens the section only where a line bites (ADR 1639).

- **One heavy walk on the machine at a time**, or two on the lock's two lanes, and you wait for
  it: `ulimit -u 8192; tools/bounded.sh --lock --round <session> --tree <GiB> -- <command>` —
  the wrapper, never a bare `flock`, so the wait is a line of `$HEAVY_WALK_LOG` (ADR 1646)
  and the descriptor stays with the wrapper, which hands the command `HEAVY_WALK_HELD_BY` (ADR
  1674); a locked command runs at four rayon threads unless the caller set `RAYON_NUM_THREADS`
  (ADR 1766); `--data` never above 12 GiB. **The outermost wrapper declares the walk's kind**
  (ADR 1684): `--tree 6` or less is a small walk, one that ends within 600 s, and may run on the
  second lane beside another; a larger tree takes the first; `--clock` is a run whose verdict is
  a time — a band, a floor, an A/B, a reference program on a budget — and runs alone, the second
  lane still granting small walks while it waits for the first (ADR 1869); `--long` is a run whose
  length is its own choice — a fuzz campaign, a seed census, any walk past 600 s — and holds the
  second lane only (ADR 1756). Walks are granted in the order they asked, and a wait stopped
  before its grant is a line too, `lane=-` (ADR 1790).
- **What is not a walk runs bare**: `cargo test -p conformance` and crate-scoped checks take no
  lock (habit 107); a `tools/state.sh` section takes the lock itself, each walk in the lane it
  declares, so it runs as `tools/state.sh --round <session> <section>` (ADR 1698);
  `tools/state.sh gates-cost` names each command a batch ran under the lock, with its queue
  (ADR 1718).
- **A corpus gate builds the sandbox worker inside its hold**, as the wrapper's own `--build
  '--profile gates -p pdf-sandbox --bins'` (`--release` for a release walk), never as a build
  before it (trap 109, ADR 1710); never a tool that forks per package or per input without the
  bound (trap 116).
- **A wait returns within 240 s**: a command that can run longer starts as `tools/wait.sh --start
  <log> -- <command>` and is waited for with `tools/wait.sh <log>` under a harness timeout of
  270 000 ms, re-issued while it exits 75; no wait-loop of a round's own runs past 240 s, and one
  Bash call and one response each carry one wait (ADRs 1976, 1977; traps 204, 208). A longer call
  outlives the five-minute prompt cache, and the next request writes the whole context again.
- **No `git stash`, no `git checkout -- .`, no `git restore .`, no `git add -A` or `-u`, no
  whole-file `cp` restore**: name the paths you mean. A before-and-after is a patch of your own.
- **Format only your own files**, one by one: `rustfmt --edition 2024 <file>`; never `cargo fmt --all`
  and never a binary root's `#[path]` children.
- **Kill by pid or process group you hold**, never `pkill -f`, never `pkill -x <shared name>`,
  never a `pgrep -f` wait-loop on your own command line. Exit 144 with intact output is a neighbour.
- **Scratch goes under `scratchpad/r<round>/`** and nowhere a sibling also writes; nothing of yours
  under the workspace globs (`tools/__pycache__`, a crate under `scratchpad/`): a script under
  `tools/` runs as `python3 -I -B`, because `-I` ignores `PYTHONDONTWRITEBYTECODE` (traps 114, 195).
- **Edit a shared file by targeted replacement, re-read immediately before the write**, never by
  read-whole/write-whole from a copy taken earlier; `assert s.count(anchor) == 1`; read
  `git diff --stat` after a scripted splice.
- **A build error in a crate you were not given is a neighbour mid-edit**: wait and retry; a timing
  failure at load average above 12 is a neighbour building — `uptime` first.
- **Name the worktree in every `git` command** (`git -C <worktree>`), and write a commit message
  to a file for `-F`.
- **Run the viewer under Xvfb only as *The machine, the account and the display* says**; drive a
  host feature in every window before calling it done.
- **A measurement builds its own `--release` binary first** and never runs from the main
  checkout's `target/`; two exported trees are `tools/batch.sh export <session> --as <name>`
  twice, each with its own target directory and `export-sums` (ADR 1890, trap 129).

## Working agreements

- You are running as your own user.  Obviously not a real sandbox, but you do not need to ask
  before deleting files,...   You are not able to modify global config or install anything globally.
  Evaluate if installing something globally by asking the human or creating a user local
  copy / installation automatically is the better choice.
- If a proposed fix looks wrong for this setup, say so instead of running it.
- **The rendering library is this tree's `raster/`**, a sub-project wired in by path
  (`d9bc96b2`), so a change that spans the viewer and the library is one change in one tree, under
  this tree's gates and the library's own (`raster/CLAUDE.md`).
- **The byte-for-byte determinism contract is officially relaxed** (owner, 2026-08-26;
  `raster/doc/adr/0082`): a close best effort from a device lane is good enough, and a
  cross-adapter or CPU-versus-device difference is a tolerance to state and bound. The
  CPU oracle stays the correctness reference; what relaxed is how exactly a device
  lane must match it, never whether §-derived expected values bind.
- Verify claims by running them. Report failures with their output; never assert that
  something works without having checked.
- **A commit that lands on `main` keeps its body.** Four commits once arrived by cherry-pick
  carrying only their title and trailers, and `git log` on `main` was opaque for them. Before
  pushing a pick, `git log -1 --format=%b` must print the body you expect.
- **The process table is shared between parallel rounds, and a pattern names every round's
  processes** (the rule block's *Kill by pid* line). Every round's command lines contain the
  project's path and its programs' names, so `pkill -f` matches a sibling's shell as readily as
  your own: session 604 lost four commands to it, session 605 saw three `cargo build --release`
  return **exit 144** with every artefact intact and called it a harness artefact, and a third
  round's wait-loops died the same way. `pkill -x <name>` narrows the *pattern*, not whose process
  it is — session 800 ran `pkill -x cargo` and took round 799's mid-gate build with it — and a
  `pgrep -f <script>` wait-loop matches its own command line and reports the job running after it
  ended. **Kill by pid, or by the group of a script you started**:
  `kill -- -$(ps -o pgid= -p "$pid" | tr -d ' ')`. A background command launched through the
  harness is **two** groups — the harness's `bash -c` wrapper and the script — so `ps … | grep
  <script> | head -1` picks the wrapper; session 924 killed that, saw the job reported killed, and
  started a second gate sequence beside the first, both appending to one log. **Kill every distinct
  `pgid` the pattern matches, then confirm with a second `ps`** — the failure looks exactly like
  success. A namespace the machine gives every round by one name is one two rounds collide in; the
  stash and the scratchpad below are the same shape.
- **The scratchpad directory is shared too, and not per session** — hence the rule block's
  `scratchpad/r<round>/`. Session 656's `gates.log` was overwritten mid-run by a neighbour writing
  the same name, and three gates were re-run: the file existed, was well-formed, and was somebody
  else's answer.
- **A corpus walk runs through `tools/bounded.sh`, and the bound is the walk's.** On 2026-09-01
  eight survey shards, each a pool of 24 rayon threads, reached a 90 GB working set against 63 GB of
  RAM and a soft lockup the owner ended with the power switch. It was **not a leak** — a shard's peak
  is the same over 340 documents as over 680 — but documents: one fuzzed file's first page costs
  about 11 GB to draw, and the shards met such documents 192 at a time (ADR 0798). On 2026-09-02 a
  `--data 32` survey with no `--tree`, beside two other rounds, took the user slice to 61.09 GB of
  61.9 and the Claude process aborted: `RLIMIT_DATA` is per process, and what mattered was the sum.
  The owner's four rules followed, binding on every round, and the script's header carries the
  timeline: **(1) one corpus walk at a time across all rounds** — the lock's two lanes are how that
  is kept (ADRs 1684, 1756); **(2) `--data` never above 12 GiB for a round; (3) every bounded run
  carries `--tree` — 12 GiB for a walk, 8 for a build — which the script defaults to 12 and without
  which it refuses `--data` above 12; (4) the sum of what a round has in flight stays under
  16 GiB.** `--shards N` gives each of N side-by-side processes `nproc/N` rayon threads (four under
  `--lock`) and a share of the 12 GiB walk budget, at nice 19, and the wrapper's last line names
  the bound that stopped a run rather than the document (trap 18 is why standard error goes through
  a pipe). `--tree` is the same idea for a `cargo build`, whose memory is spread over `rustc`
  processes no single limit sees. `systemd-run --user` is not available to this account, which is
  why the bound is an rlimit and not a cgroup; the cgroup is the owner's to set (ADR 0798).
- **`cargo test -p raster-gpu --lib` under `tools/bounded.sh` takes `--test-threads=1`, or `cargo nextest`.** Each test makes a
  graphics device, and each device reserves some 0.6 GiB of private memory it does not touch. At 32 threads of one process that is
  19 GiB against `RLIMIT_DATA`'s 12, and the C and C++ of the driver answers a refused allocation with a `SIGSEGV` or an abort
  after some seventy tests, on the default adapter and on `lvp` alike. It is the limit and not the program: no process of the
  viewer that makes a device is given such a limit, and a confined worker makes none.
- **Every heavy command runs under the agent's task budget, `ulimit -u 8192`, because no memory
  bound sees a process count.** On 2026-10-06 an unbounded `cargo-geiger` forked a task per package
  and never waited; the agent's scope climbed to 52 259 tasks, 50 GB resident and 91 GB of swap, and
  the OOM daemon killed the orchestrator and four rounds (trap 116). `RLIMIT_NPROC` refuses the
  `fork` itself, and it counts **every task of the user**, so the figure is the budget of every
  round and the orchestrator together. `tools/bounded.sh` is the one place it is written
  (`tools/bounded.sh --task-budget` prints it, and the `tools/*.sh` that run heavy lines read it
  there); a command the wrapper ran that met it ends on `STOPPED BY THE TASK LIMIT`, and
  `tools/batch.sh check` prints the user's tasks beside the limit. The cgroup that bounds the agent
  itself is the owner's, and `tools/state.sh main-checkout` names it (ADR 1612).
- **`git stash` is shared between worktrees, and a parallel round will take yours.** `refs/stash`
  lives in the common git directory, so every round pushes onto one stack. Session 524 stashed to
  measure a baseline and popped a neighbour's half-finished `pdf-font` edit instead, because `pop`
  takes `stash@{0}`; both trees were wrong and neither said so. A before-and-after is `git diff >
  x.patch`, `git apply -R x.patch`, measure, `git apply x.patch`, plus a copy of any *untracked*
  file. If a stash has already gone wrong, the popped commit is still reachable (`pop` prints its
  SHA): `git checkout --` the files it applied, `git stash store -m "<its message>" <sha>` puts it
  back at `stash@{0}`, and `git stash pop stash@{1}` recovers yours.

  **The one entry on the stack is dead**: `stash@{0}`, a WIP at `ada5411` across `pdf-font`'s
  `loading.rs` and `metrics.rs`, is fully superseded by `b5c1f180`, that round resumed — every one
  of its substantive added lines is in `main`, checked line by line. `tools/round.sh` reports the
  stack non-empty until somebody with the permission runs `git stash drop`, which is right: a
  warning naming a known-dead entry costs one glance here, and a silent stack costs the next round
  whatever the entry turns out to be.
- **A build directory outlives its checkout, and nothing removes it.** `git worktree remove` takes
  the checkout and leaves its build directory behind; twenty-three of them once reached 425 GB
  before anybody looked. A batch's rounds share one worktree and one build directory
  (`tools/batch.sh`, below); a single round's worktree is `tools/worktree.sh open NNN`, and
  `close NNN` takes the checkout and its build directory away as one act. `tools/worktree.sh list`
  names every directory under the build root, whose each one is, and what they add up to (ADR
  0752), which is the figure `doc/todo/02` §5a's threshold is about.
- **A commit message quotes code, and `git commit -m "…"` runs every backtick pair in it**: a
  message saying *``the hazard `git add doc` springs``* executed `git add doc`. **Write the message
  to a file and use `-F`**; `--amend -F` repairs one that already landed.
- **Name the worktree in every `git` command.** Session 614's working directory moved, with no
  `cd`, into a parallel round's tree, and its next `git commit --amend` rewrote that round's commit.
  With `-C` on every command no cwd can move under it.
- **No blanket stage — `git add -A`, `-u`, or `git checkout -- doc`.** A worktree reaches the
  submodules through *symlinks* into the main checkout (`git ls-files -s | awk '$1==160000'` lists
  them), so `-A` and `-u` alike stage each as a 120000 blob in place of its gitlink — invisible in
  `git status --short`, visible as `mode change 160000 => 120000` in `git commit`'s own summary.
  Session 614 hit it with `-A`, session 683 with `-u`, having read a rule that named only `-A`.
  `cargo test -p conformance`'s `every_declared_submodule_is_still_tracked_as_one` catches it and
  prints the repair; in a worktree the repair is `git rm --cached` then `git update-index --add
  --cacheinfo 160000,<sha>,<path>`, never an `rm -f` of the symlink, which takes the submodule away
  from every gate that walks it. `git checkout -- doc` is a third way in (session 720): a directory
  argument restores each submodule path under it as an empty directory, and `pdf-spec`'s build
  script then panics about a missing Arlington model with advice that would clone a second copy;
  the repair is `rmdir` and `ln -s <main checkout>/doc/<each> doc/<each>`.
  `tools/worktree.sh` and `tools/batch.sh` set `--skip-worktree` on each linked submodule, and that
  is a second line, not a replacement: session 683 was bitten with the flag on. **Name the paths you
  mean**, and read `git commit`'s file list rather than trusting the command that produced it.

## The machine, the account and the display

**A Debian server VM (`quorra@agents`), reached over SSH, with no graphical session of anybody's.
GPU: a physical AMD Radeon RX 580 (Polaris, RADV), shared with a second agent user. The display is
an `Xvfb` of the agent's own.** The agent runs as user `quorra`, which owns its checkout
(`~/pdf-viewer`) and its worktrees outright; there is no owner account on the machine and no group
to reach a checkout through. `CLAUDE.md`'s *The machine* section is the summary of this one, and
both are read off the machine with the commands below rather than remembered: `cat /etc/os-release`,
`lscpu`, `id`, `loginctl list-sessions`.

- **The device is the real card, and a headless one is used, never avoided.** A **headless** quorra
  device needs no display, no session and no X authority cookie, and `render_raster::options()`
  names no adapter, so `QuorraRasterizer::new_headless` comes up on the RX 580, which
  `adapter_description()` prints on every run (ADR 0387). The card is shared: the code that brings a
  device up takes the lock and the queue for the device's life (`CLAUDE.md`'s GPU paragraph; ADRs
  2664, 2675, 3093), and a shell never wraps a build, a gate or a suite in `with-gpu-lock`.
  `new_headless_software` pins lavapipe on purpose, for a gate that must not depend on hardware,
  and a software run needs both `WGPU_BACKEND=vulkan` and the `lvp_icd.json` path (ADR 2663). What
  this machine cannot give is a *window on a real display*: a swapchain on the card, a present and
  its cadence, a compositor's fractional scale. Those are the owner's to measure on their own
  machine, asked for as a question file.

- **One class of core, so there is no class to pin to.** The slice runs on CPUs `0-31`, the 32 of
  NUMA node 0 (`cat /sys/fs/cgroup/user.slice/user-1001.slice/cpuset.cpus.effective`), and the
  hypervisor exposes no `cpufreq`, so the loop that splits cores by speed prints nothing:

  ```sh
  for c in /sys/devices/system/cpu/cpu*/cpufreq/cpuinfo_max_freq; do
      printf '%s %s\n' "${c%/cpufreq/*}" "$(cat "$c")"
  done | sort -k2 -n
  ```

  `crates/viewer-ui/tests/launch_path.rs` derives its pinning list from that file, and with no file
  it pins nothing, which is right here. What still holds for a measurement is
  `doc/habits/measuring.md`'s: the minimum of several fresh processes, read against the load
  average, because the cores are shared with three other lanes and a second user.

- **Five programs confine themselves on this kernel, and each is found beside the program that
  starts it.** `pdf-sandbox-worker` decodes an image, `pdf-view-worker` interprets and draws a
  document, `pdf-vfs-worker` generates a document-as-a-directory, `pdf-script-worker` runs a
  document's scripts, `quorra-transform-worker` runs the transform suite (ADR 2140); each applies a `pdf_sandbox::lockdown::Profile` — seccomp-BPF, a Landlock
  domain that permits nothing, and resource ceilings — before it reads a byte, and its greeting
  reports what the kernel granted. `crates/pdf-sandbox/src/lockdown_linux.rs` is each profile's
  allow-list and the `strace` run it was taken from; a system call missing from one kills the
  worker with `SIGSYS`, which the host names. The script worker needs the engine, so it is built
  only with `cargo build -p pdf-script-worker --features engine --bins`, is beside no installed
  program until a host supplies a level for scripts, and is named elsewhere by `PDF_SCRIPT_WORKER`
  (ADRs 1608, 1609).
- **System packages are the owner's to install** (`apt` on Debian); a round that needs one asks
  for it, and installs in its own user space only what has no package or wants a pinned version.
- **There is no display but the ones the agent starts**: no session on this machine has a seat
  (`loginctl list-sessions`), so `DISPLAY` is unset — but `Xvfb` and `lavapipe` are installed, so
  the real window, event loop and surface all run headless, `xdotool` drives them and `xwd` photographs the result (ADR 0126).
  `tools/drive-windows.sh` remains an explicit end-to-end drive, not a Cargo gate. Separately,
  Linux GTK allocation unit tests require Xvfb, xdpyinfo and GNU timeout, provisioned in CI;
  they own a Cairo display and fail on missing prerequisites rather than skip (ADR 2214).
  **A test suite under `xvfb-run` passes `-s "-screen 0 1280x1024x24 -noreset"`**: Xvfb's default
  resets the server each time its last client disconnects, and a test process that connects during
  the reset fails `gtk_init_check` ("Failed to initialize GTK") and then crashes; parallel short
  test processes leave the display without a client many times a run (ADR 7711).
  `tools/zoom-probe-drive.py --x11 --headless --host gtk|qt` is the same kind of drive for one toolkit
  window's zoom input and geometry on an Xvfb of its own, software graphics permitted, and judges
  no latency or sharpness; without `--headless` it refuses a software adapter, so it runs only on a real
  display, which this machine does not have (ADRs 2228, 2229). **A Wayland compositor of the agent's
  own** is `tools/zoom-probe-wayland.py`'s: a nested, headless KWin (`kwin_wayland --virtual`) on a
  private socket and session bus, set to each fractional scale by `kscreen-doctor` as Plasma sets
  one, read back through KWin's own screenshot interface and driven through its EIS input interface,
  so what native Wayland does at a desktop's fractional scales is measured here and not asked of
  the owner (ADRs 2251, 2275).
  **A display number is yours only after
  `/tmp/.X<n>-lock` was absent and your own Xvfb's pid holds it** (trap 181). By hand:

  ```sh
  Xvfb :77 -screen 0 900x1100x24 &
  DISPLAY=:77 target/quorra --trace doc/ISO_32000-2_sponsored_EC3.pdf &
  sleep 20   # the window is up long before this, but a long document's title is not
  DISPLAY=:77 xdotool windowfocus --sync $(DISPLAY=:77 xdotool search --name "ISO 32000" | tail -1)
  DISPLAY=:77 xdotool key --delay 400 Right Right Right Right Right
  DISPLAY=:77 xwd -root -silent -out screen.xwd && magick xwd:screen.xwd screen.png
  ```

  What this instrument does, each found by a round it cost time:
  - a document with `/DisplayDocTitle` titles its window with its own title, so a search for its
    file name finds nothing; and ImageMagick here does not sniff xwd from a pipe — `-out` plus
    `magick xwd:<file>` (session 213);
  - **a wheel notch is two events**: `xdotool click 4` is a press and a release, and winit's X11
    backend turns both into `MouseWheel`, so divide before believing a step count (session 214);
  - **a key pressed twice in a row is sometimes one key**: X's auto-repeat detection folds identical
    keycodes close together, so a repeated key needs a delay of a few hundred milliseconds (session
    695, counting a password prompt's bullets);
  - **the pointer has to be inside the window**, 800×1000 on a 900×1100 screen: a `mousemove` past
    it produces no event and looks like a binding that does not work — `xdotool getwindowgeometry`
    first;
  - **`xwd` hands back what the window last painted**, with no compositor to refresh it: session
    638's captures were byte-identical across a rebuild and two GTK renderers. **Send a key, wait,
    then capture**;
  - **there is no window manager** (`mutter` here is Wayland-only), so full screen — a request to
    one, `_NET_WM_STATE_FULLSCREEN` — leaves the window its size in all three toolkits, and
    `xdotool windowactivate`/`getactivewindow` want `_NET_ACTIVE_WINDOW` and say so; what the
    program draws for itself can still be photographed, its window's extent cannot;
  - **`quorra-qt` ignores key presses** until run with `QT_XCB_NO_XI2=1` and clicked once, and wants
    `xdotool windowfocus --sync <id>` before every `key` (ADR 1357).
- **There is no owner's loop on this machine.** The card is the agent's to use directly, under the
  lock. A question that only a real display or the owner's session can answer is a question file
  (`doc/questions/`). Nothing may stand in for an owner's session as a way past the agent user's
  permissions — the owner's fence of 2026-10-10, "DO NOT USE THE LOOP FOR ANYTHING ELSE! (only to
  measure performance!)", widened on 2026-10-23 to "GPU related questions (also to get UI related
  Information)", binds anything of that kind.

- **Machine-local places come from one file**, `tools/places.sh` (ADR 2656): two roots,
  `PDF_VIEWER_SCRATCH` (default `$HOME/scratch`, the large disk) and `PDF_VIEWER_AGENT` (default
  `$PDF_VIEWER_SCRATCH/agent`: the heavy-walk lock and its log, the gates log, the briefs, the arms,
  the data no tree may carry), and every other place — `PDF_VIEWER_BUILDS`, `BATCH_WORKTREE`,
  `BATCH_TARGET_DIR`, `BATCH_EXPORT_TARGET_ROOT`, `BATCH_ARMS_ROOT`, `BATCH_GATES_LOG`,
  `HEAVY_WALK_LOCK`, `HEAVY_WALK_LOG`, `ROUND_BRIEFS`, `DOTNET_CHECK_SAVED`, `T88_CONFORMANCE_DATA` —
  a name under one of them. Each is the environment's where it is set; a script or a test names
  none of them as a literal path, and `bash -c '. tools/places.sh; printf "%s\n" "$NAME"'` prints
  one.
- **Build directory**: the main checkout builds where its own or the user's
  `.cargo/config.toml` says (`tools/state.sh disk` prints it), so a worktree never fights it over
  `target/`. Do not "fix" this. `pdfref` needs `--work-dir` for the same reason. A worktree that
  wants a build directory of its own names it with `--target-dir` or its own `.cargo/config.toml`,
  **never** an exported `CARGO_TARGET_DIR` (the build-cache entry below); `tools/worktree.sh` makes
  each under `$PDF_VIEWER_BUILDS`. A batch's worktree builds in `$BATCH_TARGET_DIR` (ADR 1440), and
  `tools/batch.sh open` starts
  `cargo build --workspace --all-targets` there detached, logging to `scratchpad/open/build.log`,
  so the rounds find it warm (`BATCH_WARM=0` skips it). Cargo locks a profile's directory, so the
  rounds' `dev` builds queue behind one another rather than duplicating work, while `release` and
  `gates` build beside it under locks of their own (ADR 1451). The directory persists from batch to
  batch, so what a profile pays in a batch is the workspace crates the merge and the siblings
  changed, which no warm-up can save: `open` warms only `dev`, and `tools/state.sh`'s `conformance`
  sweeps run under `dev`, because a release link of that crate costs two minutes after every edit
  and buys tenths of a second a run (ADR 1463).
- **What fills the disk, and what to prune when.** `tools/state.sh disk` prints it and prunes
  nothing: this tree's build directory, the main checkout's, every directory under
  `$PDF_VIEWER_BUILDS` with its profiles and the day it was last written, `mbx`'s cache
  against its budget, the free space where the builds and the main checkout live, and `scratchpad/`
  (ADR 1500). Nearly all of it is `debug`: superseded artefacts stable Cargo has no command to
  collect (`cargo clean --gc` is nightly-only). The pruning is the orchestrator's call, made from
  the main checkout with no round running, each a profile directory by name and never `tmp/`
  (`tmp/pdfref-cache` is the reference renders, a thousand seconds to rebuild — `doc/todo/02`
  section 5a). The batch directory's order is fixed: **`close`, then the prune if `debug` is over
  the rule, then `open`** — `open` starts the warm build that writes there again. Both print the
  directory's size and this line when it is over the rule, and neither runs it (ADR 1526).

  ```sh
  # At a batch boundary — after `close`, before the next `open` — when the batch directory's
  # `debug` passes 100 GB. Costs the next `open`'s warm build, which the build cache mostly pays.
  . tools/places.sh   # the names below, each the environment's where it is set
  rm -rf "$BATCH_TARGET_DIR/debug"
  # When the main checkout's directory passes 100 GB: its `debug` and `gates` profiles, which only
  # the merge's own runs there rebuild. `tools/batch.sh install` builds in the batch directory's
  # `release`, not here, so pruning this one costs no install.
  rm -rf <the main checkout's build directory, `tools/state.sh disk`'s line>/{debug,gates}
  # A directory under the root that no checkout's configuration names and no live round builds in
  # — the line's date says when it was last written, `tools/worktree.sh list` whose it was.
  rm -rf "$PDF_VIEWER_BUILDS/<that directory>"
  ```

  `mbx`'s cache is never pruned by hand: `mbx gc` runs by itself and, at the budget, evicts the
  least recently used objects, so a full cache costs the oldest entries and nothing else. It does
  not touch the directories above, which are plain target directories (the build-cache entry below). The free-space figure decides whether any of this is
  urgent rather than hygiene; every path above is on the one filesystem.
- **A build script's `env!("CARGO_MANIFEST_DIR")` is baked at *its* compile time, and the shared
  build directory outlives a checkout.** A binary compiled from a checkout that no longer exists
  fails with a message naming a gone path — "data/cmaps is readable: No such file or directory".
  It is not the tree: `touch` the build script's source and rebuild. Which scripts bake it is
  derived, not listed — `tools/round.sh` reads every tracked `build.rs` for the macro and asks the
  newest compiled binary of each (ADR 0752, trap 25).
- **`mbx` is the build cache, and a target directory is named on the command line or in a
  `.cargo/config.toml`, not in the environment.** `mbx` (`jdx/mr-boxington`, `~/.local/bin/mbx`,
  ADR 8990) caches compilations in `~/.cache/mbx`, shared by every checkout. Its Cargo shim
  (`~/.local/share/mbx/bin/cargo`, made by `mbx setup`) is first on `PATH` in the agent user's
  `~/.bashrc`, so every plain `cargo` runs through it; `~/.cargo/config.toml` sets no
  `rustc-wrapper`, because `mbx` defers to one that is configured. A shell that did not read
  `~/.bashrc` resolves `cargo` to `~/.cargo/bin/cargo` and builds with no cache at all, so
  `command -v cargo` is the first check of a build that was slow for no reason, and `mbx doctor`
  says "Cargo shim is current but not active" about it.

  **The budget is one number for the whole directory**: `gc.max_total_size = "30GiB"` in
  `~/.config/mbx/config.toml` (`mbx settings ls gc` lists every limit). It covers the action store,
  the managed targets and the learned incremental state; `mbx gc` runs hourly by itself
  (`gc.auto`) and `mbx gc --dry-run` previews it. `tools/state.sh disk` and `tools/main-checkout.py`
  print `~/.cache/mbx` against it.

  **Which target directory a round names does not decide whether the cache hits.** `mbx` keys a
  compilation on what it read, not on every `CARGO_*` variable, so a probe built through
  `--target-dir` and then twice into an exported `CARGO_TARGET_DIR` restored every unit each time.
  The rule stays for trap 75's reason: one exported variable is one directory for every tree the
  shell builds in, and a gate built in it reads the first tree's manifest directory. A directory
  named any way is a plain one to `mbx`: it removes its unused units and never the directory, so
  the pruning above stands.

  `mbx`'s instruments are its summary line after every build (`mbx[cache]: N hits, M misses, K
  not looked up`), `mbx explain --last`, which names each bypass or miss by cause, and
  `mbx cache stats`. Every link of a binary or a test harness is a bypass while the linker is
  `clang` with `-fuse-ld=mold`, which `mbx` cannot describe; `MBX_LINKER` would make them cacheable
  and is not set (ADR 8990). `mbx cache dir` names the store.

  **It must not be allowed to make a measurement**: a round timing a build says which cache was
  in place; the program's own timings are unaffected. **Nor must a hypothesis about it**: session
  614 blamed `sccache`, the cache then, for a slow Miri run, and was wrong twice — `cargo-miri` sets
  `RUSTC_WRAPPER` to itself, so a wrapper is never in front of the interpreter, and the hour was
  the *runner*: two tests whose inputs are large, an LZW bomb decoding to 7 MB and 1.8 million number lexes, under an
  interpreter four orders of magnitude slower than the processor (ADR 0463). Both now say what they
  do under Miri. **The instrument that answered it was CI's own log** — `gh run view --job …
  --log`, whose per-test timestamps attribute the hour without running anything here.
- **`cargo-fuzz` needs `+nightly`** explicitly; `rust-toolchain.toml` pins the stable toolchain on
  purpose. `cargo-fuzz`, `cargo-deny` and `cargo-nextest` are in the agent's `~/.cargo/bin`, which
  is **not on `PATH`** — `which cargo-fuzz` answers nothing, while `cargo fuzz` runs, because cargo
  looks for a subcommand in its own `bin` directory. Sessions 425 and 426 read the empty `which` as
  "cargo-fuzz is not installed here" and left a target unwritten on the strength of it. **`which`
  answers a question about `PATH`, not about the disk** (ADR 0264).
- The Arlington model is a **submodule**; `pdf-spec` will not build without `git submodule
  update --init`, and **it is the only submodule a build needs.** `doc/pdf.js` is what the
  ratchets are measured over, so CI must have it; `doc/veraPDF-corpus` is what the archive gates
  walk, and they say so and pass where it is absent; the four corpora under `doc/corpora/` are
  optional in the strong sense — no gate names one, and a test naming a path inside one prints that
  it is not checked out and passes. **Two of the four want a sparse clone** rather than the whole
  upstream repository; the recipes are `doc/oracle-and-corpus.md` §2.
- **`tmp/hayro` is a checkout of the whole hayro workspace**, with the project owner's fork as
  `origin` and the maintainer's as `upstream`. **The owner's standing offer is that a fix goes on a
  branch there, they push it and open the pull request, and this tree depends on the fork
  meanwhile** — so a defect in `hayro-jpeg2000` or any other member is a branch to write rather than
  a dependency to wait on. `doc/JPEG2000_FEEDBACK.md` §9 has the detail and the precedent. **This
  changes what a todo file may call blocked**: "waits on the decoder's API" is a statement about
  effort, not about access.

### The server VM: repository, GPU, processor and memory, storage

Development moved from the owner's notebook to this VM on 2026-11-03, and `doc/environment.md`
describes this VM: the agent user, the display, the walks, the locks, the build cache and measuring. This
section is the short form of its machine facts; where the two disagree about the machine, **this
section is the machine**, and the disagreement is a defect in that file.

- **Repository**: `github.com/close2/quorra`, checked out at `~/pdf-viewer`, user `quorra`. Push
  is over the SSH deploy key `~/.ssh/id_ed25519`; GitHub rejects force-pushes on protected history.
  Commits and tags are **unsigned** (`commit.gpgsign = false`) — never enable signing. CI:
  `gh run list -R close2/quorra`, `gh run view <id> -R close2/quorra --log-failed`.
- **The GPU is shared, and the code that uses it holds the lock — for the device work only.** A
  physical AMD Radeon RX 580 (Polaris, RADV, `/dev/dri/renderD128`) is shared with a second agent
  user (`spacescuffle`), serialised on an exclusive `flock` of `/run/lock/gpu.lock` behind a ticket
  queue in `/run/lock/gpu.queue`: `with-gpu-lock` and the code's own lock (`gpu_lock.rs`, ADR 3093)
  each write a ticket there and take the `flock` only once theirs is the earliest live one, so
  waiters are served in arrival order — and a bare `flock` of the file jumps that queue, which is
  why nothing here takes one. The device is
  selected with `WGPU_BACKEND=vulkan VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/radeon_icd.json`, and
  software Vulkan with `WGPU_BACKEND=vulkan VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`.
  **Both halves are needed** (ADR 2663): an ICD path naming no file leaves Vulkan without a driver,
  and wgpu then falls back to OpenGL on the hardware card without a word — so a "software" run
  without `WGPU_BACKEND=vulkan` is a hardware run, and the adapter a gate prints is the record of
  which device it drew on, never the environment it was given.
  wgpu picks the hardware adapter when none is pinned, so an unpinned GPU run counts as hardware.
  **Use the device, and hold it briefly.** Stated by the project owner on 2026-11-03: "please use
  the GPU, do not try to avoid it! All other processes on this server need it maybe a few percent
  of the time. Just give other processes a chance to get a short slot between you tasks. (I.e.
  don't block the GPU for hours). the other processes do the same. So it is possible (but probably
  even unlikely) that you might have to wait a few seconds for a GPU task, but do not avoid using
  the GPU."
  And, of rounds that held the lock for an hour and more around builds, gates and suites, on the same
  day: "yes! fix this. the other process was starved and only locked the GPU when it really needed
  it!" So **the code locks the device section**: `raster_gpu`'s section hook, which the tests and
  the clock gates install (`tools/conformance/test-support/gpu_lock_hook.rs`), takes the lock for a
  hardware device's life, from bring-up to drop — on this card another process's allocation while a
  job is in flight corrupts the job and can reset the card, so a device's allocations are device work
  too (ADR 2675) — and a clock gate holds it around a child's device section and
  starts its clock inside it (ADR 2664); the file is `PDF_VIEWER_GPU_LOCK` in `tools/places.sh`.
  **A shell never wraps a build, a gate or a suite** in `with-gpu-lock`; `with-gpu-lock <command>`
  is for a one-off command that is itself only device work and holds no lock of its own (a
  `vulkaninfo`, an example that brings the device up). A run that waited seconds for the lock is
  still a reading, and nothing moves to the software adapter to avoid the device;
  `PDF_VIEWER_GPU_LOCK_LOG=<file>` makes every hold a line, and `tools/gpu-holds.sh <file>` sums them.
- **Another account shares some of these processors.** Each account's cpuset is its slice's, and the
  split has changed within a day, so it is read, never remembered:
  `grep . /sys/fs/cgroup/user.slice/user-*.slice/cpuset.cpus.effective`. The processors only this
  account's names are where `tools/daily-clocks.sh` walks (ADR 9805), judged by bands of their own (ADR
  10074); memory, cache and disk are shared.
- **Processor and memory**: CPUs `0-31` of one EPYC socket, NUMA node 0, in slice
  `user-1001.slice`; the slice itself is `Delegate=no`, and the delegation is the user manager's
  (`user@1001.service`, `Delegate=yes` over the `cpu`, `memory` and `pids` controllers). Memory is
  a hard `memory.max` of 70 GiB with no `memory.high` below it (`MemoryHigh=infinity`), and swap is
  allowed up to 16 GiB (`memory.swap.max`) on a 32 GiB zram device — so a walk past the cap first
  slows into compressed swap, which takes memory to hold, and is then killed. Read them, never
  remember them: `systemctl show user-1001.slice -p Delegate -p MemoryHigh -p MemoryMax -p
  MemorySwapMax`, `systemctl show user@1001.service -p Delegate -p DelegateControllers`,
  `cat /proc/swaps` and `cat /sys/block/zram0/disksize`.
- **Storage — hot builds on the fast disk, everything large and cold under `~/scratch`.** Both disks
  carry a per-user quota (`quota -s` is the check; `df` shows the whole filesystem). `/` is NVMe, and
  this user's share of it (350 GiB hard) holds the checkout, the worktrees and the build directories
  (`tools/places.sh`'s `PDF_VIEWER_FAST`, default `~/fast`), and the build cache (`~/.cache/mbx`, a 30 GiB
  budget): a build is many small random writes, which the slow disk serves worst. `~/scratch`
  (`/scratch/quorra`, a single rotating SMR disk, 1.2 TiB hard) holds corpora and the corpus cache, fuzz
  corpora, census and conversion outputs, logs, arms exports, the orchestration's files
  (`~/scratch/agent`) and `~/scratch/handover`. A build directory past 100 GiB is pruned between rounds.
  Linking is `clang` + `mold` (`~/.cargo/config.toml`).

## The specifications, and the one command a fresh clone needs

**The specifications are a private submodule, and that was not engineering.** The ISO and PDF
Association documents this project is written against, and their Markdown conversions, were once
**tracked in the clear, and the project owner is not licensed to redistribute them** — free to
obtain is not the same permission, and a repository carrying them passes them on to everyone who
clones it. They left the tree, the index and the whole history (ADR 0187), and now live in the
private repository `close2/quorra-pdf-specs`, checked out as the submodule **`doc/specs`**
(ADR 5429): the PDFs at its root, the conversions under `md/`. What this tree tracks of them is one
symlink per document — `doc/<name>.pdf -> specs/<name>.pdf` and
`doc/md/<name>.md -> ../specs/md/<name>.md` (`git ls-files -s doc | awk '$1 == "120000"'` lists
them) — so every path the code reads is where it always was. **This tree may be published**: a
clone carries the links and the submodule's URL and commit, never the bytes.

**Run this once in a fresh clone, with a credential that can read the private repository, and
every gate and example in this tree works:**

```sh
git submodule update --init --checkout doc/specs    # from the workspace root
```

`--checkout` is needed because `.gitmodules` gives `doc/specs` `update = none`: a plain `git
submodule update --init`, and CI's `submodules: true`, skip it rather than ask for it without a
credential. On this machine the main checkout's `gh` login answers HTTPS
(`git -c credential.helper= -c credential.helper='!gh auth git-credential' submodule update --init
--checkout doc/specs`). A lane worktree links `doc/specs` to the main checkout's, as it does every
submodule (`tools/worktree.sh`, `tools/batch.sh`), and the tracked links resolve through it.

**Every other document in `doc/` and conversion in `doc/md/` is local-only**: bought, or
otherwise not redistributable, and ignored (`/doc/*.pdf`, `/doc/md/*`). Whether one may join the
private repository is the owner's licence question (A16, A51), not a tidiness one; a lane worktree
links each of them from the main checkout one by one.

**Every reference to the documents stays as it was**, decided by the owner: the tests and
measurement examples that open `doc/ISO_32000-2_sponsored_EC3.pdf` or `doc/PDF20_AN001-BPC.pdf`
(`grep -rl` over `crates/*/tests crates/*/examples` finds them) fail loudly until the submodule is
checked out, and `cargo test -p conformance` checks no citation without
`doc/md/ISO_32000-2_sponsored_EC3.md`. **CI is a developer like any other here** and checks out
`doc/specs` at the pinned commit with a read-only deploy key whose private half is the
`SPECS_DEPLOY_KEY` repository secret; a pull request from a fork gets no secret, and the step says
so rather than failing obscurely.

## After a merge: the commands the owner runs in the main checkout

A round works in a worktree and never edits the main checkout, so what a batch cannot
carry is left on the owner's disk. `tools/state.sh main-checkout` (`tools/main-checkout.py`) reads
the main checkout without touching it and prints one line per kind of thing, with its count, and
then **the owner's list**: every one of those that has anything to do, once, numbered in the order a
person does them, each with its command or the files it acts on (ADR 1601). The counts say what is
on the disk and the list says what to do about it; nothing is said in both. This section is what
each line means, in the order it prints them, and nothing a count could say (ADR 1440). A line whose
count is zero has nothing to do, and puts nothing on the list.

```sh
tools/state.sh main-checkout             # first, from the main checkout or the worktree

# `answered, uncommitted: N …, newest first: A171 (2026-10-05) …` — the owner's own answers on the
#   disk and in no commit, each dated by when it landed: a round's list read from tracked files calls
#   their questions open until they are committed, so this line is the one a merge reads first, and
#   `tools/batch.sh check` repeats it (ADR 1588). No round writes or commits them; the owner does,
#   which is the list's "commit the N answer(s)" item.

# `open questions, less those answered on the disk: N: Q254 …; the tracked files alone call M more
#   open: …` — what is open is the first list, and the owner's list names each one's file to answer;
#   the second is what the uncommitted answers above close, and it empties when they are committed.

# `local edits the fast-forward would refuse over: N (paths)` — a local edit to a path the batch
#   changes stops `git merge --ff-only`. The list's first item then sets it aside and puts it back
#   around the fast-forward; never commit it on main first, which ends the fast-forward.

# `fuzz/Cargo.lock: tracked|untracked, agrees with Cargo.lock | pins N version(s) …` — the fuzz
#   workspace's lock is tracked (ADR 1439), so a merge replaces an ignored copy; a version the root
#   lock does not pin is cleared by the merge or by the list's patch item; this names it:
cargo test -p conformance --test fuzz_workspace

# `fuzz/artifacts: N read, M unread, K slow-unit warning(s)` — a read artefact is one the tree
#   names, so a round read it, fixed it and turned it into a test: the list's "remove" item is the
#   one `rm` that takes them all. An `unread:` line beneath stays until a round reads it
#   (doc/verify.md's fuzz block). A slow-unit warning is libFuzzer's clock under the sanitiser, read
#   in a release binary before it is believed, and removed by nothing here.

# `fuzz/corpus: N of M target(s) unseeded: <targets>; K stale by <record>'s census: <targets>` — the
#   list's "re-seed" item is the one command for both, behind the lock, because it walks the corpus.

# `doc/patches: N owed …, M whose base it no longer pins, F for a fork the owner is to create, W
#   waiting …, K stating no base` — a patch owed is a fix to a dependency this tree pins from a fork,
#   written against the `rev` its `Base:` names; a round cannot push to the fork, so the list's
#   "apply" item names every patch for that fork at once: apply them on that base in a clone of the
#   fork and push, move every `rev` the root Cargo.toml pins to that repository to the new commit
#   together, and both locks follow. The count goes when the manifest no longer pins the base (ADRs
#   1447, 1463). A patch to a dependency the manifest takes from crates.io is a fork to create once
#   the question its preamble names is answered on the disk and its `Fork:` is named: the list's
#   "create the fork" item is the one sentence that creates and wires it (ADR 1589), and the day the
#   manifest pins the fork those patches count as applied — as `zune-jpeg`'s two are, the manifest
#   pinning `close2/zune-image` by `rev` (A227, ADR 1730). Each upstream report beside a patch — the `.md`
#   whose head says where it is filed — is the list's "file" item until the owner writes `Filed:
#   <the issue>` at its head (ADR 1601). A `waiting:` line beneath is a patch with no fork to apply
#   it to until the question it names is answered; a `no Repository:/Base: preamble:` line is a
#   patch whose base cannot be read, so whether it is owed cannot be said: write those two lines at
#   its head. For the hayro forks, after the `rev` moves:
cargo update -p hayro-jbig2 -p hayro-jpeg2000 -p hayro-ccitt
cargo update --manifest-path fuzz/Cargo.toml -p hayro-jbig2 && cargo test -p conformance --test fuzz_workspace

# `section signs, uncommitted: N `§` after another standard's name …` — a question file is an
#   instruction document, so its `§` is ISO 32000-2's (ADR 1452), and the main checkout's own
#   `cargo test -p conformance` fails on each place the list's "write the other standard's section"
#   item names, which no worktree run can see. Write the other standard's section in words — "ISO
#   19005-4 section 6.2.7.3", "ISO/TS 32002 section 5.1.3"; the scan reads a paragraph, so a
#   standard named at the end of the line above a sign owns it (ADR 1464). It comes before the
#   commit of the answers, because the question file is committed beside them. Then:
cargo test -p conformance --test documents

# `build directory: <dir>, N GiB against the rule of 100 GiB` — the main checkout's build
#   directory against the build-directory entry's rule above; over it, the list's "prune" item is
#   the `rm` of its `debug` and `gates` profiles, run with no round running.

# `mbx: <cache>, N GiB of a C GiB budget` — at its budget the cache evicts by age, which
#   costs the warm builds their oldest entries and nothing else, so it is never pruned by hand; the
#   list's "decide mbx's budget" item is the owner's choice between raising `gc.max_total_size`
#   (`mbx settings set gc.max_total_size <size>`) and leaving it to evict.

# `agent's cgroup: N scope(s) hold the agent user's processes, M with a limit above 16384 tasks or 40 GiB`
#   — the agent runs in a session scope under its own user slice, which no rlimit of this tree
#   reaches; a `scope:` line beneath names each, with the tightest `pids.max` and `memory.max` on its
#   path. 16384 is twice the task budget every heavy command runs under, so the rlimit acts first and
#   the cgroup holds what it cannot see; 40 GiB is ADR 0798's `MemoryMax`. The list's "bound the
#   agent's scope" item writes both into each unbounded scope as the owner, who owns the slice, or
#   starts the next session in a scope of its own with `systemd-run --user --scope` (ADR 1612).

# `the owner's list, in the order to do them: N` — the items, numbered: what stops the
#   fast-forward, the question files' `§`, the commit of the answers, the open questions, the forks
#   and the upstream reports, the patches to apply, the agent's scope, the re-seed, the artefacts,
#   and the disk last.
```

