// The line above the page: what the program has to say and what to do about it, in the colours of
// WinUI's InfoBar (ADR 11272). What is said, in which order and for how long is the library's; WinUI's
// own InfoBar has room for one button beside its words, and a line may have two and lead to others.

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>One line of the library's, copied.</summary>
/// <param name="Number">The number it is known by.</param>
/// <param name="Kind">Its QUORRA_MESSAGE_KIND_*.</param>
/// <param name="Sentence">What it says.</param>
/// <param name="Aloud">What a screen reader says of it.</param>
/// <param name="Picture">The picture of its kind, as path data.</param>
/// <param name="Acts">The words of the things to do about it.</param>
/// <param name="More">What the button that opens the lines behind it says, or empty.</param>
internal sealed record Message(ulong Number, uint Kind, string Sentence, string Aloud, string Picture,
    IReadOnlyList<string> Acts, string More);

/// <summary>The line, the list of those behind it, and the room the page's area leaves it.</summary>
internal sealed class MessageLine
{
    // The narrowest page's area in which the line shows two buttons, and how much a third asks for; in a
    // narrower one they stand in the list its last button opens.
    private const double RoomForButtons = 620;
    private const double RoomForAnother = 120;

    // The narrowest in which its last button stands beside the words, at letters of their own size: large
    // letters make both wider, and in less room the button stands beneath (ADR 11805).
    private const double RoomBeside = 300;

    // A line of words beside buttons of WinUI's own height, before one was laid out.
    private const double WordsHigh = 20;
    private const double AroundThem = 28;

    // The same for the bar of a task: a line of words in a button of WinUI's own, and what is round it.
    private const double AroundTheBar = 21;

    private readonly Border over;
    private readonly Border bar;
    private readonly FrameworkElement room;
    private readonly PageArea page;
    private readonly Func<string, Style> look;
    private readonly Func<QuorraWindow?> window;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<uint, float, string> act;
    private readonly Func<double> textScale;
    private IReadOnlyList<Message> all = Array.Empty<Message>();
    private Flyout? rest;
    private double scale = 1;
    private ulong saidAloud;
    private bool wide = true;
    private bool beneath;
    private bool pointed;
    private bool held;

    /// <summary>The line in <paramref name="over"/>, at the top of the <paramref name="room"/> the
    /// <paramref name="page"/> stands in and beneath the <paramref name="bar"/> of a task.</summary>
    internal MessageLine(Border over, Border bar, FrameworkElement room, PageArea page, Func<string, Style> look,
        Func<QuorraWindow?> window, Action<string, Action<QuorraWindow>> commit, Action<uint, float, string> act,
        Func<double> textScale)
    {
        this.over = over;
        this.bar = bar;
        this.room = room;
        this.page = page;
        this.look = look;
        this.window = window;
        this.commit = commit;
        this.act = act;
        this.textScale = textScale;
        over.SizeChanged += (_, _) => Tell();
        bar.SizeChanged += (_, _) =>
        {
            Tell();
            Beneath();
        };
        bar.RegisterPropertyChangedCallback(UIElement.VisibilityProperty, (_, _) => Beneath());
        over.PointerEntered += (_, _) => Hold(pointed = true);
        over.PointerExited += (_, _) => Hold(pointed = false);
        over.GotFocus += (_, _) => Hold(pointed);
        over.LostFocus += (_, _) => Hold(pointed);
        room.SizeChanged += (_, _) =>
        {
            if (all.Count > 0 && (wide != IsWide() || beneath != IsBeneath()))
            {
                // From the queue: the line is not made again inside its own layout.
                over.DispatcherQueue.TryEnqueue(Make);
            }
        };
    }

    /// <summary>Whether a line stands.</summary>
    internal bool IsShown => over.Visibility == Visibility.Visible;

    /// <summary>The line, for whoever asks where the keyboard is.</summary>
    internal FrameworkElement Element => over;

