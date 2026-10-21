param([switch]$InstallDependencies)
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT -or ![Environment]::Is64BitProcess) {
    throw 'Use 64-bit Windows PowerShell on Windows x64.'
}
$sourceRoot = Split-Path -Parent $PSScriptRoot
foreach ($name in @('node.exe', 'npm.cmd', 'npx.cmd', 'cargo.exe')) {
    if (!(Get-Command $name -ErrorAction SilentlyContinue)) { throw "Missing build tool: $name. See GETTING_STARTED.md." }
}
Push-Location $sourceRoot
try {
    if ($InstallDependencies -or !(Test-Path -LiteralPath (Join-Path $sourceRoot 'node_modules'))) {
        & npx.cmd --yes pnpm@10.12.3 install --frozen-lockfile
        if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed.' }
    }
    & (Join-Path $PSScriptRoot 'run-regression.ps1') -Stage Source -Source $sourceRoot
    & npm.cmd run tauri -- build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed.' }
    Write-Output (Join-Path $sourceRoot 'src-tauri/target/release/bundle/nsis')
} finally { Pop-Location }
