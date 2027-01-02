# Verify it — the instruments in this tree, and when to run them

Status: **standing** — the catalogue. `doc/todo/02-every-round.md` §2 is the round's own gate
sequence and **owns those commands**; this file owns everything a round runs when it has a reason
to, which is most of what is here.

Read by: whoever needs `cargo deny`, a fuzz target, a callgrind counter, a cross-target check, a
census example or the AT-SPI recipe. `doc/HANDOVER.md`'s reading table is the pointer to this file.

**The gate sequence is not repeated here, deliberately**: two documents stating the same commands
drift apart, so `doc/todo/02` §2 is the one copy.

**This catalogue does not name every example, and how many it misses is counted rather than
claimed**: `tools/state.sh instruments` lists each example under a package's `examples/` whose
name appears nowhere below, with the first line of its own header, which says what it measures.
An example a round writes gets its line here in the same round.

**Nothing here runs in a fresh clone until the specifications are unpacked**, which is one command
and is in `doc/environment.md`.

The native C and KIO integration tests build libraries and workers in the running test's
Cargo profile, then consume the exact artifact paths returned by Cargo's JSON output.
`tools/conformance/test-support/cargo_artifacts.rs` verifies package, target and profile;
a stale file or an unrelated successful build cannot substitute for that result (ADR 2206).
Writable fixtures, C executables and KIO CMake/plugin trees belong to each invocation
(ADR 2207). Missing optional toolchains are reported; artifact mismatches are failures.

```sh
cargo run -p conformance --bin ledger      # counts the statuses, writes nothing
cargo run -p conformance --bin ledger -- --write  # regenerates rows, keeps every status
tools/governing-quotations.py              # or `tools/state.sh governing`
  # **The other half of `--bin quotations`.** That one reads every quotation in this project's
  # prose against the specification Markdown in `doc/md/` and reports the ones that match a
  # specification and then diverge — so a quotation of the *other* document this tree quotes
  # verbatim, `CLAUDE.md` itself, matches nothing, and matching nothing is indistinguishable
  # from not being a quotation at all: ledger rows and a module header went on quoting a sentence
  # `CLAUDE.md` had retired (ADR 0989). It **reports and does not fail**, for `--bin quotations`'
  # own reason: attribution here is a proximity rule, so the residue includes correct prose — a
  # note quoting its own earlier wording, a document saying what `CLAUDE.md` *used to* state.
  # `doc/adr/`, `doc/history/` and `doc/rfc/` are printed apart, because a record quoting the
  # sentence it retired is quoting it correctly. Seconds.
cargo run --release -p pdfref --bin undrawn -- <the oracle gate's log>
  # **`doc/todo/00` step 7.** Our ink minus the lightest reference's, over the artefacts the
  # oracle gate already left on disk — the one defect a distance cannot name, because a page
  # drawing less than everybody is not necessarily far from anybody. It reads its population *and*
  # its exclusions off that log rather than assembling either: a hand rebuild silently dropped the
  # whole `doc/corpora/pdfbox` population, because the gate prints `pdfbox/cweb.pdf page 10` and
  # writes `pdfbox/cweb/p10/…` — the corpus label is a directory, not part of the name (ADR 0985,
  # and trap 25's mirror). It prints the denominator and exits non-zero on a page it cannot measure
  # rather than dropping the row; it **reports** the alarm and does not ratchet it, because the
  # groups live in the gate and a note is a person's (trap 39). Minutes; renders nothing.
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets -- --force-warn clippy::cognitive_complexity
  # **The lint `clippy.toml` configured and no crate ever enabled.** `clippy::cognitive_complexity`
  # is a nursery lint and the workspace names it nowhere, so its threshold was a setting for an
  # instrument that had never run once. This is the line that runs it. `--force-warn` rather than
  # `-W` is what keeps it a warning under the `-D warnings` the gate sets, so the whole workspace
  # is judged instead of the run stopping at the first crate that trips it.
  #
  # **Read the metric before reading the count**, because it is not the one the name suggests: it
  # counts `if` expressions and subtracts returns, so a `match` of any width and a nesting of any
  # depth both score nothing — measured against planted functions (trap 13). That is why
  # `clippy.toml` carries no threshold: the lint cannot see the shape this tree's long functions
  # have, and a number nobody can act on is worse than no number. ADR 1024. Minutes; renders
  # nothing.
cargo deny check                           # from the workspace root: fuzz/ is its own workspace
# The same portable package and test-target selection runs here and in CI. The wrapper denies
# warnings even when Cargo's encoded flags override RUSTFLAGS. It includes transforms, retrieval,
# the viewer ABI and, on macOS, the descriptor-based file-system core and ABI (ADR 2204).
# Cross-checking requires the target Rust standard library and a C compiler with the target SDK
# headers for TLS dependencies. LLVM alone supplies no Windows/macOS SDK; use the native CI job
# when that SDK is unavailable locally. The wrapper does not omit those dependencies.
tools/platform-check.sh x86_64-pc-windows-msvc
tools/platform-check.sh aarch64-apple-darwin
  # --packages <target> prints the selected packages without compiling. The conformance audit
  # compares them with Cargo's binary ownership and the snapshot matrix, calibrating omissions.
  # Native CI builds/tests still establish linking and runtime properties that cross-checks cannot.
tools/dotnet-check.sh
  # Compiles the Windows host's C# against its actual Windows App SDK references on Linux too.
  # Finds the SDK through DOTNET_ROOT, $DOTNET_CHECK_SAVED/dotnet (tools/places.sh), or PATH. Only XAML-generated
  # fields and initialization are substituted; XAML compilation and packaging remain Windows CI's.
  # The windows_csharp conformance test runs it when an SDK is present and reports its absence.

  # **The two native hosts are deliberately in none of these**, and asking for either says why:
  # `glib-sys`'s build script needs a cross-compiling `pkg-config` wrapper, and `viewer-qt`'s
  # `cc-rs` wants `lib.exe`. Both targets would also need the toolkit's own development files,
  # which is a platform package manager's job rather than a Rust target's. A host binds a platform
  # and is checked on it — the same rule that makes `viewer-accessibility` Linux-only in its own
  # manifest (ADRs 0214, 0244, 0246). What that costs on *this* machine is the other half of the
  # same rule: `cargo clippy --workspace` and `cargo test --workspace` build both hosts, so GTK 4's
  # and Qt 6's development files have to be installed to run the gates at all. CI installs
  # `libgtk-4-dev`, `qt6-base-dev` and `qt6-base-dev-tools` for exactly that reason.
  # The Linux GTK allocation tests additionally require `Xvfb`, `xdpyinfo` (Debian/Ubuntu
  # `x11-utils`) and GNU `timeout` (`coreutils`). CI provisions these explicitly. The tests
  # own a Cairo-rendered Xvfb display, bound startup/execution, and require a positive child
  # receipt; missing dependencies fail rather than skip. The X11 harness is Linux-only;
  # it does not claim native macOS/Windows display coverage (ADR 2214).
  # **And the toolkit is not the only thing about a machine that decides whether `viewer-qt`
  # links**: `qt-build-utils` picks the first of `lld`, `ld.gold`, `mold` it can run, this machine
  # has `lld` and GitHub's runner has not, and the two choose different archive semantics. That
  # cost `test` a job while `check` stayed green, because `clippy` links no binaries. To run what
  # the runner runs, build with a `PATH` of symlinks to `/usr/bin`'s entries *minus* `lld`,
  # `ld.lld`, `lld-link` and `wasm-ld` — `env PATH=$dir cargo build -p viewer-qt --all-targets`.
  # ADR 0463; `crates/viewer-qt/build.rs` says what makes it link under either.
# **Three of CI's jobs are here and nowhere else**, so they can go red on `main` while `doc/todo/02`
# §2 runs green — that is what this file is for. Each has its own shape:
#   * **`deny`** — `error[yanked]: detected yanked crate (try cargo update -p wnaf)`. A yanked
#     crate is nobody's code change: the version in `Cargo.lock` is withdrawn upstream *after* it
#     was locked, so this job goes red on a tree that has not been touched. `cargo update -p <it>`
#     is the whole fix where a patch release exists, and it is worth running `cargo deny check`
#     rather than assuming, because the failure names the crate and the remedy.
#   * **The Windows check** — `error: field 'program' is never read` in `confined-transport`, a
#     field the only reader of which is inside a `#[cfg(unix)] impl`. Third instance of ADR 0194's
#     shape and second of ADR 0450's, and the lines above are what see it. `#[cfg(unix)]` on the
#     field is the fix, never `#[expect(dead_code)]`: the field *is* read on Linux, so an
#     expectation would be unfulfilled there and fail the other way (trap 7's rule has a direction).
#   * **`cargo +nightly miri test -p pdf-render -p pdf-syntax --lib`** — `error: unsupported
#     operation: mkdir not available when isolation is enabled`. **One unsupported operation aborts
#     the whole run**, so a few file-system tests in `pdf-syntax::file` took every passing one down
#     with them and the job reported nothing about aliasing at all. Miri is here for undefined
#     behaviour in the parsers; a test whose subject is the file system has nothing for it to check,
#     so it carries `#[cfg_attr(miri, ignore = …)]` — the idiom `filter.rs` uses for its two
#     bombs — and `file.rs`'s `scratch()` says so once for the tests that share it. **A round
#     that adds a test which opens, creates or removes a file owes that attribute**, and nothing
#     local will tell it so.
# And the Windows *read path* runs here, which is the only way to test it from Linux: the two
# implementations are chosen by `#[cfg(unix)]` / `#[cfg(not(unix))]`, so rewriting those two
# attributes compiles the thread-and-channel one on this machine. ADR 0194 has the recipe; the
# sandbox tests and the whole corpus gate pass through it.
# **`viewer-confined`'s `awkward_classes` sweep is `doc/todo/02` §2's**, with its `--bins` line
# (ADRs 0879, 1015): a document of each of `corpus-classes`'s ten classes from every corpus root on
# this disk, opened as a descriptor and drawn through `pdf-view-worker`; what fails it is a
# **death**. What stays here is its calibration: with `no_machine_fonts()` taken out of
# `viewer_confined::worker::confine` it reports deaths in six of the ten classes, which is how it
# was shown to be able to fail (trap 13).
cargo bench -p pdf-model
valgrind --tool=callgrind --callgrind-out-file=/dev/null \
  target/release/examples/callgrind_interpret            # stops at the display list
valgrind --tool=callgrind --callgrind-out-file=/dev/null \
  target/release/examples/callgrind_rasterise [file.pdf] [page]
cargo run --release -p pdf-model --example glyph_reuse -- [file.pdf] [page] [scale]  # ADR 0131
cargo run --release -p pdf-model --example strip_spans -- [file.pdf] [page] [scale]  # ADRs 0137, 0139
cargo run --release -p pdf-model --example render_at -- [file.pdf] [page] [scale] [out.png]
  # our own render at any resolution, which is how §3a's step 5b tells a scan-conversion
  # difference from a difference in the shapes themselves
cargo run --release -p render-raster --example zoom_ladder -- [file.pdf] [page] [out-dir]
  # the two backends compared up a ladder of magnifications and back down, through one device,
  # switching coverage lanes where the window does (`viewer-device`'s `lane`). `doc/QUORRA_FEEDBACK.md` §11
cargo run --release -p render-raster --example zoom_frame -- <file.pdf> [page] [scale] [factor]
  # what a zoom step costs phase by phase on a device that has already drawn the page — the second
  # frame, against warm caches, which is the one a person waits for. `ZOOM_FRAME_COVERAGE=compute`
  # measures the lane the window actually draws a moved view on (ADR 0767);
  # `ZOOM_FRAME_SEQUENCE=1,1.25,1.5,1.25,1` generalises the pair to a session (ADR 0424)
cargo run --release -p render-raster --example frame_budget -- [file.pdf] [page] [label]
  # where one refresh's 8.333 ms goes on the shipped path — interpretation, scene, encode, transfer,
  # the device's passes — for a page turn, a warm repaint and a zoom step, each on the lane the
  # window gives it; `FRAME_BUDGET_ROUNDS`, `FRAME_BUDGET_WINDOW=WxH` (ADR 1260); each row's
  # `device clock` line is the residency per `pp_dpm_sclk` level through its frames (ADR 2402)
PDFVIEWER_TURN_CLOCKS=1 cargo test --release -p render-raster --test turn_path -- --ignored --nocapture
  # that table's turn and step rows held to `doc/checks/turn-path.toml`'s bands, by the same method
  # (`tests/support/frame_cost.rs`): three pinned children of five rounds a page, each with the
  # launch gate's calibration probe, judged under `release` only. ADR 1513. Without the variable no
  # clock is taken and each row's commands and the instructions of its interpretation are held, which
  # is a merge's run; the second needs `valgrind`, and a run without it is `NOT JUDGED` (ADR 9609). A child
  # is judged only on a quiet device too: amdgpu's `gpu_busy_percent`, averaged over half a second
  # before the child and after it, at or under the check file's `device_busy_percent`; above it the
  # row prints "not judged (device N% busy against T%)", as it does over the load ceiling, and a run
  # that judged no row at all fails as `NOT JUDGED` (ADR 3958); a device with no such counter is printed unread (ADR 1537). A band is a claim
  # about the device's clock: each figure prints its residency per `pp_dpm_sclk` level, a row whose
  # figure the lowest level moves states `<figure>_lowest_ms` and `<figure>_raised_mhz` beside its
  # band, a figure wholly at the lowest level is judged against the first, and one whose clock moved
  # between levels or read a raised line below the second is printed "not judged" with the reason;
  # the render node's holders of this account are listed beside each child (ADRs 2402, 2403, 2421)
  # a miss is read against `main` before it holds a merge; ADR 7061 and 7397 name the rows whose miss at a load over ten
  # is released by equal user instructions (`perf stat -e instructions:u` of the child, habit 197); a figure below its band holds nothing at any load (ADR 7397)
cargo test --release -p render-raster --test turn_path -- --ignored --nocapture a_planted_busy_device_is_seen_as_busy
  # the device check's calibration: this binary keeps the adapter busy with a compute loop for six
  # seconds and the counter must read over the threshold while it runs, behind the heavy-walk lock
  # because it occupies the device a sibling may be measuring on; the clock read while it runs must
  # leave the lowest level, which calibrates the clock check the same way. ADRs 1537, 2402
cargo run --release -p render-raster --example ink_ladder -- <stem>...
  # each backend's total ink on a pdf.js page at four resolutions, against §10.7.4's area rule:
  # a total that walks toward the other backend's as the scale rises is a per-boundary cost, a flat
  # one is geometry. The ladder that exposed the thin overlaps a heuristic missed (trap 54, ADR
  # 1341); a stem with no document is a panic, not a skipped row
cargo test -p raster-gpu --lib stroke_set
  # the same ladder as a gate inside raster: every fixture stroked both ways, and the two masks
  # agree to a sixteenth of a pixel at 1×, 2×, 4×, 8× against §8.4.3.2's distance set, whose area
  # is derived in closed form or by a sampling quoted beside the fixture (ADR 1361, trap 58)
GESTURE_PDF=<file.pdf> cargo test --release -p viewer-device --lib -- --ignored a_zoom_gesture_out --nocapture
  # a zoom gesture on the real render thread and adapter under a simulated 120 Hz clock: how many
  # of each notch's refreshes put up a frame of its own and how many a stand-in;
  # `GESTURE_NOTCHES`, `GESTURE_EVERY`, `GESTURE_SUPERSAMPLE` (ADR 1289). Needs a device
PDFVIEWER_RASTER_COVERAGE=gpu PDFVIEWER_RASTER_SCALE=4 \
  cargo test --profile gates -p render-raster --test corpus -- --ignored --nocapture
  # §2's quorra gate pointed at the *other* coverage lane — the one the window switches to past
  # `viewer-device`'s `GPU_COVERAGE_MAGNIFICATION`. Either knob turns the ratchets off and the run
  # says so; a value that is none of `cpu`, `gpu` and `compute` is a panic rather than a silent
  # default. `PDFVIEWER_RASTER_SCALE=4` is the interesting pairing, because the lane exists for
  # magnification (ADR 0283).
FIRST_FRAME_COVERAGE=gpu cargo run --release -p render-raster --example first_frame -- [page] [scale]
  # what the first frame costs that the tenth does not, on either lane (ADRs 0179, 0283)
cargo run --release -p viewer-host --example outline_census -- [file.pdf]
  # how many rows §12.3.3's outline becomes and how many the document's own `/Count` signs ask to
  # be open, which is the number ADR 0244 quotes for the GTK host's tree
cargo run --release -p viewer-ui --example chrome_ladder -- [file.pdf] [page] [out-dir]
  # the window's *whole frame* offscreen — page and chrome in one scene, which no gate does —
  # with a device per rung beside one device, which is what separates state from magnification
cargo run --release -p pdf-model --example clip_chain_census -- [file.pdf] [page]
  # what a page's clip chains and shading fills cost a rasteriser to *build*: how many chain steps
  # it performs today against how many distinct clip nodes there are (the two are equal only where
  # nothing is shared), the mask bytes both ways against `MASK_BUDGET`, and how many of a shading
  # fill's pixels its clip can admit. Written for `doc/todo/40`, it answered that item's neighbour
  # — the `sh` operators shading a page's pixels to keep a few (ADR 0236). A profile cannot see
  # either number — it counts commands, not what a command covers. **It prints three arms and a
  # fourth count** (ADR 0656): `today`, `exact` — reuse restricted to the prefixes whose band
  # equals their child's, the ones reusable byte for byte — and `full`, the whole proposal with ADR
  # 0219's departure in it; plus how many chain steps state a rectangle that admits every pixel of
  # the band, which is the saving that needs no departure at all and is taken. Scanned mask *rows*
  # rather than operations, because a fill over a 792-row band and one over four are not one unit
cargo run --release -p pdf-model --example content_budget_census -- doc doc/pdf.js doc/corpora
  # what a page's content costs in the three quantities `doc/todo/10`'s bounds name: operators,
  # lexer tokens, and decoded bytes. It counts both of the first two in one pass, which is what
  # makes it an A/B rather than two measurements: the ratio between them is not a constant —
  # about 2 for text, about 7 for Bézier artwork (ADR 0306) — and the operator count is a figure
  # that refuses nothing (ADR 1809). Also the largest single decoded stream and the largest
  # page /Contents total, which are what `Limits::max_stream_len` is set against. Every argument is
  # walked recursively, so `corpus-cache` is one argument
