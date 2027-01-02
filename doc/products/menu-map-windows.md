# The menus of our window on Windows

The reasons are in ADRs [10750](../adr/10750-one-list-of-commands-and-each-system-s-own-way-to-hold-it.md) to 10761; what the products do in [`menus-compared.md`](menus-compared.md); what ours has, with file and line, in [`our-windows.md`](our-windows.md). By round 3458, 2026-12-28. **Status: taken by the owner on 2026-12-28 (`doc/questions/A2948`), first the entries of the smaller [plan](plan.md); nothing of it is built.** The ribbon, which holds the same entries, is in [`ribbon.md`](ribbon.md).

## What Windows asks for

| the rule | where it is said | what follows here |
|---|---|---|
| a menu bar at the top of the window, for a program with several menus of its own | <https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/menus> | a `MenuBar`, shown in the plain form, *Menu Bar* in View hides it and F9 or Alt brings it back |
| the commands used most in a bar, the rest behind its dots; near the top on a large screen | <https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/command-bar> | one `CommandBar`: the row below |
| tabs may stand in the title bar, and a search box in its middle | <https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design> | documents as tabs there; *Find a Command…* at the right of the row, so that the two do not fight for one place |
| commands for what is marked as a small row, more of them beneath | <https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/menus-and-context-menus> | `CommandBarFlyout` at marked words |
| settings last behind the dots or at the foot of the navigation, four or five in all, *About* at their foot | <https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings> | *Settings…* at the foot of File **and** behind the dots; we have more than five, grouped into six pages |

Two forms (ADR 11127). First the ribbon: title bar with tabs · line of tabs · body. In the plain form: title bar with tabs · menu bar · row · task bar if one is chosen · message line if there is something to say · panel at the left, page.

How the state is said: **there**; **there elsewhere** (in another menu, or by a key only); **missing in this window only** (another window of ours has it);
**missing, though beneath it is there** (the program can do it, no window offers it); **missing beneath** (nothing in the program does it). A dot is a line between groups.

The window shows the shared table's menus, the plain row of tools, a find bar, *Open…* and *Save a Copy…* (`hosts/windows/Quorra.App/Menus.cs`, `Tools.cs`, `Find.cs`; ADRs [11172](../adr/11172-the-windows-window-shows-the-one-table-of-commands.md) and [11173](../adr/11173-the-row-of-tools-crosses-the-c-interface-as-places.md)). The columns *ours today* and *key today* below, and the count, are the reading before that, when it had three buttons, a list of panels, and keys.

Since ADRs [11272](../adr/11272-the-line-above-the-page-crosses-the-c-interface.md) to [11275](../adr/11275-the-windows-window-keeps-its-settings-in-the-same-file.md) it has what the other windows have of these, too: the line above the page with *Hide It* and *Notices*, the turned view with its fields, empty lists in the panel that say why, and its size, tools, page layout and levels kept in one file (`hosts/windows/Quorra.App/MessageLine.cs`, `Notices.cs`, `Panels.cs`, `Stated.cs`). It has no strip of tabs yet.

Since ADRs [11320](../adr/11320-on-windows-a-save-takes-the-file-s-name-as-elsewhere.md) to [11323](../adr/11323-the-bar-of-a-task-stands-over-the-room-above-the-page.md) it saves into the file as the others do, offers after a crash what was not saved, lists *What I Changed*, says what *Undo* and *Redo* will do, and has the bar of a task over the page, which stays where it is. The rows of these below are as they are now.

Since ADRs [11386](../adr/11386-a-value-that-changes-under-its-control-is-owed.md) to [11389](../adr/11389-a-dialogue-that-is-a-list-crosses-as-its-words-and-one-answer.md) a field shows at once what *Undo* and *Redo* did to it, *Go to Page…* puts the keyboard into the page's field and brings back a hidden row for it, *About* is a panel to type in, *Save a Clean Copy…* has its three ticks, and *Earlier States…* and *Show the Signed Version* open what they name, to be read, under a name that says what it is (`Lists.cs`, `Panels.cs`). There being no strip of tabs, *Close Tab* and *Next Document* go back.

Since ADR [11419](../adr/11419-the-settings-cross-the-c-interface-as-the-list-they-are.md) *Settings…* and *What This Document May Do…* are the dialogues the other windows have, and show at once what another window changed (`Settings.cs`, `SettingsWatch.cs`).

