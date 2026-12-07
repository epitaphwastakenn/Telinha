# Screenshots of a Telinha window, for comparing the GPUI app with the Svelte port.
#
#   .\tools\shot.ps1 -Exe E:\Source\SealScreen\target\release\Telinha.exe -Out ref.png
#   .\tools\shot.ps1 -ProcessId 1234 -Out port.png          (a window already open)
#
# The window's client area is sized to -W x -H (physical pixels) and its own pixels are
# captured with PrintWindow, so it never has to come to the front of the user's screen
# (the acrylic behind the glass shows black, the same in both apps). -Keep leaves a
# started app running. The reference app is started with TELINHA_NO_UPDATE=1.
param(
    [string]$Exe,
    [int]$ProcessId,
    [string]$Out = "shot.png",
    [int]$W = 1180, [int]$H = 720,
    [int]$Wait = 6,
    # Clicks before the capture, in client pixels: "x,y;x,y" ("r" before a pair: right click;
    # "h": only hover there).
    [string]$Clicks = "",
    [int]$ClickWait = 900,
    # Typed (as WM_CHAR) into the window under the last click, after the clicks.
    [string]$Text = "",
    [switch]$Keep
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr RealChildWindowFromPoint(IntPtr h, POINT p);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
    /// The deepest window under client point (x, y) of h, and the point in its coordinates.
    public static IntPtr Deepest(IntPtr h, ref POINT p) {
        while (true) {
            POINT q = p;
            IntPtr child = RealChildWindowFromPoint(h, q);
            if (child == IntPtr.Zero || child == h) return h;
            POINT s = p; ClientToScreen(h, ref s); ScreenToClient(child, ref s);
            h = child; p = s;
        }
    }
    public struct RECT { public int L, T, R, B; }
    public struct POINT { public int X, Y; }
    public static IntPtr Find(uint pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && IsWindowVisible(h) && GetWindowTextLength(h) > 0) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@
[Win]::SetProcessDPIAware() | Out-Null
$started = $null
if ($Exe) {
    $env:TELINHA_NO_UPDATE = "1"
    $started = Start-Process -FilePath $Exe -WorkingDirectory (Split-Path $Exe) -PassThru
    $ProcessId = $started.Id
}
$hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 240 -and $hwnd -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 250
    $hwnd = [Win]::Find([uint32]$ProcessId)
}
if ($hwnd -eq [IntPtr]::Zero) { throw "No window for process $ProcessId" }

function Frame {
    $wr = New-Object Win+RECT; [Win]::GetWindowRect($hwnd, [ref]$wr) | Out-Null
    $cr = New-Object Win+RECT; [Win]::GetClientRect($hwnd, [ref]$cr) | Out-Null
    $o = New-Object Win+POINT; [Win]::ClientToScreen($hwnd, [ref]$o) | Out-Null
    return @{ wr = $wr; cw = $cr.R; ch = $cr.B; dx = $o.X - $wr.L; dy = $o.Y - $wr.T }
}
# Size the window so its client area is W x H (borders differ between the apps).
$f = Frame
$ww = ($f.wr.R - $f.wr.L) - $f.cw + $W
$wh = ($f.wr.B - $f.wr.T) - $f.ch + $H
[Win]::SetWindowPos($hwnd, [IntPtr]::Zero, $f.wr.L, $f.wr.T, $ww, $wh, 0x14) | Out-Null   # NOZORDER | NOACTIVATE
# On top (without taking the focus) while it is shot: a covered window may not redraw.
[Win]::SetWindowPos($hwnd, [IntPtr](-1), 0, 0, 0, 0, 0x13) | Out-Null   # TOPMOST; NOSIZE | NOMOVE | NOACTIVATE
Start-Sleep -Seconds $Wait
$cursorBack = New-Object Win+POINT; [Win]::GetCursorPos([ref]$cursorBack) | Out-Null
foreach ($click in ($Clicks -split ";" | Where-Object { $_ })) {
    $right = $click.StartsWith("r")
    $hover = $click.StartsWith("h")
    $xy = $click.TrimStart("r", "h").Split(",")
    $pt = New-Object Win+POINT; $pt.X = [int]$xy[0]; $pt.Y = [int]$xy[1]
    # GPUI hit-tests with the real cursor (GetCursorPos): it goes there for the click.
    $screen = $pt; [Win]::ClientToScreen($hwnd, [ref]$screen) | Out-Null
    [Win]::SetCursorPos($screen.X, $screen.Y) | Out-Null
    $target = [Win]::Deepest($hwnd, [ref]$pt)
    $l = [IntPtr]((($pt.Y -band 0xFFFF) -shl 16) -bor ($pt.X -band 0xFFFF))
    [Win]::PostMessage($target, 0x200, [IntPtr]0, $l) | Out-Null
    Start-Sleep -Milliseconds 350
    [Win]::PostMessage($target, 0x200, [IntPtr]0, $l) | Out-Null
    Start-Sleep -Milliseconds 350
    if ($hover) { }
    elseif ($right) { [Win]::PostMessage($target, 0x204, [IntPtr]2, $l) | Out-Null; Start-Sleep -Milliseconds 40; [Win]::PostMessage($target, 0x205, [IntPtr]0, $l) | Out-Null }
    else { [Win]::PostMessage($target, 0x201, [IntPtr]1, $l) | Out-Null; Start-Sleep -Milliseconds 40; [Win]::PostMessage($target, 0x202, [IntPtr]0, $l) | Out-Null }
    Start-Sleep -Milliseconds $ClickWait
}
if ($Text) {
    foreach ($ch in $Text.ToCharArray()) { [Win]::PostMessage($target, 0x102, [IntPtr][int]$ch, [IntPtr]1) | Out-Null; Start-Sleep -Milliseconds 30 }
    Start-Sleep -Milliseconds $ClickWait
}
$f = Frame
$full = New-Object System.Drawing.Bitmap ($f.wr.R - $f.wr.L), ($f.wr.B - $f.wr.T)
$g = [System.Drawing.Graphics]::FromImage($full)
$dc = $g.GetHdc(); [Win]::PrintWindow($hwnd, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
$client = $full.Clone((New-Object System.Drawing.Rectangle $f.dx, $f.dy, $f.cw, $f.ch), $full.PixelFormat)
$client.Save((Join-Path (Get-Location) $Out), [System.Drawing.Imaging.ImageFormat]::Png)
$full.Dispose(); $client.Dispose()
# The mouse goes back once the shot is taken (moving it would end hovers and tooltips).
if ($Clicks -and -not $Clicks.Contains("h")) { [Win]::SetCursorPos($cursorBack.X, $cursorBack.Y) | Out-Null }
if (-not $started -or $Keep) { [Win]::SetWindowPos($hwnd, [IntPtr](-2), 0, 0, 0, 0, 0x13) | Out-Null }   # NOTOPMOST
# Closed as a person would (killing it could cut a settings save short and lose the
# file); forced only if it hangs.
if ($started -and -not $Keep) {
    $started.CloseMainWindow() | Out-Null
    if (-not $started.WaitForExit(5000)) { Stop-Process -Id $started.Id -Force }
}
Write-Output "pid=$ProcessId client=$($f.cw)x$($f.ch) saved=$Out"