cargo run --release -p pdf-model --example integer_entry_census -- @<paths>  # --list-keys, --witnesses N
  # where in the world a **real** stands at an entry ISO 32000-2 types as an **integer**, which is
  # §7.3.3's writer-side error and the population `doc/questions/Q31` and `Q39` are about. The keys
  # are derived from the Arlington model rather than listed (trap 25) — every name typed `integer`
  # or `bitmask` in some table and `number` in none — and the names typed both ways are counted in
  # a table of their own with witnesses instead of being judged. Two halves, because an inline
  # image is not an object and the documents in reach that write a Table 87 dimension as a real
  # write it inside a `BI`; the second half reads its own tokens rather than asking
  # `pdf_model::inline_image` (trap 8). `--list-keys` prints the population itself, so a zero can
  # be told from nothing having looked; `--witnesses N` prints every document a key's real appears
  # in, which is what a round measuring *reach* needs. The whole disk at many threads crosses an
  # 8 GiB `RLIMIT_DATA`, so it shards, and one multi-gigabyte attachment in `batch5/poppler` is not
  # walkable inside a round's memory budget at all. ADR 0912
cargo run --release -p pdf-syntax --example linearised_census -- doc/corpora doc/pdf.js/test/pdfs
  # what §6.3.2.1's declined `should` is worth: how many documents state `/Linearized` inside
  # §F.3.3's 1024-byte window, how many of those state an `L` that is not the file's own length and
  # are therefore what Table F.1 calls not linearised at all, and what this reader touches before
  # page one — bytes, read calls, cross-reference sections and object offsets — against Table F.1's
  # `E`, the end of the first page. `LINEARISED_CENSUS_VERBOSE=1` prints a line per document;
  # `LINEARISED_CENSUS_COLD=<directory>` makes each figure the quickest of seven opens of a copy
  # whose pages were dropped first, so that directory must be one whose pages *can* be dropped
  # (`/tmp` here is a `tmpfs` and cannot). Give it disjoint roots: it recurses, so naming `doc`
  # beside `doc/corpora` counts everything twice. No display, no device and no sandbox, so it runs
  # at any load. ADR 1225
cargo run --release -p pdf-model --example ccitt_decoder_census -- <directory>... 2>/dev/null
  # whether `pdf-ccitt` decodes every stream object whose filter chain ends in §7.4.6's
  # `CCITTFaxDecode` to the scan lines `hayro-ccitt` decodes, bit for bit, and how long each takes;
  # the measurement ADR 1349's move onto this tree's own decoder rests on, with the streams stating
  # Table 11's `/DamagedRowsBeforeError` above zero counted beside. Inline images are not reached.
  # A corpus walk: behind the lock. ADR 1349
cargo run --release -p pdf-model --example spot_depth -- @paths.txt   # --pages N, --separate
  # how many spot colourants each page names, as a distribution with its largest page and every
  # page at or above the bound the tree carries on §10.8.3's planes — the standard states none, so
  # the bound is what documents do (trap 38, ADR 1311). `--separate` interprets each such page and
  # counts the pages the separation is made for against the pages it gives up on, each with its
  # report's reason (ADR 1329); a page given up with no report is printed as a defect
cargo run --release -p pdf-model --example image_decode_census -- doc/pdf.js/test/pdfs
  # how much of page one's interpretation is image decoding, and how much of that a parallel decode
  # could take off the critical path: `decode` one after another against `longest`, beside `interp`.
  # The measurement ADR 1321's parallel decode rests on
cargo run --release -p pdf-model --example rebuild_census -- corpus-cache doc/pdf.js doc/corpora
  # what a *rebuilt* cross-reference table loses to §7.5.7's object streams: how many documents
  # reach `xref::rebuild` at all, how many of those carry object streams the scan can see, and
  # where the table then puts each number the streams' own headers name — at an offset, inside a
  # stream, or nowhere. It takes directories as well as files and reads the `N` pairs itself, so
  # the count is the documents' rather than the recovery's (trap 8), which is what lets one run
  # print both arms of a before-and-after. It is also where the recovery's budget comes from: the
  # widest object-stream expansion among the rebuilt documents on this disk (ADR 0395)
cargo run --release -p pdf-model --example vertical_form_census            # curated; also --pdfjs, --crawl
  # the two populations §9.7.5.1's NOTE has, printed side by side, which is trap 13's second shape:
  # **the clause's** — a `Type0` stating writing mode 1, embedding no program, in a collection Table
  # 116 publishes a vertical `CMap` for — read out of the files' own dictionaries and the same on
  # every machine; and **the program's**, how many codes those documents then draw upright because
  # the substituted face states no `vert` form, which is this catalogue's (§9.5 NOTE 5). It walks
  # every dictionary *nested* inside an object as well as the objects the table names, because a
  # `Type0` need not be an indirect object — `issue11555.pdf` writes one inline in its page's
  # `/Resources`, and the walk without the recursion found no font in it at all (ADR 0764, trap 25).
  # `PDFVIEWER_TRACE_VERTICAL_FORM=1` names each code with its font and character
cargo run --release -p pdf-model --example hollow_glyph_census            # curated; also --pdfjs, --crawl
  # how many `CIDFontType2` dictionaries embed a `TrueType` program whose `loca` says every glyph
  # is empty, and how many of those reach their glyphs through a `/CIDToGIDMap` stream — the
  # intersection ADR 0350's hand-built fixture was justified by a negative about. It reads the
  # `loca` by hand rather than through `skrifa`, so it measures the corpus and not the reader, and
  # it walks every dictionary *nested* inside an object as well as the objects the table names,
  # because a font need not be an indirect object — `issue16553.pdf` writes one inline and the walk
  # without the recursion could not see it (ADR 0765, trap 25)
cargo run --release -p pdf-model --example stroke_adjustment_census   # curated; also --pdfjs, --crawl
  # what §10.7.5 actually reaches, which is not what a dictionary states: strokes painted with the
  # stroke adjustment parameter enabled, how many of those the clause's second requirement already
  # promotes to one device pixel, how many of the rest are a single axis-aligned run — the only
  # shape a grid fit is defined for — and how many of those have edges off the pixel grid, which is
  # the population the clause's *first* requirement would move. `absence_audit`'s §10.7.5 block
  # counts the documents that state `/SA true`; this counts what survives to the display list, and
  # the two differ by an order of magnitude (ADR 0848)
cargo run --release -p pdf-font --example vertical_feature_census
  # which of OpenType's six registered vertical features the faces *on this machine* state, which
  # `GSUB` lookup shapes appear under `vert`/`vrt2`, and how many of Adobe-Japan1's own 251
  # vertical forms each such face supplies. It answers two questions `doc/todo/21` §7 had written
  # down as sentences — whether a second registered feature is worth consulting for what `vert`
  # misses, and whether any face here states a lookup that is not a single substitution — and both
  # are claims about a font catalogue, so both decay the moment a font is installed (ADR 0765)
