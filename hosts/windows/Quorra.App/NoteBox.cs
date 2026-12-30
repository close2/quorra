// The box of a note: a comment with its answers, and where a person writes (ADR 11421). What it says and
// what a press does is the library's; here are WinUI's controls, the keyboard and where it is put up.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.Foundation;
using Windows.System;
using DispatcherQueuePriority = Microsoft.UI.Dispatching.DispatcherQueuePriority;

namespace Quorra.App;

/// <summary>What somebody said: the comment itself, or an answer to it.</summary>
/// <param name="Who">Who.</param>
/// <param name="When">When.</param>
/// <param name="Words">What.</param>
/// <param name="States">What it was marked as, a line for each.</param>
/// <param name="Depth">How far an answer stands in.</param>
internal sealed record Remark(string Who, string When, string Words, string States, int Depth);

/// <summary>A button of the box.</summary>
/// <param name="Which">Its QUORRA_BOX_BUTTON_*.</param>
/// <param name="Label">What it is called.</param>
/// <param name="Tip">What it will do, or why it can do nothing now.</param>
/// <param name="Enabled">Whether it can do something now.</param>
/// <param name="On">Whether it is a tick that is on; null for one that is no tick.</param>
internal sealed record BoxButton(uint Which, string Label, string Tip, bool Enabled, bool? On);

/// <summary>The library's box as it was read, held until another takes its place.</summary>
internal sealed unsafe class NoteBoxRead : IDisposable
{
    private nint handle;

    internal NoteBoxRead(nint box)
    {
        handle = box;
        uint field = 0;
        nuint answers = 0;
        nuint buttons = 0;
        Library.Check("quorra_note_box_shape", Native.quorra_note_box_shape(box, &field, &answers, &buttons));
        Field = field;
        Name = Text(Native.QUORRA_BOX_NAME);
        Said = new Remark(Text(Native.QUORRA_BOX_WHO), Text(Native.QUORRA_BOX_WHEN),
            Text(Native.QUORRA_BOX_WORDS), Text(Native.QUORRA_BOX_STATES), 0);
        More = Text(Native.QUORRA_BOX_MORE);
        FieldLabel = Text(Native.QUORRA_BOX_FIELD_LABEL);
        FieldText = Text(Native.QUORRA_BOX_FIELD_TEXT);
        var all = new List<Remark>(checked((int)answers));
        for (nuint index = 0; index < answers; index++)
        {
            nuint depth = 0;
            Library.Check("quorra_note_box_depth", Native.quorra_note_box_depth(box, index, &depth));
            all.Add(new Remark(Text(Native.QUORRA_BOX_ANSWER_WHO, index), Text(Native.QUORRA_BOX_ANSWER_WHEN, index),
                Text(Native.QUORRA_BOX_ANSWER_WORDS, index), Text(Native.QUORRA_BOX_ANSWER_STATES, index),
                (int)Math.Min(depth, 8)));
        }
        Answers = all;
        var row = new List<BoxButton>(checked((int)buttons));
        for (nuint index = 0; index < buttons; index++)
        {
            uint which = 0;
            byte enabled = 0;
            byte ticks = 0;
            byte on = 0;
            Library.Check("quorra_note_box_button",
                Native.quorra_note_box_button(box, index, &which, &enabled, &ticks, &on));
            row.Add(new BoxButton(which, Text(Native.QUORRA_BOX_BUTTON_LABEL, index),
                Text(Native.QUORRA_BOX_BUTTON_TIP, index), enabled != 0, ticks != 0 ? on != 0 : null));
        }
        Buttons = row;
    }

    internal uint Field { get; }

    internal string Name { get; }

    internal Remark Said { get; }

    internal string More { get; }

    internal string FieldLabel { get; }

    internal string FieldText { get; }

    internal IReadOnlyList<Remark> Answers { get; }

    internal IReadOnlyList<BoxButton> Buttons { get; }

    /// <summary>Whether <paramref name="other"/> is this box in the same stage saying the same.</summary>
    internal bool StandsAs(NoteBoxRead other) => Native.quorra_note_box_stands_as(handle, other.handle) != 0;

    /// <inheritdoc/>
    public void Dispose()
    {
        Native.quorra_note_box_free(handle);
        handle = 0;
    }

    private string Text(uint part, nuint index = 0) => Library.ReadText("quorra_note_box_text",
        (into, cap, needed) => Native.quorra_note_box_text(handle, part, index, into, cap, needed));
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The box as it is now, or null while none is up.</summary>
    internal NoteBoxRead? NoteBox()
    {
        nint box = 0;
        int status = Native.quorra_window_note_box_read(handle, &box);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_note_box_read", status);
        return new NoteBoxRead(box);
    }