Since ADR [11420](../adr/11420-a-password-crosses-the-c-interface-line-by-line-and-is-wiped.md) *Save a Copy with a Password…* and *Save a Copy without a Password…* ask as the other windows do (`Lists.cs`, `Secrets.cs`).
Since ADR [11549](../adr/11549-the-steps-of-a-list-cross-the-c-interface-as-the-same-act-again.md) *Save a Copy for Certain People…* asks as they do too, step by step (`Lists.cs`).

Since ADR [11421](../adr/11421-the-box-of-a-note-and-the-bar-cross-the-c-interface-as-two-records.md) a note is written, answered and marked in its box on the page, and a small bar comes beside words that were marked (`NoteBox.cs`, `MarkedBar.cs`).

Since ADR [11422](../adr/11422-the-list-of-comments-crosses-the-c-interface-row-by-row.md) the panel has the list of every comment, with its search, the switch that draws the others pale on the page, and what is done to one or several at once (`CommentsPanel.cs`). Its rows have no menu of their own yet: *Reply*, *Done* and *Delete* are buttons over them.

Since ADR [11513](../adr/11513-the-finds-cross-the-c-interface-as-the-comments-do.md) the panel has *Finds*, every place of the words in the find bar by page (`FindsPanel.cs`), and the bar has the two switches, *List* and the number in the whole document (`Find.cs`). In a narrow window the bar has a second line.

## The menus

A letter alone keeps the meaning it has today (ADR 10756); the column *key* names the system's own chord, or where it has none the one most programs share, *key today* what works now. Where both stand, both will work.

### File

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Open… |  | Ctrl+O | there, with the system's dialogue | Ctrl+O | ADR 11172, 11173 |
| Open Recent… | the files with when and in which folder, in a dialogue; *Forget This File* |  | there; not seen on Windows yet. The menu of the taskbar button holds the same files |  | ADR 10978, 11402, 11442, 11444 |
| Reopen Closed Tab |  | Ctrl+Shift+T | there | Ctrl+Shift+T | ADR 10978, 11404 |
| Open What Was Open Last Time |  |  | there; nothing of how it looks was seen on Windows yet |  | ADR 10978, 11402 |
| Remembered Files ▸ | Remember Files; Forget This File; Forget All Files |  | there |  | ADR 11402 |
| · | | | | | |
| Save |  | Ctrl+S | there | Ctrl+S; into the file or beside it, asked once | ADR 10842, 11288 |
| Save a Copy… |  | Ctrl+Shift+S | there | Ctrl+Shift+S | ADR 10842, 11290 |
| Save Goes ▸ | Into This File; Beside It |  | there |  | ADR 11288, 11320 |
| Save a Clean Copy… |  |  | there, with its three ticks |  | ADR 10842, 11329, 11330, 11389 |
| Save a Copy with a Password… |  |  | there |  | ADR 10974, 11370, 11373, 11375, 11420 |
| Save a Copy for Certain People… |  |  | there |  | ADR 10974, 11547, 11548, 11549 |
| Save a Copy without a Password… |  |  | there; dimmed with its reason for a document that opened without one |  | ADR 10974, 11370, 11373, 11375, 11420 |
| Export ▸ | Pages as Pictures…; Text as…; Tables…; Comments as a List… |  | missing in every window; beneath it is there (pictures: beneath; text, tables, list: nothing) |  | ADR 10963, 10964, 10958 |
| · | | | | | |
| Print… |  | Ctrl+P | there elsewhere: the key shows a preview; choosing a printer is missing in this window only | Ctrl+P | ADR 11061, 11067 |
| Print Several… |  |  | missing beneath |  | ADR 11068 |
| · | | | | | |
| Details… |  | Ctrl+D | there elsewhere: panel *About*, where title, author, subject and keywords are typed | O, panel *About* | ADR 11062, 10837, 10990, 11388 |
| Show in File Explorer |  |  | missing beneath |  |  |
| Next Document |  | Ctrl+Tab | there elsewhere: by its key only | Ctrl+Tab |  |
| Close Tab |  | Ctrl+W | there elsewhere: by its key only | Ctrl+W |  |
| Settings… |  | Ctrl+, | there: five pages | Ctrl+,, Ctrl+Shift+P | ADR 10754, 11346, 11419 |
| Quit |  | Alt+F4 | missing; beneath only partly: closing the last tab ends the program |  |  |

