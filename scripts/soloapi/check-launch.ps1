param([string]$Source = (Join-Path $PSScriptRoot '../..'))
$ErrorActionPreference = 'Stop'
$sourceText = Get-Content -LiteralPath (Join-Path $Source 'src-tauri/src/soloapi.rs') -Raw
$lines = $sourceText -split "`n" | Where-Object { $_ -match '=> r#' -and $_ -match 'Start-Process' }
$count = 0
foreach ($line in $lines) {
  $script = [regex]::Match($line, 'r#"(.*)"#').Groups[1].Value
  $tokens = $null
  $parseErrors = $null
  $ast = [Management.Automation.Language.Parser]::ParseInput($script, [ref]$tokens, [ref]$parseErrors)
  if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
  $count++
  if ($script -match 'Start-Process powershell.exe') {
    $inner = $ast.FindAll({param($node) $node -is [Management.Automation.Language.StringConstantExpressionAst] -and $node.Value.StartsWith('& {')}, $true)
    if ($inner.Count -ne 1) { throw 'Nested launch command missing' }
    $null = [Management.Automation.Language.Parser]::ParseInput($inner[0].Value, [ref]$tokens, [ref]$parseErrors)
    if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
    $count++
  }
}
$versionSource = Get-Content -LiteralPath (Join-Path $Source 'src-tauri/src/soloapi/model_sync.rs') -Raw
$versionScript = [regex]::Match($versionSource, 'let script = r#"(.*)"#;').Groups[1].Value
if (!$versionScript) { throw 'Claude Code version inspection script missing' }
$null = [Management.Automation.Language.Parser]::ParseInput($versionScript, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
$count++
if ($count -ne 9) { throw "Expected nine syntax checks, got $count" }
"PASS: 6 launch/detection scripts, 2 nested commands and 1 version inspection parse; no scripts executed."
