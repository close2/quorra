// The two dialogues whose rows hold as they are changed: Settings…, and What This Document May Do… until it
// closes (ADRs 11346, 11349 and 11419). The pages, the rows, their words and what is taken are the library's;
// this file makes a control of each row and says what a person did to it.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Quorra.Interop;
using Windows.System;

namespace Quorra.App;

/// <summary>A row of the settings, as it was read.</summary>
internal sealed record SettingRow(int At, Listed Is, string Title, string Sentence, string Value, string Fixed,
    string Text, string Empty, string Heading, string HeadingSentence, string Refused)
{
    internal static IReadOnlyList<SettingRow> All(AskedList list) => Enumerable.Range(0, list.Count).Select(at =>
    {
        string Read(uint part) => list.Read(part, at);
        return new SettingRow(at, list.Row(at), Read(Native.QUORRA_LIST_ROW), Read(Native.QUORRA_LIST_ROW_SENTENCE),
            Read(Native.QUORRA_LIST_ROW_VALUE), Read(Native.QUORRA_LIST_ROW_FIXED), Read(Native.QUORRA_LIST_ROW_TEXT),
            Read(Native.QUORRA_LIST_ROW_EMPTY), Read(Native.QUORRA_LIST_HEADING),
            Read(Native.QUORRA_LIST_HEADING_SENTENCE), Read(Native.QUORRA_LIST_REFUSED));
    }).ToList();

    /// <summary>Whether the control made for <paramref name="other"/> can show this row too.</summary>
    internal bool Like(SettingRow other) => At == other.At && Title == other.Title && Is.Kind == other.Is.Kind
        && Is.Page == other.Is.Page && Is.Words == other.Is.Words && (Fixed.Length > 0) == (other.Fixed.Length > 0);
}

/// <summary>Whose settings a list of them shows: a window's, or before there is one what it will begin with.</summary>
internal interface IHoldsSettings
{
    /// <summary>A person changed a row, to a word or on or off, or to <paramref name="typed"/>. Whether it was
    /// taken; the rows are read again after it either way.</summary>
    bool Give(AskedList list, int row, int held, string? typed);

    /// <summary>Every row on that page as it was before anybody changed it.</summary>
    void GiveBack(AskedList list, int page);
}

internal sealed unsafe partial class QuorraSettings : IHoldsSettings
{
    /// <summary>The settings, to be disposed of; null for a window that reads none.</summary>
    internal AskedList? Rows()
    {
        nint list = 0;
        int status = Native.quorra_settings_list_read(handle, &list);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_settings_list_read", status);
        return new AskedList(list);
    }

    /// <inheritdoc/>
    public bool Give(AskedList list, int row, int held, string? typed)
    {
        int status = Native.quorra_settings_list_give(handle, list.Handle, checked((nuint)row), checked((nuint)held), typed);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return false;
        }
        Library.Check("quorra_settings_list_give", status);
        return true;
    }

    /// <inheritdoc/>
    public void GiveBack(AskedList list, int page) => Library.Check("quorra_settings_list_back",
        Native.quorra_settings_list_back(handle, list.Handle, checked((nuint)page)));
}

internal sealed unsafe partial class QuorraWindow : IHoldsSettings
{
    /// <inheritdoc/>
    public bool Give(AskedList list, int row, int held, string? typed)
    {
        int status = Native.quorra_window_list_give(handle, list.Handle, checked((nuint)row), checked((nuint)held), typed);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return false;
        }
        Library.Check("quorra_window_list_give", status);
        return true;
    }

    /// <inheritdoc/>
    public void GiveBack(AskedList list, int page) => Library.Check("quorra_window_list_back",
        Native.quorra_window_list_back(handle, list.Handle, checked((nuint)page)));

    /// <summary>The rows as they are now.</summary>
    internal void ReadAgain(AskedList list) => Library.Check("quorra_window_list_again",
        Native.quorra_window_list_again(handle, list.Handle));

    /// <summary>The folder the settings are kept in, or null for a window that keeps none.</summary>
    internal string? SettingsFolder() => Library.ReadTextOrNone("quorra_window_settings_folder",
        (into, cap, needed) => Native.quorra_window_settings_folder(handle, into, cap, needed));

    /// <summary>A file in that folder was written, put in place or taken away.</summary>
    internal void SettingsHeard() =>
        Library.Check("quorra_window_settings_heard", Native.quorra_window_settings_heard(handle));
}

