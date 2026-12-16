using System.ComponentModel;
using System.Diagnostics;
using Windows.Win32;
using Windows.Win32.UI.Shell;

namespace IconPicker.Core.Shell;

/// <summary>Tells Explorer that folder and shortcut icons changed.</summary>
public static class ShellNotifier
{
    public static unsafe void NotifyItemChanged(string itemPath)
    {
        fixed (char* itemPathPointer = itemPath)
        {
            PInvoke.SHChangeNotify(SHCNE_ID.SHCNE_UPDATEITEM, SHCNF_FLAGS.SHCNF_PATHW, itemPathPointer, null);
        }
    }

    /// <summary>Makes Explorer redraw icons it has already cached.</summary>
    public static unsafe void NotifyIconsChanged()
    {
        PInvoke.SHChangeNotify(SHCNE_ID.SHCNE_ASSOCCHANGED, SHCNF_FLAGS.SHCNF_IDLIST, null, null);
    }

    /// <summary>
    /// After an exe's own icon changed: Explorer redraws it, and ie4uinit refreshes Windows' icon cache, which shortcuts and the taskbar draw from.
    /// The cache can still hold the old icon until Explorer restarts.
    /// </summary>
    public static async Task RefreshExeIconAsync(string exePath)
    {
        NotifyItemChanged(exePath);
        NotifyIconsChanged();
        var refresherPath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "ie4uinit.exe");
        if (!File.Exists(refresherPath))
        {
            return;
        }
        try
        {
            using var refresher = Process.Start(new ProcessStartInfo(refresherPath, "-show") { CreateNoWindow = true, UseShellExecute = false });
            if (refresher is null)
            {
                return;
            }
            using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
            await refresher.WaitForExitAsync(timeout.Token).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is Win32Exception or OperationCanceledException or InvalidOperationException)
        {
            // Best effort: Explorer already got the notification.
        }
    }
}
