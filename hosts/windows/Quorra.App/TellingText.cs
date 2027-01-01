// A page's text as UI Automation's Text pattern, which its Document control type demands ("UI Automation
// Support for the Document Control Type"): a screen reader reads it on from a place, by line, by word and by
// letter. Moving through it is TextSpans; here are its elements and its places (ADR 11635).

using System;
using System.Collections.Generic;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Automation.Provider;
using Microsoft.UI.Xaml.Automation.Text;
using Quorra.Interop;
using Windows.Foundation;

namespace Quorra.App;

/// <summary>The text of the page <paramref name="page"/>.</summary>
internal sealed partial class PageTextProvider(PageTelling telling, ElementPeer page) : ITextProvider
{
    /// <summary>The page's peer.</summary>
    internal ElementPeer Page => page;

    /// <summary>The pages as they are now and where this one is among them, or null where it is gone.</summary>
    internal (Telling Now, int Index)? Here =>
        telling.Now() is Telling now && now.Find(page.Id) is int index and >= 0 ? (now, index) : null;

    /// <summary>The text as it is now.</summary>
    internal TextSpans Words => Here is var (now, index) ? now.Words(index) : new TextSpans(string.Empty, [], [], [], [], []);

    /// <summary>The account of the pages it is from.</summary>
    internal PageTelling Telling => telling;

    /// <inheritdoc/>
    public ITextRangeProvider DocumentRange => Range(Words, Words.Whole);

    /// <summary>What is marked on the page is marked with the page's own keys and not through this.</summary>
    public SupportedTextSelection SupportedTextSelection => SupportedTextSelection.None;

    /// <inheritdoc/>
    public ITextRangeProvider[] GetSelection() => [];

    /// <inheritdoc/>
    public ITextRangeProvider[] GetVisibleRanges()
    {
        TextSpans words = Words;
        var ranges = new List<ITextRangeProvider>();
        Rect room = telling.Peer().GetBoundingRectangle();
        // Lines that follow one another are one range.
        Span? open = null;
        Span line = words.Enclose(new Span(0, 0), SpanUnit.Line);
        while (words.Count > 0)
        {
            bool seen = words.Boxes(line).Exists(box => Within(box, room));
            if (seen)
            {
                open = open is Span so ? so with { To = line.To } : line;
            }
            else if (open is Span whole)
            {
                ranges.Add(Range(words, whole));
                open = null;
            }
            (Span next, int moved) = words.Move(line, SpanUnit.Line, 1);
            if (moved == 0)
            {
                break;
            }
            line = next;
        }
        if (open is Span last)
        {
            ranges.Add(Range(words, last));
        }
        return ranges.ToArray();
    }

    /// <inheritdoc/>
    public ITextRangeProvider RangeFromChild(IRawElementProviderSimple childElement)
    {
        if (page.Peer(childElement) is ElementPeer child && Here is var (now, index)
            && now.Find(child.Id) is int inner and >= 0 && now.PageOf(inner) == index)
        {
            return Range(now.Words(index), new Span((int)now[inner].text_from, (int)now[inner].text_to));
        }
        throw new ArgumentException("That is not on this page.", nameof(childElement));
    }

    /// <inheritdoc/>
    public ITextRangeProvider RangeFromPoint(Point screenLocation)
    {
        TextSpans words = Words;
        (double x, double y) = telling.OnThePage(screenLocation);
        return Range(words, words.Nearest(x, y));
    }

    private bool Within(Box box, Rect room)
    {
        Rect place = telling.OnTheScreen(box.Left, box.Top, box.Right, box.Bottom);
        if (!place.IsEmpty)
        {
            place.Intersect(room);
        }
        return !place.IsEmpty && place.Width > 0 && place.Height > 0;
    }

    private PageTextRange Range(TextSpans words, Span span) => new(this, words, span);
}