/// <summary>One of the two dialogues, from when it is asked until it has gone.</summary>
internal sealed class SettingsDialogue
{
    // The widest and the tallest it becomes, and the widths, at the usual size of text, from which the names of
    // the pages stand beside the rows and a control beside its words.
    private const double Widest = 860;
    private const double Tallest = 620;
    private const double NamesBeside = 560;
    private const double ControlsBeside = 460;

    // What the dialogue has around its content: its edge, its title and its row of buttons.
    private const double Around = 48;
    private const double Above = 190;

    // One row's control, and what shows and takes its value.
    private sealed class Shown
    {
        internal required SettingRow Row;
        internal required Control Control;
        internal required TextBlock Refused;
        // What the line held when it was last shown or was last refused: anything else a person has typed.
        internal string Settled = string.Empty;
    }

    private readonly XamlRoot root;
    private readonly AskedList asked;
    private readonly Func<string, Style> look;
    private readonly Func<double> textScale;
    private readonly Action<string, Action> guard;
    private readonly Action<string, Action<IHoldsSettings>> commit;
    private readonly Func<string, Task<string?>> chooseFolder;
    private readonly IReadOnlyList<string> pages;
    private readonly ContentDialog card;
    private readonly Grid body = new() { ColumnSpacing = 24, RowSpacing = 12 };
    private readonly ListView names = new() { SelectionMode = ListViewSelectionMode.Single };
    private readonly ComboBox namesAbove = new() { HorizontalAlignment = HorizontalAlignment.Stretch };
    private readonly ScrollViewer scroller = new()
    {
        HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        HorizontalScrollMode = ScrollMode.Disabled,
    };
    private readonly StackPanel feet = new() { Spacing = 8 };
    private readonly List<Shown> shown = new();
    private IReadOnlyList<SettingRow> rows;
    private int page;
    private bool controlsBeside;
    // While the controls are given what the library holds, which is no change of a person's.
    private bool filling;
    // A line was refused since the last press of a key in it: the dialogue stays, so that the reason is read.
    private Shown? unread;
    private bool leaving;

    internal SettingsDialogue(XamlRoot root, AskedList asked, int page, Func<string, Style> look, Func<double> textScale,
        Action<string, Action> guard, Action<string, Action<IHoldsSettings>> commit, Func<string, Task<string?>> chooseFolder)
    {
        this.root = root;
        this.asked = asked;
        this.look = look;
        this.textScale = textScale;
        this.guard = guard;
        this.commit = commit;
        this.chooseFolder = chooseFolder;
        pages = asked.Pages();
        rows = SettingRow.All(asked);
        this.page = page < pages.Count ? page : 0;
        card = new ContentDialog
        {
            XamlRoot = root,
            Title = asked.Title,
            CloseButtonText = "Close",
            DefaultButton = ContentDialogButton.None,
            Content = body,
        };
        // WinUI's own bound is for a question, and these are pages.
        card.Resources["ContentDialogMaxWidth"] = Widest + Around;
        Lay();
    }

    /// <summary>What is put up after this one: an act and a page, QUORRA_ACT_NOTHING for none.</summary>
    internal (uint Act, int Page) Next { get; private set; } = (Native.QUORRA_ACT_NOTHING, 0);

    /// <summary>Shows it until it is closed. Every way out of it keeps what was typed.</summary>
    internal async Task Show()
    {
        void Moved(XamlRoot sender, XamlRootChangedEventArgs moved) => Fit();
        root.Changed += Moved;
        card.Opened += (_, _) => FirstStop()?.Focus(FocusState.Programmatic);
        card.Closing += (_, closing) =>
        {
            if (leaving)
            {
                return;
            }
            if (Stays())
            {
                closing.Cancel = true;
                Next = (Native.QUORRA_ACT_NOTHING, 0);
            }
        };
        try
        {
            await Faces.WithWholeWords(card).ShowAsync();
        }
        finally
        {
            root.Changed -= Moved;
            leaving = true;
        }
    }

    // What is typed in the lines is taken before they go. Where one was refused and nobody has gone on from the
    // reason yet, the rows stay once more, with the keyboard in that line.
    private bool Stays()
    {
        TakeAll();
        if (unread is not Shown refused)
        {
            return false;
        }
        unread = null;
        refused.Control.Focus(FocusState.Programmatic);
        return true;
    }

