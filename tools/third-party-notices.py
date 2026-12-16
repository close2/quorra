#!/usr/bin/env python3
"""Write the third-party notices a release archive carries beside NOTICE, or say which are missing.

Every program a snapshot ships links crates whose licences oblige a binary distribution to carry
their notice: BSD-2-Clause and BSD-3-Clause condition 2 ("Redistributions in binary form must
reproduce the above copyright notice, this list of conditions and the following disclaimer"), the
MIT and ISC permission notice ("shall be included in all copies or substantial portions"), and
Apache-2.0 section 4(d) for a crate that ships a NOTICE file. `NOTICE` covers the data this tree
redistributes and says it is not a crate list; this script writes the crate list, with each
package's own licence files verbatim (review 2364, finding D06; ADR 6877).

**What is shipped is read, never listed here.** The roots are the binaries `ci.yml`'s snapshot
matrix names for the target — the one line that decides what an archive holds — and the library
its KIO step packages on Linux. The packages are the closure of those roots over `cargo metadata`'s
resolved graph for that target, following normal dependencies only: a build script or a test
dependency is not in the binary. Procedural macros are followed like any normal dependency, which
lists a few packages whose code is not linked; more is the safe direction for a list whose failure
is a missing notice.

**What a package's notice is: the licence files in its own source**, every file at its root whose
name begins LICENSE, LICENCE, COPYING, COPYRIGHT, NOTICE or UNLICENSE, and the file its manifest's
`license-file` names. Where the published source holds none, `data/third-party-notices/index.toml`
supplies the files from the package's own repository at a named commit, or records that the
repository holds none either and prints the declared licence and authors with that said (ADR 6878).
Nothing is synthesised: a package found in neither place is a refusal by name, because the copyright
line its licence asks to be reproduced is in that file and nowhere else. Identical texts are printed
once and referred to after that, which is what keeps two hundred copies of the Apache licence out of
the archive.

**deny.toml is the cross-check.** Every package's licence expression must name at least one
licence on `[licenses] allow`, or one its `exceptions` allow that package; a package that does not
is refused here as `cargo deny` refuses it, so the two cannot drift into disagreeing about what is
shipped.

Usage:
    tools/third-party-notices.py --target x86_64-unknown-linux-gnu --out THIRD-PARTY-NOTICES
    tools/third-party-notices.py --target x86_64-unknown-linux-gnu --check

`--check` writes nothing and exits 1, naming each package, where a shipped package has no notice; it
takes `--target` more than once, and given every target the snapshot matrix names it also refuses an
index entry that no target ships, so the index cannot keep a package the archives dropped.
`--without-licence-of NAME` treats that package as though its source held no licence file: the
plant the conformance test calibrates the refusal with (trap 13).
"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CI = os.path.join(ROOT, ".github", "workflows", "ci.yml")
DENY = os.path.join(ROOT, "deny.toml")
INDEX = os.path.join(ROOT, "data", "third-party-notices", "index.toml")

# The libraries an archive ships beside its binaries, by target. `ci.yml`'s KIO step copies
# `libpdf_vfs_ffi.so` into the Linux archive's `kio/`; its `snapshot-window` job copies this file out
# of the Windows archive into the WinUI folder, whose `viewer_ffi.dll` the `window` job builds, so the
# Windows notices carry that library's graph too, which the Windows archive itself does not link —
# more than one archive needs, in the safe direction. `tools/conformance/tests/third_party_notices.rs`
# holds each name to the `cargo build` that builds it.
LIBRARIES = {
    "x86_64-unknown-linux-gnu": ["pdf-vfs-ffi"],
    "x86_64-pc-windows-msvc": ["viewer-ffi"],
}

NOTICE_NAME = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.IGNORECASE)


def shipped_binaries(target):
    """The `bins:` of the snapshot matrix entry whose `target:` is this one."""
    with open(CI, encoding="utf-8") as handle:
        lines = handle.read().splitlines()
    for index, line in enumerate(lines):
        if line.strip() == f"target: {target}":
            for following in lines[index + 1 : index + 6]:
                stripped = following.strip()
                if stripped.startswith("bins:"):
                    return stripped[len("bins:") :].split()
    raise SystemExit(f"ci.yml's snapshot matrix has no `bins:` for {target}")


def snapshot_targets():
    """Every `target:` the snapshot matrix names."""
    with open(CI, encoding="utf-8") as handle:
        lines = handle.read().splitlines()
    targets = []
    for index, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("target: ") and any(
            following.strip().startswith("bins:") for following in lines[index + 1 : index + 6]
        ):
            targets.append(stripped[len("target: ") :])
    return targets


def deny_policy():
    """deny.toml's `[licenses] allow` list, and its per-crate `exceptions`."""
    with open(DENY, "rb") as handle:
        licences = tomllib.load(handle)["licenses"]
    exceptions = {}
    for exception in licences.get("exceptions", []):
        exceptions.setdefault(exception["crate"], set()).update(exception["allow"])
    return set(licences["allow"]), exceptions


