# 10483 — A name is owed until Windows lets it go

Status: accepted. Session 3389. Review 3208 finding B12.

## Context

When the document changed, the watcher had Windows forget every name and then marked the change as seen. A name Windows refused to forget, because
a program had the file open, was never asked for again. It showed the old document for the life of the mount.

## Decision

1. **Each name is kept with the document's key as it was before the answer was asked for.** A name whose key is not today's is owed.
2. **Owed is until gone.** `Projected::catch_up` asks at every look, and nothing marks a change as seen.
3. **Each refusal is said once**, with the name and Windows' own words.
4. **A folder is owed as long as a name in it is.** Windows calls a folder that is not empty kept, and the folder would otherwise be dropped.
5. **The key is asked of the file alone** (`Vfs::key`). The watcher of either mount sees a change while a commit or a slow question is under way.

What Windows is asked is a trait, `Placeholders`, so a Windows that refuses is tested on every platform.

## Consequences

A file held open for a day is asked for once a second for a day. One refused call a second is nothing.
