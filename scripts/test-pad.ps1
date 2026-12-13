param(
    [string]$GameDir = "G:\APAGAR DEPOIS\JotunnslayerHordesofrI2Zp",
    [int]$Seconds = 30
)

$ErrorActionPreference = "Stop"
$dll = Join-Path $GameDir "xinput1_3.dll"
if (-not (Test-Path $dll)) { throw "Shim nao instalado em: $dll" }

$src = @'
using System;
using System.Runtime.InteropServices;
public static class JotunPad {
  [DllImport(@"__DLL__")]
  public static extern uint XInputGetState(uint idx, out STATE st);
  [DllImport(@"__DLL__")]
  public static extern uint XInputGetCapabilities(uint idx, uint flags, out CAPS caps);
  [StructLayout(LayoutKind.Sequential)] public struct GP { public ushort w; public byte lt; public byte rt; public short lx; public short ly; public short rx; public short ry; }
  [StructLayout(LayoutKind.Sequential)] public struct STATE { public uint pkt; public GP gp; }
  [StructLayout(LayoutKind.Sequential)] public struct VIB { public ushort l; public ushort r; }
  [StructLayout(LayoutKind.Sequential)] public struct CAPS { public byte t; public byte st; public ushort fl; public GP gp; public VIB vib; }
}
'@
Add-Type -TypeDefinition $src.Replace("__DLL__", $dll)

"Testando: $dll"
"Ligue o DualShock 4 / DualSense e pressione botoes. 0 = controle virtual detectado."
""

$c = New-Object JotunPad+CAPS
"capabilities rc=" + [JotunPad]::XInputGetCapabilities(0, 0, [ref]$c)
""

$last = ""
for ($i = 0; $i -lt ($Seconds * 10); $i++) {
    $s = New-Object JotunPad+STATE
    $rc = [JotunPad]::XInputGetState(0, [ref]$s)
    $line = "rc=$rc pkt=$($s.pkt) btn=$('{0:X4}' -f $s.gp.w) LX=$($s.gp.lx) LY=$($s.gp.ly) RX=$($s.gp.rx) RY=$($s.gp.ry) LT=$($s.gp.lt) RT=$($s.gp.rt)"
    if ($line -ne $last) { $line; $last = $line }
    Start-Sleep -Milliseconds 100
}
