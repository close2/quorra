// The dialogue of Make Smaller… (ADRs 11587, 11588 and 11591): the library says which rows there are and what
// each holds, and this draws them with WinUI's own controls and hands back what a person did. It counts, orders
// and words nothing.
//
// The sizes come while it is open. A row that stays is changed where it stands, so that the keyboard, the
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
internal sealed record SmallerRow(uint Id, uint Kind, bool On, uint Of, string Title, string Value, string Sentence,
    string Typed, IReadOnlyList<(uint Wide, uint Colour)> Slices);

/// <summary>The dialogue as it stood when it was read.</summary>
/// <param name="Title">Its title.</param>
/// <param name="About">The sentences over the rows, one on a line.</param>
/// <param name="Says">What is said under them.</param>
/// <param name="Go">The button that goes on to the place, usable while <paramref name="Good"/>.</param>
/// <param name="Stop">The button that ends the work, usable while <paramref name="Works"/>.</param>
/// <param name="Close">The button that puts it away.</param>
/// <param name="Good">Whether there is a file to save.</param>
/// <param name="Works">Whether something is being worked out.</param>
/// <param name="Rows">The rows, from the top.</param>
internal sealed record SmallerShown(string Title, string About, string Says, string Go, string Stop, string Close,
    bool Good, bool Works, IReadOnlyList<SmallerRow> Rows);

internal sealed unsafe partial class QuorraWindow
{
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
            byte good = 0, works = 0;
            Library.Check("quorra_smaller_stands", Native.quorra_smaller_stands(read, &count, &good, &works));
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
                    Text(Native.QUORRA_SMALLER_TYPED, at), slices));
            }
            return new SmallerShown(Text(Native.QUORRA_SMALLER_TITLE), Text(Native.QUORRA_SMALLER_ABOUT),
                Text(Native.QUORRA_SMALLER_SAYS), Text(Native.QUORRA_SMALLER_GO), Text(Native.QUORRA_SMALLER_STOP),
                Text(Native.QUORRA_SMALLER_CLOSE), good != 0, works != 0, rows);
        }
        finally
        {
            Native.quorra_smaller_free(read);
        }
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

    /// <summary>The dialogue was put away: nothing of it is worked out any more.</summary>
    internal void CloseSmaller() =>
        Library.CheckStillThere("quorra_window_smaller_close", Native.quorra_window_smaller_close(handle));

    /// <summary>The next copy that is saved is the smaller one; whether there is one.</summary>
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

    private readonly XamlRoot root;
    private readonly Func<string, Style> look;
    private readonly Func<double> textScale;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<QuorraWindow>> commit;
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

    internal SmallerDialogue(XamlRoot root, SmallerShown shown, Func<string, Style> look, Func<double> textScale,
        Action<string, Action> guard, Action<string, Action<QuorraWindow>> commit, Action goes)
    {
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
            if (!TellWhatIsTyped())
            {
                goes();
            }
        };
        card.SecondaryButtonClick += (_, pressed) =>
        {
            pressed.Cancel = true;
            commit("the work on a smaller copy stopped", open => open.StopSmaller());
        };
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
        card.Opened += (_, _) => guard("the keyboard given", ToTheChosen);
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
        try
        {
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
            card.IsPrimaryButtonEnabled = shown.Good;
            // The keyboard on a row that went, or on a button that is not to be pressed, would be nowhere.
            bool onStop = !shown.Works && FocusManager.GetFocusedElement(root) is Button { Name: "SecondaryButton" };
            if (onStop || (had is not null && !drawn.Contains(had)))
            {
                ToTheChosen();
            }
            else if (others && inSight && had is not null)
            {
                // Rows that came over it have moved it down.
                had.Whole.UpdateLayout();
                had.Whole.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
            }
            card.IsSecondaryButtonEnabled = shown.Works;
        }
        finally
        {
            filling = false;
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
        }
        return others;
    }

    // The room the window has.
    private void Fit()
    {
        double text = textScale();
        double wide = Math.Clamp(root.Size.Width - Around - 24, 200, Widest);
        body.Width = wide;
        body.Height = Math.Clamp(root.Size.Height - Above * Math.Sqrt(text), 140, Tallest);
        beside = wide >= ValuesBeside * text;
        foreach (Drawn one in drawn)
        {
            one.PutTheValue(beside);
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

    private bool HasKeyboard(Drawn one) => one.Control is not null
        && Faces.IsWithin(FocusManager.GetFocusedElement(root) as DependencyObject, one.Control);

    private bool IsInSight(FrameworkElement one)
    {
        double top = one.TransformToVisual(scroller).TransformPoint(default).Y;
        return top + one.ActualHeight > 0 && top < scroller.ActualHeight;
    }

    private void ToTheChosen()
    {
        if (drawn.Find(one => one.Row is { Kind: Native.QUORRA_SMALLER_KIND_CHOICE, Of: 0, On: true })?.Control is Control chosen)
        {
            Keyboard.Give(chosen, FocusState.Programmatic, guard);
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
            commit("a smaller copy chosen", open => open.PressSmaller(id));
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
            case Native.QUORRA_SMALLER_KIND_ONE:
            case Native.QUORRA_SMALLER_KIND_WORDS:
                break;
            default:
                throw new QuorraException($"no control for a row of the kind {row.Kind}");
        }
        one.PutTheValue(beside);
        return one;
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
        private IReadOnlyList<(uint Wide, uint Colour)> slices = Array.Empty<(uint, uint)>();

        internal Drawn(SmallerRow row, Func<string, Style> look)
        {
            Row = row;
            sentence = new TextBlock { Style = look("SettingSentence") };
            if (row.Kind is Native.QUORRA_SMALLER_KIND_BAR or Native.QUORRA_SMALLER_KIND_CHOICE
                or Native.QUORRA_SMALLER_KIND_TICK)
            {
                title.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
            }
            bool folds = row.Kind is Native.QUORRA_SMALLER_KIND_PART or Native.QUORRA_SMALLER_KIND_MORE;
            bool coloured = row.Kind is Native.QUORRA_SMALLER_KIND_PART or Native.QUORRA_SMALLER_KIND_REST;
            swatch.Visibility = coloured ? Visibility.Visible : Visibility.Collapsed;
            arrow.Visibility = folds ? Visibility.Visible : Visibility.Collapsed;
            bar.Visibility = row.Kind == Native.QUORRA_SMALLER_KIND_BAR ? Visibility.Visible : Visibility.Collapsed;
            // Words without a control begin and end where those of the rows about them do.
            Face.Margin = row.Kind switch
            {
                Native.QUORRA_SMALLER_KIND_REST => new Thickness(10, 0, 30, 0),
                Native.QUORRA_SMALLER_KIND_ONE => new Thickness(30, 0, 30, 0),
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
            // Pictures: the rows say the same in words.
            foreach (FrameworkElement picture in new FrameworkElement[] { swatch, bar, arrow })
            {
                AutomationProperties.SetAccessibilityView(picture, AccessibilityView.Raw);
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

        internal void Become(SmallerRow row)
        {
            Row = row;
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
