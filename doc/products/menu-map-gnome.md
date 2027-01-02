# The menus of our window on GNOME (GTK)

The reasons are in ADRs [10750](../adr/10750-one-list-of-commands-and-each-system-s-own-way-to-hold-it.md) to 10761; what the products do in [`menus-compared.md`](menus-compared.md); what ours has, with file and line, in [`our-windows.md`](our-windows.md). By round 3458, 2026-12-28. **Status: taken by the owner on 2026-12-28 (`doc/questions/A2948`), first the entries of the smaller [plan](plan.md); nothing of it is built.** The ribbon, which holds the same entries, is in [`ribbon.md`](ribbon.md).

## What GNOME asks for

| the rule | where it is said | what follows here |
|---|---|---|
| a header bar, with few controls; no menu bar beneath it | <https://developer.gnome.org/hig/patterns/containers/header-bars.html> | ADR 4140's four menus leave the header bar |
| a main menu, whose last group is Preferences, Keyboard Shortcuts, Help, About; no Quit, no Close; three to twelve entries a menu | <https://developer.gnome.org/hig/patterns/controls/menus.html> | the menu ☰ below |
| the keys | <https://developer.gnome.org/hig/reference/keyboard.html> | Ctrl+0 is normal size, Alt+Return properties, F9 the side pane, F10 the menu, Ctrl+? the keys |
| search as a line that opens under the header bar | <https://developer.gnome.org/hig/patterns/nav/search.html> | as ours does already |
| a side pane that folds away in a narrow window | <https://developer.gnome.org/hig/patterns/nav/sidebars.html> | the panel |

The header bar, from the left: *Side Panel* · *Open…* · **title and folder** · *Find…* · the task · ⋮ (this document) · ☰ (the program). The page number and the zoom stand in a small row at the foot of the page area, where nothing covers the page. Tabs beneath the header bar, only when there are two. The ribbon, if the person chooses it, stands beneath the header bar and takes the place of the small row and the task (ADR 11127).

**The one thing that is hard here.** GNOME's menus are short and an editor has a hundred commands. So ⋮ holds one entry for each heading of the other systems, and opens it as a page of the same menu. The headings and the names are the same everywhere; only the way in differs.

### ⋮, this document

Save · Save a Copy… · Print… · Details… — File ▸ · Edit ▸ · View ▸ · Go ▸ — Comment ▸ · Pages ▸ · Form ▸ · Sign ▸ · Document ▸ — Find a Command…

### ☰, the program

| entry | key | ours today | key today | described in |
|---|---|---|---|---|
| New Window | Ctrl+N | missing beneath | | ADR 10760 |
| Open Recent… | | there elsewhere: in *File* | | ADR 10978, 11402 |
| · | | | | |
| Preferences (elsewhere *Settings…*) | Ctrl+, | there elsewhere: *Settings…* in *Document* | Ctrl+, and Ctrl+Shift+P | ADR 10754, 11346 |
| Keyboard Shortcuts (elsewhere *Keys*) | Ctrl+? | missing beneath | | ADR 10756 |
| Help | F1 | missing beneath | | ADR 10751 |
| Notices | | there | | ADR 10759, 11213 |
| Third-Party Notices | | there | ? | |
| About Quorra | | missing beneath | | ADR 10989 |

Ctrl+Q ends the program though no menu says so, as GNOME has it; today it does nothing.

How the state is said: **there**; **there elsewhere** (in another menu, or by a key only); **missing in this window only** (another window of ours has it);
**missing, though beneath it is there** (the program can do it, no window offers it); **missing beneath** (nothing in the program does it). A dot is a line between groups.

## The pages of ⋮

A letter alone keeps the meaning it has today (ADR 10756); the column *key* names the system's own chord, or where it has none the one most programs share, *key today* what works now. Where both stand, both will work. "In *Edit*" and the like name the menu of today's bar (`crates/viewer-gtk/src/host/commands.rs:49`).

