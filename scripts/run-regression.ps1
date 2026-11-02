param(
    [ValidateSet('All', 'Source', 'ProcessReaders')][string]$Stage = 'All',
    [switch]$InstallDependencies,
    [string]$Source = '',
    [string]$ReportDirectory = ''
)
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit Windows PowerShell on Windows x64.' }
$bundle = Split-Path -Parent $PSScriptRoot
if (!$Source) { $Source = $bundle }
$Source = [IO.Path]::GetFullPath($Source)
if (!(Test-Path -LiteralPath (Join-Path $Source 'src-tauri/Cargo.toml'))) { throw 'Source directory missing.' }
if (!$ReportDirectory) { $ReportDirectory = Join-Path $bundle ('test-results/regression-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [Guid]::NewGuid().ToString('N').Substring(0,8)) }
$ReportDirectory = [IO.Path]::GetFullPath($ReportDirectory)
$null = New-Item -ItemType Directory -Path $ReportDirectory -Force
$steps = New-Object 'System.Collections.Generic.List[object]'
$success = $false
function Invoke-Checked([string]$Name, [string]$File, [string[]]$Arguments) {
    $log = Join-Path $ReportDirectory ($Name + '.log')
    Write-Output "Running $Name"
    $previous = $ErrorActionPreference
    $exitCode = -1
    try {
        $ErrorActionPreference = 'Continue'
        & $File @Arguments 2>&1 | Out-File -LiteralPath $log -Encoding UTF8
        $exitCode = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previous }
    $steps.Add([ordered]@{name=$Name; exitCode=$exitCode; log=([IO.Path]::GetFileName($log))})
    if ($exitCode -ne 0) { throw "$Name failed (exit $exitCode). See $log" }
    Write-Output "PASS: $Name"
}
Push-Location $Source
try {
    if ($Stage -in @('All', 'Source')) {
        foreach ($name in @('node.exe', 'npm.cmd', 'npx.cmd', 'cargo.exe')) {
            if (!(Get-Command $name -ErrorAction SilentlyContinue)) { throw "Missing build tool: $name. See TEST_PLAN.md." }
        }
        if ($InstallDependencies) { Invoke-Checked 'dependency-install' 'npx.cmd' @('--yes', 'pnpm@10.12.3', 'install', '--frozen-lockfile') }
        if (!(Test-Path -LiteralPath (Join-Path $Source 'node_modules'))) { throw 'Dependencies are missing; rerun with -InstallDependencies after preparing build tools.' }
        Invoke-Checked 'typecheck' 'npm.cmd' @('run', 'typecheck')
        Invoke-Checked 'launch-syntax' 'powershell.exe' @('-NoProfile', '-File', (Join-Path $bundle 'scripts/soloapi/check-launch.ps1'), '-Source', $Source)
        Invoke-Checked 'rust-format' 'cargo.exe' @('fmt', '--all', '--manifest-path', 'src-tauri/Cargo.toml', '--', '--check')
        Invoke-Checked 'rust-clippy' 'cargo.exe' @('clippy', '--manifest-path', 'src-tauri/Cargo.toml', '--lib', '--', '-D', 'warnings')
        $previousHome = [Environment]::GetEnvironmentVariable('CC_SWITCH_TEST_HOME', 'Process')
        try {
            $env:CC_SWITCH_TEST_HOME = Join-Path $ReportDirectory 'unit-test-home'
            $null = New-Item -ItemType Directory -Path $env:CC_SWITCH_TEST_HOME -Force
            Invoke-Checked 'native-soloapi-tests' 'cargo.exe' @('test', '--manifest-path', 'src-tauri/Cargo.toml', '--lib', 'soloapi', '--', '--test-threads=1')
        } finally { [Environment]::SetEnvironmentVariable('CC_SWITCH_TEST_HOME', $previousHome, 'Process') }
        Invoke-Checked 'frontend-tests' 'npm.cmd' @('run', 'test:unit', '--', 'src/components/soloapi/SoloWelcome.test.tsx', 'src/components/soloapi/SoloUpdater.test.tsx', 'src/components/soloapi/AccountWallet.test.tsx', 'src/components/soloapi/ConfigLocationPanel.test.tsx', 'src/components/soloapi/groupCategories.test.ts')
        Invoke-Checked 'renderer-build' 'npm.cmd' @('run', 'build:renderer')
    }
    if ($Stage -in @('All', 'ProcessReaders')) {
        foreach ($name in @('test-runtime-location', 'test-claude-runtime-location')) {
            Invoke-Checked $name 'powershell.exe' @('-NoProfile', '-File', (Join-Path $bundle ('scripts/soloapi/' + $name + '.ps1')), '-Source', $Source, '-ReportDirectory', $ReportDirectory)
        }
    }
    $success = $true
} finally {
    Pop-Location
    [ordered]@{stage=$Stage; success=$success; steps=@($steps.ToArray()); scope='Source checks and/or task-owned synthetic processes only; not real client E2E.'} | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $ReportDirectory 'summary.json') -Encoding UTF8
}
Write-Output "Results: $ReportDirectory"
