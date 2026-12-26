# What a screen reader finds, asked to the real EXE through Windows' UI Automation:
#   powershell -File tests\a11y.ps1 -Exe target\release\haste-browser.exe [-Shot folder]
# Uses its own data folder, needs no network, and never takes the keyboard or the mouse.
param([string]$Exe, [string]$Shot)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, WindowsBase
Add-Type -ReferencedAssemblies System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Windows.Automation;
[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IUia { void a(); void b(); void c(); IElement ElementFromHandle(IntPtr h); }
[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IElement { void a(); void b(); void c(); void d(); void e(); void f(); void g(); [return: MarshalAs(UnmanagedType.Struct)] object GetCurrentPropertyValue(int id); }
public class A {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  // The field is a control of Windows, which the .NET client shows as a bare pane: it is asked through the client that screen readers use.
  public static string Name(IntPtr h) { var u = (IUia)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e"))); return (string)u.ElementFromHandle(h).GetCurrentPropertyValue(30005); }
  // Events come on threads where a script cannot run.
  public static volatile bool Selected, Changed;
  public static void Listen(AutomationElement root) {
    Automation.AddAutomationEventHandler(SelectionItemPattern.ElementSelectedEvent, root, TreeScope.Subtree, (s, e) => Selected = true);
    Automation.AddStructureChangedEventHandler(root, TreeScope.Subtree, (s, e) => Changed = true);
  }
  public static void Key(IntPtr h, int k) { PostMessage(h, 0x100, (IntPtr)k, IntPtr.Zero); PostMessage(h, 0x101, (IntPtr)k, (IntPtr)0xC0000000L); }
  public static void Shot(IntPtr h, string file) { R r; GetWindowRect(h, out r); using (var b = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(b)) { var d = g.GetHdc(); PrintWindow(h, d, 2); g.ReleaseHdc(d); } b.Save(file); } }
}
'@
[void][A]::SetProcessDPIAware()
$AE = [Windows.Automation.AutomationElement]; $Tree = [Windows.Automation.TreeWalker]::RawViewWalker
$failed = 0; $ErrorActionPreference = 'Stop'
function Check($name, $ok, $got) { if ($ok) { "ok   $name" } else { "FAIL $name -> $got"; $script:failed++ } }
function Find($name) { $root.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $name))) }
function Until($what, $seconds = 8) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { try { $r = & $what; if ($r) { return $r } } catch {}; Start-Sleep -Milliseconds 100 } }
function Tabs { $root.FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [Windows.Automation.ControlType]::TabItem))) }
function Open { (Tabs | Where-Object { $_.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected }).Current.Name }
function Press($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Ring { ($root.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.HasKeyboardFocus -and $_.Current.ControlType.ProgrammaticName -ne 'ControlType.Pane' } | Select-Object -First 1).Current.Name }
function Show($e, $depth) {
  $c = $e.Current; $r = $c.BoundingRectangle
  "{0}{1} '{2}' {3} [{4} {5} {6}x{7}]{8}" -f ('  ' * $depth), $c.ControlType.ProgrammaticName.Substring(12), $c.Name, $c.AcceleratorKey, $r.X, $r.Y, $r.Width, $r.Height, $(if (-not $c.IsEnabled) { ' off' })
  # What the page says is the engine's business.
  if ($c.ClassName -like 'Chrome_*') { return }
  for ($k = $Tree.GetFirstChild($e); $k; $k = $Tree.GetNextSibling($k)) { Show $k ($depth + 1) }
}

