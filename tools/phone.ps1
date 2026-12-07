# Drives the Phone Link window with real input (it ignores posted messages): clicks at
# client points, optional typing, then a shot of the window.
#   .\tools\phone.ps1 -Steps "570,126;type:Telinha;wait:1500;300,250" -Out phonelink.png
param([string]$Steps = "", [string]$Out = "phonelink.png", [int]$Pause = 700)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class P {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public struct POINT { public int X, Y; }
    public struct RECT { public int L, T, R, B; }
}
"@
[P]::SetProcessDPIAware() | Out-Null
$proc = Get-Process PhoneExperienceHost | Where-Object { $_.MainWindowTitle } | Select-Object -First 1
$hwnd = $proc.MainWindowHandle
$back = New-Object P+POINT; [P]::GetCursorPos([ref]$back) | Out-Null
[P]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 300
foreach ($step in ($Steps -split ";" | Where-Object { $_ })) {
    if ($step.StartsWith("type:")) { [System.Windows.Forms.SendKeys]::SendWait($step.Substring(5)) }
    elseif ($step.StartsWith("key:")) { [System.Windows.Forms.SendKeys]::SendWait($step.Substring(4)) }
    elseif ($step.StartsWith("wait:")) { Start-Sleep -Milliseconds ([int]$step.Substring(5)); continue }
    else {
        $xy = $step.Split(","); $pt = New-Object P+POINT; $pt.X = [int]$xy[0]; $pt.Y = [int]$xy[1]
        [P]::ClientToScreen($hwnd, [ref]$pt) | Out-Null
        [P]::SetCursorPos($pt.X, $pt.Y) | Out-Null
        Start-Sleep -Milliseconds 80
        [P]::mouse_event(0x2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 50; [P]::mouse_event(0x4, 0, 0, 0, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds $Pause
}
[P]::SetCursorPos($back.X, $back.Y) | Out-Null
$wr = New-Object P+RECT; [P]::GetWindowRect($hwnd, [ref]$wr) | Out-Null
$cr = New-Object P+RECT; [P]::GetClientRect($hwnd, [ref]$cr) | Out-Null
$o = New-Object P+POINT; [P]::ClientToScreen($hwnd, [ref]$o) | Out-Null
$full = New-Object System.Drawing.Bitmap ($wr.R - $wr.L), ($wr.B - $wr.T)
$g = [System.Drawing.Graphics]::FromImage($full); $dc = $g.GetHdc(); [P]::PrintWindow($hwnd, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
$client = $full.Clone((New-Object System.Drawing.Rectangle ($o.X - $wr.L), ($o.Y - $wr.T), $cr.R, $cr.B), $full.PixelFormat)
$client.Save((Join-Path (Get-Location) $Out), [System.Drawing.Imaging.ImageFormat]::Png)
Write-Output "saved $Out"
