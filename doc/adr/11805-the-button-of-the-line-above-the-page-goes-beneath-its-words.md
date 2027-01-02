# 11805 — The button of the line above the page goes beneath its words

Status: accepted.

## Context

With letters at 200 %, the side panel open and the narrowest window, the room over the page is narrower than the line's picture, one word, its button
and *Hide It* together. The grid gives the buttons their width first and cuts what is past its edge.

## Decision

The line measures its room by the size of the letters. Below 300 logical pixels at letters of their own size the button stands in a row of its own
beneath the words, as wide as its words or broken into lines. Nothing else about the line changes.
