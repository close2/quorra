// quorra.h's strip beside the page and what lies over the page for it, declared for .NET (ADR 11471). What
// each function does and when it refuses is the comment above its declaration in the header.

using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Quorra.Interop;

[StructLayout(LayoutKind.Sequential)]
internal struct quorra_signature_strip_line
{
    internal nuint points;
    internal float width;
    internal float dash;
    internal uint colour;
    internal uint closed;
}

internal static unsafe partial class Native
{
    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_window_signature_strip_read(
        nint window,
        [MarshalAs(UnmanagedType.U1)] bool dark,
        nint* read);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial void quorra_signature_strip_free(nint read);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_signature_strip_shape(nint read, float* width, byte* words, nuint* plates, nuint* over);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_signature_strip_shade(nint read, uint* dark, byte* has_place, float* quad);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_signature_strip_plate(nint read, nuint index, float* top, float* height, nuint* lines);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_signature_strip_text(
        nint read,
        uint part,
        nuint index,
        byte* @out,
        nuint cap,
        nuint* needed);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_signature_strip_line_read(
        nint read,
        uint of,
        nuint index,
        nuint line,
        quorra_signature_strip_line* drawn,
        float* points,
        nuint cap);

    [LibraryImport(Library, StringMarshalling = StringMarshalling.Utf8)]
    [UnmanagedCallConv(CallConvs = new[] { typeof(CallConvCdecl) })]
    internal static partial int quorra_window_signature_strip_press(nint window, nint read, nuint index);
}
