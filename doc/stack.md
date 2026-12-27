# The stack, and what is deliberately not in it

Moved out of `CLAUDE.md` so that the principles file holds only principles. The *rationale*
for most of these — why Rust, why not raw Vulkan, why CPU first, what the image codecs cost —
is `doc/PLAN.md` §1; `doc/crate-map.md` says which crate each choice lives in.

## Stack

| Area | Choice |
|---|---|
| Language | Rust |
| Rasterizer | Three, behind one `Rasterizer` trait over one display list: **quorra** (`render-raster`) is what the window presents with, page one included; **`render-cpu`** is the correctness oracle — its own winding-integral scan converter (ADR 1082), with `tiny-skia` beneath it for path and stroke geometry, the shaders and the blitter — and the fallback for a frame the device refuses; **Vello on wgpu** (`render-gpu`) is the comparison backend, held against the oracle and presenting nothing. ADR 1201 |
| Fonts | `skrifa` (+ Type1/Type3 handled in-tree) |
| Windowing | `winit` |
| Dialogs | `ashpd` (XDG desktop portal — native KDE dialogs, any toolkit) |
| Clipboard | `arboard`, **in `viewer-ui` only** — the two native hosts ask `gdk::Clipboard` and `QClipboard`, and the C ABI hands a caller the text (ADR 0519) |
| Audio output | `cpal` 0.18, no default features, **in the sound helper `quorra-sound` only** — a program of its own, which a window starts at the first sound and hands converted samples over a pipe (`quorra_sound::wire`), so that **no window links an audio library** (ADR 3317, superseding ADR 3301's load-time link; `doc/questions/Q972`). `quorra` plays §13.3's sounds through it (RFC 0015 section 5); the window's half is `quorra_sound::Helper` behind `viewer_host::sound::Sink` (`viewer_host::sound::helper::open`), started at the first sound and never at start. On Linux `cpal` is ALSA alone — `alsa` and `alsa-sys`, which links `libasound` at load time and has no switch to open it at first use instead: that link is why the device is a program and not a library, and `tests/no_audio_library.rs` in `viewer-ui`, `viewer-gtk` and `viewer-qt` reads `quorra`'s, `quorra-gtk`'s and `quorra-qt`'s dynamic sections to hold it there. A machine without `libasound.so.2` starts `quorra`, and its first sound is said not to have been played. **C outside the sandbox, admitted on the output side** because it is handed samples this program decoded in its confined media worker and parses nothing a document wrote (ADR 3297's justification under principle 3); a document's bytes reach only `pdf-media-worker`. Its `pulseaudio`, `pipewire` and `jack` features stay off: each is a second sound-server client where ALSA's plug-in already reaches the server. GTK and Qt take the same helper through the same `open` (ADR 3329, which sets RFC 0015's `QAudioSink` aside for ADR 3317's reason); the C ABI and WinUI are step 5. GTK's `MediaFile`, `GStreamer` and any system framework handed a document's media bytes stay refused (RFC 0009 section 3.6) |
| Accessibility | `AccessKit` (AT-SPI on Linux), the Linux adapter `accesskit_unix` in **`viewer-accessibility` only** (ADR 0214). It reaches the session bus through `zbus` 5, and with it `zvariant`, `zbus_names` and `zvariant_derive`, which RustSec marks unmaintained since `zbus` 6.0.0 took them in (RUSTSEC-2026-0370, 0371, 0372: informational, no vulnerability, no patched version); the tree's `accesskit_unix` 0.22.1 asks `zbus` 5, and so does the newest release, 0.24.2, so `deny.toml` ignores the three by identifier, with the cost and the revisit condition beside them — the first `accesskit_unix` on `zbus` 6, which `cargo deny` reports as `advisory-not-detected` (ADR 2038). `zbus` 5 itself carries RUSTSEC-2026-0724, a vulnerability with no patched 5.x: a peer of the same user can end the accessibility connection, and the ignore says what that costs (ADR 10670) |
| Parallelism | `rayon` |
| Deflate | `flate2` with `zlib-rs` backend (pure Rust, ~C speed, not `unsafe`-free): measured against `miniz_oxide`, which forbids `unsafe`, and kept as an accounted exception (ADR 4259) |
| Image codecs | `hayro-jbig2` and `hayro-jpeg2000` for §7.4.7 and §7.4.9 (ADR 0014), taken from the owner's fork `close2/hayro` (`quorra/t88-patches`, `doc/questions/A514`): upstream's 0.3.1 and 0.4.1 commit with three T.88 patches on `hayro-jbig2` and one on `hayro-jpeg2000`, its exact decode of a reversible component to 38 bits (`doc/patches/hayro-jpeg2000-exact-reversible-decode.patch`, offered upstream as LaurenzV/hayro#1970; ADRs 6165, 6581), and nothing else (ADR 2102), a git source so that the reference renderer's `simd` feature, which Cargo would unify into a crates.io copy, never reaches the worker's (ADR 1714); **`pdf-ccitt`, this tree's own**, for §7.4.6's Group 3 and Group 4 fax, because Table 11's `/DamagedRowsBeforeError` needs a decoder that says where a row broke — all three in `pdf-sandbox`'s confined worker. `hayro-ccitt`, from the same fork and commit, is in the lock only as `hayro-jbig2`'s MMR decoder and as `pdf-model`'s `ccitt_decoder_census`, evidence and never a decoder a page is drawn with (ADR 1349). **`zune-jpeg`** for §7.4.8's baseline and progressive JPEG, held by `pdf-sandbox` beside them and decoded in this process, because the worker's route, in bands on its threads and through a region (ADRs 4303, 4304, 4321), measured outside the turn's bands (ADRs 4323, 4504) and what `doc/questions/A1727` builds next is the decode written into the region and then a pool, taken from the owner's fork `close2/zune-image` at 0.5.15's own commit with the two patches `doc/patches/` holds and nothing else, until a release carries them; the reference renderer keeps crates.io's 0.5.15, a package of its own (ADRs 1589, 1730). **The one encoder is `mozjpeg-rs`** (the owner's choice, `doc/questions/A01`), `=0.9.2`, BSD-3-Clause, `default-features = false`: imazen's pure-Rust port of mozjpeg, `forbid(unsafe_code)` in its own source, no build script and no C — C mozjpeg is only its opt-in `mozjpeg-sys-config` feature, which nothing turns on. It brings seven packages (`archmage`, `archmage-macros`, `safe_unaligned_simd`, `wide`, `safe_arch`, `enough`, `winarm-cpufeatures`; `bytemuck` was here), five of which carry SIMD `unsafe`, so it is linked by `pdf-sandbox` alone and runs in the decoders' confined worker under their budgets; `cargo deny` takes it with no exception. It writes §7.4.8's baseline JPEG for `optimize --images` and `render --format jpeg` and for nothing unless a format is explicitly requested (ADRs 2138, 2139) |
| CJK pack | **A second download, not a dependency of any build**: five CID-keyed programs, one per Adobe character collection, about 27 MB, derived from Source Han Sans 2.005R (SIL OFL 1.1) by `tools/cjk-pack.py`, found beside `quorra-transform` or at `--cjk-pack`, never fetched by the program, and held to the SHA-256 digests `archive::fonts::pack` carries; the converter embeds a subset of one into a composite font of that collection the file does not embed (A569, ADRs 2302, 2303, `doc/cjk-pack.md`). **fontTools 4.66.1 is the first build-time dependency of a release and of no Cargo build**: CI's `cjk-pack` job fetches its wheel and the Source Han files by digest, builds the pack, holds it to those digests, and the snapshot publishes `quorra-cjk-pack-<n>.zip` with `SHA256SUMS` beside the binaries, one number per Source Han release or change of the output (A596, ADR 2386) |
| Latin-Greek-Cyrillic pack | **A download beside the CJK pack, not a dependency of any build**: Noto Serif in four styles and Noto Sans Mono in two, as bare CFF programs built from google/fonts' variable fonts by `tools/lgc-pack.py` under the same fontTools 4.66.1, found beside `quorra-transform` or at `--lgc-pack`, never fetched by the program, and held to the digests `archive::fonts::lgc_pack` carries; the converter embeds one into a serif or upright fixed-pitch simple font the file does not embed whose shown codes the shipped face cannot all draw. CI's `lgc-pack` job builds it by digest and the snapshot publishes `quorra-lgc-pack-<n>.zip` (ADRs 2630, 2934, `doc/lgc-pack.md`) |
| Spec model | Arlington PDF Model → generated validation layer |
| XML | `xmlparser`, a tokenizer only: the XFA template and datasets (`pdf-model`), FormCalc's XML (`pdf-formcalc`) and TS 119 172-2's signature policies, TS 119 612's trusted lists and a signer's SAML 2.0 assertions (`pdf-signature`, ADRs 2604, 2834, 2922, one bounded tree for all three in `xml.rs`) each build the small tree they need over it; the one XML canonicalisation is `pdf-signature`'s, for a policy's digest (ADR 2644), a trusted list's XML signature (ADR 2843) and an assertion's signature under SAML core section 5.4 (ADR 2922) |
| FUSE | `fuser`, pinned `=0.18.0`, default features — its pure-Rust `/dev/fuse` path, no libfuse and no C linkage (ADR 0861) |
| KIO | CMake, extra-cmake-modules, `Qt6::Core` and `KF6::KIOCore`, for `kio/` alone — **outside the cargo workspace**, no `Cargo.toml`, named by no manifest, so a machine with no KDE builds and tests the whole workspace unchanged and the one test that reaches it skips saying which package is missing (ADR 0869) |
| HTTP | `ureq` 3, blocking and without an async runtime, in **`viewer-host` only**, for §12.7.6.2's submission: `rustls` over `ring` for TLS and this machine's own trust store through `rustls-native-certs` — no OpenSSL, no `native-tls`, no bundled `webpki-roots`, each banned in `deny.toml`. `ring` is the one C and assembly package it brings, and it runs in the unconfined host under principle 3's one named exception — TLS for a transmission a person allowed, until a pure-Rust provider is stable — granted by the owner (`doc/questions/A130`) on the condition that the URL's host is checked before it reaches the TLS stack, which `viewer_host::submit::check_url` does (ADR 1327) |
| Printing over IPP | `ipp` 8 with only its `client` feature, in **`viewer-host` only**, for RFC 0009 section 2.7's submission (`doc/questions/A254`): its blocking client on the `ureq` above, so no async runtime, no `reqwest` and no second TLS stack come with it; it adds three packages to the lock, each pure Rust with no build script: `ipp` (MIT or Apache-2.0) reaches `bytes`, `http`, `num-traits`, `thiserror`, `base64` and `ureq`, all already in the lock, and writes no `unsafe` of its own; `enum-as-inner` 0.7 (MIT or Apache-2.0) and `enum-primitive-derive` 0.3 (MIT) are procedural macros on `syn`, `quote`, `proc-macro2`, `heck` and `num-traits`, already in the lock, that run at compile time only. `enum-as-inner` expands to `unsafe fn …_unchecked` accessors inside `ipp`, which `ipp` never calls. That is acceptable under principle 3 because `ipp` never sees a PDF's bytes as anything but an opaque payload: the spool is this program's own output, written by `viewer_host::spool`, and `ipp` only frames it for the socket in the unconfined host, as `ureq` frames a submission. Plain `ipp://` and `http://` only — `ipps://` is refused by name until a submission is checked the way `viewer_host::submit` checks one (ADR 3911). Constructed on the first job, never at launch |
| ECMAScript | **Boa** (`boa_engine` 0.22, `Unlicense OR MIT`, `default-features = false` and ECMA-262's Annex B), in **`pdf-script` only and only under its `engine` feature**, which no member turns on: RFC 0008 section 5.4's recommendation, accepted by the owner (`doc/questions/A193`). Pure Rust, so a specification bug's ceiling is a panic rather than type confusion; it is not `unsafe`-free — a garbage collector and a tagged value — and that `unsafe` is the dependency's, counted in ADR 1590. What it adds to the lock is `cargo tree -p pdf-script --features engine -e normal` beside the same without the feature; a build without the feature compiles and links none of it. What it is in a position to break: nothing a document without a field script touches, and the displayed value and `rc` of every field script it runs — never the file, which it never holds. Budgets in-process are Boa's loop, recursion and stack limits, a wall clock and a step count between slices, and a size check before the built-ins an argument can make large; what those cannot bound is the confined process's (ADRs 1590, 1591) |
| MP4 demuxing | **In-tree** (`pdf_media_worker::mp4`, ADR 3369): the boxes of ISO/IEC 14496-12 an audio track needs, read in the confined media worker behind `Profile::Media` and fuzzed as `media_mp4`. Of the crates audited, `mp4parse` and `symphonia-format-isomp4` fail `deny.toml` on MPL-2.0; `mp4` and `re_mp4` do not return the `AudioSpecificConfig`'s bytes; `shiguredo_mp4` and `mp4-atom` pass and are fuzzed, and are the crates to weigh first if the in-tree reader is found wrong on a conforming file. The subset is about 900 lines, and `pdf_model::media::container` already walks the same sample tables |
| Barcodes | **In-tree, from public sources** (`xfa-barcode`, ADRs 2877, 2900, 2901): a symbology is a table and a rule, so the encoder is written from the text that defines it and cites it — MIL-STD-1189A for Code 39, ISO/IEC 15438:2006 for PDF417 — and, where no held text prints it (Data Matrix, Code 39's check character and extended set), from `rxing`'s permissively licensed encoder under the owner's answer A857, each table naming its file. A reviewed crate (`rxing`, `datamatrix`) was weighed and not adopted as the encoder — the owner's bigint precedent prefers a reviewed crate where in-tree arithmetic would be the risk, and here the risk is the table, which a crate's tests do not check against any source this tree holds. **`rxing`** 0.9.4 (Apache-2.0, `default-features = false`, `oned`, `datamatrix`, `pdf417`, `decoders`, `encoding_rs`) is a **dev-dependency of `xfa-barcode` only**: the independent decoder every symbol is read back by, evidence of readability and never the definition. It takes `chrono` as a required dependency, which RustSec marks unmaintained (RUSTSEC-2026-0543: informational, no patched version); no feature drops it and no other pure-Rust decoder reads PDF417, so `deny.toml` ignores it by identifier, with the cost and the revisit condition beside it — an `rxing` release without `chrono` (ADR 3071) |

**Not used:** `rustybuzz`. PDF content streams carry already-positioned glyphs; shaping
them again would move glyphs away from where the document specifies. It may return later,
scoped strictly to text *we* generate (annotations, form fields with non-embedded fonts).
**And for that scope, `rustybuzz` is not its shape** (ADR 0348): it would bring `ttf-parser`, a
second sfnt stack beside `skrifa`/`read-fonts` — the same shape ADR 0229 declined a second hash
stack for. Text this program writes is shaped in `pdf_font::shaping` instead: **UAX #9's order by
`unicode-bidi`** (Servo's 0.3.18, `MIT OR Apache-2.0`, already in the lock under `stringprep` so it
adds no package; its one `unsafe` block reinterprets a byte slice as its `repr(transparent)` level
type whatever the input, and it is run against every line of the UCD's `BidiCharacterTest.txt`
rather than trusted; ADR 1413; `xfa-form` reorders an XFA form's lines, rich and plain, with the same
crate, ADRs 8293 and 8317) and **the Unicode Standard's cursive joining over the
UCD's own tables**, reaching each form as a presentation-form code point (ADR 1414; an XFA form's generated page
shapes its runs the same way, ADR 8318). The glyph
source is a face on the machine covering the shaped value, since no compiled-in face has an Arabic
glyph; executing a face's `GSUB` through `read-fonts` is priced there and not built.

**Unicode character properties for internationalised identifiers: ICU4X's `icu_properties`**
(2.3, `Unicode-3.0`, with `compiled_data` and no default features), in **`pdf-signature` only**
(ADR 3161). ITU-T X.520's `dnsNameMatch` and `jidMatch` compare names whose validity RFC 5892 and
RFC 8264 define as algorithms over Unicode properties — joining type, script, Bidi class, canonical
combining class, Hangul syllable type, default-ignorable, noncharacter, white space, join control and
`Changes_When_NFKC_Casefolded` — that `unicode-properties` and `unicode-normalization` do not carry,
and typing those tables here would be a copy of the UCD to keep current by hand. It adds no package:
it and everything under it are already in the lock under `boa_parser`, and its data is compiled-in
`static` tables, so nothing is parsed at startup. **Its `unsafe` is counted, not trusted** (`grep -rw
unsafe` over each package's `src`): none in `icu_properties` or its data, 16 lines in
`icu_collections`, 20 in `icu_provider`, 248 in `zerovec`. What a document's text reaches is a `char`,
a scalar value Rust has already checked, looked up in a code-point trie whose two unchecked reads
(`CodePointTrie::get32_assuming_fast_index`) rely on index and data lengths checked when the trie was
built — from this crate's own compiled-in data, which no document can change. That is the same
exposure `unicode-normalization`'s five `unsafe` lines already have on the same strings, and less
than the hand-written alternative would put at risk of going stale. `idna` was not taken: it applies UTS #46's
compatibility mapping, which is not RFC 5891's protocol, and a PRECIS crate was not surveyed;
Punycode and the two derived properties are a few hundred lines written from the RFCs and tested
on their own examples.

**AAC: `rusty_aac` =2.1.1, `default-features = false`, in `pdf-media-worker` alone** (ADR 3382):
an MP4 clip's AAC decoded in the confined media worker from raw access units, the scalar build so
that the SIMD kernels' `unsafe` is not compiled. Apache-2.0, no dependency, no C. RFC 0012 chose it on
its audit; `tests/aac_conformance.rs` is the walk a newer version runs before it is taken.

**Deflate: `flate2` over `zlib-rs`, with the lock at zlib-rs 0.6.9 or later** (ADR 4019). Every
`FlateDecode` stream the host inflates makes and drops one `zlib_rs::Inflate` inside flate2's
`Decompress`, and releases before 0.6.9 freed its state through a reference that dropping by value
had protected — undefined behaviour on every drop, whatever the bytes (upstream PR 555, released
2026-11-24 with no RustSec advisory, so `cargo deny` cannot see it). The manifest's `flate2 = 1.1.9`
already admits the fix; the floor is the lock's, and `crates/pdf-syntax/tests/flate_drop_soundness.rs`
is the test to run under `cargo +nightly miri test` before a lockfile moves either package.
`tools/dependency-lag.py` lists the document path's packages that lag a compatible release (ADR 4022).
**Why `zlib-rs` and not `miniz_oxide`** (ADR 4259, `doc/questions/A1129`): both decode the same
bytes, but `miniz_oxide` inflates the launch documents' and fixtures' streams at about two thirds of
`zlib-rs`'s rate and moves the launch gate's counted figures out of their bands in both directions;
`crates/pdf-syntax/examples/inflate_bench.rs` is the comparison to run again when either moves.

**Not used, and recorded for a reopening: an H.264 decoder.** Video stays excluded until the owner
decides to build its player (`CLAUDE.md`, ADR 2428). When it is reopened the decoder is already
chosen on RFC 0012's audit: `rusty_h264-decoder` with `default-features = false, features =
["std"]`, in a confined worker, never the host — the default features bring a process-wide
`#[global_allocator]` and a SIMD crate that `deny.toml`'s four checks do not see. `rust_h264` and
`oxideav-aac` are declined on their conformance figures. A version newer than the one RFC 0012
audited is run against that RFC's streams again before it is taken.

### The `unsafe` the document process links

Principle 3's `#![forbid(unsafe_code)]` reaches this tree's crates and stops at their dependencies,
so the `unsafe` of every package `pdf-syntax` or `pdf-model` links is accounted for here instead,
row by row with what reaches it, as the owner's `doc/questions/A1129` asks (option 1, ADR 4260).
`tools/conformance/tests/unsafe_dependencies.rs` holds this section to `Cargo.lock` and
`fuzz/Cargo.lock`: a package in either closure named in neither list below fails, and where the
source is unpacked on the machine a package listed on the wrong side fails too. It prints each
package's count of lines; the count is the command's, not this file's.

| packages | what reaches their `unsafe` | ADR |
|---|---|---|
| `flate2`, `zlib-rs` | every `FlateDecode` stream the host inflates: the document's own bytes, in the unconfined process | ADR 4259, ADR 4019 |
| `zune-jpeg` | every `DCTDecode` stream, in the confined worker: `pdf-sandbox` holds the codec, and `pdf-model` sends its frames to a pool of up to eight workers, each decoding in bands on its threads straight into a region it keeps, which measured inside the page turn's bands (`doc/questions/A1727`; `doc/questions/A1129`, option 2; `doc/questions/A1614`) | ADR 4910, ADR 4909, ADR 4676, ADR 4504, ADR 4323, ADR 4283, ADR 4260, ADR 1589 |
| `font-types`, `bytemuck` | an embedded font program, read by `read-fonts` and `skrifa`: `font-types`' `unsafe` is its `unsafe impl`s of `bytemuck`'s marker traits for its big-endian scalars, and `bytemuck`'s casts read the program's bytes through them | ADR 4260 |
| `aes`, `md-5`, `sha1`, `sha2`, `keccak`, `sponge-cursor`, `block-buffer`, `hybrid-array`, `inout`, `cpufeatures`, `cmov`, `subtle`, `zeroize`, `crypto-bigint`, `curve25519-dalek`, `elliptic-curve`, `der`, `base16ct`, `const-oid`, `num-traits` | §7.6's ciphertext and key derivation, and §12.8's signed byte ranges and the DER of a signature's CMS: the document's bytes, as data to cipher, hash and parse | ADR 4260 |
| `unicode-bidi`, `unicode-normalization`, `icu_collections`, `icu_locale_core`, `icu_provider`, `zerovec`, `yoke`, `zerotrie`, `tinystr`, `potential_utf`, `utf8_iter`, `writeable`, `stable_deref_trait` | a document's text as `char`s, looked up in tables compiled into this program | ADR 1413, ADR 3161, ADR 4260 |
| `rayon`, `rayon-core`, `crossbeam-deque`, `crossbeam-epoch`, `crossbeam-utils`, `either`, `once_cell` | nothing a document holds: work queues and one-time cells that carry this program's closures | ADR 4260 |
| `libc`, `rustix`, `linux-raw-sys`, `memmap2`, `getrandom`, `landlock`, `seccompiler`, `enumflags2`, `bitflags` | system calls: the document file mapped as a whole (`memmap2`), the sandbox's confinement, random salts; the document's bytes are their payload, never their argument | ADR 4260 |
| `windows`, `windows-core`, `windows-result`, `windows-strings`, `windows-collections`, `windows-future`, `windows-implement`, `windows-interface`, `windows-numerics`, `windows-threading` | system calls on Windows alone: the decoder's worker created under its job object, win32k's refusal, its `AppContainer` and its restricted token by `windows-sandbox`, and each layer read back inside it; a program's path, a container's name and a number are their arguments, never a document's bytes | ADR 5285 |
| `mozjpeg-rs`, `archmage`, `safe_arch`, `safe_unaligned_simd`, `wide`, `winarm-cpufeatures` | decoded samples, in `pdf-sandbox`'s confined worker alone | ADR 2138, ADR 4260 |
| `syn`, `proc-macro2`, `unicode-ident`, `synstructure`, `archmage-macros`, `bytemuck_derive`, `curve25519-dalek-derive`, `enumflags2_derive`, `yoke-derive`, `zerovec-derive` | nothing: procedural macros, which run in the compiler | ADR 4260 |
| `crc32fast`, `simd-adler32` | an XFA `image`'s PNG data, decoded by `png` in the unconfined process under a byte budget: `crc32fast` checks its chunks and `simd-adler32`, under `fdeflate`, its zlib stream (ADR 7718) | ADR 7718, ADR 4260 |
| `windows-sys`, `r-efi`, `errno`, `libm`, `serde`, `serde_core`, `semver` | nothing on Linux: the lock lists them under packages above for another platform, a build script or a feature these two crates do not turn on | ADR 4260 |

**No `unsafe` in its source**: `adler2`, `autocfg`, `block-padding`, `bp256`, `bp384`, `cbc`,
`cfg-if`, `cipher`, `cpubits`, `crypto-common`, `ctutils`, `des`, `digest`, `displaydoc`, `ecdsa`,
`ed25519`, `ed25519-dalek`, `enough`, `fdeflate`, `ff`, `fiat-crypto`, `group`, `hayro-ccitt`, `hayro-jbig2`,
`hayro-jpeg2000`, `hmac`, `icu_properties`, `icu_properties_data`, `litemap`, `miniz_oxide`,
`p256`, `p384`, `p521`, `png`, `primefield`, `primeorder`, `quote`, `rand_core`, `rc2`, `rc4`,
`read-fonts`, `rfc6979`, `ripemd`, `rustc_version`, `sec1`, `serde_derive`, `serdect`, `sha3`,
`shake`, `signature`, `skrifa`, `stringprep`, `thiserror`, `thiserror-impl`, `tinyvec`,
`tinyvec_macros`, `typenum`, `unicode-properties`, `windows-link`, `wnaf`, `xmlparser`, `zerofrom`,
`zerofrom-derive`, `zune-core`.

## The public-key *constructions* are in the tree; the arithmetic under them no longer is

**Where they live: `crates/pdf-signature`, and the encodings in `crates/pdf-pki` below it.** The
modules left `pdf-model` with their cryptographic packages, so a crate that names `pdf-signature` is
a crate that verifies a signature, and every other consumer of this tree's dependency table can be
read against that one line (ADR 1020, `doc/reviews/984-direction-and-boundaries.md` finding 1).
`pdf-model` still depends on the crate, for §12.8.2.2's `/DocMDP` level and §12.8.6's usage rights
alone, which is why the packages are still reachable from the page tree; ADR 1020 names the two call
sites and prices removing them. **The one ASN.1 reader, the X.509 reader and the big-integer seam
are `pdf-pki`'s**, under both `pdf-signature` and `pdf-syntax`, because §7.6.5's public-key
security handler opens RFC 5652 `EnvelopedData` and decrypts with RSA while a document is being
opened, below the signature crate (the owner's answers A66 and A800, ADR 2801). `pdf-pki` adds
`aes`, `cbc` and `rc4`, which `pdf-syntax` already had, and RustCrypto's `des` and `rc2` for the
envelope ciphers §7.6.5.3 lists as deprecated, read and never written (ADR 2809), and the five curve
packages `p256`, `p384`, `p521`, `bp256` and `bp384` with `sha1` and `sha2`, for RFC 5753's key
agreement with an elliptic-curve recipient — the packages `pdf-signature` already pins, so the lock
gains edges and no package, and RFC 3394's key unwrap is written in-tree over `aes` rather than
taken as `aes-kw` (ADR 2821), as RFC 3217's Triple-DES unwrap is over `des` and RFC 8017's
RSAES-OAEP over `sha1` and `sha2` (ADRs 2826, 2827); it is still one reader, fuzzed once (`fuzz/`'s `enveloped`,
`rsa_private_key`, `ec_private_key` and `key_unwrap` beside `cms` and `x509`).

§12.8's signature verification keeps `crates/pdf-signature`'s `pkcs1`, `pss`, `dsa` and `cms`, and
`pdf-pki`'s `x509` and `der` — the schemes, the budgets, the refusal names and the BER-tolerant
reader — and runs their modular arithmetic on **`crypto-bigint`**, RustCrypto's big-integer
package, behind the seam `pdf-pki`'s `bigint.rs` keeps (an owner decision, 2026-08-14; ADR 0331 supersedes ADR 0314's in-tree choice
and re-measures ADR 0229's table). The whole-scheme packages stay declined. What a round choosing
a dependency needs from those three ADRs:

- **`crypto-bigint` cost this tree three compiled packages** — itself, `ctutils` and `cmov`
  (`cpubits` and `num-traits` were already here; the lockfile also pins `base16ct` and `serdect`,
  optional dependencies no target compiles) — all `Apache-2.0 OR MIT`, MSRV 1.85, no default
  features (`alloc` only: the default would bring a random-number stack into code that only
  verifies public numbers). Same supplier as every cipher and digest already here.
- **The whole-scheme `rsa` crate is still disqualified by measurement**: its stable line (0.9) is
  on `digest` 0.10 — a second hash stack beside this tree's 0.11 — with ~30 packages including
  `num-bigint-dig`'s `rand`/`lazy_static`/`spin`; and the `dsa` crate, though on `crypto-bigint`
  itself, drags in signing machinery (`crypto-primes`, `rfc6979`, `pkcs8`, strict `der`) that a
  verifier never calls.
- **A general ASN.1 decoder would lose real documents.** `x509-cert` sits on a strict DER reader,
  and corpus signature values begin `30 80` — X.690 clause 8.1.3.6's indefinite length, which DER
  forbids and Adobe's handler emits, and which `openssl pkcs7` refuses.
  This is why the CMS/X.509 *parsing* stays in tree whatever the arithmetic does.
- **Elliptic curves are taken, and every ISO/TS 32002 curve computes** (ADRs
  0532 and 1063, superseding the refusal ADRs 0314 and 0331 recorded). `p256`, `p384` and `p521`
  0.14.0 plus `ed25519-dalek` 3.0.0, all stable on this tree's `digest` 0.11 line, with `ecdsa`
  named directly so one generic verification serves three curves; `cargo deny` holds no exception
  for them — `BSD-3-Clause`, which `ed25519-dalek` and `curve25519-dalek` are under and nothing
  else here is, is in the allow list. `default-features = false` everywhere, and
  `precomputed-tables` is deliberately **off**: it trades image size for scalar-multiplication
  speed, and a signature is verified a handful of times per document off the launch path while
  every byte of a table is paged in at launch.
  - **`bp256` and `bp384` 0.14.0 are the same supplier's Brainpool pair** (ADR 1063), on the
    same `digest` 0.11 line as the NIST three, `Apache-2.0 OR MIT`, MSRV 1.85,
    `#![forbid(unsafe_code)]`, and **no new transitive package** — `primefield` and `primeorder`
    were already here. RFC 5639 sections 3.4 and 3.6 state the two curves' parameters and
    `doc/md/rfc/rfc5639.txt` holds them, so the arithmetic is reviewed code over constants a held
    document states. `ecdsa.rs`'s one generic verification serves all six Table 3 curves.
  - **The two curves no reviewed package carries are this tree's own, and that is the owner's
    exception to the rule above rather than a change of it** (`doc/questions/A170`, ADRs 1385
    and 1386). brainpoolP512r1 has no stable, reviewed crate, and Ed448's signature scheme is on
    `ed448-goldilocks`' pre-release line only; the owner's answer is that the algorithms belong in
    a crypto library, that implementing them here is a workaround until one does, that it is not
    advertised, and that it is built so the switch is easy. So both are **the tree's own
    modules** behind the named-curve seams — `pdf-pki`'s `ec/brainpool_p512.rs`, which
    `pdf-signature`'s verification and `pdf-pki`'s key agreement both run on (ADR 3157), is RFC 5639
    section 3.7's constants over `primefield` and `primeorder`, the frames `bp256` and `bp384` are made of, with
    no new locked package (`hybrid-array` 0.4.15 supplies the 513-element array size a 512-bit
    scalar's wNAF needs); `ed448.rs` is RFC 8032 section
    5.2 over `crypto-bigint`'s constant-modulus Montgomery form and the `shake` already here.
    Neither is re-exported by the crate that verifies on it.
    **The swap condition is A170's: the day a stable, reviewed crate covers the curve, the swap is
    decided on this file's terms**, module for module. Where that day would come from, as far as a
    search shows (`cargo search bp512`, `cargo info ed448-goldilocks`): RustCrypto's own `bp512`
    (pull request 1914 against `RustCrypto/elliptic-curves`) and a stable 0.14 of
    `ed448-goldilocks`. Two packages a search turns up are not candidates for reasons that are
    not a version number: `ed448` is RustCrypto's *type* crate with no verification in it, and
    `bp512-nestler` is licensed PolyForm-Noncommercial-1.0.0, which this project's Apache licence
    cannot take.
  - **`const-oid`'s `db` feature is the identifier supply, at zero new packages** — it is already
    here through `digest` — and it is what keeps the object identifiers out of this project's memory,
    and gives `cms::Digest`'s identifiers their second reading (`cms.rs`'s test says which carry
    one).
  - **`curve25519-dalek`'s SIMD backend carries `unsafe`**, selected by its build script on
    x86_64. This is the same shape as `sha2`, `cmov`, `block-buffer` and `hybrid-array`, all
    already on `pdf-signature`'s path, and `#![forbid(unsafe_code)]` is unchanged: it is
    compiler-enforced over *this project's* source. Written down beside the dependency in
    `Cargo.toml` rather than left to be discovered.
- **SHA-3 is two packages and four compiled ones** (ADR 0390). ISO/TS 32001 section 5.1.4 adds SHA3-256, SHA3-384, SHA3-512 and SHAKE256 to
  Table 260 — **not** to Table 256, whose section 5.1.3 Errata Collection 3 deletes outright — and
  `cms::Digest` computes all four. Both candidates are on `digest` 0.11,
  the trait stack of the `sha2`, `sha1`, `md-5` and `ripemd` already here, because a *second* hash
  stack is what ADR 0229 declined `rsa` 0.9 for and ADR 0348 declined `ttf-parser` for. `sha3`
  0.12.0 moved `Shake128` and `Shake256` into the `shake` crate, so the line is `sha3` 0.12.0 and
  `shake` 0.1.0 over the shared `keccak` 0.2.1 and `sponge-cursor` 0.1.0, all `MIT OR Apache-2.0`,
  MSRV 1.85, all RustCrypto; `sha3` 0.11.0 still has both and is superseded, and a dead minor was
  judged the more expensive. **A sentence here naming a *version* of somebody else's crate is a
  prediction**, re-measured at the moment of spending rather than read.
