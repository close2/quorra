# What the ribbon and the plain row hold

By round 3468, 2026-12-28. ADR [11127](../adr/11127-the-tools-come-in-two-forms-large-with-words-or-small-in-a-row.md) has the two forms and their reasons, ADR
[11128](../adr/11128-every-command-has-one-picture-from-one-family.md) the pictures, ADR [10750](../adr/10750-one-list-of-commands-and-each-system-s-own-way-to-hold-it.md) the one table. This page is that table's new
columns: names are those of the five maps, which say what is there today. The table, the pictures and both forms are built for GTK and Qt (ADR 11188); *Pages* comes with its first command. A name in Fluent UI System Icons stands beside each command; *(own)* is one we draw, *(words)* one without a picture.

## In sight in both forms

| | ribbon | plain row |
|---|---|---|
| at the left | File · Save · Undo · Redo | Side Panel · Back · Forward |
| the tasks | seven tabs: Read, Comment, Edit, Pages, Form, Sign, Document | one choice at the right with the same seven |
| page and size | page number, *of 212*; zoom, at the right end of the line of tabs | page number, ‹ ›; −, zoom, + in the middle |
| found quickly | *Find a Command…* | Undo, Redo; Highlight, Text Box; *Find…*, *Find a Command…*; Save, Print |
| at the right end | the button *Small in One Row* | *more*; the button *Large with Words* |
| under it | the body of the open tab | the bar of the task; none for *Read* |

The bar of a task in the plain form holds the *large* commands of its tab and then the *small* ones, as far as the window is wide, all small; the rest is under *more*. So the two forms differ in size and words, not in content.

## The tabs

*Large*: picture of 32 above its words. *Small*: 20, words beside. *Behind ▾*: in the menu of the group. A ▸ in the maps is a button that opens a menu here too.

### Read, Alt R

| group | large | small | behind ▾ |
|---|---|---|---|
| Page | Previous Page (Chevron Up), Next Page (Chevron Down) | First Page (Arrow Previous), Last Page (Arrow Next), Back (Arrow Left), Forward (Arrow Right) |  |
| Size | Fit Page (Document Fit), Fit Width (Auto Fit Width) | Zoom In (Zoom In), Zoom Out (Zoom Out), Actual Size (Ratio One To One) | Fit Fields (words) |
| Layout | Page Layout (Book Open) | Rotate View (Rotate Right), Split (Split Vertical), Present (Slide Play) | Full Screen (Full Screen Maximize) |
| Look |  | Page Colours (Dark Theme), As Text (Text Align Left), Read Aloud (Read Aloud) | Signature Layer (words), Show Hidden Notices (words), Print Preview Aids (Color), Stop Drawing (Dismiss Circle) |
| Find | Find… (Search) | Find Next (Arrow Down), Find Previous (Arrow Up), Find in a Folder… (Folder Search) | Compare with… (Column Double Compare), Next Change (words) |
| Beside the page | Side Panel (Panel Left) | Panel (Apps List Detail), All Pages (Grid) |  |

### Comment, Alt C

| group | large | small | behind ▾ |
|---|---|---|---|
| Words | Highlight (Highlight) | Underline (Text Underline), Strike Out (Text Strikethrough), Suggest Changes (Text Grammar Wand) | Wavy Underline (own) |
| On the page | Note (Note Add), Text Box (TextBox), Stamp (own), Draw (Ink Stroke) | Measure (Ruler) | Attach a File to a Page… (Attach) |
| Look of the tool |  | My Tools (Toolbox) |  |
| Answers |  | Reply (Arrow Reply), Done (Checkmark Circle), Next Comment (Comment Arrow Right) | Mark As (words) |
| Pass on |  |  | Save My Comments… (Comment Multiple), Add Comments from Files… (Comment Add) |

### Edit, Alt E

| group | large | small | behind ▾ |
|---|---|---|---|
| Clipboard | Paste (Clipboard Paste) | Cut (Cut), Copy (Copy), Delete (Delete) | Copy as (Copy Select), Paste in the Same Place (words), Select All (Select All On), Clear the Selection (Circle Hint Dismiss) |
| Words | Edit Page Text (Text Edit Style), Add Text to the Page (Text Add T) | Replace… (Arrow Swap), Check Spelling… (Text Proofing Tools) |  |
| Things | Move or Resize (Cursor), Add a Picture… (Image Add) | Link… (Link), Crop (Crop) |  |
| Take out | Black Out… (own) | Black Out Every Place… (words), Take Out What Is Marked… (words), Discard the Marks (words) | Black (words), White (words), Grey (words) |
| Changes |  | What I Changed (Clipboard Text Edit) |  |