/// <summary>A stretch of a page's text.</summary>
/// <remarks>It keeps the text it was made from, so that it reads the same words for as long as it is held;
/// where they are it asks of the page as it is now, and they are nowhere once the page says something else.</remarks>
internal sealed partial class PageTextRange : ITextRangeProvider
{
    // The numbers UI Automation gives the attributes answered here and the styles of a heading
    // ("Text Attribute Identifiers", "Style Identifiers").
    private const int CultureAttribute = 40004;
    private const int IsReadOnlyAttribute = 40015;
    private const int StyleIdAttribute = 40034;
    private const int FirstHeadingStyle = 70001;

    private readonly PageTextProvider provider;
    private readonly TextSpans words;
    private Span span;

    /// <summary>The characters <paramref name="span"/> of <paramref name="words"/>.</summary>
    internal PageTextRange(PageTextProvider provider, TextSpans words, Span span)
    {
        this.provider = provider;
        this.words = words;
        this.span = span;
    }

    /// <inheritdoc/>
    public ITextRangeProvider Clone() => new PageTextRange(provider, words, span);

    /// <inheritdoc/>
    public bool Compare(ITextRangeProvider textRangeProvider) =>
        textRangeProvider is PageTextRange other && OfThis(other) && other.span == span;

    /// <inheritdoc/>
    public int CompareEndpoints(
        TextPatternRangeEndpoint endpoint, ITextRangeProvider textRangeProvider, TextPatternRangeEndpoint targetEndpoint) =>
        End(endpoint) - Same(textRangeProvider).End(targetEndpoint);

    /// <inheritdoc/>
    public void ExpandToEnclosingUnit(TextUnit unit) => span = words.Enclose(span, UnitOf(unit));

    /// <summary>None of the attributes is sought: a heading is found as an element.</summary>
    public ITextRangeProvider FindAttribute(int attributeId, object value, bool backward) => null!;

    /// <inheritdoc/>
    public ITextRangeProvider FindText(string text, bool backward, bool ignoreCase) =>
        words.Find(span, text, backward, ignoreCase) is Span found ? new PageTextRange(provider, words, found) : null!;

    /// <inheritdoc/>
    public object GetAttributeValue(int attributeId)
    {
        switch (attributeId)
        {
            case IsReadOnlyAttribute:
                return true;
            case CultureAttribute:
                return Enclosing().GetCulture();
            case StyleIdAttribute when Around() is var (now, index):
                for (int at = index; at >= 0; at = now[at].parent < (nuint)at ? (int)now[at].parent : -1)
                {
                    if (now[at].kind == Native.QUORRA_ACCESSIBLE_KIND_HEADING)
                    {
                        return FirstHeadingStyle + (int)(Math.Clamp(now[at].level, 1u, 9u) - 1);
                    }
                }
                return null!;
            default:
                return null!;
        }
    }

    /// <inheritdoc/>
    public void GetBoundingRectangles(out double[] returnValue)
    {
        var all = new List<double>();
        if (provider.Words.Says(words))
        {
            Rect room = provider.Telling.Peer().GetBoundingRectangle();
            foreach (Box box in provider.Words.Boxes(span))
            {
                // "ITextRangeProvider::GetBoundingRectangles": a line that is not on the screen has none.
                Rect place = provider.Telling.OnTheScreen(box.Left, box.Top, box.Right, box.Bottom);
                if (!place.IsEmpty)
                {
                    place.Intersect(room);
                }
                if (!place.IsEmpty && place.Width > 0 && place.Height > 0)
                {
                    all.AddRange(new double[] { place.X, place.Y, place.Width, place.Height });
                }
            }
        }
        returnValue = all.ToArray();
    }

    /// <inheritdoc/>
    public IRawElementProviderSimple GetEnclosingElement() => provider.Page.Provider(Enclosing());

    /// <inheritdoc/>
    public string GetText(int maxLength) => words.Read(span, maxLength);

    /// <inheritdoc/>
    public int Move(TextUnit unit, int count)
    {
        (span, int moved) = words.Move(span, UnitOf(unit), count);
        return moved;
    }

