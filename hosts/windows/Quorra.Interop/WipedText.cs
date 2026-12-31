// How a string that may be a password crosses (ADR 11420): .NET's own way puts a short one on the stack, which
// is in every report of a crash, and gives a longer one back without wiping it.

using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.Marshalling;
using System.Security.Cryptography;
using System.Text;

namespace Quorra.Interop;

/// <summary>A string as NUL-terminated UTF-8 in memory of its own, wiped as soon as the call is over.</summary>
[CustomMarshaller(typeof(string), MarshalMode.ManagedToUnmanagedIn, typeof(WipedText))]
internal static unsafe class WipedText
{
    /// <summary>The bytes of <paramref name="managed"/>, null for none.</summary>
    public static byte* ConvertToUnmanaged(string? managed)
    {
        if (managed is null)
        {
            return null;
        }
        int length = Encoding.UTF8.GetByteCount(managed);
        var bytes = (byte*)NativeMemory.AllocZeroed(checked((nuint)length + 1));
        Encoding.UTF8.GetBytes(managed, new Span<byte>(bytes, length));
        return bytes;
    }

    /// <summary>Wipes them and gives the memory back.</summary>
    public static void Free(byte* unmanaged)
    {
        if (unmanaged is null)
        {
            return;
        }
        int length = MemoryMarshal.CreateReadOnlySpanFromNullTerminated(unmanaged).Length;
        CryptographicOperations.ZeroMemory(new Span<byte>(unmanaged, length));
        NativeMemory.Free(unmanaged);
    }
}