    private void TakeAll()
    {
        foreach (Shown one in shown.ToList())
        {
            Take(one);
        }
    }

    /// <summary>The window closes under it.</summary>
    internal void Leave()
    {
        leaving = true;
        card.Hide();
    }

    /// <summary>Another window changed a setting: what is shown is read again.</summary>
    internal void Heard(QuorraWindow open)
    {
        open.ReadAgain(asked);
        Refresh();
    }

    private Control? FirstStop() => pages.Count > 1
        ? (names.Visibility == Visibility.Visible ? names : namesAbove)
        : shown.FirstOrDefault()?.Control;

    // The parts that stand whatever page is shown.
    private void Lay()
    {
        body.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        body.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        body.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        body.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        body.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        Grid.SetRowSpan(names, 3);
        Grid.SetColumn(namesAbove, 1);
        Grid.SetColumn(scroller, 1);
        Grid.SetRow(scroller, 1);
        Grid.SetColumn(feet, 1);
        Grid.SetRow(feet, 2);
        body.Children.Add(names);
        body.Children.Add(namesAbove);
        body.Children.Add(scroller);
        body.Children.Add(feet);
        foreach (string name in pages)
        {
            names.Items.Add(new ListViewItem
            {
                Content = new TextBlock { Text = name, TextWrapping = TextWrapping.Wrap },
                Padding = new Thickness(12, 8, 12, 8),
            });
            AutomationProperties.SetName((DependencyObject)names.Items[^1], name);
            namesAbove.Items.Add(name);
        }
        AutomationProperties.SetName(names, asked.Title);
        AutomationProperties.SetName(namesAbove, asked.Title);
        names.SelectionChanged += (_, _) => TurnTo(names.SelectedIndex);
        names.PreviewKeyDown += (_, pressed) => IntoTheRows(pressed);
        namesAbove.PreviewKeyDown += (_, pressed) => IntoTheRows(pressed);
        namesAbove.SelectionChanged += (_, _) => TurnTo(namesAbove.SelectedIndex);

        string back = asked.Read(Native.QUORRA_LIST_BACK);
        if (back.Length > 0)
        {
            string tip = asked.Read(Native.QUORRA_LIST_BACK_TIP);
            Button button = Foot(back, tip);
            button.Click += (_, _) =>
            {
                unread = null;
                commit("a page as delivered", open => open.GiveBack(asked, page));
                Refresh(everything: true);
            };
        }
        string leads = asked.Read(Native.QUORRA_LIST_LEADS);
        if (leads.Length > 0)
        {
            Foot(leads, string.Empty).Click += (_, _) =>
            {
                Next = asked.Leads();
                card.Hide();
            };
        }
        Fit();
    }

    private Button Foot(string words, string tip)
    {
        var button = new Button { Content = new TextBlock { Text = words, TextWrapping = TextWrapping.Wrap } };
        AutomationProperties.SetName(button, words);
        if (tip.Length > 0)
        {
            AutomationProperties.SetHelpText(button, tip);
            ToolTipService.SetToolTip(button, tip);
        }
        feet.Children.Add(button);
        return button;
    }

    // The room the window has: the names of the pages beside the rows, or in a list above them.
    private void Fit()
    {
        double text = textScale();
        double wide = Math.Clamp(root.Size.Width - Around - 24, 200, Widest);
        body.Width = wide;
        body.Height = Math.Clamp(root.Size.Height - Above * Math.Sqrt(text), 140, Tallest);
        bool many = pages.Count > 1;
        bool beside = many && wide >= NamesBeside * text;
        names.Visibility = beside ? Visibility.Visible : Visibility.Collapsed;
        namesAbove.Visibility = many && !beside ? Visibility.Visible : Visibility.Collapsed;
        names.Width = 200 * text;
        double left = beside ? wide - names.Width - body.ColumnSpacing : wide;
        bool controls = left >= ControlsBeside * text;
        if (controls != controlsBeside || shown.Count == 0)
        {
            TakeAll();
            controlsBeside = controls;
            MakeRows();
        }
    }

    private void TurnTo(int to)
    {
        if (filling || to < 0 || to == page)
        {
            return;
        }
        if (Stays())
        {
            to = page;
        }
        if (to == page)
        {
            Choose(page);
            return;
        }
        page = to;
        MakeRows();
        scroller.ChangeView(null, 0, null, disableAnimation: true);
    }

