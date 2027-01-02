// What a screen reader is told of the pages (ADR 11635). The library decides what there is, what each thing is
// called and in which order it comes, and these are its elements in UI Automation's own terms: the control types
// and the patterns each demands are those of Microsoft's "UI Automation Control Types" and the page on each of
// them, "UI Automation Support for the Document Control Type" and its neighbours.
//
// Nothing of this is made and nothing of the page is read for it until an assistive program asks: XAML calls
// OnCreateAutomationPeer then and not before ("Custom automation peers").

using System;
using System.Collections.Generic;
using System.Globalization;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Controls;
using Quorra.Interop;
using Windows.Foundation;

namespace Quorra.App;

/// <summary>The page area's account of its pages, kept in step with the window.</summary>
/// <param name="area">The area the pages are in.</param>
/// <param name="window">The window on the document, null where none is open.</param>
/// <param name="scale">Device pixels to a logical one.</param>
/// <param name="control">The control that stands over an annotation, null where the page draws it.</param>
/// <param name="guard">Where what goes wrong is said.</param>
/// <param name="commit">Where what a person does to the page goes.</param>
internal sealed class PageTelling(
    PageArea area,
    Func<QuorraWindow?> window,
    Func<double> scale,
    Func<uint, uint, Control?> control,
    Action<string, Action> guard,
    Action<string, Action<QuorraWindow>> commit)
{
    private readonly Dictionary<ulong, ElementPeer> peers = new();
    private AreaPeer? peer;
    private Telling? told;
    private bool stale;
    private bool looking;
    // Somebody asked what a worker had still to say.
    private bool unheard;
    // The element last said to have the keyboard.
    private ulong? said;

    /// <summary>The area's peer, which XAML asks for once somebody listens.</summary>
    internal AutomationPeer Peer() => peer ??= new AreaPeer(area, this);

    /// <summary>The pages as they are now, null where there is nothing to tell of.</summary>
    internal Telling? Now()
    {
        if (told is not null && !stale)
        {
            return told;
        }
        if (Read() is not (var read, true))
        {
            // What was told last stands until the worker has answered, and a listener is told then.
            return told;
        }
        told?.Dispose();
        told = read;
        stale = false;
        if (told is null)
        {
            peers.Clear();
            return null;
        }
        // One that is no more is let go: whoever still holds it is told that it is gone.
        foreach (ulong gone in new List<ulong>(peers.Keys))
        {
            if (told.Find(gone) < 0)
            {
                peers.Remove(gone);
            }
        }
        return told;
    }

    // What there is to tell, and whether that is known: a window with a worker that has still to answer does
    // not know it.
    private (Telling? Read, bool Heard) Read()
    {
        Telling? read = null;
        bool waits = false;
        guard("what a screen reader is told", () =>
        {
            QuorraWindow? open = window();
            read = open?.Tell();
            waits = open is not null && read is null;
        });
        unheard = waits;
        return (read, !waits);
    }

    /// <summary>
    /// After everything that can have changed the pages. Where nobody has asked about them this is one
    /// comparison with null, so that a page turns no slower for it.
    /// </summary>
    internal void Look()
    {
        if ((told is null && !unheard) || looking)
        {
            return;
        }
        bool stands = false;
        if (told is Telling last && !unheard)
        {
            guard("whether what a screen reader was told still holds", () => stands = window()?.StillTells(last) ?? false);
        }
        if (stands)
        {
            return;
        }
        stale = true;
        // Several changes come in one turn of the window, and a listener is told of them once.
        looking = area.DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            looking = false;
            guard("a screen reader told of a change", Tell);
        });
    }

    /// <summary>The window is closing.</summary>
    internal void Leave()
    {
        told?.Dispose();
        told = null;
        peers.Clear();
    }

    /// <summary>The peers of what stands in the element at <paramref name="index"/>, -1 for the area.</summary>
    internal List<AutomationPeer> In(Telling now, int index, AutomationPeer parent)
    {
        var found = new List<AutomationPeer>();
        foreach (int inner in now.In(index))
        {
            ElementPeer one = PeerOf(now, inner);
            one.SetParent(parent);
            found.Add(one);
        }
        return found;
    }

    /// <summary>The peer of the element at <paramref name="index"/>, the same one as long as it is there.</summary>
    internal ElementPeer PeerOf(Telling now, int index)
    {
        ulong id = now[index].id;
        if (!peers.TryGetValue(id, out ElementPeer? one))
        {
            one = new ElementPeer(this, id);
            peers[id] = one;
            // A screen reader can be given an element without having come down to it, as the focus is.
            nuint parent = now[index].parent;
            one.SetParent(parent < (nuint)index ? PeerOf(now, (int)parent) : Peer());
        }
        return one;
    }

    /// <summary>Whether the page itself has the keyboard, and no control over it.</summary>
    internal bool PageHasTheKeyboard =>
        area.XamlRoot is XamlRoot root && ReferenceEquals(Microsoft.UI.Xaml.Input.FocusManager.GetFocusedElement(root), area);

    /// <summary>The element the page's keyboard is at: the one the library says, or the page in view.</summary>
    internal int At(Telling now)
    {
        if (now.Focus >= 0)
        {
            return now.Focus;
        }
        // A view of several pages has them all; the keyboard is at the one of which most is seen.
        int at = -1;
        double most = 0;
        foreach (int top in now.In(-1))
        {
            if (now[top].kind == Native.QUORRA_ACCESSIBLE_KIND_PAGE)
            {
                Rect seen = Seen(now, top);
                double room = seen.IsEmpty ? 0 : seen.Width * seen.Height;
                if (at < 0 || room > most)
                {
                    at = top;
                    most = room;
                }
            }
        }
        return at;
    }

    /// <summary>The control over the element at <paramref name="index"/>, null where the page draws it.</summary>
    internal Control? ControlOver(Telling now, int index) =>
        now.Is(index, Native.QUORRA_ACCESSIBLE_IS_ANNOTATION) ? control(now[index].number, now[index].generation) : null;

    /// <summary>A rectangle of the library's in the coordinates the area's own peer states its place in.</summary>
    /// <remarks>Those are the screen's. The place is read from the area's peer and the size from its share of
    /// the area, so that it holds on a display of any scale.</remarks>
    internal Rect OnTheScreen(double left, double top, double right, double bottom)
    {
        Rect own = Peer().GetBoundingRectangle();
        double pixels = scale();
        if (own.IsEmpty || pixels <= 0 || area.ActualWidth <= 0 || area.ActualHeight <= 0 || right < left || bottom < top)
        {
            return Rect.Empty;
        }
        double across = own.Width / (area.ActualWidth * pixels);
        double down = own.Height / (area.ActualHeight * pixels);
        return new Rect(own.X + (left * across), own.Y + (top * down), (right - left) * across, (bottom - top) * down);
    }

    /// <summary>A point of the screen in the library's device pixels.</summary>
    internal (double X, double Y) OnThePage(Point point)
    {
        Rect own = Peer().GetBoundingRectangle();
        double pixels = scale();
        return own.IsEmpty || own.Width <= 0 || own.Height <= 0
            ? (0, 0)
            : ((point.X - own.X) * area.ActualWidth * pixels / own.Width,
                (point.Y - own.Y) * area.ActualHeight * pixels / own.Height);
    }

    /// <summary>Where the element at <paramref name="index"/> is on the screen.</summary>
    internal unsafe Rect Place(Telling now, int index)
    {
        if (!now.Is(index, Native.QUORRA_ACCESSIBLE_IS_PLACED))
        {
            return Rect.Empty;
        }
        quorra_accessible_element one = now[index];
        return OnTheScreen(one.bounds[0], one.bounds[1], one.bounds[2], one.bounds[3]);
    }

    /// <summary>The part of it that is inside the area.</summary>
    internal Rect Seen(Telling now, int index)
    {
        Rect place = Place(now, index);
        if (!place.IsEmpty)
        {
            place.Intersect(Peer().GetBoundingRectangle());
        }
        return place;
    }

    /// <summary>The innermost element at a point of the screen, or -1.</summary>
    internal int Hit(Telling now, Point point)
    {
        int found = -1;
        for (int index = 0; index < now.Count; index++)
        {
            // What comes later stands in what came before it or is drawn over it.
            if (now.Is(index, Native.QUORRA_ACCESSIBLE_IS_PLACED) && !now.Is(index, Native.QUORRA_ACCESSIBLE_IS_REPEATED))
            {
                Rect place = Place(now, index);
                if (!place.IsEmpty && place.Contains(point))
                {
                    found = index;
                }
            }
        }
        return found;
    }

    /// <summary>Asks the library for a QUORRA_ACCESSIBLE_ACT_* with the element <paramref name="id"/>.</summary>
    /// <remarks>"IInvokeProvider::Invoke" is to return at once and without waiting for what it does, so it is
    /// done after the answer, with the element as it is by then.</remarks>
    internal void Ask(ulong id, uint act, string what) => area.DispatcherQueue.TryEnqueue(() => commit(what, open =>
    {
        if (Now() is Telling now && now.Find(id) is int index and >= 0)
        {
            open.Do(now, index, act);
        }
    }));

    /// <summary>The keyboard to the element at <paramref name="index"/>: to the control over it, or to the page.</summary>
    internal void GiveTheKeyboard(Telling now, int index)
    {
        if (ControlOver(now, index) is Control over)
        {
            over.Focus(FocusState.Programmatic);
            return;
        }
        area.Focus(FocusState.Programmatic);
    }

    // What changed, to whoever listens for it.
    private void Tell()
    {
        if (peer is null || (told is null && !unheard))
        {
            return;
        }
        bool listens = AutomationPeer.ListenerExists(AutomationEvents.StructureChanged);
        bool follows = AutomationPeer.ListenerExists(AutomationEvents.AutomationFocusChanged);
        if (!listens && !follows)
        {
            // Whoever asks next is answered with the pages as they are then.
            return;
        }
        if (Read() is not (var read, true))
        {
            return;
        }
        Telling? was = told;
        bool others = read is null || was is null || !read.HasTheElementsOf(was);
        // The old one is let go in Now, which everything that answers goes through.
        told = read;
        stale = false;
        was?.Dispose();
        if (read is null)
        {
            peers.Clear();
        }
        if (others && listens)
        {
            peer.RaiseStructureChangedEvent(AutomationStructureChangeType.ChildrenInvalidated, null);
        }
        if (follows && read is not null && PageHasTheKeyboard && At(read) is int at and >= 0)
        {
            ulong id = read[at].id;
            if (said != id)
            {
                said = id;
                PeerOf(read, at).RaiseAutomationEvent(AutomationEvents.AutomationFocusChanged);
            }
        }
    }

    // The area: a pane with the pages in it, then the controls, the notes and what lies over them.
    private sealed partial class AreaPeer(PageArea area, PageTelling telling) : FrameworkElementAutomationPeer(area)
    {
        protected override AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Pane;

        protected override string GetClassNameCore() => nameof(PageArea);

        // It is the page that has the keyboard, and is heard to.
        protected override string GetNameCore() =>
            telling.Now() is Telling now && telling.At(now) is int at and >= 0
                ? now.Text(at, Native.QUORRA_ACCESSIBLE_NAME) ?? string.Empty
                : string.Empty;

        protected override IList<AutomationPeer> GetChildrenCore()
        {
            List<AutomationPeer> all = telling.Now() is Telling now ? telling.In(now, -1, this) : new();
            if (base.GetChildrenCore() is IList<AutomationPeer> over)
            {
                all.AddRange(over);
            }
            return all;
        }

        protected override object GetFocusedElementCore()
        {
            if (telling.PageHasTheKeyboard && telling.Now() is Telling now && telling.At(now) is int at and >= 0)
            {
                return telling.PeerOf(now, at);
            }
            return this;
        }

        protected override object GetElementFromPointCore(Point pointInWindowCoordinates)
        {
            if (telling.Now() is Telling now && telling.Hit(now, pointInWindowCoordinates) is int at and >= 0)
            {
                return telling.PeerOf(now, at);
            }
            return this;
        }
    }
}

