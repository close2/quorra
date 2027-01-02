// quorra_window and quorra_settings as two owned C# objects: the one file of this window that calls
// Quorra.Interop's pointer-level declarations (RFC 0010 sections 3.2a and 5, ADRs 2088, 2120, 2136).
// Each method is one entry point, its status checked, its strings and pixels copied into managed
// memory before it returns, so nothing the library owns outlives the call that lent it.

using System;
using System.Collections.Generic;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>One record of what the window owes: its kind, its text, its document and what a repaint changed.</summary>
/// <param name="Kind">A QUORRA_OWED_* kind.</param>
/// <param name="Text">The record's text, for the kinds quorra_owed_text answers; empty for others.</param>
/// <param name="Document">The document a PASSWORD, SCRIPT or SCRIPT_WITHDRAWN record is about.</param>
/// <param name="Changed">A REPAINT record's QUORRA_REPAINT_* bits; zero for others.</param>
/// <param name="Fresh">For a REPAINT record, whether each picture has pixels this window has not copied (ADR 2168);
/// for a CONTROLS record, whether each control is made again (ADR 9750); for a PANELS record, whether each panel is
/// built again, by QUORRA_TAB_* (ADR 9827).</param>
/// <param name="Script">The copied script question, for a SCRIPT record.</param>
/// <param name="Panel">A one-shot CHROME panel request: null preserves choice, -1 closes, otherwise selects a tab.</param>
/// <param name="Print">The print preview's page count and quality restriction.</param>
/// <param name="Question">The number a QUESTION record is answered by; zero for others.</param>
/// <param name="Labels">A QUESTION record's title and the words of its two buttons; null for others.</param>
/// <param name="Errand">The errand a BEGIN_ERRAND record begins, by its place; -1 for others.</param>
internal readonly record struct Owed(uint Kind, string Text, ulong Document, uint Changed, IReadOnlyList<bool> Fresh,
    ScriptQuestion? Script, PrintGrant? Print, int? Panel = null,
    ulong Question = 0, QuestionLabels? Labels = null, int Errand = -1);

/// <summary>What a question's dialogue is called and what its buttons say, in the words the question's
/// own text explains them by (ADR 9793).</summary>
/// <param name="Title">What is asked.</param>
/// <param name="GoAhead">The button that does it.</param>
/// <param name="DoNot">The button that leaves it undone.</param>
internal sealed record QuestionLabels(string Title, string GoAhead, string DoNot, string Instead);

/// <summary>One picture the page area shows, its pixels QUORRA_FORMAT_RGBA8 with straight alpha.</summary>
/// <param name="Width">The raster's width in pixels.</param>
/// <param name="Height">The raster's height in pixels.</param>
/// <param name="OriginX">Where the window shows it, in device pixels of the viewport.</param>
/// <param name="OriginY">Where the window shows it, in device pixels of the viewport.</param>
/// <param name="ShownWidth">The extent it is shown at, which differs from the raster's for a frame from before a zoom.</param>
/// <param name="ShownHeight">The extent it is shown at.</param>
/// <param name="Pixels">Four bytes a pixel, rows top to bottom with no padding; null where the
/// picture's pixels are the ones this window copied last, which the repaint said (ADR 2168).</param>
internal sealed record Picture(
    uint Width,
    uint Height,
    float OriginX,
    float OriginY,
    uint ShownWidth,
    uint ShownHeight,
    byte[]? Pixels);

/// <summary>
/// What a repaint draws over the pictures, each quadrilateral eight floats — x0, y0 to x3, y3 — in
/// device pixels of the viewport with y downwards, as quorra_quads_get hands them over (ADR 2104).
/// </summary>
/// <param name="Selection">The selection, the find bar's current occurrence among it.</param>
/// <param name="Matches">Every occurrence of the find bar's needle on the page shown.</param>
/// <param name="Highlights">Annex O's highlighted rectangles.</param>
/// <param name="Focus">§12.5.1's focused annotation, or null where nothing holds the focus.</param>
/// <param name="Traced">§12.9's traced path while measuring, flat x, y pairs; empty while the mode is off.</param>
/// <param name="Held">
/// The annotation held in QUORRA_KEY_E's mode, where it is or where a drag would put it, or null
/// where nothing is held (ADR 8398).
/// </param>
/// <param name="Ringed">The comment gone to from the list of them, for a moment, or null.</param>
internal sealed record Marks(
    IReadOnlyList<float[]> Selection,
    IReadOnlyList<float[]> Matches,
    IReadOnlyList<float[]> Highlights,
    float[]? Focus,
    float[] Traced,
    float[]? Held,
    float[]? Ringed);

/// <summary>One widget of a field on the page shown, which this window places a control over.</summary>
/// <param name="Field">§12.7.4.2's qualified name, which every commit addresses.</param>
/// <param name="Shown">§14.9.3's name for a user interface.</param>
/// <param name="Kind">A QUORRA_CONTROL_*.</param>
/// <param name="Flags">A word of QUORRA_FIELD_* bits.</param>
/// <param name="Value">The field's text value, or null where it has none at all.</param>
/// <param name="Displayed">The value through Table 199's /F, which a control without the keyboard shows.</param>
/// <param name="MaxLength">Table 232's /MaxLen, null where the field states none.</param>
/// <param name="Cells">Table 231 bit 25's combs, zero where the field is not divided into any.</param>
/// <param name="Options">Table 234's /Opt labels, in /Opt's own order.</param>
/// <param name="Selected">Whether each option is chosen.</param>
/// <param name="Number">The widget annotation's object number.</param>
/// <param name="Generation">Its generation.</param>
/// <param name="Quad">Where the widget is, as a mark's quadrilateral is.</param>
/// <param name="On">Whether a check box's or radio button's widget is in its on state.</param>
/// <param name="WordsTurned">Whether the page draws the words it shows, since they lie turned.</param>
internal sealed record Placed(
    string Field,
    string Shown,
    uint Kind,
    uint Flags,
    string? Value,
    string? Displayed,
    uint? MaxLength,
    uint Cells,
    IReadOnlyList<string> Options,
    IReadOnlyList<bool> Selected,
    uint Number,
    ushort Generation,
    float[] Quad,
    bool On,
    bool WordsTurned);