### Edit

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Undo |  | Ctrl+Z | there; says what it will do | Z | ADR 10840, 11322 |
| Redo |  | Ctrl+Y, Ctrl+Shift+Z | there; says what it will do | Y | ADR 10840, 11322 |
| What I Changed |  |  | there: a list in the panel |  | ADR 10840, 11322 |
| · | | | | | |
| Cut |  | Ctrl+X | missing beneath |  | ADR 10841 |
| Copy |  | Ctrl+C | there elsewhere: by its key only | Ctrl+C |  |
| Copy as ▸ | Table; Picture; Text without Line Breaks |  | missing; beneath only partly: a picture: beneath |  | ADR 10963, 10964 |
| Paste |  | Ctrl+V | missing beneath |  | ADR 10841 |
| Paste in the Same Place |  | Ctrl+Shift+V | missing beneath |  | ADR 10841 |
| Delete |  | Del | there elsewhere: by its key only | Del |  |
| Select All |  | Ctrl+A | there elsewhere: by its key only | A |  |
| Clear the Selection |  | Esc | there elsewhere: by its key only | Esc |  |
| · | | | | | |
| Find… |  | Ctrl+F | there | Ctrl+F | ADR 10982 |
| Find Next |  | F3, Ctrl+G | there |  | ADR 10982 |
| Find Previous |  | Shift+F3, Ctrl+Shift+G | there |  | ADR 10982 |
| Find in a Folder… |  | Ctrl+Shift+F | missing beneath |  | ADR 10982 |
| Replace… |  | Ctrl+H | missing beneath |  | ADR 10806 |
| · | | | | | |
| Edit Page Text |  | Ctrl+E | missing beneath |  | ADR 10800 |
| Add Text to the Page |  |  | missing beneath |  | ADR 10805 |
| Add a Picture… |  |  | missing beneath |  | ADR 10811 |
| Move or Resize |  | E | there elsewhere: by its key | E | ADR 10810 |
| Link… |  | Ctrl+K | missing beneath |  | ADR 10818 |
| Crop |  |  | missing beneath |  | ADR 10824 |
| Black Out… |  |  | there elsewhere: in *Find a Command…*, and in the menu of a right click |  | ADR 10954, 11410 |
| Black Out Every Place… |  |  | there elsewhere: in *Find a Command…* |  | ADR 10955, 11412 |
| Take Out What Is Marked… |  |  | there elsewhere: in *Find a Command…*, and as *Take Them Out…* on the line above the page while marks stand |  | ADR 10954, 11411, 11451, 11495 |
| Discard the Marks |  |  | there elsewhere: in *Find a Command…*, and on the line above the page while marks stand |  | ADR 11411 |
| Black Out With ▸ | Black; White; Grey |  | there elsewhere: in *Find a Command…* |  | ADR 11410 |
| Check Spelling… |  | F7 | missing beneath |  | ADR 10807 |

