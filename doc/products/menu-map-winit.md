# The menus of the plain window (Linux and Windows), and of the confined one

The reasons are in ADRs [10750](../adr/10750-one-list-of-commands-and-each-system-s-own-way-to-hold-it.md) to 10761; what the products do in [`menus-compared.md`](menus-compared.md); what ours has, with file and line, in [`our-windows.md`](our-windows.md). By round 3458, 2026-12-28. **Status: taken by the owner on 2026-12-28 (`doc/questions/A2948`), first the entries of the smaller [plan](plan.md); nothing of it is built.** The ribbon, which holds the same entries, is in [`ribbon.md`](ribbon.md).

## What this window is

`quorra` draws everything itself: page, cards, sidebar (`crates/viewer-ui/src/bin/quorra/window.rs:1020`). No system lends it a menu, so no system's guideline binds it; on macOS it must have the system's menu bar, and that map is [its own](menu-map-macos.md). `quorra-confined` is the same page with less around it (`crates/viewer-ui/src/bin/quorra-confined/input.rs:396`): it can name no file and opens no second document.

**The proposal** (ADR 10761): no menu bar is drawn. Instead there are three things, each a card of the kind it draws already:

1. **the row**, at the top, hidden by a key;
2. **the list of commands**, Alt+Q or the row's *more*: all entries below, under their headings, each with its key; typing narrows it. It is the menu bar of this window, and read aloud as a list;
3. **the menu under the pointer**, a short card.

The headings and names are those of the other maps, and the keys those of [Windows](menu-map-windows.md).

How the state is said: **there**; **there elsewhere** (in another menu, or by a key only); **missing in this window only** (another window of ours has it);
**missing, though beneath it is there** (the program can do it, no window offers it); **missing beneath** (nothing in the program does it). A dot is a line between groups. For the confined window: *not in this window* means its key answers so.

## The list of commands

A letter alone keeps the meaning it has today (ADR 10756); the column *key* names the system's own chord, or where it has none the one most programs share, *key today* what works now. Where both stand, both will work.

### File

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Open… |  | Ctrl+O | there elsewhere: by its key only | not in this window | Ctrl+O |  |
| Open Recent… | the files with when and in which folder, in a dialogue; *Forget This File* |  | there | dimmed with its reason |  | ADR 10978, 11402 |
| Reopen Closed Tab |  | Ctrl+Shift+T | there | dimmed with its reason | Ctrl+Shift+T | ADR 10978, 11404 |
| Open What Was Open Last Time |  |  | there | dimmed with its reason |  | ADR 10978, 11402 |
| Remembered Files ▸ | Remember Files; Forget This File; Forget All Files |  | there | dimmed with its reason |  | ADR 11402 |
| · | | | | | | |
| Save |  | Ctrl+S | there | there | Ctrl+S; into this file or beside it, asked once | ADR 10842, 11288 |
| Save a Copy… |  | Ctrl+Shift+S | there | there |  | ADR 10842, 11290 |
| Save Goes ▸ | Into This File; Beside It |  | there | there |  | ADR 11288 |
| Save a Clean Copy… |  |  | there | dimmed with its reason |  | ADR 10842, 11329, 11330 |
| Save a Copy with a Password… |  |  | there | dimmed with its reason |  | ADR 10974, 11370, 11373, 11375 |
| Save a Copy for Certain People… |  |  | there | dimmed with its reason |  | ADR 10974, 11547, 11548 |
| Save a Copy without a Password… |  |  | there; dimmed with its reason for a document that opened without one | dimmed with its reason |  | ADR 10974, 11370, 11373, 11375 |
| Export ▸ | Pages as Pictures…; Text as…; Tables…; Comments as a List… |  | missing in every window; beneath it is there (pictures: beneath; text, tables, list: nothing) | missing |  | ADR 10963, 10964, 10958 |
| · | | | | | | |
| Print… |  | Ctrl+P | there elsewhere: by its key only | by its key | Ctrl+P | ADR 11061, 11067 |
| Print Several… |  |  | missing beneath | missing |  | ADR 11068 |
| · | | | | | | |
| Details… |  | Ctrl+D | there elsewhere: panel *About*, where the title, author, subject and keywords are typed | not in this window | O, panel *About* | ADR 11062, 10837, 10990, 11314 |
| Show in File Manager |  |  | missing beneath | missing |  |  |
| Next Document |  | Ctrl+Tab | there elsewhere: by its key only | not in this window | Ctrl+Tab |  |
| Close Tab |  | Ctrl+W | there elsewhere: by its key only | not in this window | Ctrl+W |  |
| Settings… |  | Ctrl+, | there elsewhere: a card, by its key and by *Find a Command…* | a card | Ctrl+, and Ctrl+Shift+P | ADR 10754 |
| Quit |  | Alt+F4 | missing; beneath only partly: closing the last tab ends the program | missing |  |  |

