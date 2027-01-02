// The dialogue of Make Smaller… and of an archive's three steps (ADRs 11587, 11588, 11591, 11667 and 11695): the
// library says which rows there are and what each holds, and this draws them with WinUI's own controls and hands
// back what a person did. It counts, orders and words nothing.
//
// The sizes and the losses come while it is open. A row that stays is changed where it stands, so that the keyboard, the
// scroll place and words somebody has marked in the line stay too.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Quorra.Interop;
using Windows.System;

namespace Quorra.App;

/// <summary>One row, as quorra.h's QUORRA_SMALLER_* tell it.</summary>
/// <param name="Id">Its number, the same as long as it is there.</param>
/// <param name="Kind">A QUORRA_SMALLER_KIND_*.</param>
/// <param name="On">Whether it is open, chosen or ticked.</param>
/// <param name="Of">Which several one of several is of.</param>
/// <param name="Title">Its name.</param>
/// <param name="Value">What it comes to.</param>
/// <param name="Sentence">The sentence under it.</param>
/// <param name="Typed">What stands in its line.</param>
/// <param name="Slices">Its parts of the bar: how wide of a thousand, and the colour.</param>
/// <param name="Page">The page it shows, or null while there is none.</param>
internal sealed record SmallerRow(uint Id, uint Kind, bool On, uint Of, string Title, string Value, string Sentence,
    string Typed, IReadOnlyList<(uint Wide, uint Colour)> Slices, SeenPage? Page);

/// <summary>One of a page's two drawings, the same object as long as it is the same drawing.</summary>
/// <param name="Drawing">Which drawing of a page it is.</param>
/// <param name="Picture">Its dots.</param>
internal sealed record SeenPage(ulong Drawing, WriteableBitmap Picture);

/// <summary>The dialogue as it stood when it was read.</summary>
/// <param name="Title">Its title.</param>
/// <param name="About">The sentences over the rows, one on a line.</param>
/// <param name="Says">What is said under them.</param>
/// <param name="Go">The button that goes on to the place, usable while <paramref name="Good"/>.</param>
/// <param name="Stop">The button that ends the work, usable while <paramref name="Works"/>.</param>
/// <param name="Close">The button that puts it away.</param>
/// <param name="Good">Whether there is a file to save.</param>
/// <param name="Works">Whether something is being worked out.</param>
/// <param name="AsksWhere">Whether the button that goes on asks for the place of the file, and not for the next
/// step.</param>
/// <param name="First">The number of the row that has the keyboard first.</param>
/// <param name="Rows">The rows, from the top.</param>
internal sealed record SmallerShown(string Title, string About, string Says, string Go, string Stop, string Close,
    bool Good, bool Works, bool AsksWhere, uint First, IReadOnlyList<SmallerRow> Rows);

internal sealed unsafe partial class QuorraWindow
{
    // The page looked at last, as it will be and as it is now: the dialogue is read many times while one is in
    // sight, its dots are copied once, and going from one to the other draws nothing.
    private readonly SeenPage?[] seenPages = new SeenPage?[2];

    /// <summary>The dialogue is to be up over the document in front.</summary>
    internal void OpenSmaller() =>
        Library.Check("quorra_window_smaller_open", Native.quorra_window_smaller_open(handle));

    /// <summary>The dialogue as it is now, or null where none is up.</summary>
    internal SmallerShown? Smaller()
    {
        nint had = 0;
        int status = Native.quorra_window_smaller_read(handle, &had);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_smaller_read", status);
        nint read = had;
        try
        {
            string Text(uint part, nuint row = 0) => Library.ReadText("quorra_smaller_text",
                (into, cap, needed) => Native.quorra_smaller_text(read, part, row, into, cap, needed));
            nuint count = 0;
            byte good = 0, works = 0, asks = 0;
            uint first = 0;
            Library.Check("quorra_smaller_stands", Native.quorra_smaller_stands(read, &count, &good, &works));
            Library.Check("quorra_smaller_asks_where", Native.quorra_smaller_asks_where(read, &asks));
            Library.Check("quorra_smaller_first", Native.quorra_smaller_first(read, &first));
            var rows = new List<SmallerRow>();
            for (nuint at = 0; at < count; at++)
            {
                uint id = 0, kind = 0, of = 0;
                byte on = 0;
                nuint parts = 0;
                Library.Check("quorra_smaller_row", Native.quorra_smaller_row(read, at, &id, &kind, &on, &of, &parts));
                var slices = new List<(uint, uint)>();
                for (nuint part = 0; part < parts; part++)
                {
                    uint wide = 0, colour = 0;
                    Library.Check("quorra_smaller_slice", Native.quorra_smaller_slice(read, at, part, &wide, &colour));
                    slices.Add((wide, colour));
                }
                rows.Add(new SmallerRow(id, kind, on != 0, of, Text(Native.QUORRA_SMALLER_ROW, at),
                    Text(Native.QUORRA_SMALLER_VALUE, at), Text(Native.QUORRA_SMALLER_SENTENCE, at),
                    Text(Native.QUORRA_SMALLER_TYPED, at), slices,
                    kind == Native.QUORRA_SMALLER_KIND_PICTURE ? SmallerPage(read, at, on != 0) : null));
            }
            return new SmallerShown(Text(Native.QUORRA_SMALLER_TITLE), Text(Native.QUORRA_SMALLER_ABOUT),
                Text(Native.QUORRA_SMALLER_SAYS), Text(Native.QUORRA_SMALLER_GO), Text(Native.QUORRA_SMALLER_STOP),
                Text(Native.QUORRA_SMALLER_CLOSE), good != 0, works != 0, asks != 0, first, rows);
        }
        finally
        {
            Native.quorra_smaller_free(read);
        }
    }

