# 8037 — A window over white space moves to the run's last byte

Session 2979. Status: **accepted**. Context: ADR 0809 (a file on disk read through windows that grow
until the parse examined nothing at their end), ADR 0812 (the confined worker reads by descriptor,
whose run found this), `doc/todo/10` §3. Ledger: §7.2.3.

## What was wrong

`FileBytes::parse_from` doubled a window whenever the reader examined every byte of it. A reader
skipping white space examines every byte it skips, so an offset that lands in a run of white space
had the window double over the whole run. `examples/confined_peak` found the shape on a 4.6 GB file
whose misplaced object sat in 2.3 GB of zeros: the worker's `VmHWM` reached 2.27 GB before the parse
failed. It was graceful — a window the process cannot hold is a recorded `ReadFailure` read as the
end — and it cost the run's length in memory, twice over at the last doubling.

## The rule

ISO 32000-2 §7.2.3: "PDF syntax treats any sequence of consecutive white-space characters, not inside
of a string or stream, as one character", and Table 1 makes NUL one of the six. Every reader of
`parse_from` starts between tokens — an object's header, a cross-reference section, the keyword after
a stream's stated length — never inside a string or a stream's data. So a run at a reader's start is
one character of the answer, whatever its length.

## The decision

When a window that must grow holds nothing but white space, `parse_from` does not grow it. It finds
the run's end a 64 KiB stride at a time (`OnDisk::end_of_white_space`, each stride read and dropped)
and starts again with the first window from the run's **last** byte — the one character §7.2.3 reads
the run as. The reader is now told the offset its slice starts at (`read(bytes, at, short)`), and the
five readers count every position they hand out — a stream's data, a padded keyword, a repair's
place, a section's repairs — from `at` rather than from the offset they asked for. Nothing is cut
short, so there is **no typed outcome to add**: a token after the run is found, a run to the end of
the file is the end of the file, and the value is the one the whole file gives (`tests/on_disk.rs`
compares every object, the trailer and the repairs both ways). The bound is one stride and the first
window, against a window the run's length; the time is one read of the run, which is what a reader
holding the file whole spends skipping it.

A file held in memory is read as it is: its slice costs nothing, and the two routes then differ only
by the run, which §7.2.3 says is one character either way. A run that ends where the window does (a
one-byte window, or a read that failed at the window's end) moves nowhere, and the window grows as
any other — which is what keeps the loop advancing.

## What it costs

The closure every reader passes takes a third argument, and each reader that places a position adds
`at` where it added `offset`. Rejected: a number of bytes of white space after which a reader stops
and reports — it would be this program's own bound on a file the standard reads as one character,
the shape `doc/todo/10`'s brief forbids, and the in-memory route would have to apply it too to keep
the oracle's premise. Witnesses: `file.rs`'s two 24 MiB runs (a token after one, the file's end after
the other; the widest slice handed out is the 16-byte first window, and it was 32 MiB before), and
`tests/on_disk.rs`'s object and cross-reference table each named at the start of an 8 MiB run of NUL.