cargo run --release -p pdf-model --example field_flag_census -- doc/pdf.js/test/pdfs/*.pdf
  # which of §12.7's twenty field flags any real document states (ADR 0197)
cargo run --release -p pdf-model --example variable_text_census -- doc/pdf.js/test/pdfs/*.pdf
  # what §12.7.4.3 actually lays text out for, which the two censuses above cannot say: the widgets
  # of a text field or a combo box, those with no /AP /N stream, and §12.5.6.6's free text
  # annotations — with each one's /DA font classified by what its descriptor says about a baseline,
  # and §12.7.5.4's list boxes counted beside them. `font_metric_census` counts the fonts a *page*
  # draws with, which is a different population and was mistaken for this one (ADR 0240). **It also
  # counts the /DA font names §7.3.5's escaping is about and prints each one**, and it takes
  # directories as well as files so that the crawl is one argument rather than an xargs batch per
  # census — which is what the write half of ADR 0453 was measured with
cargo run --release -p pdf-model --example presentation_census -- doc/pdf.js/test/pdfs/*.pdf doc/*.pdf
  # what any real document says about §12.4.4: over the pdf.js corpus **not one** states a /Trans,
  # a /Dur or a /PresSteps — asked of the page tree rather than of the raw bytes, so a /Trans
  # inside an object stream would have counted. `--example presentation_fixture` writes the
  # three-slide document that therefore has to stand in for one (ADR 0230)
cargo run --release -p pdf-model --example witness_census -- --pdfjs Collection Threads IDTree
cargo run --release -p pdf-model --example associated_file_census -- --pdfjs   # also --crawl
  # §14.13.2's two forms of associated file, counted apart, which is the question a name census
  # cannot ask: an `/AF` array's specifications split by whether they carry an `/EF`. Over the
  # pdf.js corpus and a crawl alike **every specification is embedded**, so the external form the
  # clause states is a construction no document in reach uses, and the reader for it and the note
  # that says a file is out of reach are both held by built witnesses (ADR 0918)
cargo run --release -p pdf-model --example absence_audit
  # the pair `doc/todo/01`'s sixteenth sweep runs, and the two halves of one question: **is there
  # really no corpus document that does X?** The first asks a name three ways of each corpus PDF —
  # the file's raw bytes, every object the cross-reference table names *including the ones inside
  # object streams*, and every stream's decoded data — and prints the three counts side by side, so
  # a term a byte search undercounts is visible as a term. `--names` ranks every distinct name in
  # the population, which turns "is there a witness for this entry" into a lookup; `--pdfjs`
  # narrows to the pdf.js corpus, because half of this tree's absence claims were about that
  # population and said "the corpus". The second re-asks written claims through the readers that
  # would act on them, since a name being stated is not the structure being stated. Run both: on
  # §14.7.2's /IDTree the object walk finds documents no grep over the bytes can see, which is ADR
  # 0403's rule with the instruments the other way round (ADR 0405)
cargo run --release -p pdf-model --example cell_header_census -- doc/pdf.js/test/pdfs/*.pdf doc/*.pdf doc/corpora/*/**/*.pdf
  # §14.8.4.8.3's two routes to a table cell's header cells, counted apart: the cells stating Table
  # 384's /Headers against the cells whose headers the *search* answers — and the search answers
  # nearly all of them, which is what says the algorithm is the feature and the entry is the
  # exception (ADR 0312). It also prints the two counts that decided what was *not* taken: the TH
  # cells stating /Short, and whether any document's tables outgrow the grid `TableStack` keeps
cargo run --release -p pdf-model --example group_shape_census -- doc/pdf.js/test/pdfs/*.pdf
  # every `Command::Group` a first page holds, with `alpha_is_shape` beside it — §11.6.4.2's shape
  # question, which decides whether §8.5.4's clip at the group's blit is §10.7.4's intersection or a
  # product. It asks the same question a *second* way, from the command list alone, which is how a
  # backend that never sees `/AIS` has to ask it (quorra's ADR 0074), and prints where the two part.
  # Written to answer one line of a dependency's question and kept because it is how the two proofs
  # are compared: where a group carrying shape is beyond a command-list proof, and whether any is
  # the other way (ADR 0554)
cargo run --profile gates -p pdf-model --example non_isolated_group_census -- @<paths>
  # which pages state §11.4.4's result step — a non-isolated, non-knockout group composited under a
  # blend mode of its own, which is the one construction that costs a second run of the elements
  # (`CpuRasterizer::remove_the_backdrop`, ADR 1107). The predicate is that rasteriser's own
  # conjunction over the display list's group commands rather than a second reading of the clause,
  # so §11.7.4's *synthesised* groups (ADR 1170) are counted beside a file's own `/Group` and
  # counted apart; the first page only, which is the denominator §11.4.4's row states, and
  # `--pages N` for more. A document no object of which carries Table 58's `/BM` is not interpreted
  # at all, which is what makes it affordable over the crawl; give it two threads, because at four
  # it peaked over 10 GiB. The two exclusions and the blending-space self-check are printed beside
  # the count, because a predicate's exclusions are part of it
cargo run --release -p pdf-model --example group_blit_census -- doc/pdf.js/test/pdfs/*.pdf
  # what each first page's transparency groups would cost to composite, in blitted pixels, and it
  # is `pdf_render::group_blit_demand` itself rather than a second reading of the same idea — the
  # instrument that sized `MAX_GROUP_BLIT_PIXELS` (ADR 0780). **It interprets and never
  # rasterises**, which is what lets it be run over a population holding `poppler-978-0.pdf`, whose
  # page-spanning groups take minutes to draw and seconds to interpret. Run over a corpus as
  # several processes (`xargs -0 -n 40 -P 8`) inside one `tools/bounded.sh --lock` hold; the
  # summaries add
cargo run --release -p render-raster --example filtered_edge_colour
  # what each of the three backends' image filters does to the *colour* of a partly transparent
  # sample — §8.9.6.2's "smooth the edges of the mask, not … the painted colour values", which is
  # the difference between filtering premultiplied and filtering straight. One scene, because it is
  # the only shape that separates them: every image in both cross-backend suites is opaque, and on
  # an opaque raster the two arithmetics agree. It prints each backend's departure from the
  # painted colour — the CPU backend, vello and quorra (ADR 0697, `doc/todo/55`,
  # `doc/QUORRA_FEEDBACK.md` §39)
cargo run --release -p render-raster --example sampled_lane_column -- [--scale N] doc/pdf.js/test/pdfs/*.pdf
  # the population quorra's sampled coverage lane would give back to the processor if it diverted
  # every mark whose width is not a multiple of its sample pitch. Defaults to ten times
  # magnification, because that is where the window takes that lane and a census at page scale
  # measures a lane no frame draws. It answers a cost question with a measurement instead of a
  # guess — and the clause it was offered for would still not be met (ADR 0556)
tools/state.sh selection
  # ADR 0323's instrument 1, composed half, and the one thing in this tree that **clicks**: every
  # corpus document opened at the boundary, poppler's word boxes mapped into device pixels through
  # `Query::PageGeometry`, dragged across with `Command::Pointer`, and `Query::Selection` asked
  # what came back — beside the two self-inverse properties ADR 0323 puts with it. It is a
  # `doc/todo/02` §2 line as well, because two of its three properties are exact; this entry is
  # here because the *section* is how a round reads its counts, and because the drag fraction is
  # printed rather than ratcheted (ADR 0421). `crates/viewer-core/tests/selection_census.rs`
tools/state.sh accessibility
  # ADR 0323's third instrument, and the only one of the three with nobody to disagree with it: no
  # other implementation puts a comparable tree on AT-SPI, so it is a **ratchet** and says so —
  # and it is a `doc/todo/02` §2 line (ADR 0425). Page one of every corpus document and of every
  # specification in `doc/`, plus every page of every document that states a structure tree,
  # through `Query::AccessibilityTree` — with an *empty* answer classified by §14.7.5.4 rather than
  # counted, because an empty answer is also what an untagged page honestly gives (ADR 0342). Every
  # capability count has a floor and every defect class a ceiling;
  # `crates/viewer-core/tests/accessibility_census.rs` is the instrument and its un-ignored tests
  # keep the classification from rotting between runs
cargo run --release -p pdf-signature --example signature_algorithm_census -- @scratchpad/r<round>/paths
  # Table 260's three algorithm families and the fourth ISO/TS 32002 adds, as documents actually
  # state them, over as large a population as this machine can reach — `find -L corpus-cache
  # doc/corpora doc/pdf.js/test/pdfs -name '*.pdf' > scratchpad/r<round>/paths`, which is more
  # files than a command line holds, hence the `@` form. **`-L` is not decoration**: in a parallel
  # worktree `corpus-cache` is a symlink into the main checkout and `find` without it reports zero
  # paths, which is a false zero rather than an empty crawl. Three identifiers per signature,
  # because a producer can get them out of step: the `SignerInfo`'s `signatureAlgorithm`, its
  # `digestAlgorithm`, and the algorithm of the key in the certificate that `SignerInfo` names. It
  # is what ranked ADR 0314's work and then ADR 0322's (`id-RSASSA-PSS`, now verified), and what
  # would rank the next: it prints the population of each family
cargo run --release -p pdf-model --example type4_comment_census -- @scratchpad/r<round>/paths
  # every §7.10.5 program in a population, classified by what the old comment rule did to it:
  # `refused` where a word left in a comment was not an operator, `silent` where the words were
  # compiled into the program with nothing reported, `harmless` where the two agree. Both arms go
  # through the *current* compiler and the old rule is reproduced as a text transform, so nothing
  # of it has to be kept alive. It is what priced ADR 0361 — and what said the defect fell on
  # hand-written files rather than on generated ones, which is a fact about producers that no
  # reading of the clause could have given. Documents are prefiltered on `/FunctionType` in their
  # own bytes, which §7.5.7 makes sound: a function dictionary is a stream's, and no stream may
  # live in an object stream
cargo run --release -p pdf-model --example luminosity_mask_census -- doc/pdf.js/test/pdfs/*.pdf
  # what a §11.5.3 mask group is painted *with*, against what its /CS declares — over this corpus
  # not one sets a `k` colour, which is what turned a report's condition into the departure itself
  # (ADR 0217). A three-component CIE-based /CS is printed with its route (ADR 0797): a CalRGB or a
  # matrix profile takes the clause's Y as three curves, a table profile keeps the sRGB grey
cargo run --profile gates -p pdf-model --example colour_transform_census -- @<paths>
  # which of Table 13's three cases each `DCTDecode` image is in — an Adobe APP14 marker, the
  # `/DecodeParms` entry, or the clause's default — read off ISO/IEC 10918-1's marker segments
  # rather than searched for in the bytes, and counting apart the images that write
  # `/ColorTransform` as a direct key of the stream dictionary, where §7.4.1 puts no filter's
  # parameters. That distinction is the whole of ADR 1177: the entry decides images in crawled
  # documents and none of the pdf.js corpus's, and the witness a departure was taken on is in the
  # other list. §8.9.7's inline images are walked too
cargo run --profile gates -p pdf-model --example overprint_ink_group_census -- @<paths>
  # how far §11.7.4.3's special overprinting blend mode actually reaches, which is what
  # `render-gpu`'s by-name refusal costs (ADR 1158 section 4; `render-raster` draws it, ADR 1295). Every
  # column is the interpreter's own verdict — `DisplayList::overprints()`, the commands whose
  # `blend()` is `BlendMode::Overprint`, the non-Normal group §11.7.4.3 builds around one, and
  # `Unsupported::Overprint` — so a change to the rule moves the number and not the predicate.
  # A document no object of which carries Table 58's `/OP` or `/op` is not interpreted at all,
  # which is what makes it affordable over the crawl. It also counts (ADR 1182) the *shape*
  # of each mark's kept set — all three channels, none, or a proper subset — because the mode is
  # Porter-Duff destination-over where it keeps a channel and source-over where it does not, so
  # the first two shapes are one operator a scene vocabulary may already have and the third is a
  # per-channel choice. Its verdict-without-a-mark column is its own self-check and is zero
cargo run --release -p pdf-model --example press_census -- <dir>/*.pdf    # one process per archive
  # which press §11.4.7 gives a page and whether `crate::icc` can evaluate the profile behind it —
  # its `A2B` out, and the `B2A` §8.6.5.5 requires of a blending-space profile (ADR 0796),
  # counted as carried and as evaluated, side by side, so that an encoding this tree does not
  # read is a number rather than a silence. It shares nothing between documents, so its answer
  # is a function of the files and two runs are
  # byte-identical — which is what `tools/safedocs survey` could not say while the press table was
  # a process-wide budget (ADR 0416). `--sample` measures what a grid of a given side departs from
  # evaluating the profile, which is what `PRESS_SIDE` is answerable to (ADR 0272)
cargo run --release -p pdf-model --example press_depth -- [--pages N] <dir>/*.pdf
  # how many *distinct* presses one interpretation names, which the page's memory is charged
  # for (`colour::PRESS_BYTES` each, ADR 2532). `press_census` counts the presses a whole
  # population names and so cannot answer this: the budget is per interpretation (ADR 0417), so
  # the question is about a page. It interprets pages and reads `Interpretation::presses_named`,
  # prints the distribution and names every page naming more than `--over N` (default 14). This
  # is the half of trap 38's question no clause can answer, and ADR 1254 is what it measured
cargo run --release -p pdf-model --example press_cost -- [file.pdf]…
  # what *sampling* a press costs, as the difference between a cold interpretation and a warm one
  # in the same process. It is the benchmark under `colour`'s `SAMPLED`: sampling a press costs
  # more than interpreting the page that names it, so the cache behind the per-interpretation
  # budget is what keeps a page turn a page turn (ADR 0417)
cargo run --release -p pdf-model --example interface_font_census -- doc/pdf.js/test/pdfs/*.pdf
  # which characters a *program's own* text needs — §12.3.3's outline titles, §8.11.4.3's layer
  # names, §7.11.4's file names, §14.3.3's `/Info`, §14.3.2's XMP, §12.4.2's page labels and
  # §12.5.6.14's popups — and which of them the compiled-in fourteen state, asked **both** ways:
  # by character code, which is 256 wide, and by character, which is what the face's own `cmap`
  # answers. The gap is the finding (ADR 0326). It also prints what is still a box, by script,
  # which is the demand any further answer to `doc/todo/27` has to cover. Deliberately not routed
  # through `viewer_ui::chrome`, which is the code under test — `viewer-ui --example
  # chrome_coverage` is that question, and trap 8 is why they are two examples
cargo run --release -p pdf-model --example spec_annotation_census -- doc/*.pdf
  # what the specification PDFs' annotations are, which is what the Markdown conversion under
  # doc/md/ dropped — and in three of the documents they are the *errata*, strikeouts over the
  # text (ADR 0252). Also what §14.7 gives: `structure.rs`'s `MAX_ELEMENTS` bounds the walk of a
  # whole tree, which ISO 32000-2's fits (ADR 0257), and `MAX_CHILDREN` one element's children
cargo run --release -p spec-errata -- census doc/*.pdf   # the same counts by subtype and §12.5.6.2 role
cargo run --release -p spec-errata -- emit   doc/*.pdf > doc/errata.md   # gitignored: it is the spec
cargo run --release -p spec-errata -- check  doc/*.pdf
  # the two questions that follow: how many struck passages doc/md/ still presents as current
  # text, and which quotations quote a passage struck out of the clause they cite — by blockquote,
  # ledger and prose — with those landing in another clause counted beside; the command prints
  # each (ADR 0253 for the whitespace rule). **Never a gate**: the conformance checker has to keep
  # comparing quotations against a conversion this project did not make, and this parses every
  # specification PDF in seconds. ADR 0252
cargo run --release -p pdf-archive-convert --example archive_census
  # what the PDF/A converter has decided about **every** requirement each of its targets
  # binds, which is `CLAUDE.md`'s coverage question — denominator the specification, where
  # `tests/archive_corpus.rs` answers the robustness one whose denominator is the world. Seven
  # standings per requirement, three of them reasons the converter is never asked (a rule whose
  # subject is a program, one a clarification puts outside validation, one the validator does not
  # check) and three of them answers (a `REMEDIES` row, a rule the serializer satisfies by
  # construction, a refusal with a sentence of its own). The seventh is the product and is
  # printed in full: the requirements in none of `decision.rs`'s three tables, which a document
  # failing one is refused over with a sentence saying only that the gap is this program's.
  # `crates/pdf-archive-convert/tests/archive_unconsidered.txt` is the ratchet that holds them at none
  # in both directions — arriving fails the build, leaving means striking the line. Empty is not
  # finished: many of the refusals name a rewrite nobody has built, and this example is the list
  # to work from (ADR 0955)
cargo run -p pdf-archive --example targets
  # the other half of the same question, one layer down: how many of the requirement table's rows
  # each target binds, how many are checked, and every requirement that binds some PDF/A-4
  # flavours and not others
cargo run --release -p render-gpu --example frame_split -- [file.pdf] [page] [scale]
  # where a GPU frame's time goes: encoding, the whole frame, and the same target drawn from a
  # list of one rectangle. doc/RENDER_LIBRARY.md §6.1
valgrind --tool=callgrind --callgrind-out-file=/dev/null \
  target/release/examples/callgrind_open [file.pdf]  # §7.5's xref alone, in instructions rather
  # than in a wall clock that moves by 2× between runs of the same binary. ADR 0180
cargo run --profile gates -p pdf-model --example parallel_sweep -- [file.pdf] [threads] [one|shared|per-thread]
  # what reading every page costs on one thread, on N sharing a `&Document`, and on N each opening
  # their own — every parallel section inside a pool built with exactly N, because `interpret`
  # bands §8.9.5's colour conversion across `rayon::current_num_threads()` of its own. Two sweeps
  # apiece, since the two arrangements differ most on the second, and `VmHWM` from
  # `/proc/self/status` so the memory is the kernel's number rather than ours. ADR 0260
cargo build --release -p pdf-script-worker --features engine --bins   # the script stage's worker (ADR 1620)
PDFVIEWER_SCRIPT_CORPUS_HELD=1 tools/bounded.sh --lock --round <N> --data 6 --tree 6 -- \
  cargo test --profile gates -p pdf-model --test script_corpus -- --ignored --nocapture
PDFVIEWER_SCRIPT_CORPUS_HELD=1 tools/bounded.sh --lock --round <N> --data 6 --tree 6 -- \
  cargo test --profile gates -p pdf-script --features engine --test script_corpus -- --ignored --nocapture
  # **the two script walks over the documents Tier 0's held file names, and nothing else** (ADR
  # 3471): under a minute and about eight minutes once built, where the whole census population
  # takes hours and is the train's. Owed by a round that changes how a field's value is read, set
  # or committed — three commits moved the held file unseen because neither walk was a round's
  # (record 2188). Tier 0's `PDFVIEWER_SCRIPT_CORPUS=update` under it rewrites only the held lines;
  # Tier 1 holds the held documents to `HELD_ONLY_FIGURES`. Both hold every sequence of scripts to a
  # minute rather than the viewer's second, so neither figure moves with the machine's load (ADR
  # 3469); a document a sequence budget still stops is named and not held.
PDFVIEWER_LAUNCH_CLOCKS=1 cargo test --release -p viewer-ui --test launch_path -- --ignored --nocapture
  # **the launch gate's other half, run when a round has the machine to itself.** `doc/todo/02`
  # section 2 runs this same gate with the variable unset and judges the figures no machine can
  # move — bytes, read calls, instructions, memory — in seconds on any machine. The figures that
  # are wall clocks are claims about *a machine*, and this is how they are asked for: fresh
  # processes a figure, pinned, each carrying its own calibration and disk probes, every duration
  # less the time its thread spent waiting for a processor. A figure is
  # not judged where the machine is not the one the bands describe, naming the probe that said so — a
  # boost clock held below its rating is one — and a run that judged none fails as `NOT JUDGED`.
  # A row whose document is not on the disk fails this gate and `turn_path` by its path:
  # `git submodule update --init doc/pdf.js doc/specs` checks them out, and
  # `PDFVIEWER_CLOCK_GATES_WITHOUT_DOCUMENTS=1` accepts a checkout that has some of them (ADR 9783).
  # `doc/questions/A29` (options 1 and 2), ADRs 0916 and 0917.

cargo run --release -p pdf-model     --example open_cost -- [file.pdf]
  # where the *launch path's* document half goes: §7.5's xref, the page tree, §12.3.3's outline,
  # §12.8's signatures, each on its own. ADR 0179, doc/todo/42
DISPLAY=:77 target/quorra-gtk --trace=launch,frames [file.pdf]   # and where a *native* host's
  # launch goes, which is a different path: `opened` -> `first frame on the screen` are two stamps
  # inside one process, so the difference is not the machine's and a launch A/B needs only that
  # column. Read the **frame** line beside it — `rasterised ... in 3.25ms, waited 61.53ms`
  # is trap 21, a poll waiting for a main loop that is inside its own first frame, and a round that
  # reads only the first number sees a fast rasteriser. `GSK_RENDERER=cairo` is the control that
  # separates the toolkit's frame from ours. Alternate the arms and say the load average; two arms
  # of an A/B **need `.cargo/config.toml` target directories of their own**, because a worktree
  # inherits `~/.cargo/config.toml`'s and would otherwise measure whichever linked last —
  # `cargo metadata --no-deps | jq -r .target_directory` is the check. ADR 0678
  #
  # **And a scratch arm that did share the directory leaves a residue that outlives it.** A build
  # script is compiled with its own `CARGO_MANIFEST_DIR` baked in, so an arm built from a scratch
  # export puts scripts naming that export into the *shared* directory — and when the export is
  # deleted the next `cargo build --release` in the **main tree** dies with `data/cmaps is
  # readable: No such file or directory`, naming a path no checkout has. It is trap 10b's shape
  # with the staleness pointing at a tree that is gone rather than at one that moved: the round
  # that measured is finished and the round that pays is the next one to build.
  #
  # `touch crates/*/build.rs` and rebuild — the scripts recompile with the real manifest directory
  # and nothing else is affected. **Or avoid it: give the scratch arm its own target directory,
  # which the paragraph above already requires for a different reason**, and the residue never
  # exists. One rule, two hazards.
cargo run --release -p render-raster --example bring_up  -- [all|vulkan|gl]
  # and where its device half goes: instance, adapter, device — one measurement per process,
  # because a second instance in one process is measured with the loader already warm
cargo build --release -p hayro-compare --bins && \
  cargo run --release -p hayro-compare --bin hayro-speed -- doc/pdf.js/test/pdfs/*.pdf   # a long walk
cargo run --release -p hayro-compare --bin hayro-speed -- --per-document ...  # one line per file,
  # which is how a renderer that is a *program* rather than a crate is joined to the table (ADR 0136)
# **`cargo fuzz` needs `+nightly`, and `cargo-fuzz` is in `~/.cargo/bin`, off `PATH`**: `which
# cargo-fuzz` answers nothing while `cargo fuzz` runs, because cargo finds a subcommand in its own
# `bin` directory — `doc/environment.md` has the incident (ADR 0264).
#
# **The fuzz crate is its own workspace, and `doc/todo/02` §2 has both of its lines** — a `cargo
# fmt` and a `cargo clippy`, each naming `fuzz/Cargo.toml`, because `--all` and `--workspace` stop
# at the workspace boundary; `tools/conformance/tests/workspaces.rs` checks that every workspace in
# the tree is named by both (ADRs 0739, 0742).
#
# **A fuzz run's exit status says nothing about whether it fuzzed**, which is why the lines below
# have a wrapper. `tools/fuzz.sh <target>` runs *this file's own invocation* for that target — the
# line is the population, so the two cannot drift — and adds the two questions the bare command
# does not answer: it refuses to start a target whose corpus is empty, and it fails a run whose
# final `ft:` is zero. `tools/fuzz.sh --list` prints every target with the seeds it has here, which
# is how a round finds out that one has none before spending an hour on it. ADR 0742.
#
# **It prints libFuzzer's *first* figure beside its last.** `INITED` is the corpus's own coverage,
# before a single mutation, so `INITED → DONE` is what the documented run length bought **on top of
# the seeds** — for many targets far less than the final figure suggests (ADR 0747 measured it). A
# single final figure cannot tell a target that found a thousand features from one that was handed
# them, which is the question a round asking "did this campaign do anything" actually has. A
# fork-mode parent prints no `INITED` and the wrapper says so rather than subtracting against
# nothing.
#
# **A sanitised fuzz target does not run under `tools/bounded.sh`, so under a data limit the wrapper
# builds without the sanitiser.** `cargo fuzz` builds with AddressSanitizer by default, which
# reserves about 15 TiB of shadow memory before `main`; the bound's `RLIMIT_DATA` counts exactly
# those private anonymous mappings, so the process dies with `ReserveShadowMemoryRange failed`
# having printed no coverage line, indistinguishable from a compile failure (trap 24, ADR 1024).
# `tools/fuzz.sh` reads `ulimit -d`, and under a limit passes `-s none` and starts the run in
# `--scratch DIR` — or `scratchpad/r$ROUND_SESSION/fuzz-<target>/` — because `-jobs` writes its
# log into the directory a run starts in, refusing with neither (trap 221, ADR 2127;
# `tools/conformance/tests/fuzz_wrapper.rs` holds it). With no limit it runs the line below as
# written, sanitised, from `fuzz/`; libFuzzer bounds itself with `-rss_limit_mb`, which the
# invocations below carry where they need one. Either way the wrapper fuzzes the seeded corpus in
# place, so a campaign whose finds belong in scratch runs the binary as the campaign paragraph
# after the lines says.
#
# **`fuzz/corpus` and `fuzz/artifacts` are gitignored, so whether a target is seeded is a fact
# about this disk and not about the repository** — no gate can read it out of the tree, which is
# why the wrapper asks the directory. `tools/worktree.sh` links both into a worktree, and a clone
# re-seeds with `fuzz/seeds.sh`, whose `case` arm per target is the recipe and which
# `tools/conformance/tests/fuzz_workspace.rs` holds every target to beside its line here (ADR 1439);
# the prose under each line says why its population is the one it is. A corpus is not recoverable
# from the history because it was never in it.
#
# **A seeded corpus also goes stale with nothing failing** (trap 107), so before a campaign ask:
# `tools/bounded.sh --lock --long --round <session> -- fuzz/seeds.sh check <target>` (for `jbig2`
# and `jpx` a large walk on the first lane instead, `--lock --tree 12` without `--long`, as
# `fuzz/seeds.sh`'s header says; ADRs 1710, 1756) seeds the
# target afresh into a scratch directory beside the build output, prints libFuzzer's `INITED cov`
# over the disk corpus and over the fresh seeds — a `-runs=0` pass each, under the limits this
# file's line gives — and says `STALE` when the fresh seeds lead by more than the margin the script
# states, with what a re-seed would add and where. It reads the disk corpus and never writes it; the
# re-seed is a separate, deliberate command. A target whose fresh seeds exceed its line's memory
# limit is "not judged", which is a fact about the seeder's population rather than about the corpus.
# ADR 1559. Each pass runs the target built without the sanitiser, as a campaign is, so `check` runs
# under `tools/bounded.sh` and compares the figure the campaign will see.
#
# **Every recipe over the documents keeps one seed per shape** — `fuzz/seeds.sh`'s header says
# why, what a seeder reads and what `--every` writes instead; ADR 1571 has what each shape keeps
# and what it costs (ADR 1559).
tools/fuzz.sh lexer                               # or, without the two questions, by hand:
cd fuzz && cargo +nightly fuzz run lexer         -- -runs=50000   # needs nightly
cd fuzz && cargo +nightly fuzz run cmap          -- -runs=50000   # §9.7's CMap parser
cd fuzz && cargo +nightly fuzz run to_unicode    -- -max_total_time=600 -timeout=20   # §9.10.3's ToUnicode CMap
  # reader, a parser of its own beside §9.7's: parsed alone and on itself as a `usecmap` base, every
  # one-byte code and every two-byte code the input spells looked up, no code's text longer than
  # the stream. Seeded by `fuzz/seeds.sh` with the fonts' `/ToUnicode` streams, found from the
  # reference since their own dictionaries name nothing (review 2366, Z01; ADR 7775).
cd fuzz && cargo +nightly fuzz run crypt         -- -runs=50000 -rss_limit_mb=4096 -timeout=60   # §7.6's algorithms, and §7.6.5's under a test key
cd fuzz && cargo +nightly fuzz run variable_text -- -runs=50000   # §12.7.4.3's /DA and layout
cd fuzz && cargo +nightly fuzz run rich_text     -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20   # rich text
  # (Table 228, Table 177, XFA 3.3's grammar): the XHTML before the input's first NUL and the CSS after, as a rich text field's
  # `/V` and `/DS` and a free text annotation's `/RC` and `/DS`, the page interpreted. Seeded by
  # `fuzz/seed_rich_text.py` from the rich text tests' markup and styles (review 2366, Z02; ADR 7776).
  # A UTF-8 input is also read through `pdf_model::span::spans`, and its runs' characters, white space
  # left out, must be a subsequence of the markup's (Z02's second property; ADR 7966).
cd fuzz && cargo +nightly fuzz run forms_data    -- -runs=50000   # §12.7.8's FDF, §7.9.4's dates
  # **Seeded with FDF files** by `fuzz/seed_forms_data.py`: a corpus of dates alone never opens a
  # document, so its runs never reach `FormsData::read` (ADR 1423).
cd fuzz && cargo +nightly fuzz run object        -- -runs=50000 -rss_limit_mb=4096 -timeout=60   # §7.3's object grammar
cd fuzz && cargo +nightly fuzz run document      -- -runs=50000 -rss_limit_mb=4096 -timeout=60   # §7.5's file structure
  # **`document`, `object`, `crypt`, `serialize` and `linearize` open under `Limits::DEFAULT`**, the
  # limits every window opens with, so a nesting of 256 and a stream of a gibibyte are fuzzed as
  # they ship; the 4 GiB RSS bound is the confined worker's ceiling, which one decoded stream at
  # the product's bound fits (`tools/conformance/tests/fuzz_workspace.rs` holds it; review 2366,
  # Z05; ADR 7774).
