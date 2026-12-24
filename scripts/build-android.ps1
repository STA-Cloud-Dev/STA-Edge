param([switch]$CheckOnly,[switch]$SkipChecks,[switch]$ReuseDependencies,[switch]$JavaTcpPipes)
$ErrorActionPreference='Stop'
$OutputEncoding=[Text.UTF8Encoding]::new($false);[Console]::OutputEncoding=$OutputEncoding
$staRoot=Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'build-lock.ps1')
$staBuildLock=Enter-StaBuildLock $staRoot
$staOutput=Join-Path $staRoot 'output';New-Item -ItemType Directory -Path $staOutput -Force|Out-Null
Start-Transcript -Path (Join-Path $staOutput 'android-build.log') -Force|Out-Null
$staResult='failed'
function Run-Android([string]$Program,[string[]]$Arguments){Write-Host "`n>>> $Program $($Arguments -join ' ')"; $previous=$ErrorActionPreference;try{$ErrorActionPreference='Continue';& $Program @Arguments 2>&1|ForEach-Object {if($_ -is [Management.Automation.ErrorRecord]){Write-Host $_.Exception.Message}else{Write-Host $_}};$code=$LASTEXITCODE}finally{$ErrorActionPreference=$previous};if($code -ne 0){throw "$Program failed (exit $code)."}}
function Read-ActiveBuildLog([string]$Path){$stream=[IO.File]::Open($Path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite);$reader=[IO.StreamReader]::new($stream);try{return $reader.ReadToEnd()}finally{$reader.Dispose();$stream.Dispose()}}
function Get-AndroidSha256([string]$Path){$stream=[IO.File]::OpenRead($Path);$sha=[Security.Cryptography.SHA256]::Create();try{return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant()}finally{$sha.Dispose();$stream.Dispose()}}
try{
    if (-not $CheckOnly) { & (Join-Path $PSScriptRoot 'install-packages.ps1') -Platform Android -LockHeld }
    . (Join-Path $PSScriptRoot 'android-env.ps1')
    if($JavaTcpPipes){. (Join-Path $PSScriptRoot 'java-tcp-pipes.ps1')}
    # Cargo still builds proc-macros/build scripts for the Windows host while cross compiling.
    . (Join-Path $PSScriptRoot 'portable-env.ps1')
    $env:CC_x86_64_pc_windows_msvc=$env:CC
    $env:CXX_x86_64_pc_windows_msvc=$env:CXX
    $env:AR_x86_64_pc_windows_msvc=$env:AR
    $env:CC=$null;$env:CXX=$null;$env:AR=$null
    $staNdkBin=Join-Path $env:NDK_HOME 'toolchains\llvm\prebuilt\windows-x86_64\bin'
    $env:CC_aarch64_linux_android=Join-Path $staNdkBin 'clang.exe'
    $env:AR_aarch64_linux_android=Join-Path $staNdkBin 'llvm-ar.exe'
    $env:CFLAGS_aarch64_linux_android='--target=aarch64-linux-android26'
    foreach($path in @((Join-Path $env:JAVA_HOME 'bin\java.exe'),(Join-Path $env:JAVA_HOME 'bin\keytool.exe'),(Join-Path $env:NDK_HOME 'source.properties'),(Join-Path $env:ANDROID_HOME 'platforms\android-36\android.jar'))){if(-not(Test-Path -LiteralPath $path)){throw "Missing Android dependency: $path. Install JDK 21, Android SDK 36/build-tools 36.0.0 and NDK 27.2.12479018. See apk/README.md."}}
    $win=Get-Content (Join-Path $staRoot 'windows\package.json') -Raw|ConvertFrom-Json
    $apk=Get-Content (Join-Path $staRoot 'apk\package.json') -Raw|ConvertFrom-Json
    $config=Get-Content (Join-Path $staRoot 'apk\src-tauri\tauri.conf.json') -Raw|ConvertFrom-Json
    if($win.version -ne $apk.version -or $apk.version -ne $config.version){throw 'Run check-version.bat to synchronize Windows/Android versions.'}
    if($CheckOnly){Write-Host "Android preflight passed: $($apk.version) | JDK: $env:JAVA_HOME | NDK: $env:NDK_HOME";$staResult='preflight_success';return}
    Set-Location (Join-Path $staRoot 'windows');if(-not $ReuseDependencies){Run-Android 'npm.cmd' @('ci')}elseif(-not(Test-Path 'node_modules\@tauri-apps\cli\tauri.js')){throw 'Shared frontend dependencies are missing. Run without -ReuseDependencies.'}
    if(-not $SkipChecks){Run-Android 'npm.cmd' @('test');Run-Android 'npm.cmd' @('audit','--audit-level=high')}
    Run-Android 'rustup.exe' @('target','add','aarch64-linux-android')
    Set-Location (Join-Path $staRoot 'apk')
    if(-not(Test-Path 'src-tauri\gen\android\gradlew.bat')){Run-Android 'npm.cmd' @('run','tauri','--','android','init','--ci')}
    $gradle=Join-Path $staRoot 'apk\src-tauri\gen\android\app\build.gradle.kts'
    $text=Get-Content -LiteralPath $gradle -Raw
    if(-not $text.Contains('STA_ANDROID_KEYSTORE')){throw 'Android release signing configuration is not installed. See apk/README.md.'}
    Add-Type -AssemblyName System.Security
    $signing=Join-Path $staRoot '.private-signing';New-Item -ItemType Directory -Path $signing -Force|Out-Null
    $store=Join-Path $signing 'android-release.jks';$protected=Join-Path $signing 'android-release-password.dpapi'
    if((Test-Path $store) -xor (Test-Path $protected)){throw 'Android signing key/password is incomplete. Restore the original pair; do not replace an existing release key.'}
    if(-not(Test-Path $store)){
        $bytes=New-Object byte[] 32;$rng=[Security.Cryptography.RandomNumberGenerator]::Create();$rng.GetBytes($bytes);$rng.Dispose();$password=[Convert]::ToBase64String($bytes);[Array]::Clear($bytes,0,$bytes.Length)
        $env:STA_ANDROID_STORE_PASSWORD=$password
        Run-Android (Join-Path $env:JAVA_HOME 'bin\keytool.exe') @('-genkeypair','-keystore',$store,'-alias','sta-edge','-keyalg','RSA','-keysize','3072','-validity','10000','-dname','CN=STA Cloud, O=STA Cloud, C=VN','-storepass:env','STA_ANDROID_STORE_PASSWORD','-keypass:env','STA_ANDROID_STORE_PASSWORD','-noprompt')
        [IO.File]::WriteAllBytes($protected,[Security.Cryptography.ProtectedData]::Protect([Text.Encoding]::UTF8.GetBytes($password),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser))
    }else{$plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($protected),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser);$env:STA_ANDROID_STORE_PASSWORD=[Text.Encoding]::UTF8.GetString($plain);[Array]::Clear($plain,0,$plain.Length)}
    $env:STA_ANDROID_KEYSTORE=$store;$env:STA_ANDROID_KEY_ALIAS='sta-edge'
    # Tauri compiles Rust and prepares generated Gradle metadata first. Its final
    # symlink step requires Windows Developer Mode; use an ordinary file copy and
    # Gradle packaging if that specific step is rejected on this host.
    $staCliFailed=$false
    Write-Host 'On hosts without symlink privileges, a Tauri symlink error below is handled automatically by the JNI file-copy fallback. Wait for the final build result; no Developer Mode change is required.'
    try { Run-Android 'npm.cmd' @('run','tauri','--','android','build','--ci','--target','aarch64','--apk') }
    catch {
        $staLibrary=Join-Path $staRoot 'apk\src-tauri\target\aarch64-linux-android\release\libsta_proxy_manager_android.so'
        $staLog=Read-ActiveBuildLog (Join-Path $staOutput 'android-build.log')
        if ((Test-Path -LiteralPath $staLibrary) -and $staLog.Contains('Creation symbolic link is not allowed')) { $staCliFailed=$true; Write-Host 'Using ordinary-file JNI copy; no Windows security setting changes.' }
        else { throw }
    }
    if ($staCliFailed) {
        $staJni=Join-Path $staRoot 'apk\src-tauri\gen\android\app\src\main\jniLibs\arm64-v8a'
        New-Item -ItemType Directory -Path $staJni -Force|Out-Null
        Copy-Item -LiteralPath $staLibrary -Destination (Join-Path $staJni 'libsta_proxy_manager_android.so') -Force
        Set-Location (Join-Path $staRoot 'apk\src-tauri\gen\android')
        $staGradleArgs=@('--no-daemon',':app:assembleArm64Release','-x',':app:rustBuildArm64Release','-PabiList=arm64-v8a','-ParchList=arm64','-PtargetList=aarch64')
        try { Run-Android '.\gradlew.bat' $staGradleArgs }
        catch {
            $staLog=Read-ActiveBuildLog (Join-Path $staOutput 'android-build.log')
            if (-not $JavaTcpPipes -and $staLog.Contains('Unable to establish loopback connection')) {
                . (Join-Path $PSScriptRoot 'java-tcp-pipes.ps1')
                Run-Android '.\gradlew.bat' $staGradleArgs
            } else { throw }
        }
    }
    $artifact=Get-ChildItem (Join-Path $staRoot 'apk\src-tauri\gen\android\app\build\outputs\apk') -Filter '*release*.apk' -Recurse|Where-Object Name -NotMatch 'unsigned'|Sort-Object LastWriteTime -Descending|Select-Object -First 1
    if(-not $artifact){throw 'No signed release APK was produced.'}
    $name="STA-Proxy-Manager-Android-arm64-V$($apk.version.Replace('.','-')).apk";$dest=Join-Path $staOutput $name
    $apksigner=Join-Path $env:ANDROID_HOME 'build-tools\36.0.0\apksigner.bat'
    Copy-Item -LiteralPath $artifact.FullName -Destination $dest -Force
    # Generate V4 for the exact exported APK with the original release key.
    # "only" leaves the embedded V2/V3 signatures and APK bytes unchanged.
    $staApkHash=Get-AndroidSha256 $dest
    Run-Android $apksigner @('sign','--v4-signing-enabled','only','--ks',$store,'--ks-key-alias',$env:STA_ANDROID_KEY_ALIAS,'--ks-pass','env:STA_ANDROID_STORE_PASSWORD','--key-pass','env:STA_ANDROID_STORE_PASSWORD',$dest)
    if((Get-AndroidSha256 $dest) -ne $staApkHash){throw 'V4 generation unexpectedly changed APK bytes.'}
    $staIdsig="$dest.idsig"
    if(-not(Test-Path -LiteralPath $staIdsig)){throw 'V4 .idsig is missing for the exported APK.'}
    # CLI verify does not supply an external V4 file. Use the SDK verifier API
    # to validate the .idsig/APK pair and enforce the complete release policy.
    $staApksigJar=Join-Path $env:ANDROID_HOME 'build-tools\36.0.0\lib\apksigner.jar'
    $staVerifierClasses=Join-Path $staRoot '.tools\apk-verifier\classes'
    New-Item -ItemType Directory -Path $staVerifierClasses -Force | Out-Null
    Run-Android (Join-Path $env:JAVA_HOME 'bin\javac.exe') @('--release','17','-cp',$staApksigJar,'-d',$staVerifierClasses,(Join-Path $PSScriptRoot 'java\StaApkVerifier.java'))
    Run-Android (Join-Path $env:JAVA_HOME 'bin\java.exe') @('-cp',"$staVerifierClasses;$staApksigJar",'vn.stacloud.build.StaApkVerifier',$dest,$staIdsig)
    if(-not $env:TAURI_SIGNING_PRIVATE_KEY){
        $keyPath=Join-Path $signing 'updater.key.dpapi';if(-not(Test-Path $keyPath)){$keyPath=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'STACloud\STA-Edge\signing\updater.key.dpapi'}
        if(-not(Test-Path $keyPath)){throw 'Original updater signing key is missing. Supply TAURI_SIGNING_PRIVATE_KEY or restore the original DPAPI key.'}
        $plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyPath),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
        $env:TAURI_SIGNING_PRIVATE_KEY=[Text.Encoding]::UTF8.GetString($plain);$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD='';[Array]::Clear($plain,0,$plain.Length)
    }
    $staSignArgs=@('signer','sign','--app-version',$apk.version)
    if(-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD){$staSignArgs+='--password='}
    $staSignArgs+=$dest
    Run-Android (Join-Path $staRoot 'windows\node_modules\.bin\tauri.cmd') $staSignArgs
    $signature=[IO.File]::ReadAllText("$dest.sig").Trim()
    $manifest=@{version=$apk.version;url="https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v$($apk.version)/$name";signature=$signature;notes="STA Proxy Manager SSL Android $($apk.version)"}
    [IO.File]::WriteAllText((Join-Path $staOutput 'latest-android.json'),($manifest|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
    $staHashes=@();foreach($file in @($dest,"$dest.sig",$staIdsig,(Join-Path $staOutput 'latest-android.json'))){$staHashes+="$(Get-AndroidSha256 $file)  $([IO.Path]::GetFileName($file))"};$staHashes|Set-Content (Join-Path $staOutput 'SHA256SUMS-Android.txt') -Encoding ASCII
    Write-Host "APK build successful: $dest";$staResult='success'
}catch{Write-Host $_.Exception.Message -ForegroundColor Red;exit 1}
finally{$env:STA_ANDROID_STORE_PASSWORD=$null;$env:STA_ANDROID_KEYSTORE=$null;$env:TAURI_SIGNING_PRIVATE_KEY=$null;$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$null;@{status=$staResult;finishedAt=(Get-Date).ToString('o')}|ConvertTo-Json|Set-Content (Join-Path $staOutput 'android-build-state.json');Stop-Transcript|Out-Null;Exit-StaBuildLock $staBuildLock}