    /// <inheritdoc/>
    public int MoveEndpointByUnit(TextPatternRangeEndpoint endpoint, TextUnit unit, int count)
    {
        (int at, int moved) = words.MoveEnd(End(endpoint), UnitOf(unit), count);
        Put(endpoint, at);
        return moved;
    }

    /// <inheritdoc/>
    public void MoveEndpointByRange(
        TextPatternRangeEndpoint endpoint, ITextRangeProvider textRangeProvider, TextPatternRangeEndpoint targetEndpoint) =>
        Put(endpoint, Same(textRangeProvider).End(targetEndpoint));

    /// <inheritdoc/>
    public void Select() => throw Unmarked();

    /// <inheritdoc/>
    public void AddToSelection() => throw Unmarked();

    /// <inheritdoc/>
    public void RemoveFromSelection() => throw Unmarked();

    /// <inheritdoc/>
    public void ScrollIntoView(bool alignToTop)
    {
        // The smallest thing the words stand in is brought into view, which the library can find again.
        if (Around() is var (now, index))
        {
            provider.Telling.Ask(now[index].id, Native.QUORRA_ACCESSIBLE_ACT_SHOW, "a place on the page shown");
        }
    }

    /// <inheritdoc/>
    public IRawElementProviderSimple[] GetChildren()
    {
        var found = new List<IRawElementProviderSimple>();
        if (Around() is var (now, index))
        {
            foreach (int inner in now.In(index))
            {
                // One without words of its own has no length, and is in the range where it begins in it.
                int from = (int)now[inner].text_from;
                int to = (int)now[inner].text_to;
                if (!now.Is(inner, Native.QUORRA_ACCESSIBLE_IS_REPEATED) && from >= span.From && to <= span.To
                    && (from < span.To || from == to))
                {
                    found.Add(provider.Page.Provider(provider.Telling.PeerOf(now, inner)));
                }
            }
        }
        return found.ToArray();
    }

    private static InvalidOperationException Unmarked() => new("Words are marked on the page with its own keys, and not this way.");

    // "UI Automation Text Units": a unit that is not kept apart is the next larger one that is.
    private static SpanUnit UnitOf(TextUnit unit) => unit switch
    {
        TextUnit.Character => SpanUnit.Character,
        TextUnit.Format or TextUnit.Word => SpanUnit.Word,
        TextUnit.Line => SpanUnit.Line,
        TextUnit.Paragraph => SpanUnit.Paragraph,
        _ => SpanUnit.Whole,
    };

    private bool OfThis(PageTextRange other) => other.provider.Page.Id == provider.Page.Id && other.words.Says(words);

    private PageTextRange Same(ITextRangeProvider other) => other is PageTextRange range && OfThis(range)
        ? range
        : throw new ArgumentException("That is a range of another text.", nameof(other));

    private int End(TextPatternRangeEndpoint endpoint) => endpoint == TextPatternRangeEndpoint.Start ? span.From : span.To;

    // An end moved past the other takes it with it ("ITextRangeProvider::MoveEndpointByUnit").
    private void Put(TextPatternRangeEndpoint endpoint, int at) => span = endpoint == TextPatternRangeEndpoint.Start
        ? new Span(at, Math.Max(at, span.To))
        : new Span(Math.Min(at, span.From), at);

    private AutomationPeer Enclosing() =>
        Around() is var (now, index) ? provider.Telling.PeerOf(now, index) : provider.Page;

    // The innermost element all of the range is in, or null where the page says something else by now.
    private (Telling Now, int Index)? Around()
    {
        if (provider.Here is not var (now, page) || !now.Words(page).Says(words))
        {
            return null;
        }
        int found = page;
        for (bool deeper = true; deeper;)
        {
            deeper = false;
            foreach (int inner in now.In(found))
            {
                int from = (int)now[inner].text_from;
                int to = (int)now[inner].text_to;
                if (to > from && from <= span.From && span.To <= to && !now.Is(inner, Native.QUORRA_ACCESSIBLE_IS_REPEATED)
                    && (span.From < to || span.From == span.To))
                {
                    found = inner;
                    deeper = true;
                    break;
                }
            }
        }
        return (now, found);
    }
}
