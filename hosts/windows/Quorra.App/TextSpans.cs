// A page's text as a screen reader moves through it: by character, word, line, paragraph, and all of it. The
// rules are those Microsoft states for a text range ("UI Automation Text Units", "ITextRangeProvider::Move",
// "ITextRangeProvider::MoveEndpointByUnit"), and the text and where its units begin are the library's
// (ADR 11635). Nothing here knows XAML, so Quorra.Chrome.Tests runs it.

using System;
using System.Collections.Generic;
using System.Text;

namespace Quorra.App;

/// <summary>What a range is moved and widened by.</summary>
internal enum SpanUnit
{
    /// <summary>What the page drew as one character.</summary>
    Character,

    /// <summary>A word with the white space after it.</summary>
    Word,

    /// <summary>A line.</summary>
    Line,

    /// <summary>A paragraph.</summary>
    Paragraph,

    /// <summary>The whole text, which is one page's.</summary>
    Whole,
}

/// <summary>A stretch of a page's characters, from the first to the one after the last.</summary>
internal readonly record struct Span(int From, int To);

/// <summary>A rectangle in device pixels of the page's area.</summary>
internal readonly record struct Box(double Left, double Top, double Right, double Bottom);

/// <summary>A page's text, its characters and the units they stand in.</summary>
internal sealed class TextSpans
{
    private readonly string text;
    // Where each character begins in the text, and the text's end.
    private readonly int[] offsets;
    private readonly float[] places;
    private readonly int[] words;
    private readonly int[] lines;
    private readonly int[] paragraphs;

    /// <summary>The text of a page.</summary>
    /// <param name="text">All of it.</param>
    /// <param name="bytes">How many bytes of its UTF-8 each character is.</param>
    /// <param name="places">Where each character is, four numbers each: left, top, right, bottom.</param>
    /// <param name="words">The characters the words begin at, rising.</param>
    /// <param name="lines">The characters the lines begin at.</param>
    /// <param name="paragraphs">The characters the paragraphs begin at.</param>
    internal TextSpans(string text, uint[] bytes, float[] places, int[] words, int[] lines, int[] paragraphs)
    {
        this.text = text;
        this.places = places;
        offsets = new int[bytes.Length + 1];
        int at = 0;
        for (int index = 0; index < bytes.Length; index++)
        {
            offsets[index] = at;
            long left = bytes[index];
            while (left > 0 && Rune.TryGetRuneAt(text, at, out Rune rune))
            {
                left -= rune.Utf8SequenceLength;
                at += rune.Utf16SequenceLength;
            }
        }
        offsets[^1] = at;
        this.words = Units(words);
        this.lines = Units(lines);
        this.paragraphs = Units(paragraphs);
    }

    /// <summary>How many characters there are.</summary>
    internal int Count => offsets.Length - 1;

    /// <summary>The whole text.</summary>
    internal Span Whole => new(0, Count);

    /// <summary>Whether <paramref name="other"/> is the same text in the same characters, wherever it stands.</summary>
    internal bool Says(TextSpans other) => text == other.text && offsets.AsSpan().SequenceEqual(other.offsets);

    /// <summary>The words of <paramref name="span"/>, no more than <paramref name="most"/> UTF-16 units of
    /// them, or all where that is -1.</summary>
    internal string Read(Span span, int most = -1)
    {
        int from = offsets[span.From];
        int length = offsets[span.To] - from;
        if (most >= 0 && length > most)
        {
            length = most;
            // Half of a character that takes two is no text.
            if (length > 0 && char.IsHighSurrogate(text[from + length - 1]))
            {
                length--;
            }
        }
        return text.Substring(from, length);
    }

    /// <summary>The whole units <paramref name="span"/> begins in: what ExpandToEnclosingUnit makes of it.</summary>
    internal Span Enclose(Span span, SpanUnit unit) => Count == 0 ? span : At(unit, Holding(unit, span.From));

    /// <summary>
    /// <paramref name="span"/> moved by <paramref name="count"/> units, and how many it did move: one of no
    /// length stays so, and any other is the unit it comes to.
    /// </summary>
    internal (Span Span, int Moved) Move(Span span, SpanUnit unit, int count)
    {
        if (Count == 0 || count == 0)
        {
            return (span, 0);
        }
        if (span.From == span.To)
        {
            (int at, int moved) = MoveEnd(span.From, unit, count);
            return (new Span(at, at), moved);
        }
        int stood = Holding(unit, span.From);
        int comes = (int)Math.Clamp((long)stood + count, 0, Many(unit) - 1);
        return (At(unit, comes), comes - stood);
    }