    /// <summary>Where a box of this size stands in <paramref name="room"/>, in device pixels; null while none is up.</summary>
    internal Point? NoteBoxPlace(Size size, Rect room)
    {
        float x = 0;
        float y = 0;
        float* free = stackalloc float[] { (float)room.X, (float)room.Y, (float)room.Width, (float)room.Height };
        int status = Native.quorra_window_note_box_place(handle, (float)size.Width, (float)size.Height, free, &x, &y);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_note_box_place", status);
        return new Point(x, y);
    }

    internal void NoteBoxTyped(string text) =>
        Library.Check("quorra_window_note_box_typed", Native.quorra_window_note_box_typed(handle, text));

    internal void NoteBoxPress(uint which) =>
        Library.Check("quorra_window_note_box_press", Native.quorra_window_note_box_press(handle, which));

    internal void NoteBoxLeave() =>
        Library.Check("quorra_window_note_box_leave", Native.quorra_window_note_box_leave(handle));

    /// <summary>A popup's window was pressed: the box of its comment comes in its place.</summary>
    internal void OpenNote(uint number, ushort generation) =>
        Library.Check("quorra_window_open_note", Native.quorra_window_open_note(handle, number, generation));
}

/// <summary>The box over the page, made again whenever the library has another one.</summary>
internal sealed class NoteBox
{
    // How wide the box is where the page has the room, how tall its reading part grows before it scrolls
    // and how little it keeps, and how tall the field is; all at the size of text Windows begins with.
    private const double Wide = 320;
    private const double Tallest = 260;
    private const double Least = 40;
    private const double FieldTall = 84;

    // The least the page keeps free on each side of the box, and how far an answer stands in.
    private const double Margin = 8;
    private const double Step = 14;

    private readonly PageArea area;
    private readonly Func<Rect> room;
    private readonly Func<string, Style> look;
    private readonly Func<double> textScale;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<string> say;
    private readonly Action toThePage;

    private NoteBoxRead? read;
    private Border? box;
    private ScrollViewer? reads;
    private StackPanel? row;
    private TextBox? field;
    private Control? first;

    /// <summary>No box over <paramref name="area"/> yet.</summary>
    internal NoteBox(PageArea area, Func<Rect> room, Func<string, Style> look, Func<double> textScale,
        Func<QuorraWindow?> window, Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit,
        Action<string> say, Action toThePage)
    {
        this.area = area;
        this.room = room;
        this.look = look;
        this.textScale = textScale;
        this.window = window;
        this.guard = guard;
        this.commit = commit;
        this.say = say;
        this.toThePage = toThePage;
    }

    /// <summary>The box as the library has it now, at <paramref name="scale"/> device pixels to a logical one.</summary>
    internal void Show(QuorraWindow open, double scale)
    {
        NoteBoxRead? now = open.NoteBox();
        if (now is not null && read is not null && read.StandsAs(now))
        {
            now.Dispose();
            Place(open, scale);
            return;
        }
        bool hadIt = box is not null && area.XamlRoot is not null
            && Faces.IsWithin(FocusManager.GetFocusedElement(area.XamlRoot) as DependencyObject, box);
        Border? before = box;
        read?.Dispose();
        read = now;
        box = null;
        reads = null;
        row = null;
        // First of all, since taking the box away takes the keyboard from its field, which is no box's now.
        field = null;
        if (before is not null)
        {
            area.OverLayer.Children.Remove(before);
        }
        first = null;
        if (now is null)
        {
            if (hadIt)
            {
                toThePage();
            }
            return;
        }
        box = Made(now);
        area.OverLayer.Children.Add(box);
        Place(open, scale);
        TakeTheKeyboard(box);
    }