### View

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Zoom In |  | Ctrl++ | there elsewhere: by its key only | + |  |
| Zoom Out |  | Ctrl+− | there elsewhere: by its key only | − |  |
| Actual Size |  | Ctrl+1 | there |  |  |
| Fit Page |  | Ctrl+0 | there elsewhere: by its key only | 0 |  |
| Fit Width |  | Ctrl+2 | there |  |  |
| Fit Fields |  |  | there elsewhere: by its key only | W |  |
| · | | | | | |
| Page Layout ▸ | Single Page; Continuous; Two Pages; Two Pages, Continuous; Two Pages, Cover Alone; Two Pages, Cover Alone, Continuous; Right to Left; Next Page Layout |  | there elsewhere: by its key only | L, one after the other |  |
| Rotate View ▸ | Left; Right; As in the File |  | there |  | ADR 10753, 11248 |
| Page Colours ▸ | as Written; Dark; Sepia; as the System |  | missing beneath |  | ADR 10979 |
| As Text |  |  | missing beneath |  | ADR 10980 |
| Split ▸ | Side by Side; Top and Bottom; Scroll Together; End |  | missing beneath |  | ADR 10981 |
| Compare with… |  |  | missing beneath |  | ADR 10950, 10951 |
| Read Aloud |  |  | missing beneath |  | ADR 10973 |
| · | | | | | |
| Side Panel |  | F4 | there | O |  |
| Panel ▸ | Contents, Pages, Comments, Finds, Signatures, Layers, Files, Read, Things, About |  | there elsewhere: by its key only | tabs of the panel | ADR 10758, 11378, 11422, 11513 |
| All Pages |  |  | there; it shows the panel, the grid is missing in this window |  | ADR 11748 |
| Tool Bar |  |  | there |  | ADR 10752 |
| Tools ▸ | Large with Words; Small in One Row; Fold the Tools Away | Ctrl+F1 folds | there |  | ADR 11188 |
| Menu Bar |  | F9 | missing beneath |  | ADR 10750 |
| Signature Layer |  |  | there |  | ADR 11102, 11427 |
| Show Hidden Notices |  |  | there |  | ADR 11528 |
| · | | | | | |
| Print Preview Aids ▸ | Simulate the Separations; Page Boundary Guidelines; Substitute for Missing Fonts |  | there elsewhere: two by key; the substitute is missing in this window only | Shift+S; B |  |
| Stop Drawing |  | Esc | there elsewhere: by its key only | Esc while the bar warns |  |
| Present |  | F5 | there elsewhere: by its key only | P |  |
| Full Screen |  | F11 | missing beneath: only the presentation fills the screen today |  |  |

### Go

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Next Page |  | Page Down | there elsewhere: by its key only | Right, Page Down, Space |  |
| Previous Page |  | Page Up | there elsewhere: by its key only | Left, Page Up |  |
| First Page |  | Ctrl+Home | there elsewhere: by its key only | Home |  |
| Last Page |  | Ctrl+End | there elsewhere: by its key only | End |  |
| Go to Page… |  | Ctrl+Shift+N | there: the keyboard goes into the page's field |  | ADR 10757, 11312, 11388 |
| · | | | | | |
| Back |  | Alt+Left | there, and an arrow in the row | Shift+Left | ADR 11312 |
| Forward |  | Alt+Right | there, and an arrow in the row | Shift+Right | ADR 11312 |
| Follow the Link |  |  | there |  | ADR 11212 |
| Next Field |  | Tab | there elsewhere: by its key only | Tab |  |
| Previous Field |  | Shift+Tab | there elsewhere: by its key only | Shift+Tab |  |
| Next Change |  | F8 | missing beneath |  | ADR 10950 |

### Comment

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Highlight |  | H | there elsewhere: by its key only | H; in Edit |  |
| Underline |  | U | there |  | ADR 10829 |
| Wavy Underline |  | J | there | J; in Comment | ADR 10829, 11355 |
| Strike Out |  | K | there elsewhere: by its key only | K; in Edit |  |
| Suggest Changes |  |  | missing beneath |  | ADR 10829 |
| · | | | | | |
| Note |  | N | there | N; in Comment | ADR 10829, 11354, 11421 |
| Text Box |  | T | there elsewhere: by its key only | T; in Edit | ADR 10831 |
| Draw ▸ | Pen; Line; Arrow; Box; Ellipse; Polygon; Cloud; Callout; Eraser |  | missing beneath |  | ADR 10828 |
| Stamp ▸ | own stamps; Keep as Stamp… |  | missing beneath |  | ADR 10830 |
| Attach a File to a Page… |  |  | there elsewhere: a button in the window | Ctrl+Shift+D; in Edit |  |
| Measure ▸ | Distance; Path; Area; Count; Set the Scale… | M | there elsewhere: by its key only | M; in View | ADR 10976 |
| · | | | | | |
| Reply |  |  | there | in Comment | ADR 10832, 11354, 11421 |
| Done |  |  | there | in Comment | ADR 10832, 11356, 11421 |
| Next Comment |  |  | there |  | ADR 10832, 11489 |
| Previous Comment |  |  | there |  | ADR 10832, 11489 |
| Mark As ▸ | Accepted; Rejected; Cancelled; Undecided; Ticked; Not Ticked |  | there | in Comment | ADR 11356, 11421 |
| My Tools |  |  | missing beneath |  | ADR 10831 |
| Save My Comments… |  |  | missing beneath |  | ADR 10959 |
| Add Comments from Files… |  |  | missing beneath |  | ADR 10959 |

