<#
.SYNOPSIS
  Installs, starts, updates and removes both apps from release/. Only for throwaway build machines.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This would replace the apps installed on this PC.' }

$release = Resolve-Path (Join-Path $PSScriptRoot '..\release')
$files = 'mpv.exe', 'THIRD_PARTY.md'

function Wait-Until([scriptblock]$Condition, [string]$Problem, [int]$Seconds = 60) {
    $end = (Get-Date).AddSeconds($Seconds)
    while (-not (& $Condition)) {
        if ((Get-Date) -gt $end) { throw $Problem }
        Start-Sleep -Milliseconds 500
    }
}

# The running app from this folder, except the process with the given id.
function Find-App([string]$Exe, [int]$Except = 0) {
    Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Exe)) -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $Exe -and $_.Id -ne $Except } | Select-Object -First 1
}

function Wait-App([string]$Exe, [int]$Except = 0) {
    Wait-Until { (Find-App $Exe $Except).MainWindowHandle -gt 0 } "$Exe shows no window."
    $process = Find-App $Exe $Except
    Start-Sleep 5
    if ($process.HasExited) { throw "$Exe ended by itself with $($process.ExitCode)." }
    $process
}

function Get-Hashes([string]$Folder, [string[]]$Names) {
    ($Names | ForEach-Object { (Get-FileHash (Join-Path $Folder $_)).Hash }) -join ' '
}

foreach ($app in 'maggi-stream', 'maggi-stream-lite') {
    $lite = $app -eq 'maggi-stream-lite'
    $name = if ($lite) { 'maggi-stream Lite' } else { $app }
    # What the app passes, see crates/updates/src/edition.rs.
    $arguments = if ($lite) { '/UPDATE' } else { '/P /UPDATE /R /ARGS' }
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
    $setup = Get-ChildItem $release -Filter "$app-?.*-setup.exe" | Select-Object -First 1

    $install = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
    if ($install.ExitCode -ne 0) { throw "The setup of $name ended with $($install.ExitCode)." }
    $folder = (Get-ItemProperty $key).InstallLocation.Trim('"')
    $exe = Join-Path $folder "$app.exe"
    $names = @("$app.exe") + $files
    foreach ($file in $names) {
        if (-not (Test-Path (Join-Path $folder $file))) { throw "$name was installed without $file." }
    }
    if (-not (Test-Path $shortcut)) { throw "$name is missing in the start menu." }
    Write-Host "$name was installed."

    # One more byte makes the files differ from those in the setup. Programs still run with it.
    $new = Get-Hashes $folder $names
    foreach ($file in $names) {
        $stream = [IO.File]::Open((Join-Path $folder $file), 'Append')
        $stream.WriteByte(10)
        $stream.Dispose()
    }
    $old = Get-Hashes $folder $names
    Start-Process $exe
    $process = Wait-App $exe
    Write-Host "$name was started."

    if ($lite) {
        # The last of the files cannot be replaced, so the first ones have to come back.
        $lock = [IO.File]::Open((Join-Path $folder 'THIRD_PARTY.md'), 'Open', 'Read', 'Read')
        $update = Start-Process $setup.FullName -ArgumentList "/S $arguments" -PassThru
        $null = $update.Handle
        $null = $process.CloseMainWindow()
        Wait-Until { $update.HasExited } "The failing update of $name does not end."
        $lock.Dispose()
        if ($update.ExitCode -eq 0) { throw "The failing update of $name reported success." }
        if ((Get-Hashes $folder $names) -ne $old) { throw "$name was damaged by a failed update." }
        $process = Wait-App $exe $process.Id
        Write-Host "$name survived a failed update."
    }

    $update = Start-Process $setup.FullName -ArgumentList $arguments -PassThru
    # Without this the exit code is lost.
    $null = $update.Handle
    # The app closes its window right after starting the setup.
    $null = $process.CloseMainWindow()
    Wait-Until { $update.HasExited } "The update of $name does not end." 120
    if ($update.ExitCode -ne 0) { throw "The update of $name ended with $($update.ExitCode)." }
    if ((Get-Hashes $folder $names) -ne $new) { throw "The update of $name did not replace all files." }
    $process = Wait-App $exe $process.Id
    if (Get-ChildItem $folder -Directory -Filter 'maggi-stream-*') { throw "The update of $name left files behind." }
    Write-Host "$name was updated and runs again."

    Stop-Process -Id $process.Id
    $process.WaitForExit()
    Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
    Wait-Until { -not (Test-Path $exe) -and -not (Test-Path $key) } "$name was not removed."
    if (Test-Path $shortcut) { throw "$name stayed in the start menu." }
    Write-Host "$name was removed."
}
