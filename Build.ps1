[CmdletBinding()]
param([switch]$Test, [switch]$Run)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    if (!(Test-Path -LiteralPath $compiler)) { throw 'Install the .NET Framework 4.x Windows components.' }
    $null = Get-Command cargo -ErrorAction Stop
    $cargoTarget = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $widgets = @('WidgetArt.cs', 'TileEditor.cs', 'DeskTile.cs')
    $null = New-Item -ItemType Directory -Force -Path 'dist\Wallpapers'

    if ($Test) {
        & cargo test --workspace --locked
        if ($LASTEXITCODE) { throw 'Rust tests failed.' }
        $null = New-Item -ItemType Directory -Force -Path 'target\widget-tests'
        & $compiler /nologo /codepage:65001 /target:exe /out:target\widget-tests\WidgetTests.exe tests\WidgetTests.cs @widgets
        if ($LASTEXITCODE) { throw 'Widget test compilation failed.' }
        & .\target\widget-tests\WidgetTests.exe
        if ($LASTEXITCODE) { throw 'Widget tests failed.' }
    }
    & cargo build --release --locked --target-dir $cargoTarget
    if ($LASTEXITCODE) { throw 'Engine build failed.' }
    & $compiler /nologo /codepage:65001 /optimize+ /target:winexe /out:dist\DriftPanel.exe DriftPanel.cs @widgets
    if ($LASTEXITCODE) { throw 'Panel build failed. Close any running copy from dist and try again.' }
    Copy-Item -LiteralPath (Join-Path $cargoTarget 'release\lumen-wall.exe') -Destination dist -Force
    Copy-Item -LiteralPath Gallery.txt -Destination dist -Force
    Copy-Item -Path 'Wallpapers\*.wgsl' -Destination 'dist\Wallpapers' -Force
    Write-Host 'Ready. Open dist\DriftPanel.exe to launch Lumen Wall.'
    if ($Run) { Start-Process -FilePath (Resolve-Path 'dist\DriftPanel.exe') -WindowStyle Normal }
}
finally { Pop-Location }
