# 11397 — A difference counts where an area moves, and not where dots do

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.4.8, §7.5.6. Says what the threshold of [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), point 4, is and why.
Code: `crates/pdf-difference/src/dots.rs`.

## Context

A program that makes a file smaller stores its scans again, with loss. Nobody changed what they say, and hardly a sample is what it was. A threshold for single dots does not carry this: beside letters of eight points in a scan of 150
samples to an inch, one recompression at quality 60 moves dots by up to 53 of 255 steps, and a full stop made of a comma moves them by no more than 80.

**What the codec does.** A JPEG (§7.4.8) cuts the samples into squares of eight, writes each as a mean and 63 waves, and rounds each. The mean of a square is held to a sixteenth of its step, about one step of light at quality 50. What is rounded
away sits in the fine waves, which go up and down every few samples. So single dots move much and **the mean of an area hardly moves**. A changed letter is ink where paper was: every dot of an area moves the same way.

## Decision

1. **Drawn at two dots to a point**, 144 to an inch.
2. **A dot differs where the mean of a square of three by three dots around it moved by an eighth of the way from black to white (32 of 255), and the dot itself did as much, the same way.** Groups are in the measure: one lone dot cannot move the mean so far.
3. **Where the eighth comes from.** Ink on an eighth of a square of a point and a half is a dot half a point across, the full stop of six-point type. No figure and no letter is less.
4. **Colour is asked of a square twice as wide**, six by six. The codec keeps half as many samples of colour each way, and coarser. Lightness, the lean to blue and the lean to red are therefore judged apart, in the parts the codec stores.
5. The dots are grouped where they touch.

## Tried by hand

Nothing was moved to make these pass; point 4 was added when the first colour pictures failed, for the reason it gives.

- The trial's own scan stored at quality 45: no place. The one with another digit: one place, that digit.
- Ten JPEGs out of public test files, scans and photographs, grey and in colour, 110 to 640 samples to an inch, and most of them at 150 as well, each stored again at qualities 75, 60, 45, 30 and 20: no place in any but one. That one has 110 samples to an inch, so that a
  square is little more than two samples wide, and gets 5 places at quality 45 and more below.
- A made page of type of 6, 8 and 11 points, scanned with noise at 100 to 300 samples to an inch and stored at 60: another digit, a missing full stop and an *l* for a *1* are found in all of them. **A comma made a full stop is not found in type of 6 points at 150 samples and more, nor of 8 at 150.**

## What it costs

A change fainter or smaller than this is not found in a picture. It is never passed over in silence: the picture is told as stored again ([11398](11398-a-picture-stored-again-is-drawn-alone.md)). In the page's own text nothing is lost, because marks and words are compared
as such. And a coarse scan stored with much loss gets places it does not deserve, which is the harmless way to be wrong.

## Not chosen

*A threshold read off the difference itself*, as so many times its noise: whoever adds noise would raise it. *Comparing at the scan's own samples*: two scans of one page may have other numbers of them.