### Edit

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Undo |  | Ctrl+Z | there: in the row of tools | by its key | Ctrl+Z, Z; says what (ADR 11256) | ADR 10840, 11312 |
| Redo |  | Ctrl+Y, Ctrl+Shift+Z | there elsewhere: by its key only | by its key | Ctrl+Shift+Z, Ctrl+Y, Y; says what | ADR 10840 |
| What I Changed |  |  | there elsewhere: *Find a Command…* shows it in the panel, under *About* | not in this window | click, *Back to Here*, *Take This One Out* | ADR 10840, 11280 |
| · | | | | | | |
| Cut |  | Ctrl+X | missing beneath | missing |  | ADR 10841 |
| Copy |  | Ctrl+C | there elsewhere: by its key only | not in this window | Ctrl+C |  |
| Copy as ▸ | Table; Picture; Text without Line Breaks |  | missing; beneath only partly: a picture: beneath | missing |  | ADR 10963, 10964 |
| Paste |  | Ctrl+V | missing beneath | missing |  | ADR 10841 |
| Paste in the Same Place |  | Ctrl+Shift+V | missing beneath | missing |  | ADR 10841 |
| Delete |  | Del | there elsewhere: by its key only | not in this window | Del |  |
| Select All |  | Ctrl+A | there elsewhere: by its key only | by its key | A |  |
| Clear the Selection |  | Esc | there elsewhere: by its key only | by its key | Esc |  |
| · | | | | | | |
| Find… |  | Ctrl+F | there elsewhere: by its key only | not in this window | Ctrl+F | ADR 10982 |
| Find Next |  | F3, Ctrl+G | there elsewhere: in the find line | not in this window |  | ADR 10982 |
| Find Previous |  | Shift+F3, Ctrl+Shift+G | there elsewhere: in the find line | not in this window |  | ADR 10982 |
| Find in a Folder… |  | Ctrl+Shift+F | missing beneath | missing |  | ADR 10982 |
| Replace… |  | Ctrl+H | missing beneath | missing |  | ADR 10806 |
| · | | | | | | |
| Edit Page Text |  | Ctrl+E | missing beneath | missing |  | ADR 10800 |
| Add Text to the Page |  |  | missing beneath | missing |  | ADR 10805 |
| Add a Picture… |  |  | missing beneath | missing |  | ADR 10811 |
| Move or Resize |  | E | there elsewhere: by its key | not in this window | E | ADR 10810 |
| Link… |  | Ctrl+K | missing beneath | missing |  | ADR 10818 |
| Crop |  |  | missing beneath | missing |  | ADR 10824 |
| Black Out… |  |  | there elsewhere: in *Find a Command…*, at marked words and in the menu of a right click | not in this window |  | ADR 10954, 11410 |
| Black Out Every Place… |  |  | there elsewhere: in *Find a Command…* | not in this window |  | ADR 10955, 11412 |
| Take Out What Is Marked… |  |  | there elsewhere: in *Find a Command…* | not in this window |  | ADR 10954, 11411, 11451 |
| Discard the Marks |  |  | there elsewhere: in *Find a Command…* | not in this window |  | ADR 11411 |
| Black Out With ▸ | Black; White; Grey |  | there elsewhere: in *Find a Command…* | not in this window |  | ADR 11410 |
| Check Spelling… |  | F7 | missing beneath | missing |  | ADR 10807 |

