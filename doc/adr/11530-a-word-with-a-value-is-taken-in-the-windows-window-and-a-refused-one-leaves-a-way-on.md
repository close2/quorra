# 11530 — A word with a value is taken in the Windows window, and a refused one leaves a way on

Status: accepted, 2026-12-31. Mends ADR 11275's reading of the command line in the .NET window.
Code: `hosts/windows/Quorra.App/Stated.cs`, `MainWindow.Open`.

## Context

The Windows window read its command line one word at a time. `--trust-anchors <folder>`, and each of the other words whose value is the word after them, was therefore refused, and
the document beside it was not opened. What came up was an empty window without its tools, whose only word on it was a small line at the foot that the next command replaced.

## Decision

1. **Each word is given with the one after it** to `quorra_settings_take_next`, which every other window's reading rests on, and which says how many of the two it took.
2. **Where a word is refused, no document is opened**, as in the other windows: a person who asked for a restriction, a private window or a certificate does not get a document
   opened without it. The others end with the sentence on the terminal; a program started from the desktop has none, so this window stays.
3. **It stays as a window without a document**, with its tools, *Open…* and the last files, and the sentence at its foot. It is not begun again when its last tab closes: the same word would be refused
   again.
