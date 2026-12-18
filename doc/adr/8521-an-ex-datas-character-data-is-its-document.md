# 8521 — An `exData` that holds no element is read as its character data

Session 3039. Status: **accepted**. Context: `xfa_issue13500` was held back by twenty draws and
captions declined as "rich text (exData, page 708) that is not well-formed XHTML". Each `exData`
of `contentType="text/html"` writes its document as a CDATA section,
`<![CDATA[<body xmlns="http://www.w3.org/1999/xhtml" …><p …>…</p></body>]]>`, and the layout
handed the packet's bytes, CDATA delimiters included, to the XHTML reader.

## What the text states

Page 708, the `exData` element's content: "This element may enclose foreign data which is PCDATA
that represents the actual data content of the specified content type, encoded in the specified
transfer encoding." Its `transferEncoding` of `none`: "If the referenced document is inline it must
conform to the restrictions on PCDATA." XML 1.0 section 2.7 makes a CDATA section character data,
and section 4.6 makes `&lt;` the character `<`.

## Decision

An `exData` whose content holds no element is that PCDATA, and its characters — a CDATA section
taken as written, references expanded — are the document of its content type, read as such:
for `text/html`, the markup they spell. Content that holds elements is, as before, the markup as
the packet writes it. Character data that spells no element is plain text, declined by name as it
was (ADR 1197's reading of a string that opens no element), so nothing that was set changes.

## Consequences

`xml::markup_of` keeps an element-free `exData`'s character data rather than its bytes; both readers
of `Tree::markup` (a draw's value and a rich field's default) read it.
