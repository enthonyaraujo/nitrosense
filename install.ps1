[CmdletBinding()]
param([switch]$KeepStartup, [switch]$DesktopShortcut, [switch]$Remove,
      [switch]$Packaged, [switch]$BuildSetup, [switch]$Portuguese,
      [string]$GtkRoot,
      [string]$DesktopDirectory = [Environment]::GetFolderPath('DesktopDirectory'))
$ErrorActionPreference = 'Stop'
if (!$GtkRoot) { $GtkRoot = Join-Path $PSScriptRoot '.tools\msys64\ucrt64' }
function Get-SetupText([string]$English, [string]$Brazilian) {
    if ($Portuguese) { return $Brazilian }
    return $English
}
function Invoke-Checked([string]$Program, [string[]]$Options) {
    & $Program @Options
    if ($LASTEXITCODE -ne 0) {
        throw (Get-SetupText "$Program $Options failed ($LASTEXITCODE)" "Falha ao executar $Program $Options ($LASTEXITCODE)")
    }
}
function Get-ManagedAcerTasks([string]$Executable) {
    $raw = & $Executable startup status --json 2>$null
    if ($LASTEXITCODE -ne 0) { throw 'Startup inventory failed.' }
    $status = $raw | ConvertFrom-Json
    if ($status.status -notin 'enabled','disabled','not found' -or
        $status.entries -isnot [array] -or $status.errors.Count -gt 0) {
        throw 'Invalid startup inventory.'
    }
    foreach ($entry in $status.entries) {
        if ($entry.managed -isnot [bool]) { throw 'Unknown task ownership.' }
        if ($entry.managed) { $entry }
    }
}
function Restore-NitroStartup([string]$Executable) {
    $tasks = Join-Path $env:LOCALAPPDATA 'NitroSense-CLI\startup'
    if (!(Test-Path -LiteralPath $tasks) -or !(Get-ChildItem -LiteralPath $tasks -File -Filter '*.disabled')) { return }
    try {
        # A hash alone cannot identify a deleted or modified Acer task.
        # Older CLIs also return an error after restoring all matching tasks
        # when an unrelated stale marker remains. Verify the live state.
        if (@(Get-ManagedAcerTasks $Executable).Count) {
            try { & $Executable startup restore 2>$null | Out-Null }
            catch { Write-Verbose $_.Exception.Message }
            if (@(Get-ManagedAcerTasks $Executable).Count) { throw 'Restore not confirmed.' }
        }
    } catch {
        throw (Get-SetupText 'Unable to verify or restore Acer startup tasks. Run setup as administrator and try again.' 'Não foi possível verificar ou restaurar tarefas da Acer. Execute o instalador como administrador e tente novamente.')
    }
    if (Get-ChildItem -LiteralPath $tasks -File -Filter '*.disabled') {
        Write-Warning (Get-SetupText 'Unmatched Acer task records were preserved.' 'Registros de tarefas da Acer sem correspondência foram preservados.')
    }
}
function New-NitroShortcut([string]$Desktop, [string]$Executable) {
    $file = Join-Path $Desktop 'NitroSense.lnk'
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($file)
    if ((Test-Path -LiteralPath $file) -and ($link.TargetPath -ne $Executable -or $link.Arguments -ne '')) {
        throw (Get-SetupText "Another shortcut already exists at $file" "Já existe outro atalho em $file")
    }
    $link.TargetPath = $Executable
    $link.Arguments = ''
    $link.IconLocation = "$Executable,0"
    $link.WorkingDirectory = Split-Path -Parent $Executable
    $link.Description = Get-SetupText 'NitroSense GUI' 'Painel do NitroSense'
    $link.Save()
    $saved = $shell.CreateShortcut($file)
    if ($saved.TargetPath -ne $Executable -or $saved.Arguments -ne '') {
        throw (Get-SetupText 'Shortcut verification failed.' 'Falha ao verificar o atalho.')
    }
    Write-Host (Get-SetupText "Created $file" "Atalho criado em $file")
}
function Update-NitroIcons([string]$Desktop, [string]$Executable) {
    try {
        $items = @($Executable)
        if ($Desktop) {
            $file = Join-Path $Desktop 'NitroSense.lnk'
            if (Test-Path -LiteralPath $file -PathType Leaf) {
                $link = (New-Object -ComObject WScript.Shell).CreateShortcut($file)
                if ($link.TargetPath -eq $Executable -and $link.Arguments -eq '') {
                    $link.IconLocation = "$Executable,0"
                    $link.Save()
                    $items += $file
                }
            }
        }
        if (!('NitroShellIcons' -as [type])) {
            Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class NitroShellIcons {
    [DllImport("shell32.dll", ExactSpelling = true, CharSet = CharSet.Unicode)]
    private static extern void SHChangeNotify(int eventId, int flags, string item, IntPtr unused);
    public static void Refresh(string[] items) {
        const int SHCNE_ASSOCCHANGED = 0x08000000, SHCNE_UPDATEITEM = 0x2000;
        const int SHCNF_PATHW = 5, SHCNF_FLUSHNOWAIT = 0x2000;
        // Explorer can retain different cached images for each icon size.
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT, null, IntPtr.Zero);
        foreach (string path in items)
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, path, IntPtr.Zero);
    }
}
'@
        }
        [NitroShellIcons]::Refresh($items)
    } catch {
        Write-Warning (Get-SetupText 'Could not refresh the Explorer icons.' 'Não foi possível atualizar os ícones do Explorer.')
    }
}
function Remove-NitroShortcut([string]$File, [string]$Executable, [string]$Arguments) {
    if (!(Test-Path -LiteralPath $File -PathType Leaf)) { return }
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($File)
    if ($link.TargetPath -eq $Executable -and $link.Arguments -eq $Arguments) {
        Remove-Item -LiteralPath $File
    }
}
function Install-NitroGui([string]$Archive, [string]$Directory) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stage = "$Directory-$([guid]::NewGuid())"
    $backup = "$stage-old"
    try {
        [IO.Compression.ZipFile]::ExtractToDirectory($Archive, $stage)
        $hash = (Get-FileHash -LiteralPath "$stage\bin\nitrosense-gui.exe").Hash
        if (!(Test-Path "$stage\bin\libgtk-4-1.dll")) { throw 'GTK runtime missing.' }
        $files = @(Get-ChildItem $stage -Recurse -Force | ForEach-Object { $_.FullName.Substring($stage.Length) })
        if (Test-Path -LiteralPath $Directory) { [IO.Directory]::Move($Directory, $backup) }
        try { [IO.Directory]::Move($stage, $Directory) }
        catch {
            if (Test-Path -LiteralPath $backup) { [IO.Directory]::Move($backup, $Directory) }
            throw
        }
        if (Test-Path -LiteralPath $backup) { Remove-Item -LiteralPath $backup -Recurse -Force }
        return @{sha256=$hash; files=$files}
    } finally {
        if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    }
}
function Build-NitroCli {
    $runtime = (Resolve-Path -LiteralPath $GtkRoot).Path
    $env:Path = "$runtime\bin;$env:Path"
    $env:PKG_CONFIG_PATH = "$runtime\lib\pkgconfig;$runtime\share\pkgconfig"
    $cargo = (Get-Command cargo.exe -ErrorAction SilentlyContinue).Source
    if (!$cargo) {
        $cargo = "$HOME\.cargo\bin\cargo.exe"
        if (!(Test-Path $cargo)) {
            $url = 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe'
            $tmp = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
            try {
                $setup = Join-Path $tmp.FullName 'rustup-init.exe'
                Invoke-Checked curl.exe @('-fsSL','--proto','=https',$url,'-o',$setup)
                $digest = Invoke-Checked curl.exe @('-fsSL','--proto','=https',"$url.sha256")
                if ((Get-FileHash $setup).Hash -ne ($digest -split '\s+')[0]) { throw 'Invalid Rust installer checksum.' }
                Invoke-Checked $setup @('-y','--profile','minimal','--default-host','x86_64-pc-windows-gnu','--default-toolchain','stable')
            } finally {
                Remove-Item -LiteralPath $tmp.FullName -Recurse -Force
            }
        }
    }
    $cargoBin = Split-Path $cargo
    $env:Path = "$cargoBin;$env:Path"
    $target = Join-Path $PSScriptRoot 'target'
    Invoke-Checked $cargo @('test','--locked','--target-dir',$target)
    Invoke-Checked $cargo @('build','--release','--locked','--target-dir',$target)
    New-Item -ItemType Directory -Path 'dist' -Force | Out-Null
    Copy-Item -LiteralPath "$target\release\nitrosense.exe" -Destination 'dist\nitrosense.exe' -Force
    Copy-Item -LiteralPath "$target\release\nitrosense-login.exe" -Destination 'dist\nitrosense-login.exe' -Force
    & "$PSScriptRoot\embed-icon.ps1" -Executable 'dist\nitrosense.exe'
    & "$PSScriptRoot\embed-icon.ps1" -Executable 'dist\nitrosense-login.exe'
    Invoke-Checked $cargo @('build','--locked','--release','--features','desktop','--bin','nitrosense','--target-dir',"$target\gui")
    & "$PSScriptRoot\package-gui.ps1" -GtkRoot $runtime
}
$restartMonitor = $false
$restoreGpu = $false
Push-Location $PSScriptRoot
try {
    if ($BuildSetup) {
        Build-NitroCli
        $compiler = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
        $output = '.\dist\NitroSense-Setup.exe'
        Invoke-Checked $compiler @('/nologo','/codepage:65001','/optimize+','/platform:x64','/target:winexe','/reference:System.Windows.Forms.dll','/reference:System.Drawing.dll',
            "/out:$output",'/win32icon:assets\nitrosense-cli.ico',
            '/resource:dist\nitrosense.exe,nitrosense.exe','/resource:dist\nitrosense-login.exe,nitrosense-login.exe',
            '/resource:dist\gui.zip,gui.zip','/resource:install.ps1,install.ps1','Setup.cs')
        if ((Start-Process -FilePath $output -ArgumentList "--verify" -Wait -PassThru -WindowStyle Hidden).ExitCode -ne 0) { throw "Setup verification failed." }
        return
    }
    $dir = Join-Path $env:APPDATA 'npm'
    $exe = Join-Path $dir 'nitrosense.exe'
    $marker = Join-Path $dir 'nitrosense-cli.install.json'
    $launcher = Join-Path $dir 'nitrosense-login.exe'
    $previous = if (Test-Path -LiteralPath $marker) { Get-Content -LiteralPath $marker -Raw | ConvertFrom-Json }
    $oldHash = $previous.sha256
    $guiDir = Join-Path $dir 'NitroSense-GUI'
    $gui = Join-Path $guiDir 'bin\nitrosense-gui.exe'
    if (Test-Path -LiteralPath $guiDir) {
        if (!$previous.gui.sha256 -or (Get-FileHash -LiteralPath $gui).Hash -ne $previous.gui.sha256) {
            throw "Unmanaged GUI at $guiDir"
        }
        if (Get-Process nitrosense-gui -ErrorAction SilentlyContinue | Where-Object { !$_.Path -or $_.Path -eq $gui }) {
            throw (Get-SetupText 'Close NitroSense GUI and retry.' 'Feche a janela do NitroSense e tente novamente.')
        }
        foreach ($item in @((Get-Item -LiteralPath $guiDir)) + @(Get-ChildItem -LiteralPath $guiDir -Recurse -Force)) {
            if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
                ($item.FullName -ne $guiDir -and $previous.gui.files -notcontains $item.FullName.Substring($guiDir.Length))) {
                throw "Unmanaged GUI content at $($item.FullName)"
            }
        }
    }
    $migrate = $false
    if ($DesktopDirectory) {
        $legacyLink = Join-Path $DesktopDirectory 'NitroSense CLI.lnk'
        if (Test-Path -LiteralPath $legacyLink) {
            $oldLink = (New-Object -ComObject WScript.Shell).CreateShortcut($legacyLink)
            $migrate = $oldLink.TargetPath -eq $exe -and $oldLink.Arguments -eq 'tui'
        }
    }
    if ((Test-Path -LiteralPath $launcher) -and (Get-FileHash -LiteralPath $launcher).Hash -ne $previous.loginSha256) {
        throw (Get-SetupText "Unmanaged file at $launcher" "O instalador não reconhece o arquivo em $launcher")
    }
    $installed = Test-Path -LiteralPath $exe -PathType Leaf
    if ($installed -and (Get-FileHash -LiteralPath $exe).Hash -ne $oldHash) {
        throw (Get-SetupText "Unmanaged file at $exe" "O instalador não reconhece o arquivo em $exe")
    }
    if ($installed) {
        $session = (Get-Process -Id $PID).SessionId
        $active = @(Get-CimInstance Win32_Process -Filter "Name='nitrosense.exe'" |
            Where-Object { $_.ExecutablePath -eq $exe })
        if ($active | Where-Object { $_.SessionId -ne $session -or $_.CommandLine -notmatch '\s--power-worker\s*$' }) {
            throw (Get-SetupText 'Close the NitroSense dashboard and retry.' 'Feche o painel do NitroSense e tente novamente.')
        }
        if ($active.Count) {
            if (!$Remove) {
                $before = Invoke-Checked $exe @('status','--json') | ConvertFrom-Json
                $restoreGpu = $before.mode -eq 'performance' -and $before.power -eq 'ac' -and $before.gpuOffsetMHz -eq 100 -and
                    (!$before.gpuMemoryTargetMHz -or $before.gpuMemoryOffsetMHz -eq $before.gpuMemoryTargetMHz)
            }
            Write-Host (Get-SetupText 'Stopping power monitor...' 'Parando o monitor de energia...')
            Invoke-Checked $exe @('power','stop') | Out-Null
            $restartMonitor = $true
            foreach ($worker in $active) {
                Wait-Process -Id $worker.ProcessId -Timeout 5 -ErrorAction SilentlyContinue
            }
            if (Get-Process -Name nitrosense -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
                throw (Get-SetupText 'CLI still in use. Retry.' 'CLI ainda em uso. Tente novamente.')
            }
        }
    }
    if ($Remove) {
        if (!$installed) { throw (Get-SetupText 'NitroSense is not installed.' 'O NitroSense não está instalado.') }
        Restore-NitroStartup $exe
        $login = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\NitroSense CLI - Restore.lnk'
        Remove-NitroShortcut $login $exe '--login'
        Remove-NitroShortcut $login $exe 'persist apply'
        Remove-NitroShortcut $login $launcher ''
        if (Test-Path -LiteralPath $launcher) { Remove-Item -LiteralPath $launcher }
        if ($DesktopDirectory) {
            Remove-NitroShortcut (Join-Path $DesktopDirectory 'NitroSense.lnk') $gui ''
            Remove-NitroShortcut $legacyLink $exe 'tui'
        }
        if (Test-Path -LiteralPath $guiDir) { Remove-Item -LiteralPath $guiDir -Recurse -Force }
        # The npm directory and its PATH entry are shared with other commands.
        Remove-Item -LiteralPath $exe
        Remove-Item -LiteralPath $marker
        Write-Host (Get-SetupText 'NitroSense has been uninstalled.' 'NitroSense desinstalado.')
        return
    }
    if ($Packaged) {
        $src = Join-Path $PSScriptRoot 'nitrosense.exe'
    } else {
        Build-NitroCli
        $src = Join-Path $PSScriptRoot 'dist\nitrosense.exe'
    }
    Invoke-Checked $src @('--version')
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    $hash = (Get-FileHash $src).Hash
    $guiInfo = Install-NitroGui (Join-Path (Split-Path $src) 'gui.zip') $guiDir
    Copy-Item -LiteralPath $src -Destination $exe -Force
    if ((Get-FileHash $exe).Hash -ne $hash) { throw (Get-SetupText 'Copy verification failed.' 'Falha ao verificar a cópia.') }
    $launcherSource = Join-Path (Split-Path -Parent $src) 'nitrosense-login.exe'
    $loginHash = (Get-FileHash -LiteralPath $launcherSource).Hash
    Copy-Item -LiteralPath $launcherSource -Destination $launcher -Force
    if ((Get-FileHash -LiteralPath $launcher).Hash -ne $loginHash) { throw 'Login launcher verification failed.' }
    @{sha256=$hash;loginSha256=$loginHash;gui=$guiInfo} | ConvertTo-Json -Depth 4 | Set-Content $marker -Encoding UTF8
    Invoke-Checked $exe @('--version')
    Invoke-Checked $exe @('--help') | Out-Null
    $legacy = Join-Path $dir 'nitrosense.cmd'
    if ((Test-Path $legacy) -and (Get-FileHash $legacy).Hash -eq '041361F77BFEF9C80D4FC9FA126C53D589812C12C78E791404007EF089749156') {
        Remove-Item -LiteralPath $legacy
    }
    $userPath = [Environment]::GetEnvironmentVariable('Path','User')
    if (($env:Path -split ';') -notcontains $dir -and ($userPath -split ';') -notcontains $dir) {
        $rest = ($userPath -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
        [Environment]::SetEnvironmentVariable('Path',"$dir;$rest",'User')
    }
    if ($DesktopShortcut -or $migrate) {
        New-NitroShortcut $DesktopDirectory $gui
        if ($migrate) { Remove-NitroShortcut $legacyLink $exe 'tui' }
    }
    if ($installed) {
        Update-NitroIcons $DesktopDirectory $gui
    }
    # Preserve the previous login choice when upgrading the managed executable.
    $login = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\NitroSense CLI - Restore.lnk'
    $access = (Invoke-Checked $exe @('detect','--json') | ConvertFrom-Json).access
    $control = $access -in 'profile','v15-basic'
    if (!$control) {
        Write-Host (Get-SetupText 'Login restore requires a compatible profile. Run nitrosense detect.' 'Restauração no login requer perfil compatível. Execute nitrosense detect.')
        $restartMonitor = $false
    }
    if ($control -and $KeepStartup -and $installed -and (Test-Path -LiteralPath $login)) {
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($login)
        if ($link.TargetPath -eq $exe -and $link.Arguments -in 'persist apply','--login') {
            Invoke-Checked $exe @('persist','enable') | Out-Null
        }
    }
    # Optional one-time import. Clean installations do not require an Acer directory.
    if (Test-Path -LiteralPath 'C:\ProgramData\OEM\NitroSense\ProfilePool\config.json') {
        & $exe profiles --json | Out-Null
        if ($LASTEXITCODE) { Write-Warning 'Could not import Acer scenarios. Run nitrosense profiles to retry.' }
    }
    if ($control -and !$KeepStartup) {
        Invoke-Checked $exe @('persist','enable') | Out-Null
    }
    if ($Packaged) {
        $prefs = Join-Path $env:LOCALAPPDATA 'NitroSense-CLI\preferences'
        [void][IO.Directory]::CreateDirectory($prefs)
        Set-Content -LiteralPath (Join-Path $prefs 'language.txt') -Encoding ASCII -Value (Get-SetupText 'en' 'pt-BR')
    }
    Write-Host (Get-SetupText "Installed NitroSense at $exe" "NitroSense instalado em $exe")
} finally {
    Pop-Location
    if ($restartMonitor -and (Test-Path -LiteralPath $exe)) {
        Write-Host (Get-SetupText 'Restarting power monitor...' 'Reiniciando o monitor de energia...')
        Invoke-Checked $exe @('power','start') | Out-Null
        if ($restoreGpu) {
            $current = Invoke-Checked $exe @('status','--json') | ConvertFrom-Json
            # Stopping a monitor with managed offsets also selects balanced.
            if ($current.mode -eq 'balanced' -and $current.power -eq 'ac') {
                Invoke-Checked $exe @('mode','performance','--wmi') | Out-Null
            }
        }
    }
}
