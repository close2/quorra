#!/usr/bin/env python3
"""Which of the merge's walks a tree owes, and why each of the others may be left out.

`tools/batch.sh gates --train` runs this and then runs what it names; nobody else needs to. It
reads three things and writes none:

  --commands  the merge's own gate list, one `name<TAB>command` a line, printed by the same
              `gates()` that runs them, so there is no second list to fall behind it
  --standing  what each walk last came to on this machine, one line a run, appended by `gates`:
              `when<TAB>name<TAB>exit<TAB>tree<TAB>command-key<TAB>wall<TAB>peak GiB`
  --tree      the git tree object of what stands in the worktree now

and prints `name<TAB>run|left|due<TAB>tree ceiling<TAB>why` for each walk.

**The question is asked of the walk, not of the train.** A walk is owed when anything it can read
has changed since the content it was last green on. So a walk that one merge leaves out is owed by
the next merge that touches what it reads, however many merges lie between, and one that went red
stays owed until it is green: neither depends on anybody remembering (ADR 10310).

What a walk can read is the source of its own package and of every package of this repository that
package is built from, its dev-dependencies and the programs the gate list builds for it among
them; the files at the root that decide a build; and the data. A change outside all of those cannot
change the walk's answer, and that is the whole argument for leaving it out. Whatever this script
cannot place is read by every walk.

A green is believed for `--days` days, because the machine under a walk (poppler, the fonts, the
crawl) is in no commit. `--weekly NAME` names a walk of hours, which has a short form among the
gates that answers every merge: it is never `run`, only `due` once its last green is that old.
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys

# A walk that stayed under this many GiB takes the lock's small lane, whose ceiling is six: other
# lanes' walks then run beside it (`tools/bounded.sh`, ADR 1684).
SMALL_PEAK = 4.0
SMALL, LARGE = 6, 12

# The gates that name no package: the script they run, and the package it builds.
SCRIPTS = {"raster-examples": ["raster-gpu"]}

# Root files that decide how everything is built.
BUILD_FILES = ("Cargo.toml", "Cargo.lock", "rust-toolchain", "rust-toolchain.toml", "clippy.toml")

# The directories of a package that are in no other package's build.
BESIDE = ("tests/", "examples/", "benches/")

# Directories whose files reach a walk only where its sources name them: prose, checks and scripts.
NAMED_ONLY = ("doc/", "tools/", ".github/", "fuzz/")

# Under those, what a walk reads without naming it file by file: the specifications and the corpora,
# which stand there as PDF links and as submodules.
POPULATION = re.compile(r"\.pdf$", re.IGNORECASE)


def key_of(command):
    """A command's identity in the standing file: a gate whose line changed has never been run."""
    return hashlib.sha256(" ".join(command.split()).encode()).hexdigest()[:16]


def git(root, *arguments):
    return subprocess.run(
        ["git", "-C", root, *arguments], capture_output=True, text=True, check=False
    )