    /// <summary>How tall the line is or will be, told before the window is told its first size, so that
    /// page one is drawn beneath a line that is to come.</summary>
    internal void Foresee(double at)
    {
        scale = at;
        Tell();
    }

    /// <summary>What the library says now, shown where it is something else than before.</summary>
    internal void Refresh()
    {
        if (window() is not QuorraWindow open)
        {
            return;
        }
        (bool moved, uint row) = open.MessagesNow();
        if (moved)
        {
            all = open.Messages();
            Make();
        }
        double top = row / scale;
        if (page.Margin.Top != top)
        {
            page.Margin = new Thickness(0, top, 0, 0);
        }
    }

    /// <summary>The line made again for letters of another size.</summary>
    internal void Again()
    {
        if (all.Count > 0)
        {
            Make();
        }
    }

    /// <summary>No line stands: the window they were of has gone.</summary>
    internal void PutAway()
    {
        all = Array.Empty<Message>();
        Make();
    }

    /// <summary>The keyboard to the first button of the line; whether there was one.</summary>
    internal bool TakeKeyboard() => IsShown
        && (FocusManager.FindFirstFocusableElement(over) as Control)?.Focus(FocusState.Keyboard) == true;

    private void Tell()
    {
        if (window() is not QuorraWindow open)
        {
            return;
        }
        double words = WordsHigh * textScale();
        uint Pixels(double foreseen, Border one) => (uint)Math.Ceiling(
            Math.Max(foreseen, one.Visibility == Visibility.Visible ? one.ActualHeight : 0) * scale);
        open.MessageMeasured(Pixels(words + AroundThem, over));
        open.BarMeasured(Pixels(words + AroundTheBar, bar));
    }

    // The line begins where the bar ends.
    private void Beneath() => over.Margin = new Thickness(
        0, bar.Visibility == Visibility.Visible ? bar.ActualHeight : 0, 0, 0);

    private bool IsWide() => room.ActualWidth
        >= RoomForButtons + RoomForAnother * Math.Max(0, all[0].Acts.Count - 2);

    private bool IsBeneath() => room.ActualWidth < RoomBeside * textScale();

    private void Hold(bool on)
    {
        // The keyboard on the line holds it when the pointer leaves, and so does the list it opened.
        bool now = on || HasKeyboard() || rest is not null;
        if (now != held)
        {
            held = now;
            commit("the line above the page held", open => open.MessageHold(now));
        }
    }

    private bool HasKeyboard() => over.XamlRoot is not null
        && Faces.IsWithin(FocusManager.GetFocusedElement(over.XamlRoot) as DependencyObject, over);

    private void Make()
    {
        bool hadKeyboard = HasKeyboard();
        rest?.Hide();
        rest = null;
        if (all.Count == 0)
        {
            over.Visibility = Visibility.Collapsed;
            over.Child = null;
            saidAloud = 0;
            if (hadKeyboard)
            {
                page.Focus(FocusState.Programmatic);
            }
            return;
        }
        wide = IsWide();
        beneath = IsBeneath();
        Message front = all[0];
        Grid line = Line(front, wide, out TextBlock words);
        AutomationProperties.SetName(line, front.Aloud);
        AutomationProperties.SetAutomationId(line, "MessageLine");
        if (front.More.Length > 0 || (!wide && front.Acts.Count > 0))
        {
            string called = front.More.Length > 0 ? front.More : "What to Do";
            var more = new Button
            {
                Content = beneath ? new TextBlock { Text = called, TextWrapping = TextWrapping.Wrap } : called,
            };
            AutomationProperties.SetName(more, called);
            // Made as it opens, of the lines that stand then.
            more.Click += (_, _) => ShowTheRest(more, withTheFirst: !wide);
            Put(line, more, 3);
            if (beneath)
            {
                line.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
                line.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
                line.RowSpacing = 4;
                more.HorizontalAlignment = HorizontalAlignment.Right;
                Grid.SetRow(more, 1);
                Grid.SetColumn(more, 0);
                Grid.SetColumnSpan(more, line.ColumnDefinitions.Count);
            }
        }
        over.Child = line;
        over.Visibility = Visibility.Visible;
        if (hadKeyboard)
        {
            over.UpdateLayout();
            if (!TakeKeyboard())
            {
                page.Focus(FocusState.Programmatic);
            }
        }
        if (saidAloud != front.Number)
        {
            saidAloud = front.Number;
            // Read out wherever the keyboard is, which stays there; from the queue, since a screen reader
            // hears nothing of an element that has not been laid out.
            over.DispatcherQueue.TryEnqueue(() =>
                FrameworkElementAutomationPeer.CreatePeerForElement(words)?.RaiseNotificationEvent(
                    AutomationNotificationKind.Other, AutomationNotificationProcessing.ImportantAll, front.Aloud, "quorra.message"));
        }
    }