### File

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Open… |  | Ctrl+O | there | Ctrl+O |  |
| Open Recent… | the files with when and in which folder, in a dialogue; *Forget This File* |  | there |  | ADR 10978, 11402 |
| Reopen Closed Tab |  | Ctrl+Shift+T | there | Ctrl+Shift+T | ADR 10978, 11404 |
| Open What Was Open Last Time |  |  | there |  | ADR 10978, 11402 |
| Remembered Files ▸ | Remember Files; Forget This File; Forget All Files |  | there |  | ADR 11402 |
| · | | | | | |
| Save |  | Ctrl+S | there | Ctrl+S; into this file or beside it, asked once | ADR 10842, 11288 |
| Save a Copy… |  | Ctrl+Shift+S | there |  | ADR 10842, 11290 |
| Save Goes ▸ | Into This File; Beside It |  | there |  | ADR 11288 |
| Save a Clean Copy… |  |  | there |  | ADR 10842, 11329, 11330 |
| Save a Copy with a Password… |  |  | there |  | ADR 10974, 11370, 11373, 11375 |
| Save a Copy for Certain People… |  |  | there |  | ADR 10974, 11547, 11548 |
| Save a Copy without a Password… |  |  | there; dimmed with its reason for a document that opened without one |  | ADR 10974, 11370, 11373, 11375 |
| Export ▸ | Pages as Pictures…; Text as…; Tables…; Comments as a List… |  | missing in every window; beneath it is there (pictures: beneath; text, tables, list: nothing) |  | ADR 10963, 10964, 10958 |
| · | | | | | |
| Print… |  | Ctrl+P | there | Ctrl+P | ADR 11061, 11067 |
| Print Several… |  |  | missing beneath |  | ADR 11068 |
| · | | | | | |
| Details… |  | Alt+Return | there: it opens the panel's *About*, which is the same thing under the name a panel has room for; the title, author, subject and keywords are typed there | O, panel *About* | ADR 11062, 10837, 10990, 11314 |
| Show in File Manager |  |  | missing beneath |  |  |
| Next Document |  | Ctrl+Tab | there | Ctrl+Tab |  |
| Close Tab |  | Ctrl+W | there | Ctrl+W |  |

### Edit

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Undo |  | Ctrl+Z | there, and in the row of tools | Ctrl+Z, Z; says what (ADR 11256) | ADR 10840, 11312 |
| Redo |  | Ctrl+Shift+Z | there | Ctrl+Shift+Z, Ctrl+Y, Y; says what | ADR 10840 |
| What I Changed |  |  | there: a list in the panel, under *About* | click, *Back to Here*, *Take This One Out* | ADR 10840, 11280 |
| · | | | | | |
| Cut |  | Ctrl+X | missing beneath |  | ADR 10841 |
| Copy |  | Ctrl+C | there | Ctrl+C |  |
| Copy as ▸ | Table; Picture; Text without Line Breaks |  | missing; beneath only partly: a picture: beneath |  | ADR 10963, 10964 |
| Paste |  | Ctrl+V | missing beneath |  | ADR 10841 |
| Paste in the Same Place |  | Ctrl+Shift+V | missing beneath |  | ADR 10841 |
| Delete |  | Del | there | Del |  |
| Select All |  | Ctrl+A | there | A |  |
| Clear the Selection |  | Esc | there | Esc |  |
| · | | | | | |
| Find… |  | Ctrl+F | there | Ctrl+F | ADR 10982 |
| Find Next |  | F3, Ctrl+G | there elsewhere: in the find line |  | ADR 10982 |
| Find Previous |  | Shift+F3, Ctrl+Shift+G | there elsewhere: in the find line |  | ADR 10982 |
| Find in a Folder… |  | Ctrl+Shift+F | missing beneath |  | ADR 10982 |
| Replace… |  | Ctrl+H | missing beneath |  | ADR 10806 |
| · | | | | | |
| Edit Page Text |  | Ctrl+E | missing beneath |  | ADR 10800 |
| Add Text to the Page |  |  | missing beneath |  | ADR 10805 |
| Add a Picture… |  |  | missing beneath |  | ADR 10811 |
| Move or Resize |  | E | there | E | ADR 10810 |
| Link… |  | Ctrl+K | missing beneath |  | ADR 10818 |
| Crop |  |  | missing beneath |  | ADR 10824 |
| Black Out… |  |  | there, at marked words and in the menu of a right click |  | ADR 10954, 11410 |
| Black Out Every Place… |  |  | there |  | ADR 10955, 11412 |
| Take Out What Is Marked… |  |  | there |  | ADR 10954, 11411, 11451 |
| Discard the Marks |  |  | there |  | ADR 11411 |
| Black Out With ▸ | Black; White; Grey |  | there |  | ADR 11410 |
| Check Spelling… |  | F7 | missing beneath |  | ADR 10807 |

