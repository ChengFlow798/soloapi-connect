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
if ($count -ne 8) { throw "Expected eight syntax checks, got $count" }
"PASS: 6 client launch/detection scripts and 2 nested Claude Code commands parse; no scripts executed."
