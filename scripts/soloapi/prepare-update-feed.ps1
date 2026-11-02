param(
    [Parameter(Mandatory=$true)][string]$PackageVersion,
    [Parameter(Mandatory=$true)][string]$Installer,
    [Parameter(Mandatory=$true)][string]$Signature,
    [Parameter(Mandatory=$true)][string]$NotesFile,
    [Parameter(Mandatory=$true)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
if ($PackageVersion -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { throw 'Invalid package version' }
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$signatureText = ([IO.File]::ReadAllText((Resolve-Path -LiteralPath $Signature).Path)).Trim()
$decoded = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($signatureText))
if (-not $decoded.StartsWith('untrusted comment:') -or -not $decoded.Contains('trusted comment:')) { throw 'Invalid updater signature format' }
if ((Get-Item -LiteralPath $installerPath).Length -lt 1048576) { throw 'Installer unexpectedly small' }
$destinationRoot = [IO.Path]::GetFullPath($OutputDirectory)
$artifactName = "SusuanToken-$PackageVersion-windows-x64-setup.exe"
$releaseDir = Join-Path $destinationRoot "releases/$PackageVersion"
if (Test-Path -LiteralPath $releaseDir) { throw 'Immutable version directory already exists' }
[void](New-Item -ItemType Directory -Path $releaseDir -Force)
[void](New-Item -ItemType Directory -Path (Join-Path $destinationRoot 'beta') -Force)
Copy-Item -LiteralPath $installerPath -Destination (Join-Path $releaseDir $artifactName)
[IO.File]::WriteAllText((Join-Path $releaseDir "$artifactName.sig"), $signatureText, [Text.UTF8Encoding]::new($false))
$packageHash = (Get-FileHash -LiteralPath $installerPath -Algorithm SHA256).Hash.ToLowerInvariant()
$feed = [ordered]@{
    version = $PackageVersion
    notes = [IO.File]::ReadAllText((Resolve-Path -LiteralPath $NotesFile).Path)
    pub_date = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            url = "https://susuantoken.com/downloads/connect/releases/$PackageVersion/$artifactName"
            signature = $signatureText
        }
    }
}
[IO.File]::WriteAllText((Join-Path $destinationRoot 'beta/latest.json'), ($feed | ConvertTo-Json -Depth 6)+"`n", [Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $releaseDir 'SHA256SUMS.txt'), "$packageHash  $artifactName`n", [Text.UTF8Encoding]::new($false))
[ordered]@{version=$PackageVersion;installer=$artifactName;sha256=$packageHash;feed=(Join-Path $destinationRoot 'beta/latest.json')} | ConvertTo-Json
