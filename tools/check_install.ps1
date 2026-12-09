# Does what the installer of Fexarium will do with the release zip of Dictifex, without changing the system:
# checks its .sha256, unpacks it into a temporary folder whose path has a space and an
# accent, runs the check of fexarium.json from there and removes the folder.
# Usage: powershell -File tools/check_install.ps1 [-Zip path]
#   -Zip  default: the zip in dist/ of the version of fexarium.json
param([string]$Zip)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent

if (-not $Zip) {
    $local = Get-Content (Join-Path $repo 'fexarium.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $asset = $local.targets.'windows-x86_64'.asset.Replace('{version}', $local.version)
    $Zip = Join-Path $repo "dist\$asset"
}
$Zip = (Resolve-Path $Zip).Path
$zipName = Split-Path $Zip -Leaf

$expected = "$((Get-FileHash $Zip -Algorithm SHA256).Hash.ToLowerInvariant())  $zipName"
$written = [IO.File]::ReadAllText("$Zip.sha256").TrimEnd("`n")
if ($written -cne $expected) { throw "the .sha256 says '$written' and the zip gives '$expected'" }
Write-Output "sha256  ok  $expected"

# The script file stays ASCII: Windows PowerShell would misread an accent written here.
$base = Join-Path ([IO.Path]::GetTempPath()) ('dictifex-check-' + [Guid]::NewGuid().ToString('N'))
$install = Join-Path $base "Prueba instalaci$([char]0x00F3)n"
New-Item -ItemType Directory -Force $install | Out-Null
try {
    Expand-Archive -Path $Zip -DestinationPath $install
    $manifest = Get-Content (Join-Path $install 'fexarium.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $entry = Join-Path $install $manifest.targets.'windows-x86_64'.entry
    foreach ($command in $manifest.commands) {
        if (-not (Test-Path (Join-Path $install $command.path))) { throw "the zip lacks $($command.path)" }
    }
    # The Start menu opens a program without a console: subsystem 2 of the PE header, not 3.
    foreach ($shortcut in $manifest.shortcuts) {
        $bytes = [IO.File]::ReadAllBytes((Join-Path $install $shortcut.target))
        $pe = [BitConverter]::ToInt32($bytes, 0x3C)
        $subsystem = [BitConverter]::ToUInt16($bytes, $pe + 24 + 68)
        if ($subsystem -ne 2) { throw "$($shortcut.target) would open a console (subsystem $subsystem)" }
    }
    Write-Output "unpacked  $((Get-ChildItem $install).Name -join ', ')"

    Set-Location $install
    $out = @(& $entry @($manifest.check.args))
    if ($LASTEXITCODE -ne 0) { throw "the check exited with $LASTEXITCODE" }
    $line = "$($out | Select-Object -First 1)".Trim()
    $wanted = "$($manifest.check.expect_prefix)$($manifest.version)"
    if ($line -cne $wanted) { throw "the check wrote '$line', not '$wanted'" }
    Write-Output "check  ok  $line"
    Write-Output 'the package installs and answers'
} finally {
    Set-Location $repo
    Remove-Item -Recurse -Force $base
}
