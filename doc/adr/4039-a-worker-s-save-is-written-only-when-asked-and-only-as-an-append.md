# 4039 — A worker's save is written only when asked, and only as an append

> **Amended by ADR 10158**: a save of a document on disk crosses as the appended section alone, and this side copies the file
> under it. The comparison below is still made of a document held in memory.

Session 2400. Status: **accepted**. Context: review 2385 finding W01; ADR 4031 (the one writer);
review 2342-H05; ISO 32000-2 §7.5.6.

`quorra-confined` wrote the bytes of every `Event::Saved` its worker sent to `<name>.edited.pdf`:
with no save pending, and with no check that the bytes were an update of the document. A worker a
document compromised could write a file of its own composition beside the reader's document at any
moment. `pdf-vfs` already held the rule this window lacked: a worker's update must have the
document as its prefix, because §7.5.6 says "changes shall be appended to the end of the file,
leaving its original contents intact".

The window now counts the saves the reader asked for (`saves_owed`, raised by Control and S,
cleared when a dead worker is replaced) and writes a `Saved` only while one is owed; an unasked one
is said and dropped. The write goes through `viewer_host::saving::saved_update`, which reads the
document on disk as `FileBytes` and checks the update begins with it, a 64 KiB window at a time,
before ADR 4031's writer takes it. The check is `untrusted::appended`, one function for both
hosts: `pdf-vfs`'s `Writing::check_appended` was its first copy.

**Cost**: a save reads the document once more than before. **Not done**: the in-process windows
(`quorra`, the `NativeWindow` default) save what their own process computed and are not checked.
The window's earlier tests, which asserted an unchecked write, now assert the opposite.