cd fuzz && cargo +nightly fuzz run serialize     -- -runs=50000 -rss_limit_mb=4096 -timeout=60   # §7.5's structure on the way
  # *out*, the half of that clause RFC 0002's serializer made this project answerable for: a
  # document opened, every object copied into an assembly, the assembly written as a whole file,
  # and the result opened again by this reader. A crash is a defect; so is a file this reader wrote
  # and cannot open, which is why the target is the round trip. **Seeded from real documents**, the
  # smallest of each file structure (ADR 1571): the target returns at the first `Document::open`
  # failure, so from nothing it never reaches the serializer at all. `tools/fuzz.sh --list` exits
  # non-zero on a target this file does not name — trap 25's shape, held by the sweep's own exit
  # status (ADR 1024).
cd fuzz && cargo +nightly fuzz run page -- -runs=50000 -fork=6 -rss_limit_mb=4096 -timeout=60
  # **clauses 8, 9 and 11** — a whole document through `pdf_model::interpret` (ADR 0264).
  # **Seeded from real documents**, because libFuzzer will not invent a header, a page tree, a
  # content stream and a resource dictionary that agree with each other, and by three generators in
  # the same `fuzz/seeds.sh` arm for what no real document states:
  # `fuzz/seed_nested_content.py` builds one-page documents whose drawing goes through one of
  #   §7.8.2's four *nested* content streams — a form XObject, a tiling pattern's cell, a Type 3
  #   glyph description, an annotation appearance — with each stream's decoded size straddling the
  #   decoded-stream memo's allowance, the line ADR 0427's route decision is drawn on. Trap 8 is the
  #   reason it exists: no document on this disk states one of the four whose decode outgrows four
  #   mebibytes, so `seed_page.py` cannot reach the pumped branch. Aim it at a directory of its own
  #   when what is wanted is the branch rather than the merge — its seeds start fuzzing in seconds
  #   where the whole corpus spends most of an hour merging, the warning below.
  # `fuzz/seed_widths.py` builds documents whose composite font's `/W` or `/W2` states thousands of
  #   §9.7.4.3 ranges 65 536 CIDs wide, overlapping, backward, or one dense list — a size a reader
  #   that expands ranges pays for and no document on this disk writes (ADR 1596).
  # `fuzz/seed_self_containing.py` builds a function tree of 20^8 leaves in nine objects, a profile
  #   one byte past the largest, a field value that is an array holding itself (review 3170), two
  #   shadings whose `/Coords` hold something that is no number (review 3223), and a property list of
  #   dictionaries and arrays nested in turn (review 3211).
  # `doc/todo/02` §2 carries the warning: libFuzzer's fork mode merges the corpus before it fuzzes,
  # and on the seeds `seed_page.py` produces that merge had become most of the wall clock; `cargo
  # fuzz cmin page` writes the reduced set back. `seed_page.py` prints what its seeds *state* — how
  # many carry a `/Function`, a `/Shading`, a `/Pattern` — because a corpus that states none seeds
  # nothing about §8.7.4.5.
  # **It is the slow one, and the flags say why.** Interpreting a page under the sanitiser runs tens
  # of executions a second where the other targets take microseconds, so `-fork=6` is what makes
  # 50 000 runs about an hour instead of most of a day, and `-rss_limit_mb=4096` is the sanitiser's
  # ceiling for a corpus held in memory rather than any budget this program states. Expect
  # `slow-unit-` artefacts and read them in a **release** binary before believing them: ASan, the
  # debug assertions and six forks on one machine make a unit look many times slower than it is.
cd fuzz && cargo +nightly fuzz run media_container -- -max_total_time=600   # §13.2.4.3's clip
  # timeline: `pdf_model::media::container`'s header reader for RIFF WAVE, AVI, AIFF, the ISO
  # base media file format, SWF, ASF and an MPEG-2 program stream, walked by the sizes an embedded
  # file states (ADRs 2452, 2488, 2489). Seeded by
  # `fuzz/seed_media_container.py`, one built file per container with the cue points, markers and
  # chapter track the reader walks, because no corpus document holds a media clip section.
cd fuzz && cargo +nightly fuzz run xmp           -- -runs=50000   # §14.3.2's XMP.
  # Seeded by `fuzz/seeds.sh` with one metadata packet per shape the documents decode
  # to, which `fuzz/seed_streams.py` takes out of them with the CMap, font, fax, security-handler
  # and field seeds of five other targets, each by its own shape (ADR 1571)
cd fuzz && cargo +nightly fuzz run sfnt          -- -runs=50000   # §9.6.3's two glyph-table repairs
  # **seed its corpus with real fonts** — every embedded TrueType program the documents hold, by
  # `fuzz/seeds.sh`. Unseeded it never forms a table directory and tests nothing; seeded it
  # produced two crashers in its first minute (ADR 0175)
  # It and every other target that reads a font program also take `fuzz/seed_hostile_fonts.py`'s:
  # programs that cost out of all proportion to their size, which no corpus holds (ADRs 9559 to 9563)
tools/drive-windows.sh [--out DIR] [--window NAME]... [--step FUNCTION]... [--bin DIR] [--display :N]   # the four
  # windows, driven end to end under Xvfb (ADR 1453). **The drive list**, each step with its observable:
  # open with Table 147's `/DisplayDocTitle` (the title), `/FitWindow` and `/CenterWindow` (the
  # geometry; GTK 4 places no window and says so); §12.3.3's outline clicked on a Chinese and an
  # Arabic title; page turns by Home, Right, End, Left and the press after an arrow; zoom by keys
  # and by Control and the wheel; find, next and Shift+Enter's previous; §12.5.6.14's popup opened
  # and closed; §12.5.6.5's link; §12.5.6.10's highlight over everything selected and §7.5.6's save
  # read back; §12.3.4's pages panel clicked; the restriction levels (`r`) and print (Shift+P);
  # `--step launch_menu` changes launched documents from refuse to ask in each of the four
  # windows, then verifies that the next launch asks and obeys a no (ADR 2185);
  # §7.6.4.1's password; a form whose page states `/Tabs /C` with `/Annots` reversed, so column, row
  # and array order all differ — three values typed by Tab, §12.7.5.2.3's check box, §12.7.5.4's
  # choice and §12.7.5.2.2's push button, the save's `/V` and `/AS` read back and the file reopened;
  # an Arabic word typed at `ArabicCIDTrueType.pdf`; "كتب" typed at a page printing "كَتَبَ", found, and
  # "كُتُب" not (ADR 1477); "عرب" typed at a `TJ` in reading order under a mirroring `Tm`, found
  # (ADR 1490); a text field holding "123", whose second character AT-SPI's
  # `GetCharacterExtents` places inside the field (`29-field-extents`, ADR 1501) — asked of the
  # toolkit's field and of the document's node, in the screen's coordinates and then the window's,
  # and in `quorra-gtk`, whose entry refuses, the document's box read against the entry's place
  # (ADR 1516), and in `quorra-qt`, whose field answers, the document's node read beside it and
  # held inside the field too (ADR 1528); Annex O's `fdf` naming the drive's own loopback server,
  # imported at `--submissions=send` and said with nothing sent at `refuse` (`31-fragment-fdf`,
  # ADR 1527); §14.7's tree on a
  # private AT-SPI bus; and `quorra-confined` on a page of
  # stars its worker sends as marks and its device refuses, the refusal in the title (ADR 1478).
  # The questions a window asks before it acts are answered and judged both ways: a media file, an
  # address on this machine, a document that opens full screen (ADR 11120).
  # `--step errands` walks the errands of ADR 11126's table by mouse and by key and counts their
  # steps: one more than the table says is `wrong`, one without a command `not offered` (ADR 11298).
  # `--step files_after_page_one` watches with `strace` that the list of the last files is not looked
  # for before the first frame, and is no file before a yes (ADR 11402).
  # `--step finds_counted` reads the find bar's number off the accessibility bus, turns *Whole words*
  # on and off, opens the list of finds and goes to its last row (ADRs 11479 to 11481).
  # `--step made_smaller` asks for a smaller copy by the keys: its size, the copy beside the file, which
  # opens, and no program left at work where it is stopped and where it is closed over (ADR 11587).
  # `--step pages_in_order` takes a page out, brings it back, moves and turns one, saves, and reads in
  # the file which page stands where (ADR 11675).
  # **Release binaries first, the helper programs among them, and `pikepdf` for the fixtures** — the
  # script's header names all of them and its first lines say which are missing (ADR 11120),
  # its verdict line into `results.tsv` (a `seconds` column, which `tools/state.sh drive` reads for
  # where the time goes), its photographs (`shots/<window>/<step>.png`, every other top-level window
  # beside each, because with no window manager GTK's and Qt's popups are not on the root's
  # picture), and how a click is asked of the window on one private AT-SPI bus before it falls back
  # to coordinates measured at Xvfb's 1400×1100 (`coordinates.tsv` says which each click was).
  # **No step rests on a title where the window says more** (ADR 1478): the popup by the pixels of
  # its `/C` colour open and closed, `quorra`'s restrictions card by the level its second row sets,
  # print by GTK's dialogue or the other two's "over 3 page(s)", the reopened form by AT-SPI's
  # reading of the fields — the toolkits' widgets, and `quorra`'s own form nodes, whose text runs
  # and selected items carry the value (ADR 1489). A step that clicks nothing says `wrong` with the
  # title it saw.
# §14.7's tree on a real accessibility bus, which is the only way to check the AccessKit bridge
# end to end from here. A session bus, at-spi's own bus and registry, Xvfb, and `busctl` walking
# `org.a11y.atspi.Accessible` from the registry root — a real client rather than this program's
# own types. ADR 0214 has the script; the shape is:
# (on Debian both programs are in /usr/libexec):
#   dbus-run-session -- bash -c '/usr/lib/at-spi-bus-launcher --launch-immediately & sleep 3
#     ADDR=$(busctl --user --json=short call org.a11y.Bus /org/a11y/bus org.a11y.Bus GetAddress …)
#     DISPLAY=:99 AT_SPI_BUS_ADDRESS=$ADDR /usr/lib/at-spi2-registryd & sleep 2
#     DISPLAY=:99 quorra doc/PDF20_AN001-BPC.pdf & sleep 6
#     busctl --address=$ADDR call org.a11y.atspi.Registry /org/a11y/atspi/accessible/root \
#       org.a11y.atspi.Accessible GetChildren'
# **`org.a11y.Status IsEnabled` is *not* true inside a fresh `dbus-run-session`**, whatever the
# desktop session says; set it, on the session bus, before the viewer starts:
#   busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true
# Without it every adapter stays inactive by design and the application's whole subtree comes back
# empty, with nothing saying why. **An accessible's `Name` is a D-Bus property, not a method**, so a
# walker that calls `GetName` reads every node as `''` and looks exactly like a bridge that lost its
# labels — `get-property … org.a11y.atspi.Accessible Name`. **The registry needs a `DISPLAY` of its own**:
# without one it prints *AT-SPI: Cannot open default display*, exits, and every later call fails
# with `ServiceUnknown`, which looks nothing like the cause. **And the adapter implements no
# `GetRoleName`**, so a client asks `GetRole` and gets AT-SPI's integer — read the names out of
# `atspi-common`'s own enum in declaration order rather than numbering them by hand (ADR 0300).
# `org.a11y.atspi.Component.GetExtents` at each node is what says *where* an element is, and a node
# with no bounds implements no `Component` at all — the call errors rather than answering a zero
# rectangle, which is what "this element has no place" looks like from a client (ADR 0301).
# **Read `Description` beside `Name`**: it is where everything the platform's roles cannot carry
# arrives — a `TH` scoped to both axes, and §14.8.4.8.3's header cells for every cell, which a
# walker printing only names shows as nothing. `bug2014080.pdf` exercises the clause's search and
# `pdfjs_wikipedia.pdf` Table 384's stated array, one document each for the two routes (ADR 0312).
# **The bus finds what the tests do not**: a `TH` whose words are in a `P` inside it had an empty
# `Name`, so every cell's header sentence named nothing.
# **`GetState` answers `au`, an array of 32-bit words** — decode it as 64-bit and every state comes
# back naming a different one, which looks like a plausible answer rather than an error (ADR 0338).
# It is where §12.7.5.2's toggling buttons arrive: `Toggled::True` becomes AT-SPI's `checked`.
# **`annotation-button-widget.pdf` is the witness for §14.8.4.7.2's controls, and it labels its own
# answers**: each of its nine `Form` elements sits beside a paragraph reading "Check box, checked",
# "Radio button, unselected" and so on, so the walk is checked against the document rather than
# against this program. `prefilled_f1040.pdf` is the same feature at scale.
# **The client may *ask for things* as well as read** (ADR 0425), which is the only
# way to check an action end to end: `org.a11y.atspi.Action.GetActions` names one action, `click`,
# on every node whose content is an annotation; `DoAction(0)` on it ticks the check box and
# `GetState` says so on the next read — the three answers on that document are ticked, unticked and
# refused-because-read-only, which is Table 227 obeyed out loud. `Component.ScrollTo` answers true
# and moves nothing where the element is already on the screen, which is the designed answer;
# `Text.SetCaretOffset` on the page node answers true. **The count of page nodes is itself a check**
# (ADR 0445): a document Table 29 arranges in a column publishes one `DocumentFrame` per page on
# the screen, each with its own `Component.GetExtents` — `doc/PDF20_AN001-BPC.pdf` states `/OneColumn`
# itself, so it needs no key press to show two, which matters because a bare `Xvfb` has no window
# manager and `xdotool key` reaches nothing without one. On ISO 32000-2's cover, `DoAction` on the two
# `Link` elements opens both URIs.
# **The recipe applies to all three windows** (ADR 0623) — `./target/quorra`,
# `./target/quorra-gtk` and `./target/quorra-qt` each publish §14.7's tree, so the same walk
# run three times is what says they agree. Two things a native host adds to the reading. **The
# desktop lists two applications per process**, both named for the binary: `accesskit_unix` embeds a
# root of its own beside the toolkit's, so a walker that took the first application it found would
# be reading GTK's widgets or Qt's and reporting them as this program's structure — find the one
# whose window holds a `DocumentFrame`. And **the viewer's `--trace=access` is the other half of
# the instrument**: it prints what was published, each request a client made and carried out, a
# request this host cannot place by name (trap 5), and which field a click gave a value to or was
# refused for.
# **A click on §12.7's two toggling kinds is carried out in all three windows** (ADR 0630).
# `annotation-button-widget.pdf` is the document to walk it on: nine nodes declaring `click`, of
# which six give a value and three are refused on Table 227 — the same six and the same three in
# `quorra`, `quorra-gtk` and `quorra-qt`. **Read `GetState` back after *each*
# `DoAction` rather than after all nine**: a batch measures the net of a walk in which a radio
# set's second click undoes its first, which is a different question. And on a native host the tree is not the whole answer — the control a person
# sees is a `GtkCheckButton` or a `QCheckBox` written back from `Query::Fields`, so photograph the
# window either side of the walk (trap 1: with that write-back removed the bus still says six of
# nine and the pixels do not move at all).
# **Orca is not installed on this machine**, so
# what a person on a desktop still has to do is run one and listen.
cd fuzz && cargo +nightly fuzz run fragment      -- -runs=50000   # Annex O's fragment identifier,
  # an untrusted input no document carries: it arrives with the request
cd fuzz && cargo +nightly fuzz run confined_wire -- -runs=4000000 -rss_limit_mb=1024
  # the confined viewer's four decoders (ADR 0223). A target whose input is not a document but a
  # *process*: `pdf-view-worker` runs hostile files behind seccomp and writes its answers to a host
  # that is not confined. **Seeded by `fuzz/seed_confined_wire.py`** (`fuzz/seeds.sh`'s arm builds
  # the release worker and names the documents) — a second implementation of the frame layer,
  # which spawns the worker, asks it every question the transport carries, and keeps every payload
  # either side wrote. Unseeded it never gets past a one-byte discriminant into an outline's tree
  # or a thumbnail's samples. The seeder reads `MAGIC` out of `protocol.rs` rather than copying it,
  # and refuses to run against a `query_kind` discriminant it has no entry for, naming it — so
  # whether it asks every question is the exit status of a run rather than a line here; the payload
  # *shapes* stay hand-written, which is what makes it a second implementation (ADR 0747).
  # **The length is four million because this target buys more coverage per second than any other
  # here**, not because it is "still climbing" — every target is, on a logarithmic curve; four
  # million is where the return per doubling halves, in minutes. ADR 0751 has the curve


cd fuzz && cargo +nightly fuzz run display_list  -- -max_total_time=600 -rss_limit_mb=4096
  # **A corpus of encoded lists goes stale when the encoding moves**, and nothing but its `INITED`
  # coverage says so: re-seed it with the recipe below whenever that figure falls far under what a
  # few fresh seeds reach (ADR 1423).
  # ADR 0607's *other* payload, and another target whose input is a process rather than a
  # document: a window on the confinement receives display lists, so the unconfined host parses a
  # whole page of geometry that the confined side chose. Four shared tables, a clip table whose
  # entries name each other, a nested command tree, four shading geometries and a soft mask holding
  # commands of its own — ADR 0626. Beyond "nothing panics" it asserts three things, so that
  # deleting a check in the decoder fails this target: every identifier a decoded list holds points
  # at something, every decoded image's samples fill its stated dimensions, and **anything this
  # decoder accepts this encoder can write, reading back the same list**. That last one is what
  # catches the two halves of a codec drifting.
  # **Seeded by `viewer-confined`'s `examples/list_over_the_wire --seeds`** (`fuzz/seeds.sh`'s
  # arm), an example rather than a Python script because producing a display list means running
  # the interpreter. It writes one seed per page under `--seed-max`, 256 KiB by default for the
  # reason `doc/todo/02` records of `page`: unbounded, almost all of the corpus is a few scanned
  # documents' pixels, which state nothing about this format and are paid for in every merge.
  # Unseeded the target reaches an empty list and little else, since a table count is eight bytes