    // The picture, the sentence, what there is to do where there is room for it, and Hide It.
    private Grid Line(Message message, bool buttons, out TextBlock words)
    {
        string kind = message.Kind switch
        {
            Native.QUORRA_MESSAGE_KIND_MAY_BE_WRONG => "MayBeWrong",
            Native.QUORRA_MESSAGE_KIND_DONE => "Done",
            _ => "Informs",
        };
        var line = new Grid { Style = look("Message" + kind) };
        for (int column = 0; column < 5; column++)
        {
            line.ColumnDefinitions.Add(new ColumnDefinition
            {
                Width = column == 1 ? new GridLength(1, GridUnitType.Star) : GridLength.Auto,
            });
        }
        // The ink of an icon is its own, and a Control hands its foreground on.
        var picture = new ContentControl
        {
            Content = Faces.Picture(message.Picture),
            Style = look("MessagePicture" + kind),
            IsTabStop = false,
            VerticalAlignment = VerticalAlignment.Center,
        };
        AutomationProperties.SetAccessibilityView(picture, AccessibilityView.Raw);
        Put(line, picture, 0);
        words = new TextBlock
        {
            Text = message.Sentence,
            TextWrapping = TextWrapping.Wrap,
            VerticalAlignment = VerticalAlignment.Center,
        };
        Put(line, words, 1);
        if (buttons)
        {
            Put(line, Acts(message), 2);
        }
        var hide = new Button
        {
            Content = new FontIcon { Glyph = "", FontSize = 12 },
            Style = look("MessageHide"),
        };
        AutomationProperties.SetName(hide, "Hide It");
        ToolTipService.SetToolTip(hide, "Hide It");
        hide.Click += (_, _) =>
        {
            rest?.Hide();
            commit("a line hidden", open => open.MessageHide(message.Number));
        };
        Put(line, hide, 4);
        return line;
    }

    private StackPanel Acts(Message message)
    {
        var acts = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        for (int index = 0; index < message.Acts.Count; index++)
        {
            int at = index;
            var button = new Button { Content = message.Acts[at] };
            button.Click += (_, _) =>
            {
                rest?.Hide();
                uint does = Native.QUORRA_ACT_NOTHING;
                float by = 0;
                commit("something a line offers", open => does = open.MessageAct(message.Number, at, out by));
                act(does, by, message.Sentence);
            };
            acts.Children.Add(button);
        }
        return acts;
    }