/// <summary>One element of the pages.</summary>
/// <remarks>Its <paramref name="id"/> finds it in each reading, so a screen reader that holds it holds the same
/// thing after the page has moved; where it is gone it has no name and no place.</remarks>
internal sealed partial class ElementPeer(PageTelling telling, ulong id) : AutomationPeer,
    IInvokeProvider, IValueProvider, IToggleProvider, ISelectionProvider, ISelectionItemProvider, IScrollItemProvider,
    IGridProvider, ITableProvider, IGridItemProvider, ITableItemProvider
{
    /// <summary>The element's own number.</summary>
    internal ulong Id => id;

    /// <summary>What hands a peer to UI Automation, which a peer alone can do.</summary>
    internal IRawElementProviderSimple Provider(AutomationPeer other) => ProviderFromPeer(other);

    /// <summary>What UI Automation gives back, as a peer.</summary>
    internal AutomationPeer? Peer(IRawElementProviderSimple other) => PeerFromProvider(other);

    private (Telling Now, int Index)? Here =>
        telling.Now() is Telling now && now.Find(id) is int index and >= 0 ? (now, index) : null;

    private uint Kind => Here is var (now, index) ? now[index].kind : Native.QUORRA_ACCESSIBLE_KIND_GROUP;

    private bool Is(uint flag) => Here is var (now, index) && now.Is(index, flag);

    private string Text(uint part) => Here is var (now, index) ? now.Text(index, part) ?? string.Empty : string.Empty;

    // The peer of the control that stands over this one, which has the keyboard and what is typed.
    private AutomationPeer? Over => Here is var (now, index) && telling.ControlOver(now, index) is Control control
        ? FrameworkElementAutomationPeer.CreatePeerForElement(control)
        : null;

    /// <inheritdoc/>
    protected override AutomationControlType GetAutomationControlTypeCore() => Kind switch
    {
        Native.QUORRA_ACCESSIBLE_KIND_PAGE => AutomationControlType.Document,
        Native.QUORRA_ACCESSIBLE_KIND_STATUS => AutomationControlType.StatusBar,
        Native.QUORRA_ACCESSIBLE_KIND_HEADING or Native.QUORRA_ACCESSIBLE_KIND_PARAGRAPH
            or Native.QUORRA_ACCESSIBLE_KIND_WORDS => AutomationControlType.Text,
        Native.QUORRA_ACCESSIBLE_KIND_LINK => AutomationControlType.Hyperlink,
        Native.QUORRA_ACCESSIBLE_KIND_PICTURE or Native.QUORRA_ACCESSIBLE_KIND_FORMULA => AutomationControlType.Image,
        Native.QUORRA_ACCESSIBLE_KIND_LIST or Native.QUORRA_ACCESSIBLE_KIND_LIST_BOX => AutomationControlType.List,
        Native.QUORRA_ACCESSIBLE_KIND_LIST_ITEM or Native.QUORRA_ACCESSIBLE_KIND_CHOICE => AutomationControlType.ListItem,
        Native.QUORRA_ACCESSIBLE_KIND_TABLE => AutomationControlType.Table,
        Native.QUORRA_ACCESSIBLE_KIND_ROW or Native.QUORRA_ACCESSIBLE_KIND_CELL => AutomationControlType.DataItem,
        Native.QUORRA_ACCESSIBLE_KIND_ROW_HEADER or Native.QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER =>
            AutomationControlType.HeaderItem,
        Native.QUORRA_ACCESSIBLE_KIND_BUTTON => AutomationControlType.Button,
        Native.QUORRA_ACCESSIBLE_KIND_CHECK_BOX => AutomationControlType.CheckBox,
        Native.QUORRA_ACCESSIBLE_KIND_RADIO_BUTTON => AutomationControlType.RadioButton,
        Native.QUORRA_ACCESSIBLE_KIND_TEXT_FIELD or Native.QUORRA_ACCESSIBLE_KIND_PASSWORD => AutomationControlType.Edit,
        Native.QUORRA_ACCESSIBLE_KIND_COMBO_BOX => AutomationControlType.ComboBox,
        _ => AutomationControlType.Group,
    };

    /// <inheritdoc/>
    protected override AutomationHeadingLevel GetHeadingLevelCore() =>
        Here is var (now, index) && now[index].kind == Native.QUORRA_ACCESSIBLE_KIND_HEADING
            ? AutomationHeadingLevel.Level1 + (int)(Math.Clamp(now[index].level, 1u, 9u) - 1)
            : AutomationHeadingLevel.None;

    /// <inheritdoc/>
    protected override string GetNameCore() => Text(Native.QUORRA_ACCESSIBLE_NAME);

    /// <inheritdoc/>
    protected override string GetHelpTextCore() => Text(Native.QUORRA_ACCESSIBLE_DESCRIPTION);

    /// <inheritdoc/>
    protected override string GetClassNameCore() => "PageElement";

    /// <inheritdoc/>
    protected override string GetAutomationIdCore() => $"page-{id:x}";

    /// <inheritdoc/>
    protected override int GetCultureCore()
    {
        string language = Text(Native.QUORRA_ACCESSIBLE_LANGUAGE);
        if (language.Length == 0)
        {
            return 0;
        }
        try
        {
            // A language Windows has no number for answers 0x1000, which says nothing.
            int number = CultureInfo.GetCultureInfo(language).LCID;
            return number == 0x1000 ? 0 : number;
        }
        catch (CultureNotFoundException)
        {
            // The document names a language that is none.
            return 0;
        }
    }

    /// <inheritdoc/>
    protected override Rect GetBoundingRectangleCore() => Here is var (now, index) ? telling.Place(now, index) : Rect.Empty;

    /// <inheritdoc/>
    protected override Point GetClickablePointCore()
    {
        Rect seen = Here is var (now, index) ? telling.Seen(now, index) : Rect.Empty;
        return seen.IsEmpty ? new Point(double.NaN, double.NaN) : new Point(seen.X + (seen.Width / 2), seen.Y + (seen.Height / 2));
    }

    /// <inheritdoc/>
    protected override bool IsOffscreenCore()
    {
        Rect seen = Here is var (now, index) ? telling.Seen(now, index) : Rect.Empty;
        return seen.IsEmpty || seen.Width <= 0 || seen.Height <= 0;
    }

    /// <inheritdoc/>
    protected override bool IsControlElementCore() => true;

    /// <summary>Words that are already in the name of what they stand in are not read a second time.</summary>
    protected override bool IsContentElementCore() => !Is(Native.QUORRA_ACCESSIBLE_IS_REPEATED);

    /// <inheritdoc/>
    protected override bool IsEnabledCore() => Over?.IsEnabled() ?? true;

    /// <inheritdoc/>
    protected override bool IsPasswordCore() => Kind == Native.QUORRA_ACCESSIBLE_KIND_PASSWORD;

    /// <inheritdoc/>
    protected override bool IsRequiredForFormCore() => Is(Native.QUORRA_ACCESSIBLE_IS_REQUIRED);

    /// <inheritdoc/>
    protected override bool IsKeyboardFocusableCore() =>
        Kind == Native.QUORRA_ACCESSIBLE_KIND_PAGE || Is(Native.QUORRA_ACCESSIBLE_IS_ANNOTATION);

    /// <inheritdoc/>
    protected override bool HasKeyboardFocusCore() => Over?.HasKeyboardFocus()
        ?? (Here is var (now, index) && telling.PageHasTheKeyboard && telling.At(now) == index);

    /// <inheritdoc/>
    protected override void SetFocusCore()
    {
        if (Here is var (now, index))
        {
            telling.GiveTheKeyboard(now, index);
        }
    }

    /// <inheritdoc/>
    protected override IList<AutomationPeer> GetChildrenCore() =>
        Here is var (now, index) ? telling.In(now, index, this) : new List<AutomationPeer>();

    /// <inheritdoc/>
    protected override AutomationOrientation GetOrientationCore() => AutomationOrientation.None;

    /// <inheritdoc/>
    protected override object GetPatternCore(PatternInterface patternInterface)
    {
        if (Here is not var (now, index))
        {
            return null!;
        }
        // The control over a field is the field, with what is being typed into it.
        if (patternInterface != PatternInterface.ScrollItem && Over is AutomationPeer over)
        {
            // A box that is typed into keeps its Value pattern within XAML: its peer hands out none, though UI
            // Automation is given one for the box itself. So this answers for the box.
            return over.GetPattern(patternInterface)
                ?? (patternInterface == PatternInterface.Value && Box is not null ? this : null!);
        }
        uint kind = now[index].kind;
        bool inTable = now[index].table < (nuint)now.Count;
        bool given = patternInterface switch
        {
            PatternInterface.Invoke => now.Is(index, Native.QUORRA_ACCESSIBLE_IS_PRESSES)
                && !now.Is(index, Native.QUORRA_ACCESSIBLE_IS_TICKS),
            PatternInterface.Toggle => now.Is(index, Native.QUORRA_ACCESSIBLE_IS_TICKS)
                && kind != Native.QUORRA_ACCESSIBLE_KIND_RADIO_BUTTON,
            PatternInterface.Value => now.Text(index, ValuePart(kind)) is not null,
            PatternInterface.Selection => kind is Native.QUORRA_ACCESSIBLE_KIND_LIST_BOX
                or Native.QUORRA_ACCESSIBLE_KIND_COMBO_BOX,
            PatternInterface.SelectionItem => now.Is(index, Native.QUORRA_ACCESSIBLE_IS_CHOICE)
                || kind == Native.QUORRA_ACCESSIBLE_KIND_RADIO_BUTTON,
            PatternInterface.ScrollItem => now.Is(index, Native.QUORRA_ACCESSIBLE_IS_PLACED),
            PatternInterface.Grid or PatternInterface.Table => kind == Native.QUORRA_ACCESSIBLE_KIND_TABLE,
            PatternInterface.GridItem or PatternInterface.TableItem => inTable,
            _ => false,
        };
        if (given)
        {
            return this;
        }
        return patternInterface == PatternInterface.Text && kind == Native.QUORRA_ACCESSIBLE_KIND_PAGE
            ? new PageTextProvider(telling, this)
            : null!;
    }

    // "UI Automation Support for the Hyperlink Control Type": the value of a link is its address.
    private static uint ValuePart(uint kind) => kind == Native.QUORRA_ACCESSIBLE_KIND_LINK
        ? Native.QUORRA_ACCESSIBLE_ADDRESS
        : Native.QUORRA_ACCESSIBLE_VALUE;

    /// <inheritdoc/>
    public void Invoke() => telling.Ask(id, Native.QUORRA_ACCESSIBLE_ACT_PRESS, "something on the page pressed");

    /// <inheritdoc/>
    public void ScrollIntoView() => telling.Ask(id, Native.QUORRA_ACCESSIBLE_ACT_SHOW, "a place on the page shown");

    // The box over this field that is typed into, null where there is none.
    private Control? Box => Here is var (now, index) && telling.ControlOver(now, index) is Control box and (TextBox or PasswordBox)
        ? box
        : null;

    /// <summary>What the field holds, with what is being typed; a password is never told.</summary>
    public string Value => Box switch
    {
        TextBox box => box.Text,
        PasswordBox => throw new InvalidOperationException("A password is not read out."),
        _ => Text(ValuePart(Kind)),
    };

    /// <summary>Whether no words can be given to it: what the page draws itself takes none.</summary>
    public bool IsReadOnly => Box switch
    {
        TextBox box => box.IsReadOnly || !box.IsEnabled,
        PasswordBox box => !box.IsEnabled,
        _ => true,
    };

    /// <inheritdoc/>
    public void SetValue(string value)
    {
        if (IsReadOnly)
        {
            throw new InvalidOperationException("No words can be given to this field.");
        }
        if (Box is TextBox box)
        {
            box.Text = value;
        }
        else if (Box is PasswordBox hidden)
        {
            hidden.Password = value;
        }
    }

    /// <inheritdoc/>
    public ToggleState ToggleState => Is(Native.QUORRA_ACCESSIBLE_IS_NEITHER) ? ToggleState.Indeterminate
        : Is(Native.QUORRA_ACCESSIBLE_IS_TICKED) ? ToggleState.On : ToggleState.Off;

    /// <inheritdoc/>
    public void Toggle() => Invoke();

    /// <inheritdoc/>
    public bool CanSelectMultiple => Is(Native.QUORRA_ACCESSIBLE_IS_MANY);

    /// <inheritdoc/>
    public bool IsSelectionRequired => false;

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetSelection() => Here is var (now, index)
        ? Inside(now, index, inner => now.Is(inner, Native.QUORRA_ACCESSIBLE_IS_CHOSEN))
        : [];

    /// <inheritdoc/>
    public bool IsSelected => Is(Native.QUORRA_ACCESSIBLE_IS_CHOSEN) || Is(Native.QUORRA_ACCESSIBLE_IS_TICKED);

    /// <inheritdoc/>
    public IRawElementProviderSimple SelectionContainer
    {
        get
        {
            if (Here is var (now, index) && now[index].parent < (nuint)index)
            {
                int parent = (int)now[index].parent;
                if (now[parent].kind is Native.QUORRA_ACCESSIBLE_KIND_LIST_BOX or Native.QUORRA_ACCESSIBLE_KIND_COMBO_BOX)
                {
                    return ProviderFromPeer(telling.PeerOf(now, parent));
                }
            }
            return null!;
        }
    }

    /// <inheritdoc/>
    public void Select()
    {
        if (!Is(Native.QUORRA_ACCESSIBLE_IS_PRESSES))
        {
            throw new InvalidOperationException("The page draws this, and it cannot be chosen.");
        }
        Invoke();
    }

    /// <inheritdoc/>
    public void AddToSelection() => Select();

    /// <inheritdoc/>
    public void RemoveFromSelection() => throw new InvalidOperationException("What is chosen on the page stays so until another is.");

    /// <inheritdoc/>
    public int RowCount => Extent(cell => cell.row + cell.row_span);

    /// <inheritdoc/>
    public int ColumnCount => Extent(cell => cell.column + cell.column_span);

    /// <inheritdoc/>
    public IRawElementProviderSimple GetItem(int row, int column)
    {
        if (row < 0 || column < 0 || row >= RowCount || column >= ColumnCount)
        {
            throw new ArgumentOutOfRangeException(row < 0 || row >= RowCount ? nameof(row) : nameof(column));
        }
        if (Here is var (now, index))
        {
            foreach (int cell in Cells(now, index))
            {
                if (Covers(now[cell], row, column))
                {
                    return ProviderFromPeer(telling.PeerOf(now, cell));
                }
            }
        }
        return null!;
    }

    /// <inheritdoc/>
    public RowOrColumnMajor RowOrColumnMajor => RowOrColumnMajor.RowMajor;

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetColumnHeaders() => Headers(Native.QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER, null);

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetRowHeaders() => Headers(Native.QUORRA_ACCESSIBLE_KIND_ROW_HEADER, null);

    /// <inheritdoc/>
    public int Row => Here is var (now, index) ? (int)now[index].row : 0;

    /// <inheritdoc/>
    public int Column => Here is var (now, index) ? (int)now[index].column : 0;

    /// <inheritdoc/>
    public int RowSpan => Here is var (now, index) ? (int)now[index].row_span : 1;

    /// <inheritdoc/>
    public int ColumnSpan => Here is var (now, index) ? (int)now[index].column_span : 1;

    /// <inheritdoc/>
    public IRawElementProviderSimple ContainingGrid =>
        Here is var (now, index) && now[index].table < (nuint)now.Count
            ? ProviderFromPeer(telling.PeerOf(now, (int)now[index].table))
            : null!;

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetColumnHeaderItems() => Here is var (now, index)
        ? Headers(Native.QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER, now[index])
        : [];

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetRowHeaderItems() => Here is var (now, index)
        ? Headers(Native.QUORRA_ACCESSIBLE_KIND_ROW_HEADER, now[index])
        : [];

    private static bool Covers(in quorra_accessible_element cell, int row, int column) =>
        (nuint)row >= cell.row && (nuint)row < cell.row + cell.row_span
        && (nuint)column >= cell.column && (nuint)column < cell.column + cell.column_span;

    private static List<int> Cells(Telling now, int table)
    {
        var cells = new List<int>();
        for (int index = table + 1; index < now.Count; index++)
        {
            if (now[index].table == (nuint)table)
            {
                cells.Add(index);
            }
        }
        return cells;
    }

    private int Extent(Func<quorra_accessible_element, nuint> end)
    {
        nuint most = 0;
        if (Here is var (now, index))
        {
            foreach (int cell in Cells(now, index))
            {
                most = Math.Max(most, end(now[cell]));
            }
        }
        return (int)Math.Min(most, int.MaxValue);
    }

    // The headers of a kind in this table, or those in the same rows or columns as `of`, one of its cells.
    private IRawElementProviderSimple[] Headers(uint kind, quorra_accessible_element? of)
    {
        if (Here is not var (now, index))
        {
            return [];
        }
        int table = of is quorra_accessible_element within ? (int)Math.Min(within.table, (nuint)now.Count) : index;
        var found = new List<IRawElementProviderSimple>();
        foreach (int cell in Cells(now, table))
        {
            quorra_accessible_element one = now[cell];
            bool beside = of is not quorra_accessible_element asked
                || (kind == Native.QUORRA_ACCESSIBLE_KIND_COLUMN_HEADER
                    ? one.column < asked.column + asked.column_span && asked.column < one.column + one.column_span
                        && one.row < asked.row
                    : one.row < asked.row + asked.row_span && asked.row < one.row + one.row_span
                        && one.column < asked.column);
            if (one.kind == kind && beside)
            {
                found.Add(ProviderFromPeer(telling.PeerOf(now, cell)));
            }
        }
        return found.ToArray();
    }

    private IRawElementProviderSimple[] Inside(Telling now, int index, Predicate<int> wanted)
    {
        var found = new List<IRawElementProviderSimple>();
        foreach (int inner in now.In(index))
        {
            if (wanted(inner))
            {
                found.Add(ProviderFromPeer(telling.PeerOf(now, inner)));
            }
        }
        return found.ToArray();
    }
}
