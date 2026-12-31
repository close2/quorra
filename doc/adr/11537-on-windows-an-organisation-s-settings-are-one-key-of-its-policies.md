# 11537 — On Windows an organisation's settings are one key of its policies, with the names of the file

Status: accepted, 2026-12-31. Builds points 2 to 5 of [10988](10988-settings-are-kept-and-a-company-can-fix-some.md) on Windows, as ADR [11348](11348-an-organisation-s-file-gives-defaults-and-fixes-some.md) does on Linux and macOS.
Code: `viewer_host::kept_settings::company`, `windows_sandbox::machine_policy`.

## The question

ADR 10988 says that on Windows the policy branch of the registry is read into the same names. Which key, how does a value say that it is fixed, and what holds where a value is wrong?

## Decision

1. **One key, `HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Quorra`**, whose values are the lines of the file: the name is what stands before the `=` there, the text what stands after it.

   | name | text | |
   |---|---|---|
   | `page-layout` | `continuous` | a default, which each person may change |
   | `fixed links` | `ask` | fixed |
   | `reason links` | `The network team wants to know.` | what the person reads beneath the row |

   So one description serves both systems, and a group policy can write each of them, since it may give a value any name.
2. **Text (`REG_SZ`) and numbers (`REG_DWORD`) count.** A text stands without quotation marks, because the registry knows where it ends. A value of any other kind says nothing.
3. **Everything after the reading is the same code as for the file**: which value is nearer, what can be fixed, *Set by your organisation* with the reason, and that a document's own restrictions have a default and are never fixed.
   The locked process is no setting here either, so no value switches it off.
4. **A value that says nothing is named and passed over**: *in your organisation's settings, HKEY_LOCAL_MACHINE\…, the value "page-layout" gives page-layout the value "sideways"; it takes …. The rest counts.* A `fixed` one is at its strictest, as in the file.
   A key that is there and cannot be read, or holds more than the 4096 bytes read of a file, holds everything that can be fixed at its strictest. No key is no organisation.
5. **It is read once, before page one**, in the place of the file: a machine without the key pays for one question to the system. The owner agreed to a second source before page one for both (`doc/questions/A2980`).
6. **Whose the key is, is not asked.** For the file it is, because a wrong mode is easily set and a path can lead elsewhere. This branch is the administrator's by the system's own rule, and what lies in it has no path.
7. **The calls are in `windows-sandbox`**, the crate that makes Windows calls for those that forbid `unsafe`, and which `viewer-host` depended on already.

## What this leaves

No template (`.admx`) for the editor of group policies: until there is one, an administrator writes the values by a registry preference or a script.

## Not chosen

*A key for what is fixed and another for defaults*, as browsers have: a second description of the same thing, and two keys to read before page one. *The person's own branch, `HKEY_CURRENT_USER`*: the file is the machine's, and one place answers who fixed it.
*A file under `ProgramData`*: every account may make folders there, and no administrator looks for it there.