/// <summary>One of §12.5.6.14's open popup windows, which this window draws as its own furniture.</summary>
/// <param name="Number">The popup annotation's object number, which closes it when activated.</param>
/// <param name="Generation">Its generation.</param>
/// <param name="Quad">Where the window is, as a mark's quadrilateral is.</param>
/// <param name="Title">§12.5.6.2's /T, "displayed in the title bar".</param>
/// <param name="Contents">Table 166's /Contents.</param>
/// <param name="Modified">Table 166's /M, as the file spells it.</param>
/// <param name="Colour">Table 166's /C as three DeviceRGB components, or null where none is stated.</param>
/// <param name="Rich">Whether Table 172's /RC states a rich note, which this window does not draw yet.</param>
internal sealed record Note(
    uint Number,
    ushort Generation,
    float[] Quad,
    string Title,
    string Contents,
    string Modified,
    float[]? Colour,
    bool Rich);

/// <summary>The reader's levels a window opens under, read from command-line words (ADR 2120).</summary>
internal sealed unsafe partial class QuorraSettings : IDisposable
{
    private nint handle;

    private QuorraSettings(nint handle)
    {
        this.handle = handle;
    }

    /// <summary>What the person keeps in their settings file, or, <paramref name="asDelivered"/>, what a
    /// window holds that neither reads one nor writes one (ADR 11275).</summary>
    internal static QuorraSettings Kept(bool asDelivered)
    {
        nint settings = 0;
        Library.Check("quorra_settings_kept",
            Native.quorra_settings_kept(asDelivered, WindowRoom.DeliveredWidth, WindowRoom.DeliveredHeight, &settings));
        return new QuorraSettings(settings);
    }

    /// <summary>Each setting, its value and where that is from, a line each; null where no file is read.</summary>
    internal string? List()
    {
        nint settings = handle;
        return Library.ReadTextOrNone("quorra_settings_list",
            (into, cap, needed) => Native.quorra_settings_list(settings, into, cap, needed));
    }

    /// <summary>The inside of the window the person left or stated, in logical pixels, or null.</summary>
    internal (uint Width, uint Height)? WindowSize()
    {
        uint width = 0;
        uint height = 0;
        int status = Native.quorra_settings_window_size(handle, &width, &height);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_settings_window_size", status);
        return (width, height);
    }

    /// <summary>How the ribbon stands in a window that has no document yet.</summary>
    internal quorra_ribbon Ribbon()
    {
        quorra_ribbon stands = default;
        Library.Check("quorra_settings_ribbon", Native.quorra_settings_ribbon(handle, &stands));
        return stands;
    }

    /// <summary>The inside of the window has this size, neither full screen nor maximised.</summary>
    internal void TakesSize(QuorraWindow? window, uint width, uint height) => Library.Check(
        "quorra_settings_takes_size",
        Native.quorra_settings_takes_size(handle, QuorraWindow.HandleOf(window), width, height));

    /// <summary>The window closes at this size: why it was not kept, or the empty string.</summary>
    internal string ClosesAt(QuorraWindow? window, uint width, uint height)
    {
        nint settings = handle;
        return Library.ReadText("quorra_settings_closes_at", (into, cap, needed) =>
            Native.quorra_settings_closes_at(settings, QuorraWindow.HandleOf(window), width, height, into, cap, needed));
    }

    /// <summary>
    /// This window draws a clip's pictures itself (ADR 3578): a window opened under these settings
    /// plays a clip through the sound helper beside this program, where it is there, and hands
    /// each picture over through quorra_window_picture rather than handing the clip to
    /// Windows.System.Launcher.
    /// </summary>
    internal void ShowPictures() =>
        Library.Check("quorra_settings_show_pictures", Native.quorra_settings_show_pictures(handle, true));

    /// <summary>
    /// One command-line word and the one after it, read as quorra, quorra-gtk and quorra-qt read theirs:
    /// how many of the two were taken, and the sentence saying why where that is none.
    /// </summary>
    internal (int Used, string? Refused) Take(string word, string? next)
    {
        nuint used = 0;
        int status = Native.quorra_settings_take_next(handle, word, next, &used);
        if (status == Native.QUORRA_WRONG_KIND)
        {
            nint settings = handle;
            return (0, Library.ReadText(
                "quorra_settings_refusal",
                (into, cap, needed) => Native.quorra_settings_refusal(settings, into, cap, needed)));
        }
        Library.Check("quorra_settings_take_next", status);
        return ((int)used, used != 0 ? null : $"{word}: not a word this window takes");
    }

    /// <summary>A window opened now has each of its documents read by a confined worker beside this program,
    /// lent the fonts of this machine where <paramref name="machineFonts"/> says so. No call waits for one: the
    /// window asks for a look while it has something to hear (ADR 11810).</summary>
    internal void Confined(bool machineFonts) =>
        Library.Check("quorra_settings_confined", Native.quorra_settings_confined(handle, true, machineFonts, 0));

    /// <summary>The handle, for quorra_window_open_under, which takes a copy.</summary>
    internal nint Handle => handle;

    /// <summary>Releases the handle; a window opened under it keeps its own copy.</summary>
    public void Dispose()
    {
        if (handle != 0)
        {
            Native.quorra_settings_free(handle);
            handle = 0;
        }
    }
}

/// <summary>quorra_window: the loop the toolkit windows share, held for this one.</summary>
internal sealed unsafe partial class QuorraWindow : IDisposable
{
    private nint handle;

    private QuorraWindow(nint handle)
    {
        this.handle = handle;
    }