cd fuzz && cargo +nightly fuzz run cms          -- -runs=50000   # §12.8.3.3's signature value:
  # `pdf_signature::der`'s X.690 reader and `pdf_signature::cms`'s RFC 5652 SignedData, the tree's only
  # ASN.1, and the reader every signed document goes through before `x509` sees a certificate.
  # **Seeded by `fuzz/seed_cms.py`** from every corpus on this disk (`fuzz/seeds.sh`'s arm;
  # `fuzz/seed_der.py` is the X.690 walk it shares with `seed_x509.py` and `seed_revocation.py`).
  # The population it is entitled to is what `grep -alr /ByteRange corpus-cache doc/corpora
  # doc/pdf.js/test/pdfs | wc -l` prints; the script's summary line says how many arrived by each
  # route and `tools/fuzz.sh --list` how many the corpus holds (ADRs 0751, 0754).
  # The three routes, because a PDF holds a CMS object in three unrelated places: §12.8.3.3.1's
  # signature value in `/Contents`, kept as the file's own bytes so that a producer's
  # indefinite-length BER survives — the shape a from-scratch input never forms; the RFC 3161
  # timestamp tokens a CAdES signature carries *inside* itself as `SignerInfo` attributes
  # (§12.8.3.4.3), which no scan of the file can see because the file states them in hexadecimal
  # inside another CMS object; and §12.8.4.4's Table 262 `/TS`, "[a] stream containing the
  # DER-encoded timestamp", found by RFC 5652's opening bytes in the file and in its inflated
  # streams. There is **no route out of this tree's own fixtures**, unlike `seed_x509.py`'s third:
  # `cms.rs`'s `fixtures` module *builds* its signature values in Rust at test time, so the shapes
  # it constructs for §12.8.3's formats reach no corpus, and what the corpus has of them is what the
  # documents have (ADR 0215)
cd fuzz && cargo +nightly fuzz run timestamp_token -- -runs=1000000   # RFC 3161's token read whole,
  # through the CMS object and from the `TSTInfo`'s own bytes; every slice read is a part of the
  # input. Seeded by `cms`'s recipe (review 2366, Z03; ADR 7777).
cd fuzz && cargo +nightly fuzz run signed_document -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # A signed document's readers under `Limits::DEFAULT`: every signature and usage rights
  # signature's coverage, integrity, authenticity, token and ESS bindings, the locks, the
  # permissions and §12.8.4.3's store, and the comparison of each signed revision with the file
  # (ADR 9535). Seeded by `fuzz/seeds.sh` with the signed documents, the signature tests' fixtures
  # and a `/Templates` tree that names itself (review 2366, Z03; ADR 7777).
cd fuzz && cargo +nightly fuzz run what_changed -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # Where a signed file was changed: the signed version of each signature against the file whether
  # or not the signature holds, and page one against itself, which may differ nowhere, and against
  # page two, each drawn as well as read (ADR 11398). Seeded with the documents `pdf-difference`'s tests change (ADR 11394).
cd fuzz && cargo +nightly fuzz run difference_wire -- -max_total_time=600 -rss_limit_mb=4096
  # What crosses between a window and the process that compares: both questions, the survey and a
  # page's places, and a report made of any two answers (ADR 11437). Seeded by `fuzz/seeds.sh`.
cd fuzz && cargo +nightly fuzz run edits -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # What a person does to an open document: its form submitted as an FDF and an XFDF, page one's
  # annotations deleted with their threads and moved, and the save reopened. Seeded with one
  # document of each structure, set of markup and form entries and set of annotation subtypes, and
  # by `fuzz/seed_self_containing.py` with values, geometry, threads and names that hold or repeat
  # themselves (review 3170, C12 to C15; ADRs 9536, 9538, 9539).
cd fuzz && cargo +nightly fuzz run revocation   -- -runs=1000000  # §12.8.4's revocation material:
  # `pdf_signature::revocation`'s two readers, RFC 5280 section 5.1's `CertificateList` and RFC 6960
  # section 4.2.1's `OCSPResponse`, both of which arrive as streams out of a stranger's file
  # (§12.8.4.3, Table 261). ADR 1067 committed to this target with the code.
  # **Seeded by `fuzz/seed_revocation.py`**, `seed_x509.py`'s sibling, from every corpus on this
  # disk (`fuzz/seeds.sh`'s arm), and **`doc/pdf.js` gives nothing**: no document in that submodule
  # carries a `/DSS` — `pdf-signature`'s `every_corpus_document_is_asked_whether_it_carries_a_
  # security_store` says so — so a run seeded from it alone seeds zero, which is what this recipe
  # would have looked like working. The population is in the crawl, and `pdf-signature`'s
  # `examples/signature_algorithm_census` prints how many documents hold one.
  # The two routes, because §12.8.4.2 puts the material in two places and says which comes first:
  # a document's own `/CRLs` and `/OCSPs` streams, and §12.8.3.3.2's `adbe-revocationInfoArchival`
  # attribute inside a signature value, which no scan of the file can see because the file states
  # it in hexadecimal inside a CMS object.
  # **The recogniser was calibrated against `openssl` rather than against itself** (trap 13):
  # `openssl crl -inform DER` and `openssl ocsp -respin` classify what it wrote, which is evidence
  # about the reading and never the definition of it (`CLAUDE.md` principle 5)
cd fuzz && cargo +nightly fuzz run enveloped    -- -runs=1000000  # §7.6.5's recipient lists:
  # `pdf_pki::enveloped` parses RFC 5652's `EnvelopedData` and opens it under a fixed RSA and a fixed
  # P-256 test key, so RSA decryption, the padding check, key agreement and AES-CBC all see hostile
  # input (ADRs 2801, 2821)
cd fuzz && cargo +nightly fuzz run rsa_private_key -- -runs=1000000  # RFC 8017's private key in
  # both encodings, and section 7.2.2's decryption under whatever key the input reads as (ADR 2801)
cd fuzz && cargo +nightly fuzz run ec_private_key -- -runs=1000000  # RFC 5915's private key in
  # all three encodings, and SEC 1's Diffie-Hellman primitive under whatever key the input reads as (ADR 2821)
cd fuzz && cargo +nightly fuzz run key_unwrap   -- -runs=1000000  # RFC 3394's AES key unwrap under
  # keys of all three widths cut from the input (ADR 2821)
cd fuzz && cargo +nightly fuzz run xfa_barcode  -- -runs=1000000  # every symbology `xfa-barcode`
  # builds, Code 39, Data Matrix and PDF417, under data and options cut from the input (ADR 2900)
cd fuzz && cargo +nightly fuzz run xfa_bmp      -- -runs=1000000  # the BMP decoder an XFA image of
  # type image/bmp reaches, every header, depth and offset under a bound of pixels (ADR 8637)
cd fuzz && cargo +nightly fuzz run xfa_tiff     -- -runs=1000000  # the TIFF decoder an XFA image of
  # type image/tiff reaches, every directory, compression and strip under a bound of pixels (ADR 8813)
cd fuzz && cargo +nightly fuzz run xfa_gif      -- -runs=1000000  # the GIF decoder an XFA image of
  # type image/gif reaches, every block, LZW stream and disposal under a bound of pixels (ADR 8814)
cd fuzz && cargo +nightly fuzz run xps_read     -- -runs=1000000  # RFC 0017's XPS read-back under
  # small limits: a package's ZIP, XML and PNG parts, and every list it returns consistent (ADR 4447)
cd fuzz && cargo +nightly fuzz run xfa_merge    -- -runs=1000000  # XFA 3.3's merge of a whole XDP's
  # template and data, `occur` multiplying under the node budget (ADR 3917)
cd fuzz && cargo +nightly fuzz run xfa_layout   -- -runs=1000000  # XFA 3.3's positioned layout of
  # the first page of that merge, under the layout's node budget and in work linear in the page
  # (`xfa_form::layout`, review 2489-Z01)
cd fuzz && cargo +nightly fuzz run xfa_resource -- -runs=1000000  # §K.2's array form of an XFA
  # resource, its config and localeSet, a save's validations under the template's pictures and the
  # datasets splice, which must parse again (review 2318-X09)
cd fuzz && cargo +nightly fuzz run xfa_picture  -- -runs=1000000  # XFA 3.3's picture clauses for
  # output, under a localeSet's patterns, one answer per input inside the step budget (review 2318-X09)
cd fuzz && cargo +nightly fuzz run x509         -- -runs=1000000  # the signer's certificate and
  # the verifications that run on the key inside it: `pdf_signature::x509` walks RFC 5280's
  # structure and `pdf_signature::pkcs1`, `pss` and `dsa` run the tree's only loops whose trip
  # counts come out of numbers in the file; its `ecdsa` and `eddsa` arms assert the same thing on
  # every signature shape a certificate's curve admits, including BSI TR-03111's plain `r ‖ s`. The
  # property that matters is the last one — the target
  # verifies against a digest *it* chose, so `Ok(true)` would be a defect in the comparison rather
  # than a lucky input.
  # **Seeded by `fuzz/seed_x509.py`** from every certificate this tree holds (`fuzz/seeds.sh`'s
  # arm). The population it is entitled to is what `grep -alr /ByteRange corpus-cache doc/corpora
  # doc/pdf.js/test/pdfs | wc -l` prints — a negative claim about a corpus carries its population
  # inside it whether or not it says so (`doc/habits/measuring.md`), as true of a seeding recipe as
  # of a ledger row (ADR 0751). The summary line says how many certificates arrived by each route
  # and `tools/fuzz.sh --list` how many the corpus holds (ADR 0747).
  # The three routes, because a certificate reaches a PDF in three unrelated ways: §12.8.3.3.1's
  # CMS object, walked structurally, which is the second implementation ADR 0229 wanted;
  # §12.8.4.3's `/DSS` `/Certs` and Table 255's `/Cert`, which a document states as objects of its
  # own and which are found by RFC 5280 section 4.1's opening bytes in the file and in its inflated
  # streams; and the hexadecimal in `crates/pdf-signature/src/{x509,dsa,pss,ecdsa,eddsa}.rs`'s
  # `fixtures` modules. **That third route is what makes a clone's corpus complete**: the DSA
  # certificate is the only input that reaches `dsa::verify`, and the P-384, P-521,
  # brainpoolP256r1 and Ed25519 ones are the only inputs that reach the curve arms. The module
  # documentation has the `openssl req -new -x509` invocations that made them, and any certificate
  # at all is a legal input.
  # **RFC 5280 section 5.1's `CertificateList` is the near miss to know about**: a revocation list has
  # this same three-member shape, satisfies that RFC's section 4.1.1.2 rule that the two algorithm identifiers
  # agree, and sits in `/CRLs` immediately beside `/Certs` — so the second route reads as far as
  # `Validity`, where a certificate states two `Time`s and a revocation list one.
cd fuzz && cargo +nightly fuzz run jpx_write    -- -max_total_time=600 -rss_limit_mb=2048 -timeout=30
  # The lossless JPEG 2000 writer a redaction writes a cleared deep image back with (ADR 2470): four
  # head bytes choose the grid, the space and the opacity channel, a byte a channel its depth, and
  # the rest are samples; every input is written and read back by `pdf-sandbox`'s decoder exactly.
cd fuzz && cargo +nightly fuzz run ccitt        -- -max_total_time=600 -timeout=20  # §7.4.6's fax
  # decoder of this tree's own (ADR 1349): six head bytes choose Table 11's parameters, the rest is
  # coded data. Seeded from the fax streams of the corpus (ADR 1423).
cd fuzz && cargo +nightly fuzz run shaping      -- -max_total_time=600 -max_len=16384  # UAX #9 and
  # the Unicode Standard's cursive joining over a field value, §12.7.4.3 (ADRs 1413, 1414, 1417).
  # Seed it with `python3 fuzz/seed_shaping.py fuzz/corpus/shaping` — the UCD's bidirectional cases
  # and generated Arabic words; `-max_len` is raised because joining and rule L1 are walks over the
  # whole text, and a quadratic one shows only on a long value.
  # It reaches `Label` and the joining and bidirectional halves; `fold`, `decompose` and
  # `mark_class` are table lookups over the code points, which only the find bar calls with a
  # page's text, so the `find` target below is where they meet untrusted input (ADR 1495).
cd fuzz && cargo +nightly fuzz run jbig2        -- -max_total_time=600 -rss_limit_mb=2048 -timeout=30
cd fuzz && cargo +nightly fuzz run jpx          -- -max_total_time=600 -rss_limit_mb=2048 -timeout=30
  # §7.4.7's and §7.4.9's filters as the confined worker runs them — the codecs are `hayro-jbig2`
  # and `hayro-jpeg2000`, the framing, the prefix retry and the sample budget are `pdf-sandbox`'s —
  # reached through `Isolation::InProcess`, which calls the worker's own functions; `jpx` also reads
  # the same bytes with `pdf_model::jpeg2000`'s header reader. `-timeout=30` is the worker's own
  # request deadline, so a slow unit under it is a decode the viewer would have waited for and one
  # over it is one the worker would have been killed for. Seed both with `fuzz/seeds.sh`, which
  # frames the codestreams of the documents naming either filter the way each target reads them
  # and keeps the smallest of each shape `fuzz/seed_codecs.py` states (ADR 1571). libFuzzer stops at its first
  # timeout, and `hayro-jbig2` has inputs past the deadline (ADR 1424's third section), so a run
  # meant to go on past one adds `-fork=1 -ignore_timeouts=1` and reads what it leaves behind.
  # **A timeout is classed by its processor time and its stack, never by the run that left it**: a
  # fork child under siblings' builds is timed on the wall clock (ADR 1717), so each input is re-run
  # alone under `ulimit -t` past the deadline, and its stack is read at libFuzzer's first alarm with
  # `gdb` as its parent (`handle SIGALRM stop`) — `ptrace_scope` is 1 here, so attaching to a
  # running process is refused. ADR 1746 has the two commands and the classes they found.
cd fuzz && cargo +nightly fuzz run xfdf         -- -max_total_time=600  # ISO 19444-1's XFDF and the
  # import it feeds, §12.7.6.4 (ADR 1297). Seeded from `crates/pdf-model/tests/xfdf/` by `fuzz/seeds.sh`.
cd fuzz && cargo +nightly fuzz run aform        -- -max_total_time=1200 -rss_limit_mb=2048 -timeout=20
  # a field's `/JS` read as one `AF*` call and run at each of Table 199's four triggers over a value
  # and a keystroke (ADRs 1578, 1579, 1597): `Call::parse`'s grammar, the `AF*` functions, and
  # the `util` pictures and masks they are written with. A call parses back the same, and a
  # keystroke example the call offers is one it commits. Seeded by `fuzz/seed_aform.py` with every
  # function under every argument shape and the malformed ones — an unterminated string, a number
  # of four hundred digits, quotes nested in quotes, ten thousand arguments, the 64 KiB bound.
cd fuzz && cargo +nightly fuzz run script       -- -max_total_time=1200 -rss_limit_mb=2048 -timeout=20 -max_len=8192
  # a document's script run in a realm at one of §12.6.3's sites, as `pdf-script-worker` runs it
  # (RFC 0008 section 6.7, ADRs 1590, 1609): Boa's parser and interpreter, the bridge's members and
  # refusals, the `AF*` library through the bridge, and the budgets. A run returns within eight
  # times the worker's deadline, one that did not finish changed nothing, and the outcome crosses
  # the wire as it is. Table 200's five sites are among them, the document as a whole is told
  # (an information dictionary, two groups), and a question is answered or answered by nobody
  # (ADRs 1626, 1627). Bracket nesting past 256 is not run; the realm's own bounds stop a script
  # below that. Seeded by `fuzz/seed_script.py` with every site, each member carried and refused,
  # every budget at its number and one past it, chains deep without brackets, and a script at the
  # `-max_len` above. An input's fourth part, after a third NUL, is the keys a host tells the view
  # state and a rich text field's `/RV`, and the realm's first page has words and its second none,
  # so ADR 1762's members — the keys, the rich pair, the word pair — are reached (ADR 1776).
  # **A run's escape is the time its thread spent on a processor**, not the wall
  # clock's: at nice 19 under siblings' builds a seed at the element budget waited past the bound and
  # stopped `seeds.sh check script` as "not judged" (ADR 1717). **An out-of-memory stop is read for
  # its script before it is believed**: the target runs the engine in this process, and growth
  # through an operator — `s += s` in a loop the mutator made endless — is the class ADR 1590 names
  # as the confined worker's to bound, by its address-space ceiling, which `pdf-script-worker`'s
  # `growth_past_the_ceiling_ends_the_worker_and_is_named` holds; a campaign runs past it with
  # `-ignore_ooms=1`, and only an allocation no operator explains is a finding (ADR 1746).
cd fuzz && cargo +nightly fuzz run script_wire  -- -max_total_time=1200 -rss_limit_mb=2048
  # the script worker's wire from both sides (ADR 1609): the run a host sends and the reply a
  # confined worker sends back to a host that is not. What decodes once decodes again to the same,
  # and re-encodes to the same. Seeded by `pdf-script-worker`'s `examples/wire_seeds`, every site
  # and every ending through the real encoders, and a script at the wire's 1 MiB bound.
  # **A `wire::VERSION` bump turns every seed on disk into a version refusal**: the first byte no
  # longer matches, so the disk corpus's `INITED` falls far under fresh seeds' and `seeds.sh check
  # script_wire` says STALE. `wire_seeds` names its files by what they carry, so a re-seed after
  # the bump overwrites the old seeds rather than adding beside them (ADR 1694).
cd fuzz && cargo +nightly fuzz run media_sound -- -max_total_time=600   # the media worker's
  # entry point and wire (ADR 3297): a request decoded and §13.3's samples decoded from it as the
  # confined worker does, and a reply as the unconfined host reads it. The decoder answers exactly
  # the samples the request's bytes hold, and what the worker encodes the host reads back the same.
  # Seeded by `fuzz/seed_media_sound.py`, every encoding and width §13.3 names.
cd fuzz && cargo +nightly fuzz run sandbox_response -- -max_total_time=600 -rss_limit_mb=2048
  # the parent's reading of the image worker's reply (review 2307, S12): `pdf_sandbox`'s response
  # header and payload parsers, reached through `in_process::decode_response`, which runs the
  # parent's own `parse_response_header`, `parse_response` and, for a bulk in the shared region,
  # `region_length` and `parse_response_with`. `jbig2` and `jpx` call `decode_here` and skip the
  # wire. Every length an answer states is recomputed from its bytes, and a worker's sentence holds
  # no control character. Seeded by `fuzz/seed_sandbox_response.py`, one answer of each kind inline
  # and in the region. The worker's own encoder is compiled for tests alone on Linux, so the round
  # trip is `protocol`'s unit tests'.
cd fuzz && cargo +nightly fuzz run media_wire -- -max_total_time=600 -rss_limit_mb=2048
  # the media worker's movie and video wire (review 2307, S12): `decode_box_request`, `decode_boxed`,
  # `decode_movie_request`, `decode_track`, `decode_units`, `decode_pcm`, `decode_video_track`,
  # `decode_video_run`, `decode_picture` and `decode_run_end`, the first byte choosing one, with the
  # file's length and the track's picture size from the next two. What decodes re-encodes to its own
  # bytes, and lies inside the bounds the decoder documents. `media_sound` reaches the sample and
  # layout half of the module. Seeded by `fuzz/seed_media_wire.py`, one message of each layout.
