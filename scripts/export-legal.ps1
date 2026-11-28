param([Parameter(Mandatory=$true)][string]$BinaryPath)
$ErrorActionPreference='Stop'
$staRoot=Split-Path -Parent $PSScriptRoot
$staBinary=[IO.Path]::GetFullPath($BinaryPath)
$staOutput=Join-Path $staRoot 'output'
if (-not $staBinary.StartsWith($staOutput+'\',[StringComparison]::OrdinalIgnoreCase) -or -not(Test-Path -LiteralPath $staBinary -PathType Leaf)) { throw 'Exported binary must exist inside project output.' }
$staLegal=Join-Path $staOutput 'legal'
New-Item -ItemType Directory -Path $staLegal -Force | Out-Null
foreach($staName in @('LICENSE','NOTICE','THIRD_PARTY_NOTICES.md','SOURCE_CODE.md','PRIVACY.md','CODE_SIGNING_POLICY.md')) {
    Copy-Item -LiteralPath (Join-Path $staRoot $staName) -Destination (Join-Path $staLegal $staName) -Force
}
Copy-Item -LiteralPath (Join-Path $staRoot 'licenses') -Destination $staLegal -Recurse -Force
Add-Type -AssemblyName System.IO.Compression.FileSystem
$staArchive=[IO.Path]::ChangeExtension($staBinary,'.zip')
$staStream=[IO.File]::Open($staArchive,[IO.FileMode]::Create,[IO.FileAccess]::Write,[IO.FileShare]::None)
$staZip=[IO.Compression.ZipArchive]::new($staStream,[IO.Compression.ZipArchiveMode]::Create)
try {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($staZip,$staBinary,[IO.Path]::GetFileName($staBinary)) | Out-Null
    foreach($staFile in (Get-ChildItem -LiteralPath $staLegal -File -Recurse)) {
        $staRelative=$staFile.FullName.Substring($staLegal.Length+1).Replace('\','/')
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($staZip,$staFile.FullName,('legal/'+$staRelative)) | Out-Null
    }
} finally {$staZip.Dispose();$staStream.Dispose()}
Write-Host 'Standalone ZIP includes the signed EXE and accompanying legal notices.'
Write-Output $staArchive
