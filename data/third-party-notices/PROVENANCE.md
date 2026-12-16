# Licence texts of shipped packages whose published source carries none, and where they came from

`tools/third-party-notices.py` writes `THIRD-PARTY-NOTICES` into every release archive from each
shipped package's own licence files. Some packages were published to crates.io with a `license`
field and no licence file — `--check` names each of them if its directory here is taken away — so
the notice their licence asks a binary distribution to carry is not in the source this tree builds
from. The texts
here are those packages' repositories' own licence files, and `index.toml` says which package each
directory serves (ADR 6878). Nothing here is compiled into a program; the files are copied into an
archive's notices and nowhere else.

## Where they came from

Fetched on 2026-12-12 from `https://raw.githubusercontent.com/<repository>/<commit>/<file>`, every
licence file at each repository's root on its default branch at the commit `index.toml` names, kept
byte for byte; a file with no extension was saved with `.txt` appended, which is the one change, and
the notices print the name as saved. The commit is the default branch's on that day rather than the
tag of the locked version, because only some of these repositories tag their crates' releases; a
licence file is the repository's, not a crate version's, and a bump of one of these packages is no
reason to fetch again unless its repository's licence changed. The sha256 of each copy, first
sixteen digits:

| file | sha256 |
|---|---|
| `AccessKit-accesskit/LICENSE-APACHE.txt` | `62c7a1e35f564068` |
| `AccessKit-accesskit/LICENSE-MIT.txt` | `23f18e03dc49df91` |
| `AccessKit-accesskit/LICENSE.chromium.txt` | `845022e0c1db1abb` |
| `DoumanAsh-clipboard-win/LICENSE.txt` | `c9bff75738922193` |
| `aclysma-profiling/LICENSE-APACHE.txt` | `10d30a673cd5e934` |
| `aclysma-profiling/LICENSE-MIT.txt` | `c8167fdeeed46d3f` |
| `gfx-rs-rspirv/LICENSE.txt` | `cfc7749b96f63bd3` |
| `imazen-enough/LICENSE-APACHE.txt` | `870d879e82d57b10` |
| `imazen-enough/LICENSE-MIT.txt` | `ffa509f359743823` |
| `madsmtm-objc2/LICENSE-APACHE.txt` | `0c9a5f6fe28e2701` |
| `madsmtm-objc2/LICENSE-MIT.txt` | `f6a2e783669a0dd7` |
| `madsmtm-objc2/LICENSE-ZLIB.txt` | `fced3e7fedc235fa` |
| `madsmtm-objc2/LICENSE.md` | `e489d07e5496be27` |
| `remade-with-rust-rusty_h264/LICENSE.txt` | `238db9d6a751f2ba` |
| `rustaudio-sample/LICENSE-APACHE.txt` | `756c8d2ab2dc24f2` |
| `rustaudio-sample/LICENSE-MIT.txt` | `b1d6df41ed3aa968` |

`AccessKit-accesskit/LICENSE.chromium.txt` is Chromium's BSD-3-Clause notice, which the repository
carries for code its crates derive from Chromium's accessibility tree; it is printed with the other
two because the crates that hold that code are among the four shipped. `madsmtm-objc2/LICENSE.md`
says which of that repository's crates are under which of its three licences.

## The two packages with no text anywhere

`dispatch` 0.2.0 (macOS) declares `MIT` and `ipp` 8.0.0 declares `MIT/Apache-2.0`; neither the
published package nor any path in its repository at the commit `index.toml` names holds a licence
file. There is no copyright notice to reproduce, so the archive's entry prints the declared licence
and the manifest's authors and says that no text exists. This is a choice, made because inventing a
copyright line for somebody else's code would be a false statement in a legal notice; it is
revisited when either repository gains a licence file, which `index.toml`'s `unwritten` entry is
then removed for, and the check fails if either package stops being shipped while its entry stays.