    /// <summary>Opens a window on the file at <paramref name="path"/>, at the levels stated.</summary>
    /// <remarks>Nothing is drawn until the first <see cref="Resize"/>, which joins the open.</remarks>
    internal static QuorraWindow Open(string path, QuorraSettings settings)
    {
        nint window = 0;
        Library.Check(
            "quorra_window_open_under",
            Native.quorra_window_open_under(path, null, settings.Handle, &window));
        return new QuorraWindow(window);
    }

    /// <summary>What confines whoever reads the document in front, each layer that holds and each that does
    /// not; null until its worker has started.</summary>
    internal string? Confinement() => Library.ReadTextOrNone("quorra_window_confinement",
        (into, cap, needed) => Native.quorra_window_confinement(handle, into, cap, needed));

    /// <summary>A window another call opened.</summary>
    internal static QuorraWindow Of(nint window) => new(window);

    /// <summary>Another document in the strip, brought to the front.</summary>
    internal void OpenBeside(string path) =>
        Library.Check("quorra_window_open_beside", Native.quorra_window_open_beside(handle, path));

    /// <summary>Another document in the strip, behind the one in front.</summary>
    internal void OpenBehind(string path) =>
        Library.Check("quorra_window_open_behind", Native.quorra_window_open_behind(handle, path));

    /// <summary>The viewport in device pixels, at <paramref name="scale"/> device pixels per logical one.</summary>
    internal void Resize(uint width, uint height, float scale) =>
        Library.Check("quorra_window_resize", Native.quorra_window_resize(handle, width, height, scale));

    /// <summary>The refresh of the display the window is on, in millihertz, or 0 where it states none (ADR 2510).</summary>
    internal void Refresh(uint millihertz) =>
        Library.Check("quorra_window_refresh", Native.quorra_window_refresh(handle, millihertz));

    /// <summary>Effective chrome after document preferences and presentation mode are resolved.</summary>
    internal WindowChrome Chrome
    {
        get
        {
            quorra_window_chrome_state chrome;
            Library.Check("quorra_window_chrome", Native.quorra_window_chrome(handle, &chrome));
            return new(chrome.menu_bar != 0, chrome.tool_bar != 0,
                chrome.window_ui != 0, chrome.other_windows != 0);
        }
    }

    /// <summary>Whether the window presents full screen now: Table 29's FullScreen (ADR 2308).</summary>
    internal bool FullScreen
    {
        get
        {
            byte full = 0;
            Library.Check("quorra_window_full_screen", Native.quorra_window_full_screen(handle, &full));
            return full != 0;
        }
    }

    /// <summary>Table 147's placement for the window <paramref name="extents"/> describes, in logical pixels; null where none is owed (ADR 2308).</summary>
    internal quorra_window_placement? Place(quorra_window_extents extents)
    {
        quorra_window_placement placed;
        int status = Native.quorra_window_place(handle, &extents, &placed);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_place", status);
        return placed;
    }

    /// <summary>One look at what runs beside the window.</summary>
    internal void Tick() => Library.Check("quorra_window_tick", Native.quorra_window_tick(handle));

    /// <summary>The loop has nothing left to do: the next page is read on a thread of its own, and <see cref="Tick"/> takes it in (ADR 4243).</summary>
    internal void Idle() => Library.Check("quorra_window_idle", Native.quorra_window_idle(handle));

    /// <summary>Milliseconds until the window wants <see cref="Tick"/>, or -1 while nothing runs beside it.</summary>
    internal int Interval => Native.quorra_window_interval(handle);

    /// <summary>The window was hidden or shown again: a presentation parks while nobody can see it (ADR 2300).</summary>
    internal void Shown(bool shown) => Library.Check("quorra_window_shown", Native.quorra_window_shown(handle, shown));

    /// <summary>A key was let go, or the page lost the keyboard: what a key does while it is held ends.</summary>
    internal void LetGo() => Library.Check("quorra_window_let_go", Native.quorra_window_let_go(handle));

    /// <summary>A key, with Shift and the platform's command modifier; the QUORRA_ACT_* left for this window and the number it carries.</summary>
    internal uint Press(uint key, bool shift, bool command, out float by)
    {
        uint act = Native.QUORRA_ACT_NOTHING;
        float carried = 0;
        Library.Check("quorra_window_press", Native.quorra_window_press(handle, key, shift, command, &act, &carried));
        by = carried;
        return act;
    }

    /// <summary>The wheel, in device pixels; a positive <paramref name="dy"/> moves the content up.</summary>
    internal void Scroll(float dx, float dy) =>
        Library.Check("quorra_window_scroll", Native.quorra_window_scroll(handle, dx, dy));

    /// <summary>
    /// The wheel, in device pixels, with the pointer at (<paramref name="x"/>, <paramref name="y"/>)
    /// in device pixels of the viewport: over a clip's picture that Table 291's /F 3 lets overflow
    /// its rectangle it scrolls the part shown, and elsewhere it moves the view as
    /// <see cref="Scroll"/> does (ADR 3901). Whether it was the picture's.
    /// </summary>
    internal bool Wheel(float dx, float dy, float x, float y)
    {
        byte picture = 0;
        Library.Check("quorra_window_wheel", Native.quorra_window_wheel(handle, dx, dy, x, y, &picture));
        return picture != 0;
    }

    /// <summary>
    /// Control and the wheel: <paramref name="travel"/> turned away from the person, in the
    /// QUORRA_WHEEL_* <paramref name="unit"/>, about the pointer in device pixels of the viewport;
    /// the steps taken, positive in (ADR 2152).
    /// </summary>
    internal int ZoomWheel(float travel, uint unit, float x, float y)
    {
        int steps = 0;
        Library.Check(
            "quorra_window_zoom_wheel",
            Native.quorra_window_zoom_wheel(handle, travel, unit, x, y, &steps));
        return steps;
    }