### View

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Zoom In |  | Ctrl++ | there elsewhere: by its key only | by its key | + |  |
| Zoom Out |  | Ctrl+− | there elsewhere: by its key only | by its key | − |  |
| Actual Size |  | Ctrl+1 | there | missing |  |  |
| Fit Page |  | Ctrl+0 | there elsewhere: by its key only | by its key | 0 |  |
| Fit Width |  | Ctrl+2 | there, in the list of sizes | missing |  |  |
| Fit Fields |  |  | missing in this window only: it says that its fields fit already | not in this window | W |  |
| · | | | | | | |
| Page Layout ▸ | Single Page; Continuous; Two Pages; Two Pages, Continuous; Two Pages, Cover Alone; Two Pages, Cover Alone, Continuous; Right to Left; Next Page Layout |  | there elsewhere: by its key only | not in this window | L, one after the other |  |
| Rotate View ▸ | Left; Right; As in the File |  | there elsewhere: in *Find a Command…* and the menu of a right click | there elsewhere: in *Find a Command…* |  | ADR 10753, 11248 |
| Page Colours ▸ | as Written; Dark; Sepia; as the System |  | missing beneath | missing |  | ADR 10979 |
| As Text |  |  | missing beneath | missing |  | ADR 10980 |
| Split ▸ | Side by Side; Top and Bottom; Scroll Together; End |  | missing beneath | missing |  | ADR 10981 |
| Compare with… |  |  | missing beneath | missing |  | ADR 10950, 10951 |
| Read Aloud |  |  | missing beneath | missing |  | ADR 10973 |
| · | | | | | | |
| Side Panel |  | F4 | there elsewhere: by its key only | not in this window | O |  |
| Panel ▸ | Contents, Pages, Comments, Finds, Signatures, Layers, Files, Read, Things, About |  | there elsewhere: by its key only | not in this window | tabs of the panel | ADR 10758 |
| All Pages |  |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 11748 |
| Tool Bar |  |  | there, by *Find a Command…* | missing |  | ADR 11297 |
| Tools ▸ | Large with Words; Small in One Row; Fold the Tools Away | Ctrl+F1 folds | not in this window: it has the small form alone | missing |  | ADR 11297 |
| Signature Layer |  |  | there | dimmed with its reason |  | ADR 11102, 11427 |
| Show Hidden Notices |  |  | there | dimmed with its reason |  | ADR 11528 |
| · | | | | | | |
| Print Preview Aids ▸ | Simulate the Separations; Page Boundary Guidelines; Substitute for Missing Fonts |  | there elsewhere: two by key; the substitute is missing in this window only | not in this window | Shift+S; B |  |
| Stop Drawing |  | Esc | there elsewhere: by its key only | by its key | Esc while the bar warns |  |
| Present |  | F5 | there elsewhere: by its key only | not in this window | P |  |
| Full Screen |  | F11 | missing beneath: only the presentation fills the screen today | missing |  |  |

### Go

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Next Page |  | Page Down | there elsewhere: by its key only | by its key | Right, Page Down, Space |  |
| Previous Page |  | Page Up | there elsewhere: by its key only | by its key | Left, Page Up |  |
| First Page |  | Ctrl+Home | there elsewhere: by its key only | by its key | Home |  |
| Last Page |  | Ctrl+End | there elsewhere: by its key only | by its key | End |  |
| Go to Page… |  | Ctrl+Shift+N | there: it puts the keyboard into the page field | missing | the page field | ADR 10757, 11312 |
| · | | | | | | |
| Back |  | Alt+Left | there elsewhere: by its key only | by its key | Shift+Left |  |
| Forward |  | Alt+Right | there elsewhere: by its key only | by its key | Shift+Right |  |
| Follow the Link |  |  | there elsewhere: in Find a Command and the menu of a right click | there elsewhere: in Find a Command |  | 11212 |
| Next Field |  | Tab | there elsewhere: by its key only | by its key | Tab |  |
| Previous Field |  | Shift+Tab | there elsewhere: by its key only | by its key | Shift+Tab |  |
| Next Change |  | F8 | missing beneath | missing |  | ADR 10950 |

