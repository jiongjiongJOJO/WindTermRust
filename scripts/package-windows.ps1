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

.PARAMETER RequireInstaller
Fail if Inno Setup is unavailable (release builds).
#>
[CmdletBinding(DefaultParameterSetName = 'Installer')]
param(
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc')]
    [string] $Target,
    [string] $Version,
    [string] $OutputDirectory = 'dist',
    [Parameter(ParameterSetName = 'Portable')]
    [switch] $SkipInstaller,
    [Parameter(ParameterSetName = 'Installer')]
    [switch] $RequireInstaller
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $repoRoot

if (-not $Target) {
    $Target = (& rustc -vV | Select-String '^host:').ToString().Split(':', 2)[1].Trim()
}
if (-not $Version) {
    $Version = (& cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages |
        Where-Object { $_.name -eq 'windterm' } | Select-Object -First 1 -ExpandProperty version
}
if ($Version -notmatch '^[0-9]+[.][0-9]+[.][0-9]+$') {
    throw 'Expected a major.minor.patch version'
}
$architecture = if ($Target.StartsWith('aarch64-')) { 'arm64' } else { 'x64' }
$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$stage = Join-Path $repoRoot "target\package-windows-$architecture"

New-Item -ItemType Directory -Force -Path $output | Out-Null
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
& cargo build --locked --release --package windterm --target $Target --features native
if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$binary = Join-Path $targetDir "$Target\release\windterm.exe"
if (-not (Test-Path $binary)) { throw "missing build output: $binary" }
Copy-Item $binary (Join-Path $stage 'windterm.exe') -Force
Copy-Item (Join-Path $repoRoot 'README.md') (Join-Path $stage 'README.md') -Force

Set-Content -LiteralPath (Join-Path $stage 'WindTermRust.cmd') -Encoding Ascii -Value '@start "" "%~dp0windterm.exe" --window %*'

$archive = Join-Path $output "WindTermRust-$Version-$architecture-windows.zip"
if (Test-Path $archive) { Remove-Item $archive -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive

if (-not $SkipInstaller) {
    $isccPath = $null
    $isccCommand = Get-Command 'ISCC.exe' -ErrorAction SilentlyContinue
    if ($isccCommand) { $isccPath = $isccCommand.Source }
    if (-not $isccPath -and ${env:ProgramFiles(x86)}) {
        $knownIscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
        if (Test-Path $knownIscc) { $isccPath = $knownIscc }
    }
    if ($isccPath) {
        $iss = Join-Path $repoRoot 'packaging\windows\windterm.iss'
        & $isccPath "/DAppVersion=$Version" "/DAppArch=$architecture" "/DPayloadDir=$stage" "/O$output" $iss
        if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
        $installer = Join-Path $output "WindTermRust-$Version-$architecture-setup.exe"
        if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw 'Missing Inno Setup output' }
        Write-Output $installer
    } elseif ($RequireInstaller) {
        throw 'ISCC.exe is required to create the installer'
    } else {
        Write-Warning 'ISCC.exe was not found. The zip was created and the installer was skipped.'
    }
}

Write-Output $archive
