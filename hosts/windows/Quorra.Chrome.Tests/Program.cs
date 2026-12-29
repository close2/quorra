// State transitions only: no WinUI substitute or assertion about XAML runtime behavior.
using Quorra.App;

static void Equal(ChromeLayout expected, ChromeLayout actual)
{
    if (actual != expected) throw new InvalidOperationException($"Expected {expected}; got {actual}");
}

var shown = new WindowChrome(true, true, true, true);
var hidden = new WindowChrome(false, false, false, false);
var chrome = new ChromeState();
Equal(new(true, false, true, true, true, true, true), chrome.Apply(shown, true));
// HideWindowUI must hide the toggle/status, not a document outline already showing.
Equal(new(true, false, true, false, false, true, true), chrome.Apply(shown with { WindowUI = false }, true));
// HideToolbar takes the row of buttons and leaves the menus.
Equal(new(true, false, false, true, true, true, true), chrome.Apply(shown with { ToolBar = false }, true));
// A document cannot remove the reader's permission controls: the menus go and a button stands (ADR 1145).
Equal(new(false, true, true, true, true, true, true), chrome.Apply(shown with { MenuBar = false }, true));
Equal(new(false, false, false, false, false, false, false), chrome.Apply(hidden, true));
// Repeated hidden updates cannot replace the remembered open preference with forced closure.
Equal(new(false, false, false, false, false, false, false), chrome.Apply(hidden, false));
Equal(new(true, false, true, true, true, true, true), chrome.Apply(shown, false));
Equal(new(false, false, false, false, false, false, false), chrome.Apply(hidden, false));
Equal(new(true, false, true, true, true, true, false), chrome.Apply(shown, false));
Console.WriteLine("Chrome mapping: independent preferences and open/closed pane restoration passed.");

// Explicit exit/document requests override saved choice once; later chrome updates preserve the user.
Equal(new(true, false, true, true, true, true, true), chrome.Apply(shown, false, 1));
Equal(new(true, false, true, true, true, true, false), chrome.Apply(shown, false));
Equal(new(true, false, true, true, true, true, false), chrome.Apply(shown, true, -1));
Equal(new(true, false, true, true, true, true, true), chrome.Apply(shown, true));

// ADR 11204: a window that opens a document makes nothing of its tools before the first page is on the
// screen; one that never shows a page makes them once it has come to rest, and one without a document
// has nothing to wait for.
Holds(!ToolRooms.MayBeFilled(document: true, pageShown: false, atRest: false), "nothing before page one");
Holds(ToolRooms.MayBeFilled(document: true, pageShown: true, atRest: false), "the tools after page one");
Holds(ToolRooms.MayBeFilled(document: true, pageShown: false, atRest: true), "the tools of a locked document");
Holds(ToolRooms.MayBeFilled(document: false, pageShown: false, atRest: false), "the tools without a document");
// One form stands. The ribbon has every command and takes the menu bar's place; hidden, or not allowed
// by the document, it gives it back.
Holds(ToolRooms.Of(true, true, hidden: false, large: true) == new ToolRooms(false, false, true), "the ribbon alone");
Holds(ToolRooms.Of(true, true, hidden: false, large: false) == new ToolRooms(true, true, false), "the menus and the row");
Holds(ToolRooms.Of(true, true, hidden: true, large: true) == new ToolRooms(true, false, false), "the menus for a hidden ribbon");
Holds(ToolRooms.Of(true, false, hidden: false, large: true) == new ToolRooms(true, false, false), "the menus for HideToolbar");
Holds(ToolRooms.Of(false, true, hidden: false, large: false) == new ToolRooms(false, true, false), "the row for HideMenubar");
Holds(ToolRooms.Of(false, false, hidden: false, large: true) == new ToolRooms(false, false, false), "nothing in full screen");
// The room kept for the ribbon holds its text: three rows of 16 and a name of 16, and twice that where
// the person chose text of twice the size.
RibbonHeights usual = RibbonHeights.For(1);
RibbonHeights large = RibbonHeights.For(2);
Holds(usual.Small >= 16 && usual.Name >= 16 && usual.Line >= 20, "the usual text has room");
Holds(large.Small >= 32 && large.Name >= 32 && large.Line >= 40, "text of twice the size has room");
Holds(usual.Things == 3 * usual.Small && usual.Body == usual.Things + usual.Name + RibbonHeights.Around, "the groups' room");
// The fields grow with the words in them: a character of 14 is about 7 wide, and 14 wide at twice the
// size, beside an edge of 24 and, for the size, the button of its list with it, 50.
FieldWidths narrow = FieldWidths.For(1);
FieldWidths grown = FieldWidths.For(2);
Holds(narrow.Size >= 50 + 7 * "100% · Fit Height".Length && grown.Size >= 50 + 14 * "100% · Fit Height".Length, "the size has room");
Holds(narrow.Search >= 24 + 7 * "Find a Command…".Length && grown.Search >= 24 + 14 * "Find a Command…".Length, "the prompt has room");
Holds(narrow.Page >= 24 + 7 * 5 && grown.Page >= 24 + 14 * 5, "a page number of five digits has room");
Holds(grown.List > narrow.List, "the list grows too");
Console.WriteLine("Tools: nothing before page one, one form at a time, room for the text passed.");

