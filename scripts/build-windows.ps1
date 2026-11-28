param([switch]$SkipChecks, [switch]$NoSetup, [switch]$CheckOnly, [string]$SigningKeyPath, [ValidateSet('Auto','SelfSigned','None')][string]$AuthenticodeMode='Auto')
$ErrorActionPreference = 'Stop'
$OutputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = $OutputEncoding
$staRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'build-lock.ps1')
$staBuildLock = Enter-StaBuildLock $staRoot
$staOutput = Join-Path $staRoot 'output'
New-Item -ItemType Directory -Path $staOutput -Force | Out-Null
Start-Transcript -Path (Join-Path $staOutput 'build.log') -Force | Out-Null
$staBuildStatus = 'failed'
$staStage = 'Preflight'
$staFailure = $null
@{status='running';stage=$staStage;startedAt=(Get-Date).ToString('o')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $staOutput 'build-state.json') -Encoding UTF8
function Run-Checked([string]$Program, [string[]]$Arguments) {
    Write-Host "`n>>> $Program $($Arguments -join ' ')" -ForegroundColor Cyan
    # Windows PowerShell 5 treats native stderr as ErrorRecords. Rust writes progress
    # there, so stream it into the transcript without interpreting it as a failure.
    $staPreviousPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        & $Program @Arguments 2>&1 | ForEach-Object {
            if ($_ -is [Management.Automation.ErrorRecord]) { $staLine=$_.Exception.Message } else { $staLine=$_.ToString() }
            Write-Host $staLine
        }
        $staExitCode = $LASTEXITCODE
    } finally { $ErrorActionPreference = $staPreviousPreference }
    if ($staExitCode -ne 0) { throw "$Program $($Arguments -join ' ') failed with exit code $staExitCode" }
}
function Get-PayloadSha256([string]$Path) {
    $stream=[IO.File]::OpenRead($Path)
    $sha=[Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant() }
    finally { $sha.Dispose(); $stream.Dispose() }
}
try {
    Set-Location $staRoot
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    foreach ($tool in @('node.exe','npm.cmd','cargo.exe','rustc.exe')) {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Missing $tool. Install Node.js LTS and Rust MSVC first (see README.md)." }
    }
    # Link the CRT statically so the executable does not need a separate VC++ runtime installation.
    $env:RUSTFLAGS = '-C target-feature=+crt-static -C link-arg=/ignore:4099'
    Set-Location (Join-Path $staRoot 'windows')
    $staVersion=(Get-Content -LiteralPath 'package.json' -Raw | ConvertFrom-Json).version
    $staTauriVersion=(Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json).version
    $staCargoVersion=[regex]::Match((Get-Content -LiteralPath 'src-tauri\Cargo.toml' -Raw),'(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if ($staVersion -notmatch '^\d+\.\d+\.\d+$' -or $staVersion -ne $staTauriVersion -or $staVersion -ne $staCargoVersion) { throw 'Package, Tauri and Cargo must have the same stable major.minor.patch version.' }
    $staVersionSuffix='V'+$staVersion.Replace('.','-')
    $staExeName="STA-Proxy-Manager-Windows-x64-$staVersionSuffix.exe"
    $staSetupName="STA-Proxy-Manager-Windows-x64-Setup-$staVersionSuffix.exe"
    Write-Host "Version: $staVersion | Windows user: $([Environment]::UserName)"
    Add-Type -AssemblyName System.Security
    $staSigning = $null
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
        if ($SigningKeyPath) {
            $staCandidates=@([IO.Path]::GetFullPath($SigningKeyPath))
        } else {
            $staCandidates=@(
                (Join-Path $staRoot '.private-signing\updater.key.dpapi'),
                (Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'STACloud\STA-Edge\signing\updater.key.dpapi')
            )
        }
        foreach ($staCandidate in $staCandidates) {
            if (Test-Path -LiteralPath $staCandidate -PathType Leaf) { $staSigning=$staCandidate; break }
        }
        if (-not $staSigning) {
            throw "Updater signing key is missing. Checked: $($staCandidates -join '; '). Windows user: $([Environment]::UserName). Restore the original encrypted key to .private-signing\updater.key.dpapi, pass -SigningKeyPath <path>, or provide TAURI_SIGNING_PRIVATE_KEY. Do not generate a replacement key for this update channel. See docs/updating.md."
        }
        Write-Host "Checking updater signing key: $staSigning"
        try {
            $staProbe = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($staSigning),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
            if ($staProbe.Length -eq 0) { throw 'Empty key' }
        } catch { throw "Cannot decrypt updater signing key with Windows account $([Environment]::UserName). Use the account that saved it or supply the original key through TAURI_SIGNING_PRIVATE_KEY." }
        finally { if ($staProbe) { [Array]::Clear($staProbe,0,$staProbe.Length) } }
    } else { Write-Host 'Updater signing key supplied through environment (value hidden).' }
    $staFrontendHook=(Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json).build.beforeBuildCommand
    $staWindowsConfiguration=(Get-Content -LiteralPath 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json).bundle.windows
    $staUseSelfSigned=$AuthenticodeMode -eq 'SelfSigned' -or ($AuthenticodeMode -eq 'Auto' -and -not $staWindowsConfiguration.signCommand -and -not $staWindowsConfiguration.certificateThumbprint -and (Test-Path -LiteralPath (Join-Path $staRoot '.private-signing\authenticode\sta-cloud-code-signing.pfx')))
    $staAuthArgs=@()
    if($staUseSelfSigned) {
        & (Join-Path $PSScriptRoot 'authenticode.ps1') -Action Info
        $staAuthOverride=@{bundle=@{windows=@{signCommand=@{cmd='powershell.exe';args=@('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'authenticode.ps1'),'-Action','Sign','-Path','%1')}}}} | ConvertTo-Json -Depth 8 -Compress
        $staAuthConfig=Join-Path $staOutput 'authenticode-config.json'
        [IO.File]::WriteAllText($staAuthConfig,$staAuthOverride,[Text.UTF8Encoding]::new($false))
        $staAuthArgs=@('--config',$staAuthConfig)
    } elseif($AuthenticodeMode -eq 'None') {
        $staAuthConfig=Join-Path $staOutput 'authenticode-config.json'
        [IO.File]::WriteAllText($staAuthConfig,'{"bundle":{"windows":{"signCommand":null,"certificateThumbprint":null}}}',[Text.UTF8Encoding]::new($false))
        $staAuthArgs=@('--config',$staAuthConfig)
    }
    if ($staFrontendHook -ne 'npm run build') { throw 'Tauri beforeBuildCommand must be npm run build so the frontend is rebuilt before the EXE.' }
    Write-Host 'Frontend: Tauri automatically runs npm run build BEFORE compiling the application.'
    if ($CheckOnly) { Write-Host 'Preflight checks passed. No dependencies installed and no build started.'; $staBuildStatus='preflight_success'; return }
    $staStage = 'Portable toolchain setup'
    Push-Location $staRoot
    try { & (Join-Path $PSScriptRoot 'install-packages.ps1') -Platform Windows -LockHeld } finally { Pop-Location }
    . (Join-Path $PSScriptRoot 'portable-env.ps1')
    Run-Checked 'rustc.exe' @('--version')
    Run-Checked 'node.exe' @('--version')
    $staStage = 'Dependency installation (npm ci)'
    Run-Checked 'npm.cmd' @('ci')
    if (-not $SkipChecks) {
        $staStage = 'Source checks and tests'
        Run-Checked 'cargo.exe' @('fmt','--manifest-path','src-tauri/Cargo.toml','--all','--','--check')
        Run-Checked 'cargo.exe' @('clippy','--manifest-path','src-tauri/Cargo.toml','--all-targets','--','-D','warnings')
        Run-Checked 'cargo.exe' @('test','--manifest-path','src-tauri/Cargo.toml')
        Run-Checked 'npm.cmd' @('test')
        Run-Checked 'npm.cmd' @('audit','--audit-level=high')
    }
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $staSigningBytes=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($staSigning),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    $env:TAURI_SIGNING_PRIVATE_KEY=[Text.Encoding]::UTF8.GetString($staSigningBytes)
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=''
    [Array]::Clear($staSigningBytes,0,$staSigningBytes.Length)
    }
    $staStage = 'Frontend build, Rust compilation and installer signing'
    $staStarted = Get-Date
    if ($NoSetup) { Run-Checked 'npm.cmd' (@('run','tauri','build','--','--ci','--no-bundle')+$staAuthArgs) }
    else { Run-Checked 'npm.cmd' (@('run','tauri','build','--','--ci','--bundles','nsis')+$staAuthArgs) }
    $binary = Join-Path $staRoot 'windows\src-tauri\target\release\sta-proxy-manager.exe'
    $staStage = 'Export artifacts and generate manifest/checksums'
    if (-not (Test-Path -LiteralPath $binary)) { throw 'Build did not produce an application executable.' }
    # The bundler restores the original target EXE after signing its packaged
    # copy. Sign the separately exported standalone EXE as well.
    if($staUseSelfSigned) { & (Join-Path $PSScriptRoot 'authenticode.ps1') -Action Sign -Path $binary }
    $destination = Join-Path $staOutput $staExeName
    Copy-Item -LiteralPath $binary -Destination $destination -Force
    $artifacts = @($destination)
    if (-not $NoSetup) {
        $setup = Get-ChildItem -LiteralPath (Join-Path $staRoot 'windows\src-tauri\target\release\bundle\nsis') -Filter '*.exe' | Where-Object LastWriteTime -GE $staStarted.AddSeconds(-3) | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if (-not $setup) { throw 'NSIS did not produce a new Setup executable.' }
        $setupDestination = Join-Path $staOutput $staSetupName
        Copy-Item -LiteralPath $setup.FullName -Destination $setupDestination -Force
        $artifacts += $setupDestination
        $signaturePath="$($setup.FullName).sig"
        if (-not(Test-Path -LiteralPath $signaturePath)){throw 'Signed updater artifact is missing.'}
        Copy-Item -LiteralPath $signaturePath -Destination "$setupDestination.sig" -Force
        $artifacts += "$setupDestination.sig"
        $manifest=@{version=$staVersion;notes="STA Proxy Manager SSL $staVersion";pub_date=(Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ');platforms=@{'windows-x86_64'=@{signature=([IO.File]::ReadAllText($signaturePath)).Trim();url="https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v$staVersion/$staSetupName"}}}
        [IO.File]::WriteAllText((Join-Path $staOutput 'latest.json'),($manifest | ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))
        $artifacts += (Join-Path $staOutput 'latest.json')
    }
    $staLegalArchive=& (Join-Path $PSScriptRoot 'export-legal.ps1') -BinaryPath $destination
    $artifacts += $staLegalArchive
    $artifacts | ForEach-Object { "$(Get-PayloadSha256 $_)  $([IO.Path]::GetFileName($_))" } | Set-Content -LiteralPath (Join-Path $staOutput 'SHA256SUMS.txt') -Encoding ascii
    Write-Host "`nBuild successful:"
    $artifacts | ForEach-Object { Get-Item -LiteralPath $_ | Select-Object Name,Length,FullName } | Format-Table -AutoSize | Out-String -Width 220 | Write-Host
    $staBuildStatus = 'success'
} catch {
    $staFailure="Stage: $staStage`r`n$($_.Exception.Message)"
    [IO.File]::WriteAllText((Join-Path $staOutput 'build-error.txt'),$staFailure,[Text.UTF8Encoding]::new($false))
    Write-Host "`nBUILD FAILED" -ForegroundColor Red
    Write-Host $staFailure -ForegroundColor Red
    Write-Host "Log: $(Join-Path $staOutput 'build.log')"
    Write-Host "Error summary: $(Join-Path $staOutput 'build-error.txt')"
    exit 1
}
finally {
    $env:TAURI_SIGNING_PRIVATE_KEY=$null; $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$null
    if ($staBuildStatus -ne 'failed' -and (Test-Path -LiteralPath (Join-Path $staOutput 'build-error.txt'))) { Remove-Item -LiteralPath (Join-Path $staOutput 'build-error.txt') }
    @{status=$staBuildStatus;stage=$staStage;error=$staFailure;finishedAt=(Get-Date).ToString('o')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $staOutput 'build-state.json') -Encoding UTF8
    Stop-Transcript | Out-Null
    Exit-StaBuildLock $staBuildLock
}
