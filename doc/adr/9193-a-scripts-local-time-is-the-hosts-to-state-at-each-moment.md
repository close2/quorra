# 9193 — A script's local time is the host's to state, at each run's moment

Session 3124. Status: **accepted, built in the worker's client; the host's zone reader is open**
(`pdf-script-worker`'s `LocalOffset`, `ScriptWorker::with_local_offset`; test
`end_to_end::a_script_reads_the_readers_local_time`). Review 2483's J03.

## The question

`Request::utc_offset_seconds` is documented as the host's to state, because the confined engine reads
no time zone (RFC 0008 section 4.2). `ScriptWorker` built every request with 0, and nothing recorded
UTC as a choice, so `new Date().getHours()`, `util.printd` and every date a form fills read Universal
Time as local time.

## The decision

- **The offset is this viewer's state**, like the window's view: it says how the reader's clock reads,
  and stating it is not a call out of the process for the script (CLAUDE.md's JavaScript exclusion).
- **A function of the moment, asked in the host at each run's moment.** `ScriptWorker::with_local_offset`
  takes a `LocalOffset` (milliseconds since 1970 → seconds east of UTC); every request — a run, a form
  run, a library restore — carries its answer at that request's moment, so a runner that outlives a
  daylight-saving change states the new offset.
- **A runner no host stated an offset for reads UTC**, written down as the choice: the worker cannot
  read a zone, and a host that cannot read one has no better answer.

## What is open

- `viewer-host` does not yet state one: the tree has no zone reader (`chrono` is marked unmaintained,
  `time`'s local offset refuses a multithreaded process), and a TZif reader with its POSIX footer
  (RFC 8536) is its own piece of work.
- Within one run the offset is one number: `pdf-script`'s `local_timezone_offset_seconds` hook ignores
  the moment it is asked about, so a date a script builds across a daylight-saving change reads the
  run's offset. Carrying a table of transitions is a wire change in `pdf-script`.