    // The page that the row at `at` shows, the one held where it is the same drawing.
    private SeenPage? SmallerPage(nint read, nuint at, bool asItIs)
    {
        ulong drawing = 0;
        uint width = 0, height = 0;
        nuint needed = 0;
        int status = Native.quorra_smaller_picture(read, at, &drawing, &width, &height, null, 0, &needed);
        if (status != Native.QUORRA_BUFFER_TOO_SMALL)
        {
            Library.Check("quorra_smaller_picture", status);
            return null;
        }
        ref SeenPage? had = ref seenPages[asItIs ? 1 : 0];
        if (had?.Drawing != drawing)
        {
            byte[] dots = new byte[checked((int)needed)];
            fixed (byte* into = dots)
            {
                Library.Check("quorra_smaller_picture",
                    Native.quorra_smaller_picture(read, at, &drawing, &width, &height, into, needed, &needed));
            }
            had = new SeenPage(drawing, WindowPanels.Bitmap(new Thumbnail(width, height, dots, 0)));
        }
        return had;
    }

    /// <summary>A person pressed the row with this number, or set it.</summary>
    internal void PressSmaller(uint id) => Library.CheckStillThere("quorra_window_smaller_press",
        Native.quorra_window_smaller_press(handle, id));

    /// <summary>This stands in the line of that row.</summary>
    internal void TypeSmaller(uint id, string typed) => Library.CheckStillThere("quorra_window_smaller_type",
        Native.quorra_window_smaller_type(handle, id, typed));

    /// <summary>What is being worked out is not wanted.</summary>
    internal void StopSmaller() =>
        Library.CheckStillThere("quorra_window_smaller_stop", Native.quorra_window_smaller_stop(handle));

    /// <summary>The space bar or the pointer is down on the page that row shows, or was let go.</summary>
    internal void HoldSmaller(uint id, bool held) => Library.CheckStillThere("quorra_window_smaller_hold",
        Native.quorra_window_smaller_hold(handle, id, held));

    /// <summary>Escape: whether that went back from a page to the rows, and is not to close the dialogue.</summary>
    internal bool BackInSmaller()
    {
        byte went = 0;
        Library.CheckStillThere("quorra_window_smaller_back", Native.quorra_window_smaller_back(handle, &went));
        return went != 0;
    }

    /// <summary>The dialogue was put away: nothing of it is worked out any more.</summary>
    internal void CloseSmaller()
    {
        Array.Clear(seenPages);
        Library.CheckStillThere("quorra_window_smaller_close", Native.quorra_window_smaller_close(handle));
    }

    /// <summary>The button that goes on was pressed: the next step is there, or the next copy that is saved is
    /// this one; whether it was to be pressed.</summary>
    internal bool SmallerGoes()
    {
        int status = Native.quorra_window_smaller_goes(handle);
        Library.CheckStillThere("quorra_window_smaller_goes", status);
        return status != Native.QUORRA_NO_ANSWER;
    }
}

/// <summary>A button that brings rows into sight and puts them away, and tells a screen reader which.</summary>
internal sealed partial class FoldButton : Button
{
    private bool open;

    /// <summary>Whether they are in sight.</summary>
    internal bool Open
    {
        get => open;
        set
        {
            if (open == value)
            {
                return;
            }
            open = value;
            FrameworkElementAutomationPeer.FromElement(this)?.RaisePropertyChangedEvent(
                ExpandCollapsePatternIdentifiers.ExpandCollapseStateProperty, State(!value), State(value));
        }
    }

    private static ExpandCollapseState State(bool open) =>
        open ? ExpandCollapseState.Expanded : ExpandCollapseState.Collapsed;