    /// <summary>Shift and Control as the keyboard holds them, which a script reads at its event; the window tells the core only what changed.</summary>
    internal void Keys(bool shift, bool modifier) =>
        Library.Check("quorra_window_keys", Native.quorra_window_keys(handle, shift, modifier, false));

    /// <summary>The pointer in device pixels of the viewport; whether it is now over a link.</summary>
    internal bool Pointer(float x, float y, uint action)
    {
        byte overLink = 0;
        Library.Check("quorra_window_pointer", Native.quorra_window_pointer(handle, x, y, action, &overLink));
        return overLink != 0;
    }

    /// <summary>The page area is on the screen; the first call that shows a page is the launch's first frame.</summary>
    internal void Presented() => Library.Check("quorra_window_presented", Native.quorra_window_presented(handle));

    /// <summary>How many documents the strip holds, and which is in front.</summary>
    internal (nuint Count, nuint Focused) Strip =>
        (Native.quorra_window_document_count(handle), Native.quorra_window_focused_document(handle));

    /// <summary>Brings the strip's document at <paramref name="index"/> to the front.</summary>
    internal void Choose(nuint index) =>
        Library.Check("quorra_window_choose_document", Native.quorra_window_choose_document(handle, index));

    /// <summary>Closes the document in front; true where it was the last, and the window is the caller's to close.</summary>
    internal bool CloseDocument()
    {
        byte last = 0;
        Library.Check("quorra_window_close_document", Native.quorra_window_close_document(handle, &last));
        return last != 0;
    }

    /// <summary>The window's close button: true where it may close now, false where a question about
    /// work that is in no file is owed instead, whose yes is owed back as a CLOSE record.</summary>
    internal bool Closing()
    {
        byte may = 0;
        Library.Check("quorra_window_closing", Native.quorra_window_closing(handle, &may));
        return may != 0;
    }

    /// <summary>The answer to a PASSWORD record: null for a prompt closed without one.</summary>
    internal void Password(ulong document, string? password) =>
        Library.CheckStillThere("quorra_window_password", Native.quorra_window_password(handle, document, password));

    /// <summary>The answer to the QUESTION record numbered <paramref name="question"/>.</summary>
    internal void Answer(ulong question, bool proceed) =>
        Library.CheckStillThere("quorra_window_answer_question",
            Native.quorra_window_answer_question(handle, question, proceed));

    /// <summary>The third button of the QUESTION record numbered <paramref name="question"/>. What is next
    /// to do comes back, a QUORRA_ACT_*.</summary>
    internal uint AnswerInstead(ulong question)
    {
        uint act = Native.QUORRA_ACT_NOTHING;
        Library.CheckStillThere("quorra_window_answer_question_instead",
            Native.quorra_window_answer_question_instead(handle, question, &act));
        return act;
    }

    /// <summary>The answer to an ARCHIVE record: the three steps are to be up, over the same document.</summary>
    internal void OpenArchiveSteps() =>
        Library.Check("quorra_window_archive_steps_open", Native.quorra_window_archive_steps_open(handle));

    /// <summary>The answer to a TYPING_LANGUAGE record: a BCP 47 tag, the empty text for none, or null where the question was closed and the held save is not made (ADR 5125).</summary>
    internal void TypingLanguage(string? answer) =>
        Library.Check("quorra_window_typing_language", Native.quorra_window_typing_language(handle, answer));

    /// <summary>The answer to a FREE_TEXT record: what the free text annotation says next, or null where the editor was closed and nothing is sent (ADR 8430).</summary>
    internal void SetFreeText(string? text) =>
        Library.CheckStillThere("quorra_window_set_free_text", Native.quorra_window_set_free_text(handle, text));

    /// <summary>Which file the document in front is, held while this host's picker is up for <see cref="AttachChosen"/> (ADR 10011).</summary>
    internal ulong DocumentShown()
    {
        ulong shown = 0;
        Library.Check("quorra_window_document_shown", Native.quorra_window_document_shown(handle, &shown));
        return shown;
    }

    /// <summary>The file at <paramref name="path"/>, chosen in this host's picker over the document that was <paramref name="shown"/> then, read by the library to be attached: carried to the next press on the page where <paramref name="toPage"/>, else into the document. Where another document is in front by now it is attached to neither, which the library says (ADRs 4147, 8430, 10011).</summary>
    internal void AttachChosen(ulong shown, string path, bool toPage) =>
        Library.Check("quorra_window_attach_chosen_for", Native.quorra_window_attach_chosen_for(handle, shown, path, toPage));

    /// <summary>"Remove an Attached File…": the names the library offers a removal from, kept by it, read in its order; none is said by the library and is an empty list (ADR 8494).</summary>
    internal IReadOnlyList<string> OfferDetach()
    {
        nuint count = 0;
        Library.Check("quorra_window_offer_detach", Native.quorra_window_offer_detach(handle, &count));
        var names = new List<string>(checked((int)count));
        for (nuint at = 0; at < count; at++)
        {
            nuint index = at;
            names.Add(Library.ReadText("quorra_window_detachable_name",
                (into, cap, needed) => Native.quorra_window_detachable_name(handle, index, into, cap, needed)));
        }
        return names;
    }

    /// <summary>The offered file at <paramref name="index"/> taken out of the document, and the offer closed (ADR 8494).</summary>
    internal void Detach(int index) =>
        Library.CheckStillThere("quorra_window_detach", Native.quorra_window_detach(handle, checked((nuint)index)));

    /// <summary>The default answer to a FRESH_COPY record: the copy under the document's own handler is written beside the document (ADR 4219).</summary>
    internal void FreshCopy() =>
        Library.Check("quorra_window_fresh_copy", Native.quorra_window_fresh_copy(handle));

    /// <summary>The other answer to a FRESH_COPY record: the copy at revision 6, AES-256, under the user and owner passwords typed for it (ADR 4331).</summary>
    internal void FreshCopyRevision6(string user, string owner) =>
        Library.Check("quorra_window_fresh_copy_revision6", Native.quorra_window_fresh_copy_revision6(handle, user, owner));