### Pages

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Insert ▸ | from a File…; Empty Page; from the Clipboard | Ctrl+Shift+I | missing in every window; beneath it is there (from a file: beneath) |  | ADR 10823 |
| Duplicate Page |  |  | there |  | ADR 10822, 11675 |
| Move… |  |  | missing in every window; beneath it is there |  | ADR 10822 |
| Delete Pages |  | Ctrl+Shift+D | there | Ctrl+Shift+D | ADR 10822, 11675 |
| Choose Pages ▸ | Every Page; Odd Pages; Even Pages; Pages of the Same Size; Empty Pages; Page Range…; The Other Pages |  | there |  | ADR 10822, 11705 |
| Rotate Pages ▸ | Quarter Left; Quarter Right; Half Way Round |  | there |  | ADR 10822, 11675 |
| Move Page Up |  |  | there |  | ADR 10822, 11675 |
| Move Page Down |  |  | there |  | ADR 10822, 11675 |
| Save These Pages as… |  |  | missing in every window; beneath it is there |  | ADR 10823, 11059 |
| Replace This Page… |  |  | missing beneath |  | ADR 10826 |
| Lay a Page Over… |  |  | missing beneath |  | ADR 10826 |
| · | | | | | |
| Crop Pages… |  |  | missing beneath |  | ADR 10824 |
| Page Size… |  |  | missing beneath |  | ADR 10825 |
| Page Numbers in the Panel… |  |  | missing beneath |  | ADR 10827 |
| Running Head and Foot… |  |  | missing beneath |  | ADR 10820 |
| Mark Every Page… |  |  | missing beneath |  | ADR 10821 |

### Form

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Highlight Fields |  |  | missing beneath |  |  |
| Fill a Form without Fields |  |  | missing; beneath only partly: a text box does part of it |  | ADR 10960 |
| Reset the Form |  |  | missing beneath |  |  |
| Import Answers… |  |  | missing; beneath only partly: a document may ask for it; no command does |  | ADR 10961 |
| Export Answers… |  |  | missing; beneath only partly |  | ADR 10961 |
| Collect Form Data… |  |  | missing beneath |  | ADR 10961 |
| · | | | | | |
| Build a Form |  |  | missing beneath |  | ADR 10834 |
| Find the Fields |  |  | missing beneath |  | ADR 10960 |
| Order of the Tab Key |  |  | missing beneath |  | ADR 10835 |

### Sign

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Sign… |  |  | missing beneath |  | ADR 10917 to 10920, 10924 |
| Place to Sign… |  |  | missing beneath |  | ADR 10921 |
| Put My Handwriting Here… |  |  | missing beneath |  | ADR 10925 |
| Sign Several… |  |  | missing beneath |  | ADR 10923 |
| · | | | | | |
| Is This Signed? |  |  | there elsewhere: notes and the panel *About*; the entry is dimmed with its reason |  | ADR 11107, 11428, 10900, 10903 |
| Show the Signed Version |  | Shift+O | there, and in the menu over a signature | Shift+O, in Document | ADR 10906 |
| Show the Signed Page | | held: V | there | | ADR 11509 |
| Next Change After Signing | | D | there | | ADR 11508 |
| Previous Change After Signing | | Shift+D | there | | ADR 11508 |
| Ask the Issuers ▸ | Fetch the Trusted Lists; Fetch the Revocation Status; Save What Was Fetched |  | there elsewhere: by its key only | Shift+T; Shift+R; Ctrl+Shift+R; in Document | ADR 10912, 10914 |
| Copy the Full Report |  |  | missing; beneath only partly |  | ADR 10916 |