    // Tab from the names into the page's first row. WinUI passes over rows that were made a moment ago and are
    // not laid out, so that a quick Down and Tab ended at the foot of the page.
    private void IntoTheRows(KeyRoutedEventArgs pressed)
    {
        if (pressed.Key != VirtualKey.Tab || MainWindow.Held(VirtualKey.Shift) || MainWindow.Held(VirtualKey.Control)
            || namesAbove.IsDropDownOpen || shown.FirstOrDefault()?.Control is not { IsEnabled: true } first)
        {
            return;
        }
        pressed.Handled = true;
        Keyboard.Give(first, FocusState.Keyboard, guard);
    }

    private void Choose(int chosen)
    {
        names.SelectedIndex = chosen;
        namesAbove.SelectedIndex = chosen;
    }

    // The rows of the page, made anew.
    private void MakeRows()
    {
        // The names say late which one was chosen: a quick Tab may be in the rows that go now.
        bool within = Faces.IsWithin(FocusManager.GetFocusedElement(root) as DependencyObject, scroller);
        filling = true;
        try
        {
            Choose(page);
            shown.Clear();
            unread = null;
            // The room at the right is the scroll bar's.
            var column = new StackPanel { Spacing = 20, Padding = new Thickness(0, 0, 16, 0) };
            foreach (SettingRow row in rows.Where(row => row.Is.Page == page))
            {
                if (row.Heading.Length > 0)
                {
                    column.Children.Add(Heading(row));
                }
                column.Children.Add(Made(row));
            }
            scroller.Content = column;
        }
        finally
        {
            filling = false;
        }
        foreach (Shown one in shown)
        {
            Fill(one, one.Row);
        }
        if (within && shown.Count > 0)
        {
            Keyboard.Give(shown[0].Control, FocusState.Keyboard, guard);
        }
    }

    private StackPanel Heading(SettingRow row)
    {
        var words = new StackPanel { Spacing = 2, Margin = new Thickness(0, 8, 0, 0) };
        TextBlock name = Words(row.Heading);
        name.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
        name.FontSize = 16;
        AutomationProperties.SetHeadingLevel(name, AutomationHeadingLevel.Level2);
        words.Children.Add(name);
        if (row.HeadingSentence.Length > 0)
        {
            words.Children.Add(Sentence(row.HeadingSentence));
        }
        return words;
    }

