<#
.SYNOPSIS
  Builds the Windows files of a release on this PC, in release/.
.DESCRIPTION
  The compilers write the paths of source files into the programs. Those contain the name
  of the user, so they are cut, and the build fails if one is left.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $HOME '.rustup' }
$separator = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$root=maggi-stream"
    "--remap-path-prefix=$cargo=cargo"
    "--remap-path-prefix=$rustup=rustup"
) -join $separator
# For the speech engine, which is C++.
$env:CL = "/d1trimfile:$cargo\"

function Invoke-Step([scriptblock]$step) {
    & $step
    if ($LASTEXITCODE -ne 0) { throw "Failed with exit code ${LASTEXITCODE}: $step" }
}

Push-Location $root
try {
    # Cargo does not notice a change of CL.
    Invoke-Step { cargo clean --release --locked -p transcribe-cpp-sys }
    Invoke-Step { npm run build -w '@maggi-stream/desktop' -- -- --locked }
    Invoke-Step { cargo build --release --locked -p maggi-stream-lite }
    foreach ($app in 'maggi-stream', 'maggi-stream-lite') {
        $bytes = [IO.File]::ReadAllBytes((Join-Path $root "target\release\$app.exe"))
        # Without the zeros, UTF-16 reads like ASCII.
        $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes).Replace("`0", '')
        foreach ($path in $HOME, $HOME.Replace('\', '/'), $root) {
            if ($text.IndexOf($path, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "$app.exe contains a path of this PC."
            }
        }
    }
    & (Join-Path $PSScriptRoot 'package-desktop.ps1')
}
finally {
    Pop-Location
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS, Env:CL
}