    /// <inheritdoc/>
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    private sealed partial class Peer(FoldButton button) : ButtonAutomationPeer(button), IExpandCollapseProvider
    {
        public ExpandCollapseState ExpandCollapseState => State(button.Open);

        public void Expand()
        {
            if (!button.Open)
            {
                Invoke();
            }
        }

        public void Collapse()
        {
            if (button.Open)
            {
                Invoke();
            }
        }

        protected override object GetPatternCore(PatternInterface patternInterface) =>
            patternInterface == PatternInterface.ExpandCollapse ? this : base.GetPatternCore(patternInterface);
    }
}

/// <summary>A row that is there to be read, or looked at: Tab comes to it, so that the keyboard scrolls to it and a
/// screen reader says it, and a press does nothing.</summary>
/// <param name="kind">What it is to a screen reader.</param>
/// <param name="barred">Whether it stands for a choice that cannot be made here.</param>
internal sealed partial class ReadRow(AutomationControlType kind, bool barred = false) : ContentControl
{
    /// <inheritdoc/>
    protected override AutomationPeer OnCreateAutomationPeer() => new Peer(this, kind, barred);

    private sealed partial class Peer(ReadRow row, AutomationControlType kind, bool barred)
        : FrameworkElementAutomationPeer(row)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => kind;

        protected override string GetClassNameCore() => nameof(ReadRow);

        protected override bool IsEnabledCore() => !barred;
    }
}

/// <summary>The dialogue itself, from when it is asked for until it has gone.</summary>
internal sealed class SmallerDialogue
{
    // The widest and the tallest it becomes.
    private const double Widest = 560;
    private const double Tallest = 620;

    // The width, at the usual size of text, from which a size stands beside its row's name and not beneath it, and
    // the height from which what is said has a place of its own under the rows.
    private const double ValuesBeside = 380;
    private const double SaysBeneath = 240;

    // What the dialogue has around its content: its edge, its title and its row of buttons.
    private const double Around = 48;
    private const double Above = 190;

    // How high the bar is, and how wide a colour beside a share's name.
    private const double Bar = 18;
    private const double Swatch = 12;

    // The room the keyboard's frame has on each side of a box that is ticked or chosen.
    private const double FrameRoom = 7;

    // The room before the words of such a box, which words without a box keep too.
    private const double Indent = FrameRoom + 28;

    // Three buttons side by side: what stands in and between them that is no word, and three times the widest
    // word one of them says, at the size of text that Windows comes with.
    private const double RoomOfButtons = (2 * 8) + (3 * 24);
    private const double WordOfButtons = 3 * 52;

    // What stands beside a page: its edge, and the room of the scroll bar and of the keyboard's frame.
    private const double BesideThePage = 2 + 16 + (2 * FrameRoom);

    private readonly XamlRoot root;
    private readonly Func<string, Style> look;
    private readonly Func<double> textScale;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
    private readonly Action<bool> goes;
    private readonly ContentDialog card;
    private readonly Grid body = new() { RowSpacing = 12 };
    private readonly StackPanel column = new() { Spacing = 12 };
    private readonly StackPanel list = new() { Spacing = 8 };
    private readonly TextBlock about = new() { TextWrapping = TextWrapping.Wrap };
    private readonly TextBlock says = new() { TextWrapping = TextWrapping.Wrap };
    private readonly ScrollViewer scroller;
    private readonly List<Drawn> drawn = new();
    private bool beside = true;
    // While the controls are given what the library holds, which is no change of a person's.
    private bool filling;
    private SmallerShown latest;
    // The page that is looked at, which has as much room as the window gives: its size stays while the next is
    // drawn, so that the dialogue does not go small and large again between two.
    private WriteableBitmap? lookedAt;

    internal SmallerDialogue(XamlRoot root, SmallerShown shown, Func<string, Style> look, Func<double> textScale,
        Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit, Action<bool> goes)
    {
        latest = shown;
        this.goes = goes;
        this.root = root;
        this.look = look;
        this.textScale = textScale;
        this.guard = guard;
        this.commit = commit;
        card = new ContentDialog
        {
            XamlRoot = root,
            Title = shown.Title,
            PrimaryButtonText = shown.Go,
            SecondaryButtonText = shown.Stop,
            CloseButtonText = shown.Close,
            DefaultButton = ContentDialogButton.Primary,
            Content = body,
        };
        card.Resources["ContentDialogMaxWidth"] = Widest + Around;
        // Both leave it up: it goes once the file is written, or when it is closed.
        card.PrimaryButtonClick += (_, pressed) =>
        {
            pressed.Cancel = true;
            Go();
        };
        card.SecondaryButtonClick += (_, pressed) =>
        {
            pressed.Cancel = true;
            commit("the work on a copy stopped", open => open.StopSmaller());
        };
        card.PreviewKeyDown += (_, pressed) => guard("a key in a dialogue", () => Key(pressed));
        scroller = new ScrollViewer
        {
            Content = column,
            // The room of the scroll bar and of the frame the keyboard has here, as in a dialogue that is a list.
            Margin = new Thickness(-8, -4, 0, -4),
            Padding = new Thickness(8, 4, 16, 4),
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        };
        AutomationProperties.SetAutomationId(scroller, "SmallerRows");
        AutomationProperties.SetAutomationId(says, "SmallerSays");
        AutomationProperties.SetLiveSetting(says, AutomationLiveSetting.Polite);
        column.Children.Add(about);
        column.Children.Add(list);
        body.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        body.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        body.Children.Add(scroller);
        Grid.SetRow(says, 1);
        body.Children.Add(says);
        Fit();
        Become(shown);
    }

