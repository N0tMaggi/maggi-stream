<#
.SYNOPSIS
  Collects the installers, the portable ZIPs and their checksums in release/.
.DESCRIPTION
  Run it after `tauri build` and `cargo build --release -p maggi-stream-lite`.
  The installer of Lite uses the NSIS that `tauri build` has downloaded.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$build = Join-Path $root 'target\release'
$out = Join-Path $root 'release'
$mpv = Join-Path $root 'apps\desktop\src-tauri\binaries\mpv.exe'
$notice = Join-Path $root 'THIRD_PARTY.md'
$version = (Get-Content -Raw (Join-Path $root 'apps\desktop\src-tauri\tauri.conf.json') | ConvertFrom-Json).version

New-Item -ItemType Directory -Force -Path $out | Out-Null
$files = foreach ($app in 'maggi-stream', 'maggi-stream-lite') {
    $exe = Join-Path $build "$app.exe"
    $setup = Join-Path $out "$app-$version-windows-x64-setup.exe"
    $zip = Join-Path $out "$app-$version-windows-x64-portable.zip"
    if ($app -eq 'maggi-stream') {
        Copy-Item -Force -LiteralPath (Join-Path $build "bundle\nsis\maggi-stream_${version}_x64-setup.exe") -Destination $setup
    }
    else {
        # The folder has the version in its name, such as NSIS-3.13.
        $makensis = Get-Item (Join-Path $env:LOCALAPPDATA 'tauri\NSIS*\makensis.exe') |
            Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty FullName
        if (-not $makensis) { throw 'NSIS is missing. Run `tauri build` first.' }
        & $makensis /V2 /WX /INPUTCHARSET UTF8 "/DVERSION=$version" "/DEXE=$exe" "/DMPV=$mpv" "/DNOTICE=$notice" "/DOUT=$setup" (Join-Path $root 'apps\lite\installer.nsi')
        if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }
    }
    Compress-Archive -Force -LiteralPath $exe, $mpv, $notice -DestinationPath $zip
    $setup
    $zip
}

$sums = Get-FileHash -Algorithm SHA256 -LiteralPath $files |
    ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path -Leaf $_.Path)" }
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), ($sums -join "`n") + "`n")
Get-ChildItem $out | Select-Object Name, Length
