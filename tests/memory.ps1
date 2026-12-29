# Memory of one browser with the same four pages open, each in its own clean profile.
#   memory.ps1 -Kind hasty|chrome -Exe path [-Settle 25]
# Counts only the processes this script started, told apart by their data folder, then closes them.
param([string]$Kind, [string]$Exe, [int]$Settle = 25)
$urls = "https://haste.it/", "https://en.wikipedia.org/wiki/Rust_(programming_language)", "https://news.ycombinator.com/", "https://doc.rust-lang.org/book/"
$data = Join-Path $env:TEMP ("mem-" + [guid]::NewGuid())
Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,string l);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);}'
function Ours { Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($data) } }
function Say($what) {
  $all = Ours; $shell = 0; $engine = 0; $ws = 0
  foreach ($c in $all) {
    $q = Get-Process -Id $c.ProcessId -ErrorAction SilentlyContinue
    $ws += (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($c.ProcessId)").WorkingSetPrivate
    if ($c.Name -eq "hasty.exe") { $shell += $q.PrivateMemorySize64 } else { $engine += $q.PrivateMemorySize64 }
  }
  "{0,-7} {1,-26} processes={2,2}  window={3,5:N1} MB  engine={4,6:N1} MB  total={5,6:N1} MB  in RAM={6,6:N1} MB" -f $Kind, $what, @($all).Count, ($shell / 1MB), ($engine / 1MB), (($shell + $engine) / 1MB), ($ws / 1MB)
}
if ($Kind -eq "hasty") {
  # As on every day but the first, when a page of welcome opens.
  $own = New-Item -ItemType Directory "$data\profili\Principale"; Set-Content "$own\impostazioni.json" '{"welcome":false}'
  # The first start takes the lists of the ad blocker from the network, and reads them.
  $p = Start-Process $Exe "--data=$data" -PassThru; for ($i = 0; $i -lt 60 -and -not (Test-Path "$data\filtri\blocco.dat"); $i++) { Start-Sleep 1 }
  if (-not (Test-Path "$data\filtri\blocco.dat")) { Write-Warning "without the lists of the ad blocker" }
  Start-Sleep 2; [void]$p.CloseMainWindow(); [void]$p.WaitForExit(5000); Start-Sleep 2
  $p = Start-Process $Exe "--data=$data" -PassThru; Start-Sleep 3; Say "empty window"
  $h = (Get-Process -Id $p.Id).MainWindowHandle; $e = [M]::FindWindowEx($h, [IntPtr]::Zero, "Edit", $null)
  $first = $true
  foreach ($u in $urls) {
    if (-not $first) { [void][M]::PostMessage($h, 0x111, [IntPtr]100, [IntPtr]0); Start-Sleep -Milliseconds 400 }
    $first = $false
    [void][M]::SendMessage($e, 0xC, [IntPtr]::Zero, $u); [void][M]::PostMessage($e, 0x100, [IntPtr]13, [IntPtr]0); Start-Sleep 3
  }
  Start-Sleep $Settle; Say "4 pages open"
  # 100 + the place of "Sospendi le altre schede" in app::MENU.
  [void][M]::PostMessage($h, 0x111, [IntPtr]118, [IntPtr]0); Start-Sleep 12; Say "3 of 4 suspended"
  [void]$p.CloseMainWindow(); [void]$p.WaitForExit(5000); Start-Sleep 2
  $p = Start-Process $Exe "--data=$data" -PassThru; Start-Sleep 12; Say "same session, reopened"
} else {
  $own = "--user-data-dir=$data --no-first-run --no-default-browser-check"
  $p = Start-Process $Exe "$own about:blank" -PassThru; Start-Sleep 6; Say "empty window"
  # Closed in between: the empty tab would be a fifth one.
  [void]$p.CloseMainWindow(); [void]$p.WaitForExit(5000); Start-Sleep 2
  $p = Start-Process $Exe ("$own " + ($urls -join " ")) -PassThru; Start-Sleep (12 + $Settle); Say "4 pages open"
  [void]$p.CloseMainWindow(); [void]$p.WaitForExit(5000); Start-Sleep 2
  $p = Start-Process $Exe "$own --restore-last-session" -PassThru; Start-Sleep 12; Say "same session, reopened"
}
[void]$p.CloseMainWindow(); Start-Sleep 3
Ours | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Start-Sleep 1; Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
