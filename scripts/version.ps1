param([string]$Version,[switch]$ShowOnly)
$ErrorActionPreference='Stop'
$staRoot=Split-Path -Parent $PSScriptRoot
$staUtf8=[Text.UTF8Encoding]::new($false)
function Read-Version([string]$Relative){(Get-Content -LiteralPath (Join-Path $staRoot $Relative) -Raw|ConvertFrom-Json).version}
function Set-Versions([string]$Value){
    if($Value -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'){throw 'Use a stable version such as 0.1.0 (no leading zeros).'}
    $parts=$Value.Split('.')|ForEach-Object{[int64]$_}
    if($parts[0] -gt 999 -or $parts[1] -gt 999 -or $parts[2] -gt 999){throw 'Each version part must be 0-999 for Android versionCode.'}
    $code=$parts[0]*1000000+$parts[1]*1000+$parts[2]
    if($code -lt 1){throw 'Android versionCode must be positive.'}
    $pending=[ordered]@{}
    foreach($relative in @('windows/package.json','windows/src-tauri/tauri.conf.json','apk/package.json','apk/src-tauri/tauri.conf.json')){
        $path=Join-Path $staRoot $relative;$data=Get-Content -LiteralPath $path -Raw|ConvertFrom-Json;$data.version=$Value
        if($relative -eq 'apk/src-tauri/tauri.conf.json'){$data.bundle.android.versionCode=[int]$code}
        $pending[$path]=($data|ConvertTo-Json -Depth 30)+[Environment]::NewLine
    }
    foreach($relative in @('windows/src-tauri/Cargo.toml','apk/src-tauri/Cargo.toml','plugins/sta-mobile/Cargo.toml')){
        $path=Join-Path $staRoot $relative;$text=Get-Content -LiteralPath $path -Raw
        $pending[$path]=[regex]::Replace($text,'(?m)^version\s*=\s*"[^"]+"',('version = "'+$Value+'"'))
    }
    foreach($relative in @('windows/src-tauri/Cargo.lock','apk/src-tauri/Cargo.lock')){
        $path=Join-Path $staRoot $relative;if(Test-Path -LiteralPath $path){
            $text=Get-Content -LiteralPath $path -Raw
            $pattern='(?m)(^name = "(?:sta-proxy-manager|sta-proxy-manager-android|tauri-plugin-sta-mobile)"\r?\nversion = ")[^"]+("\r?$)'
            $pending[$path]=[regex]::Replace($text,$pattern,('${1}'+$Value+'${2}'))
        }
    }
    foreach($relative in @('windows/package-lock.json','apk/package-lock.json')){
        $path=Join-Path $staRoot $relative;if(Test-Path -LiteralPath $path){
            # Windows PowerShell 5 cannot parse the empty package-name key in npm lockfiles.
            $text=& node.exe (Join-Path $PSScriptRoot 'version-lock.cjs') $path $Value
            if($LASTEXITCODE -ne 0){throw 'Cannot prepare dependency lockfile version.'};$pending[$path]=($text -join [Environment]::NewLine)+[Environment]::NewLine
        }
    }
    foreach($relative in @('verwindows.txt','verapk.txt')){$pending[(Join-Path $staRoot $relative)]=$Value+[Environment]::NewLine}
    $originals=@{};foreach($path in $pending.Keys){$originals[$path]=if(Test-Path -LiteralPath $path){[IO.File]::ReadAllBytes($path)}else{$null}}
    try{foreach($path in $pending.Keys){[IO.File]::WriteAllText($path,$pending[$path],$staUtf8)}}catch{foreach($path in $originals.Keys){if($null -ne $originals[$path]){[IO.File]::WriteAllBytes($path,$originals[$path])}};throw}
    Write-Host "[OK] Windows + Android version: $Value | Android versionCode: $code"
    Write-Host 'Existing installed data is preserved. Updates require a newer version and the same signing keys.'
}
if($Version){Set-Versions $Version;exit 0}
do{
    Write-Host "`n============================================================"
    Write-Host 'STA Proxy Manager SSL - Current Version'
    Write-Host "Windows: $(Read-Version 'windows/package.json')"
    Write-Host "Android: $(Read-Version 'apk/package.json')"
    if($ShowOnly){break}
    Write-Host '1 - Giu nguyen phien ban (Keep current version)'
    Write-Host '2 - Doi phien ban Windows + APK (Change both versions)'
    Write-Host '0 - Thoat (Exit)'
    $choice=Read-Host 'Chon / Select'
    switch($choice){'1'{Write-Host 'Giu nguyen. Version unchanged.'};'2'{try{Set-Versions (Read-Host 'Phien ban moi / New version (example 0.1.1)')}catch{Write-Host $_.Exception.Message -ForegroundColor Red}};'0'{exit 0};default{Write-Host 'Chon / Select 1, 2 or 0.'}}
}while($true)
