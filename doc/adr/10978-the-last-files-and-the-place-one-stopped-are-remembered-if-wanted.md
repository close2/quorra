# 10978 — The last files and the place one stopped are remembered, if wanted

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.
Built by ADRs 11402 to 11404, 11406; what each leaves open stands in it.

## Context

**In the products.** Recent files on the start page, with pins [X-history]; reopening at the last page is a setting [A-reading]; sessions by name
reopen a set of files [X-sessions]; Okular reopens a closed tab [K-book]. It goes wrong on a shared machine, and when a start page delays the start.

**In special tools.** sioyek opens any file one ever had by typing part of its name, and remembers the place [Z-sioyek].

**In ours.** Nothing is remembered, on purpose for the launch path: `CLAUDE.md` forbids reading a list of recent files or settings there
(`crates/viewer-host/src/preferences.rs:1`).

## Decision

Yes, without touching the start.

1. A window started with a file reads no list. The list is read when **Open recent** is opened, or when the window starts empty, after it is on the
   screen.
2. **The place**: after the first page is drawn, a line offers **You were on page 214. Go there**. It is an offer, so that page one is not delayed and
   nobody is thrown about.
3. **Reopen a closed tab**, and **Open what was open last time** as an entry, never by itself.
4. One switch: **Remember files**, asked the first time there would be something to remember. **Forget this file** and **Forget all** stand in the
   same menu. A private window remembers nothing.

**By system.** Each system has a list of recent files of its own (`GtkRecentManager`, the jump list, the Dock); we add to it only when the switch is
on.

**Beneath the window.** One small file for each system's state directory, written by the host. A document is known by its path and a sum over its
identifiers, so the place survives renaming.

**Scope.** None of `CLAUDE.md` needs to change: its rule about the launch path is kept.

**Size.** Two rounds.

**Answered** (`doc/questions/A2948`). Asked: remembered only after a yes.

## Not chosen

- A start page with pictures of documents.
- Sessions with names, until somebody misses them.
