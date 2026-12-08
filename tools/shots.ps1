# Paints every scene of the interface off screen and writes one PNG for each, to compare two
# versions of the program pixel by pixel (tools/compare.py).
# Usage: powershell -File tools/shots.ps1 -Out samples\shots\after
param([Parameter(Mandatory = $true)][string]$Out)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

cargo build --release -p dictifex --example snapshot
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$exe = Join-Path (Get-Location) 'target\release\examples\snapshot.exe'
New-Item -ItemType Directory -Force $Out | Out-Null

function Save-Shot([string[]]$Options, [string]$Name) {
    & $exe @Options --out (Join-Path $Out "$Name.png") | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "the snapshot $Name failed with $LASTEXITCODE" }
}

$scenes = 'grabar', 'grabando', 'editar', 'editar-sin-silencio', 'foco-exportar', 'foco-opcion'
foreach ($scene in $scenes) {
    foreach ($theme in 'dark', 'light') {
        foreach ($scale in '1', '1.5', '2') {
            Save-Shot @('--scene', $scene, '--theme', $theme, '--scale', $scale, '--size', '1440x810') "$scene-$theme-$scale"
        }
    }
}
foreach ($scene in 'grabar', 'editar') {
    foreach ($scroll in '0', 'max') {
        Save-Shot @('--scene', $scene, '--theme', 'dark', '--scale', '1', '--size', '960x600', '--scroll', $scroll) "$scene-960x600-$scroll"
    }
}
Write-Output "$((Get-ChildItem $Out -Filter *.png).Count) shots in $Out"