// ADR 11204: words half typed in the page's or the size's field are not written over, whatever happens around them. The
// field here is a string, and `Show` is what the window does each time it has a page to show.
var words = new FieldWords();
string field = string.Empty;
void Show(string page)
{
    if (words.MayWrite(field, page))
    {
        field = page;
        words.Settled(field);
    }
}
Show("1");
Same("1", field);
field = "7";
Holds(words.HalfTyped(field), "typed and not given");
Show("1"); // The keyboard went to a menu.
Show("1"); // The tools changed their form, and changed it back.
Show("1");
Same("7", field);
Show("2"); // The page was turned by a button.
Same("7", field);
words.Settled(field); // Given with Enter, or given up with Escape or by a press on the page.
Holds(!words.HalfTyped(field), "done with");
Show("3");
Same("3", field);
Show("4"); // Nobody typed: the field follows the page.
Same("4", field);
field = string.Empty; // Emptied, to type another.
Show("4");
Same(string.Empty, field);
field = "5";
Show("5"); // The page typed came by another way, so nothing is left to give.
Holds(!words.HalfTyped(field), "the same words are done with");
Show("6");
Same("6", field);
field = "4";
field = "6"; // Typed back to what was shown.
Show("8");
Same("8", field);
field = "100% · Fit Page"; // The size's field, whose words the window writes in its own form.
words.Settled(field);
field = "15";
Show("100% · Fit Page"); // The window grew wider, or the form changed.
Same("15", field);
words.Settled(field); // Enter, by which the page is shown at 15 per cent.
Show("15%");
Same("15%", field);
Console.WriteLine("The page's and the size's field: half typed words are kept passed.");

// ADR 11212 point 11: a mouse's press is the page's at once; a finger's is, from where it began, once it
// moves or is lifted; and one that rests until a menu comes never is.
var press = new RestingPress();
Holds(press.GivesWayToAMenu(), "a right click with nothing down opens a menu");
Holds(press.Begins(byTouch: false, 10, 10) && press.IsDown, "a mouse's press is told");
Holds(press.GoesOn(11, 10, lifted: false) == Tells.This, "and its first step");
Holds(!press.GivesWayToAMenu(), "a drag is not interrupted by a menu");
Holds(press.GoesOn(30, 10, lifted: true) == Tells.This && !press.IsDown, "and its end");
Holds(!press.Begins(byTouch: true, 10, 10), "a finger's press waits");
Holds(press.GoesOn(10 + RestingPress.Stray - 1, 10, lifted: false) == Tells.Nothing, "a finger never lies still");
Holds(press.GoesOn(10, 10 + RestingPress.Stray, lifted: false) == Tells.PressedFirst && press.Began == (10, 10), "a finger that moves drags from where it began");
Holds(press.GoesOn(60, 10, lifted: false) == Tells.This, "and drags on");
press.Lost();
Holds(press.GivesWayToAMenu(), "a press that was lost stands in no menu's way");
Holds(!press.Begins(byTouch: true, 5, 5) && press.GoesOn(5, 5, lifted: true) == Tells.PressedFirst, "a tap is a press and a release");
Holds(!press.IsDown, "and is over");
Holds(!press.Begins(byTouch: true, 5, 5) && press.GivesWayToAMenu(), "a finger that rests asks for a menu");
Holds(!press.IsDown && press.GoesOn(5, 5, lifted: true) == Tells.Nothing, "and the page is told nothing of it");
Console.WriteLine("The press: told, waiting and become a menu passed.");

