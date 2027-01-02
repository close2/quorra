// A list as the library asks it (ADR 11389), and the dialogues with one answer: the ticks of Save a Clean
// Copy…, the states of Earlier States…, the lines of Save a Copy with a Password… and what one without it
// means (ADRs 11330, 11332, 11375 and 11420), the people of Save a Copy for Certain People… (ADR 11549), the last files of Open Recent… (ADR 11442), and what goes and
// what stays before Take Out What Is Marked… does it (ADR 11495). The two whose rows hold as they are changed
// are Settings.cs'. Their words, and what an answer means, are the library's.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What a row is, as the library numbers it.</summary>
/// <param name="Kind">A QUORRA_LISTED_*.</param>
/// <param name="Page">The page it stands on.</param>
/// <param name="Further">Whether it is out of sight until the person asks for more.</param>
/// <param name="Held">1 where it is ticked or on, or the place of the word that stands.</param>
/// <param name="Words">How many words it chooses from.</param>
internal readonly record struct Listed(uint Kind, int Page, bool Further, int Held, int Words);

/// <summary>A row of a list with one answer.</summary>
/// <param name="Title">Its name.</param>
/// <param name="Sentence">The sentence under it.</param>
/// <param name="Is">What it is.</param>
internal sealed record ListedRow(string Title, string Sentence, Listed Is);

/// <summary>A list as it was asked, which knows the document it was asked of.</summary>
internal sealed unsafe class AskedList : IDisposable
{
    private nint list;

    internal AskedList(nint list) => this.list = list;

    internal string Title => Read(Native.QUORRA_LIST_TITLE);

    /// <summary>The sentences over the list, one on a line.</summary>
    internal string About => Read(Native.QUORRA_LIST_ABOUT);

    /// <summary>What the button says that takes the answer.</summary>
    internal string Go => Read(Native.QUORRA_LIST_GO);

    /// <summary>What the second button says, which does something else with the row chosen; empty without one.</summary>
    internal string Other => Read(Native.QUORRA_LIST_OTHER);

    /// <summary>What the chooser for files is called that the second button opens; empty where it opens none.</summary>
    internal string FilesTitle => Read(Native.QUORRA_LIST_CHOOSE_TITLE);

    /// <summary>The endings of the files it is for, each with its dot.</summary>
    internal IReadOnlyList<string> FilesEndings => Read(Native.QUORRA_LIST_CHOOSE_ENDINGS)
        .Split('\n', StringSplitOptions.RemoveEmptyEntries).Select(ending => "." + ending).ToList();

    internal int Count => checked((int)Native.quorra_list_len(list));

    internal nint Handle => list;

    /// <summary>The rows, as a dialogue with one answer shows them.</summary>
    internal IReadOnlyList<ListedRow> Rows() => Enumerable.Range(0, Count)
        .Select(row => new ListedRow(Read(Native.QUORRA_LIST_ROW, row), Read(Native.QUORRA_LIST_ROW_SENTENCE, row), Row(row)))
        .ToList();

    internal Listed Row(int row)
    {
        uint kind = 0;
        nuint page = 0, held = 0, words = 0;
        byte further = 0;
        Library.Check("quorra_list_row",
            Native.quorra_list_row(list, checked((nuint)row), &kind, &page, &further, &held, &words));
        return new Listed(kind, checked((int)page), further != 0, checked((int)held), checked((int)words));
    }

    /// <summary>The words of <paramref name="part"/>, a QUORRA_LIST_*, of a row or of the whole.</summary>
    internal string Read(uint part, int row = 0) => Library.ReadText("quorra_list_text",
        (into, cap, needed) => Native.quorra_list_text(list, part, checked((nuint)row), into, cap, needed));

    /// <summary>The names of the pages.</summary>
    internal IReadOnlyList<string> Pages()
    {
        var pages = new List<string>();
        while (Library.ReadTextUntilTheEnd("quorra_list_text", (into, cap, needed) => Native.quorra_list_text(
            list, Native.QUORRA_LIST_PAGE, (nuint)pages.Count, into, cap, needed)) is string page)
        {
            pages.Add(page);
        }
        return pages;
    }

    /// <summary>One of the words the row chooses from.</summary>
    internal string Word(int row, int word) => Library.ReadText("quorra_list_word",
        (into, cap, needed) => Native.quorra_list_word(list, checked((nuint)row), checked((nuint)word), into, cap, needed));

    /// <summary>What stands in a line a password is typed in. The list wipes it when it is disposed of.</summary>
    internal void Type(int row, string typed) =>
        Library.Check("quorra_list_type", Native.quorra_list_type(list, checked((nuint)row), typed));