    /// <summary>Shows it until it is closed or <see cref="Leave"/> puts it away.</summary>
    internal async Task Show()
    {
        void Moved(XamlRoot sender, XamlRootChangedEventArgs moved) => guard("the room of a dialogue", Fit);
        root.Changed += Moved;
        card.Opened += (_, _) => guard("the keyboard given", ToTheFirst);
        try
        {
            await Faces.WithWholeWords(card).ShowAsync();
        }
        finally
        {
            root.Changed -= Moved;
        }
    }

    /// <summary>Puts it away.</summary>
    internal void Leave() => card.Hide();

    /// <summary>What it shows from now on.</summary>
    internal void Become(SmallerShown shown)
    {
        filling = true;
        latest = shown;
        try
        {
            MakeRoom(shown);
            Put(about, shown.About);
            // What stands over the rows a screen reader says with the dialogue's name.
            AutomationProperties.SetHelpText(card, shown.About);
            Drawn? had = drawn.Find(HasKeyboard);
            bool inSight = had is not null && IsInSight(had.Whole);
            bool others = ShowTheRows(shown.Rows);
            if (says.Text != shown.Says)
            {
                Put(says, shown.Says);
                FrameworkElementAutomationPeer.CreatePeerForElement(says)
                    ?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
            }
            // The keyboard on a row that went, or on a button that is not to be pressed, would be nowhere.
            string? on = (FocusManager.GetFocusedElement(root) as Button)?.Name;
            bool onGreyed = (!shown.Works && on == "SecondaryButton") || (!shown.Good && on == "PrimaryButton");
            if (onGreyed || (had is not null && !drawn.Contains(had)))
            {
                ToTheFirst();
            }
            else if (others && inSight && had is not null)
            {
                // Rows that came over it have moved it down.
                had.Whole.UpdateLayout();
                had.Whole.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
            }
            card.IsPrimaryButtonEnabled = shown.Good;
            card.IsSecondaryButtonEnabled = shown.Works;
            PutTheButtons();
        }
        finally
        {
            filling = false;
        }
    }

    // Where three buttons side by side would break a word of theirs in two, Stop is there only while there is
    // something to stop.
    private void PutTheButtons()
    {
        string stop = latest.Works || body.Width >= RoomOfButtons + (WordOfButtons * textScale()) ? latest.Stop : string.Empty;
        if (card.SecondaryButtonText != stop)
        {
            card.SecondaryButtonText = stop;
        }
        if (card.PrimaryButtonText != latest.Go)
        {
            card.PrimaryButtonText = latest.Go;
        }
    }

    // The rows that stay are changed where they stand, those that came are put between them, and those that
    // went are taken out; whether any came or went.
    private bool ShowTheRows(IReadOnlyList<SmallerRow> rows)
    {
        bool others = false;
        foreach (Drawn gone in drawn.Where(one => !rows.Any(one.Is)).ToList())
        {
            drawn.Remove(gone);
            list.Children.Remove(gone.Whole);
            others = true;
        }
        for (int at = 0; at < rows.Count; at++)
        {
            if (at >= drawn.Count || !drawn[at].Is(rows[at]))
            {
                Drawn came = Made(rows[at]);
                drawn.Insert(at, came);
                list.Children.Insert(at, came.Whole);
                others = true;
            }
            drawn[at].Become(rows[at]);
            drawn[at].Scale(root.RasterizationScale);
        }
        return others;
    }

    // A page that is looked at makes the dialogue larger, and the list makes it what it was.
    private void MakeRoom(SmallerShown shown)
    {
        SmallerRow? page = shown.Rows.FirstOrDefault(row => row.Kind == Native.QUORRA_SMALLER_KIND_PICTURE);
        WriteableBitmap? now = page is null ? null : page.Page?.Picture ?? lookedAt;
        if (!ReferenceEquals(now, lookedAt))
        {
            lookedAt = now;
            Fit();
        }
    }