    /// <summary>The box put where the library has it stand now, and made as large as its room lets it be.</summary>
    internal void Place(QuorraWindow open, double scale)
    {
        if (box is null || row is null || scale <= 0)
        {
            return;
        }
        Rect free = room();
        double most = Math.Max(1, free.Width - (2 * Margin));
        // In large text the buttons beside each other ask for more than the words; where even the page has
        // not the room they stand beneath each other.
        row.Orientation = Orientation.Horizontal;
        box.Width = double.NaN;
        row.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        double around = box.Padding.Left + box.Padding.Right + box.BorderThickness.Left + box.BorderThickness.Right;
        double wanted = Math.Max(Wide * Math.Min(textScale(), 1.5), row.DesiredSize.Width + around);
        row.Orientation = row.DesiredSize.Width + around > most ? Orientation.Vertical : Orientation.Horizontal;
        box.Width = Math.Min(wanted, most);
        if (reads is not null)
        {
            reads.MaxHeight = Tallest;
        }
        box.UpdateLayout();
        // In a window too low for the whole, the part that is read gives way: it scrolls.
        double over = box.ActualHeight - (free.Height - (2 * Margin));
        if (over > 0 && reads is not null)
        {
            reads.MaxHeight = Math.Max(Least, reads.ActualHeight - over);
            box.UpdateLayout();
        }
        var size = new Size(box.ActualWidth * scale, box.ActualHeight * scale);
        var device = new Rect(free.X * scale, free.Y * scale, free.Width * scale, free.Height * scale);
        if (open.NoteBoxPlace(size, device) is Point at)
        {
            Canvas.SetLeft(box, at.X / scale);
            Canvas.SetTop(box, at.Y / scale);
        }
    }

