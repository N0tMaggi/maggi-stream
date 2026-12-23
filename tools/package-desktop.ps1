<#
.SYNOPSIS
  Collects the installer, a portable ZIP and their checksums in release/ after `tauri build`.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$build = Join-Path $root 'target\release'
$out = Join-Path $root 'release'
$version = (Get-Content -Raw (Join-Path $root 'apps\desktop\src-tauri\tauri.conf.json') | ConvertFrom-Json).version
$name = "maggi-stream-$version-windows-x64"

$installer = Join-Path $build "bundle\nsis\maggi-stream_${version}_x64-setup.exe"
$portable = @(
    (Join-Path $build 'maggi-stream.exe'),
    (Join-Path $root 'apps\desktop\src-tauri\binaries\mpv.exe'),
    (Join-Path $root 'THIRD_PARTY.md')
)

New-Item -ItemType Directory -Force -Path $out | Out-Null
$setup = Join-Path $out "$name-setup.exe"
$zip = Join-Path $out "$name-portable.zip"
Copy-Item -Force -LiteralPath $installer -Destination $setup
Compress-Archive -Force -LiteralPath $portable -DestinationPath $zip

$sums = Get-FileHash -Algorithm SHA256 -LiteralPath $setup, $zip |
    ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path -Leaf $_.Path)" }
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), ($sums -join "`n") + "`n")
Get-ChildItem $out | Select-Object Name, Length