    /// <summary>Whether the button takes the answer as it stands, and what is said of it.</summary>
    internal (bool Good, string Says) Judged(IReadOnlyList<bool> ticks)
    {
        byte good = 0;
        byte[] ticked = Bytes(ticks);
        string says = Library.ReadText("quorra_list_judged", (into, cap, needed) =>
        {
            byte takes = 0;
            fixed (byte* from = ticked)
            {
                int status = Native.quorra_list_judged(list, from, (nuint)ticked.Length, &takes, into, cap, needed);
                good = takes;
                return status;
            }
        });
        return (good != 0, says);
    }

    /// <summary>The ticks, a byte for each.</summary>
    internal static byte[] Bytes(IReadOnlyList<bool> ticks) => ticks.Select(tick => tick ? (byte)1 : (byte)0).ToArray();

    /// <summary>Where the button of QUORRA_LIST_LEADS leads, an act and a page.</summary>
    internal (uint Act, int Page) Leads()
    {
        uint act = 0;
        nuint page = 0;
        Library.Check("quorra_list_leads", Native.quorra_list_leads(list, &act, &page));
        return (act, checked((int)page));
    }

    public void Dispose()
    {
        Native.quorra_list_free(list);
        list = 0;
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>The list that <paramref name="act"/> asks for, to be disposed of; null where there is none now,
    /// which the library has said if there is something to say.</summary>
    internal AskedList? ListOf(uint act)
    {
        nint list = 0;
        int status = Native.quorra_window_list_read(handle, act, &list);
        if (status == Native.QUORRA_NO_ANSWER)
        {
            return null;
        }
        Library.Check("quorra_window_list_read", status);
        return new AskedList(list);
    }

    /// <summary>The list was answered: a tick for each row, or the row chosen. What is next to do comes
    /// back, a QUORRA_ACT_*.</summary>
    internal uint Answered(AskedList list, IReadOnlyList<bool> ticks, int row)
    {
        uint act = 0;
        byte[] ticked = AskedList.Bytes(ticks);
        fixed (byte* from = ticked)
        {
            Library.Check("quorra_window_list_answer", Native.quorra_window_list_answer(handle, list.Handle,
                from, (nuint)ticked.Length, checked((nuint)row), &act));
        }
        return act;
    }

    /// <summary>The ticks as they stand and the files that were chosen, for the list to be put up again.</summary>
    internal void AnsweredWithFiles(AskedList list, IReadOnlyList<bool> ticks, IReadOnlyList<string> files)
    {
        IEnumerable<int> rows = Enumerable.Range(0, list.Count)
            .Where(row => list.Row(row).Kind == Native.QUORRA_LISTED_TICK).ToList();
        foreach ((int row, bool tick) in rows.Zip(ticks))
        {
            Give(list, row, tick ? 1 : 0, null);
        }
        Give(list, 0, 0, string.Join('\n', files));
    }

    /// <summary>The second button was pressed while this row was chosen.</summary>
    internal void AnsweredOther(AskedList list, int row) => Library.Check("quorra_window_list_other",
        Native.quorra_window_list_other(handle, list.Handle, checked((nuint)row)));
}

/// <summary>What a person answered.</summary>
/// <param name="Ticks">Which rows are ticked.</param>
/// <param name="Row">Which is chosen.</param>
/// <param name="Other">Whether it was by the second button.</param>
internal sealed record ListAnswer(IReadOnlyList<bool> Ticks, int Row, bool Other = false);

/// <summary>The dialogue itself.</summary>
internal static class ListDialogue
{
    // The most room the states take before they scroll.
    private const double Tallest = 320;

