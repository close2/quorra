# 7101 — A test that counts threads waits for the ones it joined to leave, and a hover waits for its own point

Session 2862. Status: **accepted**. Context: ADRs 3181, 4998, 5014, 5021, 5070, 6805; traps 333, 337.
Code: `viewer-confined`'s `worker::tests` (`JOINED`, `LINGERED`, `superseded`); `viewer-gtk`'s
`confined::tests::pointer::hover`. Tests:
`a_superseded_preparation_stops_and_the_next_is_prepared_after_it`,
`a_link_clicked_through_the_worker_is_followed_as_in_process`.

**The thread count.** The child counted `/proc/self/task` right after joining the later
preparation's thread, and CI runs 49020463081 and 49026922189 read one thread too many. ADR 3181
already established why: `join` returns when the kernel clears the thread's id word in `exit_mm`,
and the task leaves `/proc` only later, in `exit_notify`. A probe (`spawn`, `join`, count at once)
found the joined thread still listed in 547 of 20 000 joins idle and 4 465 of 5 000 pinned beside
eight busy loops. The worker is right and the test was wrong. Each preparation thread now records
its tid from `/proc/thread-self` (only in the counting child), and the child waits until exactly
those tids have gone before it counts. That wait would also outlast a thread the worker dropped
without joining, since such a thread sleeps out its one-second linger. So each entry also records
whether the lingering thread's destructor had finished when that preparation began, and the test
asserts the later one found it finished. Only a join orders that destructor before the next
preparation. With that, the count after the wait still catches a leak.

**The hover.** `hover` returned once the window was idle and its `heard` answer named the point.
On a display shared with other tests, a leave can arrive after that answer. It clears the window's
`pointer`, so `under` is `Nothing` while `heard` still names the point. Reproduced in 2 of 20 runs
pinned beside busy loops on a display where GTK tests opened and closed windows. `hover` now
requires both: the window holds the test's point and has heard about it. Otherwise it points again.
The window is right to follow the display, so no product code changes.

**Not changed: `viewer-ui`'s floating window under a running loop.** It failed once, in round
2845's recheck. That script piped nextest through `grep`, so the child's message was not kept.
Fifty pinned runs on a loaded display passed, and reading the child found no step that reads the
clip's wall clock between two turns. A change made without the failure would be a guess. The next
failure's message decides it.