### View

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Zoom In |  | Ctrl++ | there | + |  |
| Zoom Out |  | Ctrl+− | there | − |  |
| Actual Size |  | Ctrl+0 | there |  |  |
| Fit Page |  | Ctrl+9 | there | 0 |  |
| Fit Width |  | Ctrl+2 | there |  |  |
| Fit Fields |  |  | there | W |  |
| · | | | | | |
| Page Layout ▸ | Single Page; Continuous; Two Pages; Two Pages, Continuous; Two Pages, Cover Alone; Two Pages, Cover Alone, Continuous; Right to Left; Next Page Layout |  | there but for *Right to Left* | L walks through them |  |
| Rotate View ▸ | Left; Right; As in the File | Ctrl+Left, Ctrl+Right | there | Ctrl+Left, Ctrl+Right | ADR 10753, 11248 |
| Page Colours ▸ | as Written; Dark; Sepia; as the System |  | missing beneath |  | ADR 10979 |
| As Text |  |  | missing beneath |  | ADR 10980 |
| Split ▸ | Side by Side; Top and Bottom; Scroll Together; End |  | missing beneath |  | ADR 10981 |
| Compare with… |  |  | missing beneath |  | ADR 10950, 10951 |
| Read Aloud |  |  | missing beneath |  | ADR 10973 |
| · | | | | | |
| Side Panel |  | F9 | there | O |  |
| Panel ▸ | Contents, Pages, Comments, Finds, Signatures, Layers, Files, Read, Things, About |  | there elsewhere: eight of the ten as tabs; Signatures and Things are missing beneath | tabs of the panel | ADR 10758 |
| Tool Bar |  |  | there |  | ADR 10757 |
| Tools ▸ | Large with Words; Small in One Row; Fold the Tools Away | Ctrl+F1 folds | there |  | ADR 11188 |
| All Pages |  |  | missing beneath |  | ADR 10822 |
| Signature Layer |  |  | there: on as delivered, for as long as the window is open |  | ADR 11102, 11427 |
| Show Hidden Notices |  |  | there |  | ADR 11528 |
| · | | | | | |
| Print Preview Aids ▸ | Simulate the Separations; Page Boundary Guidelines; Substitute for Missing Fonts |  | there | Shift+S; B |  |
| Stop Drawing |  | Esc | there | Esc while the bar warns |  |
| Present |  | F5 | there | P |  |
| Full Screen |  | F11 | missing beneath: only the presentation fills the screen today |  |  |

### Go

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Next Page |  | Page Down | there | Right, Page Down, Space |  |
| Previous Page |  | Page Up | there | Left, Page Up |  |
| First Page |  | Ctrl+Home | there | Home |  |
| Last Page |  | Ctrl+End | there | End |  |
| Go to Page… |  | Ctrl+L | there: it puts the keyboard into the page field | the page field | ADR 10757, 11312 |
| · | | | | | |
| Back |  | Alt+Left | there | Shift+Left |  |
| Forward |  | Alt+Right | there | Shift+Right |  |
| Follow the Link |  |  | there |  | 11212 |
| Next Field |  | Tab | there | Tab |  |
| Previous Field |  | Shift+Tab | there | Shift+Tab |  |
| Next Change |  | F8 | missing beneath |  | ADR 10950 |