$data = Join-Path $env:TEMP ('haste-a11y-' + [guid]::NewGuid())
$page = Join-Path $data 'uno.html'; [void](New-Item -ItemType Directory $data); Set-Content $page '<!DOCTYPE html><title>uno</title><p>uno' -Encoding utf8
$p = Start-Process $Exe "--data=$data", ('file:///' + $page.Replace('\', '/')) -PassThru
try {
  $h = Until { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { $p.MainWindowHandle } }
  # Asked first: once the .NET client has looked at the window, this process sees the field through that client's own proxy.
  $e = [A]::FindWindowEx($h, [IntPtr]::Zero, 'Edit', $null); $field = Until { [A]::Name($e) }
  $root = $AE::FromHandle($h)
  Check 'the open tab has the title of its page' (Until { (Open) -eq 'uno' } 20) (Open)
  Show $root 0
  Check 'the address field has a name' ($field -eq 'Indirizzo o ricerca') $field
  Check 'back is there and off' ((Find 'Indietro') -and -not (Find 'Indietro').Current.IsEnabled)
  $new = Find 'Nuova scheda'; $r = $new.Current.BoundingRectangle
  $at = $AE::FromPoint((New-Object Windows.Point(($r.X + $r.Width / 2), ($r.Y + $r.Height / 2))))
  # Another window may be over this one: only then the point says something else.
  if ($at.Current.ProcessId -eq $p.Id) { Check 'the point under a button finds it' ($at.Current.Name -eq 'Nuova scheda') $at.Current.Name }

  [A]::Listen($root)
  Press $new
  Check '"Nuova scheda" opens a tab and shows it' (Until { (Tabs).Count -eq 2 -and (Open) -eq 'Nuova scheda' }) (Open)
  Check 'the listeners hear of both' (Until { [A]::Selected -and [A]::Changed }) "selected $([A]::Selected), changed $([A]::Changed)"
  Check 'the star is not there on an empty tab' (-not (Find 'Salva nei preferiti'))
  if ($Shot) { [A]::Shot($h, "$Shot\nuova.png") }

  # The keyboard, by messages to the window: F6 from the field, arrows, Enter.
  [A]::Key($e, 0x75); Check 'F6 goes to the open tab' (Until { (Ring) -eq 'Nuova scheda' }) (Ring)
  if ($Shot) { Start-Sleep -Milliseconds 300; [A]::Shot($h, "$Shot\anello-scheda.png") }
  [A]::Key($h, 0x25); Check 'an arrow goes to the tab beside it' (Until { (Ring) -eq 'uno' }) (Ring)
  [A]::Key($h, 0x75); Check 'F6 again goes to the bar' (Until { (Ring) -eq 'Ricarica' }) (Ring)
  if ($Shot) { Start-Sleep -Milliseconds 300; [A]::Shot($h, "$Shot\anello-barra.png") }
  [A]::Key($h, 0x23); Check 'End goes to the menu' (Until { (Ring) -eq 'Menu' }) (Ring)
  [A]::Key($h, 0x1B); Check 'Escape gives the keyboard back' (Until { (Ring) -ne 'Menu' }) (Ring)

  $one = Tabs | Where-Object { $_.Current.Name -eq 'uno' }
  $one.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Check 'a tab can be selected' (Until { (Open) -eq 'uno' }) (Open)
  $two = Tabs | Where-Object { $_.Current.Name -eq 'Nuova scheda' }
  Press ($two.FindFirst('Children', (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, 'Chiudi scheda'))))
  Check 'and closed by its own cross' (Until { (Tabs).Count -eq 1 }) (Tabs).Count
  Press (Find 'Ricarica'); Start-Sleep -Milliseconds 800
  Check 'the window is still there' (-not $p.HasExited -and (Open) -eq 'uno') (Open)
  if ($Shot) { [A]::Shot($h, "$Shot\pagina.png") }
} finally {
  [Windows.Automation.Automation]::RemoveAllEventHandlers()
  if (-not $p.HasExited) { [void][A]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); if (-not $p.WaitForExit(5000)) { Stop-Process -Id $p.Id } }
  Check 'it closes when asked' ($p.ExitCode -eq 0) $p.ExitCode
  Start-Sleep 1; Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
}
if ($failed) { "$failed failed"; exit 1 } else { 'all passed' }
