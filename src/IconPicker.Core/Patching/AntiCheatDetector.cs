using System.Security;

namespace IconPicker.Core.Patching;

/// <summary>Spots anti-cheat shipped with a game, whose online checks may flag a changed exe.</summary>
public static class AntiCheatDetector
{
    private const int SearchDepth = 2;

    /// <summary>File and folder names each anti-cheat ships, matched without case.</summary>
    private static readonly (string Name, string Product)[] Markers =
    [
        ("EasyAntiCheat", "Easy Anti-Cheat"),
        ("EasyAntiCheat_EOS_Setup.exe", "Easy Anti-Cheat"),
        ("EasyAntiCheat_x64.dll", "Easy Anti-Cheat"),
        ("start_protected_game.exe", "Easy Anti-Cheat"),
        ("BattlEye", "BattlEye"),
        ("BEService.exe", "BattlEye"),
        ("BEService_x64.exe", "BattlEye"),
        ("BEClient_x64.dll", "BattlEye"),
        ("EAAntiCheat.GameServiceLauncher.exe", "EA Anti-Cheat"),
        ("EAAntiCheat.Installer.exe", "EA Anti-Cheat"),
        ("PnkBstrA.exe", "PunkBuster"),
        ("PnkBstrB.exe", "PunkBuster"),
        ("GameGuard", "nProtect GameGuard"),
        ("XIGNCODE", "XIGNCODE3"),
        ("mhyprot2.sys", "mhyprot"),
        ("mhyprot3.sys", "mhyprot"),
    ];

    /// <summary>The anti-cheat found in the folder or up to two folders below it, or null.</summary>
    public static string? Detect(DirectoryInfo folder)
    {
        return Detect(folder, 0);
    }

    private static string? Detect(DirectoryInfo folder, int depth)
    {
        FileSystemInfo[] entries;
        try
        {
            entries = folder.GetFileSystemInfos();
        }
        catch (Exception exception) when (exception is UnauthorizedAccessException or IOException or SecurityException)
        {
            return null;
        }
        foreach (var entry in entries)
        {
            foreach (var (name, product) in Markers)
            {
                if (string.Equals(entry.Name, name, StringComparison.OrdinalIgnoreCase))
                {
                    return product;
                }
            }
        }
        if (depth >= SearchDepth)
        {
            return null;
        }
        foreach (var subFolder in entries.OfType<DirectoryInfo>().Where(subFolder => !subFolder.Attributes.HasFlag(FileAttributes.ReparsePoint)))
        {
            if (Detect(subFolder, depth + 1) is { } product)
            {
                return product;
            }
        }
        return null;
    }
}