cd fuzz && cargo +nightly fuzz run transport_frame -- -max_total_time=300 -rss_limit_mb=1024
  # `confined_transport::frame::parse_header` and a walk over frames read from the input (review
  # 2307, S12): a header is accepted exactly when its length is within `MAX_MESSAGE`, and the
  # walk counts every byte once. **`Host::next_header`'s interleaving of resource requests, notices
  # and answers is not reached**: it is bound to a live child process and its pipes, and the stream
  # layer above the header is `confined_stream`'s. Seeded by `fuzz/seed_transport_frame.py`, runs
  # of frames at and past each bound, because seven of a length's eight bytes must be zero.
cd fuzz && cargo +nightly fuzz run sound_wire -- -max_total_time=300 -rss_limit_mb=2048
  # the sound helper's two pipes (review 2307, S12): `quorra_sound::wire::read_order` and
  # `read_reply` over the input read as orders and as replies. What is read re-encodes to the bytes
  # it came from, a run of samples stays within `MAX_SAMPLES` and a text within `MAX_TEXT`. A
  # `SAMPLES` count reserves up to 64 MiB before a sample is read, which is why the memory limit.
  # Seeded by `fuzz/seed_sound_wire.py`.
cd fuzz && cargo +nightly fuzz run font_request -- -max_total_time=300 -rss_limit_mb=1024
  # the font port's description as the unconfined broker decodes it (review 2307, S12):
  # `pdf_font::provider::decode_styled_request` and `decode_identity`. A weight in Table 120's
  # `1..=1000`, a width in `1..=9`, as many characters as the bytes carry, and a description that
  # re-encodes to the same. `open_a_face` is not called: past the decoder it reads this machine's
  # files. Seeded by `fuzz/seed_font_request.py`.
cd fuzz && cargo +nightly fuzz run script_request -- -max_total_time=600 -rss_limit_mb=2048
  # `pdf_script::wire`'s request, outcome, question, answer and finished run, decoded straight from
  # the input (review 2307, S12) where `script_wire` reaches the first three only behind the
  # worker's frame and never `decode_answer` or `decode_resumed`. What decodes re-encodes to what
  # decodes the same. Seeded by `fuzz/seed_script_request.py`: the encodings `wire_seeds` writes
  # taken out of their frames (so the arm builds that example), and answers and finished runs built
  # there. **A `pdf_script::wire::VERSION` bump** is read by the seeder from the source.
cd fuzz && cargo +nightly fuzz run confined_stream -- -max_total_time=600   # a stream's framing
  # from both sides (ADR 3501): the host's `Reception` over any run of frames a worker sends, and the
  # worker's reading of a host's open request and control frames. No grant passes the window or the
  # frames left, the host writes only once every item it granted has arrived, and no item is handed
  # on past the credit, the frames budget or the bytes budget; with a ring (the window byte's top
  # bit, ADR 3513), no grant past its slots and no slot item but `q mod slots`, within a slot.
  # Seeded by `fuzz/seed_confined_stream.py`, runs that keep the contract.
cd fuzz && cargo +nightly fuzz run media_aac -- -max_total_time=600 -max_len=262144   # an MP4
  # clip end to end in the worker (ADRs 3381, 3382): its boxes placed, its movie read, its AAC
  # decoded by `rusty_aac`'s scalar build in runs, every reply read back by the host's checks.
  # Seeded by `fuzz/seeds.sh`: `seed_media_mp4.py`'s built files, and with `PDF_MEDIA_MP4_STREAMS`
  # set, `seed_media_aac.py`'s copies of ISO/IEC 14496-26's streams, which are never committed.
cd fuzz && cargo +nightly fuzz run media_mp4 -- -max_total_time=600   # the media worker's MP4
  # reader (ADR 3369): an MP4 file's sound track found by ISO/IEC 14496-12's boxes, every access
  # unit inside the file, at most `MAX_ACCESS_UNITS` of them and a bounded decoder configuration.
  # Seeded by `fuzz/seed_media_mp4.py`, one built file per table form.
cd fuzz && cargo +nightly fuzz run media_h264 -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # the media worker's H.264 path (ADR 3526): an MP4 file's video track (`avc1`, `avcC`) read and
  # its samples decoded by `rusty_h264-decoder`'s scalar build, or the input as an Annex B stream;
  # every unit inside the file, bounded parameter sets, every picture at most `MAX_PICTURE_PIXELS`
  # and its planes its size's. Seeded by `fuzz/seeds.sh` with `PDF_MEDIA_H264_STREAMS` set: the
  # first 64 KiB of each of ITU-T H.264.1's streams, fetched by `tools/fetch-h264-conformance.sh`.
cd fuzz && cargo +nightly fuzz run fetched_import -- -max_total_time=1200 -rss_limit_mb=2048 -timeout=20
  # a server's answer as a host hands it over, `Command::Respond` into `interact::read_import` (ADR
  # 1527): Annex O's `fdf` fetched, or §12.7.6.2's submission answered, against a form with a field
  # tree, a check box, a choice and a template, in front or behind. Every answer is said, and said
  # about the document it names. Seeded by `fuzz/seed_fetched_import.py` under eight routes each.
cd fuzz && cargo +nightly fuzz run open         -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # The reader's own open: `viewer_core::Viewer` handed the fuzzed file, then the page labels (each
  # equal to `PageLabels::read`'s), the outline, the name trees' attachments, the articles, the
  # collection, the properties and the signatures. Seeded by `fuzz/seeds.sh` with one document of
  # each structure and set of entries read beyond page one (review 2366, Z04; ADR 7778).
cd fuzz && cargo +nightly fuzz run linearize    -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # Annex F both ways: `linearize::state` on the input, and `serialize_linearized`'s file opened
  # again and found linearised with `/L` its length and `/N` the plan's pages (ADRs 1293, 1309).
  # Seeded by `fuzz/seeds.sh` with the smallest document of each file structure and order of page
  # count, `serialize`'s recipe with Annex F's plan beside it (ADR 1571).
cd fuzz && cargo +nightly fuzz run archive      -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # ISO 19005's validator: `pdf_archive::check` at all six targets and the survey of constructs
  # past ISO 32000-1, over a document opened under `Limits::DEFAULT` (review 2366, Z08; ADR 5773).
  # Seeded by `fuzz/seeds.sh` with `document`'s recipe over the population and `doc/veraPDF-corpus`.
  # Slow per input, as `page` is: one execution is six reports, each a content walk of the file.
cd fuzz && cargo +nightly fuzz run assembly     -- -max_total_time=600 -rss_limit_mb=4096 -timeout=60
  # The assembly suite: `pdf_transform::apply` with split (a range, each page, at the outline),
  # merge, the page edits, optimise (plain and Annex F), redaction and four §7.5.6 updates, over a
  # document opened under `Limits::DEFAULT` (review 2366, Z08). Each verb terminates without a panic,
  # and every file it reports writing re-opens with a catalog. Seeded by `fuzz/seeds.sh` with
  # `document`'s recipe: the smallest document of each file structure, and the hostile files.
cd fuzz && cargo +nightly fuzz run font_draw    -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # A document's own font program loaded as each of Table 124's keys and drawn at every one-byte
  # code (review 2492, U16; ADR 9131): the load and every outline return, the outlines kept stay
  # within `MAX_OUTLINE_BYTES`. The first byte selects the key. Seeded by `fuzz/seeds.sh` with the
  # programs `sfnt`, `cff_write` and `type1_write` seed, each behind the byte that selects its key.
cd fuzz && cargo +nightly fuzz run embed        -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §9.9.1's `/FontFile2` program, §9.9.2's subset and the `CFF ` subsetter's charstring walk, over a
  # face the machine offers (ADRs 1425, 1438, 1449): a re-embedded subset renumbers nothing, the
  # kept glyphs are dense from `.notdef`, a subset carries the six-letter tag. Seeded by
  # `fuzz/seeds.sh` with the faces under `/usr/share/fonts`, which is the population on this disk.
cd fuzz && cargo +nightly fuzz run cff_write    -- -max_total_time=600 -rss_limit_mb=3072 -timeout=30
  # The writer that grows a simple font's bare CFF program by glyphs for its codes on `.notdef`
  # (ADR 2578): the glyphs follow the program's own in order, the answer is a function of the bytes,
  # and the program written is one the writer extends again. Every program also goes through the
  # advance writer, `with_advances`, under the DICT operand rule (ADR 2610): the reader reads every
  # advance asked for, and every other glyph's as it was. Seeded by `fuzz/seeds.sh` through
  # `fuzz/seed_streams.py` with every embedded `/Type1C` program, one of each header and length.
cd fuzz && cargo +nightly fuzz run cff_conformance -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10
  # The reader that holds a bare CFF program to Technical Note #5176's layout (ADR 7173): the
  # verdict is a function of the bytes, at most `MOST_DEPARTURES` listed and the rest counted, and
  # every departure located inside the program. Seeded by `fuzz/seeds.sh` with `cff_write`'s
  # recipe, whose three request bytes this target skips.
cd fuzz && cargo +nightly fuzz run type1_conformance -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10
  # The reader that holds a Type 1 program to the Adobe Type 1 Font Format's structure (ADR 7237):
  # the verdict is a function of the bytes, at most `MOST_DEPARTURES` listed and the rest counted,
  # and every departure located inside the program. Seeded by `fuzz/seeds.sh` with `type1_write`'s
  # recipe, whose two request bytes this target reads as the division it judges.
cd fuzz && cargo +nightly fuzz run filters     -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §7.4's general-purpose filters, the decoders of every stream's bytes (review 2307, S13):
  # `FlateDecode`, `LZWDecode` under both `/EarlyChange` values, `ASCIIHexDecode`, `ASCII85Decode`
  # and `RunLengthDecode`, whole and through the resumable `Pump`, under a budget of a mebibyte
  # in place of the product's gibibyte, and §7.4.4.4's predictors over what they decoded. No decode
  # passes the budget, a predictor adds no byte, and where both routes reach the filter's end they
  # emit the same bytes. Seeded by `fuzz/seeds.sh` through `fuzz/seed_decoders.py`, each filter's
  # encoding of five payloads under six predictor parameter sets.
cd fuzz && cargo +nightly fuzz run icc         -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §8.6.5.5's `ICCBased` stream read as ICC.1:2022 (review 2307, S13): the tag table, curves,
  # matrices and look-up tables a profile states, then a colour converted through each intent. The
  # reading is a function of the bytes, a profile is parsed only where the identification reader
  # reads one, and a converted colour is finite and in range. Seeded by `fuzz/seeds.sh` with the
  # profiles under `data/icc`, behind the five bytes that choose the intent and the colour.
cd fuzz && cargo +nightly fuzz run type1_program -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # `pdf_font::type1::Program`, the reader that serves a glyph's outline and advance from an
  # embedded Type 1 program (§9.9; review 2307, S13): parsing is a function of the bytes, the units
  # per em are positive where stated, and each of the first sixteen glyphs is drawn and measured
  # or refused. Seeded by `fuzz/seeds.sh` with `type1_write`'s recipe, whose two request bytes
  # this target skips.
cd fuzz && cargo +nightly fuzz run font_collection -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # The extraction of one face from a TrueType Collection (review 2307, S13), by index, by name and
  # as the first face: an answer is a standalone program and never a `ttcf` collection, the named
  # route agrees with the choice of that name, and the answer is a function of the bytes. Seeded by
  # `fuzz/seeds.sh` through `fuzz/seed_decoders.py` with the fonts under `/usr/share/fonts`, each
  # wrapped as a collection's one face where it is not one.
cd fuzz && cargo +nightly fuzz run iso_8601    -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10
  # The reader of ISO 8601's date and time representations behind the PDF/A validator's date
  # findings (review 2307, S13): the reading is a function of the text and an admitted form prints
  # as a bounded notation. Seeded by `fuzz/seeds.sh` through `fuzz/seed_decoders.py` with every
  # representation the draft's clause 4 admits and the near misses it refuses by name.
cd fuzz && cargo +nightly fuzz run geospatial_wkt -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10
  # ISO 19162's Well Known Text, a coordinate system dictionary's `/WKT` (§12.10.2; review 2307,
  # S13): the tree is a function of the string and a system is read only from a string that parses.
  # Seeded by `fuzz/seeds.sh` through `fuzz/seed_decoders.py` with geographic and projected systems
  # in the older and the 2019 keywords, and strings that nest, truncate or mismatch their
  # delimiters.
cd fuzz && cargo +nightly fuzz run sfnt_conformance -- -max_total_time=600 -rss_limit_mb=2048 -timeout=10
  # The reader that holds a TrueType or OpenType program to the sfnt format (ADR 7429): the verdict
  # is a function of the bytes, at most `MOST_DEPARTURES` listed and the rest counted, every
  # departure located inside the program, and a judgement past its budget saying so. Seeded by
  # `fuzz/seeds.sh` with `sfnt`'s recipe, every embedded sfnt program as it stands.
cd fuzz && cargo +nightly fuzz run type1_write  -- -max_total_time=600 -rss_limit_mb=3072 -timeout=30
  # The writer that grows a simple font's Type 1 program by glyphs for its codes on `.notdef` (ADRs
  # 2620, 2650): the `eexec` section decrypted and written again with `.notdef`'s charstring under
  # each new name, the glyphs after the program's own in order, the lengths dividing what was
  # written, the header copied but for a carriage return after `eexec` written as a line feed, the
  # answer a function of the bytes, and the program written one the writer extends again. Seeded by
  # `fuzz/seeds.sh` through `fuzz/seed_streams.py` with every embedded program stating `/Length2`,
  # one of each opening and length.
cd fuzz && cargo +nightly fuzz run policy_document -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §12.8.3.4.4's stored signature policy document under TR 102 272's and TS 119 172-3's ASN.1 and
  # TS 119 172-2's XML (ADR 2604): the one reader that accepts a document is the one `Syntax::of`
  # names, and the findings judged from it are a function of the bytes; an XML policy's components
  # canonicalised by Canonical XML 1.0 in both forms (ADR 2644) give one form each time, and that
  # form canonicalised again is itself. Seeded by `fuzz/seeds.sh` through
  # `fuzz/seed_policy_document.py`, one document per rule kind, per syntax and per inclusive method.
cd fuzz && cargo +nightly fuzz run trusted_list -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # ETSI TS 119 612's trusted list and TS 119 615 clause 4.3's search over it (ADR 2834): the reading
  # a function of the bytes, and every tuple the search returns a service of the list searched with
  # its status at the instant one of that service's own. Seeded by `fuzz/seeds.sh` with one list per
  # territory class naming `x509_fixtures.rs`'s certificate.
cd fuzz && cargo +nightly fuzz run saml -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # SAML 2.0 core's assertion and section 5.4's signature profile over it (ADR 2922): the reading
  # and the verification a function of the bytes, an assertion whose signature is invalid handing
  # on no attribute, and the attribute and value bounds held. Seeded by `fuzz/seeds.sh` with an
  # unsigned assertion and one carrying a signature with no key.
cd fuzz && cargo +nightly fuzz run qc_statement -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # ETSI EN 319 412-5's QC statements off a signer's certificate (ADR 2853): the reading a function
  # of the bytes, bounded by `MAX_ENTRIES`, and every clause 4.2.4 country two letters. Seeded by
  # `fuzz/seeds.sh` with the extension value `qc_statement/tests.rs` writes and one with countries.
cd fuzz && cargo +nightly fuzz run jpeg_bands   -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §7.4.8's frames cut into bands at their restart intervals (ADR 1433) and at an entropy pass's
  # rows (ADR 1481), each against the whole frame's decoder through `pdf_model::image::
  # banded_decodes`, below the production floor (ADR 1495). Differential: a byte a band moves, or a
  # band decoded where the whole decoder refuses, is a finding. Seeded with the smallest
  # `DCTDecode` stream of 64 KiB or less of each frame shape — marker, precision, components and
  # their sampling, restart interval, `DNL` — out of documents of 4 MiB or less, and the two
  # modules' fixtures; `fuzz/seed_streams.py` says why each bound is the one it is (ADR 1559).
  # The fork the manifest pins carries the DC multiply's patch (ADR 1730), and a campaign on it
  # stopped nowhere, at `bitstream.rs` line 400 or elsewhere (ADR 1746): a crash is a finding
  # wherever it is. **A fork-mode run reads its whole corpus before its first mutation**, and the
  # disk corpus here is the largest any target has (`tools/state.sh fuzz` counts it), so a campaign
  # either states the time it fuzzed beside the time it ran, or starts from an earlier campaign's
  # finds and fresh seeds in scratch, which merge to the coverage the disk corpus gives (ADR 1746).
cd fuzz && cargo +nightly fuzz run find         -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # the find bar's match over a page's readback through `viewer_core::find_in_text`: §9.10.2's
  # presentation forms folded, canonical decompositions and marks a needle may leave off (ADRs
  # 1465, 1477) — the one caller of `pdf_font::shaping`'s `fold`, `decompose` and `mark_class` with
  # untrusted text. A literal occurrence of a lowercase needle is always found. Seeded by
  # `fuzz/seed_find.py` from the UCD's bidirectional lines and the cases the matcher was built for.
cd fuzz && cargo +nightly fuzz run meet         -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # §10.7.4's intersection of fills inside one pixel as the device computes it (ADR 1467), through
  # `raster_gpu::intersection`, against an exact piecewise integration in the target (ADR 1495).
  # Seeded by `fuzz/seed_meet.py` with the meet's own test shapes on a sixteenth-pixel grid.
cd fuzz && cargo +nightly fuzz run vfs_write    -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20
  # RFC 0003 section 5.2's six write verbs over a document in memory through the in-process
  # worker: every commit begins with the file it replaces (§7.5.6), a deleted page is one page,
  # and a replaced page is one commit leaving the copied document's pages in its place.
  # Seeded by `fuzz/seed_vfs_write.py` from the pdf.js documents under 32 KiB.
cd fuzz && cargo +nightly fuzz run formcalc     -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20 -max_len=4096
  # XFA 3.3 chapter 25's `FormCalc` lexed, parsed and evaluated over a small form under a budget
  # (ADR 2482): the budgets hold, a run is a function of its input, and a script that does not
  # parse assigns nothing. Seeded by `fuzz/seed_formcalc.py` from the chapter's example shapes.
