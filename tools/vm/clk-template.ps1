Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
}
"@
# Qt nimmt Klicks erst nach einer Bewegung über dem Element an
[M]::SetCursorPos($x - 6, $y - 6) | Out-Null; Start-Sleep -Milliseconds 120
[M]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 250
[M]::mouse_event(2,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 80; [M]::mouse_event(4,0,0,0,[IntPtr]::Zero)
