# Exercise our own Win32 window only. No synthetic keyboard or mouse events
# are sent to other apps, and this test never writes a screenshot or clipboard.
param([string]$Executable = "$PSScriptRoot\..\target\release\skrinsut.exe")
$ErrorActionPreference = "Stop"
if (-not ("SkrinsutTest" -as [type])) {
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class SkrinsutTest {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string name, string title);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr h, int m, int w, int l);
    [DllImport("user32.dll")]
    public static extern int GetGuiResources(IntPtr h, int type);
}
'@
}
function Find-SkrinsutWindow {
    return [SkrinsutTest]::FindWindow("Skrinsut.Capture.v1", "Skrinsut")
}
function Wait-SkrinsutVisibility([bool]$visible) {
    for ($j=0; $j -lt 100; $j++) {
        if ($app.HasExited) { throw "Unexpected exit $($app.ExitCode)" }
        if ([SkrinsutTest]::IsWindowVisible($window) -eq $visible) {return}
        Start-Sleep -Milliseconds 50
    }
    throw "Window failed to reach visible=$visible"
}
if ((Find-SkrinsutWindow) -ne [IntPtr]::Zero) { throw "Skrinsut is already running" }
$app = Start-Process -FilePath $Executable -ArgumentList '--tray' -WindowStyle Hidden -PassThru
$window=[IntPtr]::Zero
try {
    for ($i=0;$i -lt 120;$i++) {
        Start-Sleep -Milliseconds 100
        $candidate=Find-SkrinsutWindow
        $owner=0
        [void][SkrinsutTest]::GetWindowThreadProcessId($candidate,[ref]$owner)
        if ($owner -eq $app.Id) { $window=$candidate; break }
        if ($app.HasExited) {throw "Startup failed $($app.ExitCode)"}
    }
    if ($window -eq [IntPtr]::Zero) {throw "Tray window not found"}
    Start-Sleep -Milliseconds 500
    Wait-SkrinsutVisibility $false
    $app.Refresh()
    "Tray working set {0:N1} MiB" -f ($app.WorkingSet64/1MB)
    foreach ($mode in @(1,2,3,4,1)) {
        [void][SkrinsutTest]::PostMessage($window,0x8002,$mode,0)
        Wait-SkrinsutVisibility $true
        if ($mode -eq 1) {
            [void][SkrinsutTest]::PostMessage($window,0x100,77,0)
            [void][SkrinsutTest]::PostMessage($window,0x201,1,(100+100*65536))
            [void][SkrinsutTest]::PostMessage($window,0x200,1,(740+450*65536))
            [void][SkrinsutTest]::PostMessage($window,0x202,0,(740+450*65536))
            # Change the dimensions to 640 by 360 using the in-place editor.
            foreach ($key in @(113,54,52,48,9,51,54,48,13)) {
                [void][SkrinsutTest]::PostMessage($window,0x100,$key,0)
            }
            foreach ($key in @(65,69,78,66,88,68)) {
                [void][SkrinsutTest]::PostMessage($window,0x100,$key,0)
                [void][SkrinsutTest]::PostMessage($window,0x201,1,(200+200*65536))
                [void][SkrinsutTest]::PostMessage($window,0x202,0,(400+250*65536))
            }
            [void][SkrinsutTest]::PostMessage($window,0x100,73,0)
            [void][SkrinsutTest]::PostMessage($window,0x200,0,(220+210*65536))
            [void][SkrinsutTest]::PostMessage($window,0x100,9,0)
            Start-Sleep -Milliseconds 150
            [void][SkrinsutTest]::PostMessage($window,0x100,27,0)
            Start-Sleep -Milliseconds 100
            Wait-SkrinsutVisibility $true
        }
        Start-Sleep -Milliseconds 150
        [void][SkrinsutTest]::PostMessage($window,0x100,27,0)
        Wait-SkrinsutVisibility $false
        "Cancelled mode $mode. GDI objects $([SkrinsutTest]::GetGuiResources($app.Handle,0))"
    }
    Start-Sleep -Milliseconds 500
    $app.Refresh()
    "After capture working set {0:N1} MiB, private {1:N1} MiB" -f ($app.WorkingSet64/1MB),($app.PrivateMemorySize64/1MB)
} finally {
    if ($window -ne [IntPtr]::Zero -and !$app.HasExited) {
        [void][SkrinsutTest]::PostMessage($window,0x8003,0,0)
        if (!$app.WaitForExit(4000)) {throw "Exit timed out"}
    }
}
if ($app.ExitCode -ne 0) {throw "Exit code $($app.ExitCode)"}
"Tray, overlay and exit passed"
