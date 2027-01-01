// quorra.h's account of the pages for an assistive technology, declared for .NET (ADR 11634). What each
// function does and when it refuses is the comment above its declaration in the header.

using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Quorra.Interop;

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct quorra_accessible_element
{
    internal ulong id;
    internal nuint parent;
    internal uint kind;
    internal uint flags;
    internal uint level;
    internal uint number;
    internal uint generation;
    internal fixed float bounds[4];
    internal nuint text_from;
    internal nuint text_to;
    internal nuint table;
    internal nuint row;
    internal nuint column;
    internal nuint row_span;
    internal nuint column_span;
}

internal static unsafe partial class Native
{
    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_window_accessible_read(nint window, nint* read);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial void quorra_accessible_free(nint read);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_window_accessible_stands(nint window, nint read, byte* stands);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_accessible_count(nint read, nuint* count, nuint* focus);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_accessible_element_read(
        nint read,
        nuint index,
        quorra_accessible_element* element);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_accessible_text(
        nint read,
        nuint index,
        uint part,
        byte* @out,
        nuint cap,
        nuint* needed);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_accessible_characters(
        nint read,
        nuint index,
        uint* bytes,
        float* places,
        nuint cap,
        nuint* needed);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_accessible_starts(
        nint read,
        nuint index,
        uint unit,
        nuint* starts,
        nuint cap,
        nuint* needed);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_window_accessible_act(nint window, nint read, nuint index, uint act);
}
