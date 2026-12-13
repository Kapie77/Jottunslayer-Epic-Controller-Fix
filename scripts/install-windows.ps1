param(
    [string]$GameDir = "",
    [string]$Dll = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($GameDir)) {
    $candidates = @(
        "G:\APAGAR DEPOIS\JotunnslayerHordesofrI2Zp",
        "C:\Program Files\Epic Games\JotunnslayerHordesofrI2Zp"
    )
    foreach ($c in $candidates) { if (Test-Path (Join-Path $c "Jotunnslayer.exe")) { $GameDir = $c; break } }
}

if ([string]::IsNullOrWhiteSpace($GameDir) -or -not (Test-Path $GameDir)) {
    throw "Informe a pasta do jogo com -GameDir 'D:\...\JotunnslayerHordesofrI2Zp'"
}
if (-not (Test-Path (Join-Path $GameDir "Jotunnslayer.exe"))) {
    throw "Jotunnslayer.exe nao encontrado em: $GameDir"
}

$repo = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($Dll)) {
    $Dll = Join-Path $repo "dist\xinput1_3.dll"
    if (-not (Test-Path $Dll)) { throw "Build nao encontrado em dist\. Rode: cargo build --release" }
}

# The game loads xinput1_3.dll; xinput1_4.dll is installed too for Unity's own path.
foreach ($name in @("xinput1_3.dll", "xinput1_4.dll")) {
    $dst = Join-Path $GameDir $name
    if (Test-Path $dst) { Copy-Item $dst "$dst.bak" -Force }
    Copy-Item $Dll $dst -Force
    "instalado: $dst"
}
