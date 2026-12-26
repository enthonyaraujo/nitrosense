# Run in a separate PowerShell process with dist binaries available.
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$dir = Join-Path $root 'npm'
$exe = Join-Path $dir 'nitrosense.exe'
$file = Join-Path $root 'NitroSense CLI.lnk'
$shell = New-Object -ComObject WScript.Shell
$setup = Join-Path $root 'install.ps1'
function Invoke-TestInstall {
    param([switch]$Create)
    & $setup -Packaged -KeepStartup -DesktopDirectory $root -DesktopShortcut:$Create -WarningAction Stop
}
$oldApp = $env:APPDATA
$oldLocal = $env:LOCALAPPDATA
$oldPath = $env:Path
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $env:APPDATA = $root
    $env:LOCALAPPDATA = $root
    $env:Path = "$dir;$oldPath"
    foreach ($name in 'install.ps1','dist\nitrosense.exe','dist\nitrosense-login.exe') {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $root
    }
    Invoke-TestInstall -Create
    $link = $shell.CreateShortcut($file)
    $link.IconLocation = "$env:WINDIR\System32\shell32.dll,1"
    $link.Description = 'Test description'
    $link.Save()
    Invoke-TestInstall
    $link = $shell.CreateShortcut($file)
    if ($link.IconLocation -ne "$exe,0" -or $link.TargetPath -ne $exe -or
        $link.Arguments -ne 'tui' -or $link.Description -ne 'Test description') {
        throw 'Managed shortcut was not refreshed correctly.'
    }
    $link.Arguments = 'status'
    $link.Save()
    $before = (Get-FileHash $file).Hash
    Invoke-TestInstall
    if ((Get-FileHash $file).Hash -ne $before) { throw 'Unrelated shortcut changed.' }
    Remove-Item -LiteralPath $file
    Invoke-TestInstall
    if (Test-Path -LiteralPath $file) { throw 'Deleted shortcut was recreated.' }
    Write-Host 'Icon upgrade checks passed.'
} finally {
    $env:APPDATA = $oldApp
    $env:LOCALAPPDATA = $oldLocal
    $env:Path = $oldPath
    Remove-Item -LiteralPath $root -Recurse -Force
}