### Comment

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Highlight |  | H | there elsewhere: in *Edit* | H; in Edit |  |
| Underline |  | U | there |  | ADR 10829 |
| Wavy Underline |  | J | there | J; in Comment | ADR 10829, 11355 |
| Strike Out |  | K | there elsewhere: in *Edit* | K; in Edit |  |
| Suggest Changes |  |  | missing beneath |  | ADR 10829 |
| · | | | | | |
| Note |  | N | there | N; in Comment | ADR 10829, 11354 |
| Text Box |  | T | there elsewhere: in *Edit* | T; in Edit | ADR 10831 |
| Draw ▸ | Pen; Line; Arrow; Box; Ellipse; Polygon; Cloud; Callout; Eraser |  | missing beneath |  | ADR 10828 |
| Stamp ▸ | own stamps; Keep as Stamp… |  | missing beneath |  | ADR 10830 |
| Attach a File to a Page… |  |  | there elsewhere: in *Edit* | Ctrl+Shift+D; in Edit |  |
| Measure ▸ | Distance; Path; Area; Count; Set the Scale… | M | there elsewhere: in *View* | M; in View | ADR 10976 |
| · | | | | | |
| Reply |  |  | there | in Comment | ADR 10832, 11354 |
| Done |  |  | there | in Comment | ADR 10832, 11356 |
| Next Comment |  |  | there |  | ADR 10832, 11489 |
| Previous Comment |  |  | there |  | ADR 10832, 11489 |
| Mark As ▸ | Accepted; Rejected; Cancelled; Undecided; Ticked; Not Ticked |  | there | in Comment | ADR 11356 |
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
| Is This Signed? |  |  | there: a card that always answers |  | ADR 11107, 11428, 10900, 10903 |
| Show the Signed Version |  | Shift+O | there elsewhere: in *Document* | Shift+O, in Document | ADR 10906 |
| Show the Signed Page | | held: V | there | | ADR 11509 |
| Next Change After Signing | | D | there | | ADR 11508 |
| Previous Change After Signing | | Shift+D | there | | ADR 11508 |
| Ask the Issuers ▸ | Fetch the Trusted Lists; Fetch the Revocation Status; Save What Was Fetched |  | there elsewhere: in *Document*, three entries | Shift+T; Shift+R; Ctrl+Shift+R; in Document | ADR 10912, 10914 |
| Copy the Full Report |  |  | missing; beneath only partly |  | ADR 10916 |

### Document

| entry | opens | key | ours today | key today | described in |
|---|---|---|---|---|---|
| Combine… |  |  | missing in every window; beneath it is there |  | ADR 10967, 11058 |
| Split… |  |  | missing in every window; beneath it is there |  | ADR 11057 |
| Make Smaller… |  |  | there |  | ADR 11056, 11586, 11587 |
| Recognise Text… |  |  | missing beneath |  | ADR 10952 |
| Make an Archive Copy… |  | Shift+A | there; *Choose the Archive Kind…* beside it, until the choice stands in its dialogue | Shift+A; Ctrl+Shift+A | ADR 11053 |
| Stop the Conversion |  | Shift+Esc | there | Shift+Esc |  |
| Check… |  |  | missing; beneath only partly |  | ADR 10970, 10971, 11055 |
| · | | | | | |
| Attach a File… |  |  | there elsewhere: in *Edit*, *Attach a file to the document…* | Ctrl+D; in Edit | ADR 10838 |
| Remove an Attached File… |  |  | there elsewhere: in *Edit* | Ctrl+Del; in Edit |  |
| What Else Is in This File… |  |  | missing; beneath only partly |  | ADR 10956 |
| Earlier States… |  |  | there |  | ADR 10842, 11071, 11332 |
| Open as a Folder |  |  | missing in every window; beneath it is there |  | ADR 11070 |
| · | | | | | |
| What This Document May Do… | a row for each thing it forbids: As in Settings, Allow Anyway, Obey the Document, Ask Me, Allow with a Warning | R | there | R | ADR 10754, 11346 |
| My Tasks ▸ | tasks kept from a dialogue |  | missing beneath |  | ADR 11050 |

