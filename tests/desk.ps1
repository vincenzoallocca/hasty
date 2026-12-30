# Runs one command on a Windows desktop of its own, unseen: windows there neither come in front of anyone's nor
# take the keyboard from those of another test. Its exit code is the command's.
param([string]$Name, [string]$Command, [string]$Out)
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Desk {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct Start { public int cb; public string a, desktop, b; public int c, d, e, f, g, h, i, j; public short k, l; public IntPtr m, n, o, p; }
  [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr process, thread; public int pid, tid; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktop(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr c);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcess(string app, string line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string dir, ref Start s, out Info i);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
  public static int Run(string name, string line) {
    var desk = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desk == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
    var s = new Start { desktop = "WinSta0\\" + name }; s.cb = Marshal.SizeOf(s); Info i;
    if (!CreateProcess(null, line, IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, null, ref s, out i)) throw new System.ComponentModel.Win32Exception();
    WaitForSingleObject(i.process, 0xffffffff); int code; GetExitCodeProcess(i.process, out code); return code; }
}
'@
exit [Desk]::Run($Name, "cmd.exe /d /s /c `"$Command > `"$Out`" 2>&1`"")