### Comment

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Highlight |  | H | there elsewhere: by its key only | by its key | H; in Edit |  |
| Underline |  | U | there | missing |  | ADR 10829 |
| Wavy Underline |  | J | there, in the list and by the right button | not in this window | J; in Comment | ADR 10829, 11355 |
| Strike Out |  | K | there elsewhere: by its key only | by its key | K; in Edit |  |
| Suggest Changes |  |  | missing beneath | missing |  | ADR 10829 |
| · | | | | | | |
| Note |  | N | there, in the list and by the right button | not in this window | N; in Comment | ADR 10829, 11354 |
| Text Box |  | T | there elsewhere: by its key only | not in this window | T; in Edit | ADR 10831 |
| Draw ▸ | Pen; Line; Arrow; Box; Ellipse; Polygon; Cloud; Callout; Eraser |  | missing beneath | missing |  | ADR 10828 |
| Stamp ▸ | own stamps; Keep as Stamp… |  | missing beneath | missing |  | ADR 10830 |
| Attach a File to a Page… |  |  | there, in the list | not in this window | Ctrl+Shift+D; in Edit |  |
| Measure ▸ | Distance; Path; Area; Count; Set the Scale… | M | there elsewhere: by its key only | by its key | M; in View | ADR 10976 |
| · | | | | | | |
| Reply |  |  | there, in the list and by the right button | not in this window | in Comment | ADR 10832, 11354 |
| Done |  |  | there, in the list and by the right button | not in this window | in Comment | ADR 10832, 11356 |
| Next Comment |  |  | there | missing |  | ADR 10832, 11489 |
| Previous Comment |  |  | there | missing |  | ADR 10832, 11489 |
| Mark As ▸ | Accepted; Rejected; Cancelled; Undecided; Ticked; Not Ticked |  | there, in the list and by the right button | not in this window | in Comment | ADR 11356 |
| My Tools |  |  | missing beneath | missing |  | ADR 10831 |
| Save My Comments… |  |  | missing beneath | missing |  | ADR 10959 |
| Add Comments from Files… |  |  | missing beneath | missing |  | ADR 10959 |

### Pages

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Insert ▸ | from a File…; Empty Page; from the Clipboard | Ctrl+Shift+I | missing in every window; beneath it is there (from a file: beneath) | missing |  | ADR 10823 |
| Duplicate Page |  |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 10822, 11675 |
| Move… |  |  | missing in every window; beneath it is there | missing |  | ADR 10822 |
| Delete Pages |  | Ctrl+Shift+D | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* | Ctrl+Shift+D | ADR 10822, 11675 |
| Choose Pages ▸ | Every Page; Odd Pages; Even Pages; Pages of the Same Size; Empty Pages; Page Range…; The Other Pages |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 10822, 11705 |
| Rotate Pages ▸ | Quarter Left; Quarter Right; Half Way Round |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 10822, 11675 |
| Move Page Up |  |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 10822, 11675 |
| Move Page Down |  |  | there elsewhere: in *Find a Command…* | there elsewhere: in *Find a Command…* |  | ADR 10822, 11675 |
| Save These Pages as… |  |  | missing in every window; beneath it is there | missing |  | ADR 10823, 11059 |
| Replace This Page… |  |  | missing beneath | missing |  | ADR 10826 |
| Lay a Page Over… |  |  | missing beneath | missing |  | ADR 10826 |
| · | | | | | | |
| Crop Pages… |  |  | missing beneath | missing |  | ADR 10824 |
| Page Size… |  |  | missing beneath | missing |  | ADR 10825 |
| Page Numbers in the Panel… |  |  | missing beneath | missing |  | ADR 10827 |
| Running Head and Foot… |  |  | missing beneath | missing |  | ADR 10820 |
| Mark Every Page… |  |  | missing beneath | missing |  | ADR 10821 |