    /// <summary>The answer to a SCRIPT record, as a QUORRA_SCRIPT_ANSWER_*.</summary>
    internal void AnswerScript(ulong document, uint how) =>
        Library.CheckStillThere(
            "quorra_window_answer_script",
            Native.quorra_window_answer_script(handle, document, how, 0, null));

    /// <summary>The print a PRINT record let through is over.</summary>
    internal void PrintFinished() =>
        Library.CheckStillThere("quorra_window_print_finish", Native.quorra_window_print_finish(handle));

    /// <summary>Everything owed since the last call, copied out and the batch freed; <paramref name="unread"/>
    /// is told of a record that could not be read.</summary>
    internal List<Owed> TakeOwed(Action<string> unread)
    {
        nint taken = 0;
        Library.Check("quorra_window_take_owed", Native.quorra_window_take_owed(handle, &taken));
        // The batch's handle by value, as ReadOwed's lambda captures it.
        nint owed = taken;
        try
        {
            var records = new List<Owed>();
            nuint count = Native.quorra_owed_count(owed);
            for (nuint index = 0; index < count; index++)
            {
                // Each record is read on its own: one the library refuses to give up is told of
                // and the rest of the batch is still read, since a record dropped with
                // the ones after it can leave a question's single slot waiting for an answer this
                // window was never asked for (review 2396, I02).
                try
                {
                    records.Add(ReadOwed(owed, index));
                }
                catch (QuorraException refused)
                {
                    unread($"record {index} of what the window owed: {refused.Message}");
                }
            }
            return records;
        }
        finally
        {
            Native.quorra_owed_free(owed);
        }
    }

    // One record of a batch quorra_window_take_owed handed over, copied out.
    private static Owed ReadOwed(nint owed, nuint index)
    {
        uint kind = 0;
        Library.Check("quorra_owed_kind", Native.quorra_owed_kind(owed, index, &kind));
        nuint at = index;
        string text = Library.ReadTextOfAnyKind(
            "quorra_owed_text",
            (into, cap, needed) => Native.quorra_owed_text(owed, at, into, cap, needed));
        ulong document = 0;
        if (kind is Native.QUORRA_OWED_PASSWORD
            or Native.QUORRA_OWED_SCRIPT
            or Native.QUORRA_OWED_SCRIPT_WITHDRAWN)
        {
            Library.Check("quorra_owed_document", Native.quorra_owed_document(owed, index, &document));
        }
        ulong question = 0;
        QuestionLabels? labels = null;
        if (kind == Native.QUORRA_OWED_QUESTION)
        {
            Library.Check("quorra_owed_question", Native.quorra_owed_question(owed, index, &question));
            string Label(uint part) => Library.ReadText(
                "quorra_owed_question_label",
                (into, cap, needed) => Native.quorra_owed_question_label(owed, at, part, into, cap, needed));
            labels = new QuestionLabels(
                Label(Native.QUORRA_QUESTION_LABEL_TITLE),
                Label(Native.QUORRA_QUESTION_LABEL_GO_AHEAD),
                Label(Native.QUORRA_QUESTION_LABEL_DO_NOT),
                Label(Native.QUORRA_QUESTION_LABEL_INSTEAD));
        }
        uint changed = 0;
        var fresh = new List<bool>();
        if (kind == Native.QUORRA_OWED_REPAINT)
        {
            Library.Check("quorra_owed_repaint", Native.quorra_owed_repaint(owed, index, &changed));
            // One answer per picture shown, QUORRA_OUT_OF_RANGE past the last.
            for (nuint frame = 0; ; frame++)
            {
                byte isFresh = 0;
                int status = Native.quorra_owed_repaint_fresh(owed, index, frame, &isFresh);
                if (status == Native.QUORRA_OUT_OF_RANGE)
                {
                    break;
                }
                Library.Check("quorra_owed_repaint_fresh", status);
                fresh.Add(isFresh != 0);
            }
        }
        if (kind == Native.QUORRA_OWED_CONTROLS)
        {
            // One answer per control placed, QUORRA_OUT_OF_RANGE past the last.
            for (nuint control = 0; ; control++)
            {
                byte again = 0;
                int status = Native.quorra_owed_control_remade(owed, index, control, &again);
                if (status == Native.QUORRA_OUT_OF_RANGE)
                {
                    break;
                }
                Library.Check("quorra_owed_control_remade", status);
                fresh.Add(again != 0);
            }
        }
        if (kind == Native.QUORRA_OWED_PANELS)
        {
            // One answer per panel, QUORRA_OUT_OF_RANGE past the last.
            for (nuint tab = 0; ; tab++)
            {
                byte again = 0;
                int status = Native.quorra_owed_panel_remade(owed, index, tab, &again);
                if (status == Native.QUORRA_OUT_OF_RANGE)
                {
                    break;
                }
                Library.Check("quorra_owed_panel_remade", status);
                fresh.Add(again != 0);
            }
        }
        if (kind == Native.QUORRA_OWED_MARKED_BAR)
        {
            Library.Check("quorra_owed_marked_bar", Native.quorra_owed_marked_bar(owed, index, &changed));
        }
        int? panel = null;
        if (kind == Native.QUORRA_OWED_CHROME)
        {
            int requested = 0;
            int status = Native.quorra_owed_chrome_panel(owed, index, &requested);
            if (status != Native.QUORRA_NO_ANSWER)
            {
                Library.Check("quorra_owed_chrome_panel", status);
                panel = requested;
            }
        }
        int errand = -1;
        if (kind == Native.QUORRA_OWED_BEGIN_ERRAND)
        {
            nuint place = 0;
            Library.Check("quorra_owed_errand", Native.quorra_owed_errand(owed, index, &place));
            errand = checked((int)place);
        }
        return new Owed(kind, text, document, changed, fresh,
            kind == Native.QUORRA_OWED_SCRIPT ? ReadScript(owed, at) : null,
            kind == Native.QUORRA_OWED_PRINT ? ReadPrint(owed, at) : null, panel, question, labels,
            errand);
    }

