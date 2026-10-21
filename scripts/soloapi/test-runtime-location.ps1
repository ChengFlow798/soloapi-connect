param([string]$Source = '', [string]$ReportDirectory = '')
$ErrorActionPreference='Stop'
$repo=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if (!$Source) {$Source=$repo}
if (!$ReportDirectory) {$ReportDirectory=Join-Path $repo 'test-results/process-readers'}
$null=New-Item -ItemType Directory -Path $ReportDirectory -Force
$fixtureRoot=Join-Path $repo ('.codex-tmp/runtime-location-fixtures/'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $fixtureRoot
$fixture=Join-Path $fixtureRoot 'codex.exe'
Add-Type -OutputAssembly $fixture -OutputType ConsoleApplication -TypeDefinition 'public class Fixture { public static void Main(string[] args) { System.Threading.Thread.Sleep(90000); } }'
$helper=Get-Content -LiteralPath (Join-Path $Source 'src-tauri/src/soloapi/codex-location.ps1') -Raw
$entry=$helper.IndexOf('# SOLOAPI_PROBE_ENTRY');if($entry -lt 0){throw 'Probe entry marker missing'};$helper=$helper.Substring(0,$entry)
& ([ScriptBlock]::Create($helper))
$custom=Join-Path $fixtureRoot ([string][char]0x4e2d+[char]0x6587+' custom home')
$null=New-Item -ItemType Directory -Path $custom
$marker='SOLO_FAKE_SECRET_MUST_NOT_LEAVE_HELPER'
function Probe-Fixture([string]$Arguments,[AllowNull()][string]$ConfigHome) {
  $info=[Diagnostics.ProcessStartInfo]::new($fixture,$Arguments)
  $info.UseShellExecute=$false
  $info.CreateNoWindow=$true
  $info.EnvironmentVariables['SOLO_PROBE_FAKE_KEY']=$marker
  $info.EnvironmentVariables['CODEX_HOME']=$ConfigHome
  $owned=[Diagnostics.Process]::Start($info)
  try {
    if($owned.WaitForExit(100)){throw 'Fixture exited before observation'}
    $result=[SoloCodexLocation]::Scan($owned.Id)
    $json=$result | ConvertTo-Json -Depth 4 -Compress
    if($json.Contains($marker) -or $json.Contains('SOLO_PROBE_FAKE_KEY')){throw 'Environment information leaked'}
    return $result
  } finally {
    if(!$owned.HasExited){$owned.Kill();$owned.WaitForExit()}
    $owned.Dispose()
  }
}
$customResult=Probe-Fixture 'app-server' $custom
if($customResult.matches.Count -ne 1 -or $customResult.matches[0].directory -cne $custom){throw 'Custom Unicode process home not found'}
$prefixedResult=Probe-Fixture '-c model=example app-server --listen stdio://' $custom
if($prefixedResult.matches.Count -ne 1 -or $prefixedResult.matches[0].directory -cne $custom){throw 'Global options before app-server were not handled'}
$wrongRole=Probe-Fixture '-c description=app-server exec' $custom
if($wrongRole.engines -ne 0 -or $wrongRole.matches.Count -ne 0){throw 'Config value was mistaken for the engine subcommand'}
$defaultResult=Probe-Fixture 'app-server' ''
$expected=Join-Path ([Environment]::GetFolderPath('UserProfile')) '.codex'
if($defaultResult.matches.Count -ne 1 -or $defaultResult.matches[0].directory -cne $expected){throw 'Process token default profile not resolved'}
$absent=Join-Path $fixtureRoot 'never-created/.codex'
$missingResult=Probe-Fixture 'app-server' $absent
if($missingResult.matches.Count -ne 1 -or (Test-Path -LiteralPath $absent)){throw 'Read-only detection created a directory'}
[ordered]@{passed=5;customUnicodeEnvironment=$true;globalOptions=$true;subcommandNotConfigValue=$true;processTokenProfile=$true;missingDirectoryNotCreated=$true;fakeEnvironmentSecretNotReturned=$true;target='Task-owned synthetic codex.exe; same-user Windows x64 process reader, no model calls'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $ReportDirectory 'codex-runtime-fixture-tests.json') -Encoding utf8
'PASS: 5 real process-reader fixtures; custom Unicode home, arguments, default profile, no directory creation, no environment secret output.'
