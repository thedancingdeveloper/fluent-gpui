# Run on an interactive Windows desktop after cargo build -p gallery.
# All messages target the new gallery window. No cursor or keyboard injection.
param([string]$Gallery = "$PSScriptRoot\..\target\debug\gallery.exe")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CaptionProbe {
 [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr hwnd, uint msg, IntPtr wp, IntPtr lp);
 [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd,ref System.Drawing.Point p);
 [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd,out System.Drawing.Rectangle r);
 [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hwnd);
 public static void DoubleClick(IntPtr hwnd){
   var p=new System.Drawing.Point(40,18);
   if(!ClientToScreen(hwnd,ref p)) throw new Exception("no coordinates");
   SendMessageW(hwnd,0xA3,new IntPtr(2),new IntPtr((p.X & 65535)|(p.Y << 16)));
 }
 public static string Check(IntPtr hwnd) {
   System.Drawing.Rectangle r;
   if(!GetClientRect(hwnd,out r)) throw new Exception("missing client");
   double scale=GetDpiForWindow(hwnd)/96.0;
   string result="";
   int last=-1;
   for(int x=(int)(40*scale); x<r.Width-(int)(8*scale); x+=5){
     var p=new System.Drawing.Point(x,(int)(18*scale));
     if(!ClientToScreen(hwnd,ref p)) throw new Exception("no coordinates");
     int hit=SendMessageW(hwnd,0x84,IntPtr.Zero,new IntPtr((p.X & 65535)|(p.Y << 16))).ToInt32();
     if(hit!=last){result+=x+"="+hit+" "; last=hit;}
   }
   return result;
 }
}
'@ -ReferencedAssemblies System.Drawing

$process = Start-Process $Gallery -ArgumentList '--page media --size 1150x850' -PassThru
try {
    for ($i = 0; $i -lt 100; $i++) {
        Start-Sleep -Milliseconds 150
        $process.Refresh()
        if ($process.HasExited) { throw 'Gallery exited during startup' }
        $window = $process.MainWindowHandle
        if ($window -eq [IntPtr]::Zero) { continue }
        $hits = [CaptionProbe]::Check($window)
        # HTCAPTION, HTMINBUTTON, HTMAXBUTTON, HTCLOSE
        if ($hits -match '^\d+=2 \d+=8 \d+=9 \d+=20 $') { break }
    }
    if ($i -eq 100) { throw "Unexpected caption hit regions: $hits" }
    Write-Output $hits
    $initial = [CaptionProbe]::IsZoomed($window)
    foreach ($expected in (!$initial), $initial) {
        [CaptionProbe]::DoubleClick($window)
        Start-Sleep -Milliseconds 600
        if ([CaptionProbe]::IsZoomed($window) -ne $expected) {
            throw "Caption double-click failed. Expected maximized=$expected"
        }
    }
} finally {
    if (!$process.HasExited) {
        $process.CloseMainWindow() | Out-Null
        if (!$process.WaitForExit(4000)) { $process.Kill() }
    }
}
