Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class W {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    public struct RECT { public int L, T, R, B; }
}
"@
[W]::EnumWindows({ param($h, $l)
  $sb = New-Object System.Text.StringBuilder 256
  [W]::GetWindowText($h, $sb, 256) | Out-Null
  $t = $sb.ToString()
  if ($t -like '*Telinha*' -and [W]::IsWindowVisible($h)) {
    $p = 0; [W]::GetWindowThreadProcessId($h, [ref]$p) | Out-Null
    $r = New-Object W+RECT; [W]::GetWindowRect($h, [ref]$r) | Out-Null
    $proc = Get-Process -Id $p -ErrorAction SilentlyContinue
    Write-Output "hwnd=$h pid=$p title=$t rect=$($r.L),$($r.T),$($r.R),$($r.B) path=$($proc.Path)"
  }
  return $true }, [IntPtr]::Zero) | Out-Null