    // A row: its words, its control beside them or beneath, and room for why something was not taken.
    private Grid Made(SettingRow row)
    {
        var words = new StackPanel { Spacing = 2 };
        words.Children.Add(Words(row.Title));
        if (row.Sentence.Length > 0)
        {
            words.Children.Add(Sentence(row.Sentence));
        }
        var refused = new TextBlock { Style = look("SettingRefused"), Visibility = Visibility.Collapsed };
        AutomationProperties.SetLiveSetting(refused, AutomationLiveSetting.Assertive);
        var one = new Shown { Row = row, Control = ControlOf(row), Refused = refused };
        AutomationProperties.SetName(one.Control, row.Title);
        shown.Add(one);
        Listen(one);

        FrameworkElement control = one.Control;
        if (row.Is.Kind == Native.QUORRA_LISTED_FOLDER && row.Fixed.Length == 0)
        {
            control = WithAChooser(one);
        }
        else if (row.Fixed.Length > 0)
        {
            control = Locked(one.Control);
        }
        bool line = one.Control is TextBox && row.Is.Kind != Native.QUORRA_LISTED_NUMBER;
        bool beside = controlsBeside && !line;
        var grid = new Grid { ColumnSpacing = 24, RowSpacing = 6 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        for (int at = 0; at < 4; at++)
        {
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        }
        grid.Children.Add(words);
        if (beside)
        {
            Grid.SetColumn(control, 1);
            control.VerticalAlignment = VerticalAlignment.Center;
        }
        else
        {
            Grid.SetColumnSpan(words, 2);
            Grid.SetRow(control, 1);
            Grid.SetColumnSpan(control, 2);
        }
        grid.Children.Add(control);
        if (row.Fixed.Length > 0)
        {
            TextBlock why = Sentence(row.Fixed);
            Grid.SetRow(why, 2);
            Grid.SetColumnSpan(why, 2);
            grid.Children.Add(why);
        }
        Grid.SetRow(refused, 3);
        Grid.SetColumnSpan(refused, 2);
        grid.Children.Add(refused);
        // The keyboard brings its control into sight and no more, which leaves what stands beneath it out: who
        // fixed the row, or why something was not taken. So the row comes whole, once that is done.
        one.Control.GotFocus += (_, _) => grid.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low,
            () => guard("a row of the settings brought into sight",
                () => grid.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false })));
        return grid;
    }

    // A value nobody changes here: words behind a lock, and no box to type in. It keeps the line beneath it
    // while the keyboard is on it.
    private static Grid Locked(Control value)
    {
        var none = new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        foreach (string part in new[]
        {
            "TextControlBackground", "TextControlBackgroundPointerOver", "TextControlBackgroundFocused",
            "TextControlBorderBrush", "TextControlBorderBrushPointerOver",
        })
        {
            value.Resources[part] = none;
        }
        value.MinWidth = 0;
        value.Padding = new Thickness(0, 5, 0, 6);
        var closed = new FontIcon { Glyph = "\uE72E", FontSize = 16 };
        AutomationProperties.SetAccessibilityView(closed, AccessibilityView.Raw);
        // Beside each other so that a long value breaks into lines.
        var both = new Grid { ColumnSpacing = 8 };
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        value.HorizontalAlignment = HorizontalAlignment.Left;
        both.Children.Add(closed);
        Grid.SetColumn(value, 1);
        both.Children.Add(value);
        return both;
    }

    private Control ControlOf(SettingRow row)
    {
        double text = textScale();
        if (row.Fixed.Length > 0)
        {
            // Not a dimmed control, which the keyboard and a screen reader pass by with the reason.
            return new TextBox { IsReadOnly = true, MinWidth = 160, TextWrapping = TextWrapping.Wrap };
        }
        switch (row.Is.Kind)
        {
            case Native.QUORRA_LISTED_WORDS:
                var choice = new ComboBox { MinWidth = controlsBeside ? 180 * text : 160, MaxWidth = 340 * text };
                for (int word = 0; word < row.Is.Words; word++)
                {
                    choice.Items.Add(asked.Word(row.At, word));
                }
                return choice;
            case Native.QUORRA_LISTED_SWITCH:
                return new ToggleSwitch { OnContent = "On", OffContent = "Off", MinWidth = 0 };
            case Native.QUORRA_LISTED_NUMBER:
                return new TextBox
                {
                    PlaceholderText = row.Empty,
                    MinWidth = 120 * text,
                    HorizontalAlignment = HorizontalAlignment.Left,
                    InputScope = new InputScope { Names = { new InputScopeName(InputScopeNameValue.Number) } },
                };
            case Native.QUORRA_LISTED_TEXT:
            case Native.QUORRA_LISTED_FOLDER:
                return new TextBox { PlaceholderText = row.Empty, HorizontalAlignment = HorizontalAlignment.Stretch };
            default:
                throw new QuorraException($"no control for a row of settings of the kind {row.Is.Kind}");
        }
    }

    private Grid WithAChooser(Shown one)
    {
        string words = asked.Read(Native.QUORRA_LIST_CHOOSE);
        string title = asked.Read(Native.QUORRA_LIST_CHOOSE_TITLE);
        var button = new Button { Content = words };
        // The words alone are the same beside every folder.
        AutomationProperties.SetName(button, $"{words} {one.Row.Title}");
        ToolTipService.SetToolTip(button, title);
        button.Click += async (_, _) =>
        {
            try
            {
                if (await chooseFolder(title) is string folder && !leaving && shown.Contains(one))
                {
                    ((TextBox)one.Control).Text = folder;
                    Take(one);
                }
            }
            catch (Exception failed)
            {
                Library.Keep($"a folder to choose: {MainWindow.Inner(failed)}");
                Refuse(one, "Windows could not show its folders. Write the folder's name instead.");
            }
        };
        var both = new Grid { ColumnSpacing = 8 };
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        both.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        both.Children.Add(one.Control);
        Grid.SetColumn(button, 1);
        both.Children.Add(button);
        return both;
    }

    // What a person does to a row's control is told to the library at once, a line of text when it is left
    // or with Enter. Escape gives up what is typed in a line, and only then closes the dialogue.
    private void Listen(Shown one)
    {
        if (one.Row.Fixed.Length > 0)
        {
            return;
        }
        switch (one.Control)
        {
            case ComboBox choice:
                choice.SelectionChanged += (_, _) =>
                {
                    if (!filling && choice.SelectedIndex >= 0 && choice.SelectedIndex != one.Row.Is.Held)
                    {
                        Give(one, choice.SelectedIndex, null);
                    }
                };
                break;
            case ToggleSwitch on:
                on.Toggled += (_, _) =>
                {
                    if (!filling && on.IsOn != (one.Row.Is.Held != 0))
                    {
                        Give(one, on.IsOn ? 1 : 0, null);
                    }
                };
                break;
            case TextBox line:
                line.LostFocus += (_, _) => Take(one);
                line.TextChanged += (_, _) =>
                {
                    if (unread == one && line.Text != one.Settled)
                    {
                        unread = null;
                    }
                };
                line.PreviewKeyDown += (_, pressed) =>
                {
                    if (pressed.Key == VirtualKey.Enter)
                    {
                        pressed.Handled = true;
                        Take(one);
                    }
                    else if (pressed.Key == VirtualKey.Escape && line.Text != one.Row.Text)
                    {
                        pressed.Handled = true;
                        unread = null;
                        Fill(one, one.Row with { Refused = string.Empty });
                    }
                };
                break;
        }
    }

    // What was typed in a line, where that is anything new.
    private void Take(Shown one)
    {
        if (!leaving && one.Row.Fixed.Length == 0 && one.Control is TextBox line && line.Text != one.Settled)
        {
            one.Settled = line.Text;
            Give(one, 0, line.Text);
        }
    }

    private void Give(Shown one, int held, string? typed)
    {
        bool taken = false;
        commit("a setting changed", open => taken = open.Give(asked, one.Row.At, held, typed));
        Refresh(taken ? one : null);
        if (!taken && typed is not null && shown.Contains(one) && one.Refused.Visibility == Visibility.Visible)
        {
            unread = one;
        }
    }

    // The rows as the library holds them now, in the controls that stand; made anew where they are others.
    // A line somebody is typing in is left alone, but for `changed`, whose words were just taken.
    private void Refresh(Shown? changed = null, bool everything = false)
    {
        rows = SettingRow.All(asked);
        List<SettingRow> here = rows.Where(row => row.Is.Page == page).ToList();
        if (here.Count != shown.Count || here.Zip(shown).Any(both => !both.First.Like(both.Second.Row)))
        {
            // What somebody typed is kept before its line goes. Each line is taken once, so this ends.
            TakeAll();
            MakeRows();
            return;
        }
        foreach ((SettingRow row, Shown one) in here.Zip(shown.ToList()))
        {
            bool typing = one.Control is TextBox { IsReadOnly: false } line && line.Text != one.Row.Text
                && one != changed && !everything;
            if (typing)
            {
                one.Row = row;
                Refuse(one, row.Refused);
            }
            else
            {
                Fill(one, row);
            }
        }
    }

    // A row's value into its control.
    private void Fill(Shown one, SettingRow row)
    {
        filling = true;
        try
        {
            one.Row = row;
            switch (one.Control)
            {
                case TextBox { IsReadOnly: true } line:
                    line.Text = row.Value;
                    break;
                case TextBox line:
                    line.Text = row.Text;
                    one.Settled = line.Text;
                    break;
                case ComboBox choice:
                    choice.SelectedIndex = row.Is.Held;
                    break;
                case ToggleSwitch on:
                    on.IsOn = row.Is.Held != 0;
                    break;
            }
        }
        finally
        {
            filling = false;
        }
        Refuse(one, row.Refused);
    }

    // Why it was not taken, seen under the row and heard; with nothing said, neither.
    private static void Refuse(Shown one, string why)
    {
        bool another = why.Length > 0 && one.Refused.Text != why;
        one.Refused.Text = why;
        one.Refused.Visibility = why.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        string help = string.Join(" ", new[] { why, one.Row.Fixed, one.Row.Sentence }.Where(said => said.Length > 0));
        AutomationProperties.SetHelpText(one.Control, help);
        if (another)
        {
            FrameworkElementAutomationPeer.CreatePeerForElement(one.Refused)
                ?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
        }
    }

    private static TextBlock Words(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };

    private TextBlock Sentence(string text) => new() { Text = text, Style = look("SettingSentence") };
}