    /// <summary>One end of a range moved over the edges of <paramref name="count"/> units, and how many.</summary>
    internal (int At, int Moved) MoveEnd(int at, SpanUnit unit, int count)
    {
        if (Count == 0 || count == 0)
        {
            return (at, 0);
        }
        // The edges are where the units begin, and the end: an end inside a unit first goes to its edge.
        int holding = Holding(unit, at);
        bool onAnEdge = at == Count || Start(unit, holding) == at;
        int edge = at == Count ? Many(unit) : holding;
        int comes = count > 0
            ? (int)Math.Min((long)edge + count, Many(unit))
            : (int)Math.Max((long)edge + count + (onAnEdge ? 0 : 1), 0);
        int moved = comes - edge - (count < 0 && !onAnEdge ? 1 : 0);
        return (comes == Many(unit) ? Count : Start(unit, comes), moved);
    }

    /// <summary>The first, or the last, place of <paramref name="wanted"/> in <paramref name="within"/>.</summary>
    internal Span? Find(Span within, string wanted, bool backward, bool ignoreCase)
    {
        if (wanted.Length == 0)
        {
            return null;
        }
        StringComparison how = ignoreCase ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
        int from = offsets[within.From];
        string searched = Read(within);
        int found = backward ? searched.LastIndexOf(wanted, how) : searched.IndexOf(wanted, how);
        return found < 0 ? null : new Span(CharacterAt(from + found), CharacterAt(from + found + wanted.Length - 1) + 1);
    }

    /// <summary>Where <paramref name="span"/> is, a rectangle for each line of it that shows something.</summary>
    internal List<Box> Boxes(Span span)
    {
        var boxes = new List<Box>();
        if (span.From == span.To)
        {
            return boxes;
        }
        for (int line = Holding(SpanUnit.Line, span.From); line < lines.Length && lines[line] < span.To; line++)
        {
            Span whole = At(SpanUnit.Line, line);
            Box? box = null;
            for (int at = Math.Max(whole.From, span.From); at < Math.Min(whole.To, span.To); at++)
            {
                if (Place(at) is Box one)
                {
                    box = box is Box so
                        ? new Box(Math.Min(so.Left, one.Left), Math.Min(so.Top, one.Top),
                            Math.Max(so.Right, one.Right), Math.Max(so.Bottom, one.Bottom))
                        : one;
                }
            }
            if (box is Box shown)
            {
                boxes.Add(shown);
            }
        }
        return boxes;
    }

    /// <summary>The character nearest to a point, of no length where the page has none.</summary>
    internal Span Nearest(double x, double y)
    {
        int nearest = 0;
        double least = double.PositiveInfinity;
        for (int at = 0; at < Count; at++)
        {
            if (Place(at) is not Box box)
            {
                continue;
            }
            double across = Math.Max(0, Math.Max(box.Left - x, x - box.Right));
            double down = Math.Max(0, Math.Max(box.Top - y, y - box.Bottom));
            double away = (across * across) + (down * down);
            if (away < least)
            {
                least = away;
                nearest = at;
            }
        }
        return new Span(nearest, nearest);
    }

    // What divides two lines is as wide as nothing and is nowhere.
    private Box? Place(int at)
    {
        int first = at * 4;
        return places[first + 2] > places[first] && places[first + 3] > places[first + 1]
            ? new Box(places[first], places[first + 1], places[first + 2], places[first + 3])
            : null;
    }

    private int CharacterAt(int offset)
    {
        int found = Array.BinarySearch(offsets, 0, Count, offset);
        return found >= 0 ? found : Math.Max(0, ~found - 1);
    }

    // The units tile the text: what stands before the first of them belongs to it.
    private static int[] Units(int[] starts)
    {
        if (starts.Length == 0)
        {
            return [0];
        }
        int[] units = (int[])starts.Clone();
        units[0] = 0;
        return units;
    }

    private int Many(SpanUnit unit) => unit == SpanUnit.Character ? Count : Starts(unit)?.Length ?? 1;

    private int[]? Starts(SpanUnit unit) => unit switch
    {
        SpanUnit.Word => words,
        SpanUnit.Line => lines,
        SpanUnit.Paragraph => paragraphs,
        _ => null,
    };

    private int Start(SpanUnit unit, int index) =>
        unit == SpanUnit.Character ? index : Starts(unit) is int[] starts ? starts[index] : 0;

    private Span At(SpanUnit unit, int index) =>
        new(Start(unit, index), index + 1 < Many(unit) ? Start(unit, index + 1) : Count);

    // The unit a character is in; the end of the text is in the last.
    private int Holding(SpanUnit unit, int at)
    {
        if (unit == SpanUnit.Character)
        {
            return Math.Min(at, Count - 1);
        }
        if (Starts(unit) is not int[] starts)
        {
            return 0;
        }
        int found = Array.BinarySearch(starts, at);
        return found >= 0 ? found : ~found - 1;
    }
}
