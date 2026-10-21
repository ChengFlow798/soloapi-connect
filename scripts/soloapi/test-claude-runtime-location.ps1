param([string]$Source = '', [string]$ReportDirectory = '')
$ErrorActionPreference='Stop'
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if (!$Source) {$Source=$repo}
if (!$ReportDirectory) {$ReportDirectory=Join-Path $repo 'test-results/process-readers'}
$null=New-Item -ItemType Directory -Path $ReportDirectory -Force
$root=Join-Path $repo ('.codex-tmp/claude-location-fixtures/'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $root
function Make-Fixture([string]$Name,[string]$Product,[string]$Company,[string]$Leaf) {
  $dir=Join-Path $root $Name;$null=New-Item -ItemType Directory -Path $dir
  $path=Join-Path $dir $Leaf
  $code='using System.Reflection; [assembly: AssemblyProduct("'+$Product+'")] [assembly: AssemblyCompany("'+$Company+'")] public class '+$Name+' { public static void Main(string[] args) { System.Threading.Thread.Sleep(90000); } }'
  Add-Type -TypeDefinition $code -OutputAssembly $path -OutputType ConsoleApplication
  return $path
}
$codeExe=Make-Fixture 'CodeFixture' 'Claude Code' 'Anthropic PBC' 'claude.exe'
$desktopExe=Make-Fixture 'DesktopFixture' 'Claude' 'Anthropic PBC' 'Claude.exe'
$nodeExe=Make-Fixture 'NodeFixture' 'Node.js' 'Node.js' 'node.exe'
$helper=Get-Content -LiteralPath (Join-Path $Source 'src-tauri/src/soloapi/codex-location.ps1') -Raw
$entry=$helper.IndexOf('# SOLOAPI_PROBE_ENTRY');if($entry -lt 0){throw 'Probe entry marker missing'}
& ([ScriptBlock]::Create($helper.Substring(0,$entry)))
$custom=Join-Path $root ([string][char]0x4e2d+[char]0x6587+' custom home')
$local=Join-Path $root 'local-data';$null=New-Item -ItemType Directory -Path $local
$scriptDir=Join-Path $root 'node_modules/@anthropic-ai/claude-code';$null=New-Item -ItemType Directory -Path $scriptDir
$script=Join-Path $scriptDir 'cli.js';Set-Content -LiteralPath $script -Value '// test fixture only' -Encoding ascii
$marker='SOLO_CLAUDE_FAKE_SECRET_MUST_NOT_LEAVE_HELPER'
function Probe-Fixture([string]$Exe,[string]$Arguments,[bool]$Desktop,[hashtable]$Environment) {
  $info=[Diagnostics.ProcessStartInfo]::new($Exe,$Arguments);$info.UseShellExecute=$false;$info.CreateNoWindow=$true
  foreach($name in @('CLAUDE_CONFIG_DIR','CLAUDE_USER_DATA_DIR','CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST')) {$info.EnvironmentVariables[$name]=''}
  $info.EnvironmentVariables['SOLO_FAKE_KEY']=$marker
  $info.EnvironmentVariables['LOCALAPPDATA']=$local
  foreach($name in $Environment.Keys){$info.EnvironmentVariables[$name]=$Environment[$name]}
  $owned=[Diagnostics.Process]::Start($info)
  try {
    if($owned.WaitForExit(100)){throw 'Fixture exited before observation'}
    $found=[SoloCodexLocation]::ScanClaude($Desktop,$owned.Id)
    $json=$found | ConvertTo-Json -Depth 4 -Compress
    if($json.Contains($marker) -or $json.Contains('SOLO_FAKE_KEY')){throw 'Environment secret escaped helper'}
    return $found
  } finally {if(!$owned.HasExited){$owned.Kill();$owned.WaitForExit()};$owned.Dispose()}
}
$native=Probe-Fixture $codeExe '' $false @{CLAUDE_CONFIG_DIR=$custom}
if($native.matches.Count -ne 1 -or $native.matches[0].directory -cne $custom -or $native.matches[0].secondDirectory){throw 'Native custom Code path not identified'}
$default=Probe-Fixture $codeExe '' $false @{USERPROFILE=$custom}
if($default.matches.Count -ne 1 -or $default.matches[0].directory -cne (Join-Path $custom '.claude')){throw 'Code process USERPROFILE not respected'}
$npm=Probe-Fixture $nodeExe ('"'+$script+'"') $false @{CLAUDE_CONFIG_DIR=$custom}
if($npm.matches.Count -ne 1 -or $npm.matches[0].directory -cne $custom){throw 'npm CLI path not identified'}
$unrelated=Probe-Fixture $nodeExe ('unrelated.js "'+$script+'"') $false @{}
if($unrelated.engines -ne 0 -or $unrelated.matches.Count -ne 0){throw 'Unrelated Node argument mistaken for CLI script'}
$desktop=Probe-Fixture $desktopExe '' $true @{CLAUDE_CONFIG_DIR=$custom}
if($desktop.matches.Count -ne 1 -or $desktop.matches[0].directory -cne (Join-Path $local 'Claude') -or $desktop.matches[0].secondDirectory -cne (Join-Path $local 'Claude-3p')){throw 'Desktop paired directories or Code separation failed'}
$child=Probe-Fixture $desktopExe '--type=gpu-process' $true @{}
if($child.engines -ne 0){throw 'Desktop renderer/helper mistaken for main process'}
$wrongTarget=Probe-Fixture $desktopExe '' $false @{}
if($wrongTarget.engines -ne 0){throw 'Desktop process mistaken for Code'}
$managed=Probe-Fixture $codeExe '' $false @{CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST='1'}
if($managed.engines -ne 0){throw 'Host-managed Code treated as standalone user config'}
$override=Probe-Fixture $codeExe '--settings custom.json' $false @{}
if($override.blocked -ne 'settings-override' -or $override.unreadable -ne 1){throw 'Dedicated settings override not detected'}
$special=Probe-Fixture $desktopExe '' $true @{CLAUDE_USER_DATA_DIR=$custom}
if($special.blocked -ne 'custom-desktop'){throw 'Special desktop environment was guessed'}
if(Test-Path -LiteralPath $custom){throw 'Read-only discovery created the missing target directory'}
[ordered]@{passed=10;nativeCodeCustomDirectory=$true;processUserProfile=$true;npmCli=$true;unrelatedNodeRejected=$true;desktopPairedDirectories=$true;rendererExcluded=$true;desktopAndCodeSeparated=$true;hostManagedCodeExcluded=$true;settingsOverrideStopped=$true;specialDesktopStopped=$true;noConfigDirectoryCreated=$true;fakeSecretNotReturned=$true;scope='Task-owned synthetic Windows x64 processes; no login or model requests'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $ReportDirectory 'claude-runtime-fixture-tests.json') -Encoding utf8
'PASS: 10 Claude process-reader fixtures; native/npm Code, Desktop pairing, client isolation, overrides and read-only discovery.'
