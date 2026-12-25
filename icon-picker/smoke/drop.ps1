<#
.SYNOPSIS
    Drags a file with the real mouse from a small window of its own onto another window, as Explorer would.
.DESCRIPTION
    Waits until nobody has used the mouse or keyboard for IdleSeconds, takes the mouse for about two seconds, then puts it back.
    Prints "dropped" with the effect the window accepted, or "busy" when the PC was in use the whole time.
#>
param(
    [Parameter(Mandatory)] [string] $WindowTitle,
    [Parameter(Mandatory)] [string] $Path,
    [int] $IdleSeconds = 45,
    [int] $WaitSeconds = 420
)

$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Collections.Specialized;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public static class FileDrag
{
    [StructLayout(LayoutKind.Sequential)] struct LastInput { public uint Size; public uint Time; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInput input);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string className, string title);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);

    const uint LeftDown = 2, LeftUp = 4, Move = 1, NoSizeMoveActivate = 0x13;

    public static double IdleSeconds()
    {
        var input = new LastInput { Size = 8 };
        GetLastInputInfo(ref input);
        return unchecked((uint)Environment.TickCount - input.Time) / 1000.0;
    }

    public static string Run(string title, string path)
    {
        SetProcessDpiAwarenessContext((IntPtr)(-4));
        var target = FindWindow(null, title);
        Rect rect;
        if (target == IntPtr.Zero || !GetWindowRect(target, out rect)) return "no window";
        SetWindowPos(target, (IntPtr)(-1), 0, 0, 0, 0, NoSizeMoveActivate);
        var start = Cursor.Position;
        var result = "not started";
        var source = new Form { Text = "Drag Source", TopMost = true, FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual,
            Location = new Point(rect.Left + 40, rect.Top + 80), Size = new Size(80, 80), BackColor = Color.SteelBlue, ShowInTaskbar = false };
        source.MouseDown += (sender, arguments) =>
        {
            var data = new DataObject();
            data.SetFileDropList(new StringCollection { path });
            result = "dropped " + source.DoDragDrop(data, DragDropEffects.Copy | DragDropEffects.Link);
            source.Close();
        };
        source.Shown += (sender, arguments) => new Thread(() =>
        {
            Thread.Sleep(200);
            Cursor.Position = new Point(rect.Left + 80, rect.Top + 120);
            mouse_event(LeftDown, 0, 0, 0, UIntPtr.Zero);
            Thread.Sleep(200);
            for (var step = 1; step <= 30; step++)
            {
                Cursor.Position = new Point(rect.Left + 80 + step * 12, rect.Top + 120 + step * 8);
                mouse_event(Move, 0, 0, 0, UIntPtr.Zero);
                Thread.Sleep(25);
            }
            mouse_event(LeftUp, 0, 0, 0, UIntPtr.Zero);
            Thread.Sleep(300);
            Cursor.Position = start;
            source.BeginInvoke(new Action(source.Close));
        }) { IsBackground = true }.Start();
        Application.Run(source);
        SetWindowPos(target, (IntPtr)(-2), 0, 0, 0, 0, NoSizeMoveActivate);
        return result;
    }
}
'@

$deadline = (Get-Date).AddSeconds($WaitSeconds)
while ([FileDrag]::IdleSeconds() -lt $IdleSeconds) {
    if ((Get-Date) -gt $deadline) { 'busy'; return }
    Start-Sleep -Milliseconds 500
}
[FileDrag]::Run($WindowTitle, $Path)
