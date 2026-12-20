# 9050 — A signed revision's name is made as an embedded file's is

Session 3106. Status: **accepted, built** (`viewer-host`'s `documents.rs`: `Named::signed_revision`).
Context: review 2501-I05; ADRs 3992, 4031, 9049.

## The question

The tab that shows a document as a signature signed it is named `"{file} as {signature} signed it
(read-only)"` in the document's directory, and that path is what the tab resolves GoToR, Launch and
import names against. `signature` holds the signer's `/Name` and `/M`, strings the document wrote.
Only `/` was replaced, so on Windows `\..\..\x` climbed two directories, and a NUL or a long name
broke every later use of the path.

## The decision

- **Both separators become U+2215 first**, because a signer's name with a slash in it is a name and
  not a path, and the reader should still see it whole.
- **Then the name goes through `saving::file_name`**, the rule `Named::embedded` already takes: NUL
  and the rest of the escaped set, Windows' forbidden characters, trailing dots and the length bound
  of ADR 9049. A name it refuses outright is called `signed revision (read-only)`, which is a choice.

## What it costs

`/M`'s `D:` and its time zone's apostrophes are a file name's business on Windows, so the colon
shows as `_` in the tab's title on every platform. One rule for names outweighs a prettier date.
