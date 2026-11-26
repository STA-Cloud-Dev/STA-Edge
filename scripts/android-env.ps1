$staRoot=Split-Path -Parent $PSScriptRoot
if (-not $env:JAVA_HOME) {
    $staPortable=Get-ChildItem (Join-Path $staRoot '.tools\jdk') -Directory -ErrorAction SilentlyContinue|Sort-Object Name -Descending|Select-Object -First 1
    $staJavaCandidates=@();if($staPortable){$staJavaCandidates+=$staPortable.FullName}
    $staJavaCandidates+=@('D:\Android Studio\jbr',(Join-Path $env:ProgramFiles 'Android\Android Studio\jbr'))
    foreach($staJava in $staJavaCandidates){if(Test-Path (Join-Path $staJava 'bin\java.exe')){$env:JAVA_HOME=$staJava;break}}
}
if (-not $env:ANDROID_HOME){$env:ANDROID_HOME=Join-Path $staRoot '.tools\android-sdk'}
$env:ANDROID_SDK_ROOT=$env:ANDROID_HOME
if (-not $env:NDK_HOME){$env:NDK_HOME=Join-Path $env:ANDROID_HOME 'ndk\27.2.12479018'}
$env:PATH="$env:USERPROFILE\.cargo\bin;$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:PATH"
