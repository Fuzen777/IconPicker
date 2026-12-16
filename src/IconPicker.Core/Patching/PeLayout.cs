namespace IconPicker.Core.Patching;

/// <summary>
/// Where an executable's parts sit in its file: the end of its sections, and its Authenticode signature, which Windows keeps after them.
/// Read to tell whether an .exe is signed, and whether it carries data appended after its sections, which Windows' resource editor would drop.
/// </summary>
/// <param name="ImageEnd">Where the last section ends in the file.</param>
/// <param name="CertificateOffset">Where the signature starts, or 0 when the file is not signed.</param>
/// <param name="CertificateSize">The signature's size, or 0.</param>
/// <param name="SecurityDirectoryOffset">Where the header entry pointing at the signature sits in the file.</param>
/// <param name="HasAppendedData">Something other than the signature follows the sections: a single-file .NET app's bundle, a game's packed data, an installer's payload.</param>
internal sealed record PeLayout(long ImageEnd, long CertificateOffset, int CertificateSize, long SecurityDirectoryOffset, bool HasAppendedData)
{
    /// <summary>Appended bytes up to this size are checked for content; anything larger is data the app needs.</summary>
    private const int PaddingCheckLimit = 64 * 1024;

    private const int SecurityDirectoryIndex = 4;

    public bool IsSigned => CertificateSize > 0;

    /// <summary>The file's layout, or null when it isn't a Windows executable.</summary>
    public static PeLayout? Read(string filePath)
    {
        try
        {
            using var file = new FileStream(filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            return Read(file);
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException or EndOfStreamException)
        {
            return null;
        }
    }

    private static PeLayout? Read(FileStream file)
    {
        var reader = new BinaryReader(file);
        if (file.Length < 0x40 || reader.ReadUInt16() != 0x5A4D)
        {
            return null;
        }
        file.Position = 0x3C;
        var peHeaderOffset = reader.ReadInt32();
        if (peHeaderOffset <= 0 || peHeaderOffset + 24 > file.Length)
        {
            return null;
        }
        file.Position = peHeaderOffset;
        if (reader.ReadUInt32() != 0x00004550)
        {
            return null;
        }
        file.Position = peHeaderOffset + 6;
        int sectionCount = reader.ReadUInt16();
        file.Position = peHeaderOffset + 20;
        int optionalHeaderSize = reader.ReadUInt16();
        var optionalHeaderOffset = peHeaderOffset + 24L;
        file.Position = optionalHeaderOffset;
        var magic = reader.ReadUInt16();
        var isPe32Plus = magic switch
        {
            0x10B => false,
            0x20B => true,
            _ => (bool?)null,
        };
        if (isPe32Plus is null)
        {
            return null;
        }
        var directoryCountOffset = optionalHeaderOffset + (isPe32Plus.Value ? 108 : 92);
        file.Position = directoryCountOffset;
        var directoryCount = reader.ReadUInt32();
        var securityDirectoryOffset = directoryCountOffset + 4 + (SecurityDirectoryIndex * 8);
        long certificateOffset = 0;
        var certificateSize = 0;
        if (directoryCount > SecurityDirectoryIndex && securityDirectoryOffset + 8 <= optionalHeaderOffset + optionalHeaderSize)
        {
            file.Position = securityDirectoryOffset;
            // Unlike the other directories, the signature's is a file offset, not an address in memory.
            certificateOffset = reader.ReadUInt32();
            certificateSize = reader.ReadInt32();
            if (certificateOffset <= 0 || certificateSize <= 0 || certificateOffset + certificateSize > file.Length)
            {
                certificateOffset = 0;
                certificateSize = 0;
            }
        }

        long imageEnd = 0;
        var sectionTableOffset = optionalHeaderOffset + optionalHeaderSize;
        for (var i = 0; i < sectionCount; i++)
        {
            file.Position = sectionTableOffset + (i * 40) + 16;
            var rawSize = reader.ReadUInt32();
            var rawPointer = reader.ReadUInt32();
            if (rawSize > 0)
            {
                imageEnd = Math.Max(imageEnd, (long)rawPointer + rawSize);
            }
        }
        if (imageEnd == 0 || imageEnd > file.Length)
        {
            return null;
        }
        var hasAppendedData = HasContentOutside(file, imageEnd, file.Length, certificateOffset, certificateSize);
        return new PeLayout(imageEnd, certificateOffset, certificateSize, securityDirectoryOffset, hasAppendedData);
    }

    /// <summary>Whether bytes from <paramref name="start"/> to <paramref name="end"/>, besides the signature, hold anything but zero padding.</summary>
    private static bool HasContentOutside(FileStream file, long start, long end, long certificateOffset, int certificateSize)
    {
        var ranges = new List<(long Start, long End)>();
        if (certificateSize > 0 && certificateOffset >= start)
        {
            ranges.Add((start, certificateOffset));
            ranges.Add((certificateOffset + certificateSize, end));
        }
        else
        {
            ranges.Add((start, end));
        }
        var buffer = new byte[8192];
        foreach (var (rangeStart, rangeEnd) in ranges.Where(range => range.End > range.Start))
        {
            if (rangeEnd - rangeStart > PaddingCheckLimit)
            {
                return true;
            }
            file.Position = rangeStart;
            var remaining = rangeEnd - rangeStart;
            while (remaining > 0)
            {
                var read = file.Read(buffer, 0, (int)Math.Min(buffer.Length, remaining));
                if (read == 0)
                {
                    break;
                }
                if (buffer.AsSpan(0, read).ContainsAnyExcept((byte)0))
                {
                    return true;
                }
                remaining -= read;
            }
        }
        return false;
    }

    /// <summary>Takes the signature off a copy of the file: clears the header entry pointing at it and cuts it from the end, as signtool remove does. A changed file's signature is broken anyway, and Windows' resource editor expects none.</summary>
    public void RemoveSignature(string filePath)
    {
        if (!IsSigned)
        {
            return;
        }
        using var file = new FileStream(filePath, FileMode.Open, FileAccess.ReadWrite, FileShare.None);
        file.Position = SecurityDirectoryOffset;
        file.Write(new byte[8]);
        if (CertificateOffset + CertificateSize >= file.Length - 8)
        {
            file.SetLength(CertificateOffset);
        }
    }
}