    // The room the window has.
    private void Fit()
    {
        double text = textScale();
        double widest = Widest, tallest = Tallest;
        if (lookedAt is { } page)
        {
            // A dot of the page on a dot of the screen, where there is room.
            widest = Math.Max(Widest, (page.PixelWidth / root.RasterizationScale) + BesideThePage);
            tallest = double.PositiveInfinity;
        }
        double wide = Math.Clamp(root.Size.Width - Around - 24, 200, widest);
        body.Width = wide;
        body.Height = Math.Clamp(root.Size.Height - Above * Math.Sqrt(text), 140, tallest);
        GiveRoom(wide + Around);
        PutTheButtons();
        beside = wide >= ValuesBeside * text;
        foreach (Drawn one in drawn)
        {
            one.PutTheValue(beside);
            one.Scale(root.RasterizationScale);
        }
        // Where there is hardly room for the rows, what is said is the first of what scrolls.
        bool beneath = body.Height >= SaysBeneath * text;
        if (beneath != body.Children.Contains(says))
        {
            _ = beneath ? column.Children.Remove(says) : body.Children.Remove(says);
            if (beneath)
            {
                body.Children.Add(says);
            }
            else
            {
                column.Children.Insert(0, says);
            }
        }
    }

    // WinUI states the most a dialogue takes where it is drawn, and a page is given more than that.
    private void GiveRoom(double wide)
    {
        DependencyObject? around = body;
        while (around is not null and not FrameworkElement { Name: "BackgroundElement" })
        {
            around = VisualTreeHelper.GetParent(around);
        }
        if (around is not FrameworkElement ground)
        {
            return;
        }
        if (lookedAt is null)
        {
            ground.ClearValue(FrameworkElement.MaxWidthProperty);
            ground.ClearValue(FrameworkElement.MaxHeightProperty);
        }
        else
        {
            ground.MaxWidth = Math.Max(wide, Widest + Around);
            ground.MaxHeight = double.PositiveInfinity;
        }
    }

    private bool HasKeyboard(Drawn one) => one.Control is not null
        && Faces.IsWithin(FocusManager.GetFocusedElement(root) as DependencyObject, one.Control);

    private bool IsInSight(FrameworkElement one)
    {
        double top = one.TransformToVisual(scroller).TransformPoint(default).Y;
        return top + one.ActualHeight > 0 && top < scroller.ActualHeight;
    }

    private void ToTheFirst()
    {
        if (drawn.Find(one => one.Row.Id == latest.First)?.Control is Control first)
        {
            Keyboard.Give(first, FocusState.Programmatic, guard);
        }
    }

    private void Go()
    {
        if (!TellWhatIsTyped())
        {
            goes(latest.AsksWhere);
        }
    }

    // Enter goes on from every row but one that leads somewhere, whose own press it is; the space bar presses a
    // row. Escape goes back from a page, and out of the dialogue only from the rows. A key held down is one
    // press, or the Enter that opened the dialogue would go through its steps.
    private void Key(KeyRoutedEventArgs pressed)
    {
        if (pressed.Key is not (VirtualKey.Enter or VirtualKey.Escape))
        {
            return;
        }
        if (pressed.KeyStatus.WasKeyDown)
        {
            pressed.Handled = true;
        }
        else if (pressed.Key == VirtualKey.Escape)
        {
            bool went = false;
            commit("back to the list", open => went = open.BackInSmaller());
            pressed.Handled = went;
        }
        else if (drawn.Find(HasKeyboard) is { Row.Kind: not Native.QUORRA_SMALLER_KIND_OPENS })
        {
            pressed.Handled = true;
            if (card.IsPrimaryButtonEnabled)
            {
                Go();
            }
        }
    }

    private void Hold(uint id, bool held)
    {
        if (!filling)
        {
            commit("a page as it is now", open => open.HoldSmaller(id, held));
        }
    }

    // What stands in the line, where the library has not heard it: WinUI says that a line changed only once it
    // has drawn it, which can be after Enter was pressed in it. Whether there was any.
    private bool TellWhatIsTyped()
    {
        if (drawn.Find(one => one.Control is TextBox) is not { Control: TextBox line } one || line.Text == one.Told)
        {
            return false;
        }
        one.Told = line.Text;
        commit("a size typed", open => open.TypeSmaller(one.Row.Id, line.Text));
        return true;
    }

    private void Press(uint id)
    {
        if (!filling)
        {
            commit("a row pressed", open => open.PressSmaller(id));
        }
    }

    // The arrows go through the several a choice is of and choose, as in any list of them; Tab comes to each, so
    // that its size is heard without choosing it.
    private void Arrow(Drawn from, KeyRoutedEventArgs pressed)
    {
        int step = pressed.Key switch
        {
            VirtualKey.Down or VirtualKey.Right => 1,
            VirtualKey.Up or VirtualKey.Left => -1,
            _ => 0,
        };
        if (step == 0)
        {
            return;
        }
        pressed.Handled = true;
        List<Drawn> several = drawn.Where(from.IsOneOfTheSame).ToList();
        int to = several.IndexOf(from) + step;
        if (to >= 0 && to < several.Count && several[to].Control is RadioButton next)
        {
            next.Focus(FocusState.Keyboard);
            next.IsChecked = true;
        }
    }

