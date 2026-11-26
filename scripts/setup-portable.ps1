$ErrorActionPreference = 'Stop'
$staRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'download.ps1')
$staTools = Join-Path $staRoot '.tools'
New-Item -ItemType Directory -Path $staTools -Force | Out-Null

function Get-ReleaseAsset([string]$Repository, [string]$Tag, [string]$Name, [string]$Destination) {
    $release = Invoke-RestMethod "https://api.github.com/repos/$Repository/releases/tags/$Tag"
    $asset = $release.assets | Where-Object name -EQ $Name | Select-Object -First 1
    if (-not $asset) { throw "Official release asset not found: $Name" }
    Write-Host "Downloading $Name from $Repository..."
    Invoke-StaDownload $asset.browser_download_url "$Destination.part"
    if ($asset.digest -and $asset.digest.StartsWith('sha256:')) {
        $expected = $asset.digest.Substring(7)
        Write-Host "Verifying SHA256: $Name"
        $stream=[IO.File]::OpenRead("$Destination.part")
        $sha=[Security.Cryptography.SHA256]::Create()
        try { $actual=[BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant() }
        finally { $sha.Dispose(); $stream.Dispose() }
        if ($actual -ne $expected) { throw "SHA256 verification failed: $Name" }
    } else {
        Write-Host 'GitHub does not provide a digest for this asset; HTTPS publisher URL was used.'
    }
    Move-Item -LiteralPath "$Destination.part" -Destination $Destination -Force
}

if (-not (Test-Path (Join-Path $staTools 'llvm\bin\clang-cl.exe'))) {
    $sevenZip = Join-Path $env:ProgramFiles '7-Zip\7z.exe'
    if (-not (Test-Path -LiteralPath $sevenZip)) { $sevenZip=Join-Path $staTools '7zip\7z.exe' }
    if (-not (Test-Path -LiteralPath $sevenZip)) { throw 'Portable setup requires 7-Zip to extract official LLVM. Install 7-Zip or provide .tools\llvm\bin\clang-cl.exe and lld-link.exe.' }
    $archive = Join-Path $staTools 'llvm-archive.exe'
    Get-ReleaseAsset 'llvm/llvm-project' 'llvmorg-21.1.8' 'LLVM-21.1.8-win64.exe' $archive
    # Extract the compiler payload only. Never run the LLVM installer.
    Write-Host 'Extracting portable LLVM...'
    & $sevenZip x $archive "-o$(Join-Path $staTools 'llvm')" -y 'bin/clang.exe' 'bin/clang-cl.exe' 'bin/lld-link.exe' 'bin/llvm-lib.exe' 'bin/llvm-rc.exe' 'bin/llvm-ar.exe' 'lib/clang/*'
    if ($LASTEXITCODE -ne 0) { throw 'Could not extract portable LLVM.' }
}
$xwin = Join-Path $staTools 'xwin-0.10.0-x86_64-pc-windows-msvc\xwin.exe'
if (-not (Test-Path $xwin)) {
    $archive = Join-Path $staTools 'xwin.tar.gz'
    Get-ReleaseAsset 'Jake-Shadle/xwin' '0.10.0' 'xwin-0.10.0-x86_64-pc-windows-msvc.tar.gz' $archive
    & tar -xf $archive -C $staTools
    if ($LASTEXITCODE -ne 0) { throw 'Could not extract xwin.' }
}
if (-not (Test-Path (Join-Path $staTools 'windows-sdk\VC\Tools\MSVC'))) {
    Push-Location $staRoot
    try {
        # Downloads official Microsoft CRT/SDK packages, accepting their licenses; no system installation.
        & $xwin --accept-license --arch x86_64 splat --output (Join-Path $staTools 'windows-sdk') --disable-symlinks --preserve-ms-arch-notation --use-winsysroot-style
        if ($LASTEXITCODE -ne 0) { throw 'Could not prepare portable Microsoft CRT/SDK packages.' }
    } finally { Pop-Location }
}
Write-Host 'Portable LLVM + Microsoft CRT/SDK ready. Visual Studio Build Tools was not installed.'
