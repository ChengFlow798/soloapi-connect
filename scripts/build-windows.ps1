param([switch]$InstallDependencies, [switch]$LocalUnsignedInstaller)
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT -or ![Environment]::Is64BitProcess) {
    throw 'Use 64-bit Windows PowerShell on Windows x64.'
}
$sourceRoot = Split-Path -Parent $PSScriptRoot
foreach ($name in @('node.exe', 'npm.cmd', 'npx.cmd', 'cargo.exe')) {
    if (!(Get-Command $name -ErrorAction SilentlyContinue)) { throw "Missing build tool: $name. See GETTING_STARTED.md." }
}
$previousSigningKey = [Environment]::GetEnvironmentVariable('TAURI_SIGNING_PRIVATE_KEY', 'Process')
$previousSigningPassword = [Environment]::GetEnvironmentVariable('TAURI_SIGNING_PRIVATE_KEY_PASSWORD', 'Process')
if (!$LocalUnsignedInstaller -and !$previousSigningKey) {
    $releaseKey = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.soloapi-connect-release/updater.key'
    if (!(Test-Path -LiteralPath $releaseKey)) {
        throw 'Signed updates require the release computer. For an isolated local installer use -LocalUnsignedInstaller; it cannot be published as an update. Do not copy the release private key to a test computer.'
    }
    $env:TAURI_SIGNING_PRIVATE_KEY = $releaseKey
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
}
Push-Location $sourceRoot
try {
    if ($InstallDependencies -or !(Test-Path -LiteralPath (Join-Path $sourceRoot 'node_modules'))) {
        & npx.cmd --yes pnpm@10.12.3 install --frozen-lockfile
        if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed.' }
    }
    & (Join-Path $PSScriptRoot 'run-regression.ps1') -Stage Source -Source $sourceRoot
    if ($LocalUnsignedInstaller) {
        $localConfigRoot = Join-Path $sourceRoot 'test-results'
        $null = New-Item -ItemType Directory -Path $localConfigRoot -Force
        $localConfig = Join-Path $localConfigRoot ('unsigned-build-' + [Guid]::NewGuid().ToString('N') + '.json')
        [IO.File]::WriteAllText($localConfig, '{"bundle":{"createUpdaterArtifacts":false}}', [Text.UTF8Encoding]::new($false))
        & npm.cmd run tauri -- build --bundles nsis --config $localConfig
    } else {
        & npm.cmd run tauri -- build --bundles nsis
    }
    if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed.' }
    Write-Output (Join-Path $sourceRoot 'src-tauri/target/release/bundle/nsis')
} finally {
    Pop-Location
    [Environment]::SetEnvironmentVariable('TAURI_SIGNING_PRIVATE_KEY', $previousSigningKey, 'Process')
    [Environment]::SetEnvironmentVariable('TAURI_SIGNING_PRIVATE_KEY_PASSWORD', $previousSigningPassword, 'Process')
}