### Document

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Combine… |  |  | missing in every window; beneath it is there |  | ADR 10967, 11058 |
| Split… |  |  | missing in every window; beneath it is there |  | ADR 11057 |
| Make Smaller… |  |  | missing in this window only; the interface to C has it |  | ADR 11056, 11588 |
| Recognise Text… |  |  | missing beneath |  | ADR 10952 |
| Make an Archive Copy… |  | Shift+A | there elsewhere: by its key only, *Choose the Archive Kind…* beside it, until the choice stands in its dialogue | Shift+A; Ctrl+Shift+A | ADR 11053 |
| Stop the Conversion |  | Shift+Esc | there elsewhere: by its key only | Shift+Esc |  |
| Check… |  |  | missing; beneath only partly |  | ADR 10970, 10971, 11055 |
| · | | | | | |
| Attach a File… |  |  | there | Ctrl+D; in Edit | ADR 10838 |
| Remove an Attached File… |  |  | there elsewhere: a button in the window | Ctrl+Del; in Edit |  |
| What Else Is in This File… |  |  | missing; beneath only partly |  | ADR 10956 |
| Earlier States… |  |  | there |  | ADR 10842, 11071, 11332, 11389 |
| Open as a Folder |  |  | missing in every window; beneath it is there |  | ADR 11070 |
| · | | | | | |
| What This Document May Do… | a row for each thing a document forbids: Allow Anyway, Obey the Document, Ask Me, Allow with a Warning | R | there elsewhere: button *Permissions* | R, and a menu for each question | ADR 10754 |
| My Tasks ▸ | tasks kept from a dialogue |  | missing beneath |  | ADR 11050 |

### Help

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Find a Command… |  | Alt+Q | there |  | ADR 10751, 11166 |
| Keys |  | Shift+F1 | missing beneath: a list of keys |  | ADR 10756 |
| Quorra Help |  | F1 | missing beneath |  | ADR 10751 |
| Notices |  |  | there: what the window has said, the newest first |  | ADR 10759, 11272 |
| Third-Party Notices |  |  | there |  |  |
| About Quorra |  |  | missing beneath |  | ADR 10989 |

## The row

| in the row, in this order | what it is | ours today |
|---|---|---|
| Side Panel | switch | there |
| Back, Forward | buttons | there |
| page number | field: type a number or the page's own name (*iv*, *A-3*), Enter; "of 212" beside it | there |
| Previous Page, Next Page | buttons | there |
| Zoom Out, Zoom In | buttons | there |
| zoom | field with a list: Fit Page, Fit Width, Actual Size, 50 to 400 % | there |
| Highlight, Note, Text Box | buttons; the last one used stays in the hand on a double click | missing in the row |
| Find… | button or field | there |
| the task | choice: Read, Comment, Edit, Pages, Form, Sign, Document | missing beneath |
| Save, Print… | buttons | there elsewhere: by its key |

## The bar of a task

| task | what its bar holds | described in |
|---|---|---|
| Read | no bar | |
| Comment | Highlight, Underline, Strike Out, Suggest Changes, Note, Text Box, Draw ▸, Stamp ▸, Measure ▸, My Tools; look of the tool in the hand | ADR 10828 to 10831 |
| Edit | Edit Page Text, Add Text to the Page, Add a Picture…, Move or Resize, Link…, Crop, Black Out…; look of what is held | ADR 10800 to 10818, 10954 |
| Pages | the grid instead of the page: Insert ▸, Rotate Pages ▸, Delete Pages, Save These Pages as…, Split…, Crop Pages… | ADR 10822 to 10827 |
| Form | Highlight Fields, Fill a Form without Fields, Import, Export; Build a Form shows the kinds of field | ADR 10834, 10835, 10960 |
| Sign | Sign…, Place to Sign…, Put My Handwriting Here… | ADR 10917 to 10926 |
| Document | Combine…, Split…, Make Smaller…, Recognise Text…, Make an Archive Copy…, Check… | ADR 10967, 11053 to 11057 |

All bars are missing today; the tools that exist are reached as the tables above say. ADR 10752: a bar offers tools and locks nothing. Text can be marked, links followed and fields filled whatever bar is up. Esc puts the tool down, a second Esc the bar away.

## Context menus