    // A row that stands nowhere yet.
    private Drawn Made(SmallerRow row)
    {
        var one = new Drawn(row, look);
        uint id = row.Id;
        switch (row.Kind)
        {
            case Native.QUORRA_SMALLER_KIND_PART:
            case Native.QUORRA_SMALLER_KIND_MORE:
                var fold = new FoldButton
                {
                    Style = look("StartFile"),
                    Content = one.Face,
                    Padding = new Thickness(10, 6, 10, 6),
                    HorizontalContentAlignment = HorizontalAlignment.Stretch,
                };
                fold.Click += (_, _) => Press(id);
                one.Stands(fold);
                break;
            case Native.QUORRA_SMALLER_KIND_OPENS:
                var opens = new Button
                {
                    Style = look("StartFile"),
                    Content = one.Face,
                    Padding = new Thickness(10, 6, 10, 6),
                    HorizontalContentAlignment = HorizontalAlignment.Stretch,
                };
                opens.Click += (_, _) => Press(id);
                one.Stands(opens);
                break;
            case Native.QUORRA_SMALLER_KIND_BARRED:
                // Windows' own look of a choice that is greyed. It takes no keyboard, so the row around it does.
                var barred = new RadioButton
                {
                    Content = one.Face,
                    IsEnabled = false,
                    HorizontalAlignment = HorizontalAlignment.Stretch,
                    HorizontalContentAlignment = HorizontalAlignment.Stretch,
                };
                AutomationProperties.SetAccessibilityView(barred, AccessibilityView.Raw);
                one.Stands(Boxed(Read(new ReadRow(AutomationControlType.RadioButton, barred: true), barred)));
                break;
            case Native.QUORRA_SMALLER_KIND_ONE:
                one.Stands(Boxed(Read(new ReadRow(AutomationControlType.Text), one.Face)));
                break;
            case Native.QUORRA_SMALLER_KIND_PICTURE:
                one.Stands(Boxed(Held(Read(new ReadRow(AutomationControlType.Image), one.Face), one.Picture, id)));
                break;
            case Native.QUORRA_SMALLER_KIND_CHOICE:
                var choice = new RadioButton { Content = one.Face, GroupName = $"Smaller{row.Of}" };
                choice.Checked += (_, _) => Press(id);
                choice.PreviewKeyDown += (_, pressed) => guard("a key in a choice", () => Arrow(one, pressed));
                one.Stands(Boxed(choice));
                break;
            case Native.QUORRA_SMALLER_KIND_TICK:
                var tick = new CheckBox { Content = one.Face };
                tick.Checked += (_, _) => Press(id);
                tick.Unchecked += (_, _) => Press(id);
                one.Stands(Boxed(tick));
                break;
            case Native.QUORRA_SMALLER_KIND_LINE:
                var line = new TextBox
                {
                    Text = row.Typed,
                    MinWidth = 120 * textScale(),
                    HorizontalAlignment = HorizontalAlignment.Left,
                    InputScope = new InputScope { Names = { new InputScopeName(InputScopeNameValue.Number) } },
                };
                one.Told = row.Typed;
                line.TextChanged += (_, _) => TellWhatIsTyped();
                one.Stands(line);
                break;
            case Native.QUORRA_SMALLER_KIND_BAR:
            case Native.QUORRA_SMALLER_KIND_REST:
            case Native.QUORRA_SMALLER_KIND_WORDS:
                break;
            default:
                throw new QuorraException($"no control for a row of the kind {row.Kind}");
        }
        one.PutTheValue(beside);
        return one;
    }

    private static ReadRow Read(ReadRow row, UIElement words)
    {
        row.Content = words;
        row.IsTabStop = true;
        row.UseSystemFocusVisuals = true;
        return row;
    }

    // The space bar and the pointer show the page as it is now for as long as they are down. A row that loses the
    // keyboard meanwhile lets go, and so does a pointer that a finger's scrolling takes.
    private ReadRow Held(ReadRow page, UIElement picture, uint id)
    {
        bool down = false;
        void Is(bool held)
        {
            // A key that is held is told again and again.
            if (down != held)
            {
                down = held;
                Hold(id, held);
            }
        }
        page.PreviewKeyDown += (_, pressed) =>
        {
            if (pressed.Key == VirtualKey.Space)
            {
                pressed.Handled = true;
                Is(true);
            }
        };
        page.PreviewKeyUp += (_, pressed) =>
        {
            if (pressed.Key == VirtualKey.Space)
            {
                pressed.Handled = true;
                Is(false);
            }
        };
        page.LostFocus += (_, _) => Is(false);
        picture.PointerPressed += (_, pressed) =>
        {
            page.Focus(FocusState.Pointer);
            picture.CapturePointer(pressed.Pointer);
            pressed.Handled = true;
            Is(true);
        };
        picture.PointerReleased += (_, _) => Is(false);
        picture.PointerCanceled += (_, _) => Is(false);
        picture.PointerCaptureLost += (_, _) => Is(false);
        return page;
    }