*Find a Command…* (Alt+Q) stands at the foot of ⋮, and is there; the rest of *Help* is in ☰.

## The row, divided over header bar and foot

| in the row, in this order | what it is | ours today |
|---|---|---|
| Side Panel | switch | there |
| Back, Forward | buttons | menu and key; the header bar has no room for them |
| page number | field: type a number or the page's own name (*iv*, *A-3*), Enter; "of 212" beside it | there |
| Previous Page, Next Page | buttons | there |
| Zoom Out, Zoom In | buttons | there |
| zoom | field with a list: Fit Page, Fit Width, Actual Size, 50 to 400 % | there |
| Highlight, Note, Text Box | buttons; the last one used stays in the hand on a double click | in the bar of *Comment*; *Highlight* stands at the foot too while words are marked (ADR 11167) |
| Find… | button | there |
| the task | choice: Read, Comment, Edit, Pages, Form, Sign, Document | Read, Comment and Document are there; the others come with their first tool |
| Save, Print… | buttons | at the head of ⋮ |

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

The bars of *Comment* and *Document* are there with the commands that exist (ADR 11164). ADR 10752: a bar offers tools and locks nothing. Text can be marked, links followed and fields filled whatever bar is up. Esc puts the tool down, a second Esc the bar away.

## Context menus

Right click, or Shift+F10 opens the menu of what lies under the pointer. **Six of the cases are there** (ADR 11212): the page (*Select All · Note · Text Box · Fit Page · Fit Width · Rotate View Left · Rotate View Right*), marked words (*Copy · Highlight · Underline · Wavy Underline · Strike Out · Note* as small pictures, then *Find… · Black Out…*), a comment (*Reply · Done · Accepted · Rejected · Cancelled · Undecided · Move or Resize · Delete*), a link (*Follow the Link · Delete*), a field (GTK's own lines, then *Fit Fields*) and a tab (*Close Tab · Reopen Closed Tab · Open Recent…*). The other entries and cases come with their commands and panels; GTK's confined window has only three entries about attached files (`confined/annotating.rs:285`). Every entry also stands in a menu above or in its panel, so each has its state from there; entries that make no sense at that place are left out. ADR 10755.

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
| a tab | Close Tab · Reopen Closed Tab · Open Recent… · Close the Others · — · Show in File Manager · Copy the Path · Split ▸ |
| a line of the message bar | what the line itself offers, and Hide It |
| the row or the task bar | Change the Row… · Hide the Task Bar |

## Settings

A preferences window with pages; each change holds at once, no *Apply*.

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

## The confined window

`quorra-gtk --confined` is the window above, and every entry works in it (ADR 11640). A link that asks for a window of its own opens in place of the document there, and the window says so (ADR 11593). The former window, `quorra-gtk --former-confined-window`, has the same menu bar with fewer entries that work (`crates/viewer-gtk/src/confined.rs:1302`), and is taken away next. **There today**: settings, copy, find, panel, print, archive and its stop, text box, hold, delete, attached files, stop drawing, Rotate View. **Missing in this window only**: Open, Next Document, Close Tab, What This Document May Do, Notices, Present, Page Layout, Fit Fields, Measure, the print preview aids, Show the Signed Version, Ask the Issuers. What stays closed is dimmed, and its tip says *not in the confined window* (ADR 10761).
