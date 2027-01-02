# 11801 — A file field shows the end of its path

Status: accepted. Clauses: ISO 32000-2 §12.7.5.3 (Table 231, FileSelect).

## Context

Table 231 says that the text of such a field "represents the pathname of a file whose contents shall be submitted as the value of the field". It does
not say which part of a path too long for the field a window shows. The GTK and Qt boxes leave the caret at the end of a text they are given, and show
the end. WinUI's box without the keyboard shows the beginning, which is the same folder for every file.

## Decision

While the keyboard is elsewhere, the box of a file field is scrolled to its end, where the file's name is. Only what is in sight moves. The value, and
the appearance that is saved, are as before. Under a hand that types, the box scrolls itself.

A box of one line also has its words in the middle of its height, where the page draws them; WinUI's box does not hear `VerticalContentAlignment`.