class Workspace:
    """The packages of this repository, what each is built from, and what each names."""

    def __init__(self, metadata, root):
        self.root = os.path.realpath(root)
        self.directory, normal, dev = {}, {}, {}
        for package in metadata["packages"]:
            if package.get("source") is not None:
                continue
            name = package["name"]
            home = os.path.realpath(os.path.dirname(package["manifest_path"]))
            self.directory[name] = os.path.relpath(home, self.root) + "/"
            local = [d for d in package["dependencies"] if d.get("path")]
            normal[name] = {d["name"] for d in local if d.get("kind") != "dev"}
            dev[name] = {d["name"] for d in local if d.get("kind") == "dev"}
        self.normal, self.dev = normal, dev

    def closure(self, roots):
        """Every package `roots` are built from, theirs included, with the roots' own tests'."""
        waiting = list(roots)
        for name in roots:
            waiting.extend(self.dev.get(name, ()))
        found = set()
        while waiting:
            name = waiting.pop()
            if name in found:
                continue
            found.add(name)
            waiting.extend(self.normal.get(name, ()))
        return found

    def owner(self, path):
        """The package whose directory holds `path`, the deepest one, or None."""
        holding = [n for n, home in self.directory.items() if path.startswith(home)]
        return max(holding, key=lambda n: len(self.directory[n]), default=None)

    def naming(self, pattern):
        """Who holds a string `pattern` is found in, in code and not in a comment.

        Two sets of packages: those whose sources do, and those whose own tests or examples do,
        which are in the build of no other package's walk.
        """
        found = subprocess.run(
            ["git", "-C", self.root, "grep", "-lIP", "--untracked",
             "-e", rf'^(?!\s*(//|# )).*"([^"]*/)?({pattern})', "--", "*.rs", "*Cargo.toml"],
            capture_output=True, text=True, check=False,
        )
        if found.returncode not in (0, 1):
            sys.exit(f"owed-walks: git grep failed:\n{found.stderr}")
        sources, beside = set(), set()
        for path in found.stdout.splitlines():
            owner = self.owner(path)
            if owner is not None:
                inside = path[len(self.directory[owner]):]
                (beside if inside.startswith(BESIDE) else sources).add(owner)
        return sources, beside


def words(command):
    """A command's words up to the shell comment that may end it."""
    out = []
    for word in command.split():
        if word.startswith("#"):
            break
        out.append(word.strip("\"'"))
    return out


def packages_of(command):
    """The packages a gate line names."""
    said = words(command)
    named = [b for a, b in zip(said, said[1:]) if a in ("-p", "--package")]
    for script, built in SCRIPTS.items():
        if script in said:
            named += built
    return named


def test_targets(command):
    """The test targets a gate line names, `--lib` among them, or None where it may run others too."""
    said = words(command)
    if {"--bins", "--all-targets", "--tests", "--workspace", "--example"} & set(said):
        return None
    return {b for a, b in zip(said, said[1:]) if a == "--test"} | ({"--lib"} & set(said)) or None


def is_release(command):
    return "--release" in words(command) or any(script in command for script in SCRIPTS)


