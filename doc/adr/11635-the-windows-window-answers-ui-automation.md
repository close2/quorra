# 11635 — The Windows window tells UI Automation what stands on the page

Status: accepted, 2027-01-01. Follows [11633](11633-what-a-screen-reader-is-told-is-one-list.md) and [11634](11634-the-c-interface-hands-the-list-over-when-asked.md).
Code: `hosts/windows/Quorra.App/TellingPeers.cs`, `TellingText.cs`, `TextSpans.cs`, `Telling.cs`.

## Decision

The page's area has an automation peer, and beneath it a peer for each element of the list, in the list's order. A page is a *Document* with the Text pattern, which that control type demands; a heading is *Text* with a heading level; a link is a *Hyperlink* that can be invoked and whose value is its address; a table has the Grid and Table patterns and its cells know their headers. Microsoft's pages on each control type are the source for what it has to offer.

**Nothing is made before it is asked for.** XAML asks an element for its peer when an assistive program asks the window, and not before. Until then the window has one comparison with null after each turn of its loop. The steps of `tools/check-winui-window.ps1` ask the window and so cannot show this; that the first call of `OnCreateAutomationPeer` is the only way to a reading is what shows it.

**What changed is told once it has come to rest**, in one piece for several changes, and only to a program that listens for it. One that only asks is answered with the pages as they are when it asks.

**A field is told in its place among the words, and answers through its control.** The window puts a WinUI control over a field. The element hands that control's own patterns and keyboard on, so what is being typed is what is read. The control stays where it is for whoever goes through the controls, and is taken out of the view that is for reading the content, where the field would otherwise come twice. For a box that is typed into the element answers the Value pattern itself, from the box: XAML keeps that pattern of a `TextBox` within itself, and the box's peer hands out none. A password is not told.

**A page without a structure has its words in its text alone.** Nothing states what they are, so they are no elements; the sentence that says so is one, and so are the fields and the links.

**The keyboard is on the page, and is said to be**: on the annotation the page's own keys have reached, or else on the page most of which is in view.

## What it does not do

- **Words cannot be marked through it.** The Text pattern says that it has no selection. The page's own keys and the pointer mark words as before.
- A text range does not search for an attribute. It answers whether the text can be changed, its language and, in a heading, the heading's style.
- A table's row and its cells are both *DataItem*, for which UI Automation has no finer type.
- The confined Windows window does not exist, and this says nothing of it.
