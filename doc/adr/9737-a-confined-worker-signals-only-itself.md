# 9737 — A confined worker signals only itself

Session 3221. Status: **accepted**, built in `crates/pdf-sandbox/src/{lockdown,lockdown_linux}.rs`. Context: review 3208's B01;
`CLAUDE.md` principle 3; ADRs 0888, 1608, 3514.

Every profile admits `tgkill`, because `abort` sends itself a signal with it and a failed allocation must end as `SIGABRT` rather
than as the filter's own kill. The call was admitted for every argument. On a kernel with Landlock's signal scope that is harmless;
on an older one a worker could signal every process of the same user. The confinement was then reported as `Partial`, described as
a gap in future protections only.

- **The filter admits `tgkill` for the worker's own thread group and no other**, under all four profiles. The group is read once,
  before the filter is built, and a confined process starts no other. The set of calls does not change; one of them is narrower.
- **`Partial` names what is missing.** The scopes over signals and abstract sockets are the newest rights this build asks for, so
  a kernel that lacks any right lacks those. The sentence a host prints says so, where it said there was no Landlock domain.
- **The greeting does not change.** Naming each missing right would need the kernel's version on the wire, and nothing would act
  on it: the filter now holds what the scopes hold.

The probe needs no switch that leaves Landlock out. The kernel asks the filter before the call begins, so a process killed by
`SIGSYS` was refused by the filter, and one refused by Landlock ends otherwise and fails the test.