    // The field, or the first button. Later, because the key that brought the box is still to be read as a
    // letter, and it would be the first one in the field.
    private void TakeTheKeyboard(Border of) => area.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
    {
        if (!ReferenceEquals(of, box))
        {
            return;
        }
        if (field is not null)
        {
            field.Focus(FocusState.Programmatic);
            field.Select(field.Text.Length, 0);
        }
        else
        {
            first?.Focus(FocusState.Keyboard);
        }
    });

    private Border Made(NoteBoxRead shown)
    {
        var all = new NamedLine(shown.Name, AutomationControlType.Group)
        {
            Orientation = Orientation.Vertical,
            Spacing = 6,
            // Tab goes round in the box; Escape and a press on the page leave it.
            TabFocusNavigation = KeyboardNavigationMode.Cycle,
        };
        if (shown.Said.Who.Length != 0 || shown.Said.When.Length != 0)
        {
            all.Children.Add(Head(shown.Said));
        }
        reads = Reading(shown);
        // An answer stands under what it answers; a note's own words where the note's words were.
        bool answers = shown.Said.Words.Length != 0;
        if (reads is not null && answers)
        {
            all.Children.Add(reads);
        }
        if (shown.Field != Native.QUORRA_BOX_FIELD_NONE)
        {
            all.Children.Add(field = Field(shown));
        }
        if (reads is not null && !answers)
        {
            all.Children.Add(reads);
        }
        row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        foreach (BoxButton button in shown.Buttons)
        {
            ButtonBase made = Button(button,
                () => Take("a button of the box", open => open.NoteBoxPress(button.Which)), say);
            // Beneath the box: over the button it would lie on the words that are read. WinUI shows it to whom
            // the keyboard is on it, too.
            ToolTipService.SetPlacement(made, PlacementMode.Bottom);
            first ??= made;
            row.Children.Add(made);
        }
        all.Children.Add(row);
        var over = new Border { Child = all, Style = look("OverThePage"), Padding = new Thickness(12) };
        AutomationProperties.SetAutomationId(all, "NoteBox");
        over.PreviewKeyDown += (_, e) => KeyDown(e, shown.Field);
        KeptFromThePage(over);
        return over;
    }

    // What is done on something that lies over the page is not done on the page beneath it.
    private static void KeptFromThePage(Border over)
    {
        over.PointerPressed += (_, e) => e.Handled = true;
        over.PointerMoved += (_, e) => e.Handled = true;
        over.PointerReleased += (_, e) => e.Handled = true;
        over.PointerWheelChanged += (_, e) => e.Handled = true;
        over.ContextRequested += (_, e) => e.Handled = true;
    }

    private void KeyDown(KeyRoutedEventArgs e, uint writes)
    {
        bool keeps = e.Key == VirtualKey.Enter && e.OriginalSource is TextBox
            && (MainWindow.Held(VirtualKey.Control) || writes == Native.QUORRA_BOX_FIELD_LINE);
        if (keeps)
        {
            e.Handled = true;
            Take("the note kept", open => open.NoteBoxPress(Native.QUORRA_BOX_BUTTON_KEEP));
        }
        else if (e.Key == VirtualKey.Escape)
        {
            e.Handled = true;
            Take("the box left", open => open.NoteBoxLeave());
        }
    }

    // Who, and when beside it.
    private Grid Head(Remark said)
    {
        var head = new Grid { ColumnSpacing = 8 };
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        head.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        head.Children.Add(new TextBlock
        {
            Text = said.Who,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            TextTrimming = TextTrimming.CharacterEllipsis,
        });
        var when = new TextBlock { Text = said.When, Style = look("SettingSentence") };
        Grid.SetColumn(when, 1);
        head.Children.Add(when);
        return head;
    }

    // What the comment says, what it was marked as and its answers, in a part that scrolls; nothing where it
    // has none of these.
    private ScrollViewer? Reading(NoteBoxRead shown)
    {
        var said = new StackPanel { Spacing = 6 };
        Words(said, shown.Said);
        foreach (Remark answer in shown.Answers)
        {
            var under = new StackPanel { Spacing = 2, Margin = new Thickness(Step * (answer.Depth + 1), 0, 0, 0) };
            under.Children.Add(Head(answer));
            Words(under, answer);
            said.Children.Add(under);
        }
        if (shown.More.Length != 0)
        {
            said.Children.Add(new TextBlock { Text = shown.More, Style = look("SettingSentence") });
        }
        if (said.Children.Count == 0)
        {
            return null;
        }
        return new ScrollViewer
        {
            Content = said,
            MaxHeight = Tallest,
            // The bar lies over the content in WinUI and would cover the ends of the lines.
            Padding = new Thickness(0, 0, 12, 0),
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            // Reached with Tab, so that the arrow keys read on in it.
            IsTabStop = true,
        };
    }

    private void Words(StackPanel into, Remark said)
    {
        if (said.Words.Length != 0)
        {
            into.Children.Add(new TextBlock
            {
                Text = said.Words,
                TextWrapping = TextWrapping.Wrap,
                IsTextSelectionEnabled = true,
            });
        }
        if (said.States.Length != 0)
        {
            into.Children.Add(new TextBlock { Text = said.States, Style = look("SettingSentence") });
        }
    }

    private TextBox Field(NoteBoxRead shown)
    {
        bool lines = shown.Field == Native.QUORRA_BOX_FIELD_LINES;
        var typed = new TextBox
        {
            Header = new TextBlock { Text = shown.FieldLabel, TextWrapping = TextWrapping.Wrap },
            AcceptsReturn = lines,
            TextWrapping = lines ? TextWrapping.Wrap : TextWrapping.NoWrap,
            Text = shown.FieldText,
        };
        if (lines)
        {
            typed.MinHeight = FieldTall;
            typed.MaxHeight = 2 * FieldTall;
            ScrollViewer.SetVerticalScrollBarVisibility(typed, ScrollBarVisibility.Auto);
        }
        AutomationProperties.SetName(typed, shown.FieldLabel);
        AutomationProperties.SetAutomationId(typed, "NoteField");
        typed.TextChanged += (_, _) => TellTheWords(typed);
        // A press on the page keeps the words, and it can come before their event too.
        typed.LosingFocus += (_, _) => TellTheWords(typed);
        return typed;
    }

    // What stands in the field, told to the library. WinUI says that a text changed only once it has drawn
    // it, so a key or a button that takes the words tells them first, or their last letter would be missing.
    private void TellTheWords(TextBox? typed) => guard("a note typed", () =>
    {
        if (typed is not null && ReferenceEquals(typed, field))
        {
            window()?.NoteBoxTyped(typed.Text.ReplaceLineEndings("\n"));
        }
    });

    private void Take(string what, Action<QuorraWindow> take)
    {
        TellTheWords(field);
        commit(what, take);
    }

    /// <summary>A button about a comment, here and in the list of them: <paramref name="press"/> where it can
    /// do something now, and else the reason said.</summary>
    internal static ButtonBase Button(BoxButton button, Action press, Action<string> say)
    {
        ButtonBase made = button.On is bool on
            ? new CheckBox { IsChecked = on, MinWidth = 0 }
            : new Button();
        made.Content = button.Label;
        // One that can do nothing now can still be pointed at and heard, since its tip says why.
        made.Opacity = button.Enabled ? 1.0 : CommandLook.Dimmed;
        AutomationProperties.SetItemStatus(made, button.Enabled ? string.Empty : "Unavailable");
        AutomationProperties.SetHelpText(made, button.Tip);
        ToolTipService.SetToolTip(made, button.Tip);
        made.Click += (_, _) =>
        {
            if (made is CheckBox tick)
            {
                // On or off is the document's: the box is made again where the press changed it.
                tick.IsChecked = button.On;
            }
            if (button.Enabled)
            {
                press();
            }
            else
            {
                say(button.Tip);
            }
        };
        return made;
    }
}