def notice_index():
    """`data/third-party-notices/index.toml`, by package name."""
    with open(INDEX, "rb") as handle:
        index = tomllib.load(handle)
    by_name = {}
    for upstream in index.get("upstream", []):
        for name in upstream["packages"]:
            by_name[name] = upstream
    for unwritten in index.get("unwritten", []):
        by_name[unwritten["package"]] = unwritten
    return by_name


def metadata(target):
    output = subprocess.run(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            target,
        ],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(output)


def closure(meta, roots):
    """Every package id reachable from `roots` over normal dependency edges."""
    nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}
    seen = set()
    stack = list(roots)
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    return seen


def root_ids(meta, target):
    """The package ids of the binaries and libraries the target's archive ships."""
    wanted_bins = set(shipped_binaries(target))
    wanted_libs = set(LIBRARIES.get(target, []))
    members = set(meta["workspace_members"])
    roots = set()
    found = set()
    for package in meta["packages"]:
        if package["id"] not in members:
            continue
        for build_target in package["targets"]:
            if "bin" in build_target["kind"] and build_target["name"] in wanted_bins:
                roots.add(package["id"])
                found.add(build_target["name"])
        if package["name"] in wanted_libs:
            roots.add(package["id"])
            found.add(package["name"])
    missing = (wanted_bins | wanted_libs) - found
    if missing:
        raise SystemExit(f"no workspace package builds {sorted(missing)} for {target}")
    return roots


def licence_ids(expression):
    """The licence identifiers an SPDX expression names, `WITH` exceptions kept attached."""
    expression = expression.replace("/", " OR ")
    expression = re.sub(r"\s+WITH\s+", " WITH ", expression)
    pieces = re.split(r"\s+(?:OR|AND)\s+|[()]", expression)
    return {re.sub(r"\s+", " ", piece).strip() for piece in pieces if piece.strip()}


def upstream_files(entry):
    """The files an index entry supplies, as (name, text), each named for where it came from."""
    directory = os.path.join(os.path.dirname(INDEX), entry["directory"])
    files = []
    for name in sorted(os.listdir(directory)):
        with open(os.path.join(directory, name), encoding="utf-8") as handle:
            text = handle.read().strip("\n")
        files.append((f"{name}, from {entry['repository']} at {entry['commit']}", text))
    return files


def notice_files(package, without):
    """The licence files in the package's source root, as (name, text) in name order."""
    if package["name"] in without:
        return []
    directory = os.path.dirname(package["manifest_path"])
    names = set()
    for entry in os.listdir(directory):
        if NOTICE_NAME.match(entry) and os.path.isfile(os.path.join(directory, entry)):
            names.add(entry)
    if package.get("license_file"):
        names.add(package["license_file"])
    files = []
    for name in sorted(names):
        path = os.path.join(directory, name)
        if os.path.isfile(path):
            with open(path, encoding="utf-8", errors="replace") as handle:
                files.append((name, handle.read().strip("\n")))
    return files


