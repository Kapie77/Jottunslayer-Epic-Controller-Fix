param(
    [int]$Seconds = 600,
    [int]$IgnorePid = 0
)

# Mostra quais modulos de input o processo do jogo carregou.
# Uso: powershell -File diagnose-windows.ps1 -Seconds 120

$out = Join-Path $env:TEMP "jotun_modules.txt"
"aguardando processo Jotunnslayer (ignorando PID $IgnorePid)..." | Set-Content $out

$deadline = (Get-Date).AddSeconds($Seconds)
$targetPid = 0
while ((Get-Date) -lt $deadline) {
    $p = Get-Process Jotunnslayer -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $IgnorePid } | Select-Object -First 1
    if ($p) { $targetPid = $p.Id; break }
    Start-Sleep -Milliseconds 400
}

if ($targetPid -eq 0) { "timeout: nenhum processo novo" | Add-Content $out; exit }

"PID: $targetPid" | Add-Content $out
Start-Sleep -Seconds 12
$p = Get-Process -Id $targetPid -ErrorAction SilentlyContinue
if (-not $p) { "processo encerrou antes da captura" | Add-Content $out; exit }

"--- modulos relevantes ---" | Add-Content $out
$p.Modules | Where-Object { $_.ModuleName -match "xinput|hid\.dll|dinput|steam|overlay|EOSSDK" } |
    ForEach-Object { "$($_.ModuleName) => $($_.FileName)" } | Add-Content $out
"TOTAL MODULES: $($p.Modules.Count)" | Add-Content $out

$shim = Join-Path (Split-Path -Parent $p.Path) "jotun_xinput_shim.log"
"--- shim log (ultimas 12 linhas) ---" | Add-Content $out
if (Test-Path $shim) { Get-Content $shim -Tail 12 | Add-Content $out } else { "(sem log)" | Add-Content $out }
"fim da captura" | Add-Content $out
"resultado em: $out"