cd fuzz && cargo +nightly fuzz run formcalc_cascade -- -max_total_time=600 -rss_limit_mb=2048 -timeout=20 -max_len=4096
  # A hybrid form's `FormCalc` calculations activated in XFA 3.3 page 379's order and cascaded by
  # dependency under the activation's limits (ADR 2506): it ends, a limit drops the edits, the
  # count of scripts and the report hold their bounds, and an activation is a function of its form.
  # Seeded by `fuzz/seed_formcalc_cascade.py` with chains, cycles, fan-outs and refusals.
# **A campaign runs the targets without the sanitiser, under the lock and `tools/bounded.sh`.** The
# crates a fuzz target reaches forbid `unsafe`, so what AddressSanitizer adds over Rust's own checks
# is a dependency's unsafe code, and what it costs is the shadow memory that `tools/bounded.sh`'s
# `RLIMIT_DATA` refuses (trap 221). `-s none` keeps libFuzzer's coverage and overflow
# checks, runs faster, and fits the bound; the sanitised build stays the one to reach
# for when a dependency's crash needs its stack. Give each run a scratch corpus as its *first*
# directory and the seeded one second, so that what the run finds is written to the scratch one
# and a worktree's linked `fuzz/corpus` is read rather than grown (ADR 1423):
#   tools/bounded.sh --lock --round <session> --tree 6 -- \
#     bash -c 'cd fuzz && cargo +nightly fuzz build -O -s none'
#   tools/bounded.sh --lock --long --round <session> --data 4 --tree 4 -- \
#     <target dir>/x86_64-unknown-linux-gnu/release/<target> <scratch>/<target> fuzz/corpus/<target> \
#     -max_total_time=600 -rss_limit_mb=2048 -timeout=20 -jobs=1 -artifact_prefix=<scratch>/<target>-
# A target whose own line above states a larger ceiling runs under that one — `page`'s 4096 MB,
# which `ContentStreamCycleType3insideType3.pdf` among its seeds needs — and `jbig2` runs past
# `hayro-jbig2`'s known timeouts with its line's `-fork=1 -ignore_timeouts=1`. Read `INITED` for
# the disk's corpus and for fresh seeds before spending the run: a corpus far below what fresh
# seeds reach is a corpus to regenerate (ADRs 1423, 1495). A campaign meant to last an hour runs
# `-fork=1 -ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1` with `TMPDIR` in scratch, so one
# stop does not end it; a fork parent prints no `INITED` and its `cov` is not an in-process run's,
# so the figure after is a `-runs=0` pass over the disk corpus with the finds beside it. **A campaign
# declares `--long`**, `jbig2`, `jpx` and `page` among them, and so does the pass after it: a long run
# holds the second lane and never the first, so a second campaign queues behind the first and every
# sibling's walk keeps the first lane, and a clock run waiting behind it stops no walk (ADR 1756).
# Several targets fit one `--long` hold side by side under its 6 GiB, which is how a fuzz round runs
# more than one at once — `script`, `script_wire` and `jpeg_bands` at `-rss_limit_mb=1024` beside
# `page` at 3072, ADR 1776 has the peak — and a fork parent's load counts against its
# `-max_total_time`.
# `tools/state.sh fuzz` prints what the disk holds of every target: its seeds, and the crashes,
# timeouts and memory refusals sitting in `fuzz/artifacts/`.
```

**Sections of `tools/state.sh` a round runs by name**, each seconds long and each but `remedies` in
`quick`, with
the argument in the comment above its function:

```sh
tools/state.sh navigation   # the four navigational documents against --bin pointers, overtaken
                            # and unread: their absent pointers, and each note's confirmed-unread claim
tools/state.sh departures   # every `departed` row's deciding ADR and what has cited it since
                            # (ADR 1166); run it before touching such a row
tools/state.sh cited        # each clause a source cites against its row's `code` list (ADR 1274)
tools/state.sh traps        # the trap index's rows, the group files' lengths, and which traps
                            # doc/history/ cites — the ten most cited, and how many carry 80 %
tools/state.sh remedies     # doc/todo/66's two halves: remedy sites not built, profiles that
                            # still say `does not carry out yet`
tools/state.sh instruments  # the examples this catalogue does not name
tools/state.sh main-checkout # what the main checkout holds that a merge does not carry — read
                            # only; doc/environment.md's *After a merge* is the commands (ADR 1440)
tools/state.sh oracle-held  # the oracle's held pages per verdict and group, from its constants and
                            # without the walk, and the next page's candidates (ADR 1512)
tools/state.sh binaries     # the main checkout's target/, the commit `install` built it from, and
                            # whether every file is still the one installed (ADR 1511)
cargo run -p conformance --bin unread   # the whole list navigation filters
cargo run -p conformance --bin pointers # every path pointer, by rung; an owner's
                            # uncommitted answer is its own rung, not an absent pointer
```

**`tools/batch.sh commit <message-file>`** is the merge's, not a round's: it stages a batch's whole
population by name, counts it, and commits, so a refused `git add` cannot let a partial commit
through (ADR 1313). A round commits nothing. **`tools/batch.sh install`** is the merge's too, run
after the fast-forward: it builds what a person runs from the commit `main` names and installs it
into the main checkout's `target/`, the commit and each file's SHA-256 beside it in
`target/installed-from` (ADR 1511). A round installs nothing there.

**Two measurements that are not gates, and each says why in its own header.**

```sh
# What it would cost to check this project's citations against the PDF instead of `doc/md/`.
# `doc/todo/48`'s step 5 and `doc/todo/63`'s success condition, with a number instead of a
# fear: it asks `tools/conformance`'s own two questions, in its own population and with its own
# comparison, of both substrates and prints where they disagree, in under a minute. Its output is
# counts, sites and clause numbers and no sentence of the standard, which is why the numbers may be
# written down (ADR 0187, ADR 9342); `--residue <file>` writes the standard's text, outside the tree.
cargo run --profile gates -p pdf-retrieve --example substitution_cost