class Reach:
    """Answers whether a changed path reaches a walk; the searches it makes are kept."""

    def __init__(self, workspace, gitlinks):
        self.workspace, self.gitlinks, self.named = workspace, gitlinks, {}

    def who_names(self, pattern, own, built_from):
        """The packages of a walk's build that name `pattern` where the walk compiles it."""
        if pattern not in self.named:
            self.named[pattern] = self.workspace.naming(pattern)
        sources, beside = self.named[pattern]
        return (sources & built_from) | (beside & set(own))

    def another_target(self, path, inside, targets):
        """Whether `path` is only another test target's: its root, or a file its root alone names."""
        root = re.fullmatch(r"tests/(\w+)\.rs", inside)
        if targets is not None and root is None and re.fullmatch(r"tests/[^/]+", inside):
            home = path[: -len(inside)]
            named = subprocess.run(
                ["git", "-C", self.workspace.root, "grep", "-lF", "--untracked",
                 "-e", os.path.basename(path), "--", home + "*.rs"],
                capture_output=True, text=True, check=False,
            ).stdout.split()
            roots = [re.fullmatch(r"tests/(\w+)\.rs", n[len(home):]) for n in named]
            return bool(roots) and all(r is not None and r[1] not in targets for r in roots)
        if targets is None or root is None or root[1] in targets:
            return False
        # A file straight under `tests/` can still be a module of the walk's own target.
        beside = os.path.dirname(path)
        taken = subprocess.run(
            ["git", "-C", self.workspace.root, "grep", "-qE", "--untracked",
             "-e", rf"mod {root[1]};|\b{root[1]}\.rs\"", "--", beside],
            capture_output=True, check=False,
        )
        return taken.returncode == 1

    def only_in_unit_tests(self, path):
        """Whether `path` is a module its parent declares under `#[cfg(test)]`, or lies in one.

        Such a file is compiled for its own package's unit tests and for nothing else.
        """
        while True:
            directory, name = os.path.split(path)
            if name in ("lib.rs", "main.rs") or not directory:
                return False
            if name == "mod.rs":
                directory, name = os.path.split(directory)
            module = name.removesuffix(".rs")
            beside = [f"{directory}/{n}" for n in ("mod.rs", "lib.rs", "main.rs")] + [f"{directory}.rs"]
            parent = next(
                (p for p in beside if p != path and os.path.isfile(os.path.join(self.workspace.root, p))),
                None,
            )
            if parent is None:
                return False
            with open(os.path.join(self.workspace.root, parent), encoding="utf-8") as file:
                said = file.read()
            if re.search(rf"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*mod {re.escape(module)};", said):
                return True
            path = parent

    def reaches(self, path, own, built_from, targets=None):
        """Why `path` reaches a walk of the packages `own`, built from `built_from`; or None."""
        if path in self.gitlinks or path in BUILD_FILES or path.startswith(".cargo/"):
            return "every walk is built from it or reads it"
        owner = self.workspace.owner(path)
        if owner is not None:
            inside = path[len(self.workspace.directory[owner]):]
            beside = inside.split("/", 1)[0]
            if beside + "/" in BESIDE and owner not in own:
                # Another package's tests are in no build of this walk's, unless a source of the
                # walk's own package takes them in by path, as the test support modules are.
                first = inside.split("/")[1].removesuffix(".rs")
                shared = rf"{beside}/{re.escape(first)}\b"
                return "shared test source" if self.who_names(shared, own, set(own)) else None
            if owner in own and self.another_target(path, inside, targets):
                return None
            if beside == "src" and (owner not in own or "--lib" not in (targets or {"--lib"})) and self.only_in_unit_tests(path):
                return None
            return f"{owner} is in its build" if owner in built_from else None
        if path.startswith(NAMED_ONLY) and not POPULATION.search(path):
            directory, name = os.path.split(path)
            # By its own name, or by its directory with the rest put together where it runs.
            names = self.who_names(rf'{re.escape(name)}|{re.escape(directory)}(/?"|/\{{)', own, built_from)
            return f"{sorted(names)[0]} names it" if names else None
        if "/" not in path and re.search(r"\.(md|pid|txt)$|^\.git|^LICEN[CS]E|^NOTICE", path):
            names = self.who_names(re.escape(path), own, built_from)
            return f"{sorted(names)[0]} names it" if names else None
        return "it is not known who reads it"


def read_standing(path):
    """Each walk's last green line, and whether a later line of it is red, by (name, key)."""
    green, red = {}, {}
    try:
        lines = open(path, encoding="utf-8").read().splitlines()
    except OSError:
        return green, red
    for line in lines:
        fields = line.split("\t")
        if len(fields) != 7:
            continue
        when, name, code, tree, key, wall, peak = fields
        row = {"when": when, "tree": tree, "wall": wall, "peak": peak, "exit": code}
        if code == "0":
            green[name, key] = row
            red.pop((name, key), None)
        else:
            red[name, key] = row
    return green, red


def ceiling(row):
    try:
        return SMALL if float(row["peak"]) <= SMALL_PEAK else LARGE
    except (TypeError, ValueError):
        return LARGE


def days_since(when, now):
    try:
        return (now - datetime.datetime.fromisoformat(when)).total_seconds() / 86400
    except ValueError:
        return float("inf")