Right click, or the menu key opens the menu of what lies under the pointer. **Five of the cases are there** (ADR 11232): the page (*Select All · Note · Text Box · Fit Page · Fit Width · Rotate View Left · Rotate View Right*), marked words (*Copy · Highlight · Underline · Wavy Underline · Strike Out · Note* as small pictures, then *Find… · Black Out…*), a comment (*Reply · Done · Accepted · Rejected · Cancelled · Undecided · Move or Resize · Delete*), a link (*Follow the Link · Delete*) and a field (Windows' own lines, then *Fit Fields*). A tab's *Close Tab* waits for the strip of tabs. The other entries and cases come with their commands and panels. Every entry also stands in a menu above or in its panel, so each has its state from there; entries that make no sense at that place are left out. ADR 10755.

| under the pointer | entries |
|---|---|
| the page, nothing marked | Paste · Select All · — · Note · Text Box · — · Fit Page · Fit Width · Rotate View ▸ |
| marked words | Copy · Copy as ▸ · — · Highlight · Underline · Strike Out · Note · Suggest Changes · — · Link… · Add to Contents · Find in the Document · Black Out… |
| a comment | Reply · Done · Copy Its Words · — · Look… · Keep This Look · Send Back, Bring Forward · — · Delete |
| a link | Follow · Copy the Address · — · Edit… · Delete |
| a field | Cut · Copy · Paste · — · Reset This Field · Fit Fields |
| a signature, signed | Show What It Says · Show the Signed Version · Copy the Full Report · Whom to Believe… |
| a place to sign, empty | Sign… |
| a picture | Copy · Save This Picture… · — · Replace… · Crop · Edit in… · Describe… |
| a thing on the page (held) | Cut · Copy · Delete · — · Line Up ▸ · Do This Everywhere · Put on Other Pages… · Put on Layer ▸ |
| a small page in the panel or the grid | Insert ▸ · Duplicate · Rotate Pages ▸ · Delete Pages · — · Save These Pages as… · Replace This Page… · Crop Pages… · Page Numbers in the Panel… · — · Print… |
| an entry of the contents | Go There · — · Rename · Set to This Place · Add One Beneath · — · Delete |
| a layer | Show · Show Only This · — · Rename · Lock · Print It |
| an attached file | Open · Save as… · — · Replace… · Describe… · Remove |
| a comment in the panel | Reply · Done · Change · Delete; for several Done · Accept · Reject · Delete · four colours (there; ADR 11445). Choosing the row already goes there |
| a tab | Close Tab · Reopen Closed Tab · Open Recent… · Close the Others · — · Show in File Explorer · Copy the Path · Split ▸ |
| a line of the message bar | what the line itself offers, and Hide It |
| the row or the task bar | Change the Row… · Hide the Task Bar |

## Settings

A dialogue over the window with the names of its pages at the left, or above the rows in a narrow window: five pages today (ADR 11419).

| page | setting | ours today | ADR |
|---|---|---|---|
| Opening and View | Open a document: where it was last left · at its own first view · fitted to the window | missing beneath | 10978 |
|  | Page layout for documents that ask for none | there; kept | 10754, 11241, 11419 |
|  | Remember documents: yes, no | there; kept. *Forget All Files* is in the menu File ▸ Remembered Files | 10978, 11402 |
|  | Page colours: as written, dark, sepia, as the system | missing beneath | 10979 |
|  | Draw text without a font in a substitute | there; kept | 4141, 11419 |
| Comments and Forms | Name on comments | there; kept | 4191, 11347 |
|  | Language typed in forms | there; kept | 4991, 11347 |
|  | Check spelling while typing | missing beneath | 10807 |
| What a Document May Do | a row for each thing a document forbids: Allow Anyway, Obey the Document, Ask Me, Allow with a Warning, for documents that say nothing else | there; kept. For one document until it is closed: *What This Document May Do…* | 1145, 11240, 11349, 11419 |
| Signatures | whom to believe; ask issuers; time server | there but for the time server: two folders and what holds where an issuer does not answer; kept | 10910, 10912, 10922, 11419 |
| Keys and Row | letters alone choose tools: yes, no | missing beneath: they always do | 10756 |
|  | a key for each command; what the row holds | missing beneath | 10751, 10756 |
| Language and Memory | language of the window | there elsewhere: `--interface-language` | 10988 |
|  | memory for decoded pictures | there; kept | 4191, 11347 |
|  | save into the file, or beside it | there: asked once, then *Save Goes*; kept | 10842, 11320 |

## Outside the window

The file's own menu in Explorer (ADR 11072), files dropped on the window (they open; on the grid they are inserted), the last files in the menu of the taskbar button (ADR 11444; there, not seen on Windows yet). Started without a document the window shows *Open…*, a place to drop a file and the last files (ADR 11443).
