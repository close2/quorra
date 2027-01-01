# 11633 — What a screen reader is told of a page is one list, whoever hands it on

Status: accepted, 2027-01-01. Follows [0214](0214-a-tree-a-screen-reader-can-read.md) and [10055](10055-an-assistive-technology-is-told-where-things-are-what-has-the-keyboard-and-every-link.md).
Code: `viewer_accessibility::told`.

## Decision

`viewer_accessibility::told::Told` is the tree the three other windows publish, laid out as a list: each element after the one it stands in, in the order a person meets them, with what it is (one of 25 kinds), its name, value, description and language, its place, what can be done with it, and its stretch of its page's text. It is made from the same `tree::build` and from nothing else, so no name, no role and no sentence is decided a second time.

A page's text comes with it: its characters with the place of each, and where its words, lines and paragraphs begin.

## Why not AccessKit's own Windows adapter

AccessKit has one. It answers UI Automation for a whole window, by taking over the message a window is asked with. In a WinUI window the platform has answered that message already, with its menus, its tools and its dialogues, and XAML offers no place to hang a second tree in. What XAML does offer is an automation peer for each thing a control says it holds. So the tree has to cross to where peers are made, as plain data.

## Why a list and not the tree itself

AccessKit's tree says some things in a way only its own adapters read: text is runs of lengths, a click is an action in a set, a name may be stated or may be what the children say. A caller that worked those out would be a second reader of them. The list has the answers.

**A paragraph, a heading, a cell and their like are named by all the words in them**, a link's among them, because UI Automation reads a name where AT-SPI reads the text below. The pieces are still there, and are marked as said already, so that they are not read twice.

## Bounds

The document states the structure and is not trusted. There are at most 65 536 elements, 1 048 576 characters of text, 16 384 bytes in a name made of the words below it and 1 048 576 in a value. What was cut says so: an element in its description, a list of elements in a last one of its own.