# Which of this tree's quotations land on text Errata Collection 3 struck out. Not a gate for
# ADR 0252's reason — the checker must keep comparing against a conversion this project did
# not make. Seconds over `doc/*.pdf`. `doc/todo/01`'s twelfth sweep.
cargo run --profile gates -p spec-errata -- check doc/*.pdf
```

**Incomplete pages are compared and printed by the oracle but cannot fail it** — a page we
already say we cannot draw is expected to differ. **The denominator moves in both directions on
purpose**: it grows when reports stop firing and shrinks when a silence ends. A report must never be reached for as a way of making a
contradiction go away (trap 5).

Two classification counts are deliberately throwaway — scratch diagnostics do not belong in a
tree held to `clippy::pedantic`. **Whether a page's fonts are embedded** walks each `/Font`
resource and its `/DescendantFonts` for `/FontFile`, `/FontFile2`, `/FontFile3`. **The annotation
subtype breakdown** comes free from the corpus gate's own output:
`grep -o 'Annotation { detail: "[^"]*"' | sort | uniq -c`.

**Read the oracle's printed hit rate rather than its clock.** A first run on a fresh build
directory renders every reference and remembers it; a warm run answers from that cache, and its
`reference renders: … from the cache, … produced (…% hit rate)` line says how much. A hit rate that
falls on an unchanged corpus is a fact outside this tree — a reference renderer upgraded on this
machine makes every cached render a new key — and moves no verdict. A warm run's time is ours
rather than the subprocesses': every tracked first page rasterised, and §11.4.7 drawing a
four-component page twice (ADR 0262), is the half the three corpus gates share, and **if the clock
ever becomes the constraint, that is where to look and not at the subprocesses.** `PDFREF_CACHE=off`
asks the three renderers again — how "the cache changes no verdict" is
re-checked; `PDFVIEWER_ORACLE_ONLY=a,b` compares only matching pages and refuses to check
the ratchets, saying so. **`PDFREF_GS_CMYK_PROFILE=<file>` points `ghostscript` at another press**,
which is trap 9's shared-data removal made runnable: it is `-sDefaultCMYKProfile=` and nothing
else, it costs a full `gs` re-render because the cache keys on the invocation, and it is never set
by a gate. ADR 0773 has what it measured and the two controls a null result needs. `PDFVIEWER_CORPUS_TRACE=1` names each document as it starts, which is how
a hang is identified from a killed run.

**Two re-runs of the bound the oracle judges a text page by**, one differing fraction doing two
jobs — forming a consensus and flooring our own bound through `widened_to` — which ADR 0243
measured, ADR 0771 declined to split, ADR 0776 showed to be one knob, and ADR 0773 read the vector
row of. Both are walks, so both go behind the lock. The spread of the fixed bounds against the
references' own, and the substitution table beside it — one command, both tables:

```sh
PDFVIEWER_ORACLE_SPREAD=1 cargo test --profile gates -p pdf-model --test oracle -- \
    --ignored --nocapture the_fixed_bounds_against_the_references_own_spread
```

And the shared-profile removal: `doc/todo/02` §2's oracle line run three times, once under each of
these, because the cache keys on the invocation and re-renders `ghostscript` rather than answering
from the baseline's renders. The third is the control and must reproduce the baseline byte for
byte; the second is the null removal ADR 0773 needed a control for, since a CGATS copy is the same
press as the profile it replaces:

```sh
PDFREF_GS_CMYK_PROFILE=/usr/share/ghostscript/iccprofiles/ps_cmyk.icc        # a different press
PDFREF_GS_CMYK_PROFILE=<a CGATS copy>                                        # the same press: a null
PDFREF_GS_CMYK_PROFILE=/usr/share/ghostscript/iccprofiles/default_cmyk.icc   # the control
```

Cargo prints one line about `proc-macro-error2` being rejected by a future compiler. It arrives
through `iai-callgrind`, a dev-dependency reaching no shipped binary, and `deny.toml` records the
exception. Nothing to chase.

**`doc/pdf.js` is a submodule** (Apache-2.0, at the commit `git -C doc/pdf.js describe --tags`
names) holding the test PDFs (`ls doc/pdf.js/test/pdfs/*.pdf | wc -l`). Optional to
clone — every test using it reports being skipped
CI must have it. **The time budget reports; it cannot enforce**: a Rust thread cannot be
cancelled, so a document that never returns hangs the suite rather than failing it.

## Which features a scope resolves, and what the shipped binary carries

Cargo unifies features across whatever is in the build, so **the resolved feature set is a property
of the invocation** and not of the tree. Three scopes matter here and they are genuinely different
invocations: the census's `-p viewer-core --test accessibility_census`, `--workspace`, and
`--release --bin quorra`. The question a round asks is whether the gate is measuring the
program a user gets.

It is answerable exactly, in about a minute, and the answer decays — so what is written down is the
command:

```sh
cargo +nightly test  --profile gates -p viewer-core --test accessibility_census \
                     --unit-graph -Z unstable-options > subset.json
cargo +nightly test  --workspace --profile gates  --unit-graph -Z unstable-options > workspace.json
cargo +nightly build --release --bin quorra   --unit-graph -Z unstable-options > shipped.json
```

Each unit in that JSON carries `pkg_id`, `mode`, `target.kind` and `features`. Take the transitive
closure of the root you care about — the unit whose `target.name` is `accessibility_census` and
`kind` is `["test"]`, or `quorra`/`["bin"]` — and compare `(package, mode, kind) → features`
between two files. Comparing the *whole* file instead is noise: the workspace graph contains
hundreds of crates the subset never builds, and `resolver = "3"` keeps a build-dependency's
features separate from a normal one's, so the same package legitimately appears twice.

**What it said when ADR 0557 §3 ran it**: the shipped binary differs from the
whole-workspace build in `either` and `serde` alone, both additive; the census's subset differs in
ten crates, every one of which was traced to its consumer and changes no value the program
computes. **That is a claim about today's dependency set** — a crate gaining a behaviour-changing
feature would falsify it, which is why the commands are here and the conclusion is in the ADR.

`--unit-graph` is nightly-only, which is why this is a method rather than a gate. The gate that
does exist for the neighbouring failure — a gate measuring a build whose *binaries* are incomplete
— is `tools/conformance/tests/sandbox_gates.rs`, and it is trap 16's.

**The examples no paragraph above names, one line each** — a census, a cost, a probe a later round
re-runs. Each is the example's own usage line and the first sentence of its own header, which says
what it measures; the header is the rest of the argument, and the ADR or ledger note that used the
number is where the number is. One that walks a corpus is a heavy walk and runs behind the lock
`doc/todo/02` names. Grouped by package, in the order `tools/state.sh instruments` walks them.

```sh
cargo run -p pdf-archive --example frontier
  # What the structural audit covers, at both of its granularities, and where it stops.
cargo run --release -p pdf-archive --example survey_cost -- FILE.pdf
  # What one survey of a document costs, and what a full report costs on top of it.
cargo run --release -p pdf-archive --example unreferenced -- doc/veraPDF-corpus
  # What ISO 19005's unreferenced-named-resource exemption reaches, and what nothing reaches.
cargo run --release -p pdf-font --example partial_to_unicode_census -- doc/pdf.js doc/corpora
  # How many substituted composite fonts state a `/ToUnicode` that omits codes their character
  # collection names.
cargo run --release -p pdf-font --example to_unicode_kind_census -- doc/pdf.js doc/corpora
  # How many font dictionaries state a `/ToUnicode` that is not the stream the clause requires.
cargo run --release -p pdf-font --example type1_encoding_census -- doc doc/pdf.js
  # How many bare Type 1 programs claim to encode codes their own `/Encoding` array never names.
cargo run --release -p pdf-model --example anisotropic_band_census -- doc/pdf.js/test/pdfs/*.pdf
  # How wide the sub-pixel substitution's band actually becomes, when the placement is anisotropic.
cargo run --release -p pdf-model --example annotation_group_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.2's `/IRT` and `/RT`, counted: how many annotations belong to a group, and how many of
  # them state a group attribute of their own.
cargo run --release -p pdf-model --example annotation_state_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.3's `/State` and `/StateModel`, counted: how many annotations a reviewer has ruled on.
cargo run --release -p pdf-model --example appearance_transparency_census
  # §12.5.5's transparency sentences, counted: what an annotation's appearance says about the group
  # it is composited as, and what the annotation says about how that group meets the page.
cargo run --release -p pdf-model --example attribute_owner_census -- doc/pdf.js/test/pdfs/*.pdf
  # §14.8.5.3's ranking, measured: how often two owners state one attribute, and who owns them.
cargo run --release -p pdf-model --example black_generation_census -- doc/pdf.js/test/pdfs/*.pdf
  # How many documents state §10.4.2.4's black generation or undercolour removal, and how many state
  # a *function* rather than naming the device's own.
cargo run --release -p pdf-model --example black_point_census
  # How many corpus pages state a Cal space's `/BlackPoint`, and how many state a real one.
cargo run --release -p pdf-model --example border_overhang_census
  # §12.5.4's "completely inside the annotation rectangle", measured in pixels rather than read.
cargo run --release -p pdf-model --example border_precedence_census
  # §12.5.4's borders, counted where this tree actually constructs one.
cargo run --release -p pdf-model --example callgrind_pages -- 20
  # Interprets a *run of distinct pages*, for deterministic instruction counting.
cargo run --release -p pdf-model --example cloudy_border_census
  # Table 169's cloudy border effect, counted where it is stated and where it is constructed.
cargo run -p pdf-model --example coincident_edge_probe
  # Which composition multiplies a rectangle's edge coverage by itself, and which does not.
cargo run --release -p pdf-model --example colour_key_mask_census -- <file.pdf>…
  # How many documents state §8.9.6.4's colour key `/Mask`, and how many of those are filtered.
cargo run -p pdf-model --example compare_rasters -- <left.png> <right.png>
  # Prints the oracle's own four measurements between two PNGs on disk.
cargo run --release -p pdf-model --example crop_box_census -- doc/pdf.js/test/pdfs/*.pdf
  # How many documents draw where ISO 32000-2 §14.11.2.1 says nothing shall be shown.
cargo run --release -p pdf-model --example damaged_dictionary_consumers -- <dir-or-file>...
  # Which of a file's damaged dictionaries something in the document *names*, and under what key.
cargo run --release -p pdf-model --example damaged_stream_census -- <dir-or-file>...
  # How many documents hold a stream that decodes only as far as its damage, and where.
cargo run --release -p pdf-model --example delegated_census -- doc/pdf.js/test/pdfs/*.pdf
  # How much of a page §6.3.2.2's instruction takes off it, over the corpus.
cargo run --release -p pdf-model --example display_list_digest -- doc/pdf.js/test/pdfs/*.pdf
  # A digest of every corpus document's first page, for proving a change drew nothing differently.
cargo run --release -p pdf-model --example element_bounds_census -- doc/pdf.js/test/pdfs/*.pdf
  # Table 379's `/BBox`, and the structure elements that reach an assistive technology with no place
  # at all.
cargo run --release -p pdf-model --example empty_font_program_census -- doc/pdf.js/test/pdfs/*.pdf
  # How many embedded font programs decode to no bytes at all, and what each one is.
cargo run --release -p pdf-model --example encryption_census -- doc/pdf.js/test/pdfs/*.pdf
  # ISO 32000-2 §7.6's populations, counted rather than remembered.
cargo run --release -p pdf-model --example file_attachment_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.15's `/FS`, counted against §7.7.4's `/EmbeddedFiles` tree.
cargo run --release -p pdf-model --example filter_census
  # How many corpus documents carry each sandboxed image codec, and how large each codestream is.
cargo run --release -p pdf-model --example fixed_print_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.22's watermark annotations, and how many of them state Table 193's `/FixedPrint`.
cargo run --release -p pdf-model --example font_cache_budget -- 100
  # What each font-cache budget gives up, over a run of pages.
cargo run --release -p pdf-model --example font_flags_census
  # How a corpus writes a font descriptor's `/Flags`, against what ISO 32000-2 §9.8.2 states of it.
cargo run --release -p pdf-model --example form_depth_cost -- [KIND] [DEPTH_A DEPTH_B]
  # What one nested form `XObject` costs in stack, measured rather than assumed.
cargo run --release -p pdf-model --example free_text_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.6's annotations as the corpus states them, and what Table 167 says about editing one.
cargo run --release -p pdf-model --example glyph_class_census
  # What a corpus writes in ISO 32000-2 §9.8.3.3's `/FD`, and which of it could change a page.
cargo run --release -p pdf-model --example group_space_census -- doc/pdf.js/test/pdfs/*.pdf
  # Which space a *painted* group actually composites in — §11.4.7's page group and §11.6.6's
  # inheritance, rather than whatever `/CS` a group dictionary happens to carry.
cargo run --release -p pdf-model --example image_prefix_census -- doc/pdf.js/test/pdfs
  # What `Document::image_stream` decodes, and how often one page asks it for the same bytes.
cargo run --release -p pdf-model --example image_region_census -- doc/pdf.js/test/pdfs/*.pdf
  # How much of an image a magnified view actually shows, and how much was decoded to show it.
cargo run --release -p pdf-model --example indexed_all_census -- <file.pdf>…
  # How the corpus states §8.6.6.3's `Indexed` spaces and §8.6.6.4's `/All` colourant.
cargo run --release -p pdf-model --example jpx_dump -- doc/pdf.js/test/pdfs/issue5475.pdf /tmp/jpx
  # Writes one document's `/JPXDecode` codestreams out as files, for work outside this tree.
cargo run --release -p pdf-model --example jpx_colour_census -- --list <paths.txt>
  # Which colour specifications a set of documents' `JPXDecode` images state, per T.801 method and
  # enumeration, and how many of them §7.4.9 lets decide anything.
cargo run --release -p pdf-model --example kidless_node_census -- <file.pdf>…
  # How many documents state a page tree node with no `/Kids`, and what is beside it.
cargo run --release -p pdf-model --example list_continuation_census -- \
    $(find doc/pdf.js/test/pdfs -maxdepth 1 -name '*.pdf') $(find -L doc/corpora corpus-cache -name '*.pdf') doc/*.pdf
  # Table 382's `/ContinuedList` and `/ContinuedFrom`: how many lists say they continue another.
cargo run --release -p pdf-model --example long_mitre_census
  # How often a document asks for a mitre a rasteriser's own join code will not draw.
cargo run --release -p pdf-model --example markup_text_census -- doc/pdf.js/test/pdfs/*.pdf
  # What a markup annotation offers §12.5.6.14's popup window to display.
cargo run --release -p pdf-model --example mcid_stream_census -- \
    $(find doc/pdf.js/test/pdfs -maxdepth 1 -name '*.pdf') $(find -L doc/corpora -name '*.pdf') doc/*.pdf
  # How many pages number two content streams' marked-content sequences from zero, and collide.
cargo run --release -p pdf-model --example media_box_census -- <file.pdf>…
  # How many pages state no usable `/MediaBox` anywhere in their ancestry.
tools/audio-in-use.sh [<out-dir>]
  # The sound path in use (ADR 3441, RFC 0015 section 9.1): a window's player, the confined media
  # worker and the sound helper playing onto a stand-in device read frame by frame — first frame,
  # pause, resume, stop, the media clock against the device over 643 s, the worker's and the
  # helper's memory and processor time per format, and underruns. About fifteen minutes.
cargo run --release -p pdf-model --example mesh_census
  # How many corpus documents state a mesh shading, and how many of them state a `/Function`.
cargo run --release -p pdf-model --example mesh_triangle_census -- \
    doc/pdf.js/test/pdfs doc/corpora corpus-cache
  # How close a real mesh shading comes to the bound that stops one being read.
cargo run --release -p pdf-model --example name_dictionary_and_file_spec_census -- \
    doc/pdf.js/test/pdfs/*.pdf
  # Three entries two tables define and nothing in this tree consumed: `/Names /AP`, `/Thumb`,
  # `/EP`.
cargo run --release -p pdf-model --example nchannel_census -- @paths.txt
  # How many documents state an `NChannel` colour space, and how many of those name a spot
  # colourant.
cargo run --release -p pdf-model --example numeric_form_census -- <file.pdf>…
  # Which of ISO 32000-2 §7.3.3's numeric forms real documents actually write, and what they write
  # instead.
cargo run --release -p pdf-model --example object_metadata_census -- --pdfjs
  # §14.3.2's *object-level* metadata: a `/Metadata` stream on something other than the catalog.
cargo run --release -p pdf-model --example oc_usage_census -- doc/pdf.js/test/pdfs/*.pdf
  # Which of Table 100's usage categories the corpus actually asks for.
cargo run --release -p pdf-model --example open_annotation_census -- doc/pdf.js/test/pdfs/*.pdf
  # §12.5.6.4's `/Open`, counted against §12.5.6.14's.
cargo run -p pdf-model --example open_one -- <file.pdf> [scale] [out.png]
  # Opens, interprets and rasterises one document, for isolating a pathological file.
cargo run --release -p pdf-model --example operator_shape_census
  # Two negatives whose witness is a *shape in a content stream* rather than a name anywhere.
cargo run --release -p pdf-model --example own_ink > before.tsv
  # This backend's **own** ink on every tracked corpus first page, one line per document.
cargo run --release -p pdf-model --example pattern_state_census -- doc/pdf.js/test/pdfs/*.pdf
  # When a shading pattern's colours are resolved, and how many documents can tell the difference.
cargo run --release -p pdf-model --example point_rectangle_census -- <file.pdf>…
  # How many annotations state a `/Rect` covering no area, and what their subtype clause states.
cargo run --release -p pdf-model --example print_preference_census
  # §12.2's print half of Table 147, counted: which documents ask for something on paper.
cargo run --release -p pdf-model --example push_button_census -- doc/pdf.js/test/pdfs/*.pdf
  # Which of Table 192's push-button icon and caption entries the corpus actually states.
cargo run --release -p pdf-model --example raster_digest -- doc/pdf.js/test/pdfs/*.pdf
  # A digest of every corpus document's first page **as pixels**, for proving a change to a
  # rasteriser drew nothing differently.
cargo run --release -p pdf-model --example readback -- file.pdf [page]
  # What one page reads back as, which is §9.10.2's answer for every code it showed.
cargo run --release -p pdf-model --example rectangular_path_census -- <dir-or-file>...
  # How many fills state their region as *several* axis-aligned rectangles, and how many of those
  # put two of them in one device pixel.
cargo run --release -p pdf-model --example refused_action_census -- \
    doc/pdf.js/test/pdfs/*.pdf doc/corpora/*/**/*.pdf
  # Table 201's twenty action types, counted over every document this tree can reach, and what this
  # reader answers for each.
cargo run --release -p pdf-model --example refused_segment_census
  # How many real first pages state ISO 32000-2 §8.5.2.1's error, asked of the *interpreter*.
cargo run --profile gates -p pdf-model --example replace_cost -- <file.pdf> <page> [runs]
  # What re-placing §12.5.3's annotations would cost, against re-interpreting the page.
cargo run --profile gates -p pdf-model --example replacement_census -- <directory>…
  # Whether re-placing §12.5.3's annotations produces the page a whole interpretation does, over
  # every document of a corpus rather than over the eight pages a test can afford.
cargo run --release -p pdf-model --example required_entry_census -- doc/pdf.js/test/pdfs/*.pdf
  # Which of ISO 32000-2 §8.9.5.1 Table 87's *required* entries each image `XObject` states, and
  # which state one malformed — the census behind `crate::image`'s refusals.
cargo run --release -p pdf-model --example reset_form_census -- doc/pdf.js/test/pdfs/*.pdf
  # Which of Table 241's two spellings of `/Fields` the corpus's reset-form actions use.
cargo run --release -p pdf-model --example shading_grid_census -- \
    doc/pdf.js/test/pdfs/*.pdf doc/corpora/*/**/*.pdf doc/corpora-own/*.pdf
  # What share of a function-based shading's grid a magnified window actually shows.
cargo run --release -p pdf-model --example singular_transform_census -- <dir-or-file>...
  # How many documents paint under a matrix that has no inverse, and what it costs them.
cargo run --release -p pdf-model --example standing_count_census -- <dir-or-file>...
  # How many documents state a page count this reader cannot produce a page for, and why.
cargo run --release -p pdf-model --example structure_destination_census -- \
    doc/pdf.js/test/pdfs/*.pdf
  # The `/SD` entry, counted where the standard states it: on §12.6.4.2's go-to action, and on
  # §12.3.2.4's named destination.
cargo run --release -p pdf-model --example structure_tree_census -- <file.pdf>…
  # What §14.7's logical structure a corpus actually states, and where it is stated.
cargo run --release -p pdf-model --example sub_pixel_width_census -- <file.pdf> [page]
  # What a page's sub-pixel strokes are, and what their caps are worth in ink.
cargo run --release -p pdf-model --example substitute_stretch_census -- doc/pdf.js/test/pdfs/*.pdf
  # How far the corpus's substituted faces are from the widths their documents state.
cargo run --release -p pdf-model --example table_header_census -- doc/pdf.js/test/pdfs/*.pdf
  # §14.8.5.7's table attributes, counted over a corpus.
cargo run --release -p pdf-model --example tiling_type_census -- doc/pdf.js/test/pdfs/*.pdf
  # Table 74's `/TilingType`: which code a corpus asks for, and what the lattice does about it.
cargo run --profile gates -p pdf-model --example token_window_census -- doc
  # How large a window a content stream needs: the biggest single token, and the inline images.
cargo run --release -p pdf-model --example transfer_function_census -- doc/pdf.js/test/pdfs/*.pdf
  # How many documents state §10.5's transfer function, how many state a real one, and how many
  # paint a **shading** under it.
cargo run --release -p pdf-model --example type4_operator_census -- \
    doc/pdf.js/test/pdfs/*.pdf doc/corpora/*/**/*.pdf doc/corpora-own/*.pdf
  # Which of Table 42's operators the corpora's §7.10.5 programs actually reach, and what the
  # two defects ADR 0369 names cost where they were reached.
cargo run --release -p pdf-model --example type4_type_census -- \
    doc/pdf.js/test/pdfs/*.pdf doc/corpora/*/**/*.pdf doc/corpora-own/*.pdf
  # What a typed operand stack costs the files that exist, rather than in principle.
cargo run --release -p pdf-model --example uncovered_share -- <file.pdf> <page> <index> [scale]...
  # How much of what a page draws early still shines through what it draws later.
cargo run --release -p pdf-model --example unknown_subtype_census -- doc/pdf.js/test/pdfs
  # Annotations whose `/Subtype` is outside Table 171, and whether each states an appearance.
cargo run --profile gates -p pdf-model --example unnamed_code_census -- doc/pdf.js/test/pdfs/*.pdf
  # What the codes ISO 32000-2 §9.10.2 cannot name are made of, by which method could have named
  # them.
cargo run --release -p pdf-model --example unnamed_field_census -- <file.pdf>…
  # How many documents state a form field dictionary with no `/T`, and where in the tree it is.
cargo run --release -p pdf-model --example unreached_content_census -- \
    $(find doc/pdf.js/test/pdfs -maxdepth 1 -name '*.pdf') $(find -L doc/corpora -name '*.pdf') doc/*.pdf
  # How much of a tagged page's readback no structure element reaches — §14.8.2.2.2's artifact by
  # absence, measured before it is computed.
cargo run --profile gates -p pdf-model --example window_lexer_spike -- <pdf> 0 whole
  # Road D's sink, as an experiment: a `Lexer` fed from a fixed window instead of a `Vec`.
cargo run --release -p pdf-render --example area_bench -- [runs]
  # What [`pdf_render::Image::area_averaged`] costs, against the serial shape it replaced.
cargo run --release -p pdf-archive-convert --example separation_pixels
  # What choosing one definition of an ink over another does to the page, on the corpus witnesses.
cargo run --release -p pdf-vfs --example faces_on_the_port
  # What `doc/todo/59`'s resource port costs and what it buys, measured on the documents that named
  # it.
cargo run --profile gates -p pdf-vfs --example vfs_cost -- [DOCUMENT ...]
  # What a mount costs: a worker per generation, a question in each transport, and the peak.
cargo run --release -p render-raster --example atlas_squeeze -- [file.pdf] [page]
  # What a small glyph atlas does to a page of text, frame after frame.
cargo run --release -p render-raster --example clip_cost -- bug1844576 issue16473
  # What a page's clips cost each backend in ink — the instrument that says whether a clip is
  # *cutting* a mark or a backend is *losing* one at it.
cargo run --release -p render-raster --example coverage_lattice -- endchar issue15150
  # Where a backend's partial coverages *land* — the instrument that says whether a rasteriser
  # states an edge on a lattice or anywhere the geometry puts it.
cargo run --release -p render-raster --example device_under_confinement
  # What a graphics device does when the process holding it is confined.
cargo run --release -p render-raster --example edge_coverage_ladder
  # What each backend paints at the *edge* of a shape wider than a pixel — ISO 32000-2 §10.7.4.
cargo run --release -p render-raster --example encode_threads_across_the_seam -- \
    <file.pdf> [page] [scale] [1,2,4,…]
  # How many threads this host should let raster's geometry phase use, on *this* machine.
cargo run --release -p render-raster --example frame_race
  # The number `RENDER_LIBRARY.md` section 6.2 judges everything by: wall-clock `rasterize` time on
  # the dense page, all three backends, same display list, same target.
cargo run --release -p render-raster --example function_paint_census -- \
    doc/pdf.js/test/pdfs/*.pdf doc/corpora/*/**/*.pdf doc/corpora-own/*.pdf
  # How many of the type 1 shadings that exist a device will evaluate, and why not the rest.
cargo run --release -p render-raster --example image_phase
  # Whether each backend filters an image drawn at **exactly one device pixel per sample** — and
  # §10.7.4 says which answer is right: the centre of each device pixel is mapped back into source
  # space to decide its colour, and there is no averaging over the pixel area.
cargo run --release -p render-raster --example image_residual
  # `doc/QUORRA_FEEDBACK.md` section 46's residual reduction drawn without the page — and the
  # measurement that **excludes** it as the cause section 46 named.
cargo run --release -p render-raster --example lane_diff -- bug1743245 issue16500
  # One page through both of raster's coverage lanes, beside the CPU oracle.
cargo run --release -p render-raster --example mark_width
  # The instrument behind `doc/QUORRA_HAIRLINE_MARKS.md`: how many pixel rows a §10.7.4 mark
  # occupies, and how much ink it carries, per backend and per scale.
cargo run --release -p render-raster --example mitre_ladder
  # What each backend draws for a mitre at each ratio ISO 32000-2 §8.4.3.5 admits.
cargo run --release -p render-raster --example outline_stability -- \
    [file.pdf] [page] [scale] [atlas budget in bytes]
  # Are the resource identifiers this backend hands raster the same from one render of one display
  # list to the next?
cargo run --release -p render-raster --example quantum_diff
  # The measurement behind `tests/real_pages.rs`'s gates: the glyph-phase quantum's cost against the
  # CPU oracle on a real text page, per `RENDER_LIBRARY.md` section 4.5's "measured, never assumed".
cargo run --release -p render-raster --example rect_and_residue_census
  # Two facts about this corpus in one walk: how many of its fills are axis-aligned rectangles, and
  # what its clip chains cost the device.
cargo run --release -p render-raster --example sub_pixel_marks
  # What each backend does with a mark thinner than a pixel — the two numbers `doc/todo/11` called
  # *unmeasured*, and then the instrument that closed them.
cargo run --release -p render-raster --example viewport_refusal -- <file.pdf> [page] [scale] [w] [h]
  # Whether a page the 4× gate refuses is also refused by the *product*, whose target is a window.
cargo run --release -p viewer-confined --example confined_cancel -- [levels] [--finish] [--marks]
  # A hostile document, and a host taking its thread back — from **either** of the two places the
  # drawing can happen.
cargo run --release -p viewer-confined --example confined_page -- file.pdf [page] [out.png]
  # A page drawn in a confined process, with what each step of it cost.
cargo run --release -p viewer-confined --example confined_panels -- file.pdf [page]
  # A sidebar's worth of a document, read out of a process that cannot open a file.
cargo run --release -p viewer-confined --example confined_peak -- file.pdf [more.pdf …]
  # What a confined viewer's address space peaks at, against the ceiling it was given.
cargo run --release -p viewer-confined --example host_draw -- [--scale N] [--levels K] <file.pdf>…
  # What a page's marks cost the **host** that draws them, and whether anything predicts it.
cargo run --release -p viewer-confined --example list_against_raster -- [--scale N] <file.pdf>…
  # What a display list would cost to send, against what its raster costs.
cargo run --release -p viewer-core --example accessibility_cost -- \
    file.pdf [page] [repeats] [column]
  # What `Query::AccessibilityTree` costs, on the document whose size makes it a question.
cargo run --profile gates -p viewer-core --example find_cost -- \
    file.pdf needle [repeats] [split] [pages]
  # What a document-wide search costs, measured in `find_step` alone rather than in a host's loop.
cargo run --profile gates -p viewer-core --example zoom_cost -- <file.pdf> [ticks]
  # What one wheel notch costs the event thread, with and without §12.5.3's re-interpretation.
cargo run --release -p raster-gpu --example encode_threads [-- <adapter substring> [rounds] [thread counts, comma separated]]
  # What `encode: geometry` costs, and what more than one thread does to it.
cargo run --release -p raster-gpu --example function_compile [-- <adapter substring> [rounds]]
  # What a §7.10.5 program's generated shader costs to compile, by the program's length (ADR 0053).
cargo run --release -p raster-gpu --example function_paint
  # A feasibility spike: is a §7.10.5 function a paint the device should evaluate?
cargo run --release -p raster-gpu --example lane_placement
  # **Where each coverage lane puts a hairline, and what the sampled grid does to its ink.**.
cargo run --release -p raster-gpu --example outline_upload [-- <adapter substring> [rounds]]
  # What an outline upload costs, and where the GPU lane's conversion went (ADR 0075).
cargo run -p raster-gpu --example present_thread
  # **The proof of ADR 0056**: a page rendered on one thread while the window is presented from
  # another, and the pixels read back to show where the affine put them.
cargo run --release -p raster-gpu --example rect_lane
  # The caller's section 19 measurement: what does a `Rect` command save over a `Fill` of the same
  # four-edge outline?
cargo run --release -p raster-gpu --example residue_clip [-- <adapter substring> [rounds]]
  # What a page of curve-clipped marks costs to encode (ADR 0049).
cargo run --release -p raster-gpu --example retained [-- <adapter substring> [rounds]]
  # What an unchanged frame costs when it does not encode itself again (ADR 0048).
cargo run --release -p raster-gpu --example startup -- <adapter substring>
  # What bring-up costs, one step at a time — the brief section 7 measurement, attributable.
cargo run --release -p raster-gpu --example surface_measure
  # The two surface-tier numbers only a person at the real GPU can take.
DISPLAY=:77 cargo run -p raster-gpu --example window_smoke   # under Xvfb :77
  # The surface-path smoke test: a real window, real presents, and pixels a person (or `xwd`) can
  # look at.
```