    // The keyboard's frame stands clear of the box and of the last letter of a line. A dialogue draws nothing
    // past its content, so the room for the frame is inside it.
    private static ToggleControl Boxed<ToggleControl>(ToggleControl box)
        where ToggleControl : Control
    {
        box.FocusVisualMargin = new Thickness(-FrameRoom, -3, -FrameRoom, -3);
        box.Margin = new Thickness(FrameRoom, 0, FrameRoom, 0);
        box.HorizontalAlignment = HorizontalAlignment.Stretch;
        box.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        return box;
    }

    private static void Put(TextBlock into, string words)
    {
        if (into.Text != words)
        {
            into.Text = words;
        }
        into.Visibility = words.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    // One row as it stands.
    private sealed class Drawn
    {
        private readonly TextBlock title = new() { TextWrapping = TextWrapping.Wrap };
        private readonly TextBlock value = new() { TextWrapping = TextWrapping.Wrap };
        private readonly TextBlock sentence;
        private readonly Border swatch = new() { Width = Swatch, Height = Swatch, Margin = new Thickness(0, 4, 8, 0) };
        private readonly Grid bar = new() { Height = Bar, Margin = new Thickness(0, 4, 0, 0) };
        private readonly FontIcon arrow = new() { FontSize = 12, Margin = new Thickness(8, 4, 0, 0) };
        private readonly Image picture = new()
        {
            Stretch = Stretch.Uniform,
        };
        private readonly Border edge;
        private IReadOnlyList<(uint Wide, uint Colour)> slices = Array.Empty<(uint, uint)>();

        internal Drawn(SmallerRow row, Func<string, Style> look)
        {
            Row = row;
            sentence = new TextBlock { Style = look("SettingSentence") };
            edge = new Border
            {
                Style = look("PageEdge"),
                Child = picture,
                HorizontalAlignment = HorizontalAlignment.Left,
                Margin = new Thickness(0, 8, 0, 0),
            };
            if (row.Kind is Native.QUORRA_SMALLER_KIND_BAR or Native.QUORRA_SMALLER_KIND_CHOICE
                or Native.QUORRA_SMALLER_KIND_TICK or Native.QUORRA_SMALLER_KIND_PICTURE)
            {
                title.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
            }
            bool folds = row.Kind is Native.QUORRA_SMALLER_KIND_PART or Native.QUORRA_SMALLER_KIND_MORE;
            bool coloured = row.Kind is Native.QUORRA_SMALLER_KIND_PART or Native.QUORRA_SMALLER_KIND_REST;
            swatch.Visibility = coloured ? Visibility.Visible : Visibility.Collapsed;
            bool opens = row.Kind == Native.QUORRA_SMALLER_KIND_OPENS;
            arrow.Visibility = folds || opens ? Visibility.Visible : Visibility.Collapsed;
            if (opens)
            {
                arrow.Glyph = row.On ? "\uE76B" : "\uE76C";
            }
            edge.Visibility = row.Kind == Native.QUORRA_SMALLER_KIND_PICTURE ? Visibility.Visible : Visibility.Collapsed;
            bar.Visibility = row.Kind == Native.QUORRA_SMALLER_KIND_BAR ? Visibility.Visible : Visibility.Collapsed;
            // Words without a control begin and end where those of the rows about them do.
            Face.Margin = row.Kind switch
            {
                Native.QUORRA_SMALLER_KIND_REST => new Thickness(10, 0, 30, 0),
                Native.QUORRA_SMALLER_KIND_ONE => new Thickness(30 - FrameRoom, 0, 30 - FrameRoom, 0),
                Native.QUORRA_SMALLER_KIND_WORDS or Native.QUORRA_SMALLER_KIND_LINE => new Thickness(Indent, 0, 0, 0),
                _ => default,
            };
            foreach (GridLength wide in new[] { GridLength.Auto, new GridLength(1, GridUnitType.Star), GridLength.Auto, GridLength.Auto })
            {
                Face.ColumnDefinitions.Add(new ColumnDefinition { Width = wide });
            }
            for (int at = 0; at < 5; at++)
            {
                Face.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            }
            Lay(swatch, 0, 0);
            Lay(title, 0, 1);
            Lay(value, 0, 2);
            Lay(arrow, 0, 3);
            Lay(sentence, 2, 0, 4);
            Lay(bar, 3, 0, 4);
            Lay(edge, 4, 0, 4);
            // Pictures: the rows say the same in words.
            foreach (FrameworkElement shown in new FrameworkElement[] { swatch, bar, arrow, picture })
            {
                AutomationProperties.SetAccessibilityView(shown, AccessibilityView.Raw);
            }
            swatch.VerticalAlignment = arrow.VerticalAlignment = VerticalAlignment.Top;
            Whole = Face;
        }

        internal SmallerRow Row { get; private set; }

        /// <summary>Its words and pictures.</summary>
        internal Grid Face { get; } = new();

        /// <summary>All of it.</summary>
        internal FrameworkElement Whole { get; private set; }

        /// <summary>The control the keyboard goes to; null for a row that takes none.</summary>
        internal Control? Control { get; private set; }

        /// <summary>The page it shows.</summary>
        internal UIElement Picture => picture;

        /// <summary>What the library was last told that stands in its line.</summary>
        internal string Told { get; set; } = string.Empty;

        /// <summary>Whether it is what this row is drawn as, whatever that says now.</summary>
        internal bool Is(SmallerRow row) => Row.Id == row.Id && Row.Kind == row.Kind;

        internal bool IsOneOfTheSame(Drawn other) => Row.Kind == other.Row.Kind && Row.Of == other.Row.Of;

        /// <summary>This is its control, around its words or, for a line, beneath them.</summary>
        internal void Stands(Control control)
        {
            Control = control;
            AutomationProperties.SetAutomationId(control, $"Smaller{Row.Id}");
            if (control is TextBox)
            {
                Lay(control, 4, 0, 4);
            }
            else
            {
                Whole = control;
            }
            // The control says them in its own name.
            foreach (TextBlock words in new[] { title, value, sentence })
            {
                AutomationProperties.SetAccessibilityView(words, AccessibilityView.Raw);
            }
        }

        /// <summary>The size beside the name, or beneath it where the two have no room.</summary>
        internal void PutTheValue(bool beside)
        {
            Grid.SetRow(value, beside ? 0 : 1);
            Grid.SetColumn(value, beside ? 2 : 1);
            value.Margin = beside ? new Thickness(12, 0, 0, 0) : default;
            value.TextAlignment = beside ? TextAlignment.Right : TextAlignment.Left;
        }

        /// <summary>How many dots of the screen are one of its own units: a page is not drawn larger than it
        /// came.</summary>
        internal void Scale(double now)
        {
            picture.MaxWidth = Row.Page is { } page ? page.Picture.PixelWidth / now : double.PositiveInfinity;
        }

        internal void Become(SmallerRow row)
        {
            Row = row;
            if (!ReferenceEquals(picture.Source, row.Page?.Picture))
            {
                picture.Source = row.Page?.Picture;
            }
            Put(title, row.Title);
            Put(value, row.Value);
            Put(sentence, row.Sentence);
            string name = string.Join(", ", new[] { row.Title, row.Value }.Where(words => words.Length > 0));
            if (Control is not null)
            {
                Name(Control, name);
                if (AutomationProperties.GetHelpText(Control) != row.Sentence)
                {
                    AutomationProperties.SetHelpText(Control, row.Sentence);
                }
            }
            else if (row.Value.Length > 0)
            {
                Name(title, name);
                AutomationProperties.SetAccessibilityView(value, AccessibilityView.Raw);
            }
            if (!slices.SequenceEqual(row.Slices))
            {
                slices = row.Slices;
                Paint();
            }
            switch (Control)
            {
                case FoldButton fold:
                    fold.Open = row.On;
                    arrow.Glyph = row.On ? "" : "";
                    break;
                case ToggleButton box when box.IsChecked != row.On:
                    box.IsChecked = row.On;
                    break;
                // What is typed is the person's: it is not written over while they type.
                default:
                    break;
            }
        }

        private static void Name(DependencyObject one, string name)
        {
            if (AutomationProperties.GetName(one) != name)
            {
                AutomationProperties.SetName(one, name);
            }
        }

        private void Paint()
        {
            static SolidColorBrush Ink(uint colour) => new(Windows.UI.Color.FromArgb(
                0xFF, (byte)(colour >> 16), (byte)(colour >> 8), (byte)colour));
            if (Row.Kind != Native.QUORRA_SMALLER_KIND_BAR)
            {
                swatch.Background = Ink(slices[0].Colour);
                return;
            }
            bar.Children.Clear();
            bar.ColumnDefinitions.Clear();
            foreach ((uint wide, uint colour) in slices)
            {
                var part = new Rectangle { Fill = Ink(colour) };
                Grid.SetColumn(part, bar.ColumnDefinitions.Count);
                bar.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(wide, GridUnitType.Star) });
                bar.Children.Add(part);
            }
        }

        private void Lay(FrameworkElement one, int row, int column, int span = 1)
        {
            Grid.SetRow(one, row);
            Grid.SetColumn(one, column);
            Grid.SetColumnSpan(one, span);
            Face.Children.Add(one);
        }
    }
}
