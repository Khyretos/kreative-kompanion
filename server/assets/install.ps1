# Fetches the Kompanion runner from this server, checks it, pairs this PC and starts it at every logon.
# This script needs no administrator rights to run.
param([string]$Code = "")

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

if (-not $Code) {
    throw 'Usage: & ([scriptblock]::Create((irm {{SERVER}}/install.ps1))) PAIRING-CODE'
}

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Open PowerShell the normal way, not as administrator, and run the line again."
}

if (-not [Environment]::Is64BitOperatingSystem) {
    throw "Only 64-bit Windows is supported."
}

$dir = Join-Path $env:LOCALAPPDATA "kompanion-runner"
$exe = Join-Path $dir "kompanion-runner.exe"
$new = Join-Path $dir "kompanion-runner.new.exe"
New-Item -ItemType Directory -Force -Path $dir | Out-Null

try {
    try {
        $sum = (Invoke-WebRequest -UseBasicParsing "{{SERVER}}/download/kompanion-runner.exe.sha256").Content
        Invoke-WebRequest -UseBasicParsing "{{SERVER}}/download/kompanion-runner.exe" -OutFile $new
    }
    catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
            throw "This Kompanion server has no program for Windows PCs."
        }
        throw "The download did not work: $($_.Exception.Message)"
    }

    $want = ("$sum".Trim() -split "\s+")[0]
    if ((Get-FileHash $new -Algorithm SHA256).Hash -ne $want) {
        throw "The download is damaged (checksum mismatch). Try again."
    }

    & $new pair "{{SERVER}}" $Code
    if ($LASTEXITCODE -ne 0) {
        throw "Pairing did not work. Make a new line in Kompanion and try again."
    }

    if (Test-Path $exe) {
        Remove-Item "$exe.old" -Force -ErrorAction SilentlyContinue
        Move-Item $exe "$exe.old" -Force
    }

    Move-Item $new $exe -Force

    & $exe install-service
    if ($LASTEXITCODE -ne 0) {
        throw "The PC is paired, but the program could not be started at logon."
    }
}
finally {
    if (Test-Path $new) {
        Remove-Item $new -Force
    }
}

Write-Host "Done. This PC shows up in Kompanion within a minute. Kompanion can do nothing here until you allow a folder."