    /// <summary>Shows <paramref name="asked"/> over <paramref name="root"/> and answers which rows are ticked and
    /// which is chosen, or null where it was dismissed. What is typed in its lines is in the list by then.</summary>
    internal static async Task<ListAnswer?> Ask(XamlRoot root, AskedList asked,
        Func<string, Style> look)
    {
        IReadOnlyList<ListedRow> rows = asked.Rows();
        var card = new ContentDialog
        {
            XamlRoot = root,
            Title = asked.Title,
            PrimaryButtonText = asked.Go,
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary,
        };
        var column = new StackPanel { Spacing = 12 };
        if (asked.About is { Length: > 0 } about)
        {
            column.Children.Add(Words(about));
        }
        card.SecondaryButtonText = asked.Other;
        if (rows.Any(row => row.Is.Kind is Native.QUORRA_LISTED_CHOICE or Native.QUORRA_LISTED_GONE))
        {
            return await AskWhich(card, column, rows);
        }
        var form = new Form(asked, rows, column, look);
        // What is said of the answer stands beneath the rows and does not scroll away with them.
        var body = new Grid { RowSpacing = 12 };
        body.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        body.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var seen = new ScrollViewer
        {
            Content = column,
            // The room of the scroll bar and of the frame the keyboard has here, so that neither stands over
            // a letter; the words themselves stay in line with the title.
            Margin = new Thickness(-8, -4, 0, -4),
            Padding = new Thickness(8, 4, 16, 4),
            HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled,
        };
        // What stands over the list a screen reader says with the dialogue's name.
        AutomationProperties.SetHelpText(card, asked.About);
        if (form.First is null)
        {
            // There is only something to read. The keyboard is on the button that goes on.
            AutomationProperties.SetAutomationId(seen, "ListWords");
            AutomationProperties.SetName(seen, asked.About);
        }
        body.Children.Add(seen);
        Grid.SetRow(form.Says, 1);
        body.Children.Add(form.Says);
        card.Content = body;
        form.Judged += good => card.IsPrimaryButtonEnabled = good;
        form.Judge();
        if (form.First is { } first)
        {
            card.Opened += (_, _) => first.Focus(FocusState.Programmatic);
        }
        else
        {
            // Tab comes to the words, so that the arrows scroll them where they are longer than the window.
            // From the first key on only: a dialogue gives the keyboard to the first thing in it that takes it,
            // and to its button where nothing does, at a moment that WinUI does not name. A key comes after it.
            card.PreviewKeyDown += (_, _) =>
            {
                seen.IsTabStop = true;
                seen.UseSystemFocusVisuals = true;
            };
        }
        try
        {
            ContentDialogResult result = await Faces.WithWholeWords(card).ShowAsync();
            form.Tell();
            return result == ContentDialogResult.None
                ? null
                : new ListAnswer(form.Ticked, 0, result == ContentDialogResult.Secondary);
        }
        finally
        {
            form.Forget();
        }
    }

    // One of the rows is chosen.
    private static async Task<ListAnswer?> AskWhich(ContentDialog card, StackPanel column,
        IReadOnlyList<ListedRow> rows)
    {
        var states = new ListView
        {
            SelectionMode = ListViewSelectionMode.Single,
            IsItemClickEnabled = false,
            MaxHeight = Tallest,
        };
        foreach (ListedRow row in rows)
        {
            var state = new ListViewItem { Content = Row(row), Padding = new Thickness(12, 6, 12, 6) };
            Say(state, row);
            states.Items.Add(state);
        }
        // What is gone can only be done away with.
        bool There() => states.SelectedIndex >= 0 && rows[states.SelectedIndex].Is.Kind != Native.QUORRA_LISTED_GONE;
        states.SelectionChanged += (_, _) => card.IsPrimaryButtonEnabled = There();
        states.SelectedIndex = 0;
        AutomationProperties.SetName(states, (string)card.Title);
        // Two clicks open what they are on, as in any list of files.
        bool chosen = false;
        states.DoubleTapped += (_, _) =>
        {
            if (There())
            {
                chosen = true;
                card.Hide();
            }
        };
        // The list scrolls by itself; a scroll view around it would give it all the room it asks for.
        column.Children.Add(states);
        card.Content = column;
        card.Opened += (_, _) => states.Focus(FocusState.Programmatic);
        ContentDialogResult result = await Faces.WithWholeWords(card).ShowAsync();
        bool other = result == ContentDialogResult.Secondary;
        return result == ContentDialogResult.Primary || chosen || other
            ? new ListAnswer(Array.Empty<bool>(), Math.Max(0, states.SelectedIndex), other)
            : null;
    }

    // Ticks, and lines a password is typed in, with what the library says of them after every key.
    private sealed class Form
    {
        private readonly AskedList asked;
        private readonly List<CheckBox> ticks = new();
        private readonly List<PasswordBox> lines = new();
        private readonly List<(int At, PasswordBox Line)> told = new();

        internal Form(AskedList asked, IReadOnlyList<ListedRow> rows, StackPanel column, Func<string, Style> look)
        {
            this.asked = asked;
            var further = new StackPanel { Spacing = 12 };
            for (int at = 0; at < rows.Count; at++)
            {
                (rows[at].Is.Further ? further : column).Children.Add(Made(rows[at], at, further, look));
            }
            Says = new TextBlock { Style = look("SettingSentence"), Visibility = Visibility.Collapsed };
            AutomationProperties.SetLiveSetting(Says, AutomationLiveSetting.Polite);
            if (lines.Count > 0)
            {
                Secrets.KeepOutOfReports();
            }
        }

        /// <summary>What the library says of it.</summary>
        internal TextBlock Says { get; }

        /// <summary>Whether the button can take what stands in it now.</summary>
        internal event Action<bool>? Judged;

