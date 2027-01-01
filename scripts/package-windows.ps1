<#
.SYNOPSIS
Builds WindTermRust and creates a Windows zip and, when Inno Setup is present,
an installer.

.PARAMETER Target
Rust target triple. Defaults to the host target reported by rustc.

.PARAMETER Version
Package version. Defaults to the Cargo package version.

.PARAMETER OutputDirectory
Directory receiving archives and installers.
#>
[CmdletBinding()]
param(
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc')]
    [string] $Target,
    [string] $Version,
    [string] $OutputDirectory = 'dist',
    [switch] $SkipInstaller
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $repoRoot

if (-not $Target) {
    $Target = (& rustc -vV | Select-String '^host:').ToString().Split(':', 2)[1].Trim()
}
if (-not $Version) {
    $Version = (& cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages |
        Where-Object { $_.name -eq 'windterm' } | Select-Object -First 1 -ExpandProperty version
}
$architecture = if ($Target.StartsWith('aarch64-')) { 'arm64' } else { 'x64' }
$output = [IO.Path]::GetFullPath($OutputDirectory)
$stage = Join-Path $repoRoot "target\package-windows-$architecture"

New-Item -ItemType Directory -Force -Path $output | Out-Null
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
& cargo build --locked --release --package windterm --target $Target --features native
if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }

$binary = Join-Path $repoRoot "target\$Target\release\windterm.exe"
if (-not (Test-Path $binary)) { throw "missing build output: $binary" }
Copy-Item $binary (Join-Path $stage 'windterm.exe') -Force
Copy-Item (Join-Path $repoRoot 'README.md') (Join-Path $stage 'README.md') -Force

$archive = Join-Path $output "WindTermRust-$Version-$architecture-windows.zip"
if (Test-Path $archive) { Remove-Item $archive -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive

if (-not $SkipInstaller) {
    $isccPath = $null
    $isccCommand = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($isccCommand) { $isccPath = $isccCommand.Source }
    if (-not $isccPath) {
        $knownIscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
        if (Test-Path $knownIscc) { $isccPath = $knownIscc }
    }
    if ($isccPath) {
        $iss = Join-Path $repoRoot 'packaging\windows\windterm.iss'
        & $isccPath "/DAppVersion=$Version" "/DAppArch=$architecture" "/DSourceDir=$stage" "/O$output" $iss
        if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
    } else {
        Write-Warning 'ISCC.exe was not found. The zip was created and the installer was skipped.'
    }
}

Write-Output $archive

