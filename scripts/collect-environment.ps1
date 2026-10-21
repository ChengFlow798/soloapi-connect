param([string]$ReportDirectory = '')
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) { throw 'Windows is required.' }
$bundle = Split-Path -Parent $PSScriptRoot
if (!$ReportDirectory) { $ReportDirectory = Join-Path $bundle ('test-results/environment-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [Guid]::NewGuid().ToString('N').Substring(0,8)) }
$null = New-Item -ItemType Directory -Path $ReportDirectory -Force
$os = Get-CimInstance Win32_OperatingSystem
$computer = Get-CimInstance Win32_ComputerSystem
$packages = @()
$packageWarning = $null
try {
    foreach ($pattern in @('OpenAI.Codex', '*Claude*')) {
        $packages += @(Get-AppxPackage -Name $pattern | Select-Object Name, Version, Architecture)
    }
} catch { $packageWarning = 'Appx inventory unavailable; record installation manually.' }
$tools = [ordered]@{}
foreach ($name in @('git.exe', 'node.exe', 'npm.cmd', 'pnpm.cmd', 'rustup.exe', 'cargo.exe', 'cl.exe', 'claude.exe', 'claude.cmd')) {
    $tools[$name] = [bool](Get-Command $name -ErrorAction SilentlyContinue)
}
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
$configured = [ordered]@{}
foreach ($name in @('CODEX_HOME', 'CLAUDE_CONFIG_DIR', 'CC_SWITCH_TEST_HOME')) {
    $levels = [ordered]@{}
    foreach ($scope in @('Process', 'User', 'Machine')) { $levels[$scope] = ![string]::IsNullOrEmpty([Environment]::GetEnvironmentVariable($name, $scope)) }
    $configured[$name] = $levels
}
$report = [ordered]@{
    collectedAt = (Get-Date).ToString('o')
    osCaption = $os.Caption
    osVersion = $os.Version
    osBuild = $os.BuildNumber
    osArchitecture = $os.OSArchitecture
    is64BitProcess = [Environment]::Is64BitProcess
    elevated = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    memoryGiB = [math]::Round($computer.TotalPhysicalMemory / 1GB, 1)
    hypervisorPresent = $computer.HypervisorPresent
    storePackages = $packages
    packageWarning = $packageWarning
    commandAvailability = $tools
    environmentVariablesConfigured = $configured
    scope = 'Metadata only: no configuration contents, environment values, command lines, credentials or model calls.'
    limitations = 'Command availability is not a complete install/version check. Hypervisor presence does not prove Hyper-V VM management is installed. WebView2 and client versions require actual verification.'
}
$path = Join-Path $ReportDirectory 'environment.json'
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $path -Encoding UTF8
Write-Output "Saved metadata to $path"