        internal Control? First => (Control?)lines.FirstOrDefault() ?? ticks.FirstOrDefault();

        internal IReadOnlyList<bool> Ticked => ticks.ConvertAll(tick => tick.IsChecked == true);

        internal void Judge()
        {
            (bool good, string sentence) = asked.Judged(Ticked);
            if (Says.Text != sentence)
            {
                Says.Text = sentence;
                Says.Visibility = sentence.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
                FrameworkElementAutomationPeer.CreatePeerForElement(Says)
                    ?.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
            }
            Judged?.Invoke(good);
        }

        /// <summary>What stands in the lines, told once more: WinUI says that one changed only once it has
        /// drawn it, which can be after Enter was pressed in it.</summary>
        internal void Tell()
        {
            foreach ((int at, PasswordBox line) in told)
            {
                asked.Type(at, line.Password);
            }
        }

        /// <summary>The lines are emptied, so that they hold nothing until they are collected.</summary>
        internal void Forget()
        {
            Judged = null;
            foreach (PasswordBox line in lines)
            {
                line.Password = string.Empty;
            }
        }

        private UIElement Made(ListedRow row, int at, StackPanel further, Func<string, Style> look)
        {
            switch (row.Is.Kind)
            {
                case Native.QUORRA_LISTED_TICK:
                    var tick = new CheckBox { Content = row.Sentence.Length > 0 ? Row(row) : Words(row.Title), IsChecked = row.Is.Held != 0 };
                    // The keyboard's frame stands clear of the box and of the last letter of a line, in the
                    // room the scroller leaves for it.
                    tick.FocusVisualMargin = new Thickness(-7, -3, -7, -3);
                    Say(tick, row);
                    tick.Checked += (_, _) => Judge();
                    tick.Unchecked += (_, _) => Judge();
                    ticks.Add(tick);
                    return tick;
                case Native.QUORRA_LISTED_PASSWORD:
                    // The button in the line that shows the password while it is held is the mouse's alone: the
                    // tick beneath does the same for everybody.
                    var line = new PasswordBox { PasswordRevealMode = PasswordRevealMode.Hidden };
                    Say(line, row);
                    line.PasswordChanged += (_, _) =>
                    {
                        // Emptied as the dialogue goes, it is asked about nothing more.
                        if (Judged is not null)
                        {
                            asked.Type(at, line.Password);
                            Judge();
                        }
                    };
                    lines.Add(line);
                    told.Add((at, line));
                    var words = new StackPanel { Spacing = 4 };
                    words.Children.Add(Words(row.Title));
                    if (row.Sentence.Length > 0)
                    {
                        words.Children.Add(new TextBlock { Text = row.Sentence, Style = look("SettingSentence") });
                    }
                    words.Children.Add(line);
                    return words;
                case Native.QUORRA_LISTED_TEXT:
                    var text = new TextBox { Header = Words(row.Title), Description = row.Sentence };
                    Say(text, row);
                    text.TextChanged += (_, _) =>
                    {
                        if (Judged is not null)
                        {
                            asked.Type(at, text.Text);
                            Judge();
                        }
                    };
                    return text;
                case Native.QUORRA_LISTED_SHOWS:
                    var shows = new CheckBox { Content = Words(row.Title) };
                    Say(shows, row);
                    void Show(PasswordRevealMode mode) => lines.ForEach(one => one.PasswordRevealMode = mode);
                    shows.Checked += (_, _) => Show(PasswordRevealMode.Visible);
                    shows.Unchecked += (_, _) => Show(PasswordRevealMode.Hidden);
                    return shows;
                case Native.QUORRA_LISTED_MORE:
                    var more = new Expander
                    {
                        Header = Words(row.Title),
                        Content = further,
                        HorizontalAlignment = HorizontalAlignment.Stretch,
                        HorizontalContentAlignment = HorizontalAlignment.Stretch,
                    };
                    Say(more, row);
                    return more;
                default:
                    throw new QuorraException($"no control for a row of the kind {row.Is.Kind}");
            }
        }
    }

    private static StackPanel Row(ListedRow row)
    {
        var words = new StackPanel { Spacing = 2 };
        TextBlock title = Words(row.Title);
        title.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold;
        words.Children.Add(title);
        words.Children.Add(Words(row.Sentence));
        return words;
    }

    // A row whose content is made of parts has no name of its own for a screen reader.
    private static void Say(DependencyObject control, ListedRow row)
    {
        AutomationProperties.SetName(control, row.Title);
        AutomationProperties.SetHelpText(control, row.Sentence);
    }

    private static TextBlock Words(string text) => new() { Text = text, TextWrapping = TextWrapping.Wrap };
}