    /// <summary>The pictures the page area shows: the viewer's frames and the stand-ins.</summary>
    /// <remarks>
    /// Only the pixels of a picture <paramref name="fresh"/> calls new are copied; a picture past
    /// its list, which a caller holding no record has, is copied whole.
    /// </remarks>
    internal List<Picture> Pictures(IReadOnlyList<bool> fresh)
    {
        var pictures = new List<Picture>();
        nuint count = Native.quorra_window_frame_count(handle);
        for (nuint frame = 0; frame < count; frame++)
        {
            quorra_frame info = default;
            uint shownWidth = 0;
            uint shownHeight = 0;
            Library.Check(
                "quorra_window_frame",
                Native.quorra_window_frame(handle, frame, &info, &shownWidth, &shownHeight));
            // One layout exists, and it is a number rather than an assumption so that a second
            // would be refused here by name instead of drawn as the wrong colours (ADR 0247).
            if (info.format != Native.QUORRA_FORMAT_RGBA8)
            {
                throw new QuorraException($"quorra_window_frame: picture {frame} is in layout {info.format}, which this window does not draw");
            }
            if (info.bytes > int.MaxValue)
            {
                throw new QuorraException($"quorra_window_frame: picture {frame} is {info.bytes} bytes, past what a .NET array holds");
            }
            byte[]? pixels = null;
            if (frame >= (nuint)fresh.Count || fresh[(int)frame])
            {
                pixels = new byte[(int)info.bytes];
                nuint written = 0;
                fixed (byte* into = pixels)
                {
                    Library.Check(
                        "quorra_window_frame_copy",
                        Native.quorra_window_frame_copy(handle, frame, into, info.bytes, &written));
                }
            }
            pictures.Add(new Picture(
                info.width,
                info.height,
                info.origin_x,
                info.origin_y,
                shownWidth,
                shownHeight,
                pixels));
        }
        return pictures;
    }

    /// <summary>A clip's picture over its screen annotation, or null where none is up (ADR 3578).</summary>
    /// <remarks>Read on QUORRA_REPAINT_PICTURE, and copied whole: each one is a new picture.</remarks>
    internal Picture? ClipPicture()
    {
        uint width = 0;
        uint height = 0;
        uint format = 0;
        nuint bytes = 0;
        float originX = 0;
        float originY = 0;
        uint shownWidth = 0;
        uint shownHeight = 0;
        int status = Native.quorra_window_picture(
            handle, &width, &height, &format, &bytes, &originX, &originY, &shownWidth, &shownHeight);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_picture", status);
        if (format != Native.QUORRA_FORMAT_RGBA8)
        {
            throw new QuorraException($"quorra_window_picture: a clip's picture is in layout {format}, which this window does not draw");
        }
        if (bytes > int.MaxValue)
        {
            throw new QuorraException($"quorra_window_picture: a clip's picture is {bytes} bytes, past what a .NET array holds");
        }
        byte[] pixels = new byte[(int)bytes];
        nuint written = 0;
        fixed (byte* into = pixels)
        {
            Library.Check(
                "quorra_window_picture_copy",
                Native.quorra_window_picture_copy(handle, into, bytes, &written));
        }
        return new Picture(width, height, originX, originY, shownWidth, shownHeight, pixels);
    }

    /// <summary>The marks over the page shown, read through the handles the window hands over.</summary>
    /// <remarks>QUORRA_NO_ANSWER, a window with no document in front yet, is no marks.</remarks>
    /// <remarks>
    /// Each owning handle is read and freed by <see cref="Shapes"/> before the next is taken, so a
    /// check that throws after one has been taken leaks none (review 2396, I07).
    /// </remarks>
    internal Marks Marks()
    {
        nint selection = 0;
        List<float[]> selected = Shapes(
            "quorra_window_selection_quads", Native.quorra_window_selection_quads(handle, &selection), selection);
        nint highlight = 0;
        List<float[]> highlighted = Shapes(
            "quorra_window_highlight_quads", Native.quorra_window_highlight_quads(handle, &highlight), highlight);
        var corners = new float[8];
        int focused;
        fixed (float* quad = corners)
        {
            focused = Native.quorra_window_focused_annotation(handle, null, null, quad);
        }
        if (!Library.IsNothing(focused))
        {
            Library.Check("quorra_window_focused_annotation", focused);
        }
        var outline = new float[8];
        int holding;
        fixed (float* quad = outline)
        {
            holding = Native.quorra_window_held_annotation(handle, null, null, quad);
        }
        if (!Library.IsNothing(holding))
        {
            Library.Check("quorra_window_held_annotation", holding);
        }
        return new Marks(
            selected,
            Occurrences(),
            highlighted,
            focused == Native.QUORRA_OK ? corners : null,
            Traced(),
            holding == Native.QUORRA_OK ? outline : null,
            CommentRing());
    }

    /// <summary>
    /// Each placed control's size, four a control in logical pixels — the width and height it was
    /// asked to occupy, then the least it can be — and the magnification at which every one fits,
    /// or zero where they fit now (ADR 2169).
    /// </summary>
    internal float ControlsMeasured(IReadOnlyList<int> sizes)
    {
        var values = new int[sizes.Count];
        for (int index = 0; index < values.Length; index++)
        {
            values[index] = sizes[index];
        }
        float magnification = 0;
        fixed (int* first = values)
        {
            Library.Check(
                "quorra_window_controls_measured",
                Native.quorra_window_controls_measured(handle, values.Length == 0 ? null : first, (nuint)(values.Length / 4), &magnification));
        }
        return magnification;
    }

