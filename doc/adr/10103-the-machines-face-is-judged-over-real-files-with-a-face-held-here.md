# 10103 — The machine's face is judged over real files, with a face held in the repository

Status: accepted, 2026-12-25. Context: ADR 10018; `CLAUDE.md` principle 5 (robustness).
Code: `crates/pdf-archive-convert/tests/archive_held_face_corpus.rs`; `tools/batch.sh`; `doc/todo/02-every-round.md`.

## The question

Every profile embeds first the face the window drew. The walks over real files take every machine's faces away, so that their counts
are the same everywhere. What they judge is a machine without fonts. No walk met the commonest path.

## Decision

**A walk of its own, on a machine it brings along.** The installed faces are off. The provider's port answers each request with
Liberation Sans, read by its path from `data/standard-fonts`, its names changed so that it is not a face this program ships. Two
machines give one verdict.

**Each file is converted three times at PDF/A-2b**: under `as-shown` before the face is there, under `as-shown` with it, and with it
under `state-every-loss`. The converter checks an output before it writes it, and `as-shown` accepts no loss of a face. So a face
embedded wrongly, or lost, is a refusal and never a bad file, and one pass alone finds neither. Three things are held:

1. Every output written conforms, and no file is written without the face and refused with it.
2. Under the profile that accepts every loss, no font the window drew from the face was written in another or lost its fitting.
3. Of the fonts the reader draws from the face, in files written both times, at least half are given it. The walk counts the first
   number itself, with the reader and not with the converter.

A half and not all: a font may leave a file by another route, its page kept as a picture. Those fonts are printed for a person.

It keeps no expected list. It prints each refusal with its requirement and reason. Without the files it fails, since it judged
nothing. Three fast tests are the plants, each through the walk's own verdict: a face whose licence forbids embedding, one advance
written wrong, and a face given to nobody.

## What it costs

Three conversions of each file, where the other walks make one for each profile.

## What it does not judge

- A `CFF ` face, and a face with vertical metrics or a CJK collection: none is held here in a form this can offer.
- The picture of the page. The converter's own proof compares the outlines; the walk does not ask it again.