### Form

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Highlight Fields |  |  | missing beneath | missing |  |  |
| Fill a Form without Fields |  |  | missing; beneath only partly: a text box does part of it | missing |  | ADR 10960 |
| Reset the Form |  |  | missing beneath | missing |  |  |
| Import Answers… |  |  | missing; beneath only partly: a document may ask for it; no command does | missing |  | ADR 10961 |
| Export Answers… |  |  | missing; beneath only partly | missing |  | ADR 10961 |
| Collect Form Data… |  |  | missing beneath | missing |  | ADR 10961 |
| · | | | | | | |
| Build a Form |  |  | missing beneath | missing |  | ADR 10834 |
| Find the Fields |  |  | missing beneath | missing |  | ADR 10960 |
| Order of the Tab Key |  |  | missing beneath | missing |  | ADR 10835 |

### Sign

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Sign… |  |  | missing beneath | missing |  | ADR 10917 to 10920, 10924 |
| Place to Sign… |  |  | missing beneath | missing |  | ADR 10921 |
| Put My Handwriting Here… |  |  | missing beneath | missing |  | ADR 10925 |
| Sign Several… |  |  | missing beneath | missing |  | ADR 10923 |
| · | | | | | | |
| Is This Signed? |  |  | there | dimmed with its reason |  | ADR 11107, 11428, 10900, 10903 |
| Show the Signed Version |  | Shift+O | there elsewhere: by its key only | not in this window | Shift+O, in Document | ADR 10906 |
| Show the Signed Page | | held: V | there | dimmed with its reason | | ADR 11509 |
| Next Change After Signing | | D | there | dimmed with its reason | | ADR 11508 |
| Previous Change After Signing | | Shift+D | there | dimmed with its reason | | ADR 11508 |
| Ask the Issuers ▸ | Fetch the Trusted Lists; Fetch the Revocation Status; Save What Was Fetched |  | there elsewhere: by its key only | not in this window | Shift+T; Shift+R; Ctrl+Shift+R; in Document | ADR 10912, 10914 |
| Copy the Full Report |  |  | missing; beneath only partly | missing |  | ADR 10916 |

### Document

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Combine… |  |  | missing in every window; beneath it is there | missing |  | ADR 10967, 11058 |
| Split… |  |  | missing in every window; beneath it is there | missing |  | ADR 11057 |
| Make Smaller… |  |  | there | dimmed with its reason |  | ADR 11056, 11586, 11587 |
| Recognise Text… |  |  | missing beneath | missing |  | ADR 10952 |
| Make an Archive Copy… |  | Shift+A | there elsewhere: by its key only, *Choose the Archive Kind…* beside it, until the choice stands in its dialogue | by its key | Shift+A; Ctrl+Shift+A | ADR 11053 |
| Stop the Conversion |  | Shift+Esc | there elsewhere: by its key only | by its key | Shift+Esc |  |
| Check… |  |  | missing; beneath only partly | missing |  | ADR 10970, 10971, 11055 |
| · | | | | | | |
| Attach a File… |  |  | there, in the list | not in this window | Ctrl+D; in Edit | ADR 10838 |
| Remove an Attached File… |  |  | there elsewhere: by its key only | not in this window | Ctrl+Del; in Edit |  |
| What Else Is in This File… |  |  | missing; beneath only partly | missing |  | ADR 10956 |
| Earlier States… |  |  | there | dimmed with its reason |  | ADR 10842, 11071, 11332 |
| Open as a Folder |  |  | missing in every window; beneath it is there | missing |  | ADR 11070 |
| · | | | | | | |
| What This Document May Do… | a row for each thing it forbids: As in Settings, Allow Anyway, Obey the Document, Ask Me, Allow with a Warning | R | there elsewhere: a card, by its key | by its key | R | ADR 10754 |
| My Tasks ▸ | tasks kept from a dialogue |  | missing beneath | missing |  | ADR 11050 |

### Help

| entry | opens | key | ours today | confined | key today | described in |
|---|---|---|---|---|---|---|
| Find a Command… |  | Alt+Q | there; the menu of a right click on the page leads to it | there | Alt+Q | ADR 10751, 11166 |
| Keys |  | Shift+F1 | missing beneath: a list of keys | missing |  | ADR 10756 |
| Quorra Help |  | F1 | missing beneath | missing |  | ADR 10751 |
| Notices |  |  | there, in the list | missing |  | ADR 10759, 11213 |
| Third-Party Notices |  |  | there, in the list | not in this window | ? |  |
| About Quorra |  |  | missing beneath | missing |  | ADR 10989 |

