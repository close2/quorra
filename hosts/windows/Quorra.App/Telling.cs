// One reading of everything the library tells of the pages for an assistive technology (quorra.h's
// quorra_accessible, ADR 11634): the elements as numbers, and their words as they are asked for.

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Quorra.Interop;

namespace Quorra.App;

/// <summary>What the pages were when they were read.</summary>
internal sealed unsafe class Telling : IDisposable
{
    private readonly quorra_accessible_element[] elements;
    private readonly Dictionary<ulong, int> byId = new();
    // The elements in each, and under -1 those that stand in none.
    private readonly Dictionary<int, List<int>> within = new();
    private readonly Dictionary<int, TextSpans> texts = new();
    private nint read;

    /// <summary>What <paramref name="read"/> holds, which this frees.</summary>
    internal Telling(nint read)
    {
        this.read = read;
        nuint count = 0;
        nuint focus = 0;
        Library.Check("quorra_accessible_count", Native.quorra_accessible_count(read, &count, &focus));
        Focus = focus < count ? (int)focus : -1;
        elements = new quorra_accessible_element[checked((int)count)];
        for (int index = 0; index < elements.Length; index++)
        {
            fixed (quorra_accessible_element* into = &elements[index])
            {
                Library.Check("quorra_accessible_element_read",
                    Native.quorra_accessible_element_read(read, (nuint)index, into));
            }
            byId[elements[index].id] = index;
            int parent = elements[index].parent < (nuint)index ? (int)elements[index].parent : -1;
            if (!within.TryGetValue(parent, out List<int>? beside))
            {
                within[parent] = beside = new List<int>();
            }
            beside.Add(index);
        }
    }

    /// <summary>The library's reading.</summary>
    internal nint Read => read;

    /// <summary>How many elements there are.</summary>
    internal int Count => elements.Length;

    /// <summary>The one the page's keyboard focus is on, or -1.</summary>
    internal int Focus { get; }

    /// <summary>The element at <paramref name="index"/>.</summary>
    internal ref readonly quorra_accessible_element this[int index] => ref elements[index];

    /// <summary>Where the element <paramref name="id"/> is, or -1 where it is no more.</summary>
    internal int Find(ulong id) => byId.TryGetValue(id, out int index) ? index : -1;

    /// <summary>What stands in the element at <paramref name="index"/>, or at the top under -1.</summary>
    internal IReadOnlyList<int> In(int index) => within.TryGetValue(index, out List<int>? found) ? found : Array.Empty<int>();

    /// <summary>Whether a QUORRA_ACCESSIBLE_IS_* holds of the element at <paramref name="index"/>.</summary>
    internal bool Is(int index, uint flag) => (elements[index].flags & flag) != 0;

    /// <summary>One of its texts, or null where it has no such one.</summary>
    internal string? Text(int index, uint part) => Library.ReadTextOrNone("quorra_accessible_text",
        (into, cap, needed) => Native.quorra_accessible_text(read, (nuint)index, part, into, cap, needed));

    /// <summary>The page the element at <paramref name="index"/> is on, itself where it is one, or -1.</summary>
    internal int PageOf(int index)
    {
        while (index >= 0 && elements[index].kind != Native.QUORRA_ACCESSIBLE_KIND_PAGE)
        {
            index = elements[index].parent < (nuint)index ? (int)elements[index].parent : -1;
        }
        return index;
    }

    /// <summary>The text of the page at <paramref name="page"/>.</summary>
    internal TextSpans Words(int page)
    {
        if (!texts.TryGetValue(page, out TextSpans? words))
        {
            string text = Text(page, Native.QUORRA_ACCESSIBLE_TEXT) ?? string.Empty;
            nuint count = 0;
            Sized("quorra_accessible_characters",
                Native.quorra_accessible_characters(read, (nuint)page, null, null, 0, &count));
            var bytes = new uint[checked((int)count)];
            var places = new float[checked(bytes.Length * 4)];
            if (count > 0)
            {
                fixed (uint* each = bytes)
                fixed (float* place = places)
                {
                    Library.Check("quorra_accessible_characters",
                        Native.quorra_accessible_characters(read, (nuint)page, each, place, count, &count));
                }
            }
            words = new TextSpans(text, bytes, places, Starts(page, Native.QUORRA_ACCESSIBLE_BY_WORD),
                Starts(page, Native.QUORRA_ACCESSIBLE_BY_LINE), Starts(page, Native.QUORRA_ACCESSIBLE_BY_PARAGRAPH));
            texts[page] = words;
        }
        return words;
    }

    /// <summary>Whether <paramref name="other"/> has the same elements, wherever they stand and whatever
    /// they hold.</summary>
    internal bool HasTheElementsOf(Telling other)
    {
        if (elements.Length != other.elements.Length)
        {
            return false;
        }
        for (int index = 0; index < elements.Length; index++)
        {
            ref readonly quorra_accessible_element now = ref elements[index];
            ref readonly quorra_accessible_element then = ref other.elements[index];
            if (now.id != then.id || now.kind != then.kind || now.parent != then.parent
                || now.text_from != then.text_from || now.text_to != then.text_to)
            {
                return false;
            }
        }
        return true;
    }

    /// <inheritdoc/>
    public void Dispose()
    {
        Native.quorra_accessible_free(read);
        read = 0;
    }

    private int[] Starts(int page, uint unit)
    {
        nuint count = 0;
        Sized("quorra_accessible_starts",
            Native.quorra_accessible_starts(read, (nuint)page, unit, null, 0, &count));
        var starts = new nuint[checked((int)count)];
        if (count > 0)
        {
            fixed (nuint* into = starts)
            {
                Library.Check("quorra_accessible_starts",
                    Native.quorra_accessible_starts(read, (nuint)page, unit, into, count, &count));
            }
        }
        return Array.ConvertAll(starts, start => checked((int)start));
    }

    // The first of two calls: a list with nothing in it is whole already.
    private static void Sized(string entryPoint, int status)
    {
        if (status != Native.QUORRA_BUFFER_TOO_SMALL)
        {
            Library.Check(entryPoint, status);
        }
    }
}

internal sealed unsafe partial class QuorraWindow
{
    /// <summary>Everything there is to tell of the pages now; null where a worker has still to say some of it,
    /// which a later look finds said.</summary>
    internal Telling? Tell()
    {
        nint read = 0;
        int status = Native.quorra_window_accessible_read(handle, &read);
        if (status == Native.QUORRA_NOT_YET)
        {
            return null;
        }
        Library.Check("quorra_window_accessible_read", status);
        return new Telling(read);
    }

    /// <summary>Whether <paramref name="told"/> is still what there is to tell.</summary>
    internal bool StillTells(Telling told)
    {
        byte stands = 0;
        Library.Check("quorra_window_accessible_stands",
            Native.quorra_window_accessible_stands(handle, told.Read, &stands));
        return stands != 0;
    }

    /// <summary>Does a QUORRA_ACCESSIBLE_ACT_* with an element, where it is still there.</summary>
    internal void Do(Telling told, int index, uint act) => Library.CheckStillThere("quorra_window_accessible_act",
        Native.quorra_window_accessible_act(handle, told.Read, (nuint)index, act));
}
