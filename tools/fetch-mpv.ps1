<#
.SYNOPSIS
  Downloads the tested mpv build, checks it and puts mpv.exe where the apps expect it.
.PARAMETER Archive
  Uses an archive that is already on disk. It has to pass the same check.
#>
[CmdletBinding()]
param([string]$Archive)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$release = '2026-12-23-af4a2cd749'
$file = 'mpv-x86_64-20261223-git-af4a2cd749.7z'
$sha256 = 'a3b34ca1471468bb88df9d49d373f757751281fd823e421e42a51b263dc482e5'
$target = Join-Path $PSScriptRoot '..\apps\desktop\src-tauri\binaries'

$work = Join-Path ([IO.Path]::GetTempPath()) "maggi-mpv-$([Guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $work | Out-Null
try {
    if (-not $Archive) {
        $Archive = Join-Path $work $file
        $url = "https://github.com/zhongfly/mpv-winbuild/releases/download/$release/$file"
        Write-Host "Downloading $url"
        Invoke-WebRequest -Uri $url -OutFile $Archive -UseBasicParsing
    }
    $actual = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash
    if ($actual -ne $sha256) { throw "Checksum mismatch: expected $sha256, got $actual" }

    # The tar of Windows reads 7z archives. The full path avoids the one of Git Bash.
    & "$env:SystemRoot\System32\tar.exe" -xf $Archive -C $work mpv.exe
    if ($LASTEXITCODE -ne 0) { throw 'mpv.exe could not be unpacked' }

    New-Item -ItemType Directory -Force -Path $target | Out-Null
    Move-Item -Force -LiteralPath (Join-Path $work 'mpv.exe') -Destination $target
    Write-Host "Ready: $((Resolve-Path (Join-Path $target 'mpv.exe')).Path)"
}
finally {
    Remove-Item -Recurse -Force -LiteralPath $work
}
