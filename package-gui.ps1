param([Parameter(Mandatory)][string]$GtkRoot)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $GtkRoot).Path
$bin = Join-Path $root 'bin'
$stage = Join-Path "$PSScriptRoot\target" ("gtk-" + [guid]::NewGuid())
$dest = Join-Path $stage 'bin'
$zip = "$PSScriptRoot\dist\gui.zip"
New-Item -ItemType Directory -Path $dest | Out-Null
try {
    $gui = "$dest\nitrosense-gui.exe"
    Copy-Item "$PSScriptRoot\target\gui\release\nitrosense.exe" $gui
    & "$PSScriptRoot\embed-icon.ps1" -Executable $gui
    # Include the runtime import graph, not the compiler or the MSYS environment.
    $queue = New-Object 'System.Collections.Generic.Queue[string]'
    $queue.Enqueue($gui)
    foreach ($rel in @('share\glib-2.0\schemas\gschemas.compiled',
        'share\icons\Adwaita\index.theme',
        'share\icons\Adwaita\symbolic\legacy\emblem-system-symbolic.svg',
        'share\icons\Adwaita\symbolic\ui\window-minimize-symbolic.svg',
        'share\icons\Adwaita\symbolic\ui\window-close-symbolic.svg',
        'lib\gdk-pixbuf-2.0\2.10.0\loaders\pixbufloader_svg.dll')) {
        [void][IO.Directory]::CreateDirectory((Split-Path "$stage\$rel"))
        Copy-Item -LiteralPath "$root\$rel" -Destination "$stage\$rel"
        if ($rel.EndsWith('.dll')) { $queue.Enqueue("$stage\$rel") }
    }
    $cache = 'lib\gdk-pixbuf-2.0\2.10.0\loaders.cache'
    $svg = (Get-Content "$root\$cache" -Raw) -split '\r?\n\r?\n' | Where-Object { $_ -match 'pixbufloader_svg.dll' }
    if (!$svg) { throw 'Missing GTK SVG loader registration' }
    Set-Content "$stage\$cache" -Value $svg -Encoding ASCII
    while ($queue.Count) {
        $imports = & "$bin\objdump.exe" -p $queue.Dequeue()
        if ($LASTEXITCODE) { throw 'Could not inspect PE imports' }
        foreach ($line in $imports) {
            if ($line -notmatch 'DLL Name:\s+([\w.+-]+\.dll)') { continue }
            $name = $Matches[1]
            if (!(Test-Path "$bin\$name") -or (Test-Path "$dest\$name")) { continue }
            Copy-Item -LiteralPath "$bin\$name" -Destination $dest
            $queue.Enqueue("$dest\$name")
        }
    }
    Copy-Item "$root\share\licenses" "$stage\share" -Recurse
    Copy-Item "$PSScriptRoot\src\gui\COPYING" $stage
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    if (Test-Path $zip) { Remove-Item -LiteralPath $zip }
    [IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip)
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