// ADR 5181: the keyboard layout's language, named as the language question offers it. The language
// identifier is the input locale identifier's low word; Windows names the default sort without a
// suffix, and names no language for 0. Windows alone has the two libraries, so elsewhere the
// check is the compile tools/dotnet-check.sh makes.
static void Same(string expected, string actual)
{
    if (actual != expected) throw new InvalidOperationException($"Expected \"{expected}\"; got \"{actual}\"");
}

// ADR 9753: ISO 32000-2 Table 232's /MaxLen counts characters and keeps zero as a limit, and Table
// 231 bit 25's combs are made for as many positions as the rectangle has device pixels.
static void Keeps(string text, int caret, (string Text, int Caret) actual)
{
    if (actual != (text, caret)) throw new InvalidOperationException($"Expected \"{text}\" at {caret}; got \"{actual.Text}\" at {actual.Caret}");
}

static void Holds(bool held, string what)
{
    if (!held) throw new InvalidOperationException(what);
}

Keeps("ab", 2, TextLimits.Kept("a", "ab", 2, null));
Keeps("ab", 2, TextLimits.Kept("a", "ab", 2, 2));
Keeps(string.Empty, 0, TextLimits.Kept(string.Empty, "a", 1, 0));
Keeps("abc", 1, TextLimits.Kept("abc", "aXbc", 2, 3));
Keeps("aaa", 1, TextLimits.Kept("aaa", "aaaa", 2, 3));
Keeps("aXYbc", 3, TextLimits.Kept("abc", "aXYZbc", 4, 5));
const string Four = "\U0001F600\U0001F601\U0001F602\U0001F603";
Keeps(Four, 8, TextLimits.Kept(string.Empty, Four, 8, 4));
Keeps(Four, 8, TextLimits.Kept(Four, Four + "\U0001F604", 10, 4));
Keeps(Four, 2, TextLimits.Kept(Four, Four.Insert(2, "\U0001F605"), 4, 4));
Keeps("abcd", 4, TextLimits.Kept("abcde", "abcd", 4, 2));
Holds(TextLimits.Units("ab", null) == 0, "no limit is XAML's none");
Holds(TextLimits.Units("ab", 3) == 4, "room for one character of two units");
Holds(TextLimits.Units("abc", 3) == 3 && TextLimits.Units(Four, 4) == 8, "a full text has no room");
Holds(TextLimits.Divides(4, 200) && !TextLimits.Divides(0, 200), "a comb of a few positions");
Holds(!TextLimits.Divides(201, 200), "a position narrower than a pixel shows nothing");
Holds(!TextLimits.Divides(50_000_000, 1e9), "the file's number does not decide what is allocated");
Console.WriteLine("Text limits: characters, zero and combs passed.");

// ADR 10263: a field whose change waits is answered with the older value, which is not written over
// what its control shows, and from which no click is made.
Holds(WaitingFields.Writes(waits: false, made: false), "a field's value is shown");
Holds(!WaitingFields.Writes(waits: true, made: false), "what was typed since stays");
Holds(WaitingFields.Writes(waits: true, made: true), "a control just made shows what is known");
Holds(WaitingFields.Turns(on: false, waits: false, asked: null), "a click turns a box on");
Holds(!WaitingFields.Turns(on: false, waits: true, asked: true), "the click after it turns it off");
Holds(WaitingFields.Turns(on: false, waits: true, asked: null), "another button of the set turns on");
Holds(WaitingFields.Turns(on: false, waits: false, asked: true), "a click that was not taken is made again");
Console.WriteLine("Waiting fields: values and clicks passed.");

if (OperatingSystem.IsWindows())
{
    Same("de-AT", KeyboardLanguage.Named(KeyboardLanguage.LanguageOf(unchecked((nint)0x0C070C07))));
    Same("en-US", KeyboardLanguage.Named(0x0409));
    Same("sr-Latn-RS", KeyboardLanguage.Named(0x241A));
    Same(string.Empty, KeyboardLanguage.Named(0));
    string typed = KeyboardLanguage.OfThisThread();
    if (typed.Length == 0) throw new InvalidOperationException("this thread's keyboard layout names no language");
    Console.WriteLine($"Keyboard language: this thread's layout states {typed}.");
}
else
{
    Console.WriteLine("Keyboard language: needs Windows' user32 and kernel32; compiled, not run, on this host.");
}
