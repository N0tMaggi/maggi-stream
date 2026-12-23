<#
.SYNOPSIS
  Installs, starts and removes both apps from release/. Only for throwaway build machines.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This would replace the apps installed on this PC.' }

$release = Resolve-Path (Join-Path $PSScriptRoot '..\release')

function Wait-Until([scriptblock]$Condition, [string]$Problem, [int]$Seconds = 60) {
    $end = (Get-Date).AddSeconds($Seconds)
    while (-not (& $Condition)) {
        if ((Get-Date) -gt $end) { throw $Problem }
        Start-Sleep -Milliseconds 500
    }
}

foreach ($app in 'maggi-stream', 'maggi-stream-lite') {
    $name = if ($app -eq 'maggi-stream') { $app } else { 'maggi-stream Lite' }
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
    $setup = Get-ChildItem $release -Filter "$app-?.*-setup.exe" | Select-Object -First 1

    $install = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
    if ($install.ExitCode -ne 0) { throw "The setup of $name ended with $($install.ExitCode)." }
    $folder = (Get-ItemProperty $key).InstallLocation.Trim('"')
    foreach ($file in "$app.exe", 'mpv.exe', 'THIRD_PARTY.md') {
        if (-not (Test-Path (Join-Path $folder $file))) { throw "$name was installed without $file." }
    }
    if (-not (Test-Path $shortcut)) { throw "$name is missing in the start menu." }

    $process = Start-Process (Join-Path $folder "$app.exe") -PassThru
    Wait-Until { $process.Refresh(); $process.HasExited -or $process.MainWindowHandle -ne 0 } "$name shows no window."
    Start-Sleep 5
    if ($process.HasExited) { throw "$name ended by itself with $($process.ExitCode)." }
    Stop-Process -Id $process.Id
    $process.WaitForExit()

    Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
    Wait-Until { -not (Test-Path (Join-Path $folder "$app.exe")) -and -not (Test-Path $key) } "$name was not removed."
    if (Test-Path $shortcut) { throw "$name stayed in the start menu." }
    Write-Host "$name was installed, started and removed."
}