### Pages, Alt P

| group | large | small | behind ▾ |
|---|---|---|---|
| Take in | Insert (Document Add) | Duplicate (Document Copy), Replace This Page… (Document Sync), Lay a Page Over… (Layer) |  |
| These pages | Rotate Pages (Arrow Rotate Clockwise), Delete Pages (Document Dismiss), Save These Pages as… (Document Arrow Right) | Move… (Arrow Move) |  |
| Size |  | Crop Pages… (Crop), Page Size… (Resize) |  |
| On every page |  | Running Head and Foot… (Document Header Footer), Page Numbers in the Panel… (Document Page Number), Mark Every Page… (own) |  |

### Form, Alt M

| group | large | small | behind ▾ |
|---|---|---|---|
| Fill | Highlight Fields (Form), Fill a Form without Fields (Form New) | Next Field (Keyboard Tab), Previous Field (words), Reset the Form (Arrow Reset) |  |
| Answers |  | Import Answers… (Arrow Enter), Export Answers… (Arrow Exit), Collect Form Data… (Table) |  |
| Build | Build a Form (Form Multiple) | Find the Fields (Scan Object), Order of the Tab Key (Text Number List LTR) |  |

### Sign, Alt S

| group | large | small | behind ▾ |
|---|---|---|---|
| Sign | Sign… (Signature), Put My Handwriting Here… (Pen) | Place to Sign… (Document Signature), Sign Several… (own) |  |
| Believe | Is This Signed? (Shield Question) | Show the Signed Version (Document Checkmark), Ask the Issuers (Certificate) | Show the Signed Page (words), Next Change After Signing (words), Previous Change After Signing (words), Copy the Full Report (Clipboard Task) |

### Document, Alt D

| group | large | small | behind ▾ |
|---|---|---|---|
| Files | Combine… (Merge), Split… (Document Split Hint), Make Smaller… (Arrow Minimize) |  |  |
| Scan | Recognise Text… (Scan Text) |  |  |
| Keep | Make an Archive Copy… (Archive) | Check… (Clipboard Task List LTR) | Stop the Conversion (Dismiss Circle) |
| Inside |  | Attach a File… (Attach), What Else Is in This File… (Document Search), Earlier States… (Document Text Clock), Open as a Folder (Folder Open Vertical) | Remove an Attached File… (own) |
| Rules |  | What This Document May Do… (Shield), My Tasks (Flash) |  |

### File, Alt F

A menu and not a tab, with words and small pictures: New Window (Window New), Open… (Folder Open), Open Recent… (Clock), Reopen Closed Tab (Tab Desktop Arrow Left), Save (Save), Save a Copy… (Save Copy), Save a Clean Copy… (Broom), Save a Copy with a Password… (Lock Closed), Save a Copy for Certain People… (People Lock), Save a Copy without a Password… (Lock Open), Export (Share), Print… (Print), Print Several… (Print Add), Details… (Info), Show in File Manager (Folder), Next Document (Tab Desktop), Close Tab (Dismiss), Settings… (Settings), Keys (Keyboard), Help (Question Circle), Find a Command… (Lightbulb), Notices (Alert), Third-Party Notices (Scales), About Quorra (words).

On what is held (a drawing, a picture, marked words) one group more stands at the right end of the open tab: its colour, width, letter and place, as ADRs 10808 and 10831 have it. It never changes the tab.

## Counted

Every entry of the maps has its place here; 125 have a picture in the family, 6 are drawn by us (Sign Several…, Wavy Underline, Stamp, Black Out…, Mark Every Page…, Remove an Attached File…), 7 stand with words alone; Undo, Redo and *more* have the family's Arrow Undo, Arrow Redo and More Horizontal. *Crop* and *Crop Pages…*, the two *Attach* and the two
*Stop* share a picture, because each is the same act on one thing and on many. The list is kept in the table once that is built, and this page then goes.
