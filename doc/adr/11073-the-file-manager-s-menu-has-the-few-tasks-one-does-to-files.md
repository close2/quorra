# 11073 — The file manager's menu has the few tasks one does to files

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Nitro begins combining from there (3461's ADR 10967). Acrobat puts small programs on the desktop onto which one drops files [a-droplet]. For the other
products read here: not found.

**How it goes wrong.** Every program adds its own, and the menu becomes a page long. The entries work for one file and not for twelve, or start twelve windows.

**Better in a specialised tool.** Not found.

**Ours.** Nothing; no file that a desktop would read is in the packaging.

## Decision

1. **One entry, *Quorra*, with a small menu**, for one or several PDFs marked: *Combine…*, *Split…*, *Make smaller…*, *Make an archive copy…*, *Check…*, *Print
   several…*, *Open as a folder*. Each opens the dialogue of its ADR (10967, 11057, 11056, 11053, 10970, 11068, 11070) with the files in it.
2. What makes no sense for the number marked is not shown: *Split* for one, *Combine* for two or more.
3. **Nothing happens to a file by the menu alone**: the dialogue shows what will come, and results lie beside the originals.
4. Pictures and PDFs marked together get *Combine…* only when 10965 is decided.
5. **Command line**: each entry is a verb with `--window`, which opens the dialogue filled in: `quorra merge --window a.pdf b.pdf`. So a person can make
   entries of their own.
6. Off by one tick in the settings, and in the packages' own question.

**Systems.** Each has its own way, and the pages for them were not read in this round: a text file for KDE, *Open with* or a script for GNOME, a registered
entry on Windows, a service on macOS. Same words everywhere.

**Beneath.** Nothing but the packages (10989) and the dialogues.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds, after the dialogues.

**Left to the owner.** Nothing.

## Not chosen

- *Doing it at once without a dialogue*, with the last settings: quick for the tenth file and wrong for the first.
