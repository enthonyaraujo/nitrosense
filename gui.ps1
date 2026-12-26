[CmdletBinding()]
param(
    [switch]$Preview,
    [string]$GtkRoot
)
$ErrorActionPreference = 'Stop'
if (!$GtkRoot) { $GtkRoot = Join-Path $PSScriptRoot '.tools\msys64\ucrt64' }
$oldPath = $env:Path
$oldPkg = $env:PKG_CONFIG_PATH
$oldDebug = $env:CARGO_PROFILE_DEV_DEBUG
Push-Location $PSScriptRoot
try {
    $root = (Resolve-Path -LiteralPath $GtkRoot).Path
    $env:Path = "$root\bin;$oldPath"
    $env:PKG_CONFIG_PATH = "$root\lib\pkgconfig;$root\share\pkgconfig"
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    & pkg-config --atleast-version=4.8 gtk4
    if ($LASTEXITCODE) { throw 'GTK 4.8+ is required.' }
    $options = @('gui')
    if ($Preview) { $options += '--preview' }
    & cargo run --locked --features gui --bin nitrosense -- @options
    if ($LASTEXITCODE) { throw 'NitroSense GUI failed.' }
} finally {
    $env:Path = $oldPath
    $env:PKG_CONFIG_PATH = $oldPkg
    $env:CARGO_PROFILE_DEV_DEBUG = $oldDebug
    Pop-Location
}
