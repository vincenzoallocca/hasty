# The hands of live.mjs: finds the browser's window and sends it messages. A line in, a line out, in base64.
$ProgressPreference = 'SilentlyContinue'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public class H {
  delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] k);
  [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] k);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr m, uint i, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref P p);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static IntPtr Top(uint pid, string cls) { IntPtr got = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h)) return true;
      var s = new StringBuilder(99); GetClassName(h, s, 99); if (s.ToString() != cls) return true; got = h; return false; }, IntPtr.Zero); return got; }
  public static string Text(IntPtr h) { var s = new StringBuilder(70000); SendMessage(h, 0xD, (IntPtr)70000, s); return s.ToString(); }
  // Ctrl, Shift and Alt are held only in the key table of the browser's own thread.
  public static void Key(IntPtr h, int vk, int mods) { uint p, t = GetWindowThreadProcessId(h, out p), me = GetCurrentThreadId(); var k = new byte[256];
    AttachThreadInput(me, t, true); GetKeyboardState(k); var held = (byte[])k.Clone();
    if ((mods & 1) != 0) held[0x11] = 0x80; if ((mods & 2) != 0) held[0x10] = 0x80; if ((mods & 4) != 0) held[0x12] = 0x80; SetKeyboardState(held);
    PostMessage(h, (mods & 4) != 0 ? 0x104u : 0x100u, (IntPtr)vk, (IntPtr)((mods & 4) != 0 ? 0x20000001 : 1)); System.Threading.Thread.Sleep(250);
    k[0x11] = k[0x10] = k[0x12] = 0; SetKeyboardState(k); AttachThreadInput(me, t, false); }
  public static string Menu(IntPtr w) { var m = SendMessage(w, 0x1E1, IntPtr.Zero, IntPtr.Zero); var o = new StringBuilder();
    for (uint i = 0; i < GetMenuItemCount(m); i++) { var s = new StringBuilder(300); GetMenuString(m, i, s, 300, 0x400); uint f = GetMenuState(m, i, 0x400);
      if (i > 0) o.Append('\n'); o.Append((f & 3) != 0 ? "-" : (f & 8) != 0 ? "*" : " ").Append(s); } return o.ToString(); }
  public static string At(IntPtr h, double x, double y) { var p = new P { x = (int)x, y = (int)y }; ScreenToClient(h, ref p); return p.x + "," + p.y; }
}
'@
[void][H]::SetProcessDPIAware()
$AE = [Windows.Automation.AutomationElement]; $All = [Windows.Automation.Condition]::TrueCondition
function Kind($h, $kind) { $AE::FromHandle([IntPtr]$h).FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [Windows.Automation.ControlType]::$kind))) }
function Place($h, $e) { $r = $e.Current.BoundingRectangle; [H]::At([IntPtr]$h, $r.X + $r.Width / 3, $r.Y + $r.Height / 2) }
function Named($h, $n) { $AE::FromHandle([IntPtr]$h).FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition($AE::NameProperty, $n))) }
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
while ($null -ne ($line = [Console]::In.ReadLine())) {
  try { $r = & ([scriptblock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($line)))) } catch { $r = "ERR $_" }
  [Console]::Out.WriteLine([Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes((@($r) -join [char]10))))
}