## The row

| in the row, in this order | what it is | ours today |
|---|---|---|
| Side Panel | switch | there |
| Back, Forward | buttons | there |
| page number | field: type a number or the page's own name (*iv*, *A-3*), Enter; "of 212" beside it | there |
| Previous Page, Next Page | buttons | there |
| Zoom Out, Zoom In | buttons | there |
| zoom | field with a list: Fit Page, Fit Width, Actual Size, 50 to 400 % | there |
| Highlight, Note, Text Box | buttons; the last one used stays in the hand on a double click | there |
| Find… | button or field | there |
| the task | choice: Read, Comment, Edit, Pages, Form, Sign, Document | there; *Pages* is missing beneath |
| Save, Print… | buttons | there |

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

The bars are there, each with the tools of its list that exist, but for *Pages*, which has none yet (ADR 11297). ADR 10752: a bar offers tools and locks nothing. Text can be marked, links followed and fields filled whatever bar is up. Esc puts the tool down, a second Esc the bar away.

## Context menus

Right click, or the menu key opens the menu of what lies under the pointer. **Six of the cases are there** (ADR 11212): the page (*Select All · Note · Text Box · Fit Page · Fit Width · Rotate View Left · Rotate View Right · Find a Command…*), marked words (*Copy · Highlight · Underline · Wavy Underline · Strike Out · Note · Find… · Black Out…*), a comment (*Reply · Done · Accepted · Rejected · Cancelled · Undecided · Move or Resize · Delete*), a link (*Follow the Link · Delete*), a field being typed into (*Cut · Copy · Paste*) and a tab (*Close Tab · Reopen Closed Tab · Open Recent…*). The other entries and cases come with their commands and panels. Every entry also stands in a menu above or in its panel, so each has its state from there; entries that make no sense at that place are left out. ADR 10755.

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
| a comment in the panel | Go There · Reply · Done · Delete |
| a tab | Close Tab · Reopen Closed Tab · Open Recent… · Close the Others · — · Show in File Explorer · Copy the Path · Split ▸ |
| a line of the message bar | what the line itself offers, and Hide It |
| the row or the task bar | Change the Row… · Hide the Task Bar |

## Settings

A card, worked by key or by pointer. The confined window has it too; what that window does not do is dimmed there and says why.

| page | setting | ours today | ADR |
|---|---|---|---|
| Opening and View | Open a document: where it was last left · at its own first view · fitted to the window | missing beneath | 10978 |
|  | Page layout for documents that ask for none | there; kept | 10754, 11241, 11346 |
|  | Remember documents: yes, no; *Forget All* | missing beneath | 10978 |
|  | Page colours: as written, dark, sepia, as the system | missing beneath | 10979 |
|  | Draw text without a font in a substitute | there; kept | 4141, 11347 |
| Comments and Forms | Name on comments | there; kept | 4191, 11347 |
|  | Language typed in forms | there; kept | 4991, 11347 |
|  | Check spelling while typing | missing beneath | 10807 |
| What a Document May Do | a row for each thing a document forbids: Allow Anyway, Obey the Document, Ask Me, Allow with a Warning, for documents that say nothing else | there; kept, with the ten things a document may ask of this machine | 1145, 11240, 11346 |
| Signatures | whom to believe; ask issuers; time server | there: the two folders, and what holds when an issuer does not answer; kept. Asking issuers is under *What a Document May Do*. Missing beneath: a time server | 10910, 10912, 10922, 11347 |
| Keys and Row | letters alone choose tools: yes, no | missing beneath: they always do | 10756 |
|  | a key for each command; what the row holds | missing beneath | 10751, 10756 |
| Language and Memory | language of the window | there elsewhere: `--interface-language` | 10988 |
|  | memory for decoded pictures | there; kept | 4191, 11347 |
|  | save into the file, or beside it | there; kept | 10842, 11288 |
|  | the note that earlier text is still in the file; the language you read | there; kept | 11290, 11347 |