    /// <summary>Activates an object: here, a popup window's, which closes it (quorra.h).</summary>
    internal void Activate(uint number, ushort generation) =>
        Library.Check("quorra_window_activate", Native.quorra_window_activate(handle, number, generation));

    /// <summary>§12.5.6.14's open popup windows on the page shown, in /Annots order.</summary>
    internal List<Note> Popups()
    {
        nint taken = 0;
        int status = Native.quorra_window_popups_read(handle, &taken);
        var notes = new List<Note>();
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return notes;
        }
        Library.Check("quorra_window_popups_read", status);
        nint popups = taken;
        try
        {
            nuint count = Native.quorra_popups_len(popups);
            for (nuint index = 0; index < count; index++)
            {
                nuint at = index;
                uint number = 0;
                ushort generation = 0;
                byte hasParent = 0;
                uint parentNumber = 0;
                ushort parentGeneration = 0;
                Library.Check(
                    "quorra_popup_object",
                    Native.quorra_popup_object(popups, at, &number, &generation, &hasParent, &parentNumber, &parentGeneration));
                var quad = new float[8];
                fixed (float* into = quad)
                {
                    Library.Check("quorra_popup_quad", Native.quorra_popup_quad(popups, at, into));
                }
                var colour = new float[3];
                int coloured;
                fixed (float* into = colour)
                {
                    coloured = Native.quorra_popup_colour(popups, at, into);
                }
                if (coloured != Native.QUORRA_NO_ANSWER)
                {
                    Library.Check("quorra_popup_colour", coloured);
                }
                nuint paragraphs = 0;
                nuint unapplied = 0;
                int rich = Native.quorra_popup_rich(popups, at, 0, &paragraphs, &unapplied);
                if (rich != Native.QUORRA_NO_ANSWER)
                {
                    Library.Check("quorra_popup_rich", rich);
                }
                notes.Add(new Note(
                    number,
                    generation,
                    quad,
                    NoteText(popups, at, Native.QUORRA_NOTE_TITLE),
                    NoteText(popups, at, Native.QUORRA_NOTE_CONTENTS),
                    NoteText(popups, at, Native.QUORRA_NOTE_MODIFIED),
                    coloured == Native.QUORRA_OK ? colour : null,
                    rich == Native.QUORRA_OK));
            }
            return notes;
        }
        finally
        {
            Native.quorra_popups_free(popups);
        }
    }

    // One of a popup's three strings, as quorra_popup_text answers it.
    private static string NoteText(nint popups, nuint index, uint which) =>
        Library.ReadText(
            "quorra_popup_text",
            (into, cap, needed) => Native.quorra_popup_text(popups, index, which, into, cap, needed));

    // §12.9's traced path, in the two-call idiom over floats.
    private float[] Traced()
    {
        nuint needed = 0;
        // The sizing call answers QUORRA_BUFFER_TOO_SMALL wherever there is a point to copy.
        int sized = Native.quorra_window_traced_path(handle, null, 0, &needed);
        if (sized != Native.QUORRA_BUFFER_TOO_SMALL)
        {
            Library.Check("quorra_window_traced_path", sized);
        }
        var points = new float[checked((int)needed)];
        if (points.Length == 0)
        {
            return points;
        }
        fixed (float* into = points)
        {
            Library.Check(
                "quorra_window_traced_path",
                Native.quorra_window_traced_path(handle, into, needed, &needed));
        }
        return points;
    }

    /// <summary>The fields with a widget on the page shown, one record for each widget.</summary>
    /// <remarks>
    /// A walk of §12.7.4.1's field tree, so it is read when the controls are built or moved and
    /// after a commit, never on a pointer's move (quorra.h).
    /// </remarks>
    internal List<Placed> Controls()
    {
        nint taken = 0;
        int status = Native.quorra_window_fields_read(handle, &taken);
        var placed = new List<Placed>();
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return placed;
        }
        Library.Check("quorra_window_fields_read", status);
        nint fields = taken;
        try
        {
            nuint count = Native.quorra_fields_len(fields);
            for (nuint index = 0; index < count; index++)
            {
                nuint field = index;
                string name = Library.ReadText(
                    "quorra_field_name",
                    (into, cap, needed) => Native.quorra_field_name(fields, field, Native.QUORRA_TEXT_QUALIFIED, into, cap, needed));
                string shown = Library.ReadText(
                    "quorra_field_name",
                    (into, cap, needed) => Native.quorra_field_name(fields, field, Native.QUORRA_TEXT_SHOWN, into, cap, needed));
                uint kind = 0;
                uint flags = 0;
                Library.Check("quorra_field_control", Native.quorra_field_control(fields, field, &kind, &flags));
                uint maxLength = 0;
                uint cells = 0;
                Library.Check("quorra_field_limits", Native.quorra_field_limits(fields, field, &maxLength, &cells));
                string? value = Library.ReadTextOrNone(
                    "quorra_field_value",
                    (into, cap, needed) => Native.quorra_field_value(fields, field, into, cap, needed));
                string? displayed = Library.ReadTextOrNone(
                    "quorra_field_displayed",
                    (into, cap, needed) => Native.quorra_field_displayed(fields, field, into, cap, needed));
                (List<string> options, List<bool> chosen) = Options(fields, field);
                nuint widgets = 0;
                Library.Check("quorra_field_widget_count", Native.quorra_field_widget_count(fields, field, &widgets));
                for (nuint widget = 0; widget < widgets; widget++)
                {
                    uint number = 0;
                    ushort generation = 0;
                    byte on = 0;
                    var quad = new float[8];
                    fixed (float* into = quad)
                    {
                        Library.Check(
                            "quorra_field_widget",
                            Native.quorra_field_widget(fields, field, widget, &number, &generation, into, &on));
                    }
                    byte turned = 0;
                    Library.Check(
                        "quorra_field_widget_words_turned",
                        Native.quorra_field_widget_words_turned(fields, field, widget, &turned));
                    placed.Add(new Placed(
                        name, shown, kind, flags, value, displayed,
                        (flags & Native.QUORRA_FIELD_MAX_LEN) != 0 ? maxLength : null, cells, options, chosen,
                        number, generation, quad, on != 0, turned != 0));
                }
            }
            return placed;
        }
        finally
        {
            Native.quorra_fields_free(fields);
        }
    }

    /// <summary>A placed control's text, as typed.</summary>
    internal void SetFieldText(string field, string text) =>
        Library.Check("quorra_window_set_field_text", Native.quorra_window_set_field_text(handle, field, text));

    /// <summary>A placed control finished with: Enter in a single-line field, or the keyboard taken elsewhere.</summary>
    internal void CommitField(string field) =>
        Library.Check("quorra_window_commit_field", Native.quorra_window_commit_field(handle, field));

    /// <summary>A placed control's field committed by Enter, which XFA 3.3 page 402 numbers (ADR 2755).</summary>
    internal void CommitFieldOnEnter(string field) =>
        Library.Check("quorra_window_commit_field_on_enter", Native.quorra_window_commit_field_on_enter(handle, field));

    /// <summary>Escape in a placed control: what was typed into the field is abandoned (ADR 2756).</summary>
    internal void CancelField(string field) =>
        Library.Check("quorra_window_cancel_field", Native.quorra_window_cancel_field(handle, field));

    /// <summary>A combo box's drop-down list asked for, displayed at QUORRA_OWED_LIST_OPENS (ADR 2791).</summary>
    internal void OpeningList(string field) =>
        Library.Check("quorra_window_opening_list", Native.quorra_window_opening_list(handle, field));

    /// <summary>The list granted is displayed: XFA 3.3 page 392's postOpen (ADR 2791).</summary>
    internal void OpenedList(string field) =>
        Library.Check("quorra_window_opened_list", Native.quorra_window_opened_list(handle, field));

    /// <summary>The platform's opener did not open what a QUORRA_OWED_OPEN_FILE or
    /// QUORRA_OWED_OPEN_URI record named, for <paramref name="why"/>: said in the window (ADR 3217).</summary>
    internal void OpenFailed(string handed, string why) =>
        Library.Check("quorra_window_open_failed", Native.quorra_window_open_failed(handle, handed, why));

    /// <summary>A check box's or radio button's widget clicked towards <paramref name="on"/>: its value and
    /// what turning it does, so no <see cref="Activate"/> goes with it (ADR 10147).</summary>
    internal void ToggleField(uint number, ushort generation, bool on) =>
        Library.Check("quorra_window_toggle_field", Native.quorra_window_toggle_field(handle, number, generation, on));

    /// <summary>Which of a choice field's options are chosen, by their index in /Opt.</summary>
    internal void SetFieldOptions(string field, IReadOnlyList<nuint> chosen)
    {
        var options = new nuint[chosen.Count];
        for (int index = 0; index < options.Length; index++)
        {
            options[index] = chosen[index];
        }
        fixed (nuint* first = options)
        {
            Library.Check(
                "quorra_window_set_field_options",
                Native.quorra_window_set_field_options(handle, field, options.Length == 0 ? null : first, (nuint)options.Length));
        }
    }

    /// <summary>Releases the window and every document it holds.</summary>
    public void Dispose()
    {
        if (handle != 0)
        {
            Native.quorra_window_free(handle);
            handle = 0;
        }
    }

    // A handle of quadrilaterals copied out and freed; QUORRA_NO_ANSWER is a window with no
    // document in front yet, which has none.
    private static List<float[]> Shapes(string entryPoint, int status, nint quads)
    {
        var shapes = new List<float[]>();
        if (Library.IsNothing(status))
        {
            return shapes;
        }
        // The check inside the try: a handle the call answered beside a refusal is freed too.
        try
        {
            Library.Check(entryPoint, status);
            nuint count = Native.quorra_quads_len(quads);
            for (nuint index = 0; index < count; index++)
            {
                var corners = new float[8];
                fixed (float* into = corners)
                {
                    Library.Check("quorra_quads_get", Native.quorra_quads_get(quads, index, into));
                }
                shapes.Add(corners);
            }
            return shapes;
        }
        finally
        {
            Native.quorra_quads_free(quads);
        }
    }

    // Every occurrence of the find bar's needle on the page shown, each occurrence's shapes in one list.
    private List<float[]> Occurrences()
    {
        nint taken = 0;
        int status = Native.quorra_window_find_matches(handle, &taken);
        var shapes = new List<float[]>();
        if (Library.IsNothing(status))
        {
            return shapes;
        }
        Library.Check("quorra_window_find_matches", status);
        nint matches = taken;
        try
        {
            nuint count = Native.quorra_matches_len(matches);
            for (nuint index = 0; index < count; index++)
            {
                nint quads = 0;
                int found = Native.quorra_matches_quads(matches, index, &quads);
                shapes.AddRange(Shapes("quorra_matches_quads", found, quads));
            }
            return shapes;
        }
        finally
        {
            Native.quorra_matches_free(matches);
        }
    }

    // A choice field's /Opt labels and whether each is chosen; none for any other field.
    private static (List<string> Labels, List<bool> Chosen) Options(nint fields, nuint field)
    {
        var labels = new List<string>();
        var chosen = new List<bool>();
        nuint count = 0;
        Library.Check("quorra_field_option_count", Native.quorra_field_option_count(fields, field, &count));
        for (nuint index = 0; index < count; index++)
        {
            nuint option = index;
            labels.Add(Library.ReadText(
                "quorra_field_option",
                (into, cap, needed) => Native.quorra_field_option(fields, field, option, Native.QUORRA_TEXT_LABEL, into, cap, needed)));
            byte selected = 0;
            Library.Check(
                "quorra_field_option_selected",
                Native.quorra_field_option_selected(fields, field, option, &selected));
            chosen.Add(selected != 0);
        }
        return (labels, chosen);
    }
}