def decide(commands, standing, workspace, gitlinks, changed_since, weekly, days, now):
    """One verdict a walk, in the list's order: (name, verdict, ceiling, why)."""
    green, red = standing
    builds = [(is_release(c), packages_of(c)) for n, c in commands if n.startswith("build-")]
    reach = Reach(workspace, gitlinks)
    verdicts = []
    for name, command in commands:
        if name.startswith("build-"):
            continue
        key = key_of(command)
        row = green.get((name, key))
        size = ceiling(row)
        long = name in weekly
        owed = "due" if long else "run"
        if row is None:
            verdicts.append((name, owed, size, "no green of this command is on record here"))
            continue
        age = days_since(row["when"], now)
        if age > days:
            verdicts.append((name, owed, size, f"last green {age:.0f} days ago, over {days}"))
            continue
        if long:
            verdicts.append((name, "left", size, f"a walk of hours, green {row['when'][:10]}; its short form answers for the merge"))
            continue
        if (name, key) in red:
            verdicts.append((name, "run", size, f"red {red[name, key]['when'][:10]} and not green since"))
            continue
        changed = changed_since(row["tree"])
        if changed is None:
            verdicts.append((name, "run", size, "the tree it was green on is no longer in the object store"))
            continue
        own, targets = packages_of(command), test_targets(command)
        if not own or any(package not in workspace.directory for package in own):
            verdicts.append((name, "run", size, "its packages could not be read off its command"))
            continue
        started = [p for release, built in builds if release == is_release(command) for p in built]
        built_from = workspace.closure(own) | workspace.closure(started)
        why = next(
            (f"{path}: {reason}" for path in changed if (reason := reach.reaches(path, own, built_from, targets))),
            None,
        )
        if why:
            verdicts.append((name, "run", size, why))
        else:
            said = "nothing" if not changed else f"none of the {len(changed)} paths"
            verdicts.append((name, "left", size, f"green {row['when'][:16]}; {said} changed since reaches it"))
    return verdicts


def main():
    parser = argparse.ArgumentParser(description="Which walks a tree owes.")
    parser.add_argument("--root", required=True)
    parser.add_argument("--commands", required=True)
    parser.add_argument("--standing", required=True)
    parser.add_argument("--tree", required=True)
    parser.add_argument("--weekly", action="append", default=[])
    parser.add_argument("--days", type=float, default=7)
    parser.add_argument("--metadata", help="`cargo metadata`'s output, in place of running it")
    arguments = parser.parse_args()

    if arguments.metadata:
        metadata = json.load(open(arguments.metadata, encoding="utf-8"))
    else:
        read = subprocess.run(
            ["cargo", "metadata", "--format-version", "1"],
            cwd=arguments.root, capture_output=True, text=True, check=False,
        )
        if read.returncode:
            sys.exit(f"owed-walks: cargo metadata failed:\n{read.stderr}")
        metadata = json.loads(read.stdout)
    commands = [
        tuple(line.split("\t", 1))
        for line in open(arguments.commands, encoding="utf-8").read().splitlines()
        if "\t" in line
    ]
    if not commands:
        sys.exit("owed-walks: the gate list is empty, so nothing would be owed")

    listed = git(arguments.root, "ls-tree", "-r", arguments.tree)
    if listed.returncode:
        sys.exit(f"owed-walks: {arguments.tree} is no tree: {listed.stderr}")
    gitlinks = {l.split("\t", 1)[1] for l in listed.stdout.splitlines() if l.startswith("160000")}
    kept = {}

    def changed_since(tree):
        if tree not in kept:
            # `--no-renames`, so a file moved out of a package is a change to it.
            asked = git(
                arguments.root, "diff-tree", "-r", "-z", "--name-only", "--no-renames",
                tree, arguments.tree,
            )
            kept[tree] = None if asked.returncode else [p for p in asked.stdout.split("\0") if p]
        return kept[tree]

    for verdict in decide(
        commands, read_standing(arguments.standing), Workspace(metadata, arguments.root), gitlinks,
        changed_since, arguments.weekly, arguments.days, datetime.datetime.now(),
    ):
        print("\t".join(str(field) for field in verdict))


if __name__ == "__main__":
    main()