    // The lines behind the first, and the first with them where the line has no room for its buttons.
    private void ShowTheRest(FrameworkElement beneath, bool withTheFirst)
    {
        var down = new StackPanel { Spacing = 8, Width = Math.Min(420, Math.Max(280, room.ActualWidth - 48)) };
        for (int index = withTheFirst ? 0 : 1; index < all.Count; index++)
        {
            var one = new StackPanel { Spacing = 4 };
            one.Children.Add(Line(all[index], false, out _));
            if (all[index].Acts.Count > 0)
            {
                StackPanel acts = Acts(all[index]);
                acts.HorizontalAlignment = HorizontalAlignment.Right;
                one.Children.Add(acts);
            }
            down.Children.Add(one);
        }
        var opened = new Flyout
        {
            Content = new ScrollViewer { Content = down, HorizontalScrollMode = ScrollMode.Disabled },
            Placement = Microsoft.UI.Xaml.Controls.Primitives.FlyoutPlacementMode.BottomEdgeAlignedRight,
        };
        opened.Closed += (_, _) =>
        {
            if (rest == opened)
            {
                rest = null;
                Hold(pointed);
            }
        };
        rest = opened;
        opened.ShowAt(beneath);
        Hold(pointed);
    }

    private static void Put(Grid line, FrameworkElement one, int column)
    {
        Grid.SetColumn(one, column);
        line.Children.Add(one);
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The line above the page is this many device pixels tall, or will be.</summary>
    internal void MessageMeasured(uint height) => Library.Check("quorra_window_message_measured",
        Native.quorra_window_message_measured(handle, height));

    /// <summary>The bar of a task is this many device pixels tall, or will be.</summary>
    internal void BarMeasured(uint height) => Library.Check("quorra_window_bar_measured",
        Native.quorra_window_bar_measured(handle, height));

    /// <summary>Whether other lines stand than at the last asking, and how far down the page's area
    /// begins, in device pixels.</summary>
    internal (bool Moved, uint Row) MessagesNow()
    {
        byte moved = 0;
        uint row = 0;
        Library.Check("quorra_window_messages", Native.quorra_window_messages(handle, &moved, null, &row));
        return (moved != 0, row);
    }

    /// <summary>The lines that stand, the one to show first.</summary>
    internal IReadOnlyList<Message> Messages()
    {
        nuint count = 0;
        Library.Check("quorra_window_messages", Native.quorra_window_messages(handle, null, &count, null));
        var messages = new List<Message>(checked((int)count));
        for (nuint index = 0; index < count; index++)
        {
            ulong number = 0;
            uint kind = 0;
            nuint things = 0;
            Library.Check("quorra_window_message",
                Native.quorra_window_message(handle, index, &number, &kind, &things));
            var acts = new List<string>();
            for (nuint thing = 0; thing < things; thing++)
            {
                acts.Add(MessageText(index, Native.QUORRA_MESSAGE_ACT, thing));
            }
            messages.Add(new Message(number, kind,
                MessageText(index, Native.QUORRA_MESSAGE_SENTENCE), MessageText(index, Native.QUORRA_MESSAGE_ALOUD),
                MessageText(index, Native.QUORRA_MESSAGE_PICTURE), acts, MessageText(index, Native.QUORRA_MESSAGE_MORE)));
        }
        return messages;
    }

    private string MessageText(nuint index, uint part, nuint act = 0) => Library.ReadText("quorra_window_message_text",
        (into, cap, needed) => Native.quorra_window_message_text(handle, index, part, act, into, cap, needed));

    /// <summary>Hide It.</summary>
    internal void MessageHide(ulong number) =>
        Library.Check("quorra_window_message_hide", Native.quorra_window_message_hide(handle, number));

    /// <summary>The pointer or the keyboard is on the line, or has left it.</summary>
    internal void MessageHold(bool held) =>
        Library.Check("quorra_window_message_hold", Native.quorra_window_message_hold(handle, held));

    /// <summary>A thing to do was chosen: the QUORRA_ACT_* left for this window and the number it carries.</summary>
    internal uint MessageAct(ulong number, int act, out float by)
    {
        uint does = Native.QUORRA_ACT_NOTHING;
        float carried = 0;
        Library.Check("quorra_window_message_act",
            Native.quorra_window_message_act(handle, number, (nuint)act, &does, &carried));
        by = carried;
        return does;
    }
}
