# 9047 — An attachment listing cut at its bound says so

Session 3106. Status: **accepted, built** (`pdf-transform`'s `attachments.rs`: `every_home`, `Cut`,
`cut_warning`). Context: review 2500-W17; `CLAUDE.md` principles 1 and 3.

## The question

`attachments` lists annotation-borne files up to `MAX_ANNOTATION_FILES` (4 096), and stopped there
with a bare `return`: `list` and `extract` then left the rest out without a word. Each candidate was
also compared with every file found so far. What does the cut say, and where?

## The decision

- **A warning naming the bound and the page the first file left out is filed on**, pushed by the
  verb for every action that answers from the inventory (`list`, `extract` in all its forms,
  `remove` by place). `attach` and `remove` by name read the tree and say nothing about the pages.
  A warning is RFC 0002 section 4.4's exit 3, so a script sees the cut as well as a person.
- **The bound is unchanged.** It is the reader's, and a page of four thousand icons is one making a
  reader work; what changed is that its effect is stated.
- **The walk stops at the first file past the bound**, rather than at the next annotation of any
  subtype, so the warning is given only when a file really was left out.
- **Duplicates are found through a set of stream identities**, the `Arc` the document's cache
  shares, so each candidate costs one lookup.

## What it costs

A listing of a document past the bound exits 3 where it exited 0. That is the point.