def notices(target, without, policy, index):
    """Each shipped package's entry for one target, and the refusals, and the index names used."""
    meta = metadata(target)
    members = set(meta["workspace_members"])
    packages = {package["id"]: package for package in meta["packages"]}
    shipped = closure(meta, root_ids(meta, target)) - members
    allowed, exceptions = policy

    refusals = []
    entries = []
    used = set()
    for package in sorted((packages[i] for i in shipped), key=lambda p: (p["name"], p["version"])):
        name = package["name"]
        label = f"{name} {package['version']}"
        expression = package.get("license") or ""
        if expression and not licence_ids(expression) & (allowed | exceptions.get(name, set())):
            refusals.append(f"{label}: licence {expression!r} names nothing deny.toml allows it")
        files = notice_files(package, without)
        note = None
        if not files and name in index and name not in without:
            used.add(name)
            entry = index[name]
            if "directory" in entry:
                files = upstream_files(entry)
            else:
                authors = ", ".join(package.get("authors") or []) or "none named"
                note = (
                    f"Neither this package's published source nor its repository ({entry['repository']}"
                    f" at {entry['commit']}) holds a licence text, so there is no notice to reproduce."
                    f" Its manifest declares the licence above; its authors: {authors}."
                )
        if not files and note is None:
            refusals.append(f"{label}: its source holds no licence file to reproduce")
            continue
        entries.append((package, label, expression, files, note))
    return entries, refusals, used


def write(target, entries, out_path):
    printed = {}
    out = [
        "THIRD-PARTY NOTICES",
        "===================",
        "",
        f"The third-party packages linked into the programs of this archive ({target}),",
        "each with the licence files its own source carries, verbatim. NOTICE, beside this file,",
        "covers the data this program redistributes; this file covers the code. Written by",
        "tools/third-party-notices.py from Cargo.lock; a text printed once is referred to after that.",
        "",
        f"{len(entries)} packages.",
    ]
    for package, label, expression, files, note in entries:
        out += ["", "-" * 79, label, "-" * 79]
        out.append(f"Licence: {expression or 'see the file below'}")
        if package.get("repository"):
            out.append(f"Source: {package['repository']}")
        if note:
            out += ["", note]
        for name, text in files:
            digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
            out.append("")
            if digest in printed:
                out.append(f"{name}: the same text as {printed[digest]} above.")
            else:
                printed[digest] = f"{label}'s {name}"
                out += [f"{name}:", "", text]
    with open(out_path, "w", encoding="utf-8") as handle:
        handle.write("\n".join(out) + "\n")
    print(f"wrote {out_path}: {len(entries)} packages, {len(printed)} distinct texts")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--target", action="append", required=True)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--out")
    action.add_argument("--check", action="store_true")
    parser.add_argument("--without-licence-of", action="append", default=[])
    arguments = parser.parse_args()
    if arguments.out and len(arguments.target) != 1:
        parser.error("--out writes one target's file")

    policy = deny_policy()
    index = notice_index()
    without = set(arguments.without_licence_of)
    failed = False
    used = set()
    for target in arguments.target:
        entries, refusals, used_here = notices(target, without, policy, index)
        used |= used_here
        if refusals:
            failed = True
            print(f"third-party notices for {target}: {len(refusals)} refused", file=sys.stderr)
            for refusal in refusals:
                print(f"  {refusal}", file=sys.stderr)
        elif arguments.check:
            print(f"third-party notices for {target}: {len(entries)} packages, every one with its notice")
        else:
            write(target, entries, arguments.out)
    if arguments.check and set(arguments.target) == set(snapshot_targets()):
        stale = sorted(set(index) - used - without)
        if stale:
            failed = True
            print(f"data/third-party-notices/index.toml names what no archive ships: {stale}", file=sys.stderr)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
