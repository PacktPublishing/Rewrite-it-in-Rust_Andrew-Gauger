# Win32 helpers shared by Capture-CairnScreens.ps1 and DialogWatcher.ps1:
# find a process's windows, capture them to a PNG (even when covered by other
# windows), and fill in / click dialogs without needing keyboard focus.

if (-not ([System.Management.Automation.PSTypeName]'CairnWin').Type) {
    Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

public static class CairnWin {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }

    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, string l);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool repaint);
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();

    // Visible top-level windows of a process, top of the z-order first
    public static List<IntPtr> TopWindows(uint pid) {
        var list = new List<IntPtr>();
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && IsWindowVisible(h)) {
                RECT r; GetWindowRect(h, out r);
                if (r.R - r.L > 4 && r.B - r.T > 4) list.Add(h);
            }
            return true;
        }, IntPtr.Zero);
        return list;
    }

    public static List<IntPtr> Children(IntPtr parent) {
        var list = new List<IntPtr>();
        EnumChildWindows(parent, (h, l) => { list.Add(h); return true; }, IntPtr.Zero);
        return list;
    }

    public static uint ProcessOf(IntPtr h) { uint p; GetWindowThreadProcessId(h, out p); return p; }

    public static string Text(IntPtr h) { var sb = new StringBuilder(512); GetWindowText(h, sb, 512); return sb.ToString(); }
    public static string Class(IntPtr h) { var sb = new StringBuilder(256); GetClassName(h, sb, 256); return sb.ToString(); }

    // Visible bounds (without the invisible resize border Windows 10 adds)
    public static RECT Bounds(IntPtr h) {
        RECT r;
        if (DwmGetWindowAttribute(h, 9, out r, Marshal.SizeOf(typeof(RECT))) != 0) GetWindowRect(h, out r);
        return r;
    }

    // Render the windows (bottom to top) into one image cropped to their combined bounds
    public static Bitmap Capture(List<IntPtr> topFirst) {
        if (topFirst.Count == 0) return null;
        RECT u = Bounds(topFirst[0]);
        foreach (var h in topFirst) {
            RECT b = Bounds(h);
            u.L = Math.Min(u.L, b.L); u.T = Math.Min(u.T, b.T); u.R = Math.Max(u.R, b.R); u.B = Math.Max(u.B, b.B);
        }
        var bmp = new Bitmap(u.R - u.L, u.B - u.T, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp)) {
            g.Clear(Color.White);
            for (int i = topFirst.Count - 1; i >= 0; i--) {
                IntPtr h = topFirst[i];
                RECT w; GetWindowRect(h, out w);
                RECT b = Bounds(h);
                int ww = w.R - w.L, wh = w.B - w.T;
                if (ww <= 0 || wh <= 0) continue;
                using (var part = new Bitmap(ww, wh, PixelFormat.Format32bppArgb)) {
                    using (var pg = Graphics.FromImage(part)) {
                        IntPtr hdc = pg.GetHdc();
                        PrintWindow(h, hdc, 2);   // PW_RENDERFULLCONTENT
                        pg.ReleaseHdc(hdc);
                    }
                    // copy only the visible part of the window
                    var src = new Rectangle(b.L - w.L, b.T - w.T, b.R - b.L, b.B - b.T);
                    g.DrawImage(part, new Rectangle(b.L - u.L, b.T - u.T, src.Width, src.Height), src, GraphicsUnit.Pixel);
                }
            }
        }
        return bmp;
    }

    public static void SetText(IntPtr h, string text) { SendMessage(h, 0x000C, IntPtr.Zero, text); }   // WM_SETTEXT
    public static void Click(IntPtr h) { PostMessage(h, 0x00F5, IntPtr.Zero, IntPtr.Zero); }           // BM_CLICK
    public static void Command(IntPtr dlg, int id) { PostMessage(dlg, 0x0111, (IntPtr)id, IntPtr.Zero); } // WM_COMMAND

    // Bring a window to the front even when another app has focus (ALT-key trick)
    public static bool ForceForeground(IntPtr h) {
        if (GetForegroundWindow() == h) return true;
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
        return SetForegroundWindow(h);
    }
}
"@
}

function Save-ProcessWindows {
    # Capture every visible window of one or more processes (main window + any dialogs/dropdowns) to a PNG
    param([uint32[]]$ProcessId, [string]$Path)
    # skip Office's invisible shadow windows; they only add dark edges
    $wins = New-Object 'System.Collections.Generic.List[IntPtr]'
    foreach ($id in $ProcessId) {
        foreach ($h in [CairnWin]::TopWindows($id)) {
            if ([CairnWin]::Class($h) -ne 'MSO_BORDEREFFECT_WINDOW_CLASS') { $wins.Add($h) }
        }
    }
    if ($wins.Count -eq 0) { return $false }
    $bmp = [CairnWin]::Capture($wins)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return $true
}

function Get-DialogWindows {
    # Visible dialog-style windows of a process (anything that is not Access's main window)
    param([uint32]$ProcessId)
    foreach ($h in [CairnWin]::TopWindows($ProcessId)) {
        $cls = [CairnWin]::Class($h)
        if ($cls -ne 'OMain' -and $cls -ne 'MSO_BORDEREFFECT_WINDOW_CLASS') {
            [pscustomobject]@{ Handle = $h; Class = $cls; Title = [CairnWin]::Text($h) }
        }
    }
}
