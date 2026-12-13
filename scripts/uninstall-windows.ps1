param(
    [string]$GameDir = "G:\APAGAR DEPOIS\JotunnslayerHordesofrI2Zp"
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path $GameDir)) { throw "Pasta nao encontrada: $GameDir" }

foreach ($name in @("xinput1_3.dll", "xinput1_4.dll", "jotun_xinput_shim.log")) {
    $f = Join-Path $GameDir $name
    if (Test-Path $f) { Remove-Item $f -Force; "removido: $f" }
    if (Test-Path "$f.bak") { Move-Item "$f.bak" $f -Force; "restaurado backup: $f" }
}
