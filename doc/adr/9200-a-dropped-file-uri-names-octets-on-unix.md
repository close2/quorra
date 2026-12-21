# 9200 — A dropped file URI names octets on Unix

Session 3125. Status: **accepted, built** (`viewer-host`'s `dropping.rs`: `local_file`, `path_of`,
`percent_decoded`). Review 2470's V15. Context: ADRs 4149, 9051; RFC 8089; RFC 3986 section 2.1.

## The question

A dropped `file:` URI's path was percent-decoded and then required to be UTF-8, and anything else was
refused as "not percent-encoded text". On Unix a file name is any octets but NUL and the solidus, and
a file manager sends a Latin-1 or Shift-JIS name as `%XX` escapes; the chooser and the command line
open such a file, the drop did not, and the sentence blamed the URI.

## The decision

- **On Unix the decoded octets are the path** (`OsString::from_vec`), so the drop opens what the
  chooser opens. A NUL octet is refused by name: no file name holds one.
- **Elsewhere a name is Unicode** — UTF-16 on Windows — and a file URI carries it as UTF-8 escapes,
  so octets that are not UTF-8 are refused with a sentence that says the name is not UTF-8, which is
  the fault, rather than that the URI is malformed.
- A malformed `%` escape keeps its own refusal, now worded as that.

## What it costs

Two platform functions in place of one conversion. Test: `dropping.rs`'s
`a_file_uri_whose_name_is_not_utf_8_is_its_path_on_unix`.
