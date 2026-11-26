param([ValidateSet('All','Windows','Android')][string]$Platform='All', [switch]$LockHeld, [switch]$CheckOnly)
$ErrorActionPreference='Stop'
$staRoot=Split-Path -Parent $PSScriptRoot
$staTools=Join-Path $staRoot '.tools'
$staLock=$null
$staTranscript=$false
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
$ProgressPreference='SilentlyContinue'
. (Join-Path $PSScriptRoot 'download.ps1')

function Get-StaPackage([string]$Url,[string]$Destination,[string]$Hash,[string]$Algorithm='SHA256') {
    if (-not $Url.StartsWith('https://')) { throw 'Package downloads must use HTTPS.' }
    if (-not $Hash -or $Hash -notmatch '^[a-fA-F0-9]+$') { throw "Missing publisher checksum: $Url" }
    if ((Test-Path -LiteralPath $Destination) -and (Get-FileHash -LiteralPath $Destination -Algorithm $Algorithm).Hash -eq $Hash) { Write-Host "Already downloaded and verified: $Destination"; return }
    New-Item -ItemType Directory -Path (Split-Path -Parent $Destination) -Force | Out-Null
    Write-Host "Downloading: $Url"
    # Keep incomplete downloads separate. A failed transfer is retried next run.
    Invoke-StaDownload $Url "$Destination.part"
    Write-Host "Verifying $Algorithm checksum: $Destination"
    if ((Get-FileHash -LiteralPath "$Destination.part" -Algorithm $Algorithm).Hash -ne $Hash) { throw "Checksum mismatch: $Url" }
    Move-Item -LiteralPath "$Destination.part" -Destination $Destination -Force
}
function Get-StaGithubAsset([string]$Repository,[string]$Tag,[string]$Name,[string]$Destination) {
    $staRelease=Invoke-RestMethod "https://api.github.com/repos/$Repository/releases/tags/$Tag"
    $staAsset=$staRelease.assets | Where-Object name -EQ $Name | Select-Object -First 1
    if (-not $staAsset -or $staAsset.digest -notmatch '^sha256:([a-fA-F0-9]{64})$') { throw "No verified release asset: $Repository $Tag $Name" }
    Get-StaPackage $staAsset.browser_download_url $Destination $Matches[1]
}
function Install-StaSevenZip {
    $staSystem=Join-Path $env:ProgramFiles '7-Zip\7z.exe'
    if (Test-Path -LiteralPath $staSystem) { return }
    $staSeven=Join-Path $staTools '7zip\7z.exe'
    if (Test-Path -LiteralPath $staSeven) { return }
    $staBootstrap=Join-Path $staTools 'downloads\7zr.exe'
    $staArchive=Join-Path $staTools 'downloads\7z2606-x64.exe'
    Get-StaGithubAsset 'ip7z/7zip' '26.06' '7zr.exe' $staBootstrap
    Get-StaGithubAsset 'ip7z/7zip' '26.06' '7z2606-x64.exe' $staArchive
    & $staBootstrap x $staArchive "-o$(Join-Path $staTools '7zip')" -y
    if ($LASTEXITCODE -ne 0 -or -not(Test-Path -LiteralPath $staSeven)) { throw 'Cannot extract portable 7-Zip.' }
}
function Install-StaAndroid {
    . (Join-Path $PSScriptRoot 'android-env.ps1')
    if (-not $env:JAVA_HOME -or -not(Test-Path (Join-Path $env:JAVA_HOME 'bin\javac.exe'))) {
        $staJdk=(Invoke-RestMethod 'https://api.adoptium.net/v3/assets/latest/21/hotspot?architecture=x64&image_type=jdk&os=windows&vendor=eclipse')[0].binary.package
        $staZip=Join-Path $staTools 'downloads\jdk21.zip'
        Get-StaPackage $staJdk.link $staZip $staJdk.checksum
        Write-Host 'Extracting JDK 21...'
        Expand-Archive -LiteralPath $staZip -DestinationPath (Join-Path $staTools 'jdk') -Force
        $staJava=Get-ChildItem (Join-Path $staTools 'jdk') -Directory | Where-Object {Test-Path (Join-Path $_.FullName 'bin\javac.exe')} | Sort-Object Name -Descending | Select-Object -First 1
        if (-not $staJava) { throw 'JDK extraction did not produce javac.exe.' }
        $env:JAVA_HOME=$staJava.FullName
    }
    $staJavaInfo=(& (Join-Path $env:JAVA_HOME 'bin\java.exe') --version | Out-String)
    if ($LASTEXITCODE -ne 0 -or $staJavaInfo -notmatch '(?m)^(openjdk|java) 21[. ]') { throw 'Android requires JDK 21. Set JAVA_HOME to JDK 21 or unset it to download a portable JDK.' }
    $staRequired=@{
        'platform-tools'='platform-tools\adb.exe'
        'platforms;android-36'='platforms\android-36\android.jar'
        'build-tools;36.0.0'='build-tools\36.0.0\apksigner.bat'
        'ndk;27.2.12479018'='ndk\27.2.12479018\source.properties'
    }
    $staMissing=@($staRequired.Keys | Where-Object {-not(Test-Path (Join-Path $env:ANDROID_HOME $staRequired[$_]))})
    if ($staMissing.Count) {
        $staManager=Join-Path $env:ANDROID_HOME 'cmdline-tools\19.0\bin\sdkmanager.bat'
        if (-not(Test-Path -LiteralPath $staManager)) {
            $staRepo=[xml](Invoke-WebRequest -UseBasicParsing 'https://dl.google.com/android/repository/repository2-3.xml').Content
            $staPackage=$staRepo.SelectSingleNode("//*[local-name()='remotePackage' and @path='cmdline-tools;19.0']")
            $staArchive=$staPackage.archives.archive | Where-Object {$_.'host-os' -eq 'windows'} | Select-Object -First 1
            if (-not $staArchive -or $staArchive.complete.url -notmatch '^[a-zA-Z0-9_.-]+\.zip$') { throw 'Cannot resolve official Android command-line tools 19.0.' }
            $staZip=Join-Path $staTools 'downloads\android-commandline19.zip'
            Get-StaPackage ('https://dl.google.com/android/repository/'+$staArchive.complete.url) $staZip $staArchive.complete.checksum.InnerText $staArchive.complete.checksum.type
            $staStage=Join-Path $staTools 'downloads\android-commandline19'
            Write-Host 'Extracting Android command-line tools...'
            Expand-Archive -LiteralPath $staZip -DestinationPath $staStage -Force
            $staDest=Join-Path $env:ANDROID_HOME 'cmdline-tools\19.0'
            New-Item -ItemType Directory -Path $staDest -Force | Out-Null
            Copy-Item (Join-Path $staStage 'cmdline-tools\*') -Destination $staDest -Recurse -Force
        }
        $staOldJavaOptions=$env:JAVA_TOOL_OPTIONS
        try {
            # Work around this host's Java Unix-domain pipe failure without OS changes.
            . (Join-Path $PSScriptRoot 'java-tcp-pipes.ps1')
            Write-Host 'Accepting Android SDK licenses for the requested build packages.'
            1..100 | ForEach-Object {'y'} | & $staManager "--sdk_root=$env:ANDROID_HOME" --licenses
            if ($LASTEXITCODE -ne 0) { throw 'Android SDK license preparation failed.' }
            & $staManager "--sdk_root=$env:ANDROID_HOME" @staMissing
            if ($LASTEXITCODE -ne 0) { throw 'Android SDK/NDK installation failed. Run install-package.bat to retry.' }
        } finally { $env:JAVA_TOOL_OPTIONS=$staOldJavaOptions }
    }
    foreach ($staId in $staRequired.Keys) {
        if (-not(Test-Path (Join-Path $env:ANDROID_HOME $staRequired[$staId]))) { throw "Missing installed Android package: $staId" }
    }
    & rustup.exe target add aarch64-linux-android
    if ($LASTEXITCODE -ne 0) { throw 'Cannot install the Android Rust target.' }
    Write-Host "Android ready: JDK 21, SDK 36, build-tools 36.0.0, NDK 27.2.12479018. SDK: $env:ANDROID_HOME"
}
try {
    if (-not $LockHeld) {
        . (Join-Path $PSScriptRoot 'build-lock.ps1')
        $staLock=Enter-StaBuildLock $staRoot
    }
    New-Item -ItemType Directory -Path (Join-Path $staRoot 'output') -Force | Out-Null
    Start-Transcript -LiteralPath (Join-Path $staRoot 'output\install-package.log') -Force | Out-Null
    $staTranscript=$true
    $env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"
    foreach ($staCommand in @('node.exe','npm.cmd','rustup.exe','cargo.exe','tar.exe')) {
        if (-not(Get-Command $staCommand -ErrorAction SilentlyContinue)) { throw "Missing $staCommand. Install Node.js 22.12+ and Rust MSVC first; see README.md." }
    }
    if ($CheckOnly) { Write-Host 'Base prerequisites found. No packages downloaded (CheckOnly).'; return }
    New-Item -ItemType Directory -Path $staTools -Force | Out-Null
    & rustup.exe component add rustfmt clippy
    if ($LASTEXITCODE -ne 0) { throw 'Cannot prepare rustfmt/clippy.' }
    Install-StaSevenZip
    & (Join-Path $PSScriptRoot 'setup-portable.ps1')
    if ($Platform -ne 'Windows') { Install-StaAndroid }
    Write-Host 'PACKAGE INSTALLATION SUCCESSFUL. Signing keys and application data were not changed.'
} catch {
    Write-Host "PACKAGE INSTALLATION FAILED: $($_.Exception.Message)" -ForegroundColor Red
    throw
} finally {
    if ($staTranscript) { Stop-Transcript | Out-Null }
    if ($staLock) { Exit-StaBuildLock $staLock }
}
